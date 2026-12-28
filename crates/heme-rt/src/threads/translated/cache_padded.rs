use crate::threads::translated::*;

/// The separation that keeps two hot words off one cache line: Apple Silicon's line is 128
/// bytes, and the L2 spatial prefetcher on many x86-64 cores pulls 64-byte lines in 128-byte pairs.
pub const CACHE_LINE_BYTES: u64 = 128;

/// `value` alone on its own [[CACHE_LINE_BYTES]]-aligned line(s): the struct is `@align(128)`,
/// so its size rounds up to a multiple of 128 and a neighbour starts on the next line. It keeps
/// `T`'s markers (`Copy`, `Portable`, `Shareable`, `linear`) and lends `value` like any field, so a
/// `CachePadded<Atomic<u64>>` is read with `p.value.load(..)`. On the stack, inline in an aligned
/// struct, or in a `Shared<T>` box (`std.rt.shared_off_for` + `std.rt.cell_alloc_aligned`) it
/// starts on a line boundary.
#[derive(Clone, Copy, Debug)]
#[repr(align(128))]
pub struct CachePadded<T> {
    pub value: T,
}

impl<T> CachePadded<T> {
    pub fn new(value: T) -> CachePadded<T> {
        CachePadded { value }
    }
}

impl<T> CachePadded<T> {
    pub fn into_inner(self) -> T {
        let CachePadded { value } = self;
        value
    }
}
