//! Key events from Godot, as the plugin's panel bindings and input routing
//! see them, with `<C-h>`-style notation.
//!
//! The Helix engine has its own, smaller key type ([`crate::helix::KeyEvent`]);
//! `helix_controller` converts between the two.

mod trie;

use std::borrow::Cow;

use bitflags::bitflags;

pub(crate) use trie::{MappingEntry, MappingOwner, MappingTrie, NameRegistry, TrieLookup};

/// The longest key sequence a binding can have.
pub(crate) const MAX_KEY_SEQUENCE_LEN: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    Char(char),
    Enter,
    Escape,
    Tab,
    Backspace,
    Delete,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    /// F1 to F24.
    F(u8),
    /// A binding's slot, as the binding trie stores it. Never typed.
    Action(u32),
}

impl Key {
    /// `<CR>`, `<Esc>`, `<F1>`, or a single char.
    pub(crate) fn from_notation(s: &str) -> Option<Self> {
        if let Some(inner) = s.strip_prefix('<').and_then(|s| s.strip_suffix('>')) {
            return Self::from_name(inner);
        }
        let mut chars = s.chars();
        let first = chars.next()?;
        chars.next().is_none().then_some(Self::Char(first))
    }

    fn from_name(s: &str) -> Option<Self> {
        let is = |name: &str| s.eq_ignore_ascii_case(name);
        Some(if is("cr") || is("return") || is("enter") {
            Self::Enter
        } else if is("esc") || is("escape") {
            Self::Escape
        } else if is("tab") {
            Self::Tab
        } else if is("bs") || is("backspace") {
            Self::Backspace
        } else if is("del") || is("delete") {
            Self::Delete
        } else if is("space") {
            Self::Char(' ')
        } else if is("bslash") || is("backslash") {
            Self::Char('\\')
        } else if is("lt") {
            Self::Char('<')
        } else if is("gt") {
            Self::Char('>')
        } else if is("bar") {
            Self::Char('|')
        } else if is("up") {
            Self::Up
        } else if is("down") {
            Self::Down
        } else if is("left") {
            Self::Left
        } else if is("right") {
            Self::Right
        } else if is("home") {
            Self::Home
        } else if is("end") {
            Self::End
        } else if is("pageup") || is("prior") {
            Self::PageUp
        } else if is("pagedown") || is("next") {
            Self::PageDown
        } else if is("insert") || is("ins") {
            Self::Insert
        } else if s.len() >= 2 && s.as_bytes()[0].eq_ignore_ascii_case(&b'f') {
            let n: u8 = s[1..].parse().ok()?;
            if !(1..=24).contains(&n) {
                return None;
            }
            Self::F(n)
        } else {
            return None;
        })
    }

    pub(crate) fn to_notation(self) -> Cow<'static, str> {
        Cow::Borrowed(match self {
            Self::Char(' ') => "<Space>",
            Self::Char('<') => "<lt>",
            Self::Char('>') => "<gt>",
            Self::Char('|') => "<Bar>",
            Self::Char('\\') => "<Bslash>",
            Self::Char(c) => return Cow::Owned(c.to_string()),
            Self::Enter => "<CR>",
            Self::Escape => "<Esc>",
            Self::Tab => "<Tab>",
            Self::Backspace => "<BS>",
            Self::Delete => "<Del>",
            Self::Up => "<Up>",
            Self::Down => "<Down>",
            Self::Left => "<Left>",
            Self::Right => "<Right>",
            Self::Home => "<Home>",
            Self::End => "<End>",
            Self::PageUp => "<PageUp>",
            Self::PageDown => "<PageDown>",
            Self::Insert => "<Insert>",
            Self::F(n) => return Cow::Owned(format!("<F{n}>")),
            Self::Action(id) => return Cow::Owned(format!("<Action>({id})")),
        })
    }
}

impl std::fmt::Display for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_notation())
    }
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    pub(crate) struct Modifiers: u8 {
        const NONE = 0;
        const CTRL = 1;
        const ALT = 1 << 1;
        const SHIFT = 1 << 2;
        /// Meta, Super, Cmd.
        const META = 1 << 3;
    }
}

impl Modifiers {
    /// `C-S-f` gives `(CTRL | SHIFT, "f")`. `M-` and `A-` are both Alt,
    /// `D-` is Meta.
    pub(crate) fn from_prefix(s: &str) -> (Self, &str) {
        let mut mods = Self::NONE;
        let mut rest = s;
        while rest.len() > 2 {
            let Some(prefix) = rest.get(..2) else { break };
            let flag = match prefix.to_ascii_uppercase().as_str() {
                "C-" => Self::CTRL,
                "M-" | "A-" => Self::ALT,
                "S-" => Self::SHIFT,
                "D-" => Self::META,
                _ => break,
            };
            mods |= flag;
            rest = &rest[2..];
        }
        (mods, rest)
    }

    pub(crate) fn to_prefix(self) -> String {
        let mut out = String::new();
        for (flag, prefix) in [
            (Self::CTRL, "C-"),
            (Self::META, "D-"),
            (Self::ALT, "M-"),
            (Self::SHIFT, "S-"),
        ] {
            if self.contains(flag) {
                out.push_str(prefix);
            }
        }
        out
    }
}

