//! Switching, killing and listing buffers; major modes; `*Buffer List*`.

use rustmacs_core::Buffer;

use super::{CommandContext, CommandResult, Registry};
use crate::editor::{Editor, SCRATCH};
use crate::minibuffer::Completion;
use crate::window::Split;
use crate::{modes, util, view};

const BUFFER_LIST: &str = "*Buffer List*";

pub(super) fn register(r: &mut Registry) {
    r.add("switch-to-buffer", switch_to_buffer);
    r.add("kill-buffer", kill_buffer);
    r.add("list-buffers", list_buffers);
    r.add("previous-buffer", previous_buffer);
    r.add("next-buffer", next_buffer);
    r.add("revert-buffer", revert_buffer);
    r.add("quit-window", quit_window);
    r.add("buffer-menu-select", buffer_menu_select);
    r.add("buffer-menu-other-window", buffer_menu_other_window);
    r.add("buffer-menu-delete", buffer_menu_delete);
    r.add("buffer-menu-unmark", buffer_menu_unmark);
    r.add("buffer-menu-execute", buffer_menu_execute);
    r.add("buffer-menu-refresh", buffer_menu_refresh);
    for mode in modes::all() {
        r.add(mode.name, set_major_mode);
    }
}

fn switch_to_buffer(ctx: &mut CommandContext<'_>) -> CommandResult {
    let ed = &mut *ctx.editor;
    let default = ed
        .other_buffer(ed.cur())
        .map(|i| ed.buffers[i].name().to_owned());
    let prompt = match &default {
        Some(d) => format!("Switch to buffer (default {d}): "),
        None => "Switch to buffer: ".into(),
    };
    ed.read_from_minibuffer(
        prompt,
        "",
        Completion::Buffers {
            require_match: false,
        },
        "buffer",
        move |ed, input| {
            let name = if input.is_empty() {
                default.unwrap_or_else(|| SCRATCH.into())
            } else {
                input
            };
            let idx = match ed.buffer_index(&name) {
                Some(idx) => idx,
                None => ed.add_buffer(Buffer::new(name)),
            };
            ed.show_buffer(idx);
            Ok(())
        },
    )
}

fn kill_buffer(ctx: &mut CommandContext<'_>) -> CommandResult {
    let current = ctx.editor.buffer().name().to_owned();
    ctx.editor.read_from_minibuffer(
        format!("Kill buffer (default {current}): "),
        "",
        Completion::Buffers {
            require_match: true,
        },
        "buffer",
        move |ed, input| {
            let name = if input.is_empty() { current } else { input };
            if ed.buffer_index(&name).is_none() {
                return Err(format!("No such buffer: {name}").into());
            }
            kill_buffers_asking(ed, vec![name]);
            Ok(())
        },
    )
}

/// Kills the named buffers in turn, asking before killing a modified file
/// buffer, then refreshes `*Buffer List*` if it exists.
fn kill_buffers_asking(ed: &mut Editor, mut names: Vec<String>) {
    if names.is_empty() {
        if let Some(idx) = ed.buffer_index(BUFFER_LIST) {
            refresh_buffer_menu(ed, idx);
        }
        return;
    }
    let name = names.remove(0);
    let Some(idx) = ed.buffer_index(&name) else {
        return kill_buffers_asking(ed, names);
    };
    let b = &ed.buffers[idx];
    if b.is_modified() && b.path().is_some() {
        ed.y_or_n(
            format!("Buffer {name} modified; kill anyway? (y or n) "),
            Box::new(move |ed, yes| {
                if yes {
                    if let Some(idx) = ed.buffer_index(&name) {
                        ed.kill_buffer_now(idx);
                    }
                }
                kill_buffers_asking(ed, names);
            }),
        );
    } else {
        ed.kill_buffer_now(idx);
        kill_buffers_asking(ed, names);
    }
}

/// Buffers that `previous-buffer` / `next-buffer` cycle through.
fn cycle_buffer(ed: &mut Editor, step: isize) {
    let n = ed.buffers.len() as isize;
    let mut idx = ed.cur() as isize;
    for _ in 0..n {
        idx = (idx + step).rem_euclid(n);
        if !ed.buffers[idx as usize].name().starts_with(' ') {
            break;
        }
    }
    ed.show_buffer(idx as usize);
}

fn previous_buffer(ctx: &mut CommandContext<'_>) -> CommandResult {
    cycle_buffer(ctx.editor, -1);
    Ok(())
}

fn next_buffer(ctx: &mut CommandContext<'_>) -> CommandResult {
    cycle_buffer(ctx.editor, 1);
    Ok(())
}

