//! `M-x`, prefix arguments, `C-g` and other editor-level commands.

use super::{CommandContext, CommandResult, Registry};
use crate::editor::{Editor, PrefixArg};
use crate::minibuffer::Completion;

pub(super) fn register(r: &mut Registry) {
    r.add("keyboard-quit", keyboard_quit);
    r.add("execute-extended-command", execute_extended_command);
    r.add("universal-argument", universal_argument);
    r.add("digit-argument", digit_argument);
    r.add("negative-argument", negative_argument);
    r.add("goto-line", goto_line);
    r.add("toggle-truncate-lines", toggle_truncate_lines);
    r.add("mark-whole-buffer", mark_whole_buffer);
}

fn keyboard_quit(ctx: &mut CommandContext<'_>) -> CommandResult {
    let ed = &mut *ctx.editor;
    ed.prefix = None;
    ed.minibuffer = None;
    ed.main_buf_mut().deactivate_mark();
    Err("Quit".into())
}

fn execute_extended_command(ctx: &mut CommandContext<'_>) -> CommandResult {
    let prefix = ctx.prefix_arg;
    let prompt = match prefix {
        Some(n) => format!("{n} M-x "),
        None => "M-x ".into(),
    };
    ctx.editor.read_from_minibuffer(
        prompt,
        "",
        Completion::Commands,
        "command",
        move |ed, name| {
            // Run after the current command finishes, as a top-level command.
            ed.deferred_command = Some((name, prefix.map(PrefixArg::numeric)));
            Ok(())
        },
    )
}

fn universal_argument(ctx: &mut CommandContext<'_>) -> CommandResult {
    let mut p = ctx.prefix.unwrap_or_default();
    if p.digits.is_none() {
        p.universal += 1;
    }
    ctx.editor.prefix = Some(p);
    Ok(())
}

fn digit_argument(ctx: &mut CommandContext<'_>) -> CommandResult {
    let Some(d) = ctx.key.and_then(|k| match k.code {
        rustmacs_keymap::KeyCode::Char(c) => c.to_digit(10),
        _ => None,
    }) else {
        return Ok(());
    };
    let mut p = ctx.prefix.unwrap_or_default();
    p.universal = 0;
    p.digits = Some(
        p.digits
            .unwrap_or(0)
            .saturating_mul(10)
            .saturating_add(i64::from(d)),
    );
    ctx.editor.prefix = Some(p);
    Ok(())
}

fn negative_argument(ctx: &mut CommandContext<'_>) -> CommandResult {
    let mut p = ctx.prefix.unwrap_or_default();
    p.universal = 0;
    p.negative = !p.negative;
    ctx.editor.prefix = Some(p);
    Ok(())
}

fn goto_line(ctx: &mut CommandContext<'_>) -> CommandResult {
    if let (Some(n), false) = (ctx.prefix_arg, ctx.raw_prefix) {
        go_to_line(ctx.editor, n);
        return Ok(());
    }
    ctx.editor.read_from_minibuffer(
        "Goto line: ",
        "",
        Completion::None,
        "goto-line",
        |ed, input| {
            let n: i64 = input
                .trim()
                .parse()
                .map_err(|_| format!("Invalid line number: {input}"))?;
            go_to_line(ed, n);
            Ok(())
        },
    )
}

fn go_to_line(ed: &mut Editor, n: i64) {
    let b = ed.main_buf_mut();
    let p = b.point();
    b.push_mark(p, false);
    let line = (n.max(1) as usize - 1).min(b.len_lines() - 1);
    let start = b.line_to_char(line);
    b.set_point(start);
}

/// `C-x h`: point at the start, mark at the end, region active.
fn mark_whole_buffer(ctx: &mut CommandContext<'_>) -> CommandResult {
    let b = ctx.editor.buf_mut();
    let len = b.len_chars();
    b.push_mark(len, true);
    b.set_point(0);
    ctx.editor.message("Mark set");
    Ok(())
}

fn toggle_truncate_lines(ctx: &mut CommandContext<'_>) -> CommandResult {
    let ed = &mut *ctx.editor;
    ed.config.truncate_lines = !ed.config.truncate_lines;
    for w in &mut ed.windows {
        w.top_row = 0;
    }
    let state = if ed.config.truncate_lines {
        "enabled"
    } else {
        "disabled"
    };
    ed.message(format!("Truncate long lines {state}"));
    Ok(())
}
