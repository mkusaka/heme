//! The system calls that `pkg/walk` declares itself (`extern service`), by hand.
/// `DarwinBulkSys`.
pub(crate) mod darwin_bulk_sys {
    use crate::{DarwinAttrList, Errno};

    /// One system call for a whole directory: the number of records in `buf`, 0 at its end.
    #[cfg(target_os = "macos")]
    pub(crate) fn getattrlistbulk(
        dirfd: i32,
        attr_list: &mut DarwinAttrList,
        buf: &mut [u8],
        options: u64,
    ) -> Result<i32, Errno> {
        const { assert!(size_of::<DarwinAttrList>() == size_of::<libc::attrlist>()) };
        const { assert!(align_of::<DarwinAttrList>() == align_of::<libc::attrlist>()) };
        // SAFETY: `attr_list` has the layout of an `attrlist`, and `buf` is writable for its whole length.
        let got = unsafe {
            libc::getattrlistbulk(
                dirfd,
                std::ptr::from_mut(attr_list).cast(),
                buf.as_mut_ptr().cast(),
                buf.len(),
                options,
            )
        };
        if got == -1 {
            let e = std::io::Error::last_os_error();
            return Err(Errno {
                code: e.raw_os_error().unwrap_or(libc::EIO),
            });
        }
        Ok(got)
    }
    #[cfg(not(target_os = "macos"))]
    pub(crate) fn getattrlistbulk(
        _: i32,
        _: &mut DarwinAttrList,
        _: &mut [u8],
        _: u64,
    ) -> Result<i32, Errno> {
        Err(Errno { code: libc::ENOSYS })
    }
}
