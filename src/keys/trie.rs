//! The prefix tree panel bindings live in, and the action-name interner.

use std::collections::HashMap;

use super::KeyEvent;

/// Who made a binding: a shipped provider, or the user's config.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum MappingOwner {
    User,
    Host(String),
}

/// What a bound key sequence leads to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MappingEntry {
    sequence: Vec<KeyEvent>,
    nowait: bool,
    owner: MappingOwner,
    description: Option<String>,
}

impl MappingEntry {
    pub(crate) fn new(sequence: Vec<KeyEvent>) -> Self {
        Self {
            sequence,
            nowait: false,
            owner: MappingOwner::User,
            description: None,
        }
    }

    /// An entry that fires at once even when longer bindings share its keys.
    pub(crate) fn new_nowait(sequence: Vec<KeyEvent>) -> Self {
        Self {
            nowait: true,
            ..Self::new(sequence)
        }
    }

    pub(crate) fn with_owner(mut self, owner: MappingOwner) -> Self {
        self.owner = owner;
        self
    }

    pub(crate) fn with_description(mut self, description: Option<String>) -> Self {
        self.description = description;
        self
    }

    pub(crate) fn sequence(&self) -> &[KeyEvent] {
        &self.sequence
    }
}

/// Result of looking a key sequence up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TrieLookup<'a> {
    NoMatch,
    /// An exact match that nothing longer shares (or that is `nowait`).
    ExactOnly(&'a MappingEntry),
    /// The keys begin at least one longer binding; `exact` is the binding
    /// they complete, if any.
    Prefix {
        exact: Option<&'a MappingEntry>,
    },
}

#[derive(Debug, Clone, Default)]
struct Node {
    entry: Option<MappingEntry>,
    children: HashMap<KeyEvent, Node>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct MappingTrie {
    root: Node,
}

impl MappingTrie {
    pub(crate) fn insert(&mut self, lhs: &[KeyEvent], entry: MappingEntry) {
        if lhs.is_empty() {
            return;
        }
        let mut node = &mut self.root;
        for key in lhs {
            node = node.children.entry(*key).or_default();
        }
        node.entry = Some(entry);
    }

    pub(crate) fn remove(&mut self, lhs: &[KeyEvent]) -> Option<MappingEntry> {
        fn remove_in(node: &mut Node, lhs: &[KeyEvent]) -> Option<MappingEntry> {
            let (first, rest) = lhs.split_first()?;
            let child = node.children.get_mut(first)?;
            let removed = if rest.is_empty() {
                child.entry.take()
            } else {
                remove_in(child, rest)
            };
            // Prune nodes left with nothing below them.
            if child.entry.is_none() && child.children.is_empty() {
                node.children.remove(first);
            }
            removed
        }
        remove_in(&mut self.root, lhs)
    }

    pub(crate) fn lookup(&self, prefix: &[KeyEvent]) -> TrieLookup<'_> {
        if prefix.is_empty() {
            return TrieLookup::NoMatch;
        }
        let mut node = &self.root;
        for key in prefix {
            match node.children.get(key) {
                Some(child) => node = child,
                None => return TrieLookup::NoMatch,
            }
        }
        match (&node.entry, node.children.is_empty()) {
            (Some(entry), true) => TrieLookup::ExactOnly(entry),
            (Some(entry), false) if entry.nowait => TrieLookup::ExactOnly(entry),
            (exact, false) => TrieLookup::Prefix {
                exact: exact.as_ref(),
            },
            (None, true) => TrieLookup::NoMatch,
        }
    }
}

/// Interns names to small, stable ids. Append-only and idempotent.
#[derive(Debug, Clone, Default)]
pub(crate) struct NameRegistry {
    names: Vec<String>,
    ids: HashMap<String, u32>,
}

impl NameRegistry {
    pub(crate) fn register(&mut self, name: &str) -> u32 {
        if let Some(id) = self.ids.get(name) {
            return *id;
        }
        let id = u32::try_from(self.names.len()).unwrap_or(u32::MAX);
        self.names.push(name.to_owned());
        self.ids.insert(name.to_owned(), id);
        id
    }

    pub(crate) fn get_name(&self, id: u32) -> Option<&str> {
        self.names.get(id as usize).map(String::as_str)
    }

    pub(crate) fn get_id(&self, name: &str) -> Option<u32> {
        self.ids.get(name).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(s: &str) -> Vec<KeyEvent> {
        super::super::parse_keys(s)
    }

    #[test]
    fn three_way_lookup_and_pruning() {
        let mut trie = MappingTrie::default();
        trie.insert(&keys("jk"), MappingEntry::new(keys("<Esc>")));
        assert!(matches!(
            trie.lookup(&keys("j")),
            TrieLookup::Prefix { exact: None }
        ));
        assert!(matches!(trie.lookup(&keys("jk")), TrieLookup::ExactOnly(_)));
        trie.insert(&keys("j"), MappingEntry::new(keys("x")));
        assert!(matches!(
            trie.lookup(&keys("j")),
            TrieLookup::Prefix { exact: Some(_) }
        ));
        trie.insert(&keys("j"), MappingEntry::new_nowait(keys("x")));
        assert!(matches!(trie.lookup(&keys("j")), TrieLookup::ExactOnly(_)));
        assert!(trie.remove(&keys("jk")).is_some());
        assert!(matches!(trie.lookup(&keys("j")), TrieLookup::ExactOnly(_)));
        assert!(trie.remove(&keys("j")).is_some());
        assert_eq!(trie.lookup(&keys("j")), TrieLookup::NoMatch);
    }

    #[test]
    fn registry_is_idempotent() {
        let mut reg = NameRegistry::default();
        let a = reg.register("a");
        assert_eq!(reg.register("a"), a);
        assert_eq!(reg.get_name(a), Some("a"));
        assert_eq!(reg.get_id("b"), None);
    }
}
