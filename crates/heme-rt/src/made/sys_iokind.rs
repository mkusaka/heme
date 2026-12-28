//! Translated from `std.sys.IoKind`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys.blood
impl IoKind {
    /// The OS text for `kind` (`No such file or directory`), the one human message every
    /// formatter reads. `Other` asks the canonical errno table, so a code std names reads here
    /// exactly as it does in `strerror` on Linux, macOS, and Windows.
    pub fn message(self) -> Str {
        match self {
            IoKind::NotFound => Str::lit("No such file or directory"),
            IoKind::Denied => Str::lit("Permission denied"),
            IoKind::NotPermitted => Str::lit("Operation not permitted"),
            IoKind::Exists => Str::lit("File exists"),
            IoKind::NotDir => Str::lit("Not a directory"),
            IoKind::IsDir => Str::lit("Is a directory"),
            IoKind::NotEmpty => Str::lit("Directory not empty"),
            IoKind::Invalid => Str::lit("Invalid argument"),
            IoKind::TimedOut => Str::lit("Operation timed out"),
            IoKind::BrokenPipe => Str::lit("Broken pipe"),
            IoKind::UnexpectedEof => Str::lit("Unexpected end of file"),
            IoKind::WouldBlock => (Errno { code: libc::EAGAIN }).message(),
            IoKind::Other(code) => (Errno { code }).message(),
        }
    }
}

// std/sys/host.blood
#[cfg(test)]
impl IoKind {
    /// True when `kind` is an interrupted system call (`IoKind.Other { code: std.os.EINTR }`).
    #[inline]
    pub fn is_interrupted(self) -> bool {
        match self {
            IoKind::Other(code) => code == libc::EINTR,
            _ => false,
        }
    }
}
