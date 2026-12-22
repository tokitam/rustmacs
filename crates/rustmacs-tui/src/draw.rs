//! Draws the editor state onto a `Screen`.

use rustmacs_editor::core::search::find_all;
use rustmacs_editor::view::{caret_char, grapheme_width, wrap_line};
use rustmacs_editor::{Editor, Face, Highlights, Theme};
use unicode_segmentation::UnicodeSegmentation;

use crate::screen::Screen;

/// The rustmacs signature, shown on the start-up screen and in the mode
/// line when animation is off.
pub const WAVE: &str = ".ooOOOOOoo.";

const SPLASH: &[&str] = &[
    WAVE,
    "",
    "r u s t m a c s",
    concat!("version ", env!("CARGO_PKG_VERSION")),
    "",
    "A lightweight editor with Emacs keybindings",
    "",
    "C-x C-f   Open a file",
    "C-x C-s   Save        ",
    "C-s       Search      ",
    "M-x       Run command ",
    "C-g       Cancel      ",
    "C-x C-c   Quit        ",
];

/// Draws everything and returns the cursor position. `art` is the current
/// frame of the mode-line animation.
pub fn draw(editor: &Editor, screen: &mut Screen, art: &str) -> (u16, u16) {
    let (w, h) = (screen.width(), screen.height());
    if w == 0 || h == 0 {
        return (0, 0);
    }
    let text_rows = editor.text_height().min(h.saturating_sub(2));
    let text_cursor = if editor.show_splash() {
        draw_splash(editor, screen, text_rows);
        Some((0, 0))
    } else {
        draw_text(editor, screen, text_rows)
    };
    if h >= 2 {
        let theme = &editor.config().theme;
        let end = draw_str(screen, 0, h - 2, &editor.mode_line(), theme.mode_line, 0);
        screen.fill(end, h - 2, theme.mode_line);
        draw_art(screen, end, h - 2, art, theme.mode_line);
    }
    let echo_cursor = draw_echo(editor, screen, h - 1);
    let (x, y) = echo_cursor.or(text_cursor).unwrap_or((0, 0));
    (x as u16, y as u16)
}

/// Draws the start-up screen centered in the text area.
fn draw_splash(editor: &Editor, screen: &mut Screen, rows: usize) {
    let theme = &editor.config().theme;
    let accent = Face {
        bold: true,
        ..Face {
            fg: theme.mode_line.bg,
            ..Face::default()
        }
    };
    let top = rows.saturating_sub(SPLASH.len()) / 2;
    for (i, line) in SPLASH.iter().enumerate().take(rows) {
        let width = rustmacs_editor::view::str_width(line, 8);
        let x = screen.width().saturating_sub(width) / 2;
        let face = if i < 4 { accent } else { Face::default() };
        draw_str(screen, x, top + i, line, face, 0);
    }
}

/// Draws `art` at a fixed position at the right end of the mode line, if it
/// fits after the mode-line text (which ends at `from`).
fn draw_art(screen: &mut Screen, from: usize, y: usize, art: &str, face: Face) {
    // One column of margin before the right edge, two after the text.
    let Some(x) = screen.width().checked_sub(art.chars().count() + 1) else {
        return;
    };
    if x >= from + 2 {
        draw_str(screen, x, y, art, face, 0);
    }
}

/// The face for a char at absolute position `pos` / line offset `off`.
fn face_at(
    hl: &Highlights,
    theme: &Theme,
    lazy: &[(usize, usize)],
    pos: usize,
    off: usize,
) -> Face {
    let within = |r: &(usize, usize), p: usize| r.0 <= p && p < r.1;
    if hl.current_match.is_some_and(|m| within(&m, pos)) {
        theme.isearch
    } else if lazy.iter().any(|m| within(m, off)) {
        theme.lazy_highlight
    } else if hl.region.is_some_and(|r| within(&r, pos)) {
        theme.region
    } else {
        Face::default()
    }
}

/// Draws one grapheme, expanding tabs and control characters.
fn draw_grapheme(
    screen: &mut Screen,
    x: usize,
    y: usize,
    g: &str,
    width: usize,
    face: Face,
) -> usize {
    if g == "\t" {
        let mut x = x;
        for _ in 0..width {
            x = screen.put(x, y, " ", 1, face);
        }
        return x;
    }
    match g.chars().next() {
        Some(c) => match caret_char(c) {
            Some(caret) => {
                let x = screen.put(x, y, "^", 1, face);
                screen.put(x, y, caret.encode_utf8(&mut [0; 4]), 1, face)
            }
            None if c.is_control() => screen.put(x, y, "\u{FFFD}", 1, face),
            None => screen.put(x, y, g, width, face),
        },
        None => x,
    }
}

