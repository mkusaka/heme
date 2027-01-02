//! Explicit reference-count effects for BIR runtime cells, not Rust Drop.

use crate::P;
use core::sync::atomic::{AtomicU64, Ordering, fence};

/// Exactly the native retain: a null cell is inert, otherwise bump its count relaxed.
pub fn retain_cell(cell: P<()>) {
    if !cell.as_raw().is_null() {
        // SAFETY: The checked owning cell begins with a live, aligned atomic u64 count.
        let count = unsafe { AtomicU64::from_ptr(cell.as_raw().cast()) };
        count.fetch_add(1, Ordering::Relaxed);
    }
}

/// Give the final owner exclusive disposal rights. Dropping the payload and freeing
/// storage are separate operations because their layouts depend on the checked type.
pub fn release_cell(cell: P<()>) -> bool {
    if cell.as_raw().is_null() {
        return false;
    }
    // SAFETY: The checked caller owns a reference, keeping this aligned count alive through the
    // decrement. The caller disposes of the payload only if this was the final reference.
    let count = unsafe { AtomicU64::from_ptr(cell.as_raw().cast()) };
    if count.fetch_sub(1, Ordering::Release) != 1 {
        return false;
    }
    fence(Ordering::Acquire);
    true
}

/// Clear physical storage where a solved move/drop row requires blank bytes. This
/// does not construct a Rust T or mark a logical slot occupied.
pub fn clear_place<T>(place: P<T>) {
    let n = core::mem::size_of::<T>();
    if n != 0 {
        // SAFETY: The checked drop/move supplies exclusive writable storage of this extent.
        // Byte writes support packed layouts; no typed value is constructed or read here.
        unsafe { place.as_raw().cast::<u8>().write_bytes(0, n) };
    }
}

/// Native affine arena retain has no diagnostic and must not run exit handlers.
#[cfg(unix)]
#[cold]
pub fn illegal_arena_retain() -> ! {
    unsafe extern "C" {
        fn _exit(status: core::ffi::c_int) -> !;
    }
    // SAFETY: The native affine-cell retain path terminates the process with this status.
    unsafe { _exit(101) }
}

#[cfg(test)]
mod tests {
    use super::{clear_place, release_cell, retain_cell};
    use crate::P;
    use core::sync::atomic::AtomicU64;

    #[test]
    fn clearing_a_packed_field_touches_only_its_bytes() {
        let storage = crate::Slot::with([0xffu8; 10]);
        clear_place(storage.ptr().project::<u64>(1));
        assert_eq!(storage.ptr().read(), [0xff, 0, 0, 0, 0, 0, 0, 0, 0, 0xff]);
    }

    #[test]
    fn one_disposer_for_two_owned_references_and_none_for_null() {
        let count = AtomicU64::new(1);
        let cell = P::from_raw(count.as_ptr().cast());
        let null = P::from_raw(core::ptr::null_mut());
        retain_cell(null);
        assert!(!release_cell(null));
        retain_cell(cell);
        assert!(!release_cell(cell));
        assert!(release_cell(cell));
    }
}
