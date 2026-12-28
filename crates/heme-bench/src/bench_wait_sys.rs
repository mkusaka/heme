//! The functions of the C library that `BenchWaitSys` of `exec_win.blood` declares for Linux, by hand.
//! Those it declares for Windows are not needed: the branches that call them are not translated.
//!
//! A function has the name, the arguments and the answer of its declaration. Other systems answer as if
//! the call had failed. Blood only gets here on Linux.
use crate::LinuxCpuSet;
use crate::rt::{CStr, Errno};

#[cfg(target_os = "linux")]
mod sys {
    use super::*;
    use std::ptr::{with_exposed_provenance, with_exposed_provenance_mut};

    pub fn linux_fork() -> i32 {
        // SAFETY: the child only makes system calls until it is another program or ends.
        unsafe { libc::fork() }
    }
    pub fn linux_dup2(from: i32, to: i32) -> i32 {
        // SAFETY: the call takes integers.
        unsafe { libc::dup2(from, to) }
    }
    pub fn linux_chdir(path: CStr) -> i32 {
        let CStr::Raw(at) = path;
        // SAFETY: a `CStr` of Blood is the address of a C string that is still there.
        unsafe { libc::chdir(with_exposed_provenance(at as usize)) }
    }
    pub fn linux_getpid() -> i32 {
        // SAFETY: the call takes nothing.
        unsafe { libc::getpid() }
    }
    pub fn linux_execvpe(path: CStr, argv: &[u64], envp: &[u64]) -> i32 {
        let CStr::Raw(at) = path;
        assert!(argv.last() == Some(&0) && envp.last() == Some(&0));
        // SAFETY: `path` is a C string, and both lists are addresses of C strings with a null at the end.
        unsafe {
            libc::execvpe(
                with_exposed_provenance(at as usize),
                argv.as_ptr().cast(),
                envp.as_ptr().cast(),
            )
        }
    }
    pub fn linux_ptrace(req: i32, pid: i32, addr: u64, data: u64) -> i64 {
        let at = |a: u64| with_exposed_provenance_mut::<libc::c_void>(a as usize);
        // SAFETY: the requests in use take numbers, not addresses, in the last two arguments.
        unsafe { libc::ptrace(req as _, pid, at(addr), at(data)) as i64 }
    }
    pub fn linux_sched_affinity_sys(
        nr: i64,
        pid: i64,
        bytes: u64,
        mask: &mut LinuxCpuSet,
    ) -> Result<i64, Errno> {
        assert!(bytes as usize <= size_of::<LinuxCpuSet>());
        // SAFETY: `nr` is the number of `sched_getaffinity` or `sched_setaffinity`, and `mask` has `bytes` bytes.
        let got =
            unsafe { libc::syscall(nr as libc::c_long, pid, bytes, std::ptr::from_mut(mask)) };
        if got == -1 {
            let code = std::io::Error::last_os_error().raw_os_error();
            return Err(Errno {
                code: code.unwrap_or(libc::EIO),
            });
        }
        Ok(got as i64)
    }
}

#[cfg(not(target_os = "linux"))]
mod sys {
    use super::*;

    pub fn linux_fork() -> i32 {
        -1
    }
    pub fn linux_dup2(_: i32, _: i32) -> i32 {
        -1
    }
    pub fn linux_chdir(_: CStr) -> i32 {
        -1
    }
    pub fn linux_getpid() -> i32 {
        -1
    }
    pub fn linux_execvpe(_: CStr, _: &[u64], _: &[u64]) -> i32 {
        -1
    }
    pub fn linux_ptrace(_: i32, _: i32, _: u64, _: u64) -> i64 {
        -1
    }
    pub fn linux_sched_affinity_sys(
        _: i64,
        _: i64,
        _: u64,
        _: &mut LinuxCpuSet,
    ) -> Result<i64, Errno> {
        Err(Errno { code: libc::ENOSYS })
    }
}
pub use sys::*;
