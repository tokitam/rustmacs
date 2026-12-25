//! Display geometry: column widths, line wrapping and window scrolling.
//!
//! The same functions drive both scrolling decisions here and drawing in
//! `rustmacs-tui`, so what is "visible" always matches what is drawn.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use rustmacs_core::Buffer;

use crate::config::Config;
use crate::editor::Editor;
use crate::window::{Rect, Window};

/// Caret notation for C0 controls and DEL (`^A`, `^?`).
pub fn caret_char(c: char) -> Option<char> {
    match c {
        '\0'..='\x1f' | '\x7f' => Some(((c as u8) ^ 0x40) as char),
        _ => None,
    }
}

/// Display width of grapheme `g` starting at display column `col`.
pub fn grapheme_width(g: &str, col: usize, tab_width: usize) -> usize {
    if g == "\t" {
        let tab = tab_width.max(1);
        return tab - col % tab;
    }
    match g.chars().next() {
        Some(c) if caret_char(c).is_some() => 2,
        _ => UnicodeWidthStr::width(g).max(1),
    }
}

/// Display width of `s` when drawn from column 0.
pub fn str_width(s: &str, tab_width: usize) -> usize {
    s.graphemes(true)
        .fold(0, |col, g| col + grapheme_width(g, col, tab_width))
}

/// Display column of char offset `char_off` within `line`.
pub fn display_col(line: &str, char_off: usize, tab_width: usize) -> usize {
    let mut col = 0;
    let mut idx = 0;
    for g in line.graphemes(true) {
        if idx >= char_off {
            break;
        }
        col += grapheme_width(g, col, tab_width);
        idx += g.chars().count();
    }
    col
}

/// Char offset in `line` of the grapheme at display column `goal` (or the
/// line end). A wide grapheme spanning `goal` is not entered.
pub fn char_at_col(line: &str, goal: usize, tab_width: usize) -> usize {
    let mut col = 0;
    let mut idx = 0;
    for g in line.graphemes(true) {
        let w = grapheme_width(g, col, tab_width);
        if col + w > goal {
            return idx;
        }
        col += w;
        idx += g.chars().count();
    }
    idx
}

/// One screen row of a logical line, as char offsets within the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub start: usize,
    pub end: usize,
}

/// Splits `line` into screen rows of at most `width` columns.
/// `None` means no wrapping (one row).
pub fn wrap_line(line: &str, width: Option<usize>, tab_width: usize) -> Vec<Row> {
    let Some(width) = width else {
        return vec![Row {
            start: 0,
            end: line.chars().count(),
        }];
    };
    let width = width.max(1);
    let mut rows = Vec::new();
    let (mut start, mut idx, mut col) = (0, 0, 0);
    for g in line.graphemes(true) {
        let mut w = grapheme_width(g, col, tab_width);
        if col + w > width && col > 0 {
            rows.push(Row { start, end: idx });
            start = idx;
            col = 0;
            w = grapheme_width(g, 0, tab_width);
        }
        col += w;
        idx += g.chars().count();
    }
    rows.push(Row { start, end: idx });
    rows
}

/// Index of the row of `rows` that displays char offset `off`.
pub fn row_of(rows: &[Row], off: usize) -> usize {
    rows.iter()
        .position(|r| off < r.end)
        .unwrap_or(rows.len().saturating_sub(1))
}

/// Display geometry of one window: what fits in its text area.
pub(crate) struct Geom<'a> {
    buffer: &'a Buffer,
    tab: usize,
    wrap: Option<usize>,
    truncate: bool,
    /// Text rows (the window height minus the mode line).
    height: usize,
    width: usize,
}

