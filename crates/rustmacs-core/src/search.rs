//! Literal text search over a rope (KMP, linear time).
//!
//! Positions are char indices. Matching with `fold` compares lower-cased chars.

use ropey::Rope;

/// Emacs "smart case": fold case unless the needle contains an upper-case letter.
pub fn smart_case_fold(needle: &str) -> bool {
    !needle.chars().any(char::is_uppercase)
}

fn fold_char(c: char, fold: bool) -> char {
    if fold {
        c.to_lowercase().next().unwrap_or(c)
    } else {
        c
    }
}

struct Pattern {
    chars: Vec<char>,
    fail: Vec<usize>,
    fold: bool,
}

impl Pattern {
    fn new(chars: impl Iterator<Item = char>, fold: bool) -> Self {
        let chars: Vec<char> = chars.map(|c| fold_char(c, fold)).collect();
        let mut fail = vec![0; chars.len()];
        let mut k = 0;
        for i in 1..chars.len() {
            while k > 0 && chars[i] != chars[k] {
                k = fail[k - 1];
            }
            if chars[i] == chars[k] {
                k += 1;
            }
            fail[i] = k;
        }
        Self { chars, fail, fold }
    }

    /// Feeds one char; returns true when a full match ends at it.
    fn step(&self, k: &mut usize, c: char) -> bool {
        let c = fold_char(c, self.fold);
        while *k > 0 && self.chars[*k] != c {
            *k = self.fail[*k - 1];
        }
        if self.chars[*k] == c {
            *k += 1;
        }
        *k == self.chars.len()
    }
}

/// Finds the first match starting at or after `from`. Returns `(start, end)`.
pub fn search_forward(
    rope: &Rope,
    from: usize,
    needle: &str,
    fold: bool,
) -> Option<(usize, usize)> {
    let from = from.min(rope.len_chars());
    if needle.is_empty() {
        return Some((from, from));
    }
    let pattern = Pattern::new(needle.chars(), fold);
    let n = pattern.chars.len();
    let mut k = 0;
    let mut idx = from;
    for c in rope.chars_at(from) {
        idx += 1;
        if pattern.step(&mut k, c) {
            return Some((idx - n, idx));
        }
    }
    None
}

/// Finds the last match ending at or before `from`. Returns `(start, end)`.
pub fn search_backward(
    rope: &Rope,
    from: usize,
    needle: &str,
    fold: bool,
) -> Option<(usize, usize)> {
    let from = from.min(rope.len_chars());
    if needle.is_empty() {
        return Some((from, from));
    }
    let pattern = Pattern::new(needle.chars().rev(), fold);
    let n = pattern.chars.len();
    let mut k = 0;
    let mut idx = from;
    let mut chars = rope.chars_at(from);
    while let Some(c) = chars.prev() {
        idx -= 1;
        if pattern.step(&mut k, c) {
            return Some((idx, idx + n));
        }
    }
    None
}

/// Finds all non-overlapping matches in `haystack`, as char ranges.
pub fn find_all(haystack: &str, needle: &str, fold: bool) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    if needle.is_empty() {
        return out;
    }
    let pattern = Pattern::new(needle.chars(), fold);
    let n = pattern.chars.len();
    let mut k = 0;
    for (i, c) in haystack.chars().enumerate() {
        if pattern.step(&mut k, c) {
            out.push((i + 1 - n, i + 1));
            k = 0;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forward_and_backward() {
        let rope = Rope::from_str("abcabcab");
        assert_eq!(search_forward(&rope, 0, "cab", true), Some((2, 5)));
        assert_eq!(search_forward(&rope, 3, "cab", true), Some((5, 8)));
        assert_eq!(search_forward(&rope, 6, "cab", true), None);
        assert_eq!(search_backward(&rope, 8, "cab", true), Some((5, 8)));
        assert_eq!(search_backward(&rope, 7, "cab", true), Some((2, 5)));
        assert_eq!(search_backward(&rope, 4, "cab", true), None);
    }

    #[test]
    fn kmp_partial_overlap() {
        let rope = Rope::from_str("aaab");
        assert_eq!(search_forward(&rope, 0, "aab", true), Some((1, 4)));
        assert_eq!(search_backward(&rope, 4, "aab", true), Some((1, 4)));
    }

    #[test]
    fn case_folding() {
        let rope = Rope::from_str("Hello hello");
        assert!(smart_case_fold("hello"));
        assert!(!smart_case_fold("Hello"));
        assert_eq!(search_forward(&rope, 0, "hello", true), Some((0, 5)));
        assert_eq!(search_forward(&rope, 0, "hello", false), Some((6, 11)));
    }

    #[test]
    fn multibyte() {
        let rope = Rope::from_str("日本語の日本");
        assert_eq!(search_forward(&rope, 1, "日本", true), Some((4, 6)));
        assert_eq!(find_all("日本語の日本", "日本", true), vec![(0, 2), (4, 6)]);
    }
}
