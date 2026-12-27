//! [`SmallHeap`]: Blood's lists of free blocks and its slabs on top of [`Heap`].
//!
//! - **Blocks of up to 4104 bytes**, on Unix with 64 bits: each thread keeps free ones in a list for each class of
//!   sizes ([`cache`]). The classes of 16, 32, and 64 bytes are carved from slabs of 16 KiB that a thread owns
//!   ([`slab`]). When a thread ends, all of it goes back.
//! - **Larger blocks**, blocks with an alignment of more than 16, and all blocks elsewhere are those of [`Heap`].
//!
//! The feature `scrub` looks for mistakes of the program: a block that is freed twice, and a write to a block that is
//! free.
use crate::Heap;
use std::alloc::{GlobalAlloc, Layout};

#[cfg(all(unix, target_pointer_width = "64"))]
mod cache;
#[cfg(all(unix, target_pointer_width = "64"))]
mod raw;
#[cfg(all(unix, target_pointer_width = "64"))]
mod slab;
#[cfg(all(unix, target_pointer_width = "64", test))]
mod slab_tests;
#[cfg(all(unix, target_pointer_width = "64", test))]
mod trapped;
#[cfg(not(all(unix, target_pointer_width = "64")))]
mod cache {
    //! Elsewhere no block is kept.
    use std::alloc::Layout;
    pub const fn is_small(_: Layout) -> bool {
        false
    }
    pub const fn class_of(_: usize) -> usize {
        0
    }
    pub fn take(_: usize) -> *mut u8 {
        std::ptr::null_mut()
    }
    pub unsafe fn give(_: *mut u8, _: usize) {}
    pub const fn resizes(_: Layout, _: Layout) -> bool {
        false
    }
    pub unsafe fn resize(_: *mut u8, _: usize, _: usize) -> *mut u8 {
        std::ptr::null_mut()
    }
    pub fn check_host(_: *mut u8) {}
}

/// `BLOOD_RT_SCRUB`
#[cfg(all(unix, target_pointer_width = "64"))]
const SCRUB: bool = cfg!(feature = "scrub");
#[cfg(all(unix, target_pointer_width = "64"))]
const DOUBLE_FREE: &str = "fatal: a block of memory was freed twice\n";
#[cfg(all(unix, target_pointer_width = "64"))]
const USE_AFTER_FREE: &str = "fatal: a block of memory was changed after it was freed\n";

/// [`Heap`] with lists of free blocks for each thread. It saves most of the time of `malloc` and `free` in programs
/// with many small blocks, and may take more memory.
///
/// ```
/// #[global_allocator]
/// static HEAP: heme_alloc::SmallHeap = heme_alloc::SmallHeap;
/// # assert_eq!(vec![String::from("a"); 3].concat(), "aaa");
/// ```
#[derive(Clone, Copy, Debug, Default)]
pub struct SmallHeap;

/// Whether blocks of both sizes are the same to the cache.
#[inline(always)]
const fn same_class(a: usize, b: usize) -> bool {
    (a <= 16) == (b <= 16) && (a <= 16 || cache::class_of(a) == cache::class_of(b))
}

// SAFETY: the layout alone tells whether a block comes from `cache` or from `Heap`, and it goes back to where it came
// from. A block of the cache has at least the size of its layout and the alignment 16. `copy` keeps the contents as
// `realloc` has to. Nothing here panics or allocates by itself.
unsafe impl GlobalAlloc for SmallHeap {
    #[inline]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if cache::is_small(layout) {
            return cache::take(layout.size());
        }
        // SAFETY: the caller keeps the rules of this function, which are those of `Heap`.
        unsafe { Heap.alloc(layout) }
    }
    #[inline]
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if cache::is_small(layout) {
            let block = cache::take(layout.size());
            if !block.is_null() {
                // SAFETY: the new block has at least this size.
                unsafe { block.write_bytes(0, layout.size()) };
            }
            return block;
        }
        // SAFETY: as in `alloc`.
        unsafe { Heap.alloc_zeroed(layout) }
    }
    #[inline]
    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        if cache::is_small(layout) {
            // SAFETY: a block with this layout came from the cache, and the caller gives it away.
            return unsafe { cache::give(block, layout.size()) };
        }
        cache::check_host(block);
        // SAFETY: as in `alloc`.
        unsafe { Heap.dealloc(block, layout) }
    }
    #[inline]
    unsafe fn realloc(&self, block: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: the caller promises that `size` fits a layout of this alignment.
        let new = unsafe { Layout::from_size_align_unchecked(size, layout.align()) };
        match (cache::is_small(layout), cache::is_small(new)) {
            (true, true) if same_class(layout.size(), size) => block,
            // SAFETY: as in `alloc`.
            (false, false) => unsafe { Heap.realloc(block, layout, size) },
            _ if cache::resizes(layout, new) => {
                crate::before(size);
                // SAFETY: as in `alloc`, and neither size has a class of slabs.
                unsafe { cache::resize(block, layout.size(), size) }
            }
            // SAFETY: as in `alloc`, and `SmallHeap` finds out for each block where it belongs.
            _ => unsafe { crate::copy(self, block, layout, size) },
        }
    }
}
