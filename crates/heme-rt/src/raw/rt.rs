//! `std.rt`: the clocks of `RtSys`.
use crate::Timespec;

pub mod rt_sys {
    use super::*;

    #[allow(
        clippy::unnecessary_cast,
        reason = "the types of the C library differ between systems"
    )]
    pub fn clock_gettime(clock: i32, ts: &mut Timespec) -> i32 {
        let mut got = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: `got` is writable for the length of the call.
        let answer = unsafe { libc::clock_gettime(clock as libc::clockid_t, &mut got) };
        ts.sec = got.tv_sec as i64;
        ts.nsec = got.tv_nsec as i64;
        answer
    }
    /// 0 when it fails, and on a system that lacks it.
    #[allow(
        clippy::needless_return,
        reason = "another block follows on other systems"
    )]
    pub fn clock_gettime_nsec_np(clock: i32) -> u64 {
        #[cfg(target_os = "macos")]
        {
            // The crate `libc` does not declare it.
            unsafe extern "C" {
                fn clock_gettime_nsec_np(clock: libc::clockid_t) -> u64;
            }
            // SAFETY: the call takes an integer. A clock that does not exist answers 0.
            return unsafe { clock_gettime_nsec_np(clock as libc::clockid_t) };
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = clock;
            0
        }
    }
}
