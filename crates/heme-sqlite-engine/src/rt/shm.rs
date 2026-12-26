//! Shared mappings of a `-shm` file (`std.SharedReadMap`, `std.SharedReadWriteMap`).
//!
//! Other processes write these pages, so every access is a bounds-checked
//! atomic. As with SQLite, truncating a mapped file raises `SIGBUS`.

use super::fs::{Fd, FileKind, IoError, io_of, stat_fd};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU16, AtomicU32, AtomicU64, Ordering, fence};
use std::sync::{Arc, Weak};

#[derive(Debug)]
struct Mapping {
    addr: *mut u8,
    len: usize,
    open: AtomicBool,
}

// SAFETY: the mapping belongs to no thread, and every access is atomic.
unsafe impl Send for Mapping {}
// SAFETY: as above; shared references only perform atomic accesses.
unsafe impl Sync for Mapping {}

impl Drop for Mapping {
    fn drop(&mut self) {
        // SAFETY: `addr` and `len` came from one successful `mmap`, and no
        // reference into the mapping outlives this owner.
        unsafe { libc::munmap(self.addr.cast(), self.len.max(1)) };
    }
}

macro_rules! atomics {
    ($($get:ident, $atomic:ty;)*) => {$(
        #[inline(always)]
        fn $get(&self, at: usize) -> &$atomic {
            let n = size_of::<$atomic>();
            assert!(at.is_multiple_of(n) && at <= self.len && n <= self.len - at);
            // SAFETY: the word is inside the live mapping, and aligned because
            // the mapping starts on a page boundary.
            unsafe { <$atomic>::from_ptr(self.addr.add(at).cast()) }
        }
    )*};
}

impl Mapping {
    fn new(fd: Fd, write: bool) -> Result<Self, IoError> {
        // Blood's in-memory file system never answers a live map.
        #[cfg(test)]
        if super::testing::in_memory() || !super::fs::native() {
            return Err(io_of(libc::ENOSYS, ""));
        }
        let st = stat_fd(fd)?;
        let len = usize::try_from(st.len).map_err(|_| io_of(libc::EINVAL, ""))?;
        if st.kind != FileKind::File || len == 0 {
            return Err(io_of(libc::EINVAL, ""));
        }
        let prot = if write {
            libc::PROT_READ | libc::PROT_WRITE
        } else {
            libc::PROT_READ
        };
        // SAFETY: a fresh shared mapping at an address the kernel chooses
        // aliases no Rust object.
        let addr =
            unsafe { libc::mmap(std::ptr::null_mut(), len, prot, libc::MAP_SHARED, fd.0, 0) };
        if addr == libc::MAP_FAILED {
            let code = std::io::Error::last_os_error()
                .raw_os_error()
                .unwrap_or(libc::EIO);
            return Err(io_of(code, ""));
        }
        Ok(Self {
            addr: addr.cast(),
            len,
            open: AtomicBool::new(true),
        })
    }

    atomics! {
        a8, AtomicU8;
        a16, AtomicU16;
        a32, AtomicU32;
        a64, AtomicU64;
    }

    #[inline]
    fn fits(&self, at: u64, n: u64) -> bool {
        at <= self.len as u64 && n <= self.len as u64 - at
    }

    fn load<const N: usize>(&self, at: usize) -> [u8; N] {
        std::array::from_fn(|i| self.a8(at + i).load(Ordering::Acquire))
    }

    #[inline]
    fn load_u32_le(&self, at: u64) -> u32 {
        if !self.fits(at, 4) {
            return 0;
        }
        let at = at as usize;
        if at & 3 == 0 {
            return u32::from_le(self.a32(at).load(Ordering::Acquire));
        }
        u32::from_le_bytes(self.load(at))
    }

    /// Copy `dst.len()` bytes from `at`; zero when they do not all exist.
    fn copy_out(&self, at: u64, dst: &mut [u8]) -> u64 {
        let n = dst.len();
        if !self.fits(at, n as u64) {
            return 0;
        }
        let at = at as usize;
        let mut i = 0;
        while i < n && (at + i) & 7 != 0 {
            dst[i] = self.a8(at + i).load(Ordering::Acquire);
            i += 1;
        }
        while i + 8 <= n {
            let word = self.a64(at + i).load(Ordering::Acquire);
            dst[i..i + 8].copy_from_slice(&word.to_ne_bytes());
            i += 8;
        }
        while i < n {
            dst[i] = self.a8(at + i).load(Ordering::Acquire);
            i += 1;
        }
        n as u64
    }
}

/// A read-only mapping.
#[derive(Debug)]
pub struct SharedReadMap(Mapping);

impl SharedReadMap {
    pub fn map(fd: Fd) -> Result<Self, IoError> {
        #[cfg(test)]
        if let Some(layer) = super::layers::fs_layer() {
            return layer.mmap_shm_ro_fd(fd);
        }
        Mapping::new(fd, false).map(Self)
    }
    /// A private copy of `bytes`, for file systems the kernel cannot map.
    #[cfg(test)]
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let len = bytes.len();
        // SAFETY: a fresh anonymous mapping at an address the kernel chooses.
        let addr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                len.max(1),
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANON,
                -1,
                0,
            )
        };
        assert_ne!(addr, libc::MAP_FAILED);
        // SAFETY: the new mapping holds at least `len` writable bytes.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), addr.cast(), len) };
        Self(Mapping {
            addr: addr.cast(),
            len,
            open: AtomicBool::new(true),
        })
    }
    #[inline]
    pub fn len(&self) -> u64 {
        self.0.len as u64
    }
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.0.len == 0
    }
    #[inline]
    pub fn load_u32_le(&self, at: u64) -> u32 {
        self.0.load_u32_le(at)
    }
    pub fn copy_out(&self, at: u64, dst: &mut [u8]) -> u64 {
        self.0.copy_out(at, dst)
    }
}

