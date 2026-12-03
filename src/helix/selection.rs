//! Helix's selection model: every cursor is a range with an anchor and a head.
//!
//! A range covers `min(anchor, head)..max(anchor, head)`. In Normal and
//! Select modes the cursor is drawn as a block on one char, so a range is
//! never empty there: a bare cursor on char `p` is `p..p+1`. The block sits
//! on the last char of a forward range and the first char of a backward one.

use super::text::Text;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Range {
    pub(crate) anchor: usize,
    pub(crate) head: usize,
    /// Column that vertical motions try to keep (Helix's "sticky" column).
    pub(crate) sticky_col: Option<usize>,
}

impl Range {
    pub(crate) const fn new(anchor: usize, head: usize) -> Self {
        Self {
            anchor,
            head,
            sticky_col: None,
        }
    }

    /// A one-char block cursor on `pos`, or an empty range at the end of text.
    pub(crate) fn point(text: &Text, pos: usize) -> Self {
        let pos = pos.min(text.len());
        if pos < text.len() {
            Self::new(pos, pos + 1)
        } else {
            Self::new(pos, pos)
        }
    }

    pub(crate) fn from(&self) -> usize {
        self.anchor.min(self.head)
    }

    pub(crate) fn to(&self) -> usize {
        self.anchor.max(self.head)
    }

    pub(crate) fn len(&self) -> usize {
        self.to() - self.from()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.anchor == self.head
    }

    pub(crate) fn is_forward(&self) -> bool {
        self.head >= self.anchor
    }

    /// The char the block cursor sits on.
    pub(crate) fn cursor(&self) -> usize {
        if self.head > self.anchor {
            self.head - 1
        } else {
            self.head
        }
    }

    pub(crate) fn flip(self) -> Self {
        Self::new(self.head, self.anchor)
    }

    pub(crate) fn forward(self) -> Self {
        if self.is_forward() {
            self
        } else {
            self.flip()
        }
    }

    pub(crate) fn with_sticky(mut self, col: Option<usize>) -> Self {
        self.sticky_col = col;
        self
    }

    /// Move the block cursor to `pos`. With `extend`, the anchor stays put
    /// and the range grows or shrinks so the anchor's char stays selected.
    pub(crate) fn put_cursor(self, text: &Text, pos: usize, extend: bool) -> Self {
        let pos = pos.min(text.len());
        if !extend {
            return Self::point(text, pos);
        }
        let mut anchor = self.anchor;
        if self.head >= self.anchor && pos < self.anchor {
            anchor = (self.anchor + 1).min(text.len());
        } else if self.head < self.anchor && pos >= self.anchor {
            anchor = self.anchor.saturating_sub(1);
        }
        if anchor <= pos {
            Self::new(anchor, (pos + 1).min(text.len()))
        } else {
            Self::new(anchor, pos)
        }
    }

    pub(crate) fn overlaps(&self, other: &Self) -> bool {
        // Empty ranges overlap anything that touches them.
        self.from() == other.from() || (self.to() > other.from() && other.to() > self.from())
    }

    pub(crate) fn merge(self, other: Self) -> Self {
        let from = self.from().min(other.from());
        let to = self.to().max(other.to());
        if self.is_forward() {
            Self::new(from, to)
        } else {
            Self::new(to, from)
        }
    }

    pub(crate) fn clamp(self, len: usize) -> Self {
        Self {
            anchor: self.anchor.min(len),
            head: self.head.min(len),
            sticky_col: self.sticky_col,
        }
    }

    /// Ensure the range covers at least one char where the text allows.
    pub(crate) fn min_width(self, text: &Text) -> Self {
        if self.is_empty() {
            Self::point(text, self.head)
        } else {
            self
        }
    }
}

/// A set of ranges with one primary range. Ranges are kept sorted and
/// non-overlapping; overlapping ranges merge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Selection {
    ranges: Vec<Range>,
    primary: usize,
}

impl Selection {
    pub(crate) fn single(range: Range) -> Self {
        Self {
            ranges: vec![range],
            primary: 0,
        }
    }

    pub(crate) fn point(text: &Text, pos: usize) -> Self {
        Self::single(Range::point(text, pos))
    }

    /// Build a selection from ranges, sorting and merging them. `primary`
    /// indexes into `ranges` as given.
    pub(crate) fn new(ranges: Vec<Range>, primary: usize) -> Self {
        if ranges.is_empty() {
            return Self::single(Range::new(0, 0));
        }
        let primary_range = ranges[primary.min(ranges.len() - 1)];
        let mut sorted = ranges;
        sorted.sort_by_key(|r| (r.from(), r.to()));
        let mut merged: Vec<Range> = Vec::with_capacity(sorted.len());
        let mut new_primary = 0;
        for range in sorted {
            let is_primary = range == primary_range;
            match merged.last_mut() {
                Some(last) if last.overlaps(&range) => {
                    *last = last.merge(range);
                    if is_primary {
                        new_primary = merged.len() - 1;
                    }
                }
                _ => {
                    if is_primary {
                        new_primary = merged.len();
                    }
                    merged.push(range);
                }
            }
        }
        Self {
            ranges: merged,
            primary: new_primary,
        }
    }

    pub(crate) fn ranges(&self) -> &[Range] {
        &self.ranges
    }

    pub(crate) fn primary_index(&self) -> usize {
        self.primary
    }

    pub(crate) fn primary(&self) -> Range {
        self.ranges[self.primary]
    }

    pub(crate) fn len(&self) -> usize {
        self.ranges.len()
    }

    /// Apply `f` to every range, keeping the primary index.
    pub(crate) fn transform(&self, mut f: impl FnMut(Range) -> Range) -> Self {
        let ranges = self.ranges.iter().map(|r| f(*r)).collect();
        Self::new(ranges, self.primary)
    }

    pub(crate) fn clamp(&self, len: usize) -> Self {
        self.transform(|r| r.clamp(len))
    }

    pub(crate) fn min_width(&self, text: &Text) -> Self {
        self.transform(|r| r.min_width(text))
    }

    pub(crate) fn with_primary(mut self, primary: usize) -> Self {
        self.primary = primary.min(self.ranges.len() - 1);
        self
    }

    pub(crate) fn keep_primary(&self) -> Self {
        Self::single(self.primary())
    }

    pub(crate) fn remove(&self, index: usize) -> Self {
        if self.ranges.len() <= 1 {
            return self.clone();
        }
        let mut ranges = self.ranges.clone();
        ranges.remove(index);
        let primary = if self.primary > index || self.primary == ranges.len() {
            self.primary.saturating_sub(1)
        } else {
            self.primary
        };
        Self { ranges, primary }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_is_on_last_char_of_forward_range() {
        assert_eq!(Range::new(2, 5).cursor(), 4);
        assert_eq!(Range::new(5, 2).cursor(), 2);
    }

    #[test]
    fn put_cursor_extend_keeps_anchor_char() {
        let t = Text::new("abcdef");
        let r = Range::point(&t, 2); // on 'c'
        let back = r.put_cursor(&t, 0, true);
        assert_eq!((back.anchor, back.head), (3, 0));
        let fwd = back.put_cursor(&t, 4, true);
        assert_eq!((fwd.anchor, fwd.head), (2, 5));
    }

    #[test]
    fn overlapping_ranges_merge_and_keep_primary() {
        let sel = Selection::new(
            vec![Range::new(5, 8), Range::new(0, 2), Range::new(1, 3)],
            2,
        );
        assert_eq!(sel.ranges(), &[Range::new(0, 3), Range::new(5, 8)]);
        assert_eq!(sel.primary_index(), 0);
    }
}
