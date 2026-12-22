//! Editor state: buffers, windows, minibuffer and the command registry.
//!
//! See `docs/architecture.md` sections 4.6–4.7.

mod commands;
mod config;
mod editor;
mod isearch;
mod keymaps;
mod minibuffer;
mod replace;
mod util;
pub mod view;

pub use commands::{CommandContext, CommandError, CommandFn, CommandResult};
pub use config::{Color, Config, ConfigError, Face, Theme};
pub use editor::{EchoLine, Editor, Highlights, Window};
pub use rustmacs_core as core;
pub use rustmacs_keymap as keymap;
