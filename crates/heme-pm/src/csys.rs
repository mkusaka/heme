//! The functions of macOS that `procs/darwin.rs` calls. Written by hand: Blood names the C symbols in an `extern service`.
#![allow(clippy::too_many_arguments)]
use crate::*;

#[cfg(target_os = "macos")]
mod c {
    use super::*;

    fn done(r: i32) -> Result<i32, Errno> {
        if r < 0 {
            Err(Errno {
                code: std::io::Error::last_os_error().raw_os_error().unwrap_or(0),
            })
        } else {
            Ok(r)
        }
    }
    fn sysctl(
        mib: &mut [i32],
        out: &mut [u8],
        len: &mut u64,
        newp: u64,
        newlen: u64,
    ) -> Result<i32, Errno> {
        assert!(*len <= out.len() as u64 && newp == 0);
        // SAFETY: `mib` has as many places as it says, and `out` has room for `len` bytes. Nothing is set, as `newp` is null.
        done(unsafe {
            libc::sysctl(
                mib.as_mut_ptr(),
                mib.len() as u32,
                out.as_mut_ptr().cast(),
                std::ptr::from_mut(len).cast(),
                std::ptr::null_mut(),
                newlen as usize,
            )
        })
    }
    pub fn list_pids(pids: &mut [i32], bytes: i32) -> i32 {
        assert!(bytes >= 0 && bytes as usize <= size_of_val(pids));
        // SAFETY: `pids` has room for `bytes` bytes, and any bits are an `i32`.
        unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), bytes) }
    }
    pub fn proc_pidinfo(pid: i32, flavor: i32, arg: u64, buf: &mut [u8]) -> i32 {
        let n = buf.len() as i32;
        // SAFETY: `buf` has room for `n` bytes.
        unsafe { libc::proc_pidinfo(pid, flavor, arg, buf.as_mut_ptr().cast(), n) }
    }
    pub fn proc_pidpath(pid: i32, buf: &mut [u8], bufsize: u32) -> i32 {
        assert!(bufsize as usize <= buf.len());
        // SAFETY: `buf` has room for `bufsize` bytes.
        unsafe { libc::proc_pidpath(pid, buf.as_mut_ptr().cast(), bufsize) }
    }
    pub fn proc_pidfdinfo(pid: i32, fd: i32, flavor: i32, buf: &mut [u8], bufsize: i32) -> i32 {
        assert!(bufsize >= 0 && bufsize as usize <= buf.len());
        // SAFETY: `buf` has room for `bufsize` bytes.
        unsafe { libc::proc_pidfdinfo(pid, fd, flavor, buf.as_mut_ptr().cast(), bufsize) }
    }
    pub fn sysctl_kinfo(
        mib: &mut [i32],
        out: &mut DarwinKinfoBuf,
        len: &mut u64,
        newp: u64,
        newlen: u64,
    ) -> Result<i32, Errno> {
        sysctl(mib, &mut out.b, len, newp, newlen)
    }
    pub fn sysctl_args(
        mib: &mut [i32],
        out: &mut DarwinArgsBuf,
        len: &mut u64,
        newp: u64,
        newlen: u64,
    ) -> Result<i32, Errno> {
        sysctl(mib, &mut out.b, len, newp, newlen)
    }
    pub fn sysctl_small(
        mib: &mut [i32],
        out: &mut DarwinSmallBuf,
        len: &mut u64,
        newp: u64,
        newlen: u64,
    ) -> Result<i32, Errno> {
        sysctl(mib, &mut out.b, len, newp, newlen)
    }
    pub fn mach_timebase_info(info: &mut DarwinTimebase) -> i32 {
        // `libc` wants a crate of its own for this call. It is one call, and libSystem has it.
        #[allow(deprecated)]
        // SAFETY: `DarwinTimebase` is a `mach_timebase_info_data_t`: two `u32`.
        unsafe {
            libc::mach_timebase_info(std::ptr::from_mut(info).cast())
        }
    }
}

/// Other systems never call these: every caller asks for the system first.
#[cfg(not(target_os = "macos"))]
mod c {
    use super::*;

    const NONE: Result<i32, Errno> = Err(Errno { code: libc::ENOSYS });
    pub fn list_pids(_: &mut [i32], _: i32) -> i32 {
        -1
    }
    pub fn proc_pidinfo(_: i32, _: i32, _: u64, _: &mut [u8]) -> i32 {
        -1
    }
    pub fn proc_pidpath(_: i32, _: &mut [u8], _: u32) -> i32 {
        -1
    }
    pub fn proc_pidfdinfo(_: i32, _: i32, _: i32, _: &mut [u8], _: i32) -> i32 {
        -1
    }
    pub fn sysctl_kinfo(
        _: &mut [i32],
        _: &mut DarwinKinfoBuf,
        _: &mut u64,
        _: u64,
        _: u64,
    ) -> Result<i32, Errno> {
        NONE
    }
    pub fn sysctl_args(
        _: &mut [i32],
        _: &mut DarwinArgsBuf,
        _: &mut u64,
        _: u64,
        _: u64,
    ) -> Result<i32, Errno> {
        NONE
    }
    pub fn sysctl_small(
        _: &mut [i32],
        _: &mut DarwinSmallBuf,
        _: &mut u64,
        _: u64,
        _: u64,
    ) -> Result<i32, Errno> {
        NONE
    }
    pub fn mach_timebase_info(_: &mut DarwinTimebase) -> i32 {
        -1
    }
}
pub(crate) use c::*;
