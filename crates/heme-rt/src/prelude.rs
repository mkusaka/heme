//! Types that every program sees.
pub use std::cmp::Ordering;
use std::sync::OnceLock;
use std::time::Instant;

/// A growable byte buffer (`std.bytes.Bytes`).
pub type Bytes = Vec<u8>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Os {
    Linux,
    MacOs,
    Windows,
    Wasm,
}

/// The target system. Systems other than Linux and macOS take the paths Blood
/// gives platforms without open-file-description locks.
#[inline]
pub const fn target_os() -> Os {
    if cfg!(target_os = "linux") {
        Os::Linux
    } else if cfg!(target_os = "macos") {
        Os::MacOs
    } else {
        Os::Wasm
    }
}

/// Nanoseconds on a monotonic clock.
pub fn now_ns() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    // One, not zero: a zero deadline means "do not wait".
    START.get_or_init(Instant::now).elapsed().as_nanos() as u64 + 1
}

use crate::made::types::{Malformed, NotFound, Overflow};
impl std::error::Error for NotFound {}
impl std::error::Error for Malformed {}
impl std::error::Error for Overflow {}

crate::shown_piece!(Os);
impl std::fmt::Display for Os {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Os.{self:?}")
    }
}
impl crate::Hash for Os {
    fn hash(&self) -> u64 {
        *self as u64
    }
}
