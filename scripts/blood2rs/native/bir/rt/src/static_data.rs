//! Relocations in a compiler-baked immutable Blood constant.

/// The physical pointer word of a relocation. The word itself has no dereference API.
#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct StaticAddr(*const u8);

impl StaticAddr {
    /// Captures an address in a Rust static initializer without converting it to an integer.
    #[inline(always)]
    pub const fn of<T>(ptr: *const T) -> Self {
        Self(ptr.cast())
    }

    /// For the explicit BIR address-valued constant case, not ordinary pointer fields.
    #[inline(always)]
    pub fn address(self) -> u64 {
        self.0.expose_provenance() as u64
    }
}

// SAFETY: sharing this word does not permit a memory access through it. The checked
// constant emitter puts only addresses of immutable process-lifetime statics here.
unsafe impl Sync for StaticAddr {}

/// Keep the original whole-value layout check even when only projections are read.
#[inline(always)]
#[doc(hidden)]
pub fn check_baked_extent<T: Copy, B: Sync>(_: &'static B) {
    assert_eq!(core::mem::size_of::<T>(), core::mem::size_of::<B>());
}

/// Bit-copies a constant into its checked Blood type. This is a backend-internal entry point,
/// not a safe general-purpose Rust bit cast. Both layout arguments come from the same checked
/// constant product from Blood's native baker. Keep the copy visible at the
/// call site so LLVM can combine it with a following staging copy.
#[inline(always)]
pub fn read_baked<T: Copy, B: Sync>(blob: &'static B) -> T {
    check_baked_extent::<T, B>(blob);
    // SAFETY: the emitter uses the verified ConstUnitInput for the exact T and target, with the
    // baker's initialized bytes and address relocations placed at their checked offsets. Any
    // padding of T is allowed to stay uninitialized. This is a value copy, not a reference into
    // the blob; read_unaligned also works for packed pointer-bearing fields in the input.
    unsafe { core::ptr::from_ref(blob).cast::<T>().read_unaligned() }
}

/// Load a value at a checked projection of the native baker's immutable storage.
/// This does not lend a pointer to the blob and is not a general-purpose safe bit cast.
#[inline(always)]
#[doc(hidden)]
pub fn read_baked_at<T: Copy, B: Sync>(blob: &'static B, offset: usize) -> T {
    let size = core::mem::size_of::<B>();
    assert!(offset <= size && core::mem::size_of::<T>() <= size - offset);
    // SAFETY: a checked place projection covers the initialized bytes and relocations of the
    // precise T at this offset. The byte range is within the baker's immutable blob. The read
    // copies the value without exposing the address, and supports physically packed fields.
    unsafe {
        core::ptr::from_ref(blob)
            .cast::<u8>()
            .add(offset)
            .cast::<T>()
            .read_unaligned()
    }
}

#[cfg(test)]
mod tests {
    use super::{StaticAddr, check_baked_extent, read_baked, read_baked_at};

    #[test]
    #[should_panic(expected = "assertion `left == right` failed")]
    fn stage_refuses_wrong_root_extent_even_if_a_projection_fits() {
        static VALUE: [u8; 4] = [0; 4];
        check_baked_extent::<[u32; 2], _>(&VALUE);
    }

    #[test]
    fn checked_packed_projection_reads_without_lending_storage() {
        static VALUE: [u8; 5] = [0, 0x45, 0x67, 0x89, 0xab];
        assert_eq!(
            read_baked_at::<u32, _>(&VALUE, 1),
            u32::from_ne_bytes([0x45, 0x67, 0x89, 0xab])
        );
        read_baked_at::<(), _>(&VALUE, 5);
    }

    #[test]
    #[should_panic]
    fn projection_refuses_a_partial_final_word() {
        static VALUE: [u8; 5] = [0; 5];
        let _ = read_baked_at::<u32, _>(&VALUE, 2);
    }

    #[test]
    fn byte_initializer_reads_the_checked_scalar() {
        static VALUE: [u8; 4] = 0x1357_9bdfu32.to_ne_bytes();
        assert_eq!(read_baked::<u32, _>(&VALUE), 0x1357_9bdf);
    }

    #[test]
    fn relocation_keeps_its_address_in_a_packed_record() {
        #[repr(C, packed)]
        #[derive(Clone, Copy)]
        struct Record {
            tag: u8,
            address: StaticAddr,
        }
        static TARGET: u32 = 17;
        static RECORD: Record = Record {
            tag: 3,
            address: StaticAddr::of(core::ptr::addr_of!(TARGET)),
        };
        let r = read_baked::<Record, _>(&RECORD);
        let (tag, addr) = (r.tag, r.address.0);
        assert_eq!(tag, 3);
        assert_eq!(addr, core::ptr::addr_of!(TARGET).cast());
        assert_eq!(read_baked_at::<StaticAddr, _>(&RECORD, 1).0, addr);
    }
}
