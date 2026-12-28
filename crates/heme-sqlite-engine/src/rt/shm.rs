//! Shared mappings of a `-shm` file (`std.SharedReadMap`, `std.SharedReadWriteMap`).
use heme_rt::{Fd, IoError, IoKind};
pub use heme_rt::{SharedReadMap, SharedReadWriteMap, SharedRwHandle, SharedRwPin, close_map};

/// `std.sys.Fs.mmap_shm_ro_fd`.
pub fn map_shm_ro(fd: Fd) -> Result<SharedReadMap, IoError> {
    heme_rt::sys::fs::mmap_shm_ro_fd(fd)
}

/// `std.sys.mmap_shm_rw_fd`: only a file of the system can be mapped for writing.
pub fn map_shm_rw(fd: Fd) -> Result<SharedReadWriteMap, IoError> {
    if !heme_rt::host::fs_is_system() {
        return Err(super::fs::io_error(IoKind::Other(libc::ENOSYS), ""));
    }
    SharedReadWriteMap::map(fd)
}
