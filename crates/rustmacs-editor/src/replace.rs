//! `query-replace` (`M-%`), `query-replace-regexp` (`C-M-%`), and the
//! non-interactive `replace-string` / `replace-regexp`.

use rustmacs_core::search::{
    Regex, Searcher, expand_replacement, smart_case_fold, smart_case_fold_regex,
};
use rustmacs_keymap::{Key, KeyCode};

use crate::commands::{CommandContext, CommandResult, Registry};
use crate::editor::Editor;
use crate::minibuffer::Completion;

const HELP: &str = "y/SPC: replace  n/DEL: skip  !: replace all  .: replace and exit  q/RET: exit";

pub(crate) struct QueryReplace {
    pub from: String,
    /// The replacement; for regexps, `\&` and `\N` refer to the match.
    pub to: String,
    pub searcher: Searcher,
    pub current: Option<(usize, usize)>,
    count: usize,
}

impl QueryReplace {
    pub fn prompt(&self) -> String {
        let what = match self.searcher {
            Searcher::Literal { .. } => "",
            Searcher::Regex(_) => " regexp",
        };
        format!(
            "Query replacing{what} {} with {}: (? for help) ",
            self.from, self.to
        )
    }
}

pub(super) fn register(r: &mut Registry) {
    r.add("query-replace", query_replace);
    r.add("query-replace-regexp", query_replace_regexp);
    r.add("replace-string", replace_string);
    r.add("replace-regexp", replace_regexp);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Query,
    All,
}

fn query_replace(ctx: &mut CommandContext<'_>) -> CommandResult {
    read_args(ctx.editor, false, Kind::Query)
}

fn query_replace_regexp(ctx: &mut CommandContext<'_>) -> CommandResult {
    read_args(ctx.editor, true, Kind::Query)
}

fn replace_string(ctx: &mut CommandContext<'_>) -> CommandResult {
    read_args(ctx.editor, false, Kind::All)
}

fn replace_regexp(ctx: &mut CommandContext<'_>) -> CommandResult {
    read_args(ctx.editor, true, Kind::All)
}

/// Reads the search string and the replacement, then starts replacing.
fn read_args(ed: &mut Editor, regex: bool, kind: Kind) -> CommandResult {
    let name = match (kind, regex) {
        (Kind::Query, false) => "Query replace",
        (Kind::Query, true) => "Query replace regexp",
        (Kind::All, false) => "Replace string",
        (Kind::All, true) => "Replace regexp",
    };
    ed.read_from_minibuffer(
        format!("{name}: "),
        "",
        Completion::None,
        "replace",
        move |ed, from| {
            if from.is_empty() {
                return Err("Nothing to replace".into());
            }
            let searcher = if regex {
                let re = Regex::new(&from, smart_case_fold_regex(&from))
                    .map_err(|e| format!("Invalid regexp: {e}"))?;
                Searcher::Regex(re)
            } else {
                Searcher::Literal {
                    fold: smart_case_fold(&from),
                    needle: from.clone(),
                }
            };
            let prompt = format!("{name} {from} with: ");
            ed.read_from_minibuffer(prompt, "", Completion::None, "replace", move |ed, to| {
                start(ed, from, to, searcher);
                if kind == Kind::All {
                    replace_all(ed);
                    finish(ed);
                }
                Ok(())
            })
        },
    )
}

fn start(ed: &mut Editor, from: String, to: String, searcher: Searcher) {
    let buffer = ed.main_buf_mut();
    let point = buffer.point();
    buffer.push_mark(point, false);
    ed.query_replace = Some(QueryReplace {
        from,
        to,
        searcher,
        current: None,
        count: 0,
    });
    find_next(ed, point, false);
}

/// Moves to the next match at or after `from`. After a match, an empty match
/// right where it ended is skipped, so that `^` or `x*` make progress.
fn find_next(ed: &mut Editor, from: usize, after_match: bool) {
    let buffer = &mut ed.buffers[ed.windows[ed.selected].buffer];
    let Some(qr) = &mut ed.query_replace else {
        return;
    };
    let rope = buffer.rope();
    let mut found = qr.searcher.find_forward(rope, from);
    if let Some(m) = found {
        if after_match && m.0 == m.1 && m.0 == from {
            found = if from < rope.len_chars() {
                qr.searcher.find_forward(rope, from + 1)
            } else {
                None
            };
        }
    }
    match found {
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
    let buffer = &mut ed.buffers[ed.windows[ed.selected].buffer];
    let qr = ed.query_replace.as_mut()?;
    let (start, end) = qr.current?;
    let text = match &qr.searcher {
        Searcher::Literal { .. } => qr.to.clone(),
        Searcher::Regex(re) => {
            let groups = re.captures_at(buffer.rope(), start).unwrap_or_default();
            expand_replacement(&qr.to, &groups)
        }
    };
    if let Err(e) = buffer.replace(start, end, &text) {
        ed.query_replace = None;
        ed.message(e.to_string());
        return None;
    }
    qr.count += 1;
    let after = start + text.chars().count();
    buffer.set_point(after);
    Some(after)
}

fn replace_all(ed: &mut Editor) {
    while let Some(p) = replace_current(ed) {
        find_next(ed, p, true);
    }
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
                find_next(ed, p, true);
            }
        }
        KeyCode::Char('n') | KeyCode::Backspace => find_next(ed, after_current, true),
        KeyCode::Char('!') => replace_all(ed),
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
