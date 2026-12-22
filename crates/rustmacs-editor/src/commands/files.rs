//! Visiting and saving files; exiting.

use std::path::{Path, PathBuf};

use super::{CommandContext, CommandResult, Registry};
use crate::editor::Editor;
use crate::minibuffer::Completion;
use crate::util;

pub(super) fn register(r: &mut Registry) {
    r.add("find-file", find_file);
    r.add("save-buffer", save_buffer);
    r.add("write-file", write_file);
    r.add("save-buffers-kill-terminal", save_buffers_kill_terminal);
}

/// The directory of the current buffer's file, or the working directory.
fn default_directory(ed: &Editor) -> String {
    let dir = ed
        .buffer()
        .path()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_default();
    util::directory_prompt(&dir)
}

fn find_file(ctx: &mut CommandContext<'_>) -> CommandResult {
    let initial = default_directory(ctx.editor);
    ctx.editor.read_from_minibuffer(
        "Find file: ",
        &initial,
        Completion::Files,
        "file",
        |ed, input| ed.visit_file(&util::expand_path(&input)),
    )
}

fn save_buffer(ctx: &mut CommandContext<'_>) -> CommandResult {
    let ed = &mut *ctx.editor;
    if ed.buffer().path().is_none() {
        return write_file(ctx);
    }
    if !ed.buffer().is_modified() {
        ed.message("(No changes need to be saved)");
        return Ok(());
    }
    save_current(ed)
}

fn save_current(ed: &mut Editor) -> CommandResult {
    let b = ed.main_buf_mut();
    let shown = b.path().map(util::abbreviate).unwrap_or_default();
    b.save().map_err(|e| format!("Error saving {shown}: {e}"))?;
    ed.message(format!("Wrote {shown}"));
    Ok(())
}

fn write_file(ctx: &mut CommandContext<'_>) -> CommandResult {
    let initial = default_directory(ctx.editor);
    ctx.editor.read_from_minibuffer(
        "Write file: ",
        &initial,
        Completion::Files,
        "file",
        |ed, input| {
            let mut path = util::expand_path(&input);
            if path.is_dir() {
                path.push(ed.buffer().name());
            }
            let path = std::path::absolute(&path).unwrap_or(path);
            if path.exists() && ed.buffer().path() != Some(path.as_path()) {
                let prompt = format!(
                    "File {} exists; overwrite? (y or n) ",
                    util::abbreviate(&path)
                );
                ed.y_or_n(
                    prompt,
                    Box::new(move |ed, yes| {
                        if yes {
                            if let Err(e) = write_to(ed, path) {
                                ed.message(e.0);
                            }
                        }
                    }),
                );
                return Ok(());
            }
            write_to(ed, path)
        },
    )
}

fn write_to(ed: &mut Editor, path: PathBuf) -> CommandResult {
    ed.main_buf_mut().set_path(path.clone());
    let name = ed.unique_name(&rustmacs_core::buffer::file_name(&path), Some(ed.current));
    ed.main_buf_mut().set_name(name);
    save_current(ed)
}

fn save_buffers_kill_terminal(ctx: &mut CommandContext<'_>) -> CommandResult {
    let pending: Vec<usize> = ctx
        .editor
        .buffers
        .iter()
        .enumerate()
        .filter(|(_, b)| b.is_modified() && b.path().is_some())
        .map(|(i, _)| i)
        .collect();
    ask_to_save(ctx.editor, pending, false);
    Ok(())
}

/// Asks about each modified file in turn, then exits.
fn ask_to_save(ed: &mut Editor, mut pending: Vec<usize>, unsaved: bool) {
    if pending.is_empty() {
        if unsaved {
            ed.y_or_n(
                "Modified buffers exist; exit anyway? (y or n) ".into(),
                Box::new(|ed, yes| ed.quit = yes),
            );
        } else {
            ed.quit = true;
        }
        return;
    }
    let idx = pending.remove(0);
    let shown = ed.buffers[idx]
        .path()
        .map(util::abbreviate)
        .unwrap_or_default();
    ed.y_or_n(
        format!("Save file {shown}? (y or n) "),
        Box::new(move |ed, yes| {
            if !yes {
                return ask_to_save(ed, pending, true);
            }
            match ed.buffers[idx].save() {
                Ok(()) => ask_to_save(ed, pending, unsaved),
                Err(e) => ed.message(format!("Error saving {shown}: {e}")),
            }
        }),
    );
}
