//! Key events as the Helix engine sees them.
//!
//! For printable keys Shift is folded into the char (`W`, `?`, `_`), so
//! `shift` is only set on named keys such as Shift-Tab.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum KeyCode {
    Char(char),
    Enter,
    Esc,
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
    F(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct KeyEvent {
    pub(crate) code: KeyCode,
    pub(crate) ctrl: bool,
    pub(crate) alt: bool,
    pub(crate) shift: bool,
}

impl KeyEvent {
    pub(crate) const fn new(code: KeyCode) -> Self {
        Self {
            code,
            ctrl: false,
            alt: false,
            shift: false,
        }
    }

    pub(crate) const fn char(ch: char) -> Self {
        Self::new(KeyCode::Char(ch))
    }

    pub(crate) const fn ctrl(ch: char) -> Self {
        Self {
            code: KeyCode::Char(ch),
            ctrl: true,
            alt: false,
            shift: false,
        }
    }

    pub(crate) const fn alt(ch: char) -> Self {
        Self {
            code: KeyCode::Char(ch),
            ctrl: false,
            alt: true,
            shift: false,
        }
    }

    pub(crate) const fn esc() -> Self {
        Self::new(KeyCode::Esc)
    }

    /// The char of an unmodified printable key.
    pub(crate) const fn plain_char(&self) -> Option<char> {
        match self.code {
            KeyCode::Char(ch) if !self.ctrl && !self.alt => Some(ch),
            _ => None,
        }
    }

    pub(crate) const fn is_plain(&self, ch: char) -> bool {
        matches!(self.plain_char(), Some(c) if c == ch)
    }

    /// Helix's notation: `x`, `C-w`, `A-;`, `S-tab`, `esc`, `ret`.
    pub(crate) fn notation(&self) -> String {
        let base = match self.code {
            KeyCode::Char(' ') => "space".to_owned(),
            KeyCode::Char('-') if self.alt || self.ctrl => "minus".to_owned(),
            KeyCode::Char(ch) => ch.to_string(),
            KeyCode::Enter => "ret".to_owned(),
            KeyCode::Esc => "esc".to_owned(),
            KeyCode::Tab => "tab".to_owned(),
            KeyCode::Backspace => "backspace".to_owned(),
            KeyCode::Delete => "del".to_owned(),
            KeyCode::Up => "up".to_owned(),
            KeyCode::Down => "down".to_owned(),
            KeyCode::Left => "left".to_owned(),
            KeyCode::Right => "right".to_owned(),
            KeyCode::Home => "home".to_owned(),
            KeyCode::End => "end".to_owned(),
            KeyCode::PageUp => "pageup".to_owned(),
            KeyCode::PageDown => "pagedown".to_owned(),
            KeyCode::Insert => "ins".to_owned(),
            KeyCode::F(n) => format!("F{n}"),
        };
        let mut out = String::new();
        if self.ctrl {
            out.push_str("C-");
        }
        if self.alt {
            out.push_str("A-");
        }
        if self.shift {
            out.push_str("S-");
        }
        out.push_str(&base);
        out
    }
}

/// Parse one key in Helix's notation, as `config.toml` writes it: `x`,
/// `C-s`, `A-x`, `S-tab`, `ret`, `esc`, `space`, `minus`, `F5`. Shift is part
/// of a printable char (`X`, `?`), so `S-` only combines with named keys.
pub(crate) fn parse_key(name: &str) -> Result<KeyEvent, String> {
    let mut event = KeyEvent::new(KeyCode::Esc);
    let mut rest = name;
    // A lone `-`, or one after a modifier, is the minus key itself.
    while rest.len() > 2 {
        if let Some(r) = rest.strip_prefix("C-") {
            event.ctrl = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("A-") {
            event.alt = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("S-") {
            event.shift = true;
            rest = r;
        } else {
            break;
        }
    }
    event.code = match rest {
        "esc" => KeyCode::Esc,
        "ret" | "enter" => KeyCode::Enter,
        "tab" => KeyCode::Tab,
        "backspace" | "bs" => KeyCode::Backspace,
        "del" => KeyCode::Delete,
        "ins" => KeyCode::Insert,
        "up" => KeyCode::Up,
        "down" => KeyCode::Down,
        "left" => KeyCode::Left,
        "right" => KeyCode::Right,
        "home" => KeyCode::Home,
        "end" => KeyCode::End,
        "pageup" => KeyCode::PageUp,
        "pagedown" => KeyCode::PageDown,
        "space" => KeyCode::Char(' '),
        "minus" => KeyCode::Char('-'),
        "lt" => KeyCode::Char('<'),
        "gt" => KeyCode::Char('>'),
        f if f.len() > 1 && f.starts_with('F') => {
            let n: u8 = f[1..]
                .parse()
                .map_err(|_| format!("unknown key `{name}`"))?;
            if !(1..=12).contains(&n) {
                return Err(format!("unknown key `{name}`"));
            }
            KeyCode::F(n)
        }
        other => {
            let mut chars = other.chars();
            match (chars.next(), chars.next()) {
                (Some(ch), None) => {
                    if event.shift {
                        return Err(format!(
                            "`{name}`: write the shifted char itself, such as `X`"
                        ));
                    }
                    KeyCode::Char(ch)
                }
                _ => return Err(format!("unknown key `{name}`")),
            }
        }
    };
    Ok(event)
}

/// Parse a run of keys in test notation: plain chars, and `<...>` groups
/// such as `<esc>`, `<ret>`, `<C-w>`, `<A-;>`, `<S-tab>`, `<lt>`.
#[cfg(test)]
pub(crate) fn parse_keys(s: &str) -> Vec<KeyEvent> {
    let mut keys = Vec::new();
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch != '<' {
            keys.push(KeyEvent::char(ch));
            continue;
        }
        let name: String = chars.by_ref().take_while(|c| *c != '>').collect();
        keys.push(parse_key(&name).unwrap_or_else(|e| panic!("{e}")));
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notation_round_trips() {
        for name in [
            "x",
            "X",
            "C-s",
            "A-x",
            "A-C",
            "S-tab",
            "ret",
            "esc",
            "space",
            "minus",
            "A-minus",
            "C-A-x",
            "F5",
            "backspace",
            "A-backspace",
            "pagedown",
            "lt",
        ] {
            let key = parse_key(name).expect(name);
            let back = key.notation();
            let again = parse_key(&back).expect(&back);
            assert_eq!(key, again, "{name} -> {back}");
        }
        assert_eq!(parse_key("-"), Ok(KeyEvent::char('-')));
        assert_eq!(parse_key("C--"), Ok(KeyEvent::ctrl('-')));
        assert!(parse_key("S-x").is_err());
        assert!(parse_key("F13").is_err());
        assert!(parse_key("nope").is_err());
    }
}
