//! Cursor movement and scrolling.

use rustmacs_core::text::{
    backward_word, forward_word, next_grapheme_boundary, prev_grapheme_boundary,
};

use super::{CommandContext, CommandError, CommandResult, Registry};
use crate::view;

pub(super) fn register(r: &mut Registry) {
    r.add("forward-char", forward_char);
    r.add("backward-char", backward_char);
    r.add("next-line", next_line);
    r.add("previous-line", previous_line);
    r.add("move-beginning-of-line", move_beginning_of_line);
    r.add("move-end-of-line", move_end_of_line);
    r.add("forward-word", forward_word_cmd);
    r.add("backward-word", backward_word_cmd);
    r.add("beginning-of-buffer", beginning_of_buffer);
    r.add("end-of-buffer", end_of_buffer);
    r.add("scroll-up-command", scroll_up_command);
    r.add("scroll-down-command", scroll_down_command);
    r.add("recenter-top-bottom", recenter_top_bottom);
}

fn forward_char(ctx: &mut CommandContext<'_>) -> CommandResult {
    let n = ctx.count();
    move_chars(ctx, n)
}

fn backward_char(ctx: &mut CommandContext<'_>) -> CommandResult {
    let n = ctx.count();
    move_chars(ctx, -n)
}

/// Moves `n` graphemes (negative = backward).
fn move_chars(ctx: &mut CommandContext<'_>, n: i64) -> CommandResult {
    let b = ctx.editor.buf_mut();
    let mut p = b.point();
    let mut result = Ok(());
    for _ in 0..n.unsigned_abs() {
        if n > 0 {
            if p >= b.len_chars() {
                result = Err(CommandError::new("End of buffer"));
                break;
            }
            p = next_grapheme_boundary(b.rope(), p);
        } else {
            if p == 0 {
                result = Err(CommandError::new("Beginning of buffer"));
                break;
            }
            p = prev_grapheme_boundary(b.rope(), p);
        }
    }
    b.set_point(p);
    result
}

fn next_line(ctx: &mut CommandContext<'_>) -> CommandResult {
    let n = ctx.count();
    move_lines(ctx, n)
}

fn previous_line(ctx: &mut CommandContext<'_>) -> CommandResult {
    let n = ctx.count();
    move_lines(ctx, -n)
}

/// Moves `n` logical lines, keeping the goal column across consecutive moves.
fn move_lines(ctx: &mut CommandContext<'_>, n: i64) -> CommandResult {
    let ed = &mut *ctx.editor;
    let continuing = matches!(ed.last_command.as_str(), "next-line" | "previous-line");
    let tab = ed.config.tab_width;
    let saved_goal = if continuing { ed.goal_column } else { None };
    let b = ed.buf_mut();
    let p = b.point();
    let line = b.char_to_line(p);
    let goal = saved_goal
        .unwrap_or_else(|| view::display_col(&b.line_string(line), p - b.line_to_char(line), tab));
    let last = b.len_lines() - 1;
    let target = line as i64 + n;
    let (target, error) = if target < 0 {
        (0, Some("Beginning of buffer"))
    } else if target as usize > last {
        (last, Some("End of buffer"))
    } else {
        (target as usize, None)
    };
    if let (Some(msg), true) = (error, target == line) {
        // Already on the first/last line: go to the buffer edge.
        b.set_point(if n < 0 { 0 } else { b.len_chars() });
        return Err(msg.into());
    }
    let start = b.line_to_char(target);
    b.set_point(start + view::char_at_col(&b.line_string(target), goal, tab));
    ed.goal_column = Some(goal);
    Ok(())
}

fn move_beginning_of_line(ctx: &mut CommandContext<'_>) -> CommandResult {
    let b = ctx.editor.buf_mut();
    let line = b.char_to_line(b.point());
    b.set_point(b.line_to_char(line));
    Ok(())
}

