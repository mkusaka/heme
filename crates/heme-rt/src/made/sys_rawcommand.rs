//! Translated from `std.sys.RawCommand`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys.blood
impl RawCommand {
    /// Sets `cmd`'s own working directory: the process-wide one this run was started in is untouched.
    pub fn in_dir(&mut self, cwd: &str) {
        self.cwd = rt::owned(&cwd);
    }
}

// std/sys.blood
impl RawCommand {
    /// A `RawCommand` for `argv` with the current working directory.
    pub fn new(argv: Vec<Bytes>) -> RawCommand {
        RawCommand {
            argv,
            cwd: Str::new(),
            env: None,
            raw_win_args: None,
        }
    }
}
