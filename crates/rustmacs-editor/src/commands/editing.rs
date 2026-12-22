//! Inserting, deleting, transposing and changing case; undo.

use rustmacs_core::text::{
    backward_word, forward_word, is_word_char, next_grapheme_boundary, prev_grapheme_boundary,
};
use rustmacs_keymap::{Key, KeyCode};

use super::{CommandContext, CommandError, CommandResult, Registry};
use crate::view;

pub(super) fn register(r: &mut Registry) {
    r.add("self-insert-command", self_insert_command);
    r.add("insert-pasted-text", insert_pasted_text);
    r.add("newline", newline);
    r.add("open-line", open_line);
    r.add("delete-char", delete_char);
    r.add("delete-backward-char", delete_backward_char);
    r.add("transpose-chars", transpose_chars);
    r.add("transpose-words", transpose_words);
    r.add("upcase-word", upcase_word);
    r.add("downcase-word", downcase_word);
    r.add("capitalize-word", capitalize_word);
    r.add("indent-for-tab-command", indent_for_tab_command);
    r.add("quoted-insert", quoted_insert);
    r.add("undo", undo);
}

/// `n` copies of `s` (nothing for a non-positive count).
fn repeated(s: &str, n: i64) -> String {
    s.repeat(n.max(0) as usize)
}

fn self_insert_command(ctx: &mut CommandContext<'_>) -> CommandResult {
    let Some(c) = ctx.key.and_then(|k| k.printable_char()) else {
        return Ok(());
    };
    let text = repeated(c.encode_utf8(&mut [0; 4]), ctx.count());
    ctx.editor.buf_mut().insert_at_point(&text)?;
    Ok(())
}

fn insert_pasted_text(ctx: &mut CommandContext<'_>) -> CommandResult {
    if let Some(text) = ctx.editor.pending_paste.take() {
        ctx.editor.buf_mut().insert_at_point(&text)?;
    }
    Ok(())
}

fn newline(ctx: &mut CommandContext<'_>) -> CommandResult {
    let text = repeated("\n", ctx.count());
    ctx.editor.buf_mut().insert_at_point(&text)?;
    Ok(())
}

fn open_line(ctx: &mut CommandContext<'_>) -> CommandResult {
    let text = repeated("\n", ctx.count());
    let b = ctx.editor.buf_mut();
    let p = b.point();
    b.insert_at_point(&text)?;
    b.set_point(p);
    Ok(())
}

fn delete_char(ctx: &mut CommandContext<'_>) -> CommandResult {
    let n = ctx.count();
    let b = ctx.editor.buf_mut();
    let p = b.point();
    let mut end = p;
    for _ in 0..n.max(1) {
        if end >= b.len_chars() {
            break;
        }
        end = next_grapheme_boundary(b.rope(), end);
    }
    if end == p {
        return Err("End of buffer".into());
    }
    b.delete(p, end)?;
    Ok(())
}

fn delete_backward_char(ctx: &mut CommandContext<'_>) -> CommandResult {
    let n = ctx.count();
    let b = ctx.editor.buf_mut();
    // Like `delete-active-region`: with an active region, delete it.
    if b.mark_active() {
        if let Some((start, end)) = b.region() {
            b.delete(start, end)?;
            return Ok(());
        }
    }
    let p = b.point();
    let mut start = p;
    for _ in 0..n.max(1) {
        if start == 0 {
            break;
        }
        start = prev_grapheme_boundary(b.rope(), start);
    }
    if start == p {
        return Err("Beginning of buffer".into());
    }
    b.delete(start, p)?;
    Ok(())
}

fn transpose_chars(ctx: &mut CommandContext<'_>) -> CommandResult {
    let b = ctx.editor.buf_mut();
    let p = b.point();
    let rope = b.rope();
    let at_eol = p == b.line_end(b.char_to_line(p));
    // At end of line, swap the two graphemes before point.
    let (mid, end) = if at_eol {
        (prev_grapheme_boundary(rope, p), p)
    } else {
        (p, next_grapheme_boundary(rope, p))
    };
    let start = prev_grapheme_boundary(rope, mid);
    if start == mid || mid == end {
        return Err("Don't have two things to transpose".into());
    }
    let swapped = format!("{}{}", b.slice(mid, end), b.slice(start, mid));
    b.replace(start, end, &swapped)?;
    b.set_point(end);
    Ok(())
}

