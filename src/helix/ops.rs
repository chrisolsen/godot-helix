//! The engine's editing, register, search and selection commands.

use std::collections::BTreeSet;

use regex::{Regex, RegexBuilder};

use super::changes::{Assoc, Change, ChangeSet};
use super::engine::{replace_primary, Effect, Engine, Mode, ShellKind, ShellOutput};
use super::movement::Direction;
use super::selection::{Range, Selection};
use super::text::{categorize, is_word_char, CharCategory, Text};
use super::textobject::{self, ObjectKind};

/// Compile a search pattern. Like Helix's smart case, an all-lowercase
/// pattern matches either case.
pub(crate) fn compile_regex(pattern: &str) -> Result<Regex, regex::Error> {
    let insensitive = !pattern.chars().any(char::is_uppercase);
    RegexBuilder::new(pattern)
        .case_insensitive(insensitive)
        .multi_line(true)
        .build()
}

/// The text as a `String` with char/byte offset conversion, for regex.
struct Haystack {
    string: String,
    /// Byte offset of each char, plus the string length at the end.
    char_bytes: Vec<usize>,
}

impl Haystack {
    fn new(text: &Text) -> Self {
        let string = text.to_string();
        let mut char_bytes: Vec<usize> = string.char_indices().map(|(b, _)| b).collect();
        char_bytes.push(string.len());
        Self { string, char_bytes }
    }

    fn byte(&self, ch: usize) -> usize {
        self.char_bytes[ch.min(self.char_bytes.len() - 1)]
    }

    fn char(&self, byte: usize) -> usize {
        self.char_bytes.partition_point(|&b| b < byte)
    }

    /// Non-empty matches within chars `from..to`, as char ranges.
    fn matches(&self, re: &Regex, from: usize, to: usize) -> Vec<(usize, usize)> {
        let (a, b) = (self.byte(from), self.byte(to));
        re.find_iter(&self.string[a..b])
            .filter(|m| !m.is_empty())
            .map(|m| (self.char(a + m.start()), self.char(a + m.end())))
            .collect()
    }
}

impl Engine {
    // ── Applying edits ───────────────────────────────────────────────────

    /// Apply `cs` and set the selection to `selection` (in post-edit offsets).
    pub(super) fn apply_with_selection(&mut self, cs: ChangeSet, selection: Selection) {
        if cs.is_empty() {
            self.selection = selection.clamp(self.text.len());
            return;
        }
        self.begin_change();
        if let Some(first) = cs.changes().first() {
            self.last_modification = Some(cs.map_pos(first.from, Assoc::Before));
        }
        cs.apply(&mut self.text);
        self.selection = selection.clamp(self.text.len());
        self.effects.push(Effect::Edit(cs));
    }

    /// Apply `cs`, carrying the selection through it.
    pub(super) fn apply(&mut self, cs: ChangeSet) {
        let selection = cs.map_selection(&self.selection);
        self.apply_with_selection(cs, selection);
    }

    /// One optional edit per range, in selection order. Edited ranges become
    /// the span of their new text; the others are carried through.
    pub(super) fn edit_ranges(&mut self, edits: Vec<Option<(usize, usize, String)>>) {
        let cs = ChangeSet::new(
            edits
                .iter()
                .flatten()
                .map(|(from, to, s)| Change::new(*from, *to, s.clone()))
                .collect(),
        );
        let ranges: Vec<Range> = self
            .selection
            .ranges()
            .iter()
            .zip(&edits)
            .map(|(range, edit)| match edit {
                Some((from, _, s)) => {
                    let start = cs.map_pos(*from, Assoc::Before);
                    Range::new(start, start + s.chars().count())
                }
                None => cs.map_range(*range),
            })
            .collect();
        let selection = Selection::new(ranges, self.selection.primary_index());
        self.apply_with_selection(cs, selection);
    }

    pub(super) fn fragments(&self) -> Vec<String> {
        self.selection
            .ranges()
            .iter()
            .map(|r| self.text.slice(r.from(), r.to()))
            .collect()
    }

    /// Lines touched by any selection, in order.
    fn selected_lines(&self) -> BTreeSet<usize> {
        let mut lines = BTreeSet::new();
        for r in self.selection.ranges() {
            let (first, last) = range_lines(&self.text, *r);
            lines.extend(first..=last);
        }
        lines
    }

    // ── Registers ────────────────────────────────────────────────────────

    pub(super) fn read_register(&self, reg: char) -> Vec<String> {
        match reg {
            '_' => Vec::new(),
            '+' | '*' => self.clipboard.clone().into_iter().collect(),
            '#' => (1..=self.selection.len()).map(|i| i.to_string()).collect(),
            '.' => self.fragments(),
            _ => self.registers.get(&reg).cloned().unwrap_or_default(),
        }
    }

    fn write_register(&mut self, reg: char, values: Vec<String>) {
        match reg {
            '_' => {}
            '+' | '*' => {
                let joined = values.join("\n");
                self.clipboard = Some(joined.clone());
                self.effects.push(Effect::SetClipboard(joined));
            }
            '#' | '.' => self.error(format!("Register [{reg}] is read-only")),
            _ => {
                self.registers.insert(reg, values);
            }
        }
    }

    pub(super) fn yank(&mut self) {
        let reg = self.register.take().unwrap_or('"');
        self.yank_to(reg, false);
    }

