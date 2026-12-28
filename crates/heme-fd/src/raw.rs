//! The system calls that the tests of `apps/bfd` declare themselves (`extern service`), by hand.
/// `SpecialFileSys`.
pub(crate) mod special_file_sys {
    use crate::rt::{CStr, Errno};

    fn made(r: i32) -> Result<i32, Errno> {
        if r == -1 {
            let e = std::io::Error::last_os_error();
            return Err(Errno {
                code: e.raw_os_error().unwrap_or(libc::EIO),
            });
        }
        Ok(r)
    }
    fn at(path: CStr) -> *const libc::c_char {
        let CStr::Raw(addr) = path;
        std::ptr::with_exposed_provenance(addr as usize)
    }
    pub(crate) fn mkfifo(path: CStr, mode: u32) -> Result<i32, Errno> {
        // SAFETY: a `CStr` is the address of a text with a NUL at its end.
        made(unsafe { libc::mkfifo(at(path), mode as libc::mode_t) })
    }
    pub(crate) fn mknod(path: CStr, mode: u32, dev: u64) -> Result<i32, Errno> {
        // SAFETY: as above.
        made(unsafe { libc::mknod(at(path), mode as libc::mode_t, dev as libc::dev_t) })
    }
}
