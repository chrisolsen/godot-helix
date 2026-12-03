//! Edits as sorted, non-overlapping replacements in pre-edit char offsets.

use super::selection::{Range, Selection};
use super::text::Text;

/// Replace `from..to` (pre-edit chars) with `insert`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Change {
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) insert: String,
}

impl Change {
    pub(crate) fn new(from: usize, to: usize, insert: impl Into<String>) -> Self {
        Self {
            from,
            to,
            insert: insert.into(),
        }
    }

    fn insert_len(&self) -> usize {
        self.insert.chars().count()
    }
}

/// Which way a position at an edit boundary goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Assoc {
    Before,
    After,
}

/// A set of changes to apply to one text at once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ChangeSet {
    changes: Vec<Change>,
}

impl ChangeSet {
    /// Sort the changes and drop any that overlap an earlier one.
    pub(crate) fn new(mut changes: Vec<Change>) -> Self {
        changes.sort_by_key(|c| (c.from, c.to));
        let mut kept: Vec<Change> = Vec::with_capacity(changes.len());
        for change in changes {
            if let Some(last) = kept.last() {
                if change.from < last.to {
                    continue;
                }
            }
            if change.from == change.to && change.insert.is_empty() {
                continue;
            }
            kept.push(change);
        }
        Self { changes: kept }
    }

    pub(crate) fn changes(&self) -> &[Change] {
        &self.changes
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    /// Apply to `text`, back to front so earlier offsets stay valid.
    pub(crate) fn apply(&self, text: &mut Text) {
        for change in self.changes.iter().rev() {
            text.replace(change.from, change.to, &change.insert);
        }
    }

    /// Where `pos` lands after the changes.
    pub(crate) fn map_pos(&self, pos: usize, assoc: Assoc) -> usize {
        let mut delta: isize = 0;
        for change in &self.changes {
            let ins = change.insert_len() as isize;
            let del = (change.to - change.from) as isize;
            if pos < change.from {
                break;
            }
            if change.from == change.to {
                // Pure insertion.
                if pos > change.from || assoc == Assoc::After {
                    delta += ins;
                    continue;
                }
                break;
            }
            if pos >= change.to {
                delta += ins - del;
                continue;
            }
            // Inside a replaced span.
            let base = (change.from as isize + delta) as usize;
            return if assoc == Assoc::After {
                base + ins as usize
            } else {
                base
            };
        }
        (pos as isize + delta).max(0) as usize
    }

    pub(crate) fn map_range(&self, range: Range) -> Range {
        let anchor_assoc = if range.anchor < range.head {
            Assoc::Before
        } else {
            Assoc::After
        };
        Range::new(
            self.map_pos(range.anchor, anchor_assoc),
            self.map_pos(range.head, Assoc::After),
        )
    }

    pub(crate) fn map_selection(&self, selection: &Selection) -> Selection {
        selection.transform(|r| self.map_range(r))
    }
}

/// The smallest single change that turns `old` into `new`.
pub(crate) fn diff(old: &Text, new: &Text) -> ChangeSet {
    let a = old.chars();
    let b = new.chars();
    let prefix = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let max_suffix = a.len().min(b.len()) - prefix;
    let suffix = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take(max_suffix)
        .take_while(|(x, y)| x == y)
        .count();
    if prefix == a.len() && prefix == b.len() {
        return ChangeSet::default();
    }
    let insert: String = b[prefix..b.len() - suffix].iter().collect();
    ChangeSet::new(vec![Change::new(prefix, a.len() - suffix, insert)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_and_map() {
        let mut t = Text::new("hello world");
        let cs = ChangeSet::new(vec![Change::new(6, 11, "there"), Change::new(0, 0, ">> ")]);
        cs.apply(&mut t);
        assert_eq!(t.to_string(), ">> hello there");
        assert_eq!(cs.map_pos(0, Assoc::Before), 0);
        assert_eq!(cs.map_pos(0, Assoc::After), 3);
        assert_eq!(cs.map_pos(6, Assoc::Before), 9);
        assert_eq!(cs.map_pos(8, Assoc::Before), 9);
        assert_eq!(cs.map_pos(11, Assoc::Before), 14);
    }

    #[test]
    fn diff_finds_middle_change() {
        let cs = diff(&Text::new("abcXdef"), &Text::new("abcYYdef"));
        assert_eq!(cs.changes(), &[Change::new(3, 4, "YY")]);
        assert!(diff(&Text::new("same"), &Text::new("same")).is_empty());
        let cs = diff(&Text::new("aaa"), &Text::new("aaaa"));
        let mut t = Text::new("aaa");
        cs.apply(&mut t);
        assert_eq!(t.to_string(), "aaaa");
    }
}
