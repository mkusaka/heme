//! `std.ReadMap` and `std.SharedReadMap`: files that are read as memory, or copies of bytes that
//! layers without real files hand out in their place.
use crate::raw::last_errno;
use crate::{Bytes, Errno, Fd};
use libc::{EBADF, EINVAL};
use std::mem::ManuallyDrop;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};

/// Pages of a file. Nothing else unmaps them.
#[derive(Debug)]
struct Pages {
    at: NonNull<u8>,
    len: usize,
}
// SAFETY: the pages belong to the process, not to a thread, and are only read.
unsafe impl Send for Pages {}
// SAFETY: as above.
unsafe impl Sync for Pages {}

impl Pages {
    /// Maps `len` bytes from `from`. The mapping outlives `fd`.
    fn new(fd: Fd, from: u64, len: u64, flags: i32) -> Result<Option<Pages>, Errno> {
        if fd.raw < 0 {
            return Err(Errno { code: EBADF });
        }
        let Ok(offset) = libc::off_t::try_from(from) else {
            return Err(Errno { code: EINVAL });
        };
        if len == 0 {
            return Ok(None);
        }
        let Ok(size) = isize::try_from(len) else {
            return Err(Errno { code: EINVAL });
        };
        if size as i64 > i64::MAX - offset {
            return Err(Errno { code: EINVAL });
        }
        let size = size as usize;
        // SAFETY: the system picks the place, so no memory in use is replaced.
        let at = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                size,
                libc::PROT_READ,
                flags,
                fd.raw,
                offset,
            )
        };
        if at == libc::MAP_FAILED {
            return Err(last_errno());
        }
        let at = NonNull::new(at.cast()).ok_or(Errno { code: EINVAL })?;
        Ok(Some(Pages { at, len: size }))
    }
    fn unmap(&self) -> Result<(), Errno> {
        // SAFETY: the range came from `mmap`, and the only owner calls this once.
        if unsafe { libc::munmap(self.at.as_ptr().cast(), self.len) } != 0 {
            return Err(last_errno());
        }
        Ok(())
    }
    fn close(self) -> Result<(), Errno> {
        ManuallyDrop::new(self).unmap()
    }
}
impl Drop for Pages {
    fn drop(&mut self) {
        let _ = self.unmap();
    }
}

#[derive(Debug)]
enum Source {
    Pages(Pages),
    Copy(Bytes),
}
impl Source {
    fn new(fd: Fd, len: u64, flags: i32) -> Result<Source, Errno> {
        Ok(match Pages::new(fd, 0, len, flags)? {
            Some(pages) => Source::Pages(pages),
            None => Source::Copy(Bytes::new()),
        })
    }
    fn len(&self) -> u64 {
        match self {
            Source::Pages(p) => p.len as u64,
            Source::Copy(b) => b.len() as u64,
        }
    }
    fn close(self) -> Result<(), Errno> {
        match self {
            Source::Pages(p) => p.close(),
            Source::Copy(_) => Ok(()),
        }
    }
}

/// How the pages of a map will be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MmapAdvice {
    Normal,
    Random,
    Sequential,
    WillNeed,
    DontNeed,
}

/// A private view of a file. As in Blood, the file must not become shorter while it is mapped, and
/// a change that someone else makes to it may or may not show.
#[derive(Debug)]
pub struct ReadMap(Source);

