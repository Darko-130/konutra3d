//! Model Context Protocol, through which AI agents use the program's tools.
//!
//! Knows nothing about figures: the tools come from the caller. Two ways lead in,
//! see `http` and `stdio`. Both the current protocol version without sessions and
//! the older ones with a handshake work.

pub mod http;
mod protocol;
pub mod stdio;

pub use protocol::{Server, Tools, failure, text};
