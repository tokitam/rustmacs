//! `query-replace` (`M-%`).

use rustmacs_core::search::{search_forward, smart_case_fold};
use rustmacs_keymap::{Key, KeyCode};

use crate::commands::{CommandContext, CommandResult, Registry};
use crate::editor::Editor;
use crate::minibuffer::Completion;

const HELP: &str = "y/SPC: replace  n/DEL: skip  !: replace all  .: replace and exit  q/RET: exit";

pub(crate) struct QueryReplace {
    pub from: String,
    pub to: String,
    pub fold: bool,
    pub current: Option<(usize, usize)>,
    count: usize,
}

impl QueryReplace {
    pub fn prompt(&self) -> String {
        format!(
            "Query replacing {} with {}: (? for help) ",
            self.from, self.to
        )
    }
}

pub(super) fn register(r: &mut Registry) {
    r.add("query-replace", query_replace);
}

fn query_replace(ctx: &mut CommandContext<'_>) -> CommandResult {
    ctx.editor.read_from_minibuffer(
        "Query replace: ",
        "",
        Completion::None,
        "replace",
        |ed, from| {
            if from.is_empty() {
                return Err("Nothing to replace".into());
            }
            let prompt = format!("Query replace {from} with: ");
            ed.read_from_minibuffer(prompt, "", Completion::None, "replace", move |ed, to| {
                start(ed, from, to);
                Ok(())
            })
        },
    )
}

fn start(ed: &mut Editor, from: String, to: String) {
    let buffer = ed.main_buf_mut();
    let point = buffer.point();
    buffer.push_mark(point, false);
    ed.query_replace = Some(QueryReplace {
        fold: smart_case_fold(&from),
        from,
        to,
        current: None,
        count: 0,
    });
    find_next(ed, point);
}

fn find_next(ed: &mut Editor, from: usize) {
    let buffer = &mut ed.buffers[ed.current];
    let Some(qr) = &mut ed.query_replace else {
        return;
    };
    match search_forward(buffer.rope(), from, &qr.from, qr.fold) {
        Some(m) => {
            qr.current = Some(m);
            buffer.set_point(m.1);
        }
        None => finish(ed),
    }
}

fn finish(ed: &mut Editor) {
    if let Some(qr) = ed.query_replace.take() {
        let s = if qr.count == 1 { "" } else { "s" };
        ed.message(format!("Replaced {} occurrence{s}", qr.count));
    }
}

/// Replaces the current match; returns the position after the replacement.
fn replace_current(ed: &mut Editor) -> Option<usize> {
    let buffer = &mut ed.buffers[ed.current];
    let qr = ed.query_replace.as_mut()?;
    let (start, end) = qr.current?;
    if let Err(e) = buffer.replace(start, end, &qr.to) {
        ed.query_replace = None;
        ed.message(e.to_string());
        return None;
    }
    qr.count += 1;
    let after = start + qr.to.chars().count();
    buffer.set_point(after);
    Some(after)
}

/// Handles a key during query-replace. Returns false if the key ends the
/// session and should be processed as a normal command.
pub(crate) fn handle_key(ed: &mut Editor, key: Key) -> bool {
    let Some(qr) = &ed.query_replace else {
        return false;
    };
    let after_current = qr.current.map_or(0, |c| c.1);
    match key.code {
        _ if key.mods.ctrl || key.mods.meta => {
            finish(ed);
            return key == Key::ctrl('g');
        }
        KeyCode::Char('y' | ' ') => {
            if let Some(p) = replace_current(ed) {
                find_next(ed, p);
            }
        }
        KeyCode::Char('n') | KeyCode::Backspace => find_next(ed, after_current),
        KeyCode::Char('!') => {
            while let Some(p) = replace_current(ed) {
                find_next(ed, p);
            }
        }
        KeyCode::Char('.') => {
            replace_current(ed);
            finish(ed);
        }
        KeyCode::Char('q') | KeyCode::Enter => finish(ed),
        KeyCode::Char('?') => ed.message(HELP),
        _ => {
            finish(ed);
            return false;
        }
    }
    true
}
