use crate::P;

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
    pub fn sub(self, start: u64, end: u64) -> Self {
        Self {
            data: self.data.element(start as usize),
            len: end - start,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Slice;
    use crate::Slot;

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
