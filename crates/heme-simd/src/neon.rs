//! AArch64: NEON is part of its baseline.
use crate::raw::{Raw, Two};
use std::arch::aarch64::*;

#[derive(Clone, Copy, Debug)]
pub struct R16(uint8x16_t);
pub type R32 = Two<R16>;

macro_rules! lanes {
    ($($name:ident($a:ident $(, $o:ident)*) = $body:expr;)*) => {$(
        #[inline(always)]
        fn $name(self $(, $o: R16)*) -> R16 {
            let R16($a) = self;
            $(let R16($o) = $o;)*
            // SAFETY: NEON is part of the aarch64 baseline, and only values are used.
            R16(unsafe { $body })
        }
    )*};
}

/// 16-bit lanes.
macro_rules! wide {
    ($f:ident, $a:ident, $b:ident) => {
        vreinterpretq_u8_s16($f(vreinterpretq_s16_u8($a), vreinterpretq_s16_u8($b)))
    };
}
macro_rules! words {
    ($f:ident, $a:expr, $b:expr) => {
        vreinterpretq_u8_u32($f(vreinterpretq_u32_u8($a), vreinterpretq_u32_u8($b)))
    };
}
macro_rules! wide_test {
    ($f:ident, $a:ident, $b:ident) => {
        vreinterpretq_u8_u16($f(vreinterpretq_s16_u8($a), vreinterpretq_s16_u8($b)))
    };
}

/// The weights of the lanes, so that adding neighbors gathers one bit of each.
#[inline(always)]
fn weights() -> uint8x16_t {
    const BITS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];
    // SAFETY: NEON is part of the aarch64 baseline, and `BITS` holds 16 bytes.
    unsafe { vld1q_u8(BITS.as_ptr()) }
}

impl Raw for R16 {
    const N: usize = 16;
    type Bytes = [u8; 16];
    const ZERO: [u8; 16] = [0; 16];

