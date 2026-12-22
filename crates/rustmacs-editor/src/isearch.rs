//! Incremental search (`C-s`, `C-r`).

use rustmacs_core::search::{search_backward, search_forward, smart_case_fold};
use rustmacs_core::text::forward_word;
use rustmacs_keymap::{Key, KeyCode};

use crate::commands::{CommandContext, CommandResult, Registry};
use crate::editor::{Editor, Window};

#[derive(Clone, Debug)]
struct Snapshot {
    query: String,
    point: usize,
    current: Option<(usize, usize)>,
    failing: bool,
    wrapped: bool,
    forward: bool,
}

pub(crate) struct Isearch {
    pub forward: bool,
    pub query: String,
    pub failing: bool,
    pub wrapped: bool,
    pub current: Option<(usize, usize)>,
    origin: usize,
    origin_window: Window,
    /// States to return to with DEL.
    stack: Vec<Snapshot>,
}

impl Isearch {
    pub fn prompt(&self) -> String {
        let mut s = String::new();
        if self.failing {
            s.push_str("Failing ");
        }
        if self.wrapped {
            s.push_str("Wrapped ");
        }
        s.push_str("I-search");
        if !self.forward {
            s.push_str(" backward");
        }
        s.push_str(": ");
        s.push_str(&self.query);
        s
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    /// The query grew: look for a match at the current position first.
    Extend,
    /// Find the next match after the current one.
    Next,
    /// Restart from the start (or end) of the buffer.
    Wrap,
}

pub(super) fn register(r: &mut Registry) {
    r.add("isearch-forward", isearch_forward);
    r.add("isearch-backward", isearch_backward);
}

fn isearch_forward(ctx: &mut CommandContext<'_>) -> CommandResult {
    start(ctx.editor, true)
}

fn isearch_backward(ctx: &mut CommandContext<'_>) -> CommandResult {
    start(ctx.editor, false)
}

fn start(ed: &mut Editor, forward: bool) -> CommandResult {
    if ed.minibuffer.is_some() {
        return Err("I-search is not available in the minibuffer".into());
    }
    ed.isearch = Some(Isearch {
        forward,
        query: String::new(),
        failing: false,
        wrapped: false,
        current: None,
        origin: ed.buffer().point(),
        origin_window: ed.window,
        stack: Vec::new(),
    });
    Ok(())
}

/// Handles a key during isearch. Returns false if the key ends the search and
/// should be processed as a normal command.
pub(crate) fn handle_key(ed: &mut Editor, key: Key) -> bool {
    if ed.isearch.is_none() {
        return false;
    }
    if let Some(c) = key.printable_char() {
        add_text(ed, c.encode_utf8(&mut [0; 4]));
    } else if key == Key::ctrl('s') {
        repeat(ed, true);
    } else if key == Key::ctrl('r') {
        repeat(ed, false);
    } else if key == Key::plain(KeyCode::Backspace) {
        pop_state(ed);
    } else if key == Key::plain(KeyCode::Enter) {
        exit(ed);
    } else if key == Key::ctrl('g') {
        quit(ed);
    } else if key == Key::ctrl('w') {
        yank_word(ed);
    } else {
        exit(ed);
        return false;
    }
    true
}

/// Appends `text` to the search string and searches again.
pub(crate) fn add_text(ed: &mut Editor, text: &str) {
    push_state(ed);
    if let Some(is) = &mut ed.isearch {
        is.query.push_str(text);
    }
    search(ed, Step::Extend);
}

fn push_state(ed: &mut Editor) {
    let point = ed.buffer().point();
    if let Some(is) = &mut ed.isearch {
        is.stack.push(Snapshot {
            query: is.query.clone(),
            point,
            current: is.current,
            failing: is.failing,
            wrapped: is.wrapped,
            forward: is.forward,
        });
    }
}

fn restore(ed: &mut Editor, s: Snapshot) {
    ed.main_buf_mut().set_point(s.point);
    if let Some(is) = &mut ed.isearch {
        is.query = s.query;
        is.current = s.current;
        is.failing = s.failing;
        is.wrapped = s.wrapped;
        is.forward = s.forward;
    }
}

fn search(ed: &mut Editor, step: Step) {
    let buffer = &mut ed.buffers[ed.current];
    let Some(is) = &mut ed.isearch else {
        return;
    };
    if is.query.is_empty() {
        is.current = None;
        is.failing = false;
        return;
    }
    let rope = buffer.rope();
    let point = buffer.point();
    let fold = smart_case_fold(&is.query);
    let found = if is.forward {
        let from = match step {
            Step::Extend => is.current.map_or(point, |c| c.0),
            Step::Next => point,
            Step::Wrap => 0,
        };
        search_forward(rope, from, &is.query, fold)
    } else {
        let from = match step {
            Step::Extend => is.current.map_or(point, |c| c.0 + is.query.chars().count()),
            Step::Next => point,
            Step::Wrap => rope.len_chars(),
        };
        search_backward(rope, from, &is.query, fold)
    };
    match found {
        Some(m) => {
            is.current = Some(m);
            is.failing = false;
            buffer.set_point(if is.forward { m.1 } else { m.0 });
        }
        None => is.failing = true,
    }
}

fn repeat(ed: &mut Editor, forward: bool) {
    let Some(is) = &mut ed.isearch else {
        return;
    };
    if is.query.is_empty() {
        is.forward = forward;
        if let Some(last) = ed.last_search.clone() {
            add_text(ed, &last);
        }
        return;
    }
    let step = if is.forward != forward {
        is.forward = forward;
        Step::Next
    } else if is.failing {
        is.wrapped = true;
        Step::Wrap
    } else {
        Step::Next
    };
    push_state(ed);
    search(ed, step);
}

fn pop_state(ed: &mut Editor) {
    if let Some(s) = ed.isearch.as_mut().and_then(|is| is.stack.pop()) {
        restore(ed, s);
    }
}

fn exit(ed: &mut Editor) {
    let Some(is) = ed.isearch.take() else {
        return;
    };
    if !is.query.is_empty() {
        ed.last_search = Some(is.query);
    }
    let buffer = ed.main_buf_mut();
    if buffer.point() != is.origin {
        buffer.push_mark(is.origin, false);
        ed.message("Mark saved where search started");
    }
}

/// `C-g`: drop the failing part of the query, or abort the search entirely.
fn quit(ed: &mut Editor) {
    let Some(is) = &mut ed.isearch else {
        return;
    };
    if is.failing && !is.stack.is_empty() {
        while let Some(s) = ed.isearch.as_mut().and_then(|is| is.stack.pop()) {
            let failing = s.failing;
            restore(ed, s);
            if !failing {
                break;
            }
        }
        return;
    }
    let (origin, window) = (is.origin, is.origin_window);
    ed.isearch = None;
    ed.main_buf_mut().set_point(origin);
    ed.window = window;
    ed.message("Quit");
}

/// `C-w`: append the rest of the word at point to the search string.
fn yank_word(ed: &mut Editor) {
    let b = ed.buffer();
    let start = b.point();
    let end = forward_word(b.rope(), start);
    let word = b.slice(start, end);
    if !word.is_empty() {
        add_text(ed, &word);
    }
}
