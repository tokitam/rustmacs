//! Editor state: buffers, windows, minibuffer and the command registry.
//!
//! See `docs/architecture.md` sections 4.6–4.7.

mod commands;
mod config;
mod editor;
mod isearch;
mod keymaps;
mod minibuffer;
pub mod modes;
mod replace;
mod util;
pub mod view;
mod window;

pub use commands::{CommandContext, CommandError, CommandFn, CommandResult};
pub use config::{Color, Config, ConfigError, Face, Theme};
pub use editor::{EchoLine, Editor, Highlights, WindowView};
pub use rustmacs_core as core;
pub use rustmacs_keymap as keymap;
pub use window::{Rect, Window};