fn transpose_words(ctx: &mut CommandContext<'_>) -> CommandResult {
    let b = ctx.editor.buf_mut();
    let rope = b.rope();
    let end2 = forward_word(rope, b.point());
    let start2 = backward_word(rope, end2);
    let start1 = backward_word(rope, start2);
    let end1 = forward_word(rope, start1);
    if start1 >= start2 || end1 > start2 || start2 >= end2 {
        return Err("Don't have two things to transpose".into());
    }
    let text = format!(
        "{}{}{}",
        b.slice(start2, end2),
        b.slice(end1, start2),
        b.slice(start1, end1)
    );
    b.replace(start1, end2, &text)?;
    b.set_point(end2);
    Ok(())
}

fn change_case_word(ctx: &mut CommandContext<'_>, f: fn(&str) -> String) -> CommandResult {
    let n = ctx.count().unsigned_abs().max(1);
    let b = ctx.editor.buf_mut();
    let start = b.point();
    let mut end = start;
    for _ in 0..n {
        end = forward_word(b.rope(), end);
    }
    let text = b.slice(start, end);
    let changed = f(&text);
    if changed != text {
        b.replace(start, end, &changed)?;
    }
    b.set_point(start + changed.chars().count());
    Ok(())
}

fn capitalize(s: &str) -> String {
    let mut in_word = false;
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if is_word_char(c) {
            if in_word {
                out.extend(c.to_lowercase());
            } else {
                out.extend(c.to_uppercase());
            }
            in_word = true;
        } else {
            out.push(c);
            in_word = false;
        }
    }
    out
}

fn upcase_word(ctx: &mut CommandContext<'_>) -> CommandResult {
    change_case_word(ctx, str::to_uppercase)
}

fn downcase_word(ctx: &mut CommandContext<'_>) -> CommandResult {
    change_case_word(ctx, str::to_lowercase)
}

fn capitalize_word(ctx: &mut CommandContext<'_>) -> CommandResult {
    change_case_word(ctx, capitalize)
}

fn indent_for_tab_command(ctx: &mut CommandContext<'_>) -> CommandResult {
    let tab = ctx.editor.config.tab_width;
    let use_tabs = ctx.editor.config.indent_tabs_mode;
    let b = ctx.editor.buf_mut();
    let p = b.point();
    let line = b.char_to_line(p);
    let text = if use_tabs {
        "\t".to_owned()
    } else {
        let col = view::display_col(&b.line_string(line), p - b.line_to_char(line), tab);
        " ".repeat(tab - col % tab)
    };
    b.insert_at_point(&text)?;
    Ok(())
}

/// The character `C-q` inserts for `key`.
fn literal_char(key: Key) -> Option<char> {
    match key.code {
        KeyCode::Char(' ') if key.mods.ctrl => Some('\0'),
        KeyCode::Char(c @ ('@'..='_' | 'a'..='z')) if key.mods.ctrl => {
            Some(((c.to_ascii_uppercase() as u8) & 0x1f) as char)
        }
        KeyCode::Char(c) => Some(c),
        KeyCode::Enter => Some('\r'),
        KeyCode::Tab => Some('\t'),
        KeyCode::Backspace => Some('\x7f'),
        KeyCode::Esc => Some('\x1b'),
        _ => None,
    }
}

fn quoted_insert(ctx: &mut CommandContext<'_>) -> CommandResult {
    let n = ctx.count();
    ctx.editor.read_key("C-q-", move |ed, key| {
        let Some(c) = literal_char(key) else {
            return;
        };
        let text = repeated(c.encode_utf8(&mut [0; 4]), n);
        if let Err(e) = ed.buf_mut().insert_at_point(&text) {
            ed.message(e.to_string());
        }
    });
    Ok(())
}

fn undo(ctx: &mut CommandContext<'_>) -> CommandResult {
    let continuing = ctx.editor.last_command == "undo";
    let n = ctx.count().max(1);
    let b = ctx.editor.buf_mut();
    if !continuing {
        b.undo_break_chain();
    }
    for i in 0..n {
        if !b.undo()? {
            if i == 0 {
                return Err(CommandError::new("No further undo information"));
            }
            break;
        }
    }
    ctx.editor.message("Undo");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capitalize_words() {
        assert_eq!(capitalize("hello WORLD foo-bar"), "Hello World Foo-Bar");
    }

    #[test]
    fn literal_control_chars() {
        assert_eq!(literal_char(Key::ctrl('a')), Some('\x01'));
        assert_eq!(literal_char(Key::ctrl('[')), Some('\x1b'));
        assert_eq!(literal_char(Key::plain(KeyCode::Tab)), Some('\t'));
        assert_eq!(literal_char(Key::char('x')), Some('x'));
    }
}
