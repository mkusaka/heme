//! Translated from `std.sys.NativeFileFd`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/fs.blood
impl NativeFileFd {
    /// File-private constructor behind [[std.sys.SystemFs.native_fd]]; seals witness construction to
    /// the descriptor's file owner without exposing a public unwrap.
    pub(crate) fn from_host(file: &Fd) -> NativeFileFd {
        NativeFileFd { inner: *file }
    }
}