/// A writable mapping. Writers reach it through a weak handle, and it is
/// unmapped once the owner is closed and the last pin is gone.
#[derive(Debug, Default)]
pub struct SharedReadWriteMap(Option<Arc<Mapping>>);

impl SharedReadWriteMap {
    pub fn map(fd: Fd) -> Result<Self, IoError> {
        Mapping::new(fd, true).map(|m| Self(Some(Arc::new(m))))
    }
    pub fn empty() -> Self {
        Self(None)
    }
    #[inline]
    pub fn is_live(&self) -> bool {
        self.0.is_some()
    }
    #[inline]
    pub fn len(&self) -> u64 {
        self.0.as_ref().map_or(0, |m| m.len as u64)
    }
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    #[inline]
    pub fn load_u32_le(&self, at: u64) -> u32 {
        self.0.as_ref().map_or(0, |m| m.load_u32_le(at))
    }
    pub fn copy_out(&self, at: u64, dst: &mut [u8]) -> u64 {
        self.0.as_ref().map_or(0, |m| m.copy_out(at, dst))
    }
    pub fn handle(&self) -> SharedRwHandle {
        SharedRwHandle(self.0.as_ref().map_or_else(Weak::new, Arc::downgrade))
    }
}

impl Drop for SharedReadWriteMap {
    fn drop(&mut self) {
        if let Some(m) = &self.0 {
            m.open.store(false, Ordering::Release);
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SharedRwHandle(Weak<Mapping>);

impl SharedRwHandle {
    /// Whether the owner still holds the mapping.
    pub fn is_open(&self) -> bool {
        self.0
            .upgrade()
            .is_some_and(|m| m.open.load(Ordering::Acquire))
    }
    /// Keep the mapping alive for a few accesses; none once its owner closed it.
    pub fn try_pin(&self) -> Option<SharedRwPin> {
        self.0
            .upgrade()
            .filter(|m| m.open.load(Ordering::Acquire))
            .map(SharedRwPin)
    }
}

/// A live mapping. Loads past the end answer zero and stores answer false.
#[derive(Debug)]
pub struct SharedRwPin(Arc<Mapping>);

impl SharedRwPin {
    #[inline]
    pub fn len(&self) -> u64 {
        self.0.len as u64
    }
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.0.len == 0
    }
    #[inline]
    pub fn load_u16_le(&self, at: u64) -> u16 {
        if !self.0.fits(at, 2) {
            return 0;
        }
        let at = at as usize;
        if at & 1 == 0 {
            return u16::from_le(self.0.a16(at).load(Ordering::Acquire));
        }
        u16::from_le_bytes(self.0.load(at))
    }
    #[inline]
    pub fn load_u32_le(&self, at: u64) -> u32 {
        self.0.load_u32_le(at)
    }
    #[inline]
    pub fn load_u64_le(&self, at: u64) -> u64 {
        if !self.0.fits(at, 8) {
            return 0;
        }
        let at = at as usize;
        if at & 7 == 0 {
            return u64::from_le(self.0.a64(at).load(Ordering::Acquire));
        }
        u64::from_le_bytes(self.0.load(at))
    }
    #[inline]
    pub fn store_u16_le(&self, at: u64, v: u16) -> bool {
        if !self.0.fits(at, 2) || at & 1 != 0 {
            return false;
        }
        self.0.a16(at as usize).store(v.to_le(), Ordering::Release);
        true
    }
    #[inline]
    pub fn store_u32_le(&self, at: u64, v: u32) -> bool {
        if !self.0.fits(at, 4) || at & 3 != 0 {
            return false;
        }
        self.0.a32(at as usize).store(v.to_le(), Ordering::Release);
        true
    }
    #[inline]
    pub fn store_u64_le(&self, at: u64, v: u64) -> bool {
        if !self.0.fits(at, 8) || at & 7 != 0 {
            return false;
        }
        self.0.a64(at as usize).store(v.to_le(), Ordering::Release);
        true
    }
    /// Zero `n` bytes with relaxed stores; the caller fences.
    pub fn zero(&self, at: u64, n: u64) -> bool {
        if !self.0.fits(at, n) {
            return false;
        }
        let (at, n) = (at as usize, n as usize);
        let mut i = 0;
        while i < n && (at + i) & 7 != 0 {
            self.0.a8(at + i).store(0, Ordering::Relaxed);
            i += 1;
        }
        while i + 8 <= n {
            self.0.a64(at + i).store(0, Ordering::Relaxed);
            i += 8;
        }
        while i < n {
            self.0.a8(at + i).store(0, Ordering::Relaxed);
            i += 1;
        }
        true
    }
    pub fn copy_out(&self, at: u64, dst: &mut [u8]) -> u64 {
        self.0.copy_out(at, dst)
    }
    #[inline]
    pub fn fence_release(&self) {
        fence(Ordering::Release);
    }
    #[inline]
    pub fn fence_seq_cst(&self) {
        fence(Ordering::SeqCst);
    }
}

/// Give up a mapping. Unmapping a live range cannot fail.
pub fn close_map<T>(map: T) -> Result<(), IoError> {
    drop(map);
    Ok(())
}
