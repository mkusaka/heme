//! Translated from `std.sys.stdio.Capture`.
pub use crate::made::types::*;
use crate::sys::stdio::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/layers.blood
impl Capture {
    /// Clears captured stderr on the active `std.sys.Stdio.Capture`, keeping stdin and stdout.
    #[inline]
    pub fn clear_stderr() {
        rt::sys::stdio::capture_control::clear_stderr();
    }
}

// std/test/layers.blood
impl Capture {
    /// Clears captured stdout on the active `std.sys.Stdio.Capture`, keeping stdin and stderr.
    #[inline]
    pub fn clear_stdout() {
        rt::sys::stdio::capture_control::clear_stdout();
    }
}

// std/test/layers.blood
impl Capture {
    /// Appends `bytes` to the active `std.sys.Stdio.Capture` stdin buffer.
    #[inline]
    pub fn feed(bytes: &[u8]) {
        rt::sys::stdio::capture_control::feed(bytes);
    }
}

// std/test/layers.blood
impl Capture {
    /// Appends `s`'s bytes to the active `std.sys.Stdio.Capture` stdin buffer.
    #[inline]
    pub fn feed_text(s: &str) {
        rt::sys::stdio::capture_control::feed_text(s);
    }
}

// std/test/layers.blood
impl Capture {
    /// Makes `is_tty` on the active `std.sys.Stdio.Capture` answer `on` for every descriptor.
    #[inline]
    pub fn set_tty(on: bool) {
        rt::sys::stdio::capture_control::set_tty(on);
    }
}

// std/test/layers.blood
impl Capture {
    /// Returns the active `std.sys.Stdio.Capture` stderr bytes as a fresh list without draining.
    #[inline]
    pub fn stderr_bytes() -> Vec<u8> {
        rt::sys::stdio::capture_control::stderr_bytes()
    }
}

// std/test/layers.blood
impl Capture {
    /// Returns the active `std.sys.Stdio.Capture` stderr bytes as UTF-8 text without draining.
    #[inline]
    pub fn stderr_text() -> Result<Str, Malformed> {
        rt::sys::stdio::capture_control::stderr_text()
    }
}

// std/test/layers.blood
impl Capture {
    /// Returns how many stdin bytes have not yet been read from the active `std.sys.Stdio.Capture`.
    #[inline]
    pub fn stdin_left() -> u64 {
        rt::sys::stdio::capture_control::stdin_left()
    }
}

// std/test/layers.blood
impl Capture {
    /// Returns the active `std.sys.Stdio.Capture` stdout bytes as a fresh list without draining.
    #[inline]
    pub fn stdout_bytes() -> Vec<u8> {
        rt::sys::stdio::capture_control::stdout_bytes()
    }
}

// std/test/layers.blood
impl Capture {
    /// Returns the active `std.sys.Stdio.Capture` stdout bytes as UTF-8 text without draining.
    #[inline]
    pub fn stdout_text() -> Result<Str, Malformed> {
        rt::sys::stdio::capture_control::stdout_text()
    }
}