    #[inline(always)]
    unsafe fn load(p: *const u8) -> R16 {
        // SAFETY: the caller promises 16 readable bytes.
        R16(unsafe { vld1q_u8(p) })
    }
    #[inline(always)]
    unsafe fn store(self, p: *mut u8) {
        // SAFETY: the caller promises 16 writable bytes.
        unsafe { vst1q_u8(p, self.0) }
    }
    #[inline(always)]
    fn splat8(b: u8) -> R16 {
        // SAFETY: NEON is part of the aarch64 baseline.
        R16(unsafe { vdupq_n_u8(b) })
    }
    #[inline(always)]
    fn splat16(v: i16) -> R16 {
        // SAFETY: NEON is part of the aarch64 baseline.
        R16(unsafe { vreinterpretq_u8_s16(vdupq_n_s16(v)) })
    }
    #[inline(always)]
    fn splat32(v: u32) -> R16 {
        // SAFETY: NEON is part of the aarch64 baseline.
        R16(unsafe { vreinterpretq_u8_u32(vdupq_n_u32(v)) })
    }
    lanes! {
        and(a, b) = vandq_u8(a, b);
        or(a, b) = vorrq_u8(a, b);
        xor(a, b) = veorq_u8(a, b);
        and_not(a, b) = vbicq_u8(a, b);
        not(a) = vmvnq_u8(a);
        select(m, a, b) = vbslq_u8(m, a, b);
        add8(a, b) = vaddq_u8(a, b);
        sub8(a, b) = vsubq_u8(a, b);
        sat_add8(a, b) = vqaddq_u8(a, b);
        sat_sub8(a, b) = vqsubq_u8(a, b);
        min8(a, b) = vminq_u8(a, b);
        max8(a, b) = vmaxq_u8(a, b);
        eq8(a, b) = vceqq_u8(a, b);
        ge8(a, b) = vcgeq_u8(a, b);
        gt8(a, b) = vcgtq_u8(a, b);
        gt_i8(a, b) = vcgtq_s8(vreinterpretq_s8_u8(a), vreinterpretq_s8_u8(b));
        shr8_by(a, by) = vshlq_u8(a, vnegq_s8(vreinterpretq_s8_u8(by)));
        popcount8(a) = vcntq_u8(a);
        add16(a, b) = wide!(vaddq_s16, a, b);
        sub16(a, b) = wide!(vsubq_s16, a, b);
        mul16(a, b) = wide!(vmulq_s16, a, b);
        shr16_by(a, by) = vreinterpretq_u8_u16(vshlq_u16(
            vreinterpretq_u16_u8(a),
            vnegq_s16(vreinterpretq_s16_u8(by)),
        ));
        shl16_by(a, by) = vreinterpretq_u8_u16(vshlq_u16(
            vreinterpretq_u16_u8(a),
            vreinterpretq_s16_u8(by),
        ));
        madd16(a, b) = {
            let (a, b) = (vreinterpretq_s16_u8(a), vreinterpretq_s16_u8(b));
            let low = vmull_s16(vget_low_s16(a), vget_low_s16(b));
            vreinterpretq_u8_s32(vpaddq_s32(low, vmull_high_s16(a, b)))
        };
        min16(a, b) = wide!(vminq_s16, a, b);
        max16(a, b) = wide!(vmaxq_s16, a, b);
        eq16(a, b) = wide_test!(vceqq_s16, a, b);
        gt16(a, b) = wide_test!(vcgtq_s16, a, b);
        eq32(a, b) = vreinterpretq_u8_u32(vceqq_u32(vreinterpretq_u32_u8(a), vreinterpretq_u32_u8(b)));
        add32(a, b) = words!(vaddq_u32, a, b);
        sub32(a, b) = words!(vsubq_u32, a, b);
        mul32(a, b) = words!(vmulq_u32, a, b);
        shl32_by(a, by) = vreinterpretq_u8_u32(vshlq_u32(
            vreinterpretq_u32_u8(a),
            vreinterpretq_s32_u8(by),
        ));
        shr32_by(a, by) = vreinterpretq_u8_u32(vshlq_u32(
            vreinterpretq_u32_u8(a),
            vnegq_s32(vreinterpretq_s32_u8(by)),
        ));
        swizzle(t, i) = vqtbl1q_u8(t, i);
    }
    #[inline(always)]
    fn shr8<const K: i32>(self) -> R16 {
        // SAFETY: NEON is part of the aarch64 baseline.
        R16(unsafe { vshlq_u8(self.0, vdupq_n_s8(-K as i8)) })
    }
    #[inline(always)]
    fn alignr<const K: i32>(prev: R16, cur: R16) -> R16 {
        macro_rules! arms {
            ($($k:literal)*) => {
                match K {
                    0 => prev.0,
                    // SAFETY: NEON is part of the aarch64 baseline.
                    $($k => unsafe { vextq_u8::<$k>(prev.0, cur.0) },)*
                    _ => cur.0,
                }
            };
        }
        R16(arms!(1 2 3 4 5 6 7 8 9 10 11 12 13 14 15))
    }
    #[inline(always)]
    fn bits(self) -> u64 {
        // SAFETY: NEON is part of the aarch64 baseline.
        unsafe {
            let q = vandq_u8(self.0, weights());
            let q = vpaddq_u8(q, q);
            let q = vpaddq_u8(q, q);
            vgetq_lane_u16::<0>(vreinterpretq_u16_u8(vpaddq_u8(q, q))).into()
        }
    }
    #[inline(always)]
    fn bits32(self) -> u32 {
        const BITS: [u32; 4] = [1, 2, 4, 8];
        // SAFETY: NEON is part of the aarch64 baseline, and `BITS` holds 16 bytes.
        unsafe {
            vaddvq_u32(vandq_u32(
                vreinterpretq_u32_u8(self.0),
                vld1q_u32(BITS.as_ptr()),
            ))
        }
    }
    #[inline(always)]
    fn bits2(a: R16, b: R16) -> u64 {
        // SAFETY: NEON is part of the aarch64 baseline.
        unsafe {
            let w = weights();
            let q = vpaddq_u8(vandq_u8(a.0, w), vandq_u8(b.0, w));
            let q = vpaddq_u8(q, q);
            vgetq_lane_u32::<0>(vreinterpretq_u32_u8(vpaddq_u8(q, q))).into()
        }
    }
    #[inline(always)]
    fn bits4(v: [R16; 4]) -> u64 {
        // SAFETY: NEON is part of the aarch64 baseline.
        unsafe {
            let w = weights();
            let a = vpaddq_u8(vandq_u8(v[0].0, w), vandq_u8(v[1].0, w));
            let b = vpaddq_u8(vandq_u8(v[2].0, w), vandq_u8(v[3].0, w));
            let q = vpaddq_u8(a, b);
            vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(q, q)))
        }
    }
    /// Four bits of every lane are cheaper than one.
    #[inline(always)]
    fn first(self) -> usize {
        // SAFETY: NEON is part of the aarch64 baseline.
        let nibbles = unsafe {
            let n = vshrn_n_u16::<4>(vreinterpretq_u16_u8(self.0));
            vget_lane_u64::<0>(vreinterpret_u64_u8(n))
        };
        nibbles.trailing_zeros() as usize / 4
    }
    #[inline(always)]
    fn any(self) -> bool {
        // SAFETY: NEON is part of the aarch64 baseline.
        unsafe { vmaxvq_u8(self.0) != 0 }
    }
    #[inline(always)]
    fn any_high(self) -> bool {
        // SAFETY: NEON is part of the aarch64 baseline.
        unsafe { vmaxvq_u8(self.0) >= 0x80 }
    }
    #[inline(always)]
    fn all(self) -> bool {
        // SAFETY: NEON is part of the aarch64 baseline.
        unsafe { vminvq_u8(self.0) != 0 }
    }
    #[inline(always)]
    fn sum8(self) -> u64 {
        // SAFETY: NEON is part of the aarch64 baseline.
        unsafe { vaddlvq_u8(self.0) }.into()
    }
    #[inline(always)]
    fn sum32(self) -> u32 {
        // SAFETY: NEON is part of the aarch64 baseline.
        unsafe { vaddvq_u32(vreinterpretq_u32_u8(self.0)) }
    }
    #[inline(always)]
    fn count(self) -> usize {
        // A lane that is set counts as -1.
        // SAFETY: NEON is part of the aarch64 baseline.
        usize::from(unsafe { vaddvq_u8(self.0) }.wrapping_neg())
    }
    #[inline(always)]
    fn count2(a: R16, b: R16) -> usize {
        a.add8(b).count()
    }
    #[inline(always)]
    fn count4([a, b, c, d]: [R16; 4]) -> usize {
        a.add8(b).add8(c.add8(d)).count()
    }
}

