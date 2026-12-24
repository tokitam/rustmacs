//! Text buffers: a rope plus point, mark, undo history and file association.

use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ropey::{Rope, RopeBuilder};

use crate::undo::{Change, UndoList};

const MARK_RING_MAX: usize = 16;
const READ_CHUNK: usize = 64 * 1024;

/// Line ending convention of the file on disk. Text is always LF in memory.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineEnding {
    #[default]
    Lf,
    Crlf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditError {
    ReadOnly(String),
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReadOnly(name) => write!(f, "Buffer is read-only: {name}"),
        }
    }
}

impl std::error::Error for EditError {}

/// What the file looked like on disk when it was last read or written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DiskStamp {
    modified: Option<SystemTime>,
    len: u64,
}

impl DiskStamp {
    fn of(path: &Path) -> Option<Self> {
        let meta = fs::metadata(path).ok()?;
        Some(Self {
            modified: meta.modified().ok(),
            len: meta.len(),
        })
    }
}

/// The major mode a buffer starts in.
pub const DEFAULT_MODE: &str = "fundamental-mode";

#[derive(Debug)]
pub struct Buffer {
    name: String,
    path: Option<PathBuf>,
    text: Rope,
    point: usize,
    mark: Option<usize>,
    mark_active: bool,
    mark_ring: Vec<usize>,
    modified: bool,
    read_only: bool,
    lossy: bool,
    line_ending: LineEnding,
    undo: UndoList,
    undo_enabled: bool,
    version: u64,
    disk_stamp: Option<DiskStamp>,
    major_mode: String,
}

impl Buffer {
    /// Creates an empty buffer that is not visiting a file.
    pub fn new(name: impl Into<String>) -> Self {
        Self::from_text(name, "")
    }

    /// Creates an unmodified buffer holding `text`.
    pub fn from_text(name: impl Into<String>, text: &str) -> Self {
        Self {
            name: name.into(),
            path: None,
            text: Rope::from_str(text),
            point: 0,
            mark: None,
            mark_active: false,
            mark_ring: Vec::new(),
            modified: false,
            read_only: false,
            lossy: false,
            line_ending: LineEnding::Lf,
            undo: UndoList::default(),
            undo_enabled: true,
            version: 0,
            disk_stamp: None,
            major_mode: DEFAULT_MODE.to_owned(),
        }
    }

    /// Loads a file. Invalid UTF-8 is replaced and the buffer is made read-only.
    pub fn from_file(path: &Path) -> io::Result<Self> {
        let (text, line_ending, lossy) = read_rope(File::open(path)?, READ_CHUNK)?;
        let mut buffer = Self::new(file_name(path));
        buffer.text = text;
        buffer.path = Some(path.to_path_buf());
        buffer.line_ending = line_ending;
        buffer.lossy = lossy;
        buffer.read_only = lossy || fs::metadata(path).is_ok_and(|m| m.permissions().readonly());
        buffer.disk_stamp = DiskStamp::of(path);
        Ok(buffer)
    }

