//! Fixed-alignment storage for short SIMD vectors in checked records.
//!
//! These types preserve lane bytes in memory. They are not vector-register
//! ABI types and must not stand in for vector arguments to foreign calls.

/// The exact binary16 bits of one lane, without a floating-point conversion.
#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct F16Bits(pub u16);

macro_rules! aligned_lanes {
    ($name:ident, $align:literal) => {
        #[doc = concat!("Lane storage with at least ", stringify!($align), "-byte alignment.")]
        #[repr(C, align($align))]
        #[derive(Clone, Copy)]
        pub struct $name<T, const N: usize>(pub [T; N]);
    };
}

aligned_lanes!(Align2, 2);
aligned_lanes!(Align4, 4);
aligned_lanes!(Align8, 8);
aligned_lanes!(Align16, 16);
