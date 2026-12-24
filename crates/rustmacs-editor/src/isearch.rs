//! Incremental search (`C-s`, `C-r`), literal or regexp (`C-M-s`, `C-M-r`).

use rustmacs_core::search::{
    Regex, Searcher, search_backward, smart_case_fold, smart_case_fold_regex,
};
use rustmacs_core::text::forward_word;
use rustmacs_keymap::{Key, KeyCode};

use crate::commands::{CommandContext, CommandResult, Registry};
use crate::editor::Editor;
use crate::window::Window;

#[derive(Clone, Debug)]
struct Snapshot {
    query: String,
    point: usize,
    current: Option<(usize, usize)>,
    failing: bool,
    wrapped: bool,
    forward: bool,
    regex: bool,
}

pub(crate) struct Isearch {
    pub forward: bool,
    pub regex: bool,
    pub query: String,
    pub failing: bool,
    pub wrapped: bool,
    pub current: Option<(usize, usize)>,
    /// The compiled query, or `None` if it is empty or an invalid regexp.
    pub searcher: Option<Searcher>,
    /// Why the regexp does not compile (often: not finished typing yet).
    error: Option<String>,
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
        if self.regex {
            s.push_str("Regexp ");
        }
        s.push_str("I-search");
        if !self.forward {
            s.push_str(" backward");
        }
        s.push_str(": ");
        s.push_str(&self.query);
        if let Some(e) = &self.error {
            s.push_str(&format!(" [{e}]"));
        }
        s
    }

    /// Compiles the query into `searcher` (and `error`).
    fn compile(&mut self) {
        self.error = None;
        self.searcher = if self.query.is_empty() {
            None
        } else if self.regex {
            match Regex::new(&self.query, smart_case_fold_regex(&self.query)) {
                Ok(re) => Some(Searcher::Regex(re)),
                Err(e) => {
                    self.error = Some(e);
                    None
                }
            }
        } else {
            Some(Searcher::Literal {
                needle: self.query.clone(),
                fold: smart_case_fold(&self.query),
            })
        };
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
    r.add("isearch-forward-regexp", isearch_forward_regexp);
    r.add("isearch-backward-regexp", isearch_backward_regexp);
}

fn isearch_forward(ctx: &mut CommandContext<'_>) -> CommandResult {
    start(ctx.editor, true, false)
}

fn isearch_backward(ctx: &mut CommandContext<'_>) -> CommandResult {
    start(ctx.editor, false, false)
}

fn isearch_forward_regexp(ctx: &mut CommandContext<'_>) -> CommandResult {
    start(ctx.editor, true, true)
}

fn isearch_backward_regexp(ctx: &mut CommandContext<'_>) -> CommandResult {
    start(ctx.editor, false, true)
}

fn start(ed: &mut Editor, forward: bool, regex: bool) -> CommandResult {
    if ed.minibuffer.is_some() {
        return Err("I-search is not available in the minibuffer".into());
    }
    ed.isearch = Some(Isearch {
        forward,
        regex,
        query: String::new(),
        failing: false,
        wrapped: false,
        current: None,
        searcher: None,
        error: None,
        origin: ed.buffer().point(),
        origin_window: ed.window(),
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
    } else if key == Key::ctrl('s') || key == Key::ctrl('s').with_meta() {
        repeat(ed, true);
    } else if key == Key::ctrl('r') || key == Key::ctrl('r').with_meta() {
        repeat(ed, false);
    } else if key == Key::meta('r') {
        toggle_regex(ed);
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
            regex: is.regex,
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
        is.regex = s.regex;
        is.compile();
    }
}

fn search(ed: &mut Editor, step: Step) {
    let buffer = &mut ed.buffers[ed.windows[ed.selected].buffer];
    let Some(is) = &mut ed.isearch else {
        return;
    };
    is.compile();
    let Some(searcher) = &is.searcher else {
        // Keep the last match while a regexp is being typed, so that the
        // search continues from it once the regexp is complete.
        if is.query.is_empty() {
            is.current = None;
        }
        is.failing = !is.query.is_empty();
        return;
    };
    let rope = buffer.rope();
    let point = buffer.point();
    let found = if is.forward {
        let from = match step {
            Step::Extend => is.current.map_or(point, |c| c.0),
            Step::Next => point,
            Step::Wrap => 0,
        };
        let found = searcher.find_forward(rope, from);
        // An empty regexp match where the last one was would never advance.
        match found {
            Some(m) if step == Step::Next && m.0 == m.1 && Some(m) == is.current => {
                if from < rope.len_chars() {
                    searcher.find_forward(rope, from + 1)
                } else {
                    None
                }
            }
            _ => found,
        }
    } else {
        match searcher {
            Searcher::Literal { needle, fold } => {
                let from = match step {
                    Step::Extend => is.current.map_or(point, |c| c.0 + needle.chars().count()),
                    Step::Next => point,
                    Step::Wrap => rope.len_chars(),
                };
                search_backward(rope, from, needle, *fold)
            }
            Searcher::Regex(re) => {
                let before = match step {
                    Step::Extend => is.current.map_or(point, |c| c.0 + 1),
                    Step::Next => point,
                    Step::Wrap => rope.len_chars() + 1,
                };
                re.find_backward(rope, before)
            }
        }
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
        let last = if is.regex {
            &ed.last_regex_search
        } else {
            &ed.last_search
        };
        if let Some(last) = last.clone() {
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

/// `M-r`: switch between literal and regexp search.
fn toggle_regex(ed: &mut Editor) {
    push_state(ed);
    if let Some(is) = &mut ed.isearch {
        is.regex = !is.regex;
    }
    search(ed, Step::Extend);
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
        if is.regex {
            ed.last_regex_search = Some(is.query);
        } else {
            ed.last_search = Some(is.query);
        }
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
    ed.windows[ed.selected] = window;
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