fn draw_text(editor: &Editor, screen: &mut Screen, rows: usize) -> Option<(usize, usize)> {
    let b = editor.buffer();
    let window = editor.window();
    let config = editor.config();
    let theme = &config.theme;
    let tab = config.tab_width;
    let hl = editor.highlights();
    let point = b.point();
    let width = screen.width();
    let wrap = editor.wrap_width();
    let show_cursor = editor.echo_line().cursor.is_none();
    let mut cursor = None;

    let mut y = 0;
    let mut line = window.top_line;
    let mut skip_rows = window.top_row;
    while y < rows && line < b.len_lines() {
        let text = b.line_string(line);
        let line_start = b.line_to_char(line);
        let lazy = hl
            .lazy
            .as_ref()
            .map(|(needle, fold)| find_all(&text, needle, *fold))
            .unwrap_or_default();
        let mut graphemes = Vec::new();
        let mut off = 0;
        for g in text.graphemes(true) {
            graphemes.push((off, g));
            off += g.chars().count();
        }
        let line_len = off;
        let line_rows = wrap_line(&text, wrap, tab);
        let mut gi = 0;

        for (ri, row) in line_rows.iter().enumerate() {
            let last_row = ri + 1 == line_rows.len();
            if ri < skip_rows {
                while gi < graphemes.len() && graphemes[gi].0 < row.end {
                    gi += 1;
                }
                continue;
            }
            if y >= rows {
                break;
            }
            let hscroll = if wrap.is_some() { 0 } else { window.hscroll };
            let avail = if wrap.is_some() {
                width
            } else {
                width.saturating_sub(1)
            };
            let mut col = 0;
            let mut x = 0;
            while gi < graphemes.len() && graphemes[gi].0 < row.end {
                let (goff, g) = graphemes[gi];
                gi += 1;
                let gw = grapheme_width(g, col, tab);
                let pos = line_start + goff;
                let visible = col >= hscroll && col - hscroll + gw <= avail;
                if visible {
                    x = col - hscroll;
                    if pos == point {
                        cursor = Some((x, y));
                    }
                    let face = face_at(&hl, theme, &lazy, pos, goff);
                    x = draw_grapheme(screen, x, y, g, gw, face);
                } else if pos == point {
                    cursor = Some((col.saturating_sub(hscroll).min(avail), y));
                }
                col += gw;
            }
            if last_row && point == line_start + line_len {
                cursor = Some((col.saturating_sub(hscroll).min(width - 1), y));
            }
            // The region extends over the newline.
            if hl
                .region
                .is_some_and(|r| r.0 <= line_start + line_len && line_start + line_len < r.1)
                && last_row
            {
                let rx = col.saturating_sub(hscroll);
                if rx < avail && rx >= x {
                    screen.put(rx, y, " ", 1, theme.region);
                }
            }
            match wrap {
                Some(_) if !last_row => {
                    screen.put(width - 1, y, "\\", 1, theme.fringe);
                }
                None => {
                    if hscroll > 0 {
                        screen.put(0, y, "$", 1, theme.fringe);
                    }
                    if col > hscroll + avail {
                        screen.put(width - 1, y, "$", 1, theme.fringe);
                    }
                }
                _ => {}
            }
            y += 1;
        }
        skip_rows = 0;
        line += 1;
    }
    cursor.filter(|_| show_cursor)
}

/// Draws `s` at (x, y), skipping the first `skip` columns. Returns the next column.
fn draw_str(screen: &mut Screen, x: usize, y: usize, s: &str, face: Face, skip: usize) -> usize {
    let mut col = 0;
    let mut x = x;
    for g in s.graphemes(true) {
        let gw = grapheme_width(g, col, 8);
        if col >= skip {
            x = draw_grapheme(screen, x, y, g, gw, face);
        }
        col += gw;
    }
    x
}

fn draw_echo(editor: &Editor, screen: &mut Screen, y: usize) -> Option<(usize, usize)> {
    let echo = editor.echo_line();
    let width = screen.width();
    // Scroll horizontally so the cursor stays on screen.
    let shift = echo.cursor.map_or(0, |c| (c + 1).saturating_sub(width));
    let theme = &editor.config().theme;
    let prompt_w = rustmacs_editor::view::str_width(&echo.prompt, 8);
    let x = draw_str(screen, 0, y, &echo.prompt, theme.minibuffer_prompt, shift);
    draw_str(
        screen,
        x,
        y,
        &echo.text,
        Face::default(),
        shift.saturating_sub(prompt_w),
    );
    echo.cursor.map(|c| (c - shift, y))
}

#[cfg(test)]
mod tests {
    use rustmacs_editor::Config;
    use rustmacs_editor::keymap::{Key, parse_keys};

    use super::*;

    fn editor(w: u16, h: u16, text: &str) -> Editor {
        let mut ed = Editor::new(Config::default());
        ed.resize(w, h);
        ed.paste(text);
        ed
    }

