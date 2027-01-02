use crate::P;

#[repr(C, align(64))]
struct EmptyBytes([u8; 8]);

static EMPTY_BYTES: EmptyBytes = EmptyBytes([0; 8]);

/// Real BIR slice and fat-view storage: data address, then a 64-bit length.
#[repr(C)]
pub struct Slice<T> {
    pub data: P<T>,
    pub len: u64,
}

impl<T> Copy for Slice<T> {}
impl<T> Clone for Slice<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Slice<T> {
    /// Shared native empty-sequence storage for element alignments at most 64.
    /// The lowering selects a separately aligned static for larger alignments.
    #[inline(always)]
    pub fn empty_data() -> P<T> {
        P::from_raw(EMPTY_BYTES.0.as_ptr().cast_mut().cast())
    }

    #[inline(always)]
    pub fn sub(self, start: u64, end: u64) -> Self {
        Self {
            data: self.data.element(start as usize),
            len: end - start,
        }
    }
}

impl P<u8> {
    /// The native one-byte `BufFilled` initialization after successful allocation.
    #[inline(always)]
    pub fn fill_bytes(self, byte: u8, count: usize) {
        if count == 0 {
            return;
        }
        // SAFETY: Checked BufFilled has allocated a live, exclusively writable extent
        // of at least `count` bytes. Boolean inputs have already been normalized to 0/1.
        unsafe { self.as_raw().write_bytes(byte, count) }
    }
}

#[cfg(test)]
mod tests {
    use super::Slice;
    use crate::Slot;

    #[test]
    fn bool_buffer_elements_lend_the_native_low_bit() {
        let storage = Slot::with([0x7eu8, 0x83]);
        let header = crate::Buf {
            data: storage.ptr().project::<bool>(0),
            len: 2,
            cap: 0,
        };
        assert!(!header.data.element(0).read_bool());
        assert!(header.data.element(1).read_bool());
        assert_eq!(storage.ptr().read(), [0x7e, 0x83]);
    }

    #[test]
    fn byte_fill_writes_only_the_requested_extent() {
        let slot = Slot::<[u8; 5]>::uninit();
        let ptr = slot.ptr();
        ptr.write([0x11; 5]);
        ptr.project::<u8>(1).fill_bytes(0xfe, 3);
        ptr.project::<u8>(5).fill_bytes(0x55, 0);
        assert_eq!(ptr.read(), [0x11, 0xfe, 0xfe, 0xfe, 0x11]);
    }

    #[test]
    fn ordinary_empty_sequences_share_the_native_sentinel() {
        let bytes = Slice::<u8>::empty_data().as_raw();
        let words = Slice::<u64>::empty_data().as_raw();
        assert_eq!(bytes, words.cast());
        assert_eq!(bytes.addr() % 64, 0);
    }

    #[test]
    fn subslice_has_native_layout_and_updates_original_element() {
        use std::mem::{align_of, offset_of, size_of};
        assert_eq!(offset_of!(Slice<u16>, len), 8);
        assert_eq!(size_of::<Slice<u16>>(), 16);
        assert_eq!(align_of::<Slice<u16>>(), 8);
        let slot = Slot::<[u16; 3]>::uninit();
        let ptr = slot.ptr();
        ptr.write([10, 20, 30]);
        let slice = Slice {
            data: ptr.project::<u16>(0),
            len: 3,
        };
        let tail = slice.sub(1, 3);
        assert_eq!(tail.len, 2);
        assert_eq!(tail.data.read(), 20);
        tail.data.write(2);
        assert_eq!(ptr.read(), [10, 2, 30]);
        assert_eq!(tail.sub(2, 2).len, 0);
    }
}
