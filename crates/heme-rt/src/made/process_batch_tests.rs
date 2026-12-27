//! Translated from `std.process_batch_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/process_batch_tests.blood
#[cfg(test)]
/// `/bin/sh -c script`, stdout and stderr captured.
#[cfg(test)]
pub(crate) fn sh(script: &str) -> Command {
    let mut cmd: Command = rt::sys::command("/bin/sh");
    rt::sys::arg(&mut cmd, "-c");
    rt::sys::arg(&mut cmd, script);
    cmd
}

// std/process_batch_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn probe_lowest_fd() -> Result<i32, Errno> {
    let fd: Fd = rt::os::open("/dev/null", rt::os::O_RDONLY, 0)?;
    let raw: i32 = rt::os::into_raw(fd);
    rt::os::close_quiet(rt::os::from_raw(raw));
    Ok(raw)
}
