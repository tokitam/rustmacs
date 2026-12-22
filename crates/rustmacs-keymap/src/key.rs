//! Keys and their Emacs notation.

use std::fmt;

/// A key without modifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyCode {
    Char(char),
    Enter,
    Tab,
    Backspace,
    Delete,
    Esc,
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    pub ctrl: bool,
    pub meta: bool,
    pub shift: bool,
}

impl Modifiers {
    pub const NONE: Self = Self {
        ctrl: false,
        meta: false,
        shift: false,
    };
    pub const CTRL: Self = Self {
        ctrl: true,
        ..Self::NONE
    };
    pub const META: Self = Self {
        meta: true,
        ..Self::NONE
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub code: KeyCode,
    pub mods: Modifiers,
}

impl Key {
    /// Creates a key. Shift is folded into characters (`S-a` is `A`) so that
    /// equal keys compare equal regardless of how the terminal reports them.
    pub fn new(code: KeyCode, mut mods: Modifiers) -> Self {
        let code = match code {
            KeyCode::Char(c) if mods.shift => {
                mods.shift = false;
                KeyCode::Char(c.to_uppercase().next().unwrap_or(c))
            }
            other => other,
        };
        Self { code, mods }
    }

    pub const fn plain(code: KeyCode) -> Self {
        Self {
            code,
            mods: Modifiers::NONE,
        }
    }

    pub const fn char(c: char) -> Self {
        Self::plain(KeyCode::Char(c))
    }

    pub const fn ctrl(c: char) -> Self {
        Self {
            code: KeyCode::Char(c),
            mods: Modifiers::CTRL,
        }
    }

    pub const fn meta(c: char) -> Self {
        Self {
            code: KeyCode::Char(c),
            mods: Modifiers::META,
        }
    }

    pub const fn with_meta(self) -> Self {
        Self {
            mods: Modifiers {
                meta: true,
                ..self.mods
            },
            ..self
        }
    }

    /// The character this key inserts, if it is an unmodified printable key.
    pub fn printable_char(&self) -> Option<char> {
        match self.code {
            KeyCode::Char(c) if !self.mods.ctrl && !self.mods.meta && !c.is_control() => Some(c),
            _ => None,
        }
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.mods.ctrl {
            f.write_str("C-")?;
        }
        if self.mods.meta {
            f.write_str("M-")?;
        }
        if self.mods.shift {
            f.write_str("S-")?;
        }
        let name = match self.code {
            KeyCode::Char(' ') => "SPC",
            KeyCode::Char(c) => return write!(f, "{c}"),
            KeyCode::F(n) => return write!(f, "<f{n}>"),
            KeyCode::Enter => "RET",
            KeyCode::Tab => "TAB",
            KeyCode::Backspace => "DEL",
            KeyCode::Esc => "ESC",
            KeyCode::Delete => "<delete>",
            KeyCode::Up => "<up>",
            KeyCode::Down => "<down>",
            KeyCode::Left => "<left>",
            KeyCode::Right => "<right>",
            KeyCode::Home => "<home>",
            KeyCode::End => "<end>",
            KeyCode::PageUp => "<prior>",
            KeyCode::PageDown => "<next>",
            KeyCode::Insert => "<insert>",
        };
        f.write_str(name)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseKeyError(String);

impl fmt::Display for ParseKeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid key notation: {:?}", self.0)
    }
}

impl std::error::Error for ParseKeyError {}

/// Parses one key such as `C-x`, `M-<`, `C-M-a`, `RET` or `<f1>`.
pub fn parse_key(s: &str) -> Result<Key, ParseKeyError> {
    let err = || ParseKeyError(s.to_owned());
    let mut mods = Modifiers::NONE;
    let mut rest = s;
    while rest.len() > 2 && rest.as_bytes()[1] == b'-' {
        match rest.as_bytes()[0] {
            b'C' => mods.ctrl = true,
            b'M' => mods.meta = true,
            b'S' => mods.shift = true,
            _ => break,
        }
        rest = &rest[2..];
    }
    let code = match rest {
        "SPC" => KeyCode::Char(' '),
        "RET" => KeyCode::Enter,
        "TAB" => KeyCode::Tab,
        "DEL" => KeyCode::Backspace,
        "ESC" => KeyCode::Esc,
        _ if rest.len() > 2 && rest.starts_with('<') && rest.ends_with('>') => {
            named_key(&rest[1..rest.len() - 1]).ok_or_else(err)?
        }
        _ => {
            let mut chars = rest.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => KeyCode::Char(c),
                _ => return Err(err()),
            }
        }
    };
    Ok(Key::new(code, mods))
}

fn named_key(name: &str) -> Option<KeyCode> {
    Some(match name {
        "up" => KeyCode::Up,
        "down" => KeyCode::Down,
        "left" => KeyCode::Left,
        "right" => KeyCode::Right,
        "home" => KeyCode::Home,
        "end" => KeyCode::End,
        "prior" | "pageup" => KeyCode::PageUp,
        "next" | "pagedown" => KeyCode::PageDown,
        "insert" => KeyCode::Insert,
        "delete" | "deletechar" => KeyCode::Delete,
        "return" => KeyCode::Enter,
        "tab" => KeyCode::Tab,
        "backspace" => KeyCode::Backspace,
        "escape" => KeyCode::Esc,
        _ => {
            let n: u8 = name.strip_prefix('f')?.parse().ok()?;
            if !(1..=24).contains(&n) {
                return None;
            }
            KeyCode::F(n)
        }
    })
}

/// Parses a whitespace-separated key sequence such as `C-x C-f`.
pub fn parse_keys(s: &str) -> Result<Vec<Key>, ParseKeyError> {
    let keys = s
        .split_whitespace()
        .map(parse_key)
        .collect::<Result<Vec<_>, _>>()?;
    if keys.is_empty() {
        return Err(ParseKeyError(s.to_owned()));
    }
    Ok(keys)
}

/// Formats a key sequence in Emacs notation.
pub fn format_keys(keys: &[Key]) -> String {
    keys.iter()
        .map(Key::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_modifiers() {
        assert_eq!(parse_key("C-x").unwrap(), Key::ctrl('x'));
        assert_eq!(parse_key("M-<").unwrap(), Key::meta('<'));
        assert_eq!(parse_key("M--").unwrap(), Key::meta('-'));
        let cma = parse_key("C-M-a").unwrap();
        assert!(cma.mods.ctrl && cma.mods.meta);
        assert_eq!(parse_key("S-a").unwrap(), Key::char('A'));
        assert_eq!(parse_key("-").unwrap(), Key::char('-'));
    }

    #[test]
    fn parse_named() {
        assert_eq!(parse_key("SPC").unwrap(), Key::char(' '));
        assert_eq!(parse_key("C-SPC").unwrap(), Key::ctrl(' '));
        assert_eq!(parse_key("RET").unwrap(), Key::plain(KeyCode::Enter));
        assert_eq!(parse_key("<f12>").unwrap(), Key::plain(KeyCode::F(12)));
        assert_eq!(parse_key("<next>").unwrap(), Key::plain(KeyCode::PageDown));
        assert_eq!(parse_key("<").unwrap(), Key::char('<'));
        assert!(parse_key("<bogus>").is_err());
        assert!(parse_key("ab").is_err());
        assert!(parse_keys("").is_err());
    }

    #[test]
    fn roundtrip() {
        for s in [
            "C-x C-f",
            "M-%",
            "C-M-s",
            "M-g g",
            "C-x r SPC",
            "<f1> <up> DEL RET",
        ] {
            assert_eq!(format_keys(&parse_keys(s).unwrap()), s);
        }
    }
}
