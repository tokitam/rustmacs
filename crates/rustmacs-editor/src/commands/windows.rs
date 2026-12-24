//! Splitting, deleting and moving between windows.

use super::{CommandContext, CommandResult, Registry, movement};
use crate::window::Split;

pub(super) fn register(r: &mut Registry) {
    r.add("split-window-below", split_window_below);
    r.add("split-window-right", split_window_right);
    r.add("delete-window", delete_window);
    r.add("delete-other-windows", delete_other_windows);
    r.add("other-window", other_window);
    r.add("scroll-other-window", scroll_other_window);
    r.add("scroll-other-window-down", scroll_other_window_down);
}

fn split_window_below(ctx: &mut CommandContext<'_>) -> CommandResult {
    ctx.editor.split_window(Split::Below)
}

fn split_window_right(ctx: &mut CommandContext<'_>) -> CommandResult {
    ctx.editor.split_window(Split::Right)
}

fn delete_window(ctx: &mut CommandContext<'_>) -> CommandResult {
    let id = ctx.editor.selected;
    ctx.editor.delete_window(id)
}

fn delete_other_windows(ctx: &mut CommandContext<'_>) -> CommandResult {
    ctx.editor.delete_other_windows();
    Ok(())
}

/// The window `n` steps from the selected one in cyclic order.
fn nth_window(ctx: &CommandContext<'_>, n: i64) -> usize {
    let order = ctx.editor.window_order();
    let pos = order
        .iter()
        .position(|&w| w == ctx.editor.selected)
        .unwrap_or(0) as i64;
    order[(pos + n).rem_euclid(order.len() as i64) as usize]
}

fn other_window(ctx: &mut CommandContext<'_>) -> CommandResult {
    let id = nth_window(ctx, ctx.count());
    ctx.editor.select_window(id);
    Ok(())
}

/// Runs a scroll command in the next window, then comes back.
fn in_other_window(
    ctx: &mut CommandContext<'_>,
    scroll: fn(&mut CommandContext<'_>) -> CommandResult,
) -> CommandResult {
    if ctx.editor.windows.len() == 1 {
        return Err("There is no other window".into());
    }
    let here = ctx.editor.selected;
    let other = nth_window(ctx, 1);
    ctx.editor.select_window(other);
    let result = scroll(ctx);
    ctx.editor.select_window(here);
    result
}

fn scroll_other_window(ctx: &mut CommandContext<'_>) -> CommandResult {
    in_other_window(ctx, movement::scroll_up_command)
}

fn scroll_other_window_down(ctx: &mut CommandContext<'_>) -> CommandResult {
    in_other_window(ctx, movement::scroll_down_command)
}
