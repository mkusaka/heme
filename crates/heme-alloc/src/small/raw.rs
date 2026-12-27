//! Memory at addresses, and the calls to the system that slabs need.
//!
//! The addresses are of blocks that `System` gave out or of mappings made here. Both expose their
//! provenance, so a number is enough to reach them.
use std::ptr::with_exposed_provenance_mut as at;
use std::sync::atomic::{AtomicUsize, Ordering};

/// # Safety
/// For all of these: `addr` is a multiple of 8 in memory that is mapped. Plain accesses do not race with
/// others.
#[inline(always)]
pub unsafe fn load(addr: usize) -> usize {
    // SAFETY: the caller promises it.
    unsafe { at::<usize>(addr).read() }
}
/// # Safety
/// As for [`load`].
#[inline(always)]
pub unsafe fn store(addr: usize, word: usize) {
    // SAFETY: the caller promises it.
    unsafe { at::<usize>(addr).write(word) }
}
/// # Safety
/// As for [`load`], and all accesses of other threads are atomic.
#[inline(always)]
unsafe fn cell<'a>(addr: usize) -> &'a AtomicUsize {
    // SAFETY: the caller promises it.
    unsafe { AtomicUsize::from_ptr(at(addr)) }
}
/// # Safety
/// As for `cell`.
#[inline(always)]
pub unsafe fn load_atomic(addr: usize) -> usize {
    // SAFETY: the caller promises it.
    unsafe { cell(addr) }.load(Ordering::Acquire)
}
/// # Safety
/// As for `cell`.
#[inline(always)]
pub unsafe fn store_atomic(addr: usize, word: usize) {
    // SAFETY: the caller promises it.
    unsafe { cell(addr) }.store(word, Ordering::Release);
}
/// Adds, and answers what was there. It wraps, so a negative number may be added.
///
/// # Safety
/// As for `cell`.
#[inline]
pub unsafe fn add(addr: usize, n: usize) -> usize {
    // SAFETY: the caller promises it.
    unsafe { cell(addr) }.fetch_add(n, Ordering::AcqRel)
}
/// # Safety
/// As for `cell`.
#[inline]
pub unsafe fn cas(addr: usize, old: usize, new: usize) -> Result<usize, usize> {
    // SAFETY: the caller promises it.
    unsafe { cell(addr) }.compare_exchange(old, new, Ordering::AcqRel, Ordering::Acquire)
}

const SCRUBBED: usize = 0xDDDD_DDDD_DDDD_DDDD;
/// Fills freed memory, so that a later write to it shows.
///
/// # Safety
/// The words from `from` to `end` are free memory of the caller.
pub unsafe fn scrub(from: usize, end: usize) {
    // SAFETY: the caller promises it.
    (from..end)
        .step_by(8)
        .for_each(|a| unsafe { store(a, SCRUBBED) });
}
/// # Safety
/// As for [`scrub`].
pub unsafe fn is_scrubbed(from: usize, end: usize) -> bool {
    // SAFETY: the caller promises it.
    (from..end)
        .step_by(8)
        .all(|a| unsafe { load(a) } == SCRUBBED)
}

/// Stops the program. An allocator can neither allocate nor unwind.
#[cold]
#[inline(never)]
pub fn trap(why: &str) -> ! {
    // SAFETY: `why` has as many bytes. Nothing can be done about a failure.
    unsafe {
        libc::write(2, why.as_ptr().cast(), why.len());
    }
    std::process::abort()
}

