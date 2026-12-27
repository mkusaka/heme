//! Translated from `std.tape_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/tape_tests.blood
#[cfg(test)]
/// Write a dirty byte to `/a`, crash the simulated disk, and return its contents.
#[cfg(test)]
pub(crate) fn dirty_crash(t: &mut Tape) -> Result<Vec<u8>, IoError> {
    assert!(!rt::sys::fs::exists("/a")?);
    rt::sys::fs::write("/a", &vec![1])?;
    {
        let fd = rt::sys::fs::open("/a", OpenHow::ReadWrite)?;
        let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
        rt::sys::fs::write_all(fd, &[2])?;
    }
    rt::sim::disk::crash_from(t);
    rt::sys::fs::read("/a")
}