fn revert_buffer(ctx: &mut CommandContext<'_>) -> CommandResult {
    let ed = &mut *ctx.editor;
    let Some(path) = ed.buffer().path().map(|p| p.to_path_buf()) else {
        return Err("Buffer does not seem to be associated with any file".into());
    };
    let idx = ed.cur();
    ed.y_or_n(
        format!(
            "Revert buffer from file {}? (y or n) ",
            util::abbreviate(&path)
        ),
        Box::new(move |ed, yes| {
            if !yes {
                return;
            }
            let name = ed.buffers[idx].name().to_owned();
            match ed.buffers[idx].revert() {
                Ok(()) => {
                    ed.disk_warned.remove(&path);
                    ed.message(format!("Reverted {name}"));
                }
                Err(e) => ed.message(format!("Cannot revert {name}: {e}")),
            }
        }),
    );
    Ok(())
}

fn set_major_mode(ctx: &mut CommandContext<'_>) -> CommandResult {
    let name = ctx.editor.this_command.clone();
    ctx.editor.main_buf_mut().set_major_mode(name);
    Ok(())
}

/// `q`: delete a window made for this buffer, or show another buffer.
fn quit_window(ctx: &mut CommandContext<'_>) -> CommandResult {
    let ed = &mut *ctx.editor;
    let cur = ed.cur();
    // Bury the buffer: least recently used.
    ed.buffer_order.retain(|&b| b != cur);
    ed.buffer_order.push(cur);
    if ed.window().temporary && ed.windows.len() > 1 {
        return ed.delete_window(ed.selected);
    }
    if let Some(other) = ed.other_buffer(cur) {
        ed.show_buffer(other);
        ed.buffer_order.retain(|&b| b != cur);
        ed.buffer_order.push(cur);
    }
    Ok(())
}

// ---- *Buffer List* ---------------------------------------------------------

fn list_buffers(ctx: &mut CommandContext<'_>) -> CommandResult {
    let ed = &mut *ctx.editor;
    let current = ed.cur();
    let idx = match ed.buffer_index(BUFFER_LIST) {
        Some(idx) => idx,
        None => {
            let mut b = Buffer::new(BUFFER_LIST);
            b.disable_undo();
            b.set_read_only(true);
            b.set_major_mode("buffer-menu-mode");
            ed.add_buffer(b)
        }
    };
    fill_buffer_menu(ed, idx, Some(current));
    if ed.cur() != idx {
        // Show the list in another window and select it.
        let target = if ed.windows.len() == 1 {
            ed.split_window(Split::Below).ok().map(|()| {
                let id = ed.windows.len() - 1;
                ed.windows[id].temporary = true;
                id
            })
        } else {
            next_window(ed)
        };
        if let Some(id) = target {
            ed.select_window(id);
        }
        ed.show_buffer(idx);
    }
    let first_entry = ed.buffers[idx].line_to_char(1);
    ed.buffers[idx].set_point(first_entry);
    Ok(())
}

fn next_window(ed: &Editor) -> Option<usize> {
    let order = ed.window_order();
    let pos = order.iter().position(|&w| w == ed.selected)?;
    order.get((pos + 1) % order.len()).copied()
}

/// Rewrites `*Buffer List*`, keeping point on the same line.
fn refresh_buffer_menu(ed: &mut Editor, idx: usize) {
    let current = ed
        .buffer_menu
        .iter()
        .find(|(_, cur)| *cur)
        .and_then(|(name, _)| ed.buffer_index(name));
    fill_buffer_menu(ed, idx, current);
}

fn fill_buffer_menu(ed: &mut Editor, idx: usize, current: Option<usize>) {
    let entries: Vec<usize> = ed
        .buffer_order
        .iter()
        .copied()
        .filter(|&b| !ed.buffers[b].name().starts_with(' '))
        .collect();
    let tab = ed.config.tab_width;
    let name_width = entries
        .iter()
        .map(|&b| view::str_width(ed.buffers[b].name(), tab))
        .max()
        .unwrap_or(0)
        .clamp(6, 30);
    let pad = |s: &str, w: usize| {
        let mut s = s.to_owned();
        let width = view::str_width(&s, tab);
        s.push_str(&" ".repeat(w.saturating_sub(width)));
        s
    };
    let mut text = format!(
        "CRM {} {:>8}  {:<12} File\n",
        pad("Buffer", name_width),
        "Size",
        "Mode"
    );
    for &b in &entries {
        let buf = &ed.buffers[b];
        text.push(if Some(b) == current { '.' } else { ' ' });
        text.push(if buf.is_read_only() { '%' } else { ' ' });
        text.push(if buf.is_modified() { '*' } else { ' ' });
        let file = buf.path().map(util::abbreviate).unwrap_or_default();
        let mode = modes::by_name(buf.major_mode()).display;
        let line = format!(
            " {} {:>8}  {:<12} {file}",
            pad(buf.name(), name_width),
            buf.len_chars(),
            mode
        );
        text.push_str(line.trim_end());
        text.push('\n');
    }
    ed.buffer_menu = entries
        .iter()
        .map(|&b| (ed.buffers[b].name().to_owned(), Some(b) == current))
        .collect();
    let b = &mut ed.buffers[idx];
    let line = b.char_to_line(b.point());
    edit_read_only(b, |b| {
        let len = b.len_chars();
        let _ = b.replace(0, len, &text);
    });
    let max_line = b.len_lines().saturating_sub(2).max(1);
    let pos = b.line_to_char(line.clamp(1, max_line));
    b.set_point(pos);
}

