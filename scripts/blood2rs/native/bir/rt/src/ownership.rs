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

#[cfg(test)]
mod tests {
    use super::{release_cell, retain_cell};
    use crate::P;
    use core::sync::atomic::AtomicU64;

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
