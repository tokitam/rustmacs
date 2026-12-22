//! A grid of terminal cells and the diff writer that updates only what changed.

use std::io::{self, Write};

use crossterm::cursor::MoveTo;
use crossterm::queue;
use crossterm::style::{
    Attribute, Color as CColor, Print, SetAttribute, SetBackgroundColor, SetForegroundColor,
};
use rustmacs_editor::{Color, Face};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    pub symbol: String,
    /// Columns this cell covers; 0 marks the right half of a wide character.
    pub width: u8,
    pub face: Face,
}

impl Cell {
    fn blank() -> Self {
        Self {
            symbol: " ".into(),
            width: 1,
            face: Face::default(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Screen {
    width: usize,
    height: usize,
    cells: Vec<Cell>,
}

impl Screen {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            cells: vec![Cell::blank(); width * height],
        }
    }

    /// A screen that differs from every real screen, forcing a full redraw.
    pub fn invalid(width: usize, height: usize) -> Self {
        let cell = Cell {
            symbol: String::new(),
            ..Cell::blank()
        };
        Self {
            width,
            height,
            cells: vec![cell; width * height],
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn cell(&self, x: usize, y: usize) -> &Cell {
        &self.cells[y * self.width + x]
    }

    /// Draws `symbol` covering `width` columns at (x, y). Returns the next column.
    /// A symbol that does not fit before the right edge is replaced by spaces.
    pub fn put(&mut self, x: usize, y: usize, symbol: &str, width: usize, face: Face) -> usize {
        if y >= self.height || x >= self.width {
            return x;
        }
        if x + width > self.width {
            for col in x..self.width {
                self.set(col, y, " ", 1, face);
            }
            return self.width;
        }
        self.set(x, y, symbol, width, face);
        for col in x + 1..x + width {
            self.set(col, y, "", 0, face);
        }
        x + width
    }

    fn set(&mut self, x: usize, y: usize, symbol: &str, width: usize, face: Face) {
        let cell = &mut self.cells[y * self.width + x];
        cell.symbol.clear();
        cell.symbol.push_str(symbol);
        cell.width = width as u8;
        cell.face = face;
    }

    /// Fills columns `from..` of row `y` with spaces in `face`.
    pub fn fill(&mut self, from: usize, y: usize, face: Face) {
        for x in from..self.width {
            self.put(x, y, " ", 1, face);
        }
    }

    /// The text of row `y` (for tests).
    pub fn row_text(&self, y: usize) -> String {
        (0..self.width)
            .map(|x| self.cell(x, y).symbol.as_str())
            .collect()
    }

    /// Writes the escape sequences that turn `prev` into `self`. Only the
    /// changed span of each changed row is rewritten.
    pub fn write_diff(&self, prev: &Screen, out: &mut impl Write) -> io::Result<()> {
        let same_size = prev.width == self.width && prev.height == self.height;
        let mut face: Option<Face> = None;
        for y in 0..self.height {
            let row = &self.cells[y * self.width..(y + 1) * self.width];
            let old = same_size.then(|| &prev.cells[y * self.width..(y + 1) * self.width]);
            let differs = |x: usize| old.is_none_or(|o| o[x] != row[x]);
            let Some(first) = (0..self.width).find(|&x| differs(x)) else {
                continue;
            };
            let last = (0..self.width).rfind(|&x| differs(x)).unwrap_or(first);
            // Never start or end in the middle of a wide character, old or new.
            let half = |x: usize| row[x].width == 0 || old.is_some_and(|o| o[x].width == 0);
            let mut start = first;
            while start > 0 && half(start) {
                start -= 1;
            }
            let mut end = last;
            while end + 1 < self.width && half(end + 1) {
                end += 1;
            }
            queue!(out, MoveTo(start as u16, y as u16))?;
            for cell in &row[start..=end] {
                if cell.width == 0 {
                    continue;
                }
                if face != Some(cell.face) {
                    apply_face(out, cell.face)?;
                    face = Some(cell.face);
                }
                queue!(out, Print(&cell.symbol))?;
            }
        }
        if face.is_some() {
            queue!(out, SetAttribute(Attribute::Reset))?;
        }
        Ok(())
    }
}

fn color(c: Color) -> CColor {
    match c {
        Color::Ansi(n) => CColor::AnsiValue(n),
        Color::Rgb(r, g, b) => CColor::Rgb { r, g, b },
    }
}

fn apply_face(out: &mut impl Write, face: Face) -> io::Result<()> {
    queue!(out, SetAttribute(Attribute::Reset))?;
    if let Some(fg) = face.fg {
        queue!(out, SetForegroundColor(color(fg)))?;
    }
    if let Some(bg) = face.bg {
        queue!(out, SetBackgroundColor(color(bg)))?;
    }
    if face.bold {
        queue!(out, SetAttribute(Attribute::Bold))?;
    }
    if face.reverse {
        queue!(out, SetAttribute(Attribute::Reverse))?;
    }
    if face.underline {
        queue!(out, SetAttribute(Attribute::Underlined))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_chars_occupy_two_cells() {
        let mut s = Screen::new(4, 1);
        let x = s.put(0, 0, "日", 2, Face::default());
        assert_eq!(x, 2);
        assert_eq!(s.cell(1, 0).width, 0);
        // Does not fit in the last column: replaced by a space.
        assert_eq!(s.put(3, 0, "本", 2, Face::default()), 4);
        assert_eq!(s.row_text(0), "日  ");
    }

    #[test]
    fn diff_writes_only_changes() {
        let a = Screen::new(10, 3);
        let mut out = Vec::new();
        a.write_diff(&a.clone(), &mut out).unwrap();
        assert!(out.is_empty());

        let mut b = a.clone();
        b.put(5, 1, "x", 1, Face::default());
        b.write_diff(&a, &mut out).unwrap();
        let s = String::from_utf8(out).unwrap();
        // Moves to row 2, column 6 (1-based) and prints only the change.
        assert!(s.starts_with("\x1b[2;6H"), "{s:?}");
        assert!(s.contains('x'));
        assert!(!s.contains("\x1b[1;"));
    }

    #[test]
    fn invalid_screen_forces_full_redraw() {
        let a = Screen::new(3, 2);
        let mut out = Vec::new();
        a.write_diff(&Screen::invalid(3, 2), &mut out).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(s.contains("\x1b[1;1H") && s.contains("\x1b[2;1H"));
    }
}
