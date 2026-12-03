//! Convert between the plugin's parsed Godot keys and Helix engine keys.

use crate::keys::{Key, KeyEvent as InputKey, Modifiers};

use crate::helix::{KeyCode, KeyEvent};

/// The engine key for `key`, or `None` for keys Helix has no use for
/// (Meta chords, mapping pseudo-keys).
pub(crate) fn to_helix(key: InputKey) -> Option<KeyEvent> {
    let mods = key.modifiers();
    if mods.contains(Modifiers::META) {
        return None;
    }
    let mut ctrl = mods.contains(Modifiers::CTRL);
    let alt = mods.contains(Modifiers::ALT);
    let mut shift = mods.contains(Modifiers::SHIFT);
    let code = match key.key() {
        Key::Char(ch) => {
            // Ctrl+[ is Esc on every terminal, and on Android's keyboards.
            if ctrl && ch == '[' {
                ctrl = false;
                KeyCode::Esc
            } else {
                // Shift is part of a printable char: Alt+Shift+c is `A-C`.
                let ch = if shift && ch.is_ascii_lowercase() {
                    ch.to_ascii_uppercase()
                } else {
                    ch
                };
                shift = false;
                KeyCode::Char(ch)
            }
        }
        Key::Enter => KeyCode::Enter,
        Key::Escape => KeyCode::Esc,
        Key::Tab => KeyCode::Tab,
        Key::Backspace => KeyCode::Backspace,
        Key::Delete => KeyCode::Delete,
        Key::Up => KeyCode::Up,
        Key::Down => KeyCode::Down,
        Key::Left => KeyCode::Left,
        Key::Right => KeyCode::Right,
        Key::Home => KeyCode::Home,
        Key::End => KeyCode::End,
        Key::PageUp => KeyCode::PageUp,
        Key::PageDown => KeyCode::PageDown,
        Key::Insert => KeyCode::Insert,
        Key::F(n) => KeyCode::F(n),
        _ => return None,
    };
    Some(KeyEvent {
        code,
        ctrl,
        alt,
        shift,
    })
}

/// The plugin key for an engine key, as `config.toml` panel tables need.
pub(crate) fn from_helix(key: KeyEvent) -> InputKey {
    let mut mods = Modifiers::NONE;
    if key.ctrl {
        mods |= Modifiers::CTRL;
    }
    if key.alt {
        mods |= Modifiers::ALT;
    }
    if key.shift {
        mods |= Modifiers::SHIFT;
    }
    let key = match key.code {
        KeyCode::Char(ch) => Key::Char(ch),
        KeyCode::Enter => Key::Enter,
        KeyCode::Esc => Key::Escape,
        KeyCode::Tab => Key::Tab,
        KeyCode::Backspace => Key::Backspace,
        KeyCode::Delete => Key::Delete,
        KeyCode::Up => Key::Up,
        KeyCode::Down => Key::Down,
        KeyCode::Left => Key::Left,
        KeyCode::Right => Key::Right,
        KeyCode::Home => Key::Home,
        KeyCode::End => Key::End,
        KeyCode::PageUp => Key::PageUp,
        KeyCode::PageDown => Key::PageDown,
        KeyCode::Insert => Key::Insert,
        KeyCode::F(n) => Key::F(n),
    };
    InputKey::new(key, mods)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notation(key: InputKey) -> Option<String> {
        to_helix(key).map(|k| k.notation())
    }

    #[test]
    fn round_trips_through_the_engine_key() {
        for notation in [
            "w", "W", "<C-w>", "<M-;>", "<Esc>", "<Space>", "<S-Tab>", "<F5>", "<M-C>",
        ] {
            let key = InputKey::from_notation(notation).unwrap();
            let back = from_helix(to_helix(key).unwrap());
            assert_eq!(back.to_notation(), notation);
        }
    }

    #[test]
    fn converts_common_keys() {
        assert_eq!(notation(InputKey::char('w')).as_deref(), Some("w"));
        assert_eq!(notation(InputKey::char('W')).as_deref(), Some("W"));
        assert_eq!(notation(InputKey::ctrl('w')).as_deref(), Some("C-w"));
        assert_eq!(notation(InputKey::alt(';')).as_deref(), Some("A-;"));
        assert_eq!(
            notation(InputKey::new(Key::Escape, Modifiers::NONE)).as_deref(),
            Some("esc")
        );
        assert_eq!(notation(InputKey::ctrl('[')).as_deref(), Some("esc"));
        assert_eq!(notation(InputKey::char(' ')).as_deref(), Some("space"));
        assert_eq!(
            notation(InputKey::new(
                Key::Char('c'),
                Modifiers::ALT | Modifiers::SHIFT
            ))
            .as_deref(),
            Some("A-C")
        );
        assert_eq!(
            notation(InputKey::new(Key::Tab, Modifiers::SHIFT)).as_deref(),
            Some("S-tab")
        );
        assert_eq!(
            notation(InputKey::new(Key::Char('v'), Modifiers::META)),
            None
        );
    }
}