impl<'a> Geom<'a> {
    pub fn new(buffer: &'a Buffer, config: &Config, rect: Rect) -> Self {
        let width = rect.width.max(1);
        Self {
            buffer,
            tab: config.tab_width,
            wrap: wrap_width(config, width),
            truncate: config.truncate_lines,
            height: rect.height.saturating_sub(1).max(1),
            width,
        }
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn line_rows(&self, line: usize) -> Vec<Row> {
        wrap_line(&self.buffer.line_string(line), self.wrap, self.tab)
    }

    fn row_count(&self, line: usize) -> usize {
        self.line_rows(line).len()
    }

    /// The (line, row) that displays char position `pos`.
    pub fn row_of_pos(&self, pos: usize) -> (usize, usize) {
        let line = self.buffer.char_to_line(pos);
        let rows = self.line_rows(line);
        (line, row_of(&rows, pos - self.buffer.line_to_char(line)))
    }

    /// Screen rows from the window top to (line, row); `None` if above the top.
    /// Stops counting once `limit` is exceeded.
    fn rows_from_top(&self, w: &Window, line: usize, row: usize, limit: usize) -> Option<usize> {
        if (line, row) < (w.top_line, w.top_row) {
            return None;
        }
        if line == w.top_line {
            return Some(row - w.top_row);
        }
        let mut n = self.row_count(w.top_line).saturating_sub(w.top_row);
        for l in w.top_line + 1..line {
            if n > limit {
                return Some(n);
            }
            n += self.row_count(l);
        }
        Some(n + row)
    }

    /// The last (line, row) shown in the window and whether it is the end of the buffer.
    pub fn last_visible(&self, w: &Window) -> (usize, usize, bool) {
        let h = self.height;
        let lines = self.buffer.len_lines();
        let (mut line, mut row) = (w.top_line, w.top_row);
        let mut used = 0;
        loop {
            let rows = self.row_count(line);
            let avail = rows.saturating_sub(row);
            if used + avail >= h {
                let last_row = row + (h - used) - 1;
                return (line, last_row, line + 1 == lines && last_row + 1 == rows);
            }
            used += avail;
            if line + 1 >= lines {
                return (line, rows - 1, true);
            }
            line += 1;
            row = 0;
        }
    }

    fn clamp(&self, w: &mut Window) {
        let lines = self.buffer.len_lines();
        if w.top_line >= lines {
            w.top_line = lines - 1;
            w.top_row = 0;
        }
        let rows = self.row_count(w.top_line);
        if w.top_row >= rows {
            w.top_row = rows - 1;
        }
    }

    /// Scrolls so that `point` is visible, recentering when it moved off screen.
    pub fn ensure_visible(&self, w: &mut Window, point: usize) {
        self.clamp(w);
        let (line, row) = self.row_of_pos(point);
        let h = self.height;
        match self.rows_from_top(w, line, row, h) {
            Some(n) if n < h => {}
            _ => self.recenter_at(w, point, h / 2),
        }
        if self.truncate {
            let line_start = self.buffer.line_to_char(line);
            let col = display_col(&self.buffer.line_string(line), point - line_start, self.tab);
            if col < w.hscroll || col + 1 >= w.hscroll + self.width {
                w.hscroll = col.saturating_sub(self.width / 2);
            }
        } else {
            w.hscroll = 0;
        }
    }

    /// Scrolls so that the row of `point` is `n` rows below the window top.
    pub fn recenter_at(&self, w: &mut Window, point: usize, n: usize) {
        let (mut line, mut row) = self.row_of_pos(point);
        let mut need = n;
        while need > 0 {
            if row > 0 {
                let step = row.min(need);
                row -= step;
                need -= step;
            } else if line > 0 {
                line -= 1;
                row = self.row_count(line) - 1;
                need -= 1;
            } else {
                break;
            }
        }
        w.top_line = line;
        w.top_row = row;
    }

    /// Moves the window top `n` rows towards the end of the buffer.
    pub fn scroll_down(&self, w: &mut Window, n: usize) {
        let lines = self.buffer.len_lines();
        let mut left = n;
        while left > 0 {
            let rows = self.row_count(w.top_line);
            let remain = rows - 1 - w.top_row.min(rows - 1);
            if left <= remain {
                w.top_row += left;
                left = 0;
            } else if w.top_line + 1 < lines {
                left -= remain + 1;
                w.top_line += 1;
                w.top_row = 0;
            } else {
                w.top_row = rows - 1;
                left = 0;
            }
        }
    }

    /// Moves the window top `n` rows towards the start of the buffer.
    pub fn scroll_up(&self, w: &mut Window, n: usize) {
        let mut left = n;
        while left > 0 {
            if left <= w.top_row {
                w.top_row -= left;
                left = 0;
            } else if w.top_line > 0 {
                left -= w.top_row + 1;
                w.top_line -= 1;
                w.top_row = self.row_count(w.top_line) - 1;
            } else {
                w.top_row = 0;
                left = 0;
            }
        }
    }

    /// Char position of the start of screen row (line, row).
    pub fn row_start(&self, line: usize, row: usize) -> usize {
        let rows = self.line_rows(line);
        let r = rows.get(row).or(rows.last()).map_or(0, |r| r.start);
        self.buffer.line_to_char(line) + r
    }
}

/// Wrap width for text rows in a window `width` columns wide (the last
/// column holds the `\` marker), or `None` when long lines are truncated.
pub fn wrap_width(config: &Config, width: usize) -> Option<usize> {
    (!config.truncate_lines).then(|| width.saturating_sub(1).max(1))
}

/// Geometry of the selected window, for commands.
impl Editor {
    pub(crate) fn geom(&self) -> Geom<'_> {
        Geom::new(self.buffer(), &self.config, self.window_rect(self.selected))
    }

