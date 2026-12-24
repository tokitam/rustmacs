//! Text search over a rope: literal (KMP, linear time) and regexps
//! (`regex-cursor`, which runs the `regex` engines over rope chunks).
//!
//! Positions are char indices. Matching with `fold` compares lower-cased chars.

use regex_cursor::Input;
use regex_cursor::engines::meta::Regex as MetaRegex;
use regex_cursor::regex_automata::Anchored;
use regex_cursor::regex_automata::util::syntax;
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

/// Smart case for regexps: like [`smart_case_fold`], but upper-case letters
/// in escapes (`\S`, `\W`, `\D`, ...) do not count.
pub fn smart_case_fold_regex(pattern: &str) -> bool {
    let mut escaped = false;
    for c in pattern.chars() {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c.is_uppercase() {
            return false;
        }
    }
    true
}

/// A compiled regular expression (Rust `regex` syntax), searched directly
/// over the rope without copying it. `^` and `$` match at line boundaries.
#[derive(Clone, Debug)]
pub struct Regex {
    re: MetaRegex,
}

/// How far back a backward regexp search looks first; doubled until it
/// reaches the start of the buffer.
const BACKWARD_CHUNK: usize = 4096;

impl Regex {
    /// Compiles `pattern`. The error is a short description for the echo area.
    pub fn new(pattern: &str, fold: bool) -> Result<Self, String> {
        MetaRegex::builder()
            .syntax(
                syntax::Config::new()
                    .case_insensitive(fold)
                    .multi_line(true),
            )
            .build(pattern)
            .map(|re| Self { re })
            .map_err(|e| {
                let text = e
                    .syntax_error()
                    .map_or_else(|| e.to_string(), ToString::to_string);
                text.lines()
                    .rev()
                    .find_map(|l| l.strip_prefix("error: "))
                    .unwrap_or(&text)
                    .to_owned()
            })
    }

    /// The first match starting at or after `from`. Returns `(start, end)`.
    pub fn find_forward(&self, rope: &Rope, from: usize) -> Option<(usize, usize)> {
        let start = rope.char_to_byte(from.min(rope.len_chars()));
        let m = self.re.find(Input::new(rope).range(start..))?;
        Some((rope.byte_to_char(m.start()), rope.byte_to_char(m.end())))
    }

    /// The last match starting before `before`. The match may extend past it.
    pub fn find_backward(&self, rope: &Rope, before: usize) -> Option<(usize, usize)> {
        let before = before.min(rope.len_chars() + 1);
        let mut chunk = BACKWARD_CHUNK;
        loop {
            let lo = before.saturating_sub(chunk);
            let start = rope.char_to_byte(lo.min(rope.len_chars()));
            let found = self
                .re
                .find_iter(Input::new(rope).range(start..))
                .map(|m| (rope.byte_to_char(m.start()), rope.byte_to_char(m.end())))
                .take_while(|m| m.0 < before)
                .last();
            if found.is_some() || lo == 0 {
                return found;
            }
            chunk = chunk.saturating_mul(2);
        }
    }

    /// The text of each capture group of the match starting at `start`
    /// (group 0 is the whole match).
    pub fn captures_at(&self, rope: &Rope, start: usize) -> Option<Vec<Option<String>>> {
        let byte = rope.char_to_byte(start.min(rope.len_chars()));
        let mut input = Input::new(rope).range(byte..);
        input.set_anchored(Anchored::Yes);
        let mut caps = self.re.create_captures();
        self.re.captures(input, &mut caps);
        if !caps.is_match() {
            return None;
        }
        let groups = (0..caps.group_len())
            .map(|i| {
                caps.get_group(i).map(|span| {
                    let (s, e) = (rope.byte_to_char(span.start), rope.byte_to_char(span.end));
                    rope.slice(s..e).to_string()
                })
            })
            .collect();
        Some(groups)
    }

