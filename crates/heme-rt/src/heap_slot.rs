//! Owned single-element storage for source-lowered Blood boxes.
//!
//! Like Blood's buffer implementation, the allocation belongs to the
//! box even when it has been emptied. This is a Rust value representation,
//! not the native pointer ABI and not a C-compatible type.

pub struct HeapSlot<T>(Vec<T>);

impl<T> HeapSlot<T> {
    pub fn new(value: T) -> Self {
        Self(vec![value])
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn as_slice(&self) -> &[T] {
        self.0.as_slice()
    }
}
