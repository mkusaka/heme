//! `std.SharedReadWriteMap`, `std.SharedRwHandle` and `std.SharedRwPin`: a file, such as the `-shm` of SQLite, that several
//! processes read and write as memory.
//!
//! Every access is an atomic one inside of the checked length. Blood counts the pins in a cell; here an `Arc` does. As in Blood, the
//! file must not become shorter while it is mapped.
use crate::raw::last_errno;
use crate::{Errno, Fd, IoError};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU16, AtomicU32, AtomicU64, Ordering, fence};
use std::sync::{Arc, Weak};

/// The pages, which the last owner unmaps.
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
        unsafe { libc::munmap(self.addr.cast(), self.len) };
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
    fn new(fd: Fd) -> Result<Self, Errno> {
        let mut st = std::mem::MaybeUninit::<libc::stat>::uninit();
        // SAFETY: `st` is writable for a `stat`.
        if unsafe { libc::fstat(fd.raw, st.as_mut_ptr()) } != 0 {
            return Err(last_errno());
        }
        // SAFETY: the call has filled it.
        let st = unsafe { st.assume_init() };
        let len = usize::try_from(st.st_size).unwrap_or(0);
        if st.st_mode & libc::S_IFMT != libc::S_IFREG || len == 0 {
            return Err(Errno { code: libc::EINVAL });
        }
        // SAFETY: the system picks the place, so no memory in use is replaced.
        let addr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                len,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                fd.raw,
                0,
            )
        };
        if addr == libc::MAP_FAILED {
            return Err(last_errno());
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

/// A writable mapping. Writers reach it through a weak handle, and it is
/// unmapped once the owner is closed and the last pin is gone.
#[derive(Debug, Default)]
pub struct SharedReadWriteMap(Option<Arc<Mapping>>);

impl SharedReadWriteMap {
    /// Maps all of a regular file that is not empty. The mapping outlives `fd`.
    pub fn map(fd: Fd) -> Result<Self, IoError> {
        match Mapping::new(fd) {
            Ok(m) => Ok(Self(Some(Arc::new(m)))),
            Err(e) => Err(crate::sys::io_of(e.code, "")),
        }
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

/// `close` of a shared map. A pin that is still there keeps the pages until it goes away. `munmap` of a whole mapping has no
/// reason to fail, so that nothing is reported.
pub fn close_map<T>(map: T) -> Result<(), IoError> {
    drop(map);
    Ok(())
}

#[cfg(all(test, not(miri)))]
mod tests {
    use super::*;
    use std::os::fd::AsRawFd;

    fn file(bytes: &[u8]) -> std::fs::File {
        static N: AtomicU64 = AtomicU64::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("heme-shared-{}-{n}", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        let f = std::fs::File::options()
            .read(true)
            .write(true)
            .open(&path)
            .unwrap();
        std::fs::remove_file(&path).unwrap();
        f
    }

    #[test]
    fn what_one_map_stores_the_other_loads() {
        let f = file(&[7; 4096]);
        let fd = Fd { raw: f.as_raw_fd() };
        let (a, b) = (
            SharedReadWriteMap::map(fd).unwrap(),
            SharedReadWriteMap::map(fd).unwrap(),
        );
        let pin = a.handle().try_pin().unwrap();
        assert!(pin.store_u32_le(8, 0x0102_0304) && pin.zero(13, 30) && pin.store_u64_le(4088, 5));
        assert_eq!(
            (b.load_u32_le(8), b.load_u32_le(12), b.load_u32_le(40)),
            (0x0102_0304, 7, 0x0700_0000)
        );
        let mut out = [1; 9];
        assert_eq!(
            (b.copy_out(4087, &mut out), out),
            (9, [7, 5, 0, 0, 0, 0, 0, 0, 0])
        );
    }

    #[test]
    fn accesses_past_the_end_or_across_a_word_do_nothing() {
        let f = file(&[1; 16]);
        let map = SharedReadWriteMap::map(Fd { raw: f.as_raw_fd() }).unwrap();
        let pin = map.handle().try_pin().unwrap();
        assert!(
            !pin.store_u32_le(13, 1)
                && !pin.store_u32_le(16, 1)
                && !pin.store_u32_le(u64::MAX, 1)
                && !pin.store_u32_le(2, 1)
        );
        assert!(!pin.zero(10, 7) && pin.zero(16, 0));
        assert_eq!(
            (pin.load_u32_le(13), pin.load_u64_le(9), pin.load_u16_le(15)),
            (0, 0, 0)
        );
        assert_eq!(
            (pin.load_u32_le(3), pin.copy_out(9, &mut [0; 8])),
            (0x0101_0101, 0)
        );
    }

    #[test]
    fn a_closed_map_gives_no_new_pin_and_keeps_the_pages_of_an_old_one() {
        let f = file(&[9; 64]);
        let map = SharedReadWriteMap::map(Fd { raw: f.as_raw_fd() }).unwrap();
        let handle = map.handle();
        let pin = handle.try_pin().unwrap();
        assert!(handle.is_open());
        close_map(map).unwrap();
        assert!(!handle.is_open() && handle.try_pin().is_none());
        assert_eq!(pin.load_u32_le(0), 0x0909_0909);
        drop(pin);
        assert!(
            handle.try_pin().is_none() && SharedReadWriteMap::empty().handle().try_pin().is_none()
        );
    }

    #[test]
    fn a_file_without_bytes_is_not_mapped() {
        let f = file(&[]);
        let e = SharedReadWriteMap::map(Fd { raw: f.as_raw_fd() }).unwrap_err();
        assert_eq!(e.kind, crate::sys::io_of(libc::EINVAL, "").kind);
    }
}
