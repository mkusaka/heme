//! Translated from `std.perf`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/perf.blood
/// Current resident set size of this process in bytes, or `None` if the host cannot report it.
/// Reads `/proc/self/statm` with zero heap allocations on Linux, `proc_pid_rusage`
/// (`RUSAGE_INFO_V4.ri_resident_size`) on macOS, and `K32GetProcessMemoryInfo` (`WorkingSetSize`)
/// on Windows.
#[cfg(test)]
pub fn rss_bytes() -> Option<u64> {
    if cfg!(target_os = "linux") {
        let mut buf: StatmBuf = StatmBuf { bytes: [0u8; 128] };
        let n: i64 = rt::perf::read_proc_small("/proc/self/statm", &mut buf);
        if n <= 0 {
            return None;
        }
        let pages: u64 = match rt::perf::parse_statm_resident(buf.bytes, n as u64) {
            Some(value) => value,
            None => return None,
        };
        let pg: i32 = rt::raw::sys::perf_sys::getpagesize();
        if pg <= 0 || pages == 0 {
            return None;
        }
        rt::perf::mul_checked_u64(pages, pg as u64)
    } else if cfg!(target_os = "macos") {
        match rt::perf::darwin_read_rusage_info() {
            Some(value) => {
                let res: u64 = value.words[rt::perf::RI_RESIDENT_SIZE_WORD as usize];
                if res > 0 { Some(res) } else { None }
            }
            None => None,
        }
    } else {
        None
    }
}

// std/perf.blood
#[cfg(test)]
pub const RI_RESIDENT_SIZE_WORD: u64 = 8;

// std/perf.blood
#[cfg(test)]
pub(crate) fn darwin_read_rusage_info() -> Option<CRusageInfoV4> {
    rt::perf::darwin_read_rusage_with_fp(rt::perf::darwin_rusage_fp())
}

// std/perf.blood
#[cfg(test)]
pub(crate) fn mul_checked_u64(a: u64, b: u64) -> Option<u64> {
    if a == 0 || b == 0 {
        Some(0)
    } else if a > rt::perf::U64_MAX / b {
        None
    } else {
        Some(a * b)
    }
}

// std/perf.blood
/// Parses the second whitespace-separated field (`resident` pages) of Linux `/proc/self/statm`.
#[cfg(test)]
pub(crate) fn parse_statm_resident(bytes: [u8; 128], len: u64) -> Option<u64> {
    let limit: u64 = if len > 128 { 128 } else { len };
    let mut at: u64 = 0;
    while at < limit && rt::perf::is_ascii_ws(bytes[at as usize]) {
        at = at + 1;
    }
    let _size: u64 = match rt::perf::parse_statm_uint(bytes, limit, &mut at) {
        Some(value) => value,
        None => return None,
    };
    let ws_start: u64 = at;
    while at < limit && rt::perf::is_ascii_ws(bytes[at as usize]) {
        at = at + 1;
    }
    if at == ws_start {
        return None;
    }
    rt::perf::parse_statm_uint(bytes, limit, &mut at)
}

// std/perf.blood
#[cfg(test)]
pub(crate) fn read_proc_small(path: &str, buf: &mut StatmBuf) -> i64 {
    if !cfg!(target_os = "linux") {
        return -1;
    }
    let fd: i32 = rt::perf::retry_eintr_8(&-1i32, || {
        rt::raw::sys::perf_sys::open_path(path, rt::os::O_RDONLY | rt::os::O_CLOEXEC, 0)
    });
    if fd < 0 {
        return -1;
    }
    let n: i64 =
        rt::perf::retry_eintr_8(&-1i64, || rt::raw::sys::perf_sys::read_statm(fd, buf, 128));
    rt::perf::perf_close_raw(fd);
    n
}

