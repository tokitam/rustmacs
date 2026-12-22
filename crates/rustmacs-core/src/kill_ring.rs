//! The kill ring.

use std::collections::VecDeque;

const DEFAULT_CAPACITY: usize = 60;

#[derive(Debug)]
pub struct KillRing {
    entries: VecDeque<String>,
    capacity: usize,
    yank_index: usize,
}

impl Default for KillRing {
    fn default() -> Self {
        Self::new(DEFAULT_CAPACITY)
    }
}

impl KillRing {
    pub fn new(capacity: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            capacity: capacity.max(1),
            yank_index: 0,
        }
    }

    /// Adds a new entry.
    pub fn push(&mut self, text: String) {
        self.entries.push_front(text);
        self.entries.truncate(self.capacity);
        self.yank_index = 0;
    }

    /// Extends the newest entry (for consecutive kills). `before` prepends.
    pub fn append(&mut self, text: &str, before: bool) {
        match self.entries.front_mut() {
            Some(front) if before => front.insert_str(0, text),
            Some(front) => front.push_str(text),
            None => self.entries.push_front(text.to_owned()),
        }
        self.yank_index = 0;
    }

    /// The entry the next yank inserts.
    pub fn current(&self) -> Option<&str> {
        self.entries.get(self.yank_index).map(String::as_str)
    }

    /// Moves the yank pointer by `n` entries (towards older kills) and returns the new entry.
    pub fn rotate(&mut self, n: i64) -> Option<&str> {
        let len = self.entries.len() as i64;
        if len == 0 {
            return None;
        }
        self.yank_index = (self.yank_index as i64 + n).rem_euclid(len) as usize;
        self.current()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_append_rotate() {
        let mut k = KillRing::new(3);
        k.push("a".into());
        k.append("b", false);
        k.append("0", true);
        assert_eq!(k.current(), Some("0ab"));
        k.push("c".into());
        k.push("d".into());
        k.push("e".into());
        assert_eq!(k.len(), 3);
        assert_eq!(k.rotate(1), Some("d"));
        assert_eq!(k.rotate(2), Some("e"));
        assert_eq!(k.rotate(-1), Some("c"));
    }
}
