//! `std.perf`: the counters of the heap are by hand.
pub use crate::made::perf::*;
pub use crate::testing::{heap_allocs, heap_bytes};

/// `std.perf.steps`: a program of machine code counts none, only Blood's interpreter does.
#[inline(always)]
pub const fn steps() -> u64 {
    0
}

/// `std.perf.buffer_copies`: how often a shared buffer was copied because someone wrote to it. Buffers have one owner here,
/// so a copy is always a call of `clone`, which `heap_allocs` counts.
pub const fn buffer_copies() -> u64 {
    0
}

/// `std.perf.thread_id`: the address of a byte that every thread has for itself, as in Blood.
pub fn thread_id() -> u64 {
    thread_local! {
        static BYTE: u8 = const { 0 };
    }
    BYTE.with(|b| std::ptr::from_ref(b).addr() as u64)
}
