//! Translated from `std.sys.WaitSigInfo`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/process.blood
impl WaitSigInfo {
    /// Returns a zero-initialized [[std.sys.WaitSigInfo]] ready for [[std.sys.ProcSys.waitid]].
    /// POSIX requires zeroing `si_pid` before a `WNOHANG` call because kernels may return `0`
    /// without clearing the buffer when no waitable child changed state.
    pub fn zero() -> WaitSigInfo {
        WaitSigInfo {
            signo: 0,
            errno_val: 0,
            code: 0,
            word3: 0,
            word4: 0,
            word5: 0,
            word6: 0,
            word7: 0,
            tail: [0u64; 12],
        }
    }
}
