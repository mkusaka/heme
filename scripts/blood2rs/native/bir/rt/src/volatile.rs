//! One naturally aligned access of the checked width, not an atomic or a fence.
use core::ptr;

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
