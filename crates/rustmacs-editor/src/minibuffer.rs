//! The minibuffer: a one-line buffer for prompts, with history and completion.
//!
//! While it is active, editing commands operate on it (see `Editor::buf_mut`),
//! so `C-a`, `C-k`, `C-y` and friends work in prompts too.

use rustmacs_core::Buffer;

use crate::commands::{CommandContext, CommandError, CommandResult, Registry};
use crate::editor::Editor;
use crate::util;

pub(crate) type MinibufferCallback = Box<dyn FnOnce(&mut Editor, String) -> CommandResult>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Completion {
    None,
    /// Command names; the input must name an existing command.
    Commands,
    Files,
    /// Buffer names. Empty input (the default) is always accepted.
    Buffers {
        require_match: bool,
    },
}

impl Completion {
    fn requires_match(self) -> bool {
        matches!(
            self,
            Self::Commands
                | Self::Buffers {
                    require_match: true
                }
        )
    }
}

pub(crate) struct Minibuffer {
    pub prompt: String,
    pub buffer: Buffer,
    pub completion: Completion,
    pub history: &'static str,
    /// Index into the history list while browsing with `M-p` / `M-n`.
    history_pos: Option<usize>,
    saved_input: String,
    pub message: Option<String>,
    on_done: MinibufferCallback,
}

impl Minibuffer {
    pub fn new(
        prompt: String,
        initial: &str,
        completion: Completion,
        history: &'static str,
        on_done: MinibufferCallback,
    ) -> Self {
        let mut buffer = Buffer::from_text(" *Minibuf*", initial);
        buffer.set_point(buffer.len_chars());
        Self {
            prompt,
            buffer,
            completion,
            history,
            history_pos: None,
            saved_input: String::new(),
            message: None,
            on_done,
        }
    }

    fn set_input(&mut self, text: &str) {
        let len = self.buffer.len_chars();
        // The minibuffer is never read-only.
        let _ = self.buffer.replace(0, len, text);
        self.buffer.set_point(self.buffer.len_chars());
    }
}

pub(super) fn register(r: &mut Registry) {
    r.add("exit-minibuffer", exit_minibuffer);
    r.add("minibuffer-complete", minibuffer_complete);
    r.add("previous-history-element", previous_history_element);
    r.add("next-history-element", next_history_element);
}

fn not_in_minibuffer() -> CommandError {
    "Not in the minibuffer".into()
}

fn candidates(ed: &Editor, completion: Completion, input: &str) -> Vec<String> {
    match completion {
        Completion::None => Vec::new(),
        Completion::Files => util::file_candidates(input),
        Completion::Commands => matching(ed.command_names().collect(), input),
        Completion::Buffers { .. } => {
            // Most recently used first; internal (space-prefixed) buffers only on request.
            let names = ed
                .buffer_order
                .iter()
                .map(|&i| ed.buffers[i].name())
                .filter(|n| !n.starts_with(' ') || input.starts_with(' '))
                .collect();
            matching(names, input)
        }
    }
}

/// Names starting with `input`, or else names containing it.
fn matching(names: Vec<&str>, input: &str) -> Vec<String> {
    let prefixed: Vec<String> = names
        .iter()
        .filter(|n| n.starts_with(input))
        .map(|n| (*n).to_owned())
        .collect();
    if !prefixed.is_empty() {
        return prefixed;
    }
    names
        .iter()
        .filter(|n| n.contains(input))
        .map(|n| (*n).to_owned())
        .collect()
}

fn exit_minibuffer(ctx: &mut CommandContext<'_>) -> CommandResult {
    let ed = &mut *ctx.editor;
    let Some(mb) = &ed.minibuffer else {
        return Err(not_in_minibuffer());
    };
    let mut input = mb.buffer.text();
    let empty_ok = matches!(mb.completion, Completion::Buffers { .. }) && input.is_empty();
    if mb.completion.requires_match() && !empty_ok {
        let cands = candidates(ed, mb.completion, &input);
        if !cands.contains(&input) {
            match cands.as_slice() {
                [only] => input = only.clone(),
                _ => {
                    let msg = if cands.is_empty() {
                        "No match"
                    } else {
                        "Incomplete"
                    };
                    if let Some(mb) = &mut ed.minibuffer {
                        mb.message = Some(msg.into());
                    }
                    return Ok(());
                }
            }
        }
    }
    let Some(mb) = ed.minibuffer.take() else {
        return Err(not_in_minibuffer());
    };
    ed.add_history(mb.history, &input);
    (mb.on_done)(ed, input)
}

fn minibuffer_complete(ctx: &mut CommandContext<'_>) -> CommandResult {
    let ed = &mut *ctx.editor;
    let Some(mb) = &ed.minibuffer else {
        return Err(not_in_minibuffer());
    };
    let input = mb.buffer.text();
    let cands = candidates(ed, mb.completion, &input);
    let Some(mb) = &mut ed.minibuffer else {
        return Err(not_in_minibuffer());
    };
    match cands.as_slice() {
        [] => mb.message = Some("No match".into()),
        [only] => {
            mb.set_input(only);
            if !only.ends_with(['/', std::path::MAIN_SEPARATOR]) {
                mb.message = Some("Sole completion".into());
            }
        }
        _ => {
            let prefix = util::common_prefix(&cands);
            if prefix.len() > input.len() && prefix.starts_with(&input) {
                mb.set_input(&prefix);
            } else {
                const SHOWN: usize = 20;
                let mut list = cands
                    .iter()
                    .take(SHOWN)
                    .map(|c| {
                        c.rsplit(['/', std::path::MAIN_SEPARATOR])
                            .find(|s| !s.is_empty())
                            .unwrap_or(c)
                    })
                    .collect::<Vec<_>>()
                    .join(" | ");
                if cands.len() > SHOWN {
                    list.push_str(" | ...");
                }
                mb.message = Some(list);
            }
        }
    }
    Ok(())
}

fn previous_history_element(ctx: &mut CommandContext<'_>) -> CommandResult {
    move_in_history(ctx.editor, -ctx.prefix_arg.unwrap_or(1))
}

fn next_history_element(ctx: &mut CommandContext<'_>) -> CommandResult {
    move_in_history(ctx.editor, ctx.prefix_arg.unwrap_or(1))
}

/// Moves `delta` entries through the history (negative = older).
fn move_in_history(ed: &mut Editor, delta: i64) -> CommandResult {
    let Some(mb) = &ed.minibuffer else {
        return Err(not_in_minibuffer());
    };
    let history = ed.histories.get(mb.history).cloned().unwrap_or_default();
    let Some(mb) = &mut ed.minibuffer else {
        return Err(not_in_minibuffer());
    };
    let len = history.len() as i64;
    let pos = mb.history_pos.map_or(len, |p| p as i64) + delta;
    if pos < 0 {
        return Err("Beginning of history; no preceding item".into());
    }
    if pos > len || (pos == len && mb.history_pos.is_none()) {
        return Err("End of history; no default available".into());
    }
    if mb.history_pos.is_none() {
        mb.saved_input = mb.buffer.text();
    }
    if pos == len {
        mb.history_pos = None;
        let saved = std::mem::take(&mut mb.saved_input);
        mb.set_input(&saved);
    } else {
        mb.history_pos = Some(pos as usize);
        mb.set_input(&history[pos as usize]);
    }
    Ok(())
}