/// Edits a read-only buffer without marking it modified.
fn edit_read_only(b: &mut Buffer, f: impl FnOnce(&mut Buffer)) {
    b.set_read_only(false);
    f(b);
    b.set_read_only(true);
    b.set_modified(false);
}

/// The entry index of the line at point in `*Buffer List*`.
fn menu_entry(ed: &Editor) -> Result<usize, &'static str> {
    if ed.buffer().name() != BUFFER_LIST {
        return Err("Not in the buffer list");
    }
    let line = ed.buffer().char_to_line(ed.buffer().point());
    match line.checked_sub(1) {
        Some(i) if i < ed.buffer_menu.len() => Ok(i),
        _ => Err("No buffer on this line"),
    }
}

fn menu_buffer(ed: &Editor) -> Result<usize, String> {
    let entry = menu_entry(ed)?;
    let name = &ed.buffer_menu[entry].0;
    ed.buffer_index(name)
        .ok_or_else(|| format!("Buffer {name} has been killed"))
}

fn buffer_menu_select(ctx: &mut CommandContext<'_>) -> CommandResult {
    let ed = &mut *ctx.editor;
    let idx = menu_buffer(ed)?;
    ed.windows[ed.selected].temporary = false;
    ed.show_buffer(idx);
    Ok(())
}

fn buffer_menu_other_window(ctx: &mut CommandContext<'_>) -> CommandResult {
    let ed = &mut *ctx.editor;
    let idx = menu_buffer(ed)?;
    let target = if ed.windows.len() == 1 {
        ed.split_window(Split::Below)?;
        Some(ed.windows.len() - 1)
    } else {
        next_window(ed)
    };
    if let Some(id) = target {
        ed.select_window(id);
    }
    ed.show_buffer(idx);
    Ok(())
}

/// Sets the flag column of the line at point and moves to the next line.
fn set_menu_flag(ed: &mut Editor, flag: impl FnOnce(bool) -> char) -> CommandResult {
    let entry = menu_entry(ed)?;
    let c = flag(ed.buffer_menu[entry].1);
    let b = ed.main_buf_mut();
    let start = b.line_to_char(entry + 1);
    edit_read_only(b, |b| {
        let _ = b.replace(start, start + 1, c.encode_utf8(&mut [0; 4]));
    });
    let next = b.line_to_char((entry + 2).min(b.len_lines().saturating_sub(2).max(1)));
    b.set_point(next);
    Ok(())
}

fn buffer_menu_delete(ctx: &mut CommandContext<'_>) -> CommandResult {
    set_menu_flag(ctx.editor, |_| 'D')
}

fn buffer_menu_unmark(ctx: &mut CommandContext<'_>) -> CommandResult {
    set_menu_flag(ctx.editor, |current| if current { '.' } else { ' ' })
}

fn buffer_menu_execute(ctx: &mut CommandContext<'_>) -> CommandResult {
    let ed = &mut *ctx.editor;
    menu_entry(ed).or_else(|e| match e {
        "No buffer on this line" => Ok(0),
        e => Err(e),
    })?;
    let b = ed.buffer();
    let names: Vec<String> = ed
        .buffer_menu
        .iter()
        .enumerate()
        .filter(|(i, _)| b.char_at(b.line_to_char(i + 1)) == Some('D'))
        .map(|(_, (name, _))| name.clone())
        .collect();
    kill_buffers_asking(ed, names);
    Ok(())
}

fn buffer_menu_refresh(ctx: &mut CommandContext<'_>) -> CommandResult {
    let ed = &mut *ctx.editor;
    menu_entry(ed).or_else(|e| match e {
        "No buffer on this line" => Ok(0),
        e => Err(e),
    })?;
    let idx = ed.cur();
    refresh_buffer_menu(ed, idx);
    Ok(())
}
