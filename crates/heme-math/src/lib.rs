//! Floating-point math, bit-identical to the pinned Blood release on every platform.
//!
//! `std` calls the system's libm, whose last digit differs between systems and from Blood's.
//! Everything here is `+ - * /`, `sqrt` and bit operations, so one input has one answer. The
//! double-precision functions are at the root, the single-precision ones in [`single`], and those
//! that only `bjq` has, among them its own `cbrt` and `exp`, in [`jq`].
//!
//! Operations that IEEE 754 defines exactly (`sqrt`, `floor`, `round`, `mul_add`, …) are not here,
//! because the ones in `std` already give the same bits everywhere.
//!
//! Ported from Blood's `std/math` and `apps/bjq` (MIT License, Copyright (c) 2026 Anomaly), whose
//! argument reductions and coefficients derive in part from FDLIBM:
//!
//!   Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
//!   Developed at SunPro, a Sun Microsystems, Inc. business.
//!   Permission to use, copy, modify, and distribute this software is freely granted, provided
//!   that this notice is preserved.
//!

//! The operation order is significant. Do not simplify expressions here.
#![allow(
    clippy::excessive_precision,
    clippy::approx_constant,
    clippy::many_single_char_names,
    clippy::neg_cmp_op_on_partial_ord,
    clippy::eq_op,
    clippy::if_same_then_else,
    clippy::needless_return,
    clippy::manual_range_contains,
    clippy::collapsible_else_if
)]

mod atan;
mod exp;
pub mod jq;
pub mod single;
mod special;
mod trig;

pub use atan::{acos, asin, atan, atan2, hypot};
pub use exp::{cbrt, cosh, exp, exp2, expm1, ln, log1p, log2, log10, pow, sinh, tanh};
pub use special::{erf, erfc};
pub use trig::{cos, sin, sin_cos, tan};

pub(crate) const INF: u64 = 0x7ff0_0000_0000_0000;
pub(crate) const SIGN: u64 = 1 << 63;

pub(crate) fn two_sum64(a: f64, b: f64) -> (f64, f64) {
    let s: f64 = a + b;
    let v: f64 = s - a;
    (s, (a - (s - v)) + (b - v))
}

pub(crate) fn hi_word64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0xffff_ffff_0000_0000)
}

pub(crate) fn veltkamp_hi64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0xffff_ffff_f800_0000)
}
