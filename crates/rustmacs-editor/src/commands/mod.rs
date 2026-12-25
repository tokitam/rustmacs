//! The command registry and built-in commands.
//!
//! Every key binding resolves to a named command here; `M-x` can run any of
//! them by name.

mod buffers;
mod editing;
mod files;
mod killing;
mod misc;
mod movement;
mod windows;

use std::collections::BTreeMap;
use std::fmt;

use rustmacs_core::EditError;
use rustmacs_keymap::Key;

use crate::editor::{Editor, PrefixArg};

/// An error shown in the echo area.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandError(pub String);

impl CommandError {
    pub fn new(msg: impl Into<String>) -> Self {
        Self(msg.into())
    }
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CommandError {}

impl From<&str> for CommandError {
    fn from(s: &str) -> Self {
        Self(s.to_owned())
    }
}

impl From<String> for CommandError {
    fn from(s: String) -> Self {
        Self(s)
    }
}

impl From<EditError> for CommandError {
    fn from(e: EditError) -> Self {
        Self(e.to_string())
    }
}

pub type CommandResult = Result<(), CommandError>;

pub type CommandFn = fn(&mut CommandContext<'_>) -> CommandResult;

/// What a command receives when it runs.
pub struct CommandContext<'a> {
    pub editor: &'a mut Editor,
    /// Numeric prefix argument (`C-u 4`, `M-4`, ...).
    pub prefix_arg: Option<i64>,
    /// True for a bare `C-u` (no digits).
    pub raw_prefix: bool,
    pub(crate) prefix: Option<PrefixArg>,
    /// The key that invoked the command, if any.
    pub key: Option<Key>,
}

impl CommandContext<'_> {
    /// The repeat count: the prefix argument, or 1.
    pub fn count(&self) -> i64 {
        self.prefix_arg.unwrap_or(1)
    }
}

#[derive(Default)]
pub(crate) struct Registry {
    commands: BTreeMap<String, CommandFn>,
}

impl Registry {
    pub fn add(&mut self, name: &str, f: CommandFn) {
        self.commands.insert(name.to_owned(), f);
    }

    pub fn get(&self, name: &str) -> Option<CommandFn> {
        self.commands.get(name).copied()
    }

    /// Command names in sorted order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.commands.keys().map(String::as_str)
    }
}

pub(crate) fn builtins() -> Registry {
    let mut r = Registry::default();
    movement::register(&mut r);
    editing::register(&mut r);
    killing::register(&mut r);
    files::register(&mut r);
    misc::register(&mut r);
    buffers::register(&mut r);
    windows::register(&mut r);
    crate::minibuffer::register(&mut r);
    crate::isearch::register(&mut r);
    crate::replace::register(&mut r);
    r
}
