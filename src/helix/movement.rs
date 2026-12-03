//! Movements: functions from a range to a new range.

use super::selection::Range;
use super::text::{categorize, CharCategory, Text};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direction {
    Forward,
    Backward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WordTarget {
    NextStart,
    NextEnd,
    PrevStart,
    NextLongStart,
    NextLongEnd,
    PrevLongStart,
}

impl WordTarget {
    const fn is_prev(self) -> bool {
        matches!(self, Self::PrevStart | Self::PrevLongStart)
    }

    const fn is_long(self) -> bool {
        matches!(
            self,
            Self::NextLongStart | Self::NextLongEnd | Self::PrevLongStart
        )
    }
}

fn category(ch: char, long: bool) -> CharCategory {
    match categorize(ch) {
        CharCategory::Punctuation if long => CharCategory::Word,
        other => other,
    }
}

fn is_boundary(a: char, b: char, long: bool) -> bool {
    category(a, long) != category(b, long)
}

fn reached(target: WordTarget, prev: char, next: char) -> bool {
    let long = target.is_long();
    match target {
        WordTarget::NextStart | WordTarget::NextLongStart => {
            is_boundary(prev, next, long) && (next == '\n' || !next.is_whitespace())
        }
        WordTarget::NextEnd
        | WordTarget::NextLongEnd
        | WordTarget::PrevStart
        | WordTarget::PrevLongStart => {
            is_boundary(prev, next, long) && (!prev.is_whitespace() || next == '\n')
        }
    }
}

/// Helix's `move_next_word_start` and friends.
pub(crate) fn word(text: &Text, range: Range, target: WordTarget, count: usize) -> Range {
    let len = text.len();
    let prev = target.is_prev();
    if (prev && range.head == 0) || (!prev && range.head >= len) {
        return range;
    }
    // Block-cursor semantics: start from a one-char range on the cursor.
    let cursor = range.cursor().min(len.saturating_sub(1));
    let mut range = if prev {
        Range::new(cursor + 1, cursor)
    } else {
        Range::new(cursor, cursor + 1)
    };
    for _ in 0..count.max(1) {
        let next = word_step(text, range, target);
        if next == range {
            break;
        }
        range = next;
    }
    range
}

fn word_step(text: &Text, origin: Range, target: WordTarget) -> Range {
    let chars = text.chars();
    let len = chars.len();
    let backward = target.is_prev();
    let mut anchor = origin.anchor;
    let mut head = origin.head;
    // `peek` reads the next char in the motion direction from `head`.
    let peek = |head: usize| -> Option<char> {
        if backward {
            head.checked_sub(1).and_then(|i| chars.get(i).copied())
        } else {
            chars.get(head).copied()
        }
    };
    let advance = |head: &mut usize| {
        if backward {
            *head -= 1;
        } else {
            *head += 1;
        }
    };
    let mut prev_ch = if backward {
        chars.get(head).copied()
    } else {
        head.checked_sub(1).and_then(|i| chars.get(i).copied())
    };
    // Skip any newlines straight after the cursor.
    while let Some(ch) = peek(head) {
        if ch == '\n' {
            prev_ch = Some(ch);
            advance(&mut head);
        } else {
            break;
        }
    }
    if prev_ch == Some('\n') {
        anchor = head;
    }
    let head_start = head;
    while let Some(next_ch) = peek(head) {
        if prev_ch.is_none_or(|p| reached(target, p, next_ch)) {
            if head == head_start {
                anchor = head;
            } else {
                break;
            }
        }
        prev_ch = Some(next_ch);
        advance(&mut head);
    }
    debug_assert!(head <= len);
    Range::new(anchor, head)
}

/// `h`/`l`: move the cursor `count` chars, crossing lines.
pub(crate) fn horizontal(
    text: &Text,
    range: Range,
    dir: Direction,
    count: usize,
    extend: bool,
) -> Range {
    let cursor = range.cursor();
    let pos = match dir {
        Direction::Forward => (cursor + count).min(text.len()),
        Direction::Backward => cursor.saturating_sub(count),
    };
    range.put_cursor(text, pos, extend)
}

/// `j`/`k`: move the cursor `count` lines, keeping the sticky column.
pub(crate) fn vertical(
    text: &Text,
    range: Range,
    dir: Direction,
    count: usize,
    extend: bool,
) -> Range {
    let (line, col) = text.line_col(range.cursor());
    let col = range.sticky_col.unwrap_or(col);
    let target = match dir {
        Direction::Forward => (line + count).min(text.line_count() - 1),
        Direction::Backward => line.saturating_sub(count),
    };
    let pos = text.pos_at(target, col);
    range.put_cursor(text, pos, extend).with_sticky(Some(col))
}

/// Find the `count`th `ch` from the cursor. `inclusive` is `f`/`F`, else `t`/`T`.
pub(crate) fn find_char(
    text: &Text,
    range: Range,
    ch: char,
    dir: Direction,
    inclusive: bool,
    count: usize,
    extend: bool,
) -> Option<Range> {
    let chars = text.chars();
    let cursor = range.cursor();
    let target = match dir {
        Direction::Forward => {
            let start = cursor + if inclusive { 1 } else { 2 };
            let found = chars
                .iter()
                .enumerate()
                .skip(start)
                .filter(|(_, c)| **c == ch)
                .nth(count.max(1) - 1)?
                .0;
            if inclusive {
                found
            } else {
                found - 1
            }
        }
        Direction::Backward => {
            let skip = if inclusive { 1 } else { 2 };
            let end = cursor.checked_sub(skip - 1)?;
            let found = chars[..end.min(chars.len())]
                .iter()
                .enumerate()
                .rev()
                .filter(|(_, c)| **c == ch)
                .nth(count.max(1) - 1)?
                .0;
            if inclusive {
                found
            } else {
                found + 1
            }
        }
    };
    let base = if extend {
        range
    } else {
        Range::point(text, cursor)
    };
    Some(base.put_cursor(text, target, true))
}

/// The last char of `line`'s content, or its start when it is empty.
pub(crate) fn line_last_char(text: &Text, line: usize) -> usize {
    let start = text.line_start(line);
    let end = text.line_end(line);
    if end > start {
        end - 1
    } else {
        start
    }
}

/// Start of the next (`Forward`) or previous paragraph, `count` times.
pub(crate) fn paragraph(
    text: &Text,
    range: Range,
    dir: Direction,
    count: usize,
    extend: bool,
) -> Range {
    let last = text.line_count() - 1;
    let mut line = text.line_of(range.cursor());
    for _ in 0..count.max(1) {
        match dir {
            Direction::Forward => {
                while line < last && text.is_blank_line(line) {
                    line += 1;
                }
                while line < last && !text.is_blank_line(line) {
                    line += 1;
                }
                while line < last && text.is_blank_line(line) {
                    line += 1;
                }
            }
            Direction::Backward => {
                line = line.saturating_sub(1);
                while line > 0 && text.is_blank_line(line) {
                    line -= 1;
                }
                while line > 0 && !text.is_blank_line(line - 1) {
                    line -= 1;
                }
            }
        }
    }
    let target = text.line_start(line);
    if extend {
        range.put_cursor(text, target, true)
    } else {
        let from_line = text.line_of(range.cursor());
        match dir {
            Direction::Forward => Range::new(text.line_start(from_line), target),
            Direction::Backward => Range::new(text.line_end_inclusive(from_line), target),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sel(text: &Text, r: Range) -> String {
        text.slice(r.from(), r.to())
    }

    #[test]
    fn w_selects_word_and_trailing_space() {
        let t = Text::new("foo bar baz");
        let r = word(&t, Range::point(&t, 0), WordTarget::NextStart, 1);
        assert_eq!((r.anchor, r.head), (0, 4));
        let r = word(&t, r, WordTarget::NextStart, 1);
        assert_eq!(sel(&t, r), "bar ");
        let r = word(&t, r, WordTarget::NextStart, 1);
        assert_eq!(sel(&t, r), "baz");
    }

    #[test]
    fn e_then_e_selects_leading_space_and_word() {
        let t = Text::new("foo bar");
        let r = word(&t, Range::point(&t, 0), WordTarget::NextEnd, 1);
        assert_eq!(sel(&t, r), "foo");
        let r = word(&t, r, WordTarget::NextEnd, 1);
        assert_eq!(sel(&t, r), " bar");
    }

    #[test]
    fn b_selects_previous_word_backwards() {
        let t = Text::new("foo bar");
        let r = word(&t, Range::point(&t, 4), WordTarget::PrevStart, 1);
        assert_eq!((r.anchor, r.head), (4, 0));
    }

    #[test]
    fn w_treats_punctuation_as_its_own_word_but_long_does_not() {
        let t = Text::new("ab.c d");
        let r = word(&t, Range::point(&t, 0), WordTarget::NextStart, 1);
        assert_eq!(sel(&t, r), "ab");
        let r = word(&t, Range::point(&t, 0), WordTarget::NextLongStart, 1);
        assert_eq!(sel(&t, r), "ab.c ");
    }

    #[test]
    fn w_skips_newline_onto_next_line() {
        let t = Text::new("foo\nbar");
        let r = word(&t, Range::point(&t, 2), WordTarget::NextStart, 1);
        assert_eq!(sel(&t, r), "bar");
    }

    #[test]
    fn vertical_keeps_sticky_column() {
        let t = Text::new("abcdef\nx\nabcdef");
        let r = vertical(&t, Range::point(&t, 4), Direction::Forward, 1, false);
        assert_eq!(r.cursor(), 8); // on the newline of "x"
        let r = vertical(&t, r, Direction::Forward, 1, false);
        assert_eq!(t.line_col(r.cursor()), (2, 4));
    }

    #[test]
    fn find_and_till() {
        let t = Text::new("a(b)c)");
        let r = find_char(
            &t,
            Range::point(&t, 0),
            ')',
            Direction::Forward,
            true,
            1,
            false,
        )
        .unwrap();
        assert_eq!(sel(&t, r), "a(b)");
        let r = find_char(
            &t,
            Range::point(&t, 0),
            ')',
            Direction::Forward,
            false,
            2,
            false,
        )
        .unwrap();
        assert_eq!(sel(&t, r), "a(b)c");
        let r = find_char(
            &t,
            Range::point(&t, 4),
            '(',
            Direction::Backward,
            true,
            1,
            false,
        )
        .unwrap();
        assert_eq!((r.anchor, r.head), (5, 1));
        assert!(find_char(
            &t,
            Range::point(&t, 0),
            'z',
            Direction::Forward,
            true,
            1,
            false
        )
        .is_none());
    }
}
