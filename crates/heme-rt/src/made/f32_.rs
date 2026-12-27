//! Translated from `std.f32`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/num.blood
pub const INF: u32 = 0x7f80_0000;

// std/num.blood
pub const MANTISSA: u32 = 8_388_607;

// std/num.blood
/// `f32`'s layout: the sign bit (`SIGN`), the mantissa field's mask (`MANTISSA`), the exponent
/// field's lowest bit (`EXP`, 2^23, the boundary the denormal test and the 24-bit mantissa
/// extraction agree on), and the bits of infinity (`INF`).
pub const SIGN: u32 = 2_147_483_648;
