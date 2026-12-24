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
    // *scratch*, *Messages*, a.txt, b.txt
    assert_eq!(ed.buffer_count(), 4);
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

// ---- Phase 2: buffers, windows, regexps, modes ----------------------------

/// Runs a command through `M-x`.
fn mx(ed: &mut Editor, command: &str) {
    keys(ed, "M-x");
    type_text(ed, command);
    keys(ed, "RET");
}

fn messages(ed: &mut Editor) -> String {
    keys(ed, "C-x b");
    type_text(ed, "*Messages*");
    keys(ed, "RET");
    text(ed)
}

#[test]
fn switch_to_buffer_creates_and_toggles() {
    let mut ed = editor();
    type_text(&mut ed, "scratch text");
    keys(&mut ed, "C-x b");
    assert_eq!(echo(&ed), "Switch to buffer (default *Messages*): ");
    type_text(&mut ed, "notes");
    keys(&mut ed, "RET");
    assert_eq!(ed.buffer().name(), "notes");
    type_text(&mut ed, "n");
    // RET alone goes back to the most recent other buffer.
    keys(&mut ed, "C-x b RET");
    assert_eq!(ed.buffer().name(), "*scratch*");
    assert_eq!(point(&ed), 12);
    keys(&mut ed, "C-x b RET");
    assert_eq!((ed.buffer().name(), text(&ed).as_str()), ("notes", "n"));

    // TAB completes buffer names.
    keys(&mut ed, "C-x b");
    type_text(&mut ed, "*sc");
    keys(&mut ed, "TAB");
    assert!(echo(&ed).ends_with("*scratch* [Sole completion]"));
    keys(&mut ed, "C-g");
    keys(&mut ed, "C-x <left>");
    assert_ne!(ed.buffer().name(), "notes");
}

