//! Translated from `std.os.Fd`.
pub use crate::made::types::*;
use crate::os::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os/fd.blood
impl Fd {
    /// Repositions `fd`'s file offset (`lseek(2)` with `SEEK_SET`/`SEEK_CUR`/`SEEK_END`) via
    /// `FdAtSys.lseek`, retrying `EINTR`, returning the resulting byte offset.
    pub fn lseek(self, offset: i64, whence: i32) -> Result<u64, Errno> {
        let raw: i32 = self.raw;
        Ok(loop {
            let got: Attempt<i64> = match 'try_2: {
                Ok(Attempt::Done(
                    match rt::raw::os::fd_at_sys::lseek(raw, offset, whence) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    },
                ))
            } {
                Ok(v) => v,
                Err(Errno { code }) => rt::os::interrupted(code),
            };
            if let Some(value) = rt::os::settle(got)? {
                break value as u64;
            } else {
                continue;
            }
        })
    }
}

// std/os/fd.blood
impl Fd {
    /// Borrows `f` as a non-owning [[std.os.BorrowedFd]] without consuming or dismantling `f`.
    pub fn borrow(self) -> BorrowedFd {
        rt::os::wrap_borrowed_fd(self.raw)
    }
}