/// Both registers, with `b` behind `a`.
#[inline(always)]
pub fn join(a: R16, b: R16) -> R32 {
    Two(a, b)
}

/// The first 16 bytes.
#[inline(always)]
pub fn low(v: R32) -> R16 {
    v.0
}

/// Eight bytes, and eight more behind them.
#[inline(always)]
pub fn halves(a: &[u8; 8], b: &[u8; 8]) -> R16 {
    // SAFETY: NEON is part of the aarch64 baseline, and both references have 8 bytes.
    R16(unsafe { vcombine_u8(vld1_u8(a.as_ptr()), vld1_u8(b.as_ptr())) })
}

/// Every byte in a lane of 16 bits.
#[inline(always)]
pub fn widen8(v: R16) -> R32 {
    // SAFETY: NEON is part of the aarch64 baseline.
    let (a, b) = unsafe { (vmovl_u8(vget_low_u8(v.0)), vmovl_high_u8(v.0)) };
    // SAFETY: as above.
    unsafe { Two(R16(vreinterpretq_u8_u16(a)), R16(vreinterpretq_u8_u16(b))) }
}

/// The mask of every byte as the mask of a lane of 16 bits.
#[inline(always)]
pub fn widen_mask8(v: R16) -> R32 {
    // SAFETY: NEON is part of the aarch64 baseline.
    unsafe { Two(R16(vzip1q_u8(v.0, v.0)), R16(vzip2q_u8(v.0, v.0))) }
}
