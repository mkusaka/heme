//! `std/rt/buf_realloc_tests.blood` and `std/rt/buf_tests.blood`, as far as they are about large
//! blocks, and the rules of `GlobalAlloc`.
use super::*;
use std::cell::{Cell, RefCell};

const MIB: usize = 1 << 20;
const IS_DARWIN: bool = cfg!(target_os = "macos");

fn layout(size: usize, align: usize) -> Layout {
    Layout::from_size_align(size, align).unwrap()
}

/// A block of [`Heap`] whose bytes are checked and written like a slice.
struct Block {
    at: *mut u8,
    layout: Layout,
}

impl Block {
    fn new(size: usize, align: usize) -> Block {
        let layout = layout(size, align);
        // SAFETY: the size is not zero.
        let at = unsafe { Heap.alloc(layout) };
        Block::of(at, layout)
    }
    fn zeroed(size: usize, align: usize) -> Block {
        let layout = layout(size, align);
        // SAFETY: the size is not zero.
        let at = unsafe { Heap.alloc_zeroed(layout) };
        Block::of(at, layout)
    }
    fn of(at: *mut u8, layout: Layout) -> Block {
        assert!(!at.is_null());
        assert_eq!(at.addr() % layout.align(), 0);
        Block { at, layout }
    }
    /// The new block, and whether it is at another place.
    fn resize(self, size: usize) -> (Block, bool) {
        // SAFETY: the block is `Heap`'s and has this layout, and the new size is not zero.
        let at = unsafe { Heap.realloc(self.at, self.layout, size) };
        let moved = at != self.at;
        (Block::of(at, layout(size, self.layout.align())), moved)
    }
    fn get(&self, i: usize) -> u8 {
        assert!(i < self.layout.size());
        // SAFETY: the byte is inside of the block. Tests only read what they wrote.
        unsafe { self.at.add(i).read() }
    }
    fn set(&self, i: usize, b: u8) {
        assert!(i < self.layout.size());
        // SAFETY: the byte is inside of the block.
        unsafe { self.at.add(i).write(b) }
    }
    fn free(self) {
        // SAFETY: the block is `Heap`'s, has this layout and is not used again.
        unsafe { Heap.dealloc(self.at, self.layout) }
    }
}

/// The limit of the original includes the 8 bytes that it keeps behind every buffer. There are none
/// here, so the block itself may have 2 MiB.
#[test]
fn darwin_huge_realloc_boundary_routes_over_2_mib_cross_size_resizes_to_copy_and_free() {
    let (max, big) = (REALLOC_MAX, 4 * MIB);
    assert_eq!(max, 2_097_152);
    assert!(reallocs(max, big));
    assert!(reallocs(big, max));
    assert!(reallocs(big, big));
    assert_eq!(reallocs(max + 1, big), !IS_DARWIN);
    assert_eq!(reallocs(big, max + 1), !IS_DARWIN);
    // With words of 8 bytes.
    assert!(reallocs(max / 8 * 8, big));
    assert_eq!(reallocs((max / 8 + 1) * 8, big), !IS_DARWIN);

    let start = max + 8;
    let p = Block::new(start, 1);
    p.set(0, 0x3c);
    p.set(start - 1, 0xa5);
    let (p, moved) = p.resize(big);
    assert_eq!((p.get(0), p.get(start - 1)), (0x3c, 0xa5));
    if IS_DARWIN {
        assert!(moved);
    }
    let (p, moved) = p.resize(start);
    assert_eq!((p.get(0), p.get(start - 1)), (0x3c, 0xa5));
    if IS_DARWIN {
        assert!(moved);
    }
    p.free();
}

/// Below the limit all sizes go to the system, up and down. The sizes that the original keeps in
/// slabs of its own do too, because there are no slabs here.
#[test]
fn a_host_block_regrows_by_realloc_keeping_its_bytes() {
    for (old, new) in [
        (1024, 2048),
        (1024, 600),
        (500, 1024),
        (1024, 500),
        (8, 16),
        (16, 8),
    ] {
        assert!(reallocs(old * 8, new * 8));
    }
    let byte = |i: usize| (i & 255) as u8;
    let p = Block::new(8192, 8);
    (0..8192).for_each(|i| p.set(i, byte(i)));
    let (p, _) = p.resize(16_384);
    assert!((0..8192).all(|i| p.get(i) == byte(i)));
    let (p, _) = p.resize(4800);
    assert!((0..4800).all(|i| p.get(i) == byte(i)));
    p.free();
}

/// The system copies such blocks itself: neither `calloc` nor `realloc` knows about alignment.
#[test]
fn explicit_alignment_bypasses_calloc_and_realloc_for_large_over_aligned_blocks() {
    for align in [32, 64, 128, 4096] {
        let p = Block::zeroed(8192, align);
        assert!((0..8192).all(|i| p.get(i) == 0));
        p.set(8191, 91);
        let (p, _) = p.resize(16_384);
        assert_eq!(p.get(8191), 91);
        p.free();
    }
}