#[test]
fn kill_buffer_and_messages_log() {
    let dir = temp_dir("kill");
    let path = dir.join("k.txt");
    fs::write(&path, "k").unwrap();
    let mut ed = editor();
    ed.open_file(&path).unwrap();
    type_text(&mut ed, "x");
    keys(&mut ed, "C-x k RET");
    assert_eq!(echo(&ed), "Buffer k.txt modified; kill anyway? (y or n) ");
    keys(&mut ed, "n");
    assert_eq!(ed.buffer().name(), "k.txt");
    keys(&mut ed, "C-x k RET y");
    assert_eq!(ed.buffer().name(), "*scratch*");
    assert!(!ed.buffer_names().any(|n| n == "k.txt"));

    // Unknown names are refused, killing everything leaves a *scratch*.
    keys(&mut ed, "C-x k");
    type_text(&mut ed, "nope");
    keys(&mut ed, "RET");
    assert!(echo(&ed).ends_with("[No match]"));
    keys(&mut ed, "C-g");
    keys(&mut ed, "C-x k RET C-x k RET");
    assert_eq!(ed.buffer_names().collect::<Vec<_>>(), vec!["*scratch*"]);

    keys(&mut ed, "C-x C-q");
    let log = messages(&mut ed);
    assert!(log.contains("C-x C-q is undefined\n"), "{log}");
    assert!(ed.buffer().is_read_only());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn windows_split_select_and_delete() {
    let mut ed = editor();
    type_text(&mut ed, "one\ntwo\nthree");
    keys(&mut ed, "C-x 2");
    assert_eq!(ed.window_count(), 2);
    let views = ed.window_views();
    assert_eq!((views[0].rect.y, views[0].rect.height), (0, 6));
    assert_eq!((views[1].rect.y, views[1].rect.height), (6, 5));
    assert!(views[0].selected);

    // Each window has its own point.
    keys(&mut ed, "M-<");
    keys(&mut ed, "C-x o");
    assert_eq!(point(&ed), 13);
    keys(&mut ed, "C-x o");
    assert_eq!(point(&ed), 0);

    keys(&mut ed, "C-x 3");
    assert_eq!(ed.window_count(), 3);
    assert_eq!(ed.dividers().len(), 1);
    keys(&mut ed, "C-x b");
    type_text(&mut ed, "other");
    keys(&mut ed, "RET");
    let names: Vec<_> = ed.window_views().iter().map(|v| v.buffer.name()).collect();
    assert_eq!(names, vec!["other", "*scratch*", "*scratch*"]);

    // Deleting selects the window that takes over the space.
    keys(&mut ed, "C-x 0");
    assert_eq!(ed.window_count(), 2);
    assert_eq!(ed.buffer().name(), "*scratch*");
    assert_eq!(point(&ed), 0);
    keys(&mut ed, "C-x 1");
    assert_eq!(ed.window_count(), 1);
    keys(&mut ed, "C-x 0");
    assert_eq!(
        ed.current_message(),
        Some("Attempt to delete minibuffer or sole ordinary window")
    );
    for _ in 0..3 {
        keys(&mut ed, "C-x 2");
    }
    assert_eq!(ed.current_message(), Some("Window too small for splitting"));
}

#[test]
fn edits_show_in_every_window_on_the_buffer() {
    let mut ed = editor();
    type_text(&mut ed, &"line\n".repeat(30));
    keys(&mut ed, "C-x 2 M-<");
    type_text(&mut ed, "top ");
    let views = ed.window_views();
    assert_eq!(views[0].buffer.line_string(0), "top line");
    assert_eq!(views[1].point, 150);
    assert!(views[1].window.top_line > 0);

    // C-M-v scrolls the other window without leaving this one.
    keys(&mut ed, "C-x o M-< C-x o");
    assert_eq!(ed.window_views()[1].window.top_line, 0);
    keys(&mut ed, "C-M-v");
    assert_eq!(point(&ed), 4);
    assert!(ed.window_views()[0].selected);
    assert!(ed.window_views()[1].window.top_line > 0);
    assert!(ed.window_views()[1].point > 0);
}

#[test]
fn list_buffers_menu() {
    let mut ed = editor();
    keys(&mut ed, "C-x b");
    type_text(&mut ed, "alpha");
    keys(&mut ed, "RET");
    type_text(&mut ed, "aaa");
    keys(&mut ed, "C-x C-b");
    assert_eq!(ed.window_count(), 2);
    assert_eq!(ed.buffer().name(), "*Buffer List*");
    assert!(ed.mode_line().contains("(Buffer Menu)"));
    let list = text(&ed);
    let lines: Vec<&str> = list.lines().collect();
    assert!(lines[0].starts_with("CRM Buffer"), "{list}");
    assert!(lines[1].starts_with(". * alpha"), "{list}");
    assert!(lines[1].contains("       3  Fundamental"), "{list}");

    // d marks, x kills, q closes the window made for the list.
    let scratch_line = lines.iter().position(|l| l.contains("*scratch*")).unwrap();
    keys(&mut ed, "M-<");
    for _ in 0..scratch_line {
        keys(&mut ed, "n");
    }
    keys(&mut ed, "d");
    assert!(
        text(&ed)
            .lines()
            .nth(scratch_line)
            .unwrap()
            .starts_with('D')
    );
    keys(&mut ed, "x");
    assert!(!ed.buffer_names().any(|n| n == "*scratch*"));
    assert!(!text(&ed).contains("*scratch*"));
    keys(&mut ed, "q");
    assert_eq!(ed.window_count(), 1);
    assert_eq!(ed.buffer().name(), "alpha");

    // RET shows the buffer on the line in the list's window.
    keys(&mut ed, "C-x C-b M-< n n RET");
    assert_eq!(ed.window_count(), 2);
    assert_ne!(ed.buffer().name(), "*Buffer List*");
}

#[test]
fn regexp_isearch() {
    let mut ed = editor();
    type_text(&mut ed, "a1 b22 c333");
    keys(&mut ed, "M-< C-M-s");
    type_text(&mut ed, "[0-9]+");
    assert_eq!(point(&ed), 2);
    assert!(echo(&ed).starts_with("Regexp I-search: "));
    keys(&mut ed, "C-s");
    assert_eq!(point(&ed), 6);
    keys(&mut ed, "C-s");
    assert_eq!(point(&ed), 11);
    keys(&mut ed, "RET C-M-r");
    type_text(&mut ed, "b[0-9]");
    assert_eq!(point(&ed), 3);
    keys(&mut ed, "C-g");

    // An unfinished regexp reports why instead of failing silently.
    keys(&mut ed, "C-M-s");
    type_text(&mut ed, "(b");
    assert!(
        echo(&ed).contains("Failing Regexp I-search: (b ["),
        "{}",
        echo(&ed)
    );
    keys(&mut ed, "C-g C-g");

    // M-r toggles between literal and regexp.
    keys(&mut ed, "M-< C-s");
    type_text(&mut ed, "2+");
    assert!(echo(&ed).starts_with("Failing I-search"));
    keys(&mut ed, "M-r");
    assert!(echo(&ed).starts_with("Regexp I-search: 2+"));
    assert_eq!(point(&ed), 6);
}

#[test]
fn regexp_replace_with_groups_and_empty_matches() {
    let mut ed = editor();
    type_text(&mut ed, "key=1\nname=two\n");
    keys(&mut ed, "M-<");
    mx(&mut ed, "query-replace-regexp");
    type_text(&mut ed, "(\\w+)=(\\w+)");
    keys(&mut ed, "RET");
    type_text(&mut ed, "\\2: \\1");
    keys(&mut ed, "RET");
    assert!(echo(&ed).starts_with("Query replacing regexp"));
    keys(&mut ed, "y n");
    assert_eq!(text(&ed), "1: key\nname=two\n");
    assert_eq!(ed.current_message(), Some("Replaced 1 occurrence"));

    keys(&mut ed, "M-<");
    mx(&mut ed, "replace-regexp");
    type_text(&mut ed, "^");
    keys(&mut ed, "RET");
    type_text(&mut ed, "> ");
    keys(&mut ed, "RET");
    assert_eq!(text(&ed), "> 1: key\n> name=two\n> ");
    assert_eq!(ed.current_message(), Some("Replaced 3 occurrences"));

    mx(&mut ed, "replace-regexp");
    type_text(&mut ed, "(oops");
    keys(&mut ed, "RET");
    assert!(
        ed.current_message()
            .unwrap()
            .starts_with("Invalid regexp: ")
    );
}

#[test]
fn major_mode_from_file_name() {
    let dir = temp_dir("modes");
    let mut ed = editor();
    ed.open_file(&dir.join("main.rs")).unwrap();
    assert!(ed.mode_line().ends_with("(Rust)"), "{}", ed.mode_line());
    mx(&mut ed, "text-mode");
    assert!(ed.mode_line().ends_with("(Text)"));
    keys(&mut ed, "C-x b RET");
    assert!(ed.mode_line().ends_with("(Fundamental)"));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn files_changed_on_disk() {
    let dir = temp_dir("disk");
    let path = dir.join("d.txt");
    fs::write(&path, "v1\n").unwrap();
    let mut ed = editor();
    ed.open_file(&path).unwrap();

    // Unmodified buffers follow the file.
    fs::write(&path, "version 2\n").unwrap();
    ed.focus_gained();
    assert_eq!(text(&ed), "version 2\n");
    assert_eq!(
        ed.current_message(),
        Some("Reverted d.txt (changed on disk)")
    );

    // Modified buffers are kept, with a warning, and saving asks first.
    type_text(&mut ed, "mine ");
    fs::write(&path, "version three\n").unwrap();
    ed.focus_gained();
    assert_eq!(text(&ed), "mine version 2\n");
    assert!(ed.current_message().unwrap().contains("changed on disk"));
    keys(&mut ed, "C-x C-s");
    assert!(echo(&ed).ends_with("changed on disk; save anyway? (y or n) "));
    keys(&mut ed, "n");
    assert_eq!(fs::read_to_string(&path).unwrap(), "version three\n");
    keys(&mut ed, "C-x C-s y");
    assert_eq!(fs::read_to_string(&path).unwrap(), "mine version 2\n");

    mx(&mut ed, "revert-buffer");
    keys(&mut ed, "y");
    assert_eq!(ed.current_message(), Some("Reverted d.txt"));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn kills_go_to_the_clipboard() {
    let mut ed = editor();
    type_text(&mut ed, "hello world");
    keys(&mut ed, "C-a C-k");
    assert_eq!(ed.take_clipboard().as_deref(), Some("hello world"));
    assert_eq!(ed.take_clipboard(), None);
    keys(&mut ed, "C-y C-x h M-w");
    assert_eq!(ed.take_clipboard().as_deref(), Some("hello world"));

    let mut ed = Editor::new(Config {
        clipboard: false,
        ..Config::default()
    });
    type_text(&mut ed, "x");
    keys(&mut ed, "C-a C-k");
    assert_eq!(ed.take_clipboard(), None);
}

#[test]
fn save_some_buffers_asks_for_each_file() {
    let dir = temp_dir("some");
    let mut ed = editor();
    keys(&mut ed, "C-x s");
    assert_eq!(ed.current_message(), Some("(No files need saving)"));
    for name in ["a.txt", "b.txt"] {
        ed.open_file(&dir.join(name)).unwrap();
        type_text(&mut ed, name);
    }
    keys(&mut ed, "C-x s");
    assert!(echo(&ed).starts_with("Save file") && echo(&ed).contains("a.txt"));
    keys(&mut ed, "y n");
    assert!(dir.join("a.txt").exists());
    assert!(!dir.join("b.txt").exists());
    let _ = fs::remove_dir_all(dir);
}
