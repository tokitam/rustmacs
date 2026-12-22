//! Text model for rustmacs: buffers, point/mark, undo, kill ring and search.
//!
//! This crate has no terminal I/O so that all editing logic can be unit-tested.
//! See `docs/architecture.md` section 4.1–4.4.

pub mod buffer;
pub mod kill_ring;
pub mod search;
pub mod text;
pub mod undo;

pub use buffer::{Buffer, EditError, LineEnding};
pub use kill_ring::KillRing;
pub use ropey::Rope;
