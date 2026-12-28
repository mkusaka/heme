//! Translated from `std.simd_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/simd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const CSV_DELIMS: [u8; 4] = [b',', b'"', b'\n', b'\r'];

// std/simd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_untouched<T: PartialEq>(slice: &[T], off: u64, width: u64, sent: &T) {
    for x in (&slice[..off as usize]).iter() {
        assert!(x == sent);
    }
    for x in (&slice[(off + width) as usize..slice.len()]).iter() {
        assert!(x == sent);
    }
}

// std/simd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn unpack_carrier64(carrier: &MaskCarrier64) -> (u64, u8) {
    let picked = carrier.mask.select(carrier.vec, U8x64::splat(0));
    (carrier.mask.bitmask(), picked.to_array()[63])
}

// std/simd_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn trap_req(mut run: impl FnMut()) {
    rt::testing::expect_trap_msg("requires_violation", || {
        run();
    });
}