impl std::fmt::Display for Modifiers {
    /// `Ctrl+Shift`, for messages.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names: Vec<&str> = [
            (Self::CTRL, "Ctrl"),
            (Self::META, "Meta"),
            (Self::ALT, "Alt"),
            (Self::SHIFT, "Shift"),
        ]
        .into_iter()
        .filter(|(flag, _)| self.contains(*flag))
        .map(|(_, name)| name)
        .collect();
        f.write_str(&names.join("+"))
    }
}

/// A key press with modifiers.
///
/// `latin_key` carries the Latin letter a non-Latin layout's key sits on,
/// for bindings to fall back to. It is transport data: equality and hashing
/// ignore it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct KeyEvent {
    key: Key,
    modifiers: Modifiers,
    latin_key: Option<Key>,
}

impl PartialEq for KeyEvent {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.modifiers == other.modifiers
    }
}

impl Eq for KeyEvent {}

impl std::hash::Hash for KeyEvent {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.key.hash(state);
        self.modifiers.hash(state);
    }
}

impl KeyEvent {
    pub(crate) const fn new(key: Key, modifiers: Modifiers) -> Self {
        Self {
            key,
            modifiers,
            latin_key: None,
        }
    }

    pub(crate) const fn char(c: char) -> Self {
        Self::new(Key::Char(c), Modifiers::NONE)
    }

    pub(crate) const fn ctrl(c: char) -> Self {
        Self::new(Key::Char(c), Modifiers::CTRL)
    }

    #[cfg(test)]
    pub(crate) const fn alt(c: char) -> Self {
        Self::new(Key::Char(c), Modifiers::ALT)
    }

    pub(crate) const fn action(id: u32) -> Self {
        Self::new(Key::Action(id), Modifiers::NONE)
    }

    pub(crate) const fn with_latin(mut self, latin: Key) -> Self {
        self.latin_key = Some(latin);
        self
    }

    pub(crate) const fn latin_key(&self) -> Option<Key> {
        self.latin_key
    }

    pub(crate) const fn key(&self) -> Key {
        self.key
    }

    pub(crate) const fn modifiers(&self) -> Modifiers {
        self.modifiers
    }

    /// `j`, `<C-w>`, `<CR>`, `<M-x>`.
    pub(crate) fn from_notation(s: &str) -> Option<Self> {
        if let Some(inner) = s.strip_prefix('<').and_then(|s| s.strip_suffix('>')) {
            let (modifiers, rest) = Modifiers::from_prefix(inner);
            let mut chars = rest.chars();
            let key = match (chars.next(), chars.next()) {
                (Some(c), None) => Key::Char(c),
                _ => Key::from_name(rest)?,
            };
            return Some(Self::new(key, modifiers));
        }
        Key::from_notation(s).map(Self::from)
    }

    pub(crate) fn to_notation(self) -> Cow<'static, str> {
        let prefix = self.modifiers.to_prefix();
        if prefix.is_empty() {
            return self.key.to_notation();
        }
        let key = self.key.to_notation();
        let inner = key
            .strip_prefix('<')
            .and_then(|k| k.strip_suffix('>'))
            .unwrap_or(&key);
        Cow::Owned(format!("<{prefix}{inner}>"))
    }
}

impl std::fmt::Display for KeyEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_notation())
    }
}

impl From<char> for KeyEvent {
    fn from(c: char) -> Self {
        Self::char(c)
    }
}

impl From<Key> for KeyEvent {
    fn from(key: Key) -> Self {
        Self::new(key, Modifiers::NONE)
    }
}

/// Parse a key sequence in notation: `gg`, `<C-w>h`, `<lt>`. A `<` that
/// does not open a key name is the char itself.
pub(crate) fn parse_keys(s: &str) -> Vec<KeyEvent> {
    let mut keys = Vec::new();
    let mut rest = s;
    while let Some(ch) = rest.chars().next() {
        if ch == '<' {
            if let Some(end) = rest.find('>') {
                if let Some(key) = KeyEvent::from_notation(&rest[..=end]) {
                    keys.push(key);
                    rest = &rest[end + 1..];
                    continue;
                }
            }
        }
        keys.push(KeyEvent::char(ch));
        rest = &rest[ch.len_utf8()..];
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notation_round_trips() {
        for s in [
            "j", "<C-w>", "<CR>", "<M-x>", "<S-Tab>", "<Space>", "<lt>", "<F12>", "<C-S-f>",
        ] {
            let key = KeyEvent::from_notation(s).expect(s);
            assert_eq!(key.to_notation(), s);
        }
        assert_eq!(KeyEvent::from_notation("<A-x>"), Some(KeyEvent::alt('x')));
        assert_eq!(KeyEvent::from_notation("<Nope>"), None);
        assert_eq!(KeyEvent::from_notation("<F25>"), None);
    }

    #[test]
    fn sequences_parse() {
        assert_eq!(
            parse_keys("g<C-w>h<lt>"),
            vec![
                KeyEvent::char('g'),
                KeyEvent::ctrl('w'),
                KeyEvent::char('h'),
                KeyEvent::char('<')
            ]
        );
        assert_eq!(
            parse_keys("a<b"),
            vec![
                KeyEvent::char('a'),
                KeyEvent::char('<'),
                KeyEvent::char('b')
            ]
        );
    }

    #[test]
    fn latin_key_is_not_part_of_equality() {
        let a = KeyEvent::char('ф').with_latin(Key::Char('a'));
        assert_eq!(a, KeyEvent::char('ф'));
        assert_eq!(a.latin_key(), Some(Key::Char('a')));
    }
}