    pub(super) fn yank_to(&mut self, reg: char, main_only: bool) {
        let values = if main_only {
            let r = self.selection.primary();
            vec![self.text.slice(r.from(), r.to())]
        } else {
            self.fragments()
        };
        let n = values.len();
        self.write_register(reg, values);
        let noun = if n == 1 { "selection" } else { "selections" };
        self.info(format!("yanked {n} {noun} to register {reg}"));
    }

    pub(super) fn paste(&mut self, before: bool, n: usize) {
        let reg = self.register.take().unwrap_or('"');
        self.paste_from(reg, before, n);
    }

    pub(super) fn paste_from(&mut self, reg: char, before: bool, n: usize) {
        let values = self.read_register(reg);
        if values.is_empty() {
            return;
        }
        let linewise = values.iter().any(|v| v.ends_with('\n'));
        let text = &self.text;
        let needs_eol = !text.is_empty() && !text.chars().ends_with(&['\n']);
        let mut lead_newline = Vec::new();
        let edits = self
            .selection
            .ranges()
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let value = values[i.min(values.len() - 1)].repeat(n);
                let (first, last) = range_lines(text, *r);
                let pos = match (linewise, before) {
                    (true, true) => text.line_start(first),
                    (true, false) => text.line_end_inclusive(last),
                    (false, true) => r.from(),
                    (false, false) => r.to(),
                };
                if linewise && !before && pos == text.len() && needs_eol {
                    // Pasting lines after a last line with no newline.
                    lead_newline.push(i);
                    let body = value.strip_suffix('\n').unwrap_or(&value);
                    return Some((pos, pos, format!("\n{body}")));
                }
                Some((pos, pos, value))
            })
            .collect();
        self.edit_ranges(edits);
        if !lead_newline.is_empty() {
            let ranges = self
                .selection
                .ranges()
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    if lead_newline.contains(&i) {
                        Range::new(r.from() + 1, r.to())
                    } else {
                        *r
                    }
                })
                .collect();
            self.selection = Selection::new(ranges, self.selection.primary_index());
        }
    }

    pub(super) fn replace_with_yanked(&mut self, n: usize) {
        let reg = self.register.take().unwrap_or('"');
        self.replace_with_register(reg, n);
    }

    pub(super) fn replace_with_register(&mut self, reg: char, n: usize) {
        let values = self.read_register(reg);
        if values.is_empty() {
            return;
        }
        let edits = self
            .selection
            .ranges()
            .iter()
            .enumerate()
            .map(|(i, r)| Some((r.from(), r.to(), values[i.min(values.len() - 1)].repeat(n))))
            .collect();
        self.edit_ranges(edits);
    }

    pub(super) fn insert_register(&mut self, reg: char) {
        let values = self.read_register(reg);
        if values.is_empty() {
            return;
        }
        let changes = self
            .selection
            .ranges()
            .iter()
            .enumerate()
            .map(|(i, r)| Change::new(r.head, r.head, values[i.min(values.len() - 1)].clone()))
            .collect();
        self.apply(ChangeSet::new(changes));
    }

    // ── Deleting, changing, replacing ────────────────────────────────────

    pub(super) fn delete_selection(&mut self, yank: bool) {
        self.yank_for_delete(yank);
        let edits = self
            .selection
            .ranges()
            .iter()
            .map(|r| Some((r.from(), r.to(), String::new())))
            .collect();
        self.edit_ranges(edits);
    }

    fn yank_for_delete(&mut self, yank: bool) {
        let reg = self.register.take().unwrap_or('"');
        if yank {
            let values = self.fragments();
            self.write_register(reg, values);
        }
    }

    pub(super) fn change_selection(&mut self, yank: bool) {
        self.yank_for_delete(yank);
        let text = &self.text;
        let edits = self
            .selection
            .ranges()
            .iter()
            .map(|r| {
                let mut to = r.to();
                // Changing whole lines keeps the last newline, so the
                // cursor lands on an empty line rather than the next one.
                let whole_lines = r.from() == text.line_start(text.line_of(r.from()))
                    && to > r.from()
                    && text.char(to - 1) == Some('\n');
                if whole_lines {
                    to -= 1;
                }
                Some((r.from(), to, String::new()))
            })
            .collect();
        self.edit_ranges(edits);
        self.begin_change();
        self.mode = Mode::Insert;
    }

    pub(super) fn replace_chars(&mut self, ch: char) {
        let edits = self
            .selection
            .ranges()
            .iter()
            .map(|r| {
                let replaced: String = self
                    .text
                    .slice(r.from(), r.to())
                    .chars()
                    .map(|c| if c == '\n' && ch != '\n' { c } else { ch })
                    .collect();
                Some((r.from(), r.to(), replaced))
            })
            .collect();
        self.edit_ranges(edits);
    }

    pub(super) fn switch_case(&mut self, f: impl Fn(&str) -> String) {
        let edits = self
            .selection
            .ranges()
            .iter()
            .map(|r| Some((r.from(), r.to(), f(&self.text.slice(r.from(), r.to())))))
            .collect();
        self.edit_ranges(edits);
    }

    // ── Insert mode edits ────────────────────────────────────────────────

    pub(super) fn insert_text(&mut self, s: &str) {
        let changes = self
            .selection
            .ranges()
            .iter()
            .map(|r| Change::new(r.head, r.head, s))
            .collect();
        self.apply(ChangeSet::new(changes));
    }

    /// The indentation a new line after `pos`'s line (up to `pos`) gets.
    fn auto_indent(&self, pos: usize) -> String {
        let line = self.text.line_of(pos);
        let before = self.text.slice(self.text.line_start(line), pos);
        let mut indent: String = before
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .collect();
        let trimmed = before.trim_end();
        if trimmed.ends_with(':') || trimmed.ends_with(['(', '[', '{']) {
            indent.push_str(&self.options.indent_unit);
        }
        indent
    }

    pub(super) fn insert_newline(&mut self) {
        let changes = self
            .selection
            .ranges()
            .iter()
            .map(|r| Change::new(r.head, r.head, format!("\n{}", self.auto_indent(r.head))))
            .collect();
        self.apply(ChangeSet::new(changes));
    }

    fn delete_before_heads(&mut self, start_of: impl Fn(&Text, usize) -> usize) {
        let changes = self
            .selection
            .ranges()
            .iter()
            .map(|r| Change::new(start_of(&self.text, r.head), r.head, ""))
            .collect();
        self.apply(ChangeSet::new(changes));
    }

    fn delete_after_heads(&mut self, end_of: impl Fn(&Text, usize) -> usize) {
        let changes = self
            .selection
            .ranges()
            .iter()
            .map(|r| Change::new(r.head, end_of(&self.text, r.head), ""))
            .collect();
        self.apply(ChangeSet::new(changes));
    }

    pub(super) fn delete_char(&mut self, dir: Direction) {
        match dir {
            Direction::Backward => self.delete_before_heads(|_, p| p.saturating_sub(1)),
            Direction::Forward => self.delete_after_heads(|t, p| (p + 1).min(t.len())),
        }
    }

    pub(super) fn delete_word_backward(&mut self) {
        self.delete_before_heads(|t, p| {
            let chars = t.chars();
            let mut i = p;
            while i > 0 && categorize(chars[i - 1]) == CharCategory::Whitespace {
                i -= 1;
            }
            if i > 0 {
                let cat = categorize(chars[i - 1]);
                if cat == CharCategory::Eol {
                    return if i == p { i - 1 } else { i };
                }
                while i > 0 && categorize(chars[i - 1]) == cat {
                    i -= 1;
                }
            }
            i
        });
    }

    pub(super) fn delete_word_forward(&mut self) {
        self.delete_after_heads(|t, p| {
            let chars = t.chars();
            let mut i = p;
            while i < chars.len() && categorize(chars[i]) == CharCategory::Whitespace {
                i += 1;
            }
            if i < chars.len() {
                let cat = categorize(chars[i]);
                if cat == CharCategory::Eol {
                    return if i == p { i + 1 } else { i };
                }
                while i < chars.len() && categorize(chars[i]) == cat {
                    i += 1;
                }
            }
            i
        });
    }

    pub(super) fn kill_to_line_start(&mut self) {
        self.delete_before_heads(|t, p| {
            let start = t.line_start(t.line_of(p));
            if start == p {
                p.saturating_sub(1)
            } else {
                start
            }
        });
    }

    pub(super) fn kill_to_line_end(&mut self) {
        self.delete_after_heads(|t, p| {
            let end = t.line_end(t.line_of(p));
            if end == p {
                (p + 1).min(t.len())
            } else {
                end
            }
        });
    }

    pub(super) fn open_line(&mut self, below: bool, n: usize) {
        let text = &self.text;
        let mut changes = Vec::new();
        let mut cursors: Vec<(usize, usize)> = Vec::new(); // (pre-edit pos, offset into insert)
        for r in self.selection.ranges() {
            let (first, last) = range_lines(text, *r);
            if below {
                let pos = text.line_end(last);
                let indent = self.auto_indent(pos);
                let unit = format!("\n{indent}");
                let len = unit.chars().count();
                changes.push(Change::new(pos, pos, unit.repeat(n)));
                cursors.extend((0..n).map(|k| (pos, k * len + len)));
            } else {
                let pos = text.line_start(first);
                let indent = text.leading_whitespace(first);
                let unit = format!("{indent}\n");
                let len = unit.chars().count();
                changes.push(Change::new(pos, pos, unit.repeat(n)));
                let indent_len = indent.chars().count();
                cursors.extend((0..n).map(|k| (pos, k * len + indent_len)));
            }
        }
        let cs = ChangeSet::new(changes);
        let ranges = cursors
            .iter()
            .map(|(pos, offset)| {
                let p = cs.map_pos(*pos, Assoc::Before) + offset;
                Range::new(p, p)
            })
            .collect();
        let selection = Selection::new(ranges, 0);
        self.apply_with_selection(cs, selection);
        self.begin_change();
        self.mode = Mode::Insert;
    }

    pub(super) fn add_newlines(&mut self, dir: Direction, n: usize) {
        let text = &self.text;
        let mut lines = BTreeSet::new();
        for r in self.selection.ranges() {
            let (first, last) = range_lines(text, *r);
            lines.insert(if dir == Direction::Forward {
                last
            } else {
                first
            });
        }
        let changes = lines
            .iter()
            .map(|&line| {
                let pos = if dir == Direction::Forward {
                    text.line_end(line)
                } else {
                    text.line_start(line)
                };
                Change::new(pos, pos, "\n".repeat(n))
            })
            .collect();
        let cs = ChangeSet::new(changes);
        let assoc = if dir == Direction::Forward {
            Assoc::Before
        } else {
            Assoc::After
        };
        let selection = self
            .selection
            .transform(|r| Range::new(cs.map_pos(r.anchor, assoc), cs.map_pos(r.head, assoc)));
        self.apply_with_selection(cs, selection);
    }

    // ── Line-wise edits ──────────────────────────────────────────────────

    pub(super) fn indent(&mut self, n: usize) {
        let unit = self.options.indent_unit.repeat(n);
        let changes = self
            .selected_lines()
            .into_iter()
            .filter(|&l| !self.text.is_blank_line(l))
            .map(|l| {
                let pos = self.text.line_start(l);
                Change::new(pos, pos, unit.clone())
            })
            .collect();
        self.apply(ChangeSet::new(changes));
    }

    pub(super) fn unindent(&mut self, n: usize) {
        let width = if self.options.indent_unit.starts_with('\t') {
            4
        } else {
            self.options.indent_unit.chars().count().max(1)
        };
        let changes = self
            .selected_lines()
            .into_iter()
            .map(|l| {
                let start = self.text.line_start(l);
                let end = self.text.line_end(l);
                let mut pos = start;
                for _ in 0..n {
                    if self.text.char(pos) == Some('\t') {
                        pos += 1;
                        continue;
                    }
                    let mut spaces = 0;
                    while spaces < width && pos < end && self.text.char(pos) == Some(' ') {
                        pos += 1;
                        spaces += 1;
                    }
                }
                Change::new(start, pos, "")
            })
            .collect();
        self.apply(ChangeSet::new(changes));
    }

    pub(super) fn join_selections(&mut self, select_space: bool) {
        let text = &self.text;
        let mut lines = BTreeSet::new();
        for r in self.selection.ranges() {
            let (first, mut last) = range_lines(text, *r);
            if first == last {
                last = first + 1;
            }
            lines.extend(first..last);
        }
        let changes: Vec<Change> = lines
            .into_iter()
            .filter(|&l| l + 1 < text.line_count())
            .map(|l| {
                let mut start = text.line_end(l);
                while start > text.line_start(l) && matches!(text.char(start - 1), Some(' ' | '\t'))
                {
                    start -= 1;
                }
                let end = text.first_non_whitespace(l + 1);
                let next_blank = end == text.line_end(l + 1);
                let sep = if next_blank || start == text.line_start(l) {
                    ""
                } else {
                    " "
                };
                Change::new(start, end, sep)
            })
            .collect();
        let cs = ChangeSet::new(changes);
        if select_space {
            let spaces: Vec<Range> = cs
                .changes()
                .iter()
                .filter(|c| !c.insert.is_empty())
                .map(|c| {
                    let p = cs.map_pos(c.from, Assoc::Before);
                    Range::new(p, p + 1)
                })
                .collect();
            if !spaces.is_empty() {
                let primary = spaces.len() - 1;
                self.apply_with_selection(cs, Selection::new(spaces, primary));
                return;
            }
        }
        self.apply(cs);
    }

    pub(super) fn toggle_comments(&mut self) {
        let token = self.options.comment_token.clone();
        let text = &self.text;
        let lines: Vec<usize> = self
            .selected_lines()
            .into_iter()
            .filter(|&l| !text.is_blank_line(l))
            .collect();
        if lines.is_empty() {
            return;
        }
        let token_len = token.chars().count();
        let starts_with_token = |l: usize| {
            let p = text.first_non_whitespace(l);
            text.slice(p, p + token_len) == token
        };
        let changes = if lines.iter().all(|&l| starts_with_token(l)) {
            lines
                .iter()
                .map(|&l| {
                    let p = text.first_non_whitespace(l);
                    let mut end = p + token_len;
                    if text.char(end) == Some(' ') {
                        end += 1;
                    }
                    Change::new(p, end, "")
                })
                .collect()
        } else {
            let col = lines
                .iter()
                .map(|&l| text.first_non_whitespace(l) - text.line_start(l))
                .min()
                .unwrap_or(0);
            lines
                .iter()
                .map(|&l| {
                    let p = text.line_start(l) + col;
                    Change::new(p, p, format!("{token} "))
                })
                .collect()
        };
        self.apply(ChangeSet::new(changes));
    }

    pub(super) fn increment(&mut self, delta: i64) {
        let text = &self.text;
        let mut failed = false;
        let edits = self
            .selection
            .ranges()
            .iter()
            .map(|r| {
                let (from, to) = number_at(text, r.cursor())?;
                let old: i64 = text.slice(from, to).parse().ok()?;
                let Some(new) = old.checked_add(delta) else {
                    failed = true;
                    return None;
                };
                Some((from, to, new.to_string()))
            })
            .collect();
        if failed {
            self.error("Number out of range");
        }
        self.edit_ranges(edits);
    }

    // ── Surround and text objects ────────────────────────────────────────

    pub(super) fn surround_add(&mut self, ch: char) {
        let (open, close) = textobject::pair_for(ch).unwrap_or((ch, ch));
        let mut changes = Vec::new();
        for r in self.selection.ranges() {
            changes.push(Change::new(r.from(), r.from(), open.to_string()));
            changes.push(Change::new(r.to(), r.to(), close.to_string()));
        }
        let cs = ChangeSet::new(changes);
        let selection = self.selection.transform(|r| {
            let from = cs.map_pos(r.from(), Assoc::Before);
            let to = cs.map_pos(r.to(), Assoc::After);
            if r.is_forward() {
                Range::new(from, to)
            } else {
                Range::new(to, from)
            }
        });
        self.apply_with_selection(cs, selection);
    }

    fn surround_pairs(&mut self, ch: char, n: usize) -> Option<Vec<(usize, usize)>> {
        let text = &self.text;
        let pairs: Option<Vec<(usize, usize)>> = self
            .selection
            .ranges()
            .iter()
            .map(|r| {
                let pos = r.cursor();
                if ch == 'm' {
                    textobject::closest_pair(text, pos, n)
                } else {
                    let (open, close) = textobject::pair_for(ch).unwrap_or((ch, ch));
                    textobject::find_pair(text, pos, open, close, n)
                }
            })
            .collect();
        if pairs.is_none() {
            self.error("Surround pair not found around all cursors");
        }
        pairs
    }

    pub(super) fn surround_delete(&mut self, ch: char, n: usize) {
        let Some(pairs) = self.surround_pairs(ch, n) else {
            return;
        };
        let changes = pairs
            .iter()
            .flat_map(|(o, c)| [Change::new(*o, o + 1, ""), Change::new(*c, c + 1, "")])
            .collect();
        self.apply(ChangeSet::new(changes));
    }

    pub(super) fn surround_replace(&mut self, from: char, to: char, n: usize) {
        let Some(pairs) = self.surround_pairs(from, n) else {
            return;
        };
        let (open, close) = textobject::pair_for(to).unwrap_or((to, to));
        let changes = pairs
            .iter()
            .flat_map(|(o, c)| {
                [
                    Change::new(*o, o + 1, open.to_string()),
                    Change::new(*c, c + 1, close.to_string()),
                ]
            })
            .collect();
        self.apply(ChangeSet::new(changes));
    }

    pub(super) fn select_textobject(&mut self, key: char, kind: ObjectKind, n: usize) {
        let extend = self.mode == Mode::Select;
        let text = &self.text;
        self.selection =
            self.selection
                .transform(|r| match textobject::select(text, r, key, kind, n) {
                    Some(obj) if extend => r.merge(obj),
                    Some(obj) => obj,
                    None => r,
                });
    }

    /// `A-o`: grow each selection to the bracket or quote pair around it,
    /// inside first, then around, then the next pair out.
    pub(super) fn expand_selection(&mut self) {
        let text = &self.text;
        let expanded = self.selection.transform(|r| {
            let mut probe = r.from();
            for _ in 0..64 {
                let Some((o, c)) = textobject::closest_pair(text, probe, 1) else {
                    break;
                };
                for (from, to) in [(o + 1, c), (o, c + 1)] {
                    let contains = from <= r.from() && r.to() <= to;
                    if contains && (from, to) != (r.from(), r.to()) {
                        return Range::new(from, to);
                    }
                }
                if o == 0 {
                    break;
                }
                probe = o - 1;
            }
            r
        });
        if expanded != self.selection {
            self.expand_stack.push(self.selection.clone());
            self.selection = expanded;
        }
    }

    pub(super) fn shrink_selection(&mut self) {
        if let Some(previous) = self.expand_stack.pop() {
            self.selection = previous.clamp(self.text.len());
        }
    }

    // ── Selection manipulation ───────────────────────────────────────────

    pub(super) fn extend_line_below(&mut self, n: usize) {
        let text = &self.text;
        let last_line = text.line_count() - 1;
        self.selection = self.selection.transform(|r| {
            let (first, last) = range_lines(text, r);
            let start = text.line_start(first);
            let full =
                r.from() == start && r.to() == text.line_end_inclusive(last) && !r.is_empty();
            let grow = if full { n } else { n - 1 };
            let end = text.line_end_inclusive((last + grow).min(last_line));
            Range::new(start, end)
        });
    }

    pub(super) fn extend_to_line_bounds(&mut self) {
        let text = &self.text;
        self.selection = self.selection.transform(|r| {
            let (first, last) = range_lines(text, r);
            let (start, end) = (text.line_start(first), text.line_end_inclusive(last));
            if r.is_forward() {
                Range::new(start, end)
            } else {
                Range::new(end, start)
            }
        });
    }

    pub(super) fn shrink_to_line_bounds(&mut self) {
        let text = &self.text;
        self.selection = self.selection.transform(|r| {
            let mut from = r.from();
            let line = text.line_of(from);
            if from != text.line_start(line) {
                from = text.line_end_inclusive(line);
            }
            let mut to = r.to();
            let to_line = text.line_of(to);
            if to != text.line_start(to_line) && to != text.len() {
                to = text.line_start(to_line);
            }
            if from >= to {
                return r;
            }
            if r.is_forward() {
                Range::new(from, to)
            } else {
                Range::new(to, from)
            }
        });
    }

    pub(super) fn split_on_newline(&mut self) {
        let text = &self.text;
        let mut ranges = Vec::new();
        let mut primary = 0;
        for (i, r) in self.selection.ranges().iter().enumerate() {
            if i == self.selection.primary_index() {
                primary = ranges.len();
            }
            let before = ranges.len();
            let mut start = r.from();
            for p in r.from()..r.to() {
                if text.char(p) == Some('\n') {
                    if p > start {
                        ranges.push(Range::new(start, p));
                    }
                    start = p + 1;
                }
            }
            if r.to() > start {
                ranges.push(Range::new(start, r.to()));
            }
            if ranges.len() == before {
                ranges.push(*r);
            }
        }
        self.selection = Selection::new(ranges, primary);
    }

    pub(super) fn merge_selections(&mut self) {
        let ranges = self.selection.ranges();
        let from = ranges.first().map_or(0, Range::from);
        let to = ranges.last().map_or(0, Range::to);
        self.selection = Selection::single(Range::new(from, to));
    }

    pub(super) fn merge_consecutive_selections(&mut self) {
        let mut merged: Vec<Range> = Vec::new();
        for r in self.selection.ranges() {
            match merged.last_mut() {
                Some(last) if last.to() == r.from() => *last = last.merge(*r),
                _ => merged.push(*r),
            }
        }
        self.selection = Selection::new(merged, 0);
    }

    pub(super) fn align_selections(&mut self) {
        let text = &self.text;
        let ranges = self.selection.ranges();
        let lines: BTreeSet<usize> = ranges.iter().map(|r| text.line_of(r.from())).collect();
        if lines.len() != ranges.len() {
            self.error("Align needs each selection on its own line");
            return;
        }
        let max_col = ranges
            .iter()
            .map(|r| text.line_col(r.from()).1)
            .max()
            .unwrap_or(0);
        let changes = ranges
            .iter()
            .map(|r| {
                let pad = max_col - text.line_col(r.from()).1;
                Change::new(r.from(), r.from(), " ".repeat(pad))
            })
            .collect();
        let cs = ChangeSet::new(changes);
        let selection = self.selection.transform(|r| {
            Range::new(
                cs.map_pos(r.anchor, Assoc::After),
                cs.map_pos(r.head, Assoc::After),
            )
        });
        self.apply_with_selection(cs, selection);
    }

    pub(super) fn trim_selections(&mut self) {
        let text = &self.text;
        let ranges: Vec<Range> = self
            .selection
            .ranges()
            .iter()
            .filter_map(|r| {
                let mut from = r.from();
                let mut to = r.to();
                while from < to && text.char(from).is_some_and(char::is_whitespace) {
                    from += 1;
                }
                while to > from && text.char(to - 1).is_some_and(char::is_whitespace) {
                    to -= 1;
                }
                (from < to).then(|| {
                    if r.is_forward() {
                        Range::new(from, to)
                    } else {
                        Range::new(to, from)
                    }
                })
            })
            .collect();
        if !ranges.is_empty() {
            let primary = self.selection.primary_index().min(ranges.len() - 1);
            self.selection = Selection::new(ranges, primary);
        }
    }

    pub(super) fn copy_selection_on_line(&mut self, dir: Direction, n: usize) {
        let text = &self.text;
        let line_count = text.line_count();
        let mut ranges = self.selection.ranges().to_vec();
        let mut primary = self.selection.primary_index();
        for (i, r) in self.selection.ranges().iter().enumerate() {
            let (a_line, a_col) = text.line_col(r.anchor);
            let (h_line, h_col) = text.line_col(r.head);
            let mut added = 0;
            let mut offset = 1;
            while added < n && offset < line_count {
                let shift = |line: usize| match dir {
                    Direction::Forward => Some(line + offset).filter(|l| *l < line_count),
                    Direction::Backward => line.checked_sub(offset),
                };
                let (Some(al), Some(hl)) = (shift(a_line), shift(h_line)) else {
                    break;
                };
                offset += 1;
                let fits =
                    |line: usize, col: usize| text.line_start(line) + col <= text.line_end(line);
                if fits(al, a_col) && fits(hl, h_col) {
                    ranges.push(Range::new(
                        text.line_start(al) + a_col,
                        text.line_start(hl) + h_col,
                    ));
                    added += 1;
                    if i == self.selection.primary_index() {
                        primary = ranges.len() - 1;
                    }
                }
            }
        }
        self.selection = Selection::new(ranges, primary);
    }

    pub(super) fn rotate_primary(&mut self, dir: Direction, n: usize) {
        let len = self.selection.len();
        let index = self.selection.primary_index();
        let next = match dir {
            Direction::Forward => (index + n) % len,
            Direction::Backward => (index + len - n % len) % len,
        };
        self.selection = self.selection.clone().with_primary(next);
    }

    pub(super) fn rotate_contents(&mut self, dir: Direction) {
        let mut values = self.fragments();
        if values.len() < 2 {
            return;
        }
        match dir {
            Direction::Forward => values.rotate_right(1),
            Direction::Backward => values.rotate_left(1),
        }
        let edits = self
            .selection
            .ranges()
            .iter()
            .zip(values)
            .map(|(r, v)| Some((r.from(), r.to(), v)))
            .collect();
        self.edit_ranges(edits);
    }

    // ── Search and regex selection ───────────────────────────────────────

    /// The next match after (or before) `range`, wrapping around the file.
    pub(super) fn find_match(
        &self,
        re: &Regex,
        range: Range,
        dir: Direction,
    ) -> Option<(Range, bool)> {
        let hay = Haystack::new(&self.text);
        let all = hay.matches(re, 0, self.text.len());
        let found = match dir {
            Direction::Forward => all
                .iter()
                .find(|(s, _)| *s >= range.to())
                .map(|m| (*m, false))
                .or_else(|| all.first().map(|m| (*m, true))),
            Direction::Backward => all
                .iter()
                .rev()
                .find(|(_, e)| *e <= range.from())
                .map(|m| (*m, false))
                .or_else(|| all.last().map(|m| (*m, true))),
        };
        found.map(|((s, e), wrapped)| (Range::new(s, e), wrapped))
    }

    /// Select the next match; `add` keeps the other selections (Select mode).
    pub(super) fn search_next(&mut self, dir: Direction, n: usize, add: bool) {
        let reg = self.register.take().unwrap_or('/');
        let Some(pattern) = self.read_register(reg).last().cloned() else {
            self.error(format!("Register [{reg}] has no search pattern"));
            return;
        };
        let re = match compile_regex(&pattern) {
            Ok(re) => re,
            Err(e) => return self.error(format!("Invalid regex: {e}")),
        };
        self.push_jump();
        let mut wrapped_any = false;
        for _ in 0..n {
            let Some((range, wrapped)) = self.find_match(&re, self.selection.primary(), dir) else {
                self.error(format!("Pattern not found: {pattern}"));
                return;
            };
            wrapped_any |= wrapped;
            self.selection = if add {
                let mut ranges = self.selection.ranges().to_vec();
                ranges.push(range);
                let primary = ranges.len() - 1;
                Selection::new(ranges, primary)
            } else {
                replace_primary(&self.selection, range)
            };
        }
        if wrapped_any {
            self.info("Wrapped around document");
        }
    }

    pub(super) fn search_selection(&mut self, detect_word_boundaries: bool) {
        let text = &self.text;
        let mut patterns: Vec<String> = Vec::new();
        for r in self.selection.ranges() {
            let mut pattern = regex::escape(&text.slice(r.from(), r.to()));
            if detect_word_boundaries {
                let starts_word = text.char(r.from()).is_some_and(is_word_char)
                    && (r.from() == 0 || !text.char(r.from() - 1).is_some_and(is_word_char));
                let ends_word = r.to() > 0
                    && text.char(r.to() - 1).is_some_and(is_word_char)
                    && !text.char(r.to()).is_some_and(is_word_char);
                if starts_word {
                    pattern.insert_str(0, "\\b");
                }
                if ends_word {
                    pattern.push_str("\\b");
                }
            }
            if !patterns.contains(&pattern) {
                patterns.push(pattern);
            }
        }
        let pattern = patterns.join("|");
        let reg = self.register.take().unwrap_or('/');
        self.registers.insert(reg, vec![pattern.clone()]);
        self.info(format!("register '{reg}' set to '{pattern}'"));
    }

    pub(super) fn select_regex(&mut self, pattern: &str, split: bool) {
        if pattern.is_empty() {
            return;
        }
        let re = match compile_regex(pattern) {
            Ok(re) => re,
            Err(e) => return self.error(format!("Invalid regex: {e}")),
        };
        let hay = Haystack::new(&self.text);
        let mut ranges = Vec::new();
        let mut primary = 0;
        for (i, r) in self.selection.ranges().iter().enumerate() {
            if i == self.selection.primary_index() {
                primary = ranges.len();
            }
            let matches = hay.matches(&re, r.from(), r.to());
            if split {
                let mut start = r.from();
                for (s, e) in matches {
                    if s > start {
                        ranges.push(Range::new(start, s));
                    }
                    start = e;
                }
                if r.to() > start {
                    ranges.push(Range::new(start, r.to()));
                }
            } else {
                ranges.extend(matches.into_iter().map(|(s, e)| Range::new(s, e)));
            }
        }
        if ranges.is_empty() {
            self.error("Nothing selected");
            return;
        }
        let primary = primary.min(ranges.len() - 1);
        self.selection = Selection::new(ranges, primary);
    }

    pub(super) fn keep_selections(&mut self, pattern: &str, remove: bool) {
        let re = match compile_regex(pattern) {
            Ok(re) => re,
            Err(e) => return self.error(format!("Invalid regex: {e}")),
        };
        let primary = self.selection.primary();
        let kept: Vec<Range> = self
            .selection
            .ranges()
            .iter()
            .filter(|r| re.is_match(&self.text.slice(r.from(), r.to())) != remove)
            .copied()
            .collect();
        if kept.is_empty() {
            self.error("No selections remaining");
            return;
        }
        let index = kept.iter().position(|r| *r == primary).unwrap_or(0);
        self.selection = Selection::new(kept, index);
    }

    // ── Command line ─────────────────────────────────────────────────────

    pub(super) fn run_command_line(&mut self, input: &str) {
        let mut parts = input.split_whitespace();
        let Some(name) = parts.next() else {
            return;
        };
        let args: Vec<String> = parts.map(str::to_owned).collect();
        if let Ok(line) = name.parse::<usize>() {
            self.goto_line_number(line);
            return;
        }
        match name {
            "goto" | "g" => match args.first().and_then(|a| a.parse::<usize>().ok()) {
                Some(line) => self.goto_line_number(line),
                None => self.error("Usage: :goto <line>"),
            },
            "sort" => self.sort(false),
            "rsort" => self.sort(true),
            "undo" | "u" => {
                self.run_named("undo", 1, false);
            }
            "redo" | "r" => {
                self.run_named("redo", 1, false);
            }
            "clipboard-yank" | "primary-clipboard-yank" => self.yank_to('+', false),
            "clipboard-yank-join" | "primary-clipboard-yank-join" => {
                let joined = self
                    .fragments()
                    .join(args.first().map_or("\n", String::as_str));
                self.write_register('+', vec![joined]);
            }
            "clipboard-paste-after" | "primary-clipboard-paste-after" => {
                self.paste_from('+', false, 1)
            }
            "clipboard-paste-before" | "primary-clipboard-paste-before" => {
                self.paste_from('+', true, 1)
            }
            "clipboard-paste-replace" | "primary-clipboard-paste-replace" => {
                self.replace_with_register('+', 1)
            }
            "yank-join" => {
                let joined = self
                    .fragments()
                    .join(args.first().map_or("\n", String::as_str));
                let reg = self.register.take().unwrap_or('"');
                self.write_register(reg, vec![joined]);
            }
            "echo" => self.info(args.join(" ")),
            _ => self.effects.push(Effect::Command {
                name: name.to_owned(),
                args,
            }),
        }
    }

    fn goto_line_number(&mut self, line: usize) {
        self.push_jump();
        let line = line.saturating_sub(1).min(self.text.line_count() - 1);
        let pos = self.text.first_non_whitespace(line);
        let extend = self.mode == Mode::Select;
        self.goto_pos(pos, extend);
    }

    fn sort(&mut self, reverse: bool) {
        if self.selection.len() == 1 {
            // One selection: sort the lines inside it.
            let r = self.selection.primary();
            let (first, last) = range_lines(&self.text, r);
            let (start, end) = (self.text.line_start(first), self.text.line_end(last));
            let mut lines: Vec<String> = (first..=last).map(|l| self.text.line(l)).collect();
            lines.sort();
            if reverse {
                lines.reverse();
            }
            self.edit_ranges(vec![Some((start, end, lines.join("\n")))]);
            return;
        }
        let mut values = self.fragments();
        values.sort();
        if reverse {
            values.reverse();
        }
        let edits = self
            .selection
            .ranges()
            .iter()
            .zip(values)
            .map(|(r, v)| Some((r.from(), r.to(), v)))
            .collect();
        self.edit_ranges(edits);
    }

    // ── Shell ────────────────────────────────────────────────────────────

    /// Finish a [`super::engine::ShellRequest`] with one output per selection.
    pub(crate) fn finish_shell(
        &mut self,
        kind: ShellKind,
        outputs: Vec<ShellOutput>,
    ) -> Vec<Effect> {
        if outputs.len() != self.selection.len() {
            self.error("Shell output does not match the selections");
            return std::mem::take(&mut self.effects);
        }
        let fragments = self.fragments();
        let ranges = self.selection.ranges().to_vec();
        match kind {
            ShellKind::PipeTo => {}
            ShellKind::Keep => {
                let kept: Vec<Range> = ranges
                    .iter()
                    .zip(&outputs)
                    .filter(|(_, o)| o.success)
                    .map(|(r, _)| *r)
                    .collect();
                if kept.is_empty() {
                    self.error("No selections remaining");
                } else {
                    self.selection = Selection::new(kept, 0);
                }
            }
            ShellKind::Pipe | ShellKind::InsertOutput | ShellKind::AppendOutput => {
                let edits = ranges
                    .iter()
                    .zip(&outputs)
                    .zip(&fragments)
                    .map(|((r, o), input)| {
                        let mut out = o.output.clone();
                        if kind == ShellKind::Pipe && !input.ends_with('\n') && out.ends_with('\n')
                        {
                            out.pop();
                        }
                        let (from, to) = match kind {
                            ShellKind::Pipe => (r.from(), r.to()),
                            ShellKind::InsertOutput => (r.from(), r.from()),
                            _ => (r.to(), r.to()),
                        };
                        Some((from, to, out))
                    })
                    .collect();
                self.edit_ranges(edits);
            }
        }
        self.commit_change();
        self.selection = self.selection.min_width(&self.text);
        std::mem::take(&mut self.effects)
    }
}

/// First and last line a range touches. An exclusive end at a line start
/// does not touch that line.
pub(super) fn range_lines(text: &Text, r: Range) -> (usize, usize) {
    let first = text.line_of(r.from());
    let last = if r.to() > r.from() {
        text.line_of(r.to() - 1)
    } else {
        first
    };
    (first, last.max(first))
}

/// The decimal number under or after `pos` on its line, with its sign.
fn number_at(text: &Text, pos: usize) -> Option<(usize, usize)> {
    let line = text.line_of(pos);
    let (start, end) = (text.line_start(line), text.line_end(line));
    let is_digit = |p: usize| text.char(p).is_some_and(|c| c.is_ascii_digit());
    let mut from = pos.min(end);
    if is_digit(from) {
        while from > start && is_digit(from - 1) {
            from -= 1;
        }
    } else {
        while from < end && !is_digit(from) {
            from += 1;
        }
        if from == end {
            return None;
        }
    }
    let mut to = from;
    while to < end && is_digit(to) {
        to += 1;
    }
    let negative = from > start
        && text.char(from - 1) == Some('-')
        && !(from - 1 > start && text.char(from - 2).is_some_and(is_word_char));
    if negative {
        from -= 1;
    }
    Some((from, to))
}