impl ReadMap {
    pub fn empty() -> ReadMap {
        ReadMap(Source::Copy(Bytes::new()))
    }
    pub fn from_bytes(mem: Bytes) -> ReadMap {
        ReadMap(Source::Copy(mem))
    }
    pub fn from_vec(bytes: &[u8]) -> ReadMap {
        ReadMap::from_bytes(bytes.to_vec())
    }
    pub fn map(fd: Fd, len: u64) -> Result<ReadMap, Errno> {
        Source::new(fd, len, libc::MAP_PRIVATE).map(ReadMap)
    }
    #[inline]
    pub fn len(&self) -> u64 {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    #[inline]
    pub fn view_of(&self) -> &[u8] {
        match &self.0 {
            // SAFETY: the pages are mapped for as long as `self` lives, and readable for `len`
            // bytes. The caller keeps the file from changing, as in Blood.
            Source::Pages(p) => unsafe { std::slice::from_raw_parts(p.at.as_ptr(), p.len) },
            Source::Copy(b) => b,
        }
    }
    #[inline]
    pub fn byte(&self, at: u64) -> Option<u8> {
        self.view_of().get(usize::try_from(at).ok()?).copied()
    }
    /// The bytes from `off` on, if all `len` of them are inside.
    fn range(&self, off: u64, len: u64) -> Option<&[u8]> {
        let end = off.checked_add(len)?;
        self.view_of()
            .get(usize::try_from(off).ok()?..usize::try_from(end).ok()?)
    }
    /// Copies `len` bytes to the front of `buf` and answers how many: all, or 0 if they do not fit.
    pub fn read_slice(&self, off: u64, len: u64, buf: &mut [u8]) -> u64 {
        match self.range(off, len) {
            Some(from) if len <= buf.len() as u64 => {
                buf[..from.len()].copy_from_slice(from);
                len
            }
            _ => 0,
        }
    }
    /// Fills `buf`, or answers `false` if the map ends before.
    pub fn read_into(&self, off: u64, buf: &mut [u8]) -> bool {
        let from = self.range(off, buf.len() as u64);
        from.map(|from| buf.copy_from_slice(from)).is_some()
    }
    /// The number of 1 to 8 bytes at `off`, the lowest first, or 0 outside. One load of a whole
    /// word where eight bytes are there, as in Blood.
    #[inline]
    pub fn read_le(&self, off: u64, width: u64) -> u64 {
        if !(1..=8).contains(&width) {
            return 0;
        }
        if let Some(word) = self.range(off, 8).and_then(|b| b.first_chunk()) {
            return u64::from_le_bytes(*word) & (u64::MAX >> (64 - width * 8));
        }
        let from = self.range(off, width).unwrap_or_default();
        from.iter().rev().fold(0, |x, b| x << 8 | u64::from(*b))
    }
    /// Tells the system how the pages will be read. It is asked up to 8 times while it answers
    /// `EAGAIN`, and never about bytes that are not mapped.
    pub fn advise(&self, advice: MmapAdvice) -> Result<(), Errno> {
        let Source::Pages(p) = &self.0 else {
            return Ok(());
        };
        let advice = match advice {
            MmapAdvice::Normal => libc::MADV_NORMAL,
            MmapAdvice::Random => libc::MADV_RANDOM,
            MmapAdvice::Sequential => libc::MADV_SEQUENTIAL,
            MmapAdvice::WillNeed => libc::MADV_WILLNEED,
            MmapAdvice::DontNeed => libc::MADV_DONTNEED,
        };
        let mut attempt = 1;
        loop {
            // SAFETY: the pages are a read-only mapping of a file that `self` owns, so none of
            // these hints can lose a change: dropped pages are read again.
            if unsafe { libc::madvise(p.at.as_ptr().cast(), p.len, advice) } == 0 {
                return Ok(());
            }
            let e = last_errno();
            if e.code != libc::EAGAIN || attempt == 8 {
                return Err(e);
            }
            attempt += 1;
        }
    }
    pub fn close(self) -> Result<(), Errno> {
        self.0.close()
    }
}

/// A shared view of a file that others may write to at any time, so that every read is atomic.
#[derive(Debug)]
pub struct SharedReadMap(Source);

/// The range of `n` items at `offset`, if all of them are inside `len`.
fn fits(len: u64, offset: u64, n: u64) -> bool {
    offset <= len && n <= len - offset
}

impl SharedReadMap {
    pub fn empty() -> SharedReadMap {
        SharedReadMap(Source::Copy(Bytes::new()))
    }
    pub fn from_bytes(bytes: &[u8]) -> SharedReadMap {
        SharedReadMap(Source::Copy(bytes.to_vec()))
    }
    pub fn map(fd: Fd, len: u64) -> Result<SharedReadMap, Errno> {
        Source::new(fd, len, libc::MAP_SHARED).map(SharedReadMap)
    }
    /// Whether later writes to the file show.
    #[inline]
    pub fn is_live(&self) -> bool {
        matches!(self.0, Source::Pages(_))
    }
    #[inline]
    pub fn len(&self) -> u64 {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// The four bytes at `offset`, or 0 outside. They may come from different writes when `offset`
    /// is not aligned.
    #[inline]
    pub fn load_u32_le(&self, offset: u64) -> u32 {
        if !fits(self.len(), offset, 4) {
            return 0;
        }
        if let Source::Pages(p) = &self.0 {
            // SAFETY: `fits` keeps the four bytes inside the mapping.
            let at = unsafe { p.at.as_ptr().add(offset as usize) };
            if at.addr() & 3 == 0 {
                // SAFETY: mapped for as long as `self` lives, aligned, and only read atomically.
                let word = unsafe { AtomicU32::from_ptr(at.cast()) }.load(Ordering::Acquire);
                return u32::from_le(word);
            }
        }
        let mut b = [0; 4];
        self.bytes(offset as usize, &mut b);
        u32::from_le_bytes(b)
    }
    /// As [`SharedReadMap::load_u32_le`] for eight bytes.
    #[inline]
    pub fn load_u64_le(&self, offset: u64) -> u64 {
        if !fits(self.len(), offset, 8) {
            return 0;
        }
        if let Source::Pages(p) = &self.0 {
            // SAFETY: `fits` keeps the eight bytes inside the mapping.
            let at = unsafe { p.at.as_ptr().add(offset as usize) };
            if at.addr() & 7 == 0 {
                // SAFETY: mapped for as long as `self` lives, aligned, and only read atomically.
                let word = unsafe { AtomicU64::from_ptr(at.cast()) }.load(Ordering::Acquire);
                return u64::from_le(word);
            }
        }
        let mut b = [0; 8];
        self.bytes(offset as usize, &mut b);
        u64::from_le_bytes(b)
    }
    /// Copies the bytes at `offset` over all of `dst` and answers how many. If they are not all
    /// inside, that is 0, and `dst` stays as it was.
    pub fn copy_out(&self, offset: u64, dst: &mut [u8]) -> u64 {
        let n = dst.len();
        if !fits(self.len(), offset, n as u64) {
            return 0;
        }
        let mut at = offset as usize;
        let mut rest = dst;
        if let Source::Pages(p) = &self.0 {
            let head = (p.at.as_ptr().addr() + at).wrapping_neg() & 7;
            let (first, tail) = rest.split_at_mut(head.min(n));
            self.bytes(at, first);
            at += first.len();
            let (words, last) = tail.as_chunks_mut::<8>();
            for word in words {
                *word = self.load_u64_le(at as u64).to_le_bytes();
                at += 8;
            }
            rest = last;
        }
        self.bytes(at, rest);
        n as u64
    }
    /// Copies byte by byte. The caller has checked the range.
    fn bytes(&self, at: usize, dst: &mut [u8]) {
        match &self.0 {
            Source::Copy(b) => dst.copy_from_slice(&b[at..at + dst.len()]),
            Source::Pages(p) => {
                assert!(at + dst.len() <= p.len);
                for (i, d) in dst.iter_mut().enumerate() {
                    // SAFETY: inside the mapping by the check above, and only read atomically.
                    *d = unsafe { AtomicU8::from_ptr(p.at.as_ptr().add(at + i)) }
                        .load(Ordering::Acquire);
                }
            }
        }
    }
    pub fn close(self) -> Result<(), Errno> {
        self.0.close()
    }
}

/// `std.rt.read_map_raw`: maps the first `len` bytes of `fd` for reading. An address and a length
/// go out, because Blood builds the map in a second step.
pub(crate) fn read_map_raw(fd: i32, len: u64) -> Result<(u64, u64), Errno> {
    raw_parts(fd, 0, len, libc::MAP_PRIVATE)
}
/// The same for bytes from `from` on, which has to be a multiple of the size of a page.
#[cfg(test)]
pub(crate) fn read_map_raw_at(fd: i32, from: u64, len: u64) -> Result<(u64, u64), Errno> {
    raw_parts(fd, from, len, libc::MAP_PRIVATE)
}
/// `std.rt.read_map_shared_raw`, for a view that shows later changes.
pub(crate) fn read_map_shared_raw(fd: i32, len: u64) -> Result<u64, Errno> {
    Ok(raw_parts(fd, 0, len, libc::MAP_SHARED)?.0)
}
fn raw_parts(fd: i32, from: u64, len: u64, flags: i32) -> Result<(u64, u64), Errno> {
    let Some(pages) = Pages::new(Fd { raw: fd }, from, len, flags)? else {
        return Ok((0, 0));
    };
    let pages = ManuallyDrop::new(pages);
    Ok((pages.at.as_ptr().expose_provenance() as u64, len))
}
/// The map of what [`read_map_raw`] answered.
pub(crate) fn read_map_from_raw(addr: u64, len: u64) -> ReadMap {
    ReadMap(source(addr, len))
}
/// The map of what [`read_map_shared_raw`] answered.
pub(crate) fn shared_map_from_raw(addr: u64, len: u64) -> SharedReadMap {
    SharedReadMap(source(addr, len))
}
fn source(addr: u64, len: u64) -> Source {
    let at = std::ptr::with_exposed_provenance_mut(addr as usize);
    match NonNull::new(at) {
        Some(at) => Source::Pages(Pages {
            at,
            len: len as usize,
        }),
        None => Source::Copy(Bytes::new()),
    }
}
