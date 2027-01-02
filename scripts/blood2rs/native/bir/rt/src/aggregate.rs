//! Access to the compiler-laid-out bytes of inline Blood aggregates.

#[inline]
fn check_range<B, F>(at: usize) {
    let end = at
        .checked_add(core::mem::size_of::<F>())
        .expect("BIR aggregate field extent");
    assert!(
        end <= core::mem::size_of::<B>(),
        "BIR aggregate field bounds"
    );
}

/// Backend-internal: `at` and `F` name a checked field of `B`, checked physical
/// and C ABI representations of one record at offset zero, or the checked byte
/// storage of a contiguous, fully initialized boolean lane mask at offset zero.
#[inline]
pub fn read_field<B: Copy, F: Copy>(blob: &B, at: usize) -> F {
    check_range::<B, F>(at);
    // SAFETY: layout validation provides the identical field offset and type; BIR definite
    // initialization and variant refinement guarantee that the field contains an initialized F.
    // A C ABI mirror instead has verified offsets and size, no padding, and initialized scalar
    // fields with identical valid bit patterns. For a mask, the checked layout is exactly
    // one initialized bool byte per lane; all of those bits are valid as a byte array.
    // `read_unaligned` admits packed layouts without making a Rust reference to their fields.
    unsafe {
        core::ptr::from_ref(blob)
            .cast::<u8>()
            .add(at)
            .cast::<F>()
            .read_unaligned()
    }
}

/// Backend-internal: initializes exactly one checked field, without borrowing that field.
#[inline]
pub fn write_field<B: Copy, F: Copy>(blob: &mut B, at: usize, value: F) {
    check_range::<B, F>(at);
    // SAFETY: the caller owns this aggregate storage and the compiler's physical plan places
    // F at `at`. BIR proves any deinitialization or drop owed by a previous field value.
    // Packed fields need not have F's native alignment.
    unsafe {
        core::ptr::from_mut(blob)
            .cast::<u8>()
            .add(at)
            .cast::<F>()
            .write_unaligned(value)
    }
}

#[cfg(test)]
mod tests {
    use core::mem::MaybeUninit;

    #[test]
    fn packed_field_read_does_not_read_uninitialized_neighbors() {
        let mut blob = [MaybeUninit::<u8>::uninit(); 9];
        super::write_field(&mut blob, 1, 0x0123_4567u32);
        assert_eq!(super::read_field::<_, u32>(&blob, 1), 0x0123_4567);
    }

    #[test]
    #[should_panic(expected = "BIR aggregate field bounds")]
    fn rejects_extent_beyond_the_physical_record() {
        let blob = [0u8; 4];
        let _ = super::read_field::<_, u32>(&blob, 1);
    }
}
