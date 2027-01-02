//! One naturally aligned access of the checked width, not an atomic or a fence.
use crate::{P, Slice, memory::views::invalid_raw_parts};
use core::ptr;

/// Volatile byte zeroing of a checked writable Zeroable slice.
pub fn zero_slice<T>(home: P<Slice<T>>) {
    let size = core::mem::size_of::<T>() as u64;
    if size == 0 {
        return;
    }
    let slice = home.read();
    let bytes = if size == 1 {
        slice.len
    } else {
        slice
            .len
            .checked_mul(size)
            .filter(|&n| n <= i64::MAX as u64)
            .unwrap_or_else(|| invalid_raw_parts())
    };
    let base = slice.data.as_raw().cast::<u8>();
    for i in 0..bytes as usize {
        // SAFETY: BIR lends the whole writable slice, proves the length and storage extent,
        // and admits only elements for which every byte can be zeroed. The byte offsets stay
        // in that extent and no conflicting accesses occur during the volatile writes.
        unsafe { base.add(i).write_volatile(0) };
    }
}

macro_rules! accessors {
    ($word:ty, $load:ident, $store:ident) => {
        #[inline]
        pub fn $load(addr: u64) -> $word {
            // Device addresses may be outside any Rust allocation. Exposed provenance also
            // supports ordinary Blood allocations round-tripped via the checked address ops.
            let p = ptr::with_exposed_provenance::<$word>(addr as usize);
            // SAFETY: The checked volatile intrinsic requires a naturally aligned, nontrapping
            // read of this width, with defined bits and no conflicting thread accesses.
            unsafe { p.read_volatile() }
        }

        #[inline]
        pub fn $store(addr: u64, value: $word) {
            let p = ptr::with_exposed_provenance_mut::<$word>(addr as usize);
            // SAFETY: The checked volatile intrinsic requires a naturally aligned, nontrapping
            // write of this width, with no conflicting thread accesses or effects on Rust memory
            // when p names a device outside Rust allocations.
            unsafe { p.write_volatile(value) }
        }
    };
}
accessors!(u8, load_u8, store_u8);
accessors!(u16, load_u16, store_u16);
accessors!(u32, load_u32, store_u32);
accessors!(u64, load_u64, store_u64);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Slot;

    #[test]
    fn zeroes_only_the_lent_multibyte_elements() {
        let mut values = [0xffffu16, 0xaabbu16, 13u16];
        let slice = Slot::uninit();
        slice.ptr().write(Slice {
            data: P::from_raw(values.as_mut_ptr()),
            len: 2,
        });
        zero_slice(slice.ptr());
        assert_eq!(values, [0, 0, 13]);
    }
}