    /// All non-empty matches in `haystack`, as char ranges.
    pub fn find_all(&self, haystack: &str) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        // Convert byte offsets to char offsets incrementally.
        let (mut byte, mut chars) = (0, 0);
        let mut to_char = |b: usize| {
            chars += haystack[byte..b].chars().count();
            byte = b;
            chars
        };
        for m in self.re.find_iter(Input::new(haystack)) {
            if m.start() == m.end() {
                continue;
            }
            let s = to_char(m.start());
            let e = to_char(m.end());
            out.push((s, e));
        }
        out
    }
}

/// Expands an Emacs-style replacement: `\&` is the whole match, `\1` … `\9`
/// a capture group and `\\` a backslash.
pub fn expand_replacement(template: &str, groups: &[Option<String>]) -> String {
    let group = |i: usize| groups.get(i).and_then(|g| g.as_deref()).unwrap_or("");
    let mut out = String::with_capacity(template.len());
    let mut chars = template.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('&') => out.push_str(group(0)),
            Some(d @ '0'..='9') => out.push_str(group(d as usize - '0' as usize)),
            Some('\\') | None => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
        }
    }
    out
}

/// A search string: literal text or a regexp.
#[derive(Clone, Debug)]
pub enum Searcher {
    Literal { needle: String, fold: bool },
    Regex(Regex),
}

impl Searcher {
    /// All non-empty matches in `haystack`, as char ranges.
    pub fn find_all(&self, haystack: &str) -> Vec<(usize, usize)> {
        match self {
            Self::Literal { needle, fold } => find_all(haystack, needle, *fold),
            Self::Regex(re) => re.find_all(haystack),
        }
    }

    /// The first match starting at or after `from`.
    pub fn find_forward(&self, rope: &Rope, from: usize) -> Option<(usize, usize)> {
        match self {
            Self::Literal { needle, fold } => search_forward(rope, from, needle, *fold),
            Self::Regex(re) => re.find_forward(rope, from),
        }
    }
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

    #[test]
    fn regex_forward_backward_over_rope() {
        let rope = Rope::from_str("foo1 bar22\n日本3 baz");
        let re = Regex::new(r"\d+", true).unwrap();
        assert_eq!(re.find_forward(&rope, 0), Some((3, 4)));
        assert_eq!(re.find_forward(&rope, 4), Some((8, 10)));
        assert_eq!(re.find_forward(&rope, 11), Some((13, 14)));
        assert_eq!(re.find_backward(&rope, 13), Some((8, 10)));
        assert_eq!(re.find_backward(&rope, 14), Some((13, 14)));
        assert_eq!(re.find_backward(&rope, 3), None);
        // `^` matches at line starts only, also when searching from mid-buffer.
        let re = Regex::new(r"^\w+", true).unwrap();
        assert_eq!(re.find_forward(&rope, 1), Some((11, 14)));
    }

    #[test]
    fn regex_backward_across_chunks() {
        let text = format!("x{}", "-".repeat(10_000));
        let rope = Rope::from_str(&text);
        let re = Regex::new("x", true).unwrap();
        assert_eq!(re.find_backward(&rope, rope.len_chars()), Some((0, 1)));
    }

    #[test]
    fn regex_case_and_errors() {
        assert!(smart_case_fold_regex(r"\Sfoo"));
        assert!(!smart_case_fold_regex(r"Foo"));
        let rope = Rope::from_str("FOO");
        assert!(
            Regex::new("foo", true)
                .unwrap()
                .find_forward(&rope, 0)
                .is_some()
        );
        assert!(
            Regex::new("foo", false)
                .unwrap()
                .find_forward(&rope, 0)
                .is_none()
        );
        let err = Regex::new("(foo", true).unwrap_err();
        assert!(err.contains("unclosed"), "{err}");
    }

    #[test]
    fn regex_captures_and_replacement() {
        let rope = Rope::from_str("x = key: value");
        let re = Regex::new(r"(\w+): (\w+)", true).unwrap();
        let groups = re.captures_at(&rope, 4).unwrap();
        assert_eq!(groups[0].as_deref(), Some("key: value"));
        assert_eq!(
            expand_replacement(r"\2=\1 (\&) \\", &groups),
            r"value=key (key: value) \"
        );
        assert_eq!(re.find_all("a: b 日本: c"), vec![(0, 4), (5, 10)]);
    }
}