/// Memory of `bytes` zeros, or 0.
#[cfg(not(miri))]
fn map(bytes: usize) -> usize {
    // SAFETY: a new mapping touches nothing that exists.
    let p = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            bytes,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_PRIVATE | libc::MAP_ANON,
            -1,
            0,
        )
    };
    if p == libc::MAP_FAILED {
        0
    } else {
        p.expose_provenance()
    }
}
/// # Safety
/// The range was mapped here and is not used again.
#[cfg(not(miri))]
unsafe fn unmap(addr: usize, bytes: usize) {
    // SAFETY: the caller promises it.
    unsafe { libc::munmap(at(addr), bytes) };
}
/// A chunk that is aligned to its size, or 0. Twice the memory is mapped, and the ends go back.
#[cfg(not(miri))]
pub fn map_chunk() -> usize {
    use crate::small::slab::CHUNK;
    let got = map(CHUNK * 2);
    if got == 0 {
        return 0;
    }
    let chunk = got.next_multiple_of(CHUNK);
    // SAFETY: both ends are parts of the new mapping that nobody uses.
    unsafe {
        if chunk > got {
            unmap(got, chunk - got);
        }
        if chunk < got + CHUNK {
            unmap(chunk + CHUNK, got + CHUNK - chunk);
        }
    }
    chunk
}
/// # Safety
/// As for `unmap`.
#[cfg(not(miri))]
pub unsafe fn unmap_chunk(chunk: usize) {
    // SAFETY: the caller promises it.
    unsafe { unmap(chunk, crate::small::slab::CHUNK) }
}
/// `map_table_once`: the table that `cell` names, made if it has none. 0 when there is no memory.
#[cfg(not(miri))]
pub fn map_table(cell: &AtomicUsize, bytes: usize) -> usize {
    let new = map(bytes);
    if new == 0 {
        return 0;
    }
    match cell.compare_exchange(0, new, Ordering::AcqRel, Ordering::Acquire) {
        Ok(_) => new,
        Err(old) => {
            // SAFETY: nobody else has seen it.
            unsafe { unmap(new, bytes) };
            old
        }
    }
}
/// Miri cannot unmap parts of a mapping, so `System` gives aligned memory there.
#[cfg(miri)]
mod miri {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicUsize, Ordering};
    const CHUNK: Layout = Layout::new::<Aligned>();
    #[repr(align(1048576))]
    struct Aligned([u8; crate::small::slab::CHUNK]);
    pub fn map_chunk() -> usize {
        // SAFETY: the size is not 0.
        unsafe { System.alloc_zeroed(CHUNK) }.expose_provenance()
    }
    /// # Safety
    /// The chunk came from `map_chunk` and is not used again.
    pub unsafe fn unmap_chunk(chunk: usize) {
        // SAFETY: the caller promises it.
        unsafe { System.dealloc(std::ptr::with_exposed_provenance_mut(chunk), CHUNK) }
    }
    pub fn map_table(cell: &AtomicUsize, bytes: usize) -> usize {
        let layout = Layout::from_size_align(bytes, 4096).expect("a table");
        // SAFETY: the size is not 0.
        let p = unsafe { System.alloc_zeroed(layout) };
        match cell.compare_exchange(
            0,
            p.expose_provenance(),
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => p.addr(),
            Err(old) => {
                // SAFETY: nobody else has seen it.
                unsafe { System.dealloc(p, layout) };
                old
            }
        }
    }
}
#[cfg(miri)]
pub use miri::*;

/// `SLAB_MADV_RELEASE`: Linux takes the pages at once. On macOS the same number would leave them counted.
#[cfg(target_os = "macos")]
pub const RELEASE: i32 = libc::MADV_FREE_REUSABLE;
#[cfg(not(target_os = "macos"))]
pub const RELEASE: i32 = libc::MADV_DONTNEED;
/// Gives pages back whose contents are not needed.
///
/// # Safety
/// The range is whole pages that nobody uses.
pub unsafe fn release_pages(addr: usize, bytes: usize) {
    // SAFETY: the caller promises it.
    #[cfg(not(miri))]
    unsafe {
        libc::madvise(at(addr), bytes, RELEASE);
    }
    #[cfg(miri)]
    let _ = (addr, bytes, RELEASE);
}
pub static PAGE: AtomicUsize = AtomicUsize::new(0);
/// The size of a page, asked for once. 0 when it is unknown.
pub fn page_size() -> usize {
    let have = PAGE.load(Ordering::Relaxed);
    if have != 0 {
        return have;
    }
    // SAFETY: the call has no side effects.
    let size = usize::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).unwrap_or(0);
    PAGE.store(size, Ordering::Relaxed);
    size
}