fn move_end_of_line(ctx: &mut CommandContext<'_>) -> CommandResult {
    let b = ctx.editor.buf_mut();
    let line = b.char_to_line(b.point());
    b.set_point(b.line_end(line));
    Ok(())
}

fn forward_word_cmd(ctx: &mut CommandContext<'_>) -> CommandResult {
    let n = ctx.count();
    move_words(ctx, n)
}

fn backward_word_cmd(ctx: &mut CommandContext<'_>) -> CommandResult {
    let n = ctx.count();
    move_words(ctx, -n)
}

fn move_words(ctx: &mut CommandContext<'_>, n: i64) -> CommandResult {
    let b = ctx.editor.buf_mut();
    let mut p = b.point();
    for _ in 0..n.unsigned_abs() {
        p = if n > 0 {
            forward_word(b.rope(), p)
        } else {
            backward_word(b.rope(), p)
        };
    }
    b.set_point(p);
    Ok(())
}

/// Pushes the mark (unless the region is active) before a long jump.
fn push_mark_for_jump(ctx: &mut CommandContext<'_>) {
    let b = ctx.editor.buf_mut();
    if !b.mark_active() {
        let p = b.point();
        b.push_mark(p, false);
        ctx.editor.message("Mark set");
    }
}

fn beginning_of_buffer(ctx: &mut CommandContext<'_>) -> CommandResult {
    push_mark_for_jump(ctx);
    ctx.editor.buf_mut().set_point(0);
    Ok(())
}

fn end_of_buffer(ctx: &mut CommandContext<'_>) -> CommandResult {
    push_mark_for_jump(ctx);
    let b = ctx.editor.buf_mut();
    b.set_point(b.len_chars());
    Ok(())
}

/// Rows scrolled by a full-screen scroll (keeps two rows of context).
fn screen_step(ctx: &CommandContext<'_>) -> usize {
    match ctx.prefix_arg {
        Some(n) if !ctx.raw_prefix => n.unsigned_abs() as usize,
        _ => ctx.editor.text_height().saturating_sub(2).max(1),
    }
}

pub(super) fn scroll_up_command(ctx: &mut CommandContext<'_>) -> CommandResult {
    let n = screen_step(ctx);
    let ed = &mut *ctx.editor;
    let (_, _, end_visible) = ed.last_visible();
    if end_visible {
        let b = ed.main_buf_mut();
        if b.point() == b.len_chars() {
            return Err("End of buffer".into());
        }
        let len = b.len_chars();
        b.set_point(len);
        return Ok(());
    }
    ed.scroll_window_down(n);
    let top = (ed.window().top_line, ed.window().top_row);
    if ed.point_row() < top {
        let p = ed.row_start(top.0, top.1);
        ed.main_buf_mut().set_point(p);
    }
    Ok(())
}

pub(super) fn scroll_down_command(ctx: &mut CommandContext<'_>) -> CommandResult {
    let n = screen_step(ctx);
    let ed = &mut *ctx.editor;
    if ed.window().top_line == 0 && ed.window().top_row == 0 {
        let b = ed.main_buf_mut();
        if b.point() == 0 {
            return Err("Beginning of buffer".into());
        }
        b.set_point(0);
        return Ok(());
    }
    ed.scroll_window_up(n);
    let (line, row, _) = ed.last_visible();
    if ed.point_row() > (line, row) {
        let p = ed.row_start(line, row);
        ed.main_buf_mut().set_point(p);
    }
    Ok(())
}

/// `C-l`: point row to the middle, then top, then bottom of the window.
fn recenter_top_bottom(ctx: &mut CommandContext<'_>) -> CommandResult {
    let ed = &mut *ctx.editor;
    ed.recenter_step = if ed.last_command == "recenter-top-bottom" {
        (ed.recenter_step + 1) % 3
    } else {
        0
    };
    let h = ed.text_height();
    let row = match ed.recenter_step {
        0 => h / 2,
        1 => 0,
        _ => h - 1,
    };
    ed.recenter_at(row);
    ed.redraw_requested = true;
    Ok(())
}
