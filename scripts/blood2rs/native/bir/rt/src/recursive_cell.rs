//! Unix heap allocation used by the native backend's non-cache recursive cells.

use crate::memory::{self, state::TlsWord};
use core::ffi::{c_int, c_void};

unsafe extern "C" {
    fn posix_memalign(out: *mut *mut c_void, align: usize, size: usize) -> c_int;
}

#[derive(Debug, PartialEq, Eq)]
pub enum AllocFailure {
    HeapBudget,
    OutOfMemory,
}

/// Request the physical cell layout. The generated caller provides the same
/// trap site on either failure, and the checked runtime owns these TLS counters.
pub fn alloc(bytes: u64, align: u64) -> Result<u64, AllocFailure> {
    let count = TlsWord::HeapAllocs.get();
    if count >= TlsWord::HeapDeadline.get() {
        return Err(AllocFailure::HeapBudget);
    }
    let size = bytes.max(1);
    let addr = if align > 16 {
        let mut ptr = core::ptr::null_mut();
        // SAFETY: The compiler supplies a power-of-two payload alignment. The
        // local out-word is writable; on success the resulting block uses libc free.
        let rc = unsafe { posix_memalign(&mut ptr, align as usize, size as usize) };
        if rc != 0 {
            return Err(AllocFailure::OutOfMemory);
        }
        ptr.expose_provenance() as u64
    } else {
        memory::alloc(size)
    };
    if addr == 0 {
        return Err(AllocFailure::OutOfMemory);
    }
    TlsWord::HeapAllocs.set(count.wrapping_add(1));
    TlsWord::HeapBytes.set(TlsWord::HeapBytes.get().wrapping_add(size));
    Ok(addr)
}

#[cfg(test)]
mod tests {
    use super::{AllocFailure, alloc};
    use crate::memory::{dealloc, state::TlsWord};

    #[test]
    fn budget_precedes_allocation_and_zero_cells_charge_the_allocated_byte() {
        let words = [
            TlsWord::HeapAllocs,
            TlsWord::HeapBytes,
            TlsWord::HeapDeadline,
        ];
        let previous = words.map(TlsWord::get);
        TlsWord::HeapAllocs.set(3);
        TlsWord::HeapBytes.set(17);
        TlsWord::HeapDeadline.set(3);
        assert_eq!(alloc(0, 64), Err(AllocFailure::HeapBudget));
        assert_eq!(TlsWord::HeapBytes.get(), 17);
        TlsWord::HeapDeadline.set(4);
        let addr = alloc(0, 64).unwrap();
        assert_eq!(addr % 64, 0);
        assert_eq!(TlsWord::HeapAllocs.get(), 4);
        assert_eq!(TlsWord::HeapBytes.get(), 18);
        dealloc(addr);
        for (word, value) in words.into_iter().zip(previous) {
            word.set(value);
        }
    }
}
