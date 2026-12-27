//! Translated from `std.sys.SpawnOptions`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/process/capture.blood
#[cfg(test)]
impl SpawnOptions {
    /// Default full-duplex options for [[std.sys.spawn_io]]: piped `stdin`, separately captured
    /// `stdout` and `stderr`, the child placed in its own process group (`own_group = true`), and
    /// `SIGPIPE` reset to default in the child (`reset_sigpipe = true`).
    pub fn piped() -> SpawnOptions {
        SpawnOptions {
            stdin: StdinMode::Pipe,
            stdout: Stream::Capture,
            stderr: Stream::Capture,
            own_group: true,
            reset_sigpipe: true,
            detached: false,
        }
    }
}
