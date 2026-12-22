//! Scenario tests: drive the editor with key sequences, as a user would.

use std::fs;
use std::path::PathBuf;

use rustmacs_editor::keymap::{Key, parse_keys};
use rustmacs_editor::{Config, Editor};

fn editor() -> Editor {
    let mut ed = Editor::new(Config::default());
    ed.resize(40, 12);
    ed
}

/// Presses keys written in Emacs notation, e.g. `"C-x C-f"`.
fn keys(ed: &mut Editor, notation: &str) {
    for key in parse_keys(notation).unwrap() {
        ed.handle_key(key);
    }
}

/// Types literal text.
fn type_text(ed: &mut Editor, text: &str) {
    for c in text.chars() {
        match c {
            '\n' => keys(ed, "RET"),
            c => ed.handle_key(Key::char(c)),
        }
    }
}

fn text(ed: &Editor) -> String {
    ed.buffer().text()
}

/// The whole echo area line (prompt and text).
fn echo(ed: &Editor) -> String {
    let e = ed.echo_line();
    e.prompt + &e.text
}

fn point(ed: &Editor) -> usize {
    ed.buffer().point()
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rustmacs-scn-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn typing_and_line_movement() {
    let mut ed = editor();
    type_text(&mut ed, "hello\nworld");
    assert_eq!(text(&ed), "hello\nworld");
    keys(&mut ed, "C-a");
    assert_eq!(point(&ed), 6);
    keys(&mut ed, "C-p C-e");
    assert_eq!(point(&ed), 5);
    keys(&mut ed, "M-< C-f C-f C-n");
    assert_eq!(point(&ed), 8);
    keys(&mut ed, "M->");
    assert_eq!(point(&ed), 11);
}

#[test]
fn goal_column_survives_short_lines_and_wide_chars() {
    let mut ed = editor();
    type_text(&mut ed, "abcdef\nx\n日本語です");
    keys(&mut ed, "M-< C-e C-n C-n");
    // Column 6 in "日本語です" is after three wide chars.
    assert_eq!(point(&ed), 9 + 3);
    keys(&mut ed, "C-p C-p");
    assert_eq!(point(&ed), 6);
}

#[test]
fn kill_and_yank() {
    let mut ed = editor();
    type_text(&mut ed, "one\ntwo\nthree");
    keys(&mut ed, "M-< C-k C-k C-k C-k");
    assert_eq!(text(&ed), "three");
    keys(&mut ed, "M-> C-y");
    assert_eq!(text(&ed), "threeone\ntwo\n");
    keys(&mut ed, "C-p C-a C-SPC C-e M-w C-e C-y");
    assert_eq!(text(&ed), "threeone\ntwotwo\n");
}

#[test]
fn yank_pop_cycles_kills() {
    let mut ed = editor();
    type_text(&mut ed, "a b");
    keys(&mut ed, "M-< M-d C-f M-d");
    assert_eq!(text(&ed), " ");
    keys(&mut ed, "C-y");
    assert_eq!(text(&ed), " b");
    keys(&mut ed, "M-y");
    assert_eq!(text(&ed), " a");
}

#[test]
fn backward_kill_word_prepends() {
    let mut ed = editor();
    type_text(&mut ed, "foo bar baz");
    keys(&mut ed, "M-DEL M-DEL");
    assert_eq!(text(&ed), "foo ");
    keys(&mut ed, "C-y");
    assert_eq!(text(&ed), "foo bar baz");
}

#[test]
fn undo_groups_and_redo() {
    let mut ed = editor();
    type_text(&mut ed, &"x".repeat(25));
    keys(&mut ed, "C-/");
    // Typing is grouped by 20 characters.
    assert_eq!(text(&ed), "x".repeat(20));
    keys(&mut ed, "C-/");
    assert_eq!(text(&ed), "");
    keys(&mut ed, "C-/");
    assert_eq!(ed.current_message(), Some("No further undo information"));
    // Breaking the chain lets undo redo.
    keys(&mut ed, "C-f C-/");
    assert_eq!(text(&ed), "x".repeat(20));
}

#[test]
fn prefix_arguments() {
    let mut ed = editor();
    keys(&mut ed, "C-u 3 a");
    assert_eq!(text(&ed), "aaa");
    keys(&mut ed, "C-u b");
    assert_eq!(text(&ed), "aaabbbb");
    keys(&mut ed, "C-u C-u c");
    assert_eq!(text(&ed).len(), 7 + 16);
    keys(&mut ed, "M-2 M-< M-1 2 d");
    assert!(text(&ed).starts_with(&"d".repeat(12)));
}

#[test]
fn words_and_case() {
    let mut ed = editor();
    type_text(&mut ed, "hello world");
    keys(&mut ed, "M-< M-u M-f M-b M-c");
    assert_eq!(text(&ed), "HELLO World");
    keys(&mut ed, "M-< M-l");
    assert_eq!(text(&ed), "hello World");
}

#[test]
fn transpose() {
    let mut ed = editor();
    type_text(&mut ed, "ab");
    keys(&mut ed, "C-t");
    assert_eq!(text(&ed), "ba");
    let mut ed = editor();
    type_text(&mut ed, "one two");
    keys(&mut ed, "M-< M-f M-t");
    assert_eq!(text(&ed), "two one");
}

#[test]
fn isearch_forward_wraps_and_sets_mark() {
    let mut ed = editor();
    type_text(&mut ed, "foo bar foo bar");
    keys(&mut ed, "M-< C-s b a r");
    assert_eq!(point(&ed), 7);
    keys(&mut ed, "C-s");
    assert_eq!(point(&ed), 15);
    keys(&mut ed, "C-s");
    assert!(ed.echo_line().text.starts_with("Failing"));
    keys(&mut ed, "C-s");
    assert_eq!(point(&ed), 7);
    keys(&mut ed, "RET");
    assert_eq!(ed.buffer().mark(), Some(0));
    // C-s C-s reuses the previous search string.
    keys(&mut ed, "M-< C-s C-s");
    assert_eq!(point(&ed), 7);
}

#[test]
fn isearch_backward_and_abort() {
    let mut ed = editor();
    type_text(&mut ed, "abc abc");
    keys(&mut ed, "C-r a b");
    assert_eq!(point(&ed), 4);
    keys(&mut ed, "C-r");
    assert_eq!(point(&ed), 0);
    keys(&mut ed, "C-g");
    assert_eq!(point(&ed), 7);
}

#[test]
fn isearch_exits_on_other_keys() {
    let mut ed = editor();
    type_text(&mut ed, "hello world");
    keys(&mut ed, "M-< C-s w o C-a");
    assert_eq!(point(&ed), 0);
    type_text(&mut ed, "X");
    assert_eq!(text(&ed), "Xhello world");
}

#[test]
fn query_replace() {
    let mut ed = editor();
    type_text(&mut ed, "cat cat cat cat");
    keys(&mut ed, "M-< M-%");
    type_text(&mut ed, "cat");
    keys(&mut ed, "RET");
    type_text(&mut ed, "dog");
    keys(&mut ed, "RET y n !");
    assert_eq!(text(&ed), "dog cat dog dog");
    assert_eq!(ed.current_message(), Some("Replaced 3 occurrences"));
}

#[test]
fn execute_extended_command_with_completion() {
    let mut ed = editor();
    type_text(&mut ed, "abc");
    keys(&mut ed, "C-u 2 M-x");
    type_text(&mut ed, "backward-ch");
    keys(&mut ed, "TAB RET");
    assert_eq!(point(&ed), 1);
    // Unknown command names are rejected.
    keys(&mut ed, "M-x");
    type_text(&mut ed, "no-such-command");
    keys(&mut ed, "RET");
    assert!(ed.echo_line().text.contains("[No match]"));
    keys(&mut ed, "C-g");
    assert!(ed.echo_line().cursor.is_none());
}

#[test]
fn minibuffer_history() {
    let mut ed = editor();
    type_text(&mut ed, "1\n2\n3\n4");
    keys(&mut ed, "M-g g");
    type_text(&mut ed, "2");
    keys(&mut ed, "RET");
    assert_eq!(point(&ed), 2);
    keys(&mut ed, "M-g g M-p RET");
    assert_eq!(point(&ed), 2);
    keys(&mut ed, "M-3 M-g g");
    assert_eq!(point(&ed), 4);
}

#[test]
fn editing_commands_work_in_minibuffer() {
    let mut ed = editor();
    keys(&mut ed, "M-x");
    type_text(&mut ed, "foo bar");
    keys(&mut ed, "C-a C-k");
    type_text(&mut ed, "forward-char");
    assert_eq!(ed.echo_line().text, "forward-char");
    keys(&mut ed, "C-g");
    assert_eq!(text(&ed), "");
}

#[test]
fn undefined_keys_report() {
    let mut ed = editor();
    keys(&mut ed, "C-x");
    assert_eq!(ed.echo_line().text, "C-x-");
    keys(&mut ed, "C-q");
    assert_eq!(ed.current_message(), Some("C-x C-q is undefined"));
}

#[test]
fn esc_acts_as_meta() {
    let mut ed = editor();
    type_text(&mut ed, "one two");
    keys(&mut ed, "ESC b");
    assert_eq!(point(&ed), 4);
}

#[test]
fn quoted_insert_inserts_control_chars() {
    let mut ed = editor();
    keys(&mut ed, "C-q C-a");
    assert_eq!(text(&ed), "\u{1}");
}

#[test]
fn mark_ring_and_exchange() {
    let mut ed = editor();
    type_text(&mut ed, "0123456789");
    keys(&mut ed, "C-a C-SPC C-e C-x C-x");
    assert_eq!(point(&ed), 0);
    assert_eq!(ed.highlights().region, Some((0, 10)));
    keys(&mut ed, "C-g");
    assert_eq!(ed.highlights().region, None);
}

#[test]
fn typing_deactivates_region_and_del_deletes_it() {
    let mut ed = editor();
    type_text(&mut ed, "hello");
    keys(&mut ed, "C-SPC C-a");
    keys(&mut ed, "DEL");
    assert_eq!(text(&ed), "");
}

#[test]
fn scrolling_keeps_point_visible() {
    let mut ed = editor();
    let lines: Vec<String> = (0..100).map(|i| format!("line {i}")).collect();
    ed.paste(&lines.join("\n"));
    keys(&mut ed, "M-<");
    assert_eq!(ed.window().top_line, 0);
    keys(&mut ed, "C-v");
    // 10 text rows, minus 2 rows of context.
    assert_eq!(ed.window().top_line, 8);
    assert_eq!(ed.buffer().char_to_line(point(&ed)), 8);
    keys(&mut ed, "M-v");
    assert_eq!(ed.window().top_line, 0);
    keys(&mut ed, "M->");
    let top = ed.window().top_line;
    assert!(top > 80 && top <= 99, "top = {top}");
    assert!(ed.mode_line().contains("Bot"));
}

#[test]
fn long_lines_wrap_for_scrolling() {
    let mut ed = editor();
    // 40 columns wide: 39 text columns per row.
    ed.paste(&"x".repeat(39 * 30));
    let w = ed.window();
    assert_eq!(w.top_line, 0);
    assert!(w.top_row > 20, "point row must be on screen: {w:?}");
}

#[test]
fn find_file_save_and_quit() {
    let dir = temp_dir("files");
    let path = dir.join("note.txt");
    fs::write(&path, "first\n").unwrap();

    let mut ed = editor();
    keys(&mut ed, "C-x C-f");
    let initial = ed.echo_line().text;
    for _ in 0..initial.chars().count() {
        keys(&mut ed, "DEL");
    }
    type_text(&mut ed, &format!("{}/no", dir.display()));
    keys(&mut ed, "TAB");
    assert!(echo(&ed).contains("note.txt [Sole completion]"));
    keys(&mut ed, "RET");
    assert_eq!(ed.buffer().name(), "note.txt");
    assert_eq!(text(&ed), "first\n");

    keys(&mut ed, "M->");
    type_text(&mut ed, "second\n");
    assert!(ed.mode_line().contains("**"));
    keys(&mut ed, "C-x C-s");
    assert_eq!(fs::read_to_string(&path).unwrap(), "first\nsecond\n");
    assert!(ed.current_message().unwrap().starts_with("Wrote"));

    type_text(&mut ed, "third");
    keys(&mut ed, "C-x C-c");
    assert!(echo(&ed).starts_with("Save file"));
    keys(&mut ed, "y");
    assert!(ed.should_quit());
    assert_eq!(fs::read_to_string(&path).unwrap(), "first\nsecond\nthird");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn quit_with_unsaved_changes_asks_again() {
    let dir = temp_dir("quit");
    let mut ed = editor();
    ed.open_file(&dir.join("new.txt")).unwrap();
    type_text(&mut ed, "x");
    keys(&mut ed, "C-x C-c n");
    assert!(!ed.should_quit());
    assert!(echo(&ed).starts_with("Modified buffers exist"));
    keys(&mut ed, "n");
    assert!(!ed.should_quit());
    keys(&mut ed, "C-x C-c n y");
    assert!(ed.should_quit());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn opening_same_file_switches_to_existing_buffer() {
    let dir = temp_dir("same");
    let path = dir.join("a.txt");
    fs::write(&path, "a").unwrap();
    let mut ed = editor();
    ed.open_file(&path).unwrap();
    ed.open_file(&dir.join("b.txt")).unwrap();
    ed.open_file(&path).unwrap();
    assert_eq!(ed.buffer_count(), 3);
    assert_eq!(ed.buffer().name(), "a.txt");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn splash_until_first_input() {
    let mut ed = editor();
    assert!(ed.show_splash());
    assert!(ed.mode_line().starts_with(" rustmacs :--  *scratch*"));
    keys(&mut ed, "C-f");
    assert!(!ed.show_splash());

    let dir = temp_dir("splash");
    let mut ed = editor();
    ed.open_file(&dir.join("a.txt")).unwrap();
    assert!(!ed.show_splash());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn toggle_truncate_lines() {
    let mut ed = editor();
    keys(&mut ed, "M-x");
    type_text(&mut ed, "toggle-truncate-lines");
    keys(&mut ed, "RET");
    assert!(ed.config().truncate_lines);
    type_text(&mut ed, &"y".repeat(100));
    assert!(ed.window().hscroll > 0);
}
