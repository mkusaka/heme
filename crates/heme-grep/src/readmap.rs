//! A read-only mapping of a file.
use crate::os::Errno;

/// Bytes of a file that the kernel pages in on demand.
#[derive(Debug)]
pub struct ReadMap {
    at: *const u8,
    len: usize,
}

// SAFETY: the mapping is read-only and lives until the value is dropped.
unsafe impl Send for ReadMap {}
// SAFETY: as above; shared readers never write.
unsafe impl Sync for ReadMap {}

impl ReadMap {
    pub fn empty() -> ReadMap {
        ReadMap {
            at: std::ptr::dangling(),
            len: 0,
        }
    }
    /// Maps the first `len` bytes of the open file `fd`, which the caller has checked to be that
    /// long; see [`crate::os::mmap_ro_fd`].
    pub fn new(fd: i32, len: usize) -> Result<ReadMap, Errno> {
        if len == 0 {
            return Ok(ReadMap::empty());
        }
        // SAFETY: a fresh private read-only mapping chosen by the kernel aliases nothing.
        let at = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                len,
                libc::PROT_READ,
                libc::MAP_PRIVATE,
                fd,
                0,
            )
        };
        if at == libc::MAP_FAILED {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(ReadMap { at: at.cast(), len })
    }
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn view_of(&self) -> &[u8] {
        // SAFETY: `at` points at `len` readable bytes, or is dangling with a length of zero. As in
        // every program that maps files, a file cut short by someone else faults on access.
        unsafe { std::slice::from_raw_parts(self.at, self.len) }
    }
}

impl Drop for ReadMap {
    fn drop(&mut self) {
        if self.len > 0 {
            // SAFETY: this unmaps exactly what `new` mapped, once.
            unsafe { libc::munmap(self.at.cast_mut().cast(), self.len) };
        }
    }
}
