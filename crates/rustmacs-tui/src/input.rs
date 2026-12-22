//! Translation of crossterm key events into editor keys.

use crossterm::event::{KeyCode as CKey, KeyEvent, KeyEventKind, KeyModifiers};
use rustmacs_editor::keymap::{Key, KeyCode, Modifiers};

/// Converts a terminal key event. Returns `None` for releases and keys the
/// editor does not handle.
pub fn convert_key(event: KeyEvent) -> Option<Key> {
    if event.kind == KeyEventKind::Release {
        return None;
    }
    let m = event.modifiers;
    let mut mods = Modifiers {
        ctrl: m.contains(KeyModifiers::CONTROL),
        meta: m.contains(KeyModifiers::ALT) || m.contains(KeyModifiers::META),
        shift: m.contains(KeyModifiers::SHIFT),
    };
    let code = match event.code {
        CKey::Char(c) => {
            // Terminals send C-\ C-] C-^ C-_ (and C-/) as 0x1c..0x1f, which
            // crossterm reports as C-4 .. C-7.
            let c = match (mods.ctrl, c) {
                (true, '4') => '\\',
                (true, '5') => ']',
                (true, '6') => '^',
                (true, '7') => '_',
                (_, c) => c,
            };
            KeyCode::Char(c)
        }
        CKey::Enter => KeyCode::Enter,
        CKey::Tab => KeyCode::Tab,
        CKey::BackTab => {
            mods.shift = true;
            KeyCode::Tab
        }
        CKey::Backspace => KeyCode::Backspace,
        CKey::Delete => KeyCode::Delete,
        CKey::Esc => KeyCode::Esc,
        CKey::Up => KeyCode::Up,
        CKey::Down => KeyCode::Down,
        CKey::Left => KeyCode::Left,
        CKey::Right => KeyCode::Right,
        CKey::Home => KeyCode::Home,
        CKey::End => KeyCode::End,
        CKey::PageUp => KeyCode::PageUp,
        CKey::PageDown => KeyCode::PageDown,
        CKey::Insert => KeyCode::Insert,
        CKey::F(n) => KeyCode::F(n),
        _ => return None,
    };
    Some(Key::new(code, mods))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(code: CKey, mods: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, mods)
    }

    #[test]
    fn control_and_meta() {
        assert_eq!(
            convert_key(ev(CKey::Char('x'), KeyModifiers::CONTROL)),
            Some(Key::ctrl('x'))
        );
        assert_eq!(
            convert_key(ev(CKey::Char('f'), KeyModifiers::ALT)),
            Some(Key::meta('f'))
        );
        assert_eq!(
            convert_key(ev(CKey::Char('7'), KeyModifiers::CONTROL)),
            Some(Key::ctrl('_'))
        );
        assert_eq!(
            convert_key(ev(CKey::Char(' '), KeyModifiers::CONTROL)),
            Some(Key::ctrl(' '))
        );
    }

    #[test]
    fn shifted_chars_fold() {
        assert_eq!(
            convert_key(ev(CKey::Char('A'), KeyModifiers::SHIFT)),
            Some(Key::char('A'))
        );
        assert_eq!(
            convert_key(ev(CKey::Char('<'), KeyModifiers::ALT | KeyModifiers::SHIFT)),
            Some(Key::meta('<'))
        );
    }
}