    fn render(ed: &Editor) -> (Screen, (u16, u16)) {
        let (w, h) = ed.size();
        let mut s = Screen::new(w.into(), h.into());
        let cursor = draw(ed, &mut s, WAVE);
        (s, cursor)
    }

    #[test]
    fn draws_text_mode_line_and_cursor() {
        let ed = editor(20, 5, "hello\nworld");
        let (s, cursor) = render(&ed);
        assert_eq!(s.row_text(0), format!("{:<20}", "hello"));
        assert_eq!(s.row_text(1), format!("{:<20}", "world"));
        // The 20-column screen cuts the mode line short.
        assert_eq!(s.row_text(3), " rustmacs :**  *scra");
        assert_eq!(cursor, (5, 1));
    }

    #[test]
    fn splash_is_drawn_on_empty_scratch() {
        let mut ed = Editor::new(Config::default());
        ed.resize(80, 24);
        assert!(ed.show_splash());
        let (s, _) = render(&ed);
        let screen: Vec<String> = (0..22).map(|y| s.row_text(y)).collect();
        assert!(screen.iter().any(|r| r.contains("r u s t m a c s")));
        assert!(screen.iter().any(|r| r.contains("C-x C-c   Quit")));
    }

    #[test]
    fn mode_line_is_orange() {
        let (s, _) = render(&editor(80, 5, "x"));
        assert_eq!(
            s.cell(0, 3).face.bg,
            Some(rustmacs_editor::Color::Ansi(166))
        );
    }

    #[test]
    fn art_is_drawn_at_a_fixed_position() {
        let ed = editor(80, 5, "");
        for art in ["><>~~~~~~~~", "[--.oO----]", WAVE] {
            let mut s = Screen::new(80, 5);
            draw(&ed, &mut s, art);
            assert_eq!(&s.row_text(3)[68..79], art);
        }
    }

    #[test]
    fn art_is_hidden_when_there_is_no_room() {
        let ed = editor(50, 5, "");
        let mut s = Screen::new(50, 5);
        draw(&ed, &mut s, WAVE);
        assert!(!s.row_text(3).contains(WAVE));
    }

    #[test]
    fn wraps_long_lines_with_marker() {
        let ed = editor(6, 6, "abcdefghij");
        let (s, cursor) = render(&ed);
        assert_eq!(s.row_text(0), "abcde\\");
        assert_eq!(s.row_text(1), "fghij ");
        assert_eq!(cursor, (5, 1));
    }

    #[test]
    fn wide_chars_and_tabs() {
        let ed = editor(12, 4, "日本\tx\x01");
        let (s, _) = render(&ed);
        assert_eq!(s.cell(0, 0).symbol, "日");
        assert_eq!(s.cell(1, 0).width, 0);
        // The tab runs from column 4 to the tab stop at 8.
        assert_eq!(s.cell(8, 0).symbol, "x");
        assert_eq!(s.cell(9, 0).symbol, "^");
        assert_eq!(s.cell(10, 0).symbol, "A");
    }

    #[test]
    fn region_and_search_faces() {
        let mut ed = editor(20, 4, "foo bar foo");
        for k in parse_keys("M-< C-SPC M-f").unwrap() {
            ed.handle_key(k);
        }
        let (s, _) = render(&ed);
        let theme = ed.config().theme.clone();
        assert_eq!(s.cell(0, 0).face, theme.region);
        assert_eq!(s.cell(4, 0).face, Face::default());

        for k in parse_keys("C-g C-s f o").unwrap() {
            ed.handle_key(k);
        }
        let (s, _) = render(&ed);
        // Point was after the first "foo", so the second one is current.
        assert_eq!(s.cell(8, 0).face, theme.isearch);
        assert_eq!(s.cell(0, 0).face, theme.lazy_highlight);
        assert!(s.row_text(3).starts_with("I-search: fo"));
    }

    #[test]
    fn minibuffer_cursor_in_echo_area() {
        let mut ed = editor(20, 4, "");
        ed.handle_key(Key::meta('x'));
        ed.handle_key(Key::char('a'));
        let (s, cursor) = render(&ed);
        assert!(s.row_text(3).starts_with("M-x a"));
        assert_eq!(cursor, (5, 3));
    }

    #[test]
    fn truncated_lines_show_dollar() {
        let mut ed = editor(10, 4, "");
        ed.run_command("toggle-truncate-lines", None);
        ed.paste(&"z".repeat(30));
        let (s, cursor) = render(&ed);
        assert_eq!(s.cell(0, 0).symbol, "$");
        assert_eq!(cursor.1, 0);
        ed.handle_key(Key::ctrl('a'));
        let (s, cursor) = render(&ed);
        assert_eq!(s.cell(9, 0).symbol, "$");
        assert_eq!(cursor, (0, 0));
    }
}
