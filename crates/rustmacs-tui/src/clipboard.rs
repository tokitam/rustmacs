//! Copying to the system clipboard with the OSC 52 escape sequence, which
//! works over SSH and inside tmux (with `set-clipboard on`) without any
//! platform clipboard library.

use std::io::{self, Write};

/// Larger kills are not sent; many terminals drop or truncate long sequences.
pub(crate) const MAX_BYTES: usize = 100_000;

/// Writes `ESC ] 52 ; c ; <base64> BEL`. Text over [`MAX_BYTES`] is skipped.
pub(crate) fn write_osc52(out: &mut impl Write, text: &str) -> io::Result<()> {
    if text.len() > MAX_BYTES {
        return Ok(());
    }
    write!(out, "\x1b]52;c;{}\x07", base64(text.as_bytes()))
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = u32::from(b[0]) << 16 | u32::from(b[1]) << 8 | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_encoding() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64("日本".as_bytes()), "5pel5pys");
    }

    #[test]
    fn osc52_sequence_and_limit() {
        let mut out = Vec::new();
        write_osc52(&mut out, "hi").unwrap();
        assert_eq!(out, b"\x1b]52;c;aGk=\x07");
        let mut out = Vec::new();
        write_osc52(&mut out, &"x".repeat(MAX_BYTES + 1)).unwrap();
        assert!(out.is_empty());
    }
}
