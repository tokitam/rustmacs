//! Killing (cutting), copying and yanking; the mark.

use rustmacs_core::text::{backward_word, forward_word};

use super::{CommandContext, CommandResult, Registry};
use crate::editor::Editor;

/// `this_command` value shared by all kill commands, so consecutive kills
/// append to the same kill-ring entry.
const KILL: &str = "kill-region";

pub(super) fn register(r: &mut Registry) {
    r.add("kill-line", kill_line);
    r.add("kill-word", kill_word);
    r.add("backward-kill-word", backward_kill_word);
    r.add("kill-region", kill_region);
    r.add("kill-ring-save", kill_ring_save);
    r.add("yank", yank);
    r.add("yank-pop", yank_pop);
    r.add("set-mark-command", set_mark_command);
    r.add("exchange-point-and-mark", exchange_point_and_mark);
}

/// Deletes `start..end` and saves it in the kill ring. `backward` prepends
/// when appending to the previous kill.
fn kill(ed: &mut Editor, start: usize, end: usize, backward: bool) -> CommandResult {
    let text = ed.buf_mut().delete(start, end)?;
    if ed.last_command == KILL {
        ed.kill_ring.append(&text, backward);
    } else {
        ed.kill_ring.push(text);
    }
    ed.copy_to_clipboard();
    ed.this_command = KILL.into();
    Ok(())
}

fn kill_line(ctx: &mut CommandContext<'_>) -> CommandResult {
    let b = ctx.editor.buf();
    let p = b.point();
    let line = b.char_to_line(p);
    match ctx.prefix_arg {
        Some(n) if n > 0 => {
            let end = b.line_to_char(line + n as usize);
            kill(ctx.editor, p, end, false)
        }
        Some(n) => {
            let start = b.line_to_char(line.saturating_sub(n.unsigned_abs() as usize));
            kill(ctx.editor, start, p, true)
        }
        None => {
            if p == b.len_chars() {
                return Err("End of buffer".into());
            }
            let eol = b.line_end(line);
            // Kill through the newline when only whitespace remains.
            let end = if b.slice(p, eol).trim().is_empty() {
                (eol + 1).min(b.len_chars())
            } else {
                eol
            };
            kill(ctx.editor, p, end, false)
        }
    }
}

fn kill_word(ctx: &mut CommandContext<'_>) -> CommandResult {
    let n = ctx.count().unsigned_abs().max(1);
    let b = ctx.editor.buf();
    let start = b.point();
    let end = (0..n).fold(start, |p, _| forward_word(b.rope(), p));
    kill(ctx.editor, start, end, false)
}

fn backward_kill_word(ctx: &mut CommandContext<'_>) -> CommandResult {
    let n = ctx.count().unsigned_abs().max(1);
    let b = ctx.editor.buf();
    let end = b.point();
    let start = (0..n).fold(end, |p, _| backward_word(b.rope(), p));
    kill(ctx.editor, start, end, true)
}

fn region(ed: &Editor) -> Result<(usize, usize), &'static str> {
    ed.buf()
        .region()
        .ok_or("The mark is not set now, so there is no region")
}

fn kill_region(ctx: &mut CommandContext<'_>) -> CommandResult {
    let (start, end) = region(ctx.editor)?;
    let backward = ctx.editor.buf().point() == start && start != end;
    kill(ctx.editor, start, end, backward)
}

fn kill_ring_save(ctx: &mut CommandContext<'_>) -> CommandResult {
    let (start, end) = region(ctx.editor)?;
    let text = ctx.editor.buf().slice(start, end);
    ctx.editor.kill_ring.push(text);
    ctx.editor.copy_to_clipboard();
    ctx.editor.buf_mut().deactivate_mark();
    Ok(())
}

fn yank(ctx: &mut CommandContext<'_>) -> CommandResult {
    let ed = &mut *ctx.editor;
    // `C-y` with a numeric argument N yanks the Nth most recent kill.
    if let (Some(n), false) = (ctx.prefix_arg, ctx.raw_prefix) {
        ed.kill_ring.rotate(n - 1);
    }
    let Some(text) = ed.kill_ring.current().map(str::to_owned) else {
        return Err("Kill ring is empty".into());
    };
    let b = ed.buf_mut();
    let start = b.point();
    b.push_mark(start, false);
    b.insert_at_point(&text)?;
    // `C-u C-y` leaves point before the yanked text.
    if ctx.raw_prefix {
        b.exchange_point_and_mark();
        b.deactivate_mark();
    }
    Ok(())
}

fn yank_pop(ctx: &mut CommandContext<'_>) -> CommandResult {
    let ed = &mut *ctx.editor;
    if ed.last_command != "yank" {
        return Err("Previous command was not a yank".into());
    }
    let Some(text) = ed
        .kill_ring
        .rotate(ctx.prefix_arg.unwrap_or(1))
        .map(str::to_owned)
    else {
        return Err("Kill ring is empty".into());
    };
    let (start, end) = region(ed)?;
    let b = ed.buf_mut();
    b.replace(start, end, &text)?;
    b.set_point(start + text.chars().count());
    ed.this_command = "yank".into();
    Ok(())
}

fn set_mark_command(ctx: &mut CommandContext<'_>) -> CommandResult {
    let repeated = ctx.editor.last_command == "set-mark-command";
    let b = ctx.editor.buf_mut();
    // `C-u C-SPC` jumps to the mark and pops the mark ring.
    if ctx.prefix_arg.is_some() {
        if !b.pop_mark() {
            return Err("No mark set in this buffer".into());
        }
        return Ok(());
    }
    let p = b.point();
    if repeated && b.mark_active() && b.mark() == Some(p) {
        b.deactivate_mark();
        ctx.editor.message("Mark deactivated");
    } else {
        b.push_mark(p, true);
        ctx.editor.message("Mark set");
    }
    Ok(())
}

fn exchange_point_and_mark(ctx: &mut CommandContext<'_>) -> CommandResult {
    if !ctx.editor.buf_mut().exchange_point_and_mark() {
        return Err("No mark set in this buffer".into());
    }
    Ok(())
}