    /// Creates an empty buffer for a file that does not exist yet.
    pub fn new_file(path: &Path) -> Self {
        let mut buffer = Self::new(file_name(path));
        buffer.path = Some(path.to_path_buf());
        buffer
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = name.into();
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn set_path(&mut self, path: PathBuf) {
        self.path = Some(path);
        self.disk_stamp = None;
    }

    pub fn rope(&self) -> &Rope {
        &self.text
    }

    pub fn text(&self) -> String {
        self.text.to_string()
    }

    pub fn len_chars(&self) -> usize {
        self.text.len_chars()
    }

    /// Number of lines; a trailing newline starts an extra (empty) line.
    pub fn len_lines(&self) -> usize {
        self.text.len_lines()
    }

    pub fn char_to_line(&self, pos: usize) -> usize {
        self.text.char_to_line(pos.min(self.len_chars()))
    }

    pub fn line_to_char(&self, line: usize) -> usize {
        self.text.line_to_char(line.min(self.len_lines()))
    }

    /// Position of the end of `line`, before its newline.
    pub fn line_end(&self, line: usize) -> usize {
        let line = line.min(self.len_lines() - 1);
        self.line_to_char(line) + line_len(&self.text, line)
    }

    /// The text of `line` without its newline.
    pub fn line_string(&self, line: usize) -> String {
        let line = line.min(self.len_lines() - 1);
        let slice = self.text.line(line);
        slice.slice(..line_len(&self.text, line)).to_string()
    }

    pub fn slice(&self, start: usize, end: usize) -> String {
        let len = self.len_chars();
        let (start, end) = (start.min(len), end.min(len));
        if start >= end {
            return String::new();
        }
        self.text.slice(start..end).to_string()
    }

    pub fn char_at(&self, pos: usize) -> Option<char> {
        (pos < self.len_chars()).then(|| self.text.char(pos))
    }

    pub fn point(&self) -> usize {
        self.point
    }

    pub fn set_point(&mut self, pos: usize) {
        self.point = pos.min(self.len_chars());
    }

    pub fn mark(&self) -> Option<usize> {
        self.mark
    }

    pub fn mark_active(&self) -> bool {
        self.mark_active && self.mark.is_some()
    }

    pub fn deactivate_mark(&mut self) {
        self.mark_active = false;
    }

    /// Sets the mark at `pos`, saving the previous mark in the mark ring.
    pub fn push_mark(&mut self, pos: usize, activate: bool) {
        if let Some(m) = self.mark {
            self.mark_ring.push(m);
            if self.mark_ring.len() > MARK_RING_MAX {
                self.mark_ring.remove(0);
            }
        }
        self.mark = Some(pos.min(self.len_chars()));
        self.mark_active = activate;
    }

    /// Moves point to the mark and makes the previous mark current.
    pub fn pop_mark(&mut self) -> bool {
        let Some(mark) = self.mark else {
            return false;
        };
        self.point = mark;
        if let Some(prev) = self.mark_ring.pop() {
            self.mark_ring.insert(0, mark);
            self.mark = Some(prev);
        }
        self.mark_active = false;
        true
    }

    /// Swaps point and mark and activates the mark.
    pub fn exchange_point_and_mark(&mut self) -> bool {
        let Some(mark) = self.mark else {
            return false;
        };
        self.mark = Some(self.point);
        self.point = mark;
        self.mark_active = true;
        true
    }

    /// The region between point and mark, if the mark is set.
    pub fn region(&self) -> Option<(usize, usize)> {
        self.mark.map(|m| (m.min(self.point), m.max(self.point)))
    }

    pub fn is_modified(&self) -> bool {
        self.modified
    }

    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    pub fn set_read_only(&mut self, read_only: bool) {
        self.read_only = read_only;
    }

    /// True if the file was not valid UTF-8 and was decoded lossily.
    pub fn is_lossy(&self) -> bool {
        self.lossy
    }

    pub fn line_ending(&self) -> LineEnding {
        self.line_ending
    }

    pub fn set_modified(&mut self, modified: bool) {
        self.modified = modified;
    }

    /// Stops recording undo information (for logs such as `*Messages*`).
    pub fn disable_undo(&mut self) {
        self.undo_enabled = false;
        self.undo = UndoList::default();
    }

    pub fn major_mode(&self) -> &str {
        &self.major_mode
    }

    pub fn set_major_mode(&mut self, mode: impl Into<String>) {
        self.major_mode = mode.into();
    }

    /// Incremented on every change; used to detect modifications.
    pub fn version(&self) -> u64 {
        self.version
    }

    fn check_writable(&self) -> Result<(), EditError> {
        if self.read_only {
            Err(EditError::ReadOnly(self.name.clone()))
        } else {
            Ok(())
        }
    }

    pub fn insert(&mut self, pos: usize, text: &str) -> Result<(), EditError> {
        self.check_writable()?;
        if text.is_empty() {
            return Ok(());
        }
        let pos = pos.min(self.len_chars());
        let n = text.chars().count();
        if self.undo_enabled {
            self.undo.record(
                Change {
                    pos,
                    removed: String::new(),
                    inserted: text.to_owned(),
                },
                self.point,
                !self.modified,
            );
        }
        self.text.insert(pos, text);
        if self.point >= pos {
            self.point += n;
        }
        let shift = |p: &mut usize| {
            if *p > pos {
                *p += n;
            }
        };
        self.mark.iter_mut().for_each(shift);
        self.mark_ring.iter_mut().for_each(shift);
        self.touch();
        Ok(())
    }

    pub fn insert_at_point(&mut self, text: &str) -> Result<(), EditError> {
        self.insert(self.point, text)
    }

    /// Deletes `start..end` and returns the removed text.
    pub fn delete(&mut self, start: usize, end: usize) -> Result<String, EditError> {
        self.check_writable()?;
        let len = self.len_chars();
        let (start, end) = (start.min(len), end.min(len));
        if start >= end {
            return Ok(String::new());
        }
        let removed = self.slice(start, end);
        if self.undo_enabled {
            self.undo.record(
                Change {
                    pos: start,
                    removed: removed.clone(),
                    inserted: String::new(),
                },
                self.point,
                !self.modified,
            );
        }
        self.text.remove(start..end);
        let adjust = |p: &mut usize| {
            if *p >= end {
                *p -= end - start;
            } else if *p > start {
                *p = start;
            }
        };
        adjust(&mut self.point);
        self.mark.iter_mut().for_each(adjust);
        self.mark_ring.iter_mut().for_each(adjust);
        self.touch();
        Ok(removed)
    }

    pub fn replace(&mut self, start: usize, end: usize, text: &str) -> Result<(), EditError> {
        self.check_writable()?;
        self.delete(start, end)?;
        self.insert(start.min(self.len_chars()), text)
    }

    fn touch(&mut self) {
        self.modified = true;
        self.version += 1;
    }

    /// Closes the current undo group.
    pub fn undo_boundary(&mut self) {
        self.undo.boundary();
    }

    /// Starts a fresh undo chain (call when a non-undo command ran in between).
    pub fn undo_break_chain(&mut self) {
        self.undo.break_chain();
    }

    /// Undoes one group. Returns `Ok(false)` when there is nothing left to undo.
    pub fn undo(&mut self) -> Result<bool, EditError> {
        self.check_writable()?;
        let Some(group) = self.undo.next_undo() else {
            return Ok(false);
        };
        for change in group.changes.iter().rev() {
            let inserted = change.inserted.chars().count();
            self.delete(change.pos, change.pos + inserted)?;
            self.insert(change.pos, &change.removed)?;
        }
        self.set_point(group.point_before);
        if group.was_unmodified {
            self.modified = false;
        }
        Ok(true)
    }

    /// Writes the buffer to its file atomically.
    pub fn save(&mut self) -> io::Result<()> {
        let Some(path) = self.path.clone() else {
            return Err(io::Error::other("buffer is not visiting a file"));
        };
        write_atomic(&path, &self.text, self.line_ending)?;
        self.modified = false;
        self.lossy = false;
        self.undo.mark_saved();
        self.disk_stamp = DiskStamp::of(&path);
        Ok(())
    }

    /// True if the visited file was changed by another program since it was
    /// last read or written. A file that has disappeared does not count.
    pub fn changed_on_disk(&self) -> bool {
        let (Some(path), Some(stamp)) = (&self.path, self.disk_stamp) else {
            return false;
        };
        DiskStamp::of(path).is_some_and(|now| now != stamp)
    }

    /// Replaces the text with the file's current contents. Point and mark are
    /// kept (clamped to the new length); the undo history is cleared, since
    /// it describes the old text.
    pub fn revert(&mut self) -> io::Result<()> {
        let Some(path) = self.path.clone() else {
            return Err(io::Error::other("buffer is not visiting a file"));
        };
        let (text, line_ending, lossy) = read_rope(File::open(&path)?, READ_CHUNK)?;
        self.text = text;
        self.line_ending = line_ending;
        self.lossy = lossy;
        self.read_only = lossy || fs::metadata(&path).is_ok_and(|m| m.permissions().readonly());
        let len = self.len_chars();
        self.point = self.point.min(len);
        self.mark = self.mark.map(|m| m.min(len));
        self.mark_active = false;
        self.mark_ring.iter_mut().for_each(|m| *m = (*m).min(len));
        self.undo = UndoList::default();
        self.modified = false;
        self.version += 1;
        self.disk_stamp = DiskStamp::of(&path);
        Ok(())
    }

    /// Associates the buffer with `path` and saves it there.
    pub fn save_as(&mut self, path: PathBuf) -> io::Result<()> {
        self.name = file_name(&path);
        self.path = Some(path);
        self.save()
    }
}

fn line_len(rope: &Rope, line: usize) -> usize {
    let slice = rope.line(line);
    let n = slice.len_chars();
    if n > 0 && slice.char(n - 1) == '\n' {
        n - 1
    } else {
        n
    }
}

/// Decodes `reader` into a rope chunk by chunk, so loading a file needs
/// little memory beyond the rope itself. The line ending is detected from the
/// first newline; with CRLF, every CRLF becomes LF.
fn read_rope(mut reader: impl Read, chunk_size: usize) -> io::Result<(Rope, LineEnding, bool)> {
    let mut builder = RopeBuilder::new();
    let mut buf = vec![0; chunk_size];
    let mut pending = Vec::new();
    let mut text = String::new();
    let mut line_ending = None;
    let mut lossy = false;
    let mut carry_cr = false;
    loop {
        let n = match reader.read(&mut buf) {
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        let eof = n == 0;
        pending.extend_from_slice(&buf[..n]);
        text.clear();
        if carry_cr {
            text.push('\r');
        }
        let consumed = decode_utf8(&pending, eof, &mut text, &mut lossy);
        pending.drain(..consumed);
        // A trailing CR may be the first half of a CRLF split across chunks.
        carry_cr = !eof && text.ends_with('\r');
        if carry_cr {
            text.pop();
        }
        if line_ending.is_none() {
            if let Some(i) = text.find('\n') {
                line_ending = Some(if text[..i].ends_with('\r') {
                    LineEnding::Crlf
                } else {
                    LineEnding::Lf
                });
            }
        }
        if line_ending == Some(LineEnding::Crlf) {
            builder.append(&text.replace("\r\n", "\n"));
        } else {
            builder.append(&text);
        }
        if eof {
            return Ok((builder.finish(), line_ending.unwrap_or_default(), lossy));
        }
    }
}

/// Appends the UTF-8 decoded prefix of `bytes` to `out`, replacing invalid
/// sequences with U+FFFD. An incomplete sequence at the end is left
/// undecoded unless `eof`. Returns the number of bytes consumed.
fn decode_utf8(bytes: &[u8], eof: bool, out: &mut String, lossy: &mut bool) -> usize {
    let mut rest = bytes;
    loop {
        match std::str::from_utf8(rest) {
            Ok(s) => {
                out.push_str(s);
                return bytes.len();
            }
            Err(e) => {
                let valid = e.valid_up_to();
                out.push_str(std::str::from_utf8(&rest[..valid]).unwrap_or_default());
                match e.error_len() {
                    Some(len) => {
                        out.push('\u{FFFD}');
                        *lossy = true;
                        rest = &rest[valid + len..];
                    }
                    None if eof => {
                        out.push('\u{FFFD}');
                        *lossy = true;
                        return bytes.len();
                    }
                    None => return bytes.len() - (rest.len() - valid),
                }
            }
        }
    }
}

/// The buffer name for a file: its file name.
pub fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

/// Writes to a temporary file in the same directory, then renames it over the
/// target, so a crash never leaves a half-written file.
fn write_atomic(path: &Path, text: &Rope, line_ending: LineEnding) -> io::Result<()> {
    // Follow symlinks so the link itself is not replaced by a regular file.
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let dir = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let tmp = dir.join(format!(
        ".{}.rustmacs-{}.tmp",
        file_name(&target),
        std::process::id()
    ));
    let result = (|| -> io::Result<()> {
        let mut writer = BufWriter::new(File::create(&tmp)?);
        for chunk in text.chunks() {
            match line_ending {
                LineEnding::Lf => writer.write_all(chunk.as_bytes())?,
                LineEnding::Crlf => writer.write_all(chunk.replace('\n', "\r\n").as_bytes())?,
            }
        }
        let file = writer.into_inner().map_err(|e| e.into_error())?;
        file.sync_all()?;
        if let Ok(meta) = fs::metadata(&target) {
            fs::set_permissions(&tmp, meta.permissions())?;
        }
        fs::rename(&tmp, &target)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rustmacs-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn insert_delete_adjust_point_and_mark() {
        let mut b = Buffer::from_text("t", "hello world");
        b.set_point(5);
        b.push_mark(8, true);
        b.insert(0, ">> ").unwrap();
        assert_eq!((b.point(), b.mark()), (8, Some(11)));
        b.delete(0, 9).unwrap();
        assert_eq!(b.text(), "world");
        assert_eq!((b.point(), b.mark()), (0, Some(2)));
        assert!(b.is_modified());
    }

    #[test]
    fn insert_at_point_moves_point() {
        let mut b = Buffer::new("t");
        b.insert_at_point("abc").unwrap();
        assert_eq!(b.point(), 3);
    }

    #[test]
    fn lines() {
        let b = Buffer::from_text("t", "ab\ncde\n");
        assert_eq!(b.len_lines(), 3);
        assert_eq!(b.line_string(1), "cde");
        assert_eq!(b.line_end(0), 2);
        assert_eq!(b.line_end(1), 6);
        assert_eq!(b.line_end(2), 7);
        assert_eq!(b.char_to_line(3), 1);
    }

    #[test]
    fn undo_and_redo_via_undo() {
        let mut b = Buffer::from_text("t", "abc");
        b.set_point(3);
        b.insert_at_point("d").unwrap();
        b.undo_boundary();
        b.delete(0, 1).unwrap();
        b.undo_boundary();
        assert_eq!(b.text(), "bcd");

        assert!(b.undo().unwrap());
        assert_eq!(b.text(), "abcd");
        b.undo_boundary();
        assert!(b.undo().unwrap());
        assert_eq!(b.text(), "abc");
        assert!(!b.is_modified());
        assert!(!b.undo().unwrap());

        // A new chain undoes the undos (redo).
        b.undo_boundary();
        b.undo_break_chain();
        assert!(b.undo().unwrap());
        assert_eq!(b.text(), "abcd");
    }

    #[test]
    fn read_only_rejects_edits() {
        let mut b = Buffer::from_text("t", "x");
        b.set_read_only(true);
        assert!(b.insert(0, "y").is_err());
        assert!(b.delete(0, 1).is_err());
    }

    #[test]
    fn detects_external_change_and_reverts() {
        let dir = temp_dir("disk");
        let path = dir.join("a.txt");
        fs::write(&path, "one\n").unwrap();
        let mut b = Buffer::from_file(&path).unwrap();
        assert!(!b.changed_on_disk());
        b.set_point(3);
        b.insert(0, "x").unwrap();
        b.save().unwrap();
        assert!(!b.changed_on_disk());

        fs::write(&path, "changed by someone else\n").unwrap();
        assert!(b.changed_on_disk());
        b.revert().unwrap();
        assert_eq!(b.text(), "changed by someone else\n");
        assert_eq!(b.point(), 4);
        assert!(!b.is_modified() && !b.changed_on_disk());
        // The old undo history no longer applies.
        assert!(!b.undo().unwrap());

        fs::remove_file(&path).unwrap();
        assert!(!b.changed_on_disk());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn disabled_undo_records_nothing() {
        let mut b = Buffer::new("log");
        b.disable_undo();
        b.insert(0, "line\n").unwrap();
        assert!(!b.undo().unwrap());
        assert_eq!(b.text(), "line\n");
    }

    #[test]
    fn save_and_load_preserve_crlf() {
        let dir = temp_dir("crlf");
        let path = dir.join("a.txt");
        fs::write(&path, "one\r\ntwo\r\n").unwrap();
        let mut b = Buffer::from_file(&path).unwrap();
        assert_eq!(b.text(), "one\ntwo\n");
        assert_eq!(b.line_ending(), LineEnding::Crlf);
        b.insert(b.len_chars(), "three\n").unwrap();
        b.save().unwrap();
        assert!(!b.is_modified());
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "one\r\ntwo\r\nthree\r\n"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn chunked_decoding_handles_split_sequences() {
        let mut input = "a\r\n".as_bytes().to_vec();
        input.extend_from_slice("日本\r\nx".as_bytes());
        input.extend_from_slice(&[0xff, b'y', 0xe6]);
        // Every chunk boundary splits something: CRLF, a 3-byte char, ...
        for chunk in 1..8 {
            let (rope, ending, lossy) = read_rope(input.as_slice(), chunk).unwrap();
            assert_eq!(
                rope.to_string(),
                "a\n日本\nx\u{FFFD}y\u{FFFD}",
                "chunk {chunk}"
            );
            assert_eq!(ending, LineEnding::Crlf);
            assert!(lossy);
        }
        let (rope, ending, lossy) = read_rope("a\nb\r".as_bytes(), 2).unwrap();
        assert_eq!(
            (rope.to_string().as_str(), ending, lossy),
            ("a\nb\r", LineEnding::Lf, false)
        );
    }

    #[test]
    fn invalid_utf8_is_read_only() {
        let dir = temp_dir("lossy");
        let path = dir.join("bin");
        fs::write(&path, [0x66, 0xff, 0x67]).unwrap();
        let b = Buffer::from_file(&path).unwrap();
        assert!(b.is_lossy());
        assert!(b.is_read_only());
        let _ = fs::remove_dir_all(dir);
    }

    proptest::proptest! {
        #[test]
        fn undo_all_restores_original(
            original in "[a-z\n日本]{0,20}",
            edits in proptest::collection::vec((0usize..30, 0usize..5, "[a-z\n語]{0,4}"), 1..20),
        ) {
            let mut b = Buffer::from_text("t", &original);
            for (pos, del, ins) in &edits {
                let start = (*pos).min(b.len_chars());
                b.delete(start, start + del).unwrap();
                b.insert(start, ins).unwrap();
                b.undo_boundary();
            }
            while b.undo().unwrap() {}
            proptest::prop_assert_eq!(b.text(), original);
        }
    }

    #[test]
    fn mark_ring() {
        let mut b = Buffer::from_text("t", "0123456789");
        b.push_mark(1, false);
        b.push_mark(5, false);
        b.set_point(9);
        assert!(b.pop_mark());
        assert_eq!((b.point(), b.mark()), (5, Some(1)));
    }
}
