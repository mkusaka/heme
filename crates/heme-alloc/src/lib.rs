//! The system's allocator with the rules that Blood's runtime (`std/rt/buf.blood`) has for large
//! blocks. A program declares it in one line:
//!
//! ```
//! #[global_allocator]
//! static HEAP: heme_alloc::Heap = heme_alloc::Heap;
//! # assert_eq!(vec![7; 3 << 20][3 << 19], 7);
//! ```
//!
//! - **macOS:** a block that is larger than 2 MiB before and after a change of size is copied.
//!   The system would resize it in place, and then not use its pages again once it is freed, so
//!   that a program grows with every large vector it builds.
//! - **Linux with glibc:** the first block of 128 KiB or more keeps blocks of up to 32 MiB on the
//!   heap, where they grow in place and are used again.
//!
//! Everything else goes to the system unchanged.
//!
//! [`SmallHeap`] also keeps freed blocks of up to 4104 bytes for the next use, as Blood does. It is for programs that
//! were measured to gain from it.
use std::alloc::{GlobalAlloc, Layout, System};

#[cfg(all(target_os = "linux", target_env = "gnu", not(miri)))]
mod glibc;
mod small;
#[cfg(test)]
mod tests;

pub use small::SmallHeap;

/// The allocator. See the crate for its rules.
#[derive(Clone, Copy, Debug, Default)]
pub struct Heap;

/// The largest block that macOS may resize in place (`DARWIN_REALLOC_MAX_BYTES`).
const REALLOC_MAX: usize = 2 << 20;

/// Whether the system may resize a block (`buf_reallocs_flags`). It is enough that one of the two
/// sizes is small.
#[inline]
const fn reallocs(old: usize, new: usize) -> bool {
    !cfg!(target_os = "macos") || old <= REALLOC_MAX || new <= REALLOC_MAX || old == new
}

/// Called before `size` bytes are asked for.
#[inline(always)]
fn before(size: usize) {
    #[cfg(all(target_os = "linux", target_env = "gnu", not(miri)))]
    glibc::tune(size);
    let _ = size;
}

/// Leaves the limits of glibc as they are from now on, unless they are fixed already. A pool of threads calls this before it starts.
///
/// Each thread has a heap of its own. With the limits fixed, the lists that its threads have outgrown stay on these heaps, and a
/// program that hands the results of many threads to one needs half as much memory again. Blood does not fix them either once its
/// pool has started (`pool_state() != POOL_IDLE` in `tune_glibc_mmap`).
pub fn threads_start() {
    #[cfg(all(target_os = "linux", target_env = "gnu", not(miri)))]
    glibc::leave();
}

/// Moves a block to a new one of `size` bytes. When there is none, the old block stays and the
/// result is null.
///
/// # Safety
/// As for [`GlobalAlloc::realloc`] of `heap`.
unsafe fn copy<A: GlobalAlloc>(heap: &A, block: *mut u8, layout: Layout, size: usize) -> *mut u8 {
    // SAFETY: the caller promises that `size` is not zero and fits a layout of this alignment.
    let new = unsafe { heap.alloc(Layout::from_size_align_unchecked(size, layout.align())) };
    if !new.is_null() {
        // SAFETY: both blocks have as many bytes as are copied, and they are different blocks. The
        // caller promises that the old one came from `heap` with `layout`; it is not used again.
        unsafe {
            std::ptr::copy_nonoverlapping(block, new, layout.size().min(size));
            heap.dealloc(block, layout);
        }
    }
    new
}

// SAFETY: every block comes from `System` and goes back to it with the layout it was asked for,
// and `copy` keeps the contents as `realloc` has to. Nothing here panics or allocates by itself.
unsafe impl GlobalAlloc for Heap {
    #[inline]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        before(layout.size());
        // SAFETY: the caller keeps the rules of this function, which are those of `System`.
        unsafe { System.alloc(layout) }
    }
    #[inline]
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        before(layout.size());
        // SAFETY: as in `alloc`.
        unsafe { System.alloc_zeroed(layout) }
    }
    #[inline]
    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        // SAFETY: as in `alloc`.
        unsafe { System.dealloc(block, layout) }
    }
    #[inline]
    unsafe fn realloc(&self, block: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        before(size);
        if reallocs(layout.size(), size) {
            // SAFETY: as in `alloc`.
            return unsafe { System.realloc(block, layout, size) };
        }
        // SAFETY: as in `alloc`, and all blocks come from `System`.
        unsafe { copy(&System, block, layout, size) }
    }
}
