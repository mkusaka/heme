//! `pkg/ui_tokens/pt64.blood`.
use crate::*;

/// Fixed-point units per logical point for `Pt64` (1/64 pt, matching `ui.engine.Fenwick`).
pub const PT64_SCALE: i64 = 64;

pub(crate) const PT64_F64_MIN_BOUND: f64 = -9.223372036854774e18;

pub(crate) const PT64_F64_MAX_BOUND: f64 = 9.223372036854774e18;

pub(crate) const PT64_I64_MIN_SAT: i64 = -9223372036854774784;

pub(crate) const PT64_I64_MAX_SAT: i64 = 9223372036854774784;

/// Signed fixed-point coordinate/dimension in units of 1/64 logical point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pt64 {
pub raw: i64,
}
rt::shown_piece!(Pt64);
impl std::fmt::Display for Pt64 {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Pt64 {{ raw: {} }}", self.raw)
}
}
impl rt::Hash for Pt64 {
fn hash(&self) -> u64 {
(0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.raw)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

impl Pt64 {
/// Zero points (`0` raw units).
#[inline]
pub fn zero() -> Pt64 {
Pt64 { raw: 0 }
}
}

impl Pt64 {
/// Wraps a raw signed 1/64 pt count.
#[inline]
pub fn from_raw(raw: i64) -> Pt64 {
Pt64 { raw }
}
}

impl Pt64 {
/// Converts a whole number of logical points to exact 1/64 pt units.
#[inline]
pub fn from_pt(pt: i32) -> Pt64 {
Pt64 { raw: pt as i64 * PT64_SCALE }
}
}

impl Pt64 {
/// Quantizes `pt` to the nearest 1/64 pt unit (half away from zero).
/// `NaN` maps to `0`; `±Inf` and oversized values saturate to the fixed saturation bounds
/// shared with `ui.engine.units`.
pub fn from_f32(pt: f32) -> Pt64 {
if !(pt == pt) {
return Pt64 { raw: 0 };
}
let scaled: f64 = pt as f64 * 64.0;
let rounded: f64 = if scaled < 0.0 {
scaled - 0.5
} else {
scaled + 0.5
};
if rounded <= PT64_F64_MIN_BOUND {
Pt64 { raw: PT64_I64_MIN_SAT }
} else if rounded >= PT64_F64_MAX_BOUND {
Pt64 { raw: PT64_I64_MAX_SAT }
} else {
Pt64 { raw: rounded as i64 }
}
}
}

impl Pt64 {
/// Converts back to `f32` logical points.
#[inline]
pub fn to_f32(self) -> f32 {
self.raw as f32 / 64.0
}
}

impl Pt64 {
/// Converts back to `f64` logical points.
#[inline]
pub fn to_f64(self) -> f64 {
self.raw as f64 / 64.0
}
}
