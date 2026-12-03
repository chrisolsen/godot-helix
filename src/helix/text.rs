//! A char-indexed text buffer for the Helix engine.
//!
//! Every position in the engine is a char (Unicode scalar) offset, which is
//! also the unit of Godot's caret columns. Script files are small, so the
//! buffer is a flat `Vec<char>` with a cached table of line starts.

/// Char-indexed text with a line-start index.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Text {
    chars: Vec<char>,
    /// Char offset of the start of each line. Always holds at least `0`.
    line_starts: Vec<usize>,
}

/// How a char groups with its neighbours for word motions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CharCategory {
    Whitespace,
    Eol,
    Word,
    Punctuation,
}

pub(crate) fn categorize(ch: char) -> CharCategory {
    if ch == '\n' {
        CharCategory::Eol
    } else if ch.is_whitespace() {
        CharCategory::Whitespace
    } else if is_word_char(ch) {
        CharCategory::Word
    } else {
        CharCategory::Punctuation
    }
}

pub(crate) fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

impl Text {
    pub(crate) fn new(s: &str) -> Self {
        let mut text = Self {
            chars: s.chars().collect(),
            line_starts: Vec::new(),
        };
        text.reindex();
        text
    }

    fn reindex(&mut self) {
        self.line_starts.clear();
        self.line_starts.push(0);
        for (i, &ch) in self.chars.iter().enumerate() {
            if ch == '\n' {
                self.line_starts.push(i + 1);
            }
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.chars.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    pub(crate) fn char(&self, pos: usize) -> Option<char> {
        self.chars.get(pos).copied()
    }

    pub(crate) fn chars(&self) -> &[char] {
        &self.chars
    }

    pub(crate) fn slice(&self, from: usize, to: usize) -> String {
        let to = to.min(self.len());
        let from = from.min(to);
        self.chars[from..to].iter().collect()
    }

    pub(crate) fn line_count(&self) -> usize {
        self.line_starts.len()
    }

    /// The line holding `pos`. `pos == len` is on the last line.
    pub(crate) fn line_of(&self, pos: usize) -> usize {
        match self.line_starts.binary_search(&pos) {
            Ok(line) => line,
            Err(next) => next - 1,
        }
    }

    pub(crate) fn line_start(&self, line: usize) -> usize {
        self.line_starts
            .get(line)
            .copied()
            .unwrap_or_else(|| self.len())
    }

    /// End of `line`'s content: the offset of its `\n`, or `len` on the last line.
    pub(crate) fn line_end(&self, line: usize) -> usize {
        self.line_starts
            .get(line + 1)
            .map_or_else(|| self.len(), |next| next - 1)
    }

    /// Start of the line after `line`, or `len` on the last line. Spans the newline.
    pub(crate) fn line_end_inclusive(&self, line: usize) -> usize {
        self.line_starts
            .get(line + 1)
            .copied()
            .unwrap_or_else(|| self.len())
    }

    pub(crate) fn line(&self, line: usize) -> String {
        self.slice(self.line_start(line), self.line_end(line))
    }

    /// `(line, column)` of `pos`, both 0-based, column in chars.
    pub(crate) fn line_col(&self, pos: usize) -> (usize, usize) {
        let line = self.line_of(pos);
        (line, pos - self.line_start(line))
    }

    /// The offset at `(line, col)`, clamped to the line's content.
    pub(crate) fn pos_at(&self, line: usize, col: usize) -> usize {
        let line = line.min(self.line_count() - 1);
        (self.line_start(line) + col).min(self.line_end(line))
    }

    pub(crate) fn first_non_whitespace(&self, line: usize) -> usize {
        let end = self.line_end(line);
        let mut pos = self.line_start(line);
        while pos < end && self.chars[pos].is_whitespace() {
            pos += 1;
        }
        pos
    }

    pub(crate) fn leading_whitespace(&self, line: usize) -> String {
        self.slice(self.line_start(line), self.first_non_whitespace(line))
    }

    pub(crate) fn is_blank_line(&self, line: usize) -> bool {
        self.first_non_whitespace(line) == self.line_end(line)
    }

    /// Replace `from..to` with `insert`. Callers keep `from <= to <= len`.
    pub(crate) fn replace(&mut self, from: usize, to: usize, insert: &str) {
        let to = to.min(self.len());
        let from = from.min(to);
        self.chars.splice(from..to, insert.chars());
        self.reindex();
    }
}

impl std::fmt::Display for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for ch in &self.chars {
            std::fmt::Write::write_char(f, *ch)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_index_and_clamp() {
        let t = Text::new("ab\ncde\n");
        assert_eq!(t.line_count(), 3);
        assert_eq!(t.line_start(1), 3);
        assert_eq!(t.line_end(1), 6);
        assert_eq!(t.line_end_inclusive(1), 7);
        assert_eq!(t.line_of(6), 1);
        assert_eq!(t.line_of(7), 2);
        assert_eq!(t.pos_at(0, 9), 2);
        assert_eq!(t.line(1), "cde");
    }

    #[test]
    fn replace_reindexes() {
        let mut t = Text::new("ab");
        t.replace(1, 1, "\nx");
        assert_eq!(t.to_string(), "a\nxb");
        assert_eq!(t.line_count(), 2);
    }
}
