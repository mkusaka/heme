//! Translated from `std.os.BorrowedFd`.
pub use crate::made::types::*;
use crate::os::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os/fd.blood
impl BorrowedFd {
    /// Stats borrowed descriptor `fd` (`fstat(2)`) via `FdAtSys.fstat` (or Win32 `GetFileInformationByHandle`).
    pub fn fstat(self) -> Result<CStat, Errno> {
        let mut st: CStat = rt::sys::zero_stat();
        let raw: i32 = self.raw;
        loop {
            let got: Attempt<()> = match 'try_2: {
                match rt::raw::os::fd_at_sys::fstat(raw, &mut st) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(Attempt::Done(()))
            } {
                Ok(v) => v,
                Err(Errno { code }) => rt::os::interrupted(code),
            };
            if matches!(rt::os::settle(got)?, Some(..)) {
                break;
            }
        }
        Ok(st)
    }
}

// std/os/fd.blood
impl BorrowedFd {
    /// Reads once from borrowed descriptor `fd` at `offset` into `buf` (at most `std.os.IO_MAX`
    /// bytes) via `FdAtSys.pread`, leaving the file cursor untouched and retrying `EINTR`; `0` is
    /// end of file. Offsets past `i64::MAX` fail `EINVAL`.
    pub fn pread(self, buf: &mut [u8], offset: u64) -> Result<u64, Errno> {
        if offset > rt::sys::MAX_FILE_LEN {
            return Err(Errno { code: libc::EINVAL });
        }
        if buf.is_empty() {
            return Ok(0);
        }
        let raw: i32 = self.raw;
        let off: i64 = offset as i64;
        if (buf.len() as u64) <= rt::os::IO_MAX {
            return rt::pread_fd_once(raw, buf, off);
        }
        rt::pread_fd_once(raw, &mut buf[..rt::os::IO_MAX as usize], off)
    }
}

// std/os/fd.blood
impl BorrowedFd {
    /// Writes once to borrowed descriptor `fd` at `offset` from `buf` (clamped via `std.os.io_end`)
    /// via `FdAtSys.pwrite` (or `win_pwrite` on Windows), leaving the file cursor untouched and
    /// retrying `EINTR`. Fails `EINVAL` for `offset > std.sys.MAX_FILE_LEN` or `O_APPEND` descriptors,
    /// and `EBADF` for read-only descriptors.
    pub fn pwrite(self, buf: &[u8], offset: u64) -> Result<u64, Errno> {
        if offset > rt::sys::MAX_FILE_LEN {
            return Err(Errno { code: libc::EINVAL });
        }
        let raw: i32 = self.raw;
        let fl: i32 = loop {
            let got: Attempt<i32> = match 'try_2: {
                Ok(Attempt::Done(
                    match rt::raw::os::libc::fcntl(raw, rt::os::F_GETFL, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    },
                ))
            } {
                Ok(v) => v,
                Err(Errno { code }) => rt::os::interrupted(code),
            };
            if let Some(value) = rt::os::settle(got)? {
                break value;
            } else {
                continue;
            }
        };
        if (fl & 3) == rt::os::O_RDONLY {
            return Err(Errno { code: libc::EBADF });
        }
        if (fl & rt::os::O_APPEND) != 0 {
            return Err(Errno { code: libc::EINVAL });
        }
        self.pwrite_non_append(buf, offset)
    }
}

// std/os/fd.blood
impl BorrowedFd {
    /// The underlying OS descriptor number while the borrowed owner remains open.
    /// Intended for stdlib-internal syscall wrappers.
    pub fn raw_fd(self) -> i32 {
        self.raw
    }
}

// std/os/fd.blood
impl BorrowedFd {
    /// Reads once from borrowed descriptor `fd` into `buf` (at most `std.os.IO_MAX` bytes) via
    /// `FdAtSys.read`, retrying `EINTR`; `0` is end of file.
    pub fn read(self, buf: &mut [u8]) -> Result<u64, Errno> {
        if buf.is_empty() {
            return Ok(0);
        }
        let raw: i32 = self.raw;
        if (buf.len() as u64) <= rt::os::IO_MAX {
            return rt::read_fd_once(raw, buf);
        }
        rt::read_fd_once(raw, &mut buf[..rt::os::IO_MAX as usize])
    }
}

// std/os/fd.blood
impl BorrowedFd {
    /// Writes once to borrowed descriptor `fd` at `offset` from `buf` (clamped via
    /// `std.os.io_end`) via `FdAtSys.pwrite` (or `win_pwrite` on Windows), leaving the file cursor
    /// untouched and retrying `EINTR`, but **without** probing `fcntl(F_GETFL)`. The caller's sole
    /// precondition is that `fd` does not carry `O_APPEND` on POSIX (where Linux may append instead of
    /// writing at `offset`; Windows `win_pwrite` still rejects `O_APPEND` with `EINVAL`, and a
    /// read-only descriptor still fails `EBADF` from the kernel). Use
    /// [[std.os.BorrowedFd.pwrite]] unless that proof is available. Fails `EINVAL` for
    /// `offset > std.sys.MAX_FILE_LEN`.
    pub fn pwrite_non_append(self, buf: &[u8], offset: u64) -> Result<u64, Errno> {
        if offset > rt::sys::MAX_FILE_LEN {
            return Err(Errno { code: libc::EINVAL });
        }
        let raw: i32 = self.raw;
        let off: i64 = offset as i64;
        if (buf.len() as u64) <= rt::os::IO_MAX {
            return rt::pwrite_fd_once(raw, buf, off);
        }
        let head = &buf[..rt::os::io_end(0, buf.len() as u64) as usize];
        rt::pwrite_fd_once(raw, head, off)
    }
}
