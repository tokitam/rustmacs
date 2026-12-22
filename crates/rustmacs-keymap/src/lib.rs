//! Emacs-style key notation (`C-x C-f`), keymaps and prefix-key resolution.
//!
//! See `docs/architecture.md` section 4.5.

mod key;
mod keymap;

pub use key::{Key, KeyCode, Modifiers, ParseKeyError, format_keys, parse_key, parse_keys};
pub use keymap::{Keymap, Lookup};
