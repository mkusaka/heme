//! Translated from `std.io.Options`.
use crate::io::*;
use crate::made::io::Options;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/io.blood
#[cfg(test)]
impl Options {
    /// The default limits: a 1 MiB line and 8 KiB reads.
    pub fn default() -> rt::io::Options {
        rt::io::Options {
            max_line_bytes: rt::io::DEFAULT_MAX_LINE_BYTES,
            buffer_bytes: rt::io::DEFAULT_BUFFER_BYTES,
        }
    }
}

// std/io.blood
#[cfg(test)]
impl Options {
    /// The default buffer size, with one line's body bounded at `max_line_bytes`.
    pub fn bounded(max_line_bytes: u64) -> rt::io::Options {
        rt::io::Options {
            max_line_bytes,
            buffer_bytes: rt::io::DEFAULT_BUFFER_BYTES,
        }
    }
}