    /// Runs `f` with the geometry and scroll state of window `id`.
    pub(crate) fn with_geom<R>(
        &mut self,
        id: usize,
        f: impl FnOnce(&Geom<'_>, &mut Window) -> R,
    ) -> R {
        let rect = self.window_rect(id);
        let w = &mut self.windows[id];
        let g = Geom::new(&self.buffers[w.buffer], &self.config, rect);
        f(&g, w)
    }

    /// Text rows of the selected window.
    pub fn text_height(&self) -> usize {
        self.geom().height()
    }

    /// The (line, row) that displays the point.
    pub(crate) fn point_row(&self) -> (usize, usize) {
        self.geom().row_of_pos(self.buffer().point())
    }

    pub(crate) fn last_visible(&self) -> (usize, usize, bool) {
        self.geom().last_visible(&self.windows[self.selected])
    }

    pub(crate) fn row_start(&self, line: usize, row: usize) -> usize {
        self.geom().row_start(line, row)
    }

    /// Scrolls every window so that its point is visible.
    pub(crate) fn ensure_point_visible(&mut self) {
        for id in 0..self.windows.len() {
            let point = if id == self.selected {
                self.buffer().point()
            } else {
                let w = &mut self.windows[id];
                w.point = w.point.min(self.buffers[w.buffer].len_chars());
                w.point
            };
            self.with_geom(id, |g, w| g.ensure_visible(w, point));
        }
    }

    pub(crate) fn recenter_at(&mut self, n: usize) {
        let point = self.buffer().point();
        self.with_geom(self.selected, |g, w| g.recenter_at(w, point, n));
    }

    pub(crate) fn scroll_window_down(&mut self, n: usize) {
        self.with_geom(self.selected, |g, w| g.scroll_down(w, n));
    }

    pub(crate) fn scroll_window_up(&mut self, n: usize) {
        self.with_geom(self.selected, |g, w| g.scroll_up(w, n));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths() {
        assert_eq!(str_width("abc", 8), 3);
        assert_eq!(str_width("日本", 8), 4);
        assert_eq!(str_width("a\tb", 8), 9);
        assert_eq!(str_width("\x01", 8), 2);
        assert_eq!(display_col("日本語", 2, 8), 4);
    }

    #[test]
    fn char_at_col_skips_into_wide_chars() {
        assert_eq!(char_at_col("日本語", 3, 8), 1);
        assert_eq!(char_at_col("日本語", 4, 8), 2);
        assert_eq!(char_at_col("ab", 10, 8), 2);
    }

    #[test]
    fn wraps_by_display_width() {
        let rows = wrap_line("abcdefgh", Some(3), 8);
        assert_eq!(
            rows,
            vec![
                Row { start: 0, end: 3 },
                Row { start: 3, end: 6 },
                Row { start: 6, end: 8 }
            ]
        );
        // A wide char that does not fit moves to the next row.
        let rows = wrap_line("ab日", Some(3), 8);
        assert_eq!(
            rows,
            vec![Row { start: 0, end: 2 }, Row { start: 2, end: 3 }]
        );
        assert_eq!(wrap_line("", Some(3), 8), vec![Row { start: 0, end: 0 }]);
        assert_eq!(row_of(&wrap_line("abcdef", Some(3), 8), 3), 1);
        assert_eq!(row_of(&wrap_line("abcdef", Some(3), 8), 6), 1);
    }
}