// std/perf.blood
#[cfg(test)]
pub(crate) fn darwin_read_rusage_with_fp(fp: u64) -> Option<CRusageInfoV4> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    if fp == 0 {
        None
    } else {
        let pid: i32 = rt::perf::perf_getpid();
        let mut info: CRusageInfoV4 = CRusageInfoV4 { words: [0u64; 37] };
        let rc: i32 = rt::raw::sys::perf_sys::call_proc_pid_rusage(
            fp,
            pid,
            rt::perf::RUSAGE_INFO_V4,
            &mut info,
        );
        if rc == 0 { Some(info) } else { None }
    }
}

// std/perf.blood
/// Resolves `proc_pid_rusage` via `dlsym(RTLD_DEFAULT, ...)` on Darwin so non-Darwin links carry
/// zero undefined Darwin symbols.
#[cfg(test)]
pub(crate) fn darwin_rusage_fp() -> u64 {
    if !cfg!(target_os = "macos") {
        0
    } else {
        rt::raw::sys::perf_sys::dlsym(rt::perf::DARWIN_RTLD_DEFAULT, "proc_pid_rusage")
    }
}

// std/perf.blood
#[cfg(test)]
pub const U64_MAX: u64 = 18446744073709551615;

// std/perf.blood
#[cfg(test)]
pub(crate) fn is_ascii_ws(b: u8) -> bool {
    b == b' ' || b == b'\t' || b == b'\n' || b == b'\r'
}

// std/perf.blood
/// Parses an unsigned decimal integer starting at `at`, advancing `at` past its digits.
/// Rejects empty runs, non-whitespace trailing junk, and `u64` overflow.
#[cfg(test)]
pub(crate) fn parse_statm_uint(bytes: [u8; 128], len: u64, at: &mut u64) -> Option<u64> {
    let mut i: u64 = *at;
    let mut val: u64 = 0;
    let mut digits: u64 = 0;
    while i < len {
        let b: u8 = bytes[i as usize];
        if b >= b'0' && b <= b'9' {
            let d: u64 = (b - 48) as u64;
            if val > (rt::perf::U64_MAX - d) / 10 {
                return None;
            }
            val = val * 10 + d;
            digits = digits + 1;
            i = i + 1;
        } else if rt::perf::is_ascii_ws(b) {
            break;
        } else {
            return None;
        }
    }
    if digits == 0 {
        None
    } else {
        *at = i;
        Some(val)
    }
}

// std/perf.blood
#[cfg(test)]
pub(crate) fn perf_close_raw(fd: i32) {
    if !cfg!(target_os = "linux") {
        return;
    }
    if fd >= 0 {
        {
            let _ = rt::raw::sys::perf_sys::close_fd(fd);
        }
    }
}

// std/perf.blood
/// Runs `op`, retrying up to 8 times on `EINTR` (9 attempts total); returns `on_err` on exhaustion or any other `Errno`.
#[inline]
#[cfg(test)]
pub(crate) fn retry_eintr_8<T: Copy>(on_err: &T, mut op: impl FnMut() -> Result<T, Errno>) -> T {
    {
        let mut tries: u64 = 0;
        loop {
            match op() {
                Ok(value) => break value,
                Err(err) => {
                    if err.code == libc::EINTR && tries < 8 {
                        {
                            tries = tries + 1;
                            continue;
                        };
                    } else {
                        break on_err.clone();
                    }
                }
            }
        }
    }
}

// std/perf.blood
/// Darwin `proc_pid_rusage(2)` constants (`<sys/resource.h>` / `<libproc.h>`).
/// `sizeof(struct rusage_info_v4) == 296` (37 `u64` words).
#[cfg(test)]
pub const RUSAGE_INFO_V4: i32 = 4;

// std/perf.blood
/// Current OS process identifier (`GetCurrentProcessId` on Windows, `getpid` on POSIX, `0` on WASM).
#[cfg(test)]
pub(crate) fn perf_getpid() -> i32 {
    rt::os::current_pid() as i32
}

// std/perf.blood
/// Darwin `RTLD_DEFAULT` (`(void *)-2`).
#[cfg(test)]
pub const DARWIN_RTLD_DEFAULT: u64 = 0xffff_ffff_ffff_fffe;
