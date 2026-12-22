//! Grapheme- and word-level navigation over a rope.
//!
//! All positions are char indices.

use ropey::Rope;
use unicode_segmentation::{GraphemeCursor, GraphemeIncomplete};

/// Returns the char index of the grapheme boundary after `char_idx`.
pub fn next_grapheme_boundary(rope: &Rope, char_idx: usize) -> usize {
    let len = rope.len_chars();
    if char_idx >= len {
        return len;
    }
    let byte_idx = rope.char_to_byte(char_idx);
    let (mut chunk, mut chunk_start, _, _) = rope.chunk_at_byte(byte_idx);
    let mut cursor = GraphemeCursor::new(byte_idx, rope.len_bytes(), true);
    loop {
        match cursor.next_boundary(chunk, chunk_start) {
            Ok(None) => return len,
            Ok(Some(b)) => return rope.byte_to_char(b),
            Err(GraphemeIncomplete::NextChunk) => {
                let (c, s, _, _) = rope.chunk_at_byte(chunk_start + chunk.len());
                chunk = c;
                chunk_start = s;
            }
            Err(GraphemeIncomplete::PreContext(n)) => {
                let (c, s, _, _) = rope.chunk_at_byte(n - 1);
                cursor.provide_context(c, s);
            }
            Err(_) => return char_idx + 1,
        }
    }
}

/// Returns the char index of the grapheme boundary before `char_idx`.
pub fn prev_grapheme_boundary(rope: &Rope, char_idx: usize) -> usize {
    if char_idx == 0 {
        return 0;
    }
    let char_idx = char_idx.min(rope.len_chars());
    let byte_idx = rope.char_to_byte(char_idx);
    let (mut chunk, mut chunk_start, _, _) = rope.chunk_at_byte(byte_idx);
    let mut cursor = GraphemeCursor::new(byte_idx, rope.len_bytes(), true);
    loop {
        match cursor.prev_boundary(chunk, chunk_start) {
            Ok(None) => return 0,
            Ok(Some(b)) => return rope.byte_to_char(b),
            Err(GraphemeIncomplete::PrevChunk) => {
                let (c, s, _, _) = rope.chunk_at_byte(chunk_start - 1);
                chunk = c;
                chunk_start = s;
            }
            Err(GraphemeIncomplete::PreContext(n)) => {
                let (c, s, _, _) = rope.chunk_at_byte(n - 1);
                cursor.provide_context(c, s);
            }
            Err(_) => return char_idx - 1,
        }
    }
}

/// Classifies word constituents. Characters of the same class form one word,
/// so that, like Emacs, a run of kanji followed by hiragana is two words.
fn word_class(c: char) -> Option<u8> {
    match c {
        '\u{3040}'..='\u{309F}' => Some(1),
        '\u{30A0}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}' | '\u{FF66}'..='\u{FF9F}' => Some(2),
        '\u{3400}'..='\u{4DBF}'
        | '\u{4E00}'..='\u{9FFF}'
        | '\u{F900}'..='\u{FAFF}'
        | '\u{20000}'..='\u{2FFFF}' => Some(3),
        c if c.is_alphanumeric() => Some(0),
        _ => None,
    }
}

/// Returns true if `c` is part of a word.
pub fn is_word_char(c: char) -> bool {
    word_class(c).is_some()
}

/// Returns the position after the end of the next word.
pub fn forward_word(rope: &Rope, pos: usize) -> usize {
    let mut i = pos.min(rope.len_chars());
    let mut class = None;
    for c in rope.chars_at(i) {
        match (class, word_class(c)) {
            (None, None) => {}
            (None, Some(k)) => class = Some(k),
            (Some(k), Some(k2)) if k == k2 => {}
            (Some(_), _) => return i,
        }
        i += 1;
    }
    i
}

/// Returns the position of the start of the previous word.
pub fn backward_word(rope: &Rope, pos: usize) -> usize {
    let mut i = pos.min(rope.len_chars());
    let mut class = None;
    let mut chars = rope.chars_at(i);
    while let Some(c) = chars.prev() {
        match (class, word_class(c)) {
            (None, None) => {}
            (None, Some(k)) => class = Some(k),
            (Some(k), Some(k2)) if k == k2 => {}
            (Some(_), _) => return i,
        }
        i -= 1;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphemes_combining_and_emoji() {
        // "e" + combining acute, family emoji (ZWJ sequence), "x"
        let rope = Rope::from_str("e\u{301}\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}x");
        assert_eq!(next_grapheme_boundary(&rope, 0), 2);
        assert_eq!(next_grapheme_boundary(&rope, 2), 7);
        assert_eq!(next_grapheme_boundary(&rope, 7), 8);
        assert_eq!(next_grapheme_boundary(&rope, 8), 8);
        assert_eq!(prev_grapheme_boundary(&rope, 8), 7);
        assert_eq!(prev_grapheme_boundary(&rope, 7), 2);
        assert_eq!(prev_grapheme_boundary(&rope, 2), 0);
        assert_eq!(prev_grapheme_boundary(&rope, 0), 0);
    }

    #[test]
    fn graphemes_across_chunks() {
        let text = "a\u{301}".repeat(5000);
        let rope = Rope::from_str(&text);
        let mut pos = 0;
        let mut count = 0;
        while pos < rope.len_chars() {
            pos = next_grapheme_boundary(&rope, pos);
            count += 1;
        }
        assert_eq!(count, 5000);
        while pos > 0 {
            pos = prev_grapheme_boundary(&rope, pos);
            count -= 1;
        }
        assert_eq!(count, 0);
    }

    #[test]
    fn words_ascii() {
        let rope = Rope::from_str("  foo-bar baz");
        assert_eq!(forward_word(&rope, 0), 5);
        assert_eq!(forward_word(&rope, 5), 9);
        assert_eq!(forward_word(&rope, 9), 13);
        assert_eq!(backward_word(&rope, 13), 10);
        assert_eq!(backward_word(&rope, 10), 6);
        assert_eq!(backward_word(&rope, 6), 2);
        assert_eq!(backward_word(&rope, 2), 0);
    }

    #[test]
    fn words_japanese_split_by_script() {
        // 漢字 + ひらがな + カタカナ
        let rope = Rope::from_str("日本語のテキスト");
        assert_eq!(forward_word(&rope, 0), 3);
        assert_eq!(forward_word(&rope, 3), 4);
        assert_eq!(forward_word(&rope, 4), 8);
        assert_eq!(backward_word(&rope, 8), 4);
    }
}
