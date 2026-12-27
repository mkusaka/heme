//! `std.mem.Arena`: memory for the slices of a block (`std.slice.new`).
//!
//! Blood takes it from a region that each thread keeps, so it costs no allocation of the heap. Here
//! each thread keeps the blocks that it used last. They do not count as allocations either.
use std::cell::RefCell;
use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};
use std::ptr::NonNull;

/// How many blocks a thread keeps, and how large each may be.
const KEPT: usize = 8;
const LARGEST: usize = 1 << 20;

struct Block {
    at: NonNull<u8>,
    size: usize,
}
impl Block {
    fn new(size: usize) -> Block {
        let size = size.max(256);
        // SAFETY: any size is allowed, and null is looked for.
        let at = unsafe { libc::malloc(size) };
        let Some(at) = NonNull::new(at.cast()) else {
            std::alloc::handle_alloc_error(std::alloc::Layout::new::<u64>());
        };
        Block { at, size }
    }
}
impl Drop for Block {
    fn drop(&mut self) {
        // SAFETY: the block came from `malloc`, and nothing else has it.
        unsafe { libc::free(self.at.as_ptr().cast()) };
    }
}

thread_local! {
    static FREE: RefCell<[Option<Block>; KEPT]> = const { RefCell::new([const { None }; KEPT]) };
}

/// Numbers in a block of the thread, until the end of the scope.
pub struct ArenaSlice<T: Copy> {
    block: Option<Block>,
    len: usize,
    of: PhantomData<T>,
}

/// `std.slice.new(n, v)`: `n` times `v`.
pub fn arena_slice<T: Copy>(v: T, n: u64) -> ArenaSlice<T> {
    const { assert!(align_of::<T>() <= 8) };
    let len = usize::try_from(n).expect("a slice that fits into memory");
    let size = len
        .checked_mul(size_of::<T>())
        .expect("a slice that fits into memory");
    let kept = FREE.try_with(|free| {
        let mut free = free.borrow_mut();
        let fits = |b: &&mut Option<Block>| b.as_ref().is_some_and(|b| b.size >= size);
        free.iter_mut().find(fits)?.take()
    });
    let block = kept.ok().flatten().unwrap_or_else(|| Block::new(size));
    let at = block.at.cast::<T>();
    for i in 0..len {
        // SAFETY: the block has room for `len` values at the alignment of `malloc`.
        unsafe { at.add(i).write(v) };
    }
    ArenaSlice {
        block: Some(block),
        len,
        of: PhantomData,
    }
}

impl<T: Copy> ArenaSlice<T> {
    fn at(&self) -> NonNull<T> {
        self.block
            .as_ref()
            .map_or(NonNull::dangling(), |b| b.at.cast())
    }
}
impl<T: Copy> Deref for ArenaSlice<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        // SAFETY: `arena_slice` wrote `len` values, and the block is only ours.
        unsafe { std::slice::from_raw_parts(self.at().as_ptr(), self.len) }
    }
}
impl<T: Copy> DerefMut for ArenaSlice<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        // SAFETY: as above, and `self` is borrowed for changes.
        unsafe { std::slice::from_raw_parts_mut(self.at().as_ptr(), self.len) }
    }
}
impl<T: Copy> Drop for ArenaSlice<T> {
    fn drop(&mut self) {
        let Some(block) = self.block.take() else {
            return;
        };
        if block.size > LARGEST {
            return;
        }
        // At the end of a thread its list may be gone, and the block is freed.
        let _ = FREE.try_with(|free| {
            if let Some(place) = free.borrow_mut().iter_mut().find(|b| b.is_none()) {
                *place = Some(block);
            }
        });
    }
}

#[test]
fn a_thread_takes_its_blocks_again_without_an_allocation() {
    drop((arena_slice(1u8, 100), arena_slice(2u64, 10)));
    let before = crate::testing::heap_allocs();
    let a = &mut arena_slice(7u8, 200)[..];
    a[3] = 9;
    assert_eq!((a.len(), a[2], a[3], a[199]), (200, 7, 9, 7));
    let b = arena_slice(5u64, 0);
    assert!(b.is_empty());
    assert_eq!(crate::testing::heap_allocs(), before);
}