/// The same for blocks that are copied here.
#[test]
fn copied_blocks_keep_their_alignment() {
    for align in [1, 16, 64, 4096] {
        let p = Block::new(3 * MIB, align);
        p.set(0, 1);
        p.set(3 * MIB - 1, 2);
        let (p, _) = p.resize(5 * MIB);
        assert_eq!((p.get(0), p.get(3 * MIB - 1)), (1, 2));
        let (p, _) = p.resize(5 * MIB / 2);
        assert_eq!(p.get(0), 1);
        p.free();
    }
}

#[test]
fn an_8_mib_buffer_regrows_cleanly_to_16_mib_keeping_sentinels() {
    let (small, large) = (8 * MIB, 16 * MIB);
    let p = Block::new(small, 8);
    p.set(0, 0x11);
    p.set(small - 1, 0x88);
    let (p, _) = p.resize(large);
    assert_eq!((p.get(0), p.get(small - 1)), (0x11, 0x88));
    p.set(large - 1, 0x44);
    assert_eq!(p.get(large - 1), 0x44);
    p.free();
}

/// Around the limit of the heap on Linux.
#[test]
fn blocks_around_32_mib_grow_and_shrink() {
    let p = Block::new(32 * MIB - 8, 8);
    p.set(0, 5);
    p.set(32 * MIB - 9, 6);
    let (p, _) = p.resize(33 * MIB);
    assert_eq!((p.get(0), p.get(32 * MIB - 9)), (5, 6));
    let (p, _) = p.resize(MIB);
    assert_eq!(p.get(0), 5);
    p.free();
}

/// A large block that was written and freed must not come back with its bytes.
#[test]
fn zeroed_blocks_are_zero_after_dirty_ones() {
    for size in [64, 4096, 128 * 1024, 2 * MIB, 3 * MIB] {
        let p = Block::new(size, 8);
        (0..size).step_by(509).for_each(|i| p.set(i, 0xaa));
        p.free();
        let p = Block::zeroed(size, 8);
        assert!((0..size).step_by(509).all(|i| p.get(i) == 0), "{size}");
        p.free();
    }
}

#[derive(Debug, PartialEq)]
enum Call {
    Alloc(usize),
    Dealloc(usize),
}

/// Records the calls, and has no memory when it is told so.
#[derive(Default)]
struct Watched {
    full: Cell<bool>,
    calls: RefCell<Vec<Call>>,
}

// SAFETY: every block is `System`'s.
unsafe impl GlobalAlloc for Watched {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        self.calls.borrow_mut().push(Call::Alloc(layout.size()));
        if self.full.get() {
            return std::ptr::null_mut();
        }
        // SAFETY: as the caller promises.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        self.calls.borrow_mut().push(Call::Dealloc(layout.size()));
        // SAFETY: as the caller promises.
        unsafe { System.dealloc(block, layout) }
    }
}

#[test]
fn a_failed_copy_leaves_the_old_block_alone() {
    let heap = Watched::default();
    let old = layout(64, 8);
    // SAFETY: the block is used within its size and freed once, by the second `copy`, whose block
    // is freed at the end.
    unsafe {
        let p = heap.alloc(old);
        (0..64).for_each(|i| p.add(i).write(i as u8));
        heap.full.set(true);
        assert!(copy(&heap, p, old, 128).is_null());
        assert!((0..64).all(|i| p.add(i).read() == i as u8));

        heap.full.set(false);
        let q = copy(&heap, p, old, 32);
        assert!((0..32).all(|i| q.add(i).read() == i as u8));
        heap.dealloc(q, layout(32, 8));
    }
    let want = [
        Call::Alloc(64),
        Call::Alloc(128),
        Call::Alloc(32),
        Call::Dealloc(64),
        Call::Dealloc(32),
    ];
    assert_eq!(*heap.calls.borrow(), want);
}

/// The system refuses a block that no address space has room for.
#[test]
#[cfg_attr(miri, ignore = "Miri stops instead of refusing")]
fn a_block_that_is_too_large_is_refused_and_the_old_one_stays() {
    let p = Block::new(3 * MIB, 8);
    p.set(3 * MIB - 1, 9);
    let size = isize::MAX as usize - 4096;
    // SAFETY: the block is `Heap`'s and the size fits a layout.
    // Without `black_box` the optimizer leaves the call out in a release build and takes it for a good one.
    assert!(std::hint::black_box(unsafe { Heap.realloc(p.at, p.layout, size) }).is_null());
    assert_eq!(p.get(3 * MIB - 1), 9);
    p.free();
}
