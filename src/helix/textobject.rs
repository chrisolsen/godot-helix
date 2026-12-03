//! Text objects for `mi`/`ma`, plus bracket matching and pair search.

use super::selection::Range;
use super::text::{categorize, CharCategory, Text};

const PAIRS: &[(char, char)] = &[('(', ')'), ('[', ']'), ('{', '}'), ('<', '>')];
const QUOTES: &[char] = &['"', '\'', '`'];

/// The (open, close) pair a delimiter char belongs to.
pub(crate) fn pair_for(ch: char) -> Option<(char, char)> {
    if QUOTES.contains(&ch) {
        return Some((ch, ch));
    }
    PAIRS
        .iter()
        .copied()
        .find(|(open, close)| *open == ch || *close == ch)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ObjectKind {
    Inside,
    Around,
}

/// Select the text object named by `key` around the range's cursor.
pub(crate) fn select(
    text: &Text,
    range: Range,
    key: char,
    kind: ObjectKind,
    count: usize,
) -> Option<Range> {
    let pos = range.cursor();
    match key {
        'w' => word(text, pos, kind, false),
        'W' => word(text, pos, kind, true),
        'p' => paragraph(text, pos, kind),
        'm' => closest_pair(text, pos, count).map(|(o, c)| pair_range(o, c, kind)),
        ch => {
            let (open, close) = pair_for(ch)?;
            find_pair(text, pos, open, close, count).map(|(o, c)| pair_range(o, c, kind))
        }
    }
}

fn pair_range(open: usize, close: usize, kind: ObjectKind) -> Range {
    match kind {
        ObjectKind::Inside => Range::new(open + 1, close),
        ObjectKind::Around => Range::new(open, close + 1),
    }
}

fn word(text: &Text, pos: usize, kind: ObjectKind, long: bool) -> Option<Range> {
    let chars = text.chars();
    let ch = *chars.get(pos)?;
    let cat_of = |c: char| match categorize(c) {
        CharCategory::Punctuation if long => CharCategory::Word,
        other => other,
    };
    let cat = cat_of(ch);
    if cat == CharCategory::Eol {
        return None;
    }
    let mut start = pos;
    while start > 0 && cat_of(chars[start - 1]) == cat {
        start -= 1;
    }
    let mut end = pos + 1;
    while end < chars.len() && cat_of(chars[end]) == cat {
        end += 1;
    }
    if kind == ObjectKind::Around && cat != CharCategory::Whitespace {
        let is_space = |c: char| categorize(c) == CharCategory::Whitespace;
        let trailing_end = {
            let mut e = end;
            while e < chars.len() && is_space(chars[e]) {
                e += 1;
            }
            e
        };
        if trailing_end > end {
            end = trailing_end;
        } else {
            while start > 0 && is_space(chars[start - 1]) {
                start -= 1;
            }
        }
    }
    Some(Range::new(start, end))
}

fn paragraph(text: &Text, pos: usize, kind: ObjectKind) -> Option<Range> {
    let last = text.line_count() - 1;
    let line = text.line_of(pos);
    let blank = text.is_blank_line(line);
    let mut first = line;
    while first > 0 && text.is_blank_line(first - 1) == blank {
        first -= 1;
    }
    let mut end_line = line;
    while end_line < last && text.is_blank_line(end_line + 1) == blank {
        end_line += 1;
    }
    if kind == ObjectKind::Around && !blank {
        while end_line < last && text.is_blank_line(end_line + 1) {
            end_line += 1;
        }
    }
    Some(Range::new(
        text.line_start(first),
        text.line_end_inclusive(end_line),
    ))
}

/// The `count`th enclosing `open`..`close` around `pos`, as char offsets of
/// the two delimiters.
pub(crate) fn find_pair(
    text: &Text,
    pos: usize,
    open: char,
    close: char,
    count: usize,
) -> Option<(usize, usize)> {
    if open == close {
        return find_quote(text, pos, open);
    }
    let chars = text.chars();
    let mut open_pos = find_open(chars, pos, open, close)?;
    for _ in 1..count.max(1) {
        open_pos = scan_open(chars, open_pos, open, close)?;
    }
    let close_pos = find_close(chars, open_pos, open, close)?;
    Some((open_pos, close_pos))
}

fn find_open(chars: &[char], pos: usize, open: char, close: char) -> Option<usize> {
    if chars.get(pos) == Some(&open) {
        return Some(pos);
    }
    scan_open(chars, pos, open, close)
}

/// The unmatched `open` before `before` (exclusive).
fn scan_open(chars: &[char], before: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = before.min(chars.len());
    while i > 0 {
        i -= 1;
        let c = chars[i];
        if c == close {
            depth += 1;
        } else if c == open {
            if depth == 0 {
                return Some(i);
            }
            depth -= 1;
        }
    }
    None
}

fn find_close(chars: &[char], open_pos: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0usize;
    for (i, &c) in chars.iter().enumerate().skip(open_pos + 1) {
        if c == open {
            depth += 1;
        } else if c == close {
            if depth == 0 {
                return Some(i);
            }
            depth -= 1;
        }
    }
    None
}

fn find_quote(text: &Text, pos: usize, quote: char) -> Option<(usize, usize)> {
    let line = text.line_of(pos);
    let start = text.line_start(line);
    let end = text.line_end(line);
    let quotes: Vec<usize> = (start..end)
        .filter(|&i| text.char(i) == Some(quote))
        .collect();
    // Pair quotes in order along the line and take the pair holding `pos`.
    let pairs = || quotes.as_chunks::<2>().0.iter().map(|[o, c]| (*o, *c));
    pairs()
        .find(|(o, c)| *o <= pos && pos <= *c)
        // Cursor between pairs: take the next pair on the line.
        .or_else(|| pairs().find(|(o, _)| *o > pos))
}

/// The smallest pair of any kind around `pos`.
pub(crate) fn closest_pair(text: &Text, pos: usize, count: usize) -> Option<(usize, usize)> {
    PAIRS
        .iter()
        .map(|(o, c)| (*o, *c))
        .chain(QUOTES.iter().map(|q| (*q, *q)))
        .filter_map(|(o, c)| find_pair(text, pos, o, c, count))
        .filter(|(o, c)| *o <= pos && pos <= *c)
        .min_by_key(|(o, c)| c - o)
}

/// `mm`: the bracket matching the one under `pos`.
pub(crate) fn matching_bracket(text: &Text, pos: usize) -> Option<usize> {
    let ch = text.char(pos)?;
    let (open, close) = PAIRS.iter().copied().find(|(o, c)| *o == ch || *c == ch)?;
    let chars = text.chars();
    if ch == open {
        find_close(chars, pos, open, close)
    } else {
        find_open(chars, pos, open, close)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(src: &str, pos: usize, key: char, kind: ObjectKind) -> String {
        let t = Text::new(src);
        let r = select(&t, Range::point(&t, pos), key, kind, 1).expect("object");
        t.slice(r.from(), r.to())
    }

    #[test]
    fn words() {
        assert_eq!(obj("foo bar baz", 5, 'w', ObjectKind::Inside), "bar");
        assert_eq!(obj("foo bar baz", 5, 'w', ObjectKind::Around), "bar ");
        assert_eq!(obj("foo bar", 5, 'w', ObjectKind::Around), " bar");
        assert_eq!(obj("a.b c", 0, 'W', ObjectKind::Inside), "a.b");
    }

    #[test]
    fn nested_brackets() {
        let src = "f(a, (b), c)";
        assert_eq!(obj(src, 6, '(', ObjectKind::Inside), "b");
        assert_eq!(obj(src, 3, '(', ObjectKind::Inside), "a, (b), c");
        assert_eq!(obj(src, 1, ')', ObjectKind::Around), "(a, (b), c)");
        let t = Text::new(src);
        let r = select(&t, Range::point(&t, 6), '(', ObjectKind::Inside, 2).unwrap();
        assert_eq!(t.slice(r.from(), r.to()), "a, (b), c");
        let t = Text::new("[(a)(b)]");
        let r = select(&t, Range::point(&t, 5), '(', ObjectKind::Inside, 2);
        assert!(r.is_none(), "a sibling pair is not an outer pair");
    }

    #[test]
    fn quotes_and_closest() {
        assert_eq!(
            obj("x = \"hi there\"", 7, '"', ObjectKind::Inside),
            "hi there"
        );
        assert_eq!(obj("f([\"a\", b])", 7, 'm', ObjectKind::Inside), "\"a\", b");
        assert_eq!(obj("f([\"a\", b])", 4, 'm', ObjectKind::Inside), "a");
    }

    #[test]
    fn paragraphs() {
        let src = "a\nb\n\nc\n";
        assert_eq!(obj(src, 0, 'p', ObjectKind::Inside), "a\nb\n");
        assert_eq!(obj(src, 0, 'p', ObjectKind::Around), "a\nb\n\n");
    }

    #[test]
    fn match_brackets() {
        let t = Text::new("(a[b])");
        assert_eq!(matching_bracket(&t, 0), Some(5));
        assert_eq!(matching_bracket(&t, 4), Some(2));
        assert_eq!(matching_bracket(&t, 1), None);
    }
}
