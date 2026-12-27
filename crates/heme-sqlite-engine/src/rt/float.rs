//! Decimal text to `f64`, as Blood's `std.num` reads it. Translated from `std/parse/float.blood` and
//! `std/parse/float_exact.blood`.
use super::ParseError;
use super::bytes::{load_u32_le, load_u64_le};
use super::num::mul_hi;
use heme_simd::{I16x8, I32x4, U8x16};

/// A decimal number: an optional sign, digits with an optional `.` (at least one digit on some
/// side), then an optional exponent (`e` or `E`, an optional sign, digits); or `inf`, `infinity`
/// or `nan` in any case. Gives the nearest `f64` (ties to even), and an infinity or zero out of
/// range, as in Rust. Uses 128-bit SIMD and SWAR scanning, exact integer/short-decimal hardware
/// conversion, and 128-bit Eisel-Lemire for `<= 19` significant digits before falling back to
/// `parse_f64_general`.
#[inline]
pub fn parse_f64_bytes(bytes: &[u8]) -> Result<f64, ParseError> {
    let len: u64 = bytes.len() as u64;
    if len == 0 {
        return Err(ParseError::Malformed);
    }
    let b0: u8 = bytes[0];
    let neg: bool = b0 == b'-';
    let start: u64 = if neg || b0 == b'+' { 1 } else { 0 };
    let sb: u64 = (if neg { 1 } else { 0 }) << 63u64;
    let rem: u64 = len.wrapping_sub(start);
    let mut w: u64;
    let mut i: u64;
    let mut exp: i64 = 0;
    if rem >= 16 {
        let d4: u32 = load_u32_le(bytes, start) ^ 0x3030_3030;
        let bad4: u32 = swar4_non_dec(d4);
        if bad4 == 0 {
            if rem == 16 {
                let d16: U8x16 = U8x16::load(bytes, start as usize) ^ U8x16::splat(48);
                if !d16.gt(U8x16::splat(9u8)).any() {
                    // 16 digits (`< 10^16 < 2^63`): signed `i64 -> f64` rounds once to nearest-even.
                    return Ok(f64::from_bits(
                        (simd16_dec(d16) as i64 as f64).to_bits() | sb,
                    ));
                }
            }
            return parse_f64_long_int(bytes, start, 0, false);
        }
        let tz4: u32 = bad4.trailing_zeros() as u32 & 24;
        if tz4 != 0 && (d4.wrapping_shr(tz4) & 255) == 0x1e {
            w = swar4_dec(d4 << (32u32.wrapping_sub(tz4) & 31));
            let frac_start: u64 = start.wrapping_add((tz4 >> 3u32) as u64).wrapping_add(1);
            let rem_f: u64 = len.wrapping_sub(frac_start);
            // `rem >= 16` and `tz4 >> 3 <= 3`, so `len >= 16` and `rem_f >= 12`.
            if rem_f < 16 {
                let raw16: U8x16 =
                    U8x16::load(bytes, len.wrapping_sub(16) as usize) ^ U8x16::splat(48);
                let d16: U8x16 = raw16 & U8x16::load(&SIMD_DEC_MASK[..32], rem_f as usize);
                if d16.gt(U8x16::splat(9u8)).any() {
                    return parse_f64_long_int(bytes, frac_start.wrapping_sub(1), w, true);
                }
                w = w
                    .wrapping_mul(POW10_16[(rem_f & 15) as usize])
                    .wrapping_add(simd16_dec(d16));
                return f64_from_parts(bytes, w, 0i64.wrapping_sub(rem_f as i64), sb);
            }
            let d16: U8x16 = U8x16::load(bytes, frac_start as usize) ^ U8x16::splat(48);
            let bad_m: u32 = d16.gt(U8x16::splat(9u8)).bitmask();
            if bad_m == 0 {
                w = w
                    .wrapping_mul(10000000000000000)
                    .wrapping_add(simd16_dec(d16));
                i = frac_start.wrapping_add(16);
                if i < len {
                    if w == 0 {
                        return parse_f64_trunc(bytes, i, 0, -16, true);
                    }
                    if w < 1000000000000000000 {
                        let d17: u8 = bytes[i as usize].wrapping_sub(48);
                        if d17 <= 9 {
                            w = w.wrapping_mul(10).wrapping_add(d17 as u64);
                            i = i.wrapping_add(1);
                            if i < len && w < 1000000000000000000 {
                                let d18: u8 = bytes[i as usize].wrapping_sub(48);
                                if d18 <= 9 {
                                    w = w.wrapping_mul(10).wrapping_add(d18 as u64);
                                    i = i.wrapping_add(1);
                                }
                            }
                        }
                    }
                    if i < len && bytes[i as usize].wrapping_sub(48) <= 9 {
                        return parse_f64_trunc(
                            bytes,
                            i,
                            w,
                            0i64.wrapping_sub(i.wrapping_sub(frac_start) as i64),
                            true,
                        );
                    }
                }
            } else {
                let kf: u64 = (bad_m.trailing_zeros() as u32 & 15) as u64;
                if kf != 0 {
                    w = w
                        .wrapping_mul(POW10_16[(kf & 15) as usize])
                        .wrapping_add(simd16_dec(
                            d16.swizzle(U8x16::load(&SIMD_DEC_SHUF[..32], kf as usize)),
                        ));
                }
                i = frac_start.wrapping_add(kf);
            }
            exp = 0i64.wrapping_sub(i.wrapping_sub(frac_start) as i64);
        } else if tz4 != 0 {
            w = swar4_dec(d4 << (32u32.wrapping_sub(tz4) & 31));
            i = start.wrapping_add((tz4 >> 3u32) as u64);
        } else {
            return parse_f64_fallback(bytes);
        }
    } else if rem >= 8 {
        let d0: u64 = load_u64_le(bytes, start) ^ 0x3030_3030_3030_3030;
        let bad0: u64 = swar8_non_dec(d0);
        if bad0 != 0 {
            let tz: u64 = bad0.trailing_zeros() as u64 & 56;
            let dot_lane: u64 = tz >> 3u64;
            if (d0.wrapping_shr(tz as u32) & 255) == 0x1e {
                // `0x1e + 0x06 = 0x24` does not carry into the next lane, so `bad0 & hi_mask`
                // preserves the exact non-digit mask for all lanes strictly after `.`.
                // `0x1e + 0x06 = 0x24` does not carry into the next lane, so `bad0 & hi_mask`
                // preserves the exact non-digit mask for all lanes strictly after `.`.
                let hi_mask: u64 = 0xFFFF_FFFF_FFFF_FF00u64.wrapping_shl(tz as u32);
                let packed0: u64 =
                    ((d0 & 1u64.wrapping_shl(tz as u32).wrapping_sub(1)) << 8u64) | (d0 & hi_mask);
                let bad0b: u64 = bad0 & hi_mask;
                let frac_start: u64 = start.wrapping_add(dot_lane).wrapping_add(1);
                if bad0b == 0 {
                    w = swar8_dec(packed0);
                    if rem == 8 {
                        let mag: f64 =
                            w as i64 as f64 / POW10_F64[(7u64.wrapping_sub(dot_lane) & 7) as usize];
                        return Ok(f64::from_bits(mag.to_bits() | sb));
                    }
                    let (wt, it, _): (u64, u64, bool) =
                        f64_tail_digits(bytes, start.wrapping_add(8), len, w);
                    w = wt;
                    i = it;
                    if i == len {
                        // `rem in 9..=15` with `.` => at most 14 digits (`< 2^53`) and `<= 14` frac digits.
                        let mag: f64 = w as i64 as f64
                            / POW10_F64[(len.wrapping_sub(frac_start) & 15) as usize];
                        return Ok(f64::from_bits(mag.to_bits() | sb));
                    }
                    exp = 0i64.wrapping_sub(i.wrapping_sub(frac_start) as i64);
                } else {
                    let elane: u64 = (bad0b.trailing_zeros() as u64 >> 3u64) & 7;
                    if elane <= dot_lane.wrapping_add(1) && dot_lane == 0 {
                        return parse_f64_fallback(bytes);
                    }
                    w = swar8_dec(packed0 << ((8u64.wrapping_sub(elane) << 3u64) & 63));
                    i = start.wrapping_add(elane);
                    exp = 0i64.wrapping_sub(elane.wrapping_sub(dot_lane).wrapping_sub(1) as i64);
                }
            } else {
                if dot_lane == 0 {
                    return parse_f64_fallback(bytes);
                }
                w = swar8_dec(d0 << ((8u64.wrapping_sub(dot_lane) << 3u64) & 63));
                i = start.wrapping_add(dot_lane);
            }
        } else {
            let w0: u64 = swar8_dec(d0);
            if rem == 8 {
                return Ok(f64::from_bits((w0 as i64 as f64).to_bits() | sb));
            }
            let (wt, it, dot): (u64, u64, bool) =
                f64_tail_digits(bytes, start.wrapping_add(8), len, w0);
            if dot {
                return parse_f64_long_int(bytes, it, wt, true);
            }
            if it == len {
                return Ok(f64::from_bits((wt as i64 as f64).to_bits() | sb));
            }
            w = wt;
            i = it;
        }
    } else if rem >= 4 {
        let sh: u64 = 8u64.wrapping_sub(rem) << 3u64;
        let dlo: u64 = (load_u32_le(bytes, start) as u64 ^ 0x3030_3030).wrapping_shl(sh as u32);
        let dhi: u64 = (load_u32_le(bytes, len.wrapping_sub(4)) as u64 ^ 0x3030_3030) << 32u64;
        let d8: u64 = (dlo & 0x0000_0000_FFFF_FFFF) | dhi;
        let bad: u64 = swar8_non_dec(d8);
        if bad == 0 {
            return Ok(f64::from_bits((swar8_dec(d8) as i64 as f64).to_bits() | sb));
        }
        let tz: u64 = bad.trailing_zeros() as u64 & 56;
        let base: u64 = 8u64.wrapping_sub(rem);
        if (d8.wrapping_shr(tz as u32) & 255) == 0x1e {
            let dot_lane: u64 = tz >> 3u64;
            let hi_mask: u64 = 0xFFFF_FFFF_FFFF_FF00u64.wrapping_shl(tz as u32);
            let packed: u64 =
                ((d8 & 1u64.wrapping_shl(tz as u32).wrapping_sub(1)) << 8u64) | (d8 & hi_mask);
            let bad2: u64 = bad & hi_mask;
            if bad2 == 0 {
                let mag: f64 = swar8_dec(packed) as i64 as f64
                    / POW10_F64[(7u64.wrapping_sub(dot_lane) & 7) as usize];
                return Ok(f64::from_bits(mag.to_bits() | sb));
            }
            let elane: u64 = (bad2.trailing_zeros() as u64 >> 3u64) & 7;
            if elane <= dot_lane.wrapping_add(1) && dot_lane <= base {
                return parse_f64_fallback(bytes);
            }
            w = swar8_dec(packed << ((8u64.wrapping_sub(elane) << 3u64) & 63));
            i = start.wrapping_add(elane).wrapping_sub(base);
            exp = 0i64.wrapping_sub(elane.wrapping_sub(dot_lane).wrapping_sub(1) as i64);
        } else {
            let lane: u64 = tz >> 3u64;
            if lane <= base {
                return parse_f64_fallback(bytes);
            }
            w = swar8_dec(d8 << ((8u64.wrapping_sub(lane) << 3u64) & 63));
            i = start.wrapping_add(lane).wrapping_sub(base);
        }
    } else {
        return parse_f64_tiny(bytes, start, sb);
    }
    if i < len {
        exp = f64_scan_exp(bytes, i, exp)?;
    }
    f64_from_parts(bytes, w, exp, sb)
}
#[inline(always)]
fn swar4_non_dec(d: u32) -> u32 {
    (d | d.wrapping_add(0x0606_0606)) & 0xF0F0_F0F0
}
/// Parses 16 decimal digits (`0..=9` in each lane) into an exact `u64` in `0..10^16` using pure
/// 128-bit SIMD (no `%ymm` / `vzeroupper`): pairs -> 4-digit chunks -> 8-digit chunks -> `u64`.
#[inline(always)]
fn simd16_dec(d: U8x16) -> u64 {
    let ev: I16x8 = I16x8::from_array([
        d.to_array()[0] as i16,
        d.to_array()[2] as i16,
        d.to_array()[4] as i16,
        d.to_array()[6] as i16,
        d.to_array()[8] as i16,
        d.to_array()[10] as i16,
        d.to_array()[12] as i16,
        d.to_array()[14] as i16,
    ]);
    let od: I16x8 = I16x8::from_array([
        d.to_array()[1] as i16,
        d.to_array()[3] as i16,
        d.to_array()[5] as i16,
        d.to_array()[7] as i16,
        d.to_array()[9] as i16,
        d.to_array()[11] as i16,
        d.to_array()[13] as i16,
        d.to_array()[15] as i16,
    ]);
    let p8: I16x8 = ev * I16x8::splat(10) + od;
    let q4: I32x4 = p8.madd(I16x8::from_array([100, 1, 100, 1, 100, 1, 100, 1]));
    let r2: I32x4 = I16x8::from_array([
        q4.to_array()[0] as i16,
        q4.to_array()[1] as i16,
        q4.to_array()[2] as i16,
        q4.to_array()[3] as i16,
        0,
        0,
        0,
        0,
    ])
    .madd(I16x8::from_array([10000, 1, 10000, 1, 0, 0, 0, 0]));
    (r2.to_array()[0] as u32 as u64)
        .wrapping_mul(100000000)
        .wrapping_add(r2.to_array()[1] as u32 as u64)
}
/// Continues scanning a long literal whose prefix didn't take the 1..3-int dot fast path
/// (4+ leading integer digits or a dot after 8+ digits). `len >= 8`; when `at_dot` is true,
/// `from` points to `.`.
#[cold]
fn parse_f64_long_int(bytes: &[u8], from: u64, w0: u64, at_dot: bool) -> Result<f64, ParseError> {
    let len: u64 = bytes.len() as u64;
    let sb: u64 = (if len > 0 && bytes[0] == b'-' { 1 } else { 0 }) << 63u64;
    let mut w: u64 = w0;
    let mut i: u64 = from;
    let mut dot: bool = at_dot;
    if !dot {
        let (done, wi, ii, di): (bool, u64, u64, bool) = f64_scan_digits(bytes, i, len, w);
        if done {
            return parse_f64_trunc(bytes, ii, wi, 0, false);
        }
        w = wi;
        i = ii;
        dot = di;
    }
    let mut exp: i64 = 0;
    if dot {
        let frac_start: u64 = i.wrapping_add(1);
        let (fdone, wf, fi, _): (bool, u64, u64, bool) = f64_scan_digits(bytes, frac_start, len, w);
        if fdone {
            return parse_f64_trunc(
                bytes,
                fi,
                wf,
                0i64.wrapping_sub(fi.wrapping_sub(frac_start) as i64),
                true,
            );
        }
        w = wf;
        i = fi;
        exp = 0i64.wrapping_sub(fi.wrapping_sub(frac_start) as i64);
    }
    if i < len {
        exp = f64_scan_exp(bytes, i, exp)?;
    }
    f64_from_parts(bytes, w, exp, sb)
}
#[inline(always)]
fn swar4_dec(d: u32) -> u64 {
    let a1: u32 = (d.wrapping_mul(2561) >> 8u32) & 0x00FF_00FF;
    (a1.wrapping_mul(6553601) >> 16u32) as u64
}
/// Mask keeping the rightmost `k` (`1..=15`) lanes of a `u8x16` when 16 bytes are loaded at `k`.
const SIMD_DEC_MASK: [u8; 32] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255,
];

/// Exact powers of ten `10^0..=10^15` as `u64` (16 entries so `& 15` is statically in bounds).
const POW10_16: [u64; 16] = [
    1,
    10,
    100,
    1000,
    10000,
    100000,
    1000000,
    10000000,
    100000000,
    1000000000,
    10000000000,
    100000000000,
    1000000000000,
    10000000000000,
    100000000000000,
    1000000000000000,
];

/// The value of scanned digits `w` scaled by `10^exp`: zero, then 128-bit Eisel-Lemire, handing
/// the literal to `parse_f64_general` when the rounding is inexact. `bytes` is the whole literal
/// (re-read only on that fallback). Internal to `std`: also called by `std.json.Doc`'s single-pass
/// number scanner.
#[inline(always)]
fn f64_from_parts(bytes: &[u8], w: u64, exp: i64, sign_bit: u64) -> Result<f64, ParseError> {
    if w == 0 {
        return Ok(f64::from_bits(sign_bit));
    }
    // Eisel-Lemire 128-bit fast path (exact round-to-nearest-even for q in -342..=308, w < 10^19).
    let idx: u64 = exp.wrapping_add(342) as u64;
    if idx > 650 {
        return Ok(f64::from_bits(if exp < -342 {
            sign_bit
        } else {
            sign_bit | F64_INF_BITS
        }));
    }
    let lz: u64 = w.leading_zeros() as u64;
    let wn: u64 = w << (lz & 63);
    let hi: u64 = POW5_HI[idx as usize];
    let mut upper: u64 = mul_hi(wn, hi);
    let mut lower: u64 = wn.wrapping_mul(hi);
    if (upper & 0x1ff) == 0x1ff {
        let mid: u64 = f64_stage2_mid(wn, idx);
        let lower2: u64 = lower.wrapping_add(mid);
        if lower2 < lower {
            upper = upper.wrapping_add(1);
        }
        lower = lower2;
        if lower == 0xFFFF_FFFF_FFFF_FFFF && (upper & 0x1ff) == 0x1ff {
            return parse_f64_fallback(bytes);
        }
    }
    let upperbit: u64 = upper >> 63u64;
    let shift: u64 = 9u64.wrapping_add(upperbit);
    // floor(exp * log2(10)) + 1085 = (217706 * exp + (1085 << 16)) >> 16 for exp in -342..=308.
    let be_m1: u64 = ((217706i64.wrapping_mul(exp).wrapping_add(71106560) >> 16i64) as u64)
        .wrapping_add(upperbit)
        .wrapping_sub(lz);
    if be_m1 >= 2046 {
        return f64_eisel_edge(bytes, upper, lower, be_m1, sign_bit);
    }
    let m54: u64 = upper >> (shift & 63);
    if lower == 0 && (m54 & 3) == 1 && (upper & (1u64 << (shift & 63)).wrapping_sub(1)) == 0 {
        return parse_f64_fallback(bytes);
    }
    Ok(f64::from_bits(
        sign_bit | (be_m1 << 52u64).wrapping_add(m54.wrapping_add(1) >> 1u64),
    ))
}
/// Continues scanning a long or truncated mantissa (`w0 < 10^19`, with `w0 >= 10^18` unless
/// `dot0` is true) without rescanning from byte 0: skips leading-zero chunks when `w0 == 0`, fills
/// `w` up to `10^18`, then resolves via truncated Eisel-Lemire or trailing-zero Clinger before
/// `exact_f64`. Takes 5 params (6 GPRs) so callers need no stack spill.
#[cold]
fn parse_f64_trunc(
    bytes: &[u8],
    from: u64,
    w0: u64,
    exp0: i64,
    dot0: bool,
) -> Result<f64, ParseError> {
    let sign_bit: u64 = (if !bytes.is_empty() && bytes[0] == b'-' {
        1
    } else {
        0
    }) << 63u64;
    let len: u64 = bytes.len() as u64;
    let mut i: u64 = from;
    let mut w: u64 = w0;
    let mut exp: i64 = exp0;
    let mut seen_dot: bool = dot0;
    if w == 0 && len >= 8 {
        let lim8: u64 = len.wrapping_sub(8);
        while i <= lim8 && load_u64_le(bytes, i) == 0x3030_3030_3030_3030 {
            i = i.wrapping_add(8);
            if seen_dot {
                exp = exp.wrapping_sub(8);
            }
        }
    }
    if w < 1000000000000000000 {
        while i < len && w < 1000000000000000000 {
            let d: u8 = bytes[i as usize].wrapping_sub(48);
            if d > 9 {
                break;
            }
            w = w.wrapping_mul(10).wrapping_add(d as u64);
            if seen_dot {
                exp = exp.wrapping_sub(1);
            }
            i = i.wrapping_add(1);
        }
        if i >= len || bytes[i as usize].wrapping_sub(48) > 9 {
            if i < len {
                exp = f64_scan_exp(bytes, i, exp)?;
            }
            return f64_from_parts(bytes, w, exp, sign_bit);
        }
    }
    let tail_from: u64 = i;
    let mut dropped: bool = false;
    while i < len {
        if len.wrapping_sub(i) >= 16 {
            let dv: U8x16 = U8x16::load(bytes, i as usize) ^ U8x16::splat(48);
            if dv.le(U8x16::splat(9u8)).all() {
                if !dropped && (!dv.eq(U8x16::splat(0u8))).any() {
                    dropped = true;
                }
                if !seen_dot {
                    exp = exp.wrapping_add(16);
                }
                i = i.wrapping_add(16);
                continue;
            }
        }
        if len.wrapping_sub(i) >= 8 {
            let dw: u64 = load_u64_le(bytes, i) ^ 0x3030_3030_3030_3030;
            if swar8_non_dec(dw) == 0 {
                if dw != 0 {
                    dropped = true;
                }
                if !seen_dot {
                    exp = exp.wrapping_add(8);
                }
                i = i.wrapping_add(8);
                continue;
            }
        }
        let b: u8 = bytes[i as usize];
        let d: u8 = b.wrapping_sub(48);
        if d <= 9 {
            if d != 0 {
                dropped = true;
            }
            if !seen_dot {
                exp = exp.wrapping_add(1);
            }
            i = i.wrapping_add(1);
        } else if b == b'.' && !seen_dot {
            seen_dot = true;
            i = i.wrapping_add(1);
        } else {
            break;
        }
    }
    let mant_end: u64 = i;
    if i < len {
        exp = f64_scan_exp(bytes, i, exp)?;
    }
    let b1: u64 = f64_try_eisel_bits(w, exp, 0);
    if b1 != 0xFFFF_FFFF_FFFF_FFFF {
        if !dropped {
            return Ok(f64::from_bits(sign_bit | b1));
        }
        let b2: u64 = f64_try_eisel_bits(w.wrapping_add(1), exp, 0);
        if b1 == b2 {
            return Ok(f64::from_bits(sign_bit | b1));
        }
        if b2 == b1.wrapping_add(1) {
            return Ok(f64::from_bits(
                sign_bit | exact_f64_trunc_mid(bytes, tail_from, mant_end, w, exp, b1),
            ));
        }
    } else if !dropped {
        let mut wt: u64 = w;
        while wt % 10000 == 0 {
            wt /= 10000;
            exp = exp.wrapping_add(4);
        }
        while wt % 10 == 0 {
            wt /= 10;
            exp = exp.wrapping_add(1);
        }
        if wt <= 9007199254740992 && (exp.wrapping_add(22) as u64) <= 44 {
            let x: f64 = wt as i64 as f64;
            let mag: f64 = if exp >= 0 {
                x * POW10_F64[exp as u64 as usize]
            } else {
                x / POW10_F64[0i64.wrapping_sub(exp) as u64 as usize]
            };
            return Ok(f64::from_bits(mag.to_bits() | sign_bit));
        }
    }
    parse_f64_fallback(bytes)
}
/// Right-aligns `k` (`1..=15`) leading bytes of a `u8x16` into its top `k` lanes (zero-filling
/// leading lanes) when 16 bytes are loaded starting at `k`.
const SIMD_DEC_SHUF: [u8; 32] = [
    128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 0, 1, 2, 3, 4,
    5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
];

/// Cold wrapper keeping `inf`/`infinity`/`nan` and `parse_f64_general` out of `parse_f64_bytes`.
#[cold]
fn parse_f64_fallback(bytes: &[u8]) -> Result<f64, ParseError> {
    let len: u64 = bytes.len() as u64;
    if len == 0 {
        return Err(ParseError::Malformed);
    }
    let b0: u8 = bytes[0];
    let neg: bool = b0 == b'-';
    let start: u64 = if neg || b0 == b'+' { 1 } else { 0 };
    if start < len {
        let rem: u64 = len.wrapping_sub(start);
        if rem == 3 {
            let s0: u8 = bytes[start as usize] | 32;
            let s1: u8 = bytes[start.wrapping_add(1) as usize] | 32;
            let s2: u8 = bytes[start.wrapping_add(2) as usize] | 32;
            if s0 == 105 && s1 == 110 && s2 == 102 {
                return Ok(f64::from_bits(if neg {
                    0xFFF0_0000_0000_0000
                } else {
                    F64_INF_BITS
                }));
            }
            if s0 == 110 && s1 == 97 && s2 == 110 {
                return Ok(f64::NAN);
            }
        } else if rem == 8
            && (load_u64_le(bytes, start) | 0x2020_2020_2020_2020) == 0x7974_696e_6966_6e69
        {
            return Ok(f64::from_bits(if neg {
                0xFFF0_0000_0000_0000
            } else {
                F64_INF_BITS
            }));
        }
    }
    parse_f64_general(bytes, start, if neg { -1.0 } else { 1.0 })
}
#[inline(always)]
fn swar8_non_dec(d: u64) -> u64 {
    (d | d.wrapping_add(0x0606_0606_0606_0606)) & 0xF0F0_F0F0_F0F0_F0F0
}
#[inline(always)]
fn swar8_dec(d: u64) -> u64 {
    let a1: u64 = (d.wrapping_mul(2561) >> 8u64) & 0x00FF_00FF_00FF_00FF;
    let a2: u64 = a1.wrapping_mul(6553601) >> 16u64;
    (a2 & 0xFFFF).wrapping_mul(10000).wrapping_add(a2 >> 32u64)
}
/// Exact powers of ten 10^0..10^22 as `f64`.
const POW10_F64: [f64; 23] = [
    1.0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16,
    1e17, 1e18, 1e19, 1e20, 1e21, 1e22,
];

/// Consumes `rem` (`1..=7`) trailing bytes starting at `from` from `bytes` (`len >= 8`) via an
/// overlapping load at `len - 8`, returning `(w, next_at, stopped_at_dot)`.
#[inline(always)]
fn f64_tail_digits(bytes: &[u8], from: u64, len: u64, w0: u64) -> (u64, u64, bool) {
    let rem: u64 = len.wrapping_sub(from);
    let sh: u64 = (8u64.wrapping_sub(rem) << 3u64) & 63;
    let raw: u64 = load_u64_le(bytes, len.wrapping_sub(8)) ^ 0x3030_3030_3030_3030;
    let dt: u64 = raw.wrapping_shr(sh as u32).wrapping_shl(sh as u32);
    let bad: u64 = swar8_non_dec(dt);
    if bad == 0 {
        return (
            w0.wrapping_mul(POW10_U64[(rem & 7) as usize])
                .wrapping_add(swar8_dec(dt)),
            len,
            false,
        );
    }
    let elane: u64 = (bad.trailing_zeros() as u64 >> 3u64) & 7;
    let kt: u64 = elane.wrapping_add(rem).wrapping_sub(8) & 7;
    let mut w: u64 = w0;
    let mut i: u64 = from;
    if kt != 0 {
        w = w
            .wrapping_mul(POW10_U64[kt as usize])
            .wrapping_add(swar8_dec(dt << ((8u64.wrapping_sub(elane) << 3u64) & 63)));
        i = i.wrapping_add(kt);
    }
    let dot: bool = ((dt >> ((elane << 3u64) & 63)) & 255) == 0x1e;
    (w, i, dot)
}
/// Parses a short literal with `rem = len - start` in `0..=3`.
#[inline(always)]
fn parse_f64_tiny(bytes: &[u8], start: u64, sb: u64) -> Result<f64, ParseError> {
    let len: u64 = bytes.len() as u64;
    if start >= len {
        return Err(ParseError::Malformed);
    }
    let c0: u8 = bytes[start as usize].wrapping_sub(48);
    if c0 > 9 {
        return parse_f64_fallback(bytes);
    }
    let mut w: u64 = c0 as u64;
    let i1: u64 = start.wrapping_add(1);
    if i1 < len {
        let b1: u8 = bytes[i1 as usize];
        let d1: u8 = b1.wrapping_sub(48);
        if d1 <= 9 {
            w = w.wrapping_mul(10).wrapping_add(d1 as u64);
            let i2: u64 = i1.wrapping_add(1);
            if i2 < len {
                let b2: u8 = bytes[i2 as usize];
                let d2: u8 = b2.wrapping_sub(48);
                if d2 <= 9 {
                    w = w.wrapping_mul(10).wrapping_add(d2 as u64);
                } else if b2 != b'.' {
                    return parse_f64_fallback(bytes);
                }
            }
        } else if b1 == b'.' {
            let i2: u64 = i1.wrapping_add(1);
            if i2 < len {
                let d2: u8 = bytes[i2 as usize].wrapping_sub(48);
                if d2 > 9 {
                    return parse_f64_fallback(bytes);
                }
                let mag: f64 = w.wrapping_mul(10).wrapping_add(d2 as u64) as i64 as f64 / 10.0;
                return Ok(f64::from_bits(mag.to_bits() | sb));
            }
        } else if (b1 | 32) == b'e' && i1.wrapping_add(1) < len {
            let d2: u8 = bytes[i1.wrapping_add(1) as usize].wrapping_sub(48);
            if d2 > 9 {
                return parse_f64_fallback(bytes);
            }
            let mag: f64 = w as i64 as f64 * POW10_F64[(d2 as u64 & 15) as usize];
            return Ok(f64::from_bits(mag.to_bits() | sb));
        } else {
            return parse_f64_fallback(bytes);
        }
    }
    Ok(f64::from_bits((w as i64 as f64).to_bits() | sb))
}
/// The optional exponent of a literal at byte `from`: `e` or `E`, an optional sign, then one or
/// more digits (saturating at `10^12`), added to `exp`. Handles 1..=4 exponent digits branchlessly
/// via an overlapping `u32` load when `len >= 4`.
#[inline(always)]
fn f64_scan_exp(bytes: &[u8], from: u64, exp: i64) -> Result<i64, ParseError> {
    let len: u64 = bytes.len() as u64;
    if from >= len {
        return Err(ParseError::Malformed);
    }
    if (bytes[from as usize] | 32) != b'e' {
        return Err(ParseError::Malformed);
    }
    let j0: u64 = from.wrapping_add(1);
    if j0 >= len {
        return Err(ParseError::Malformed);
    }
    let eb: u8 = bytes[j0 as usize];
    let eneg: bool = eb == b'-';
    let j: u64 = j0.wrapping_add(if eneg || eb == b'+' { 1 } else { 0 });
    if j >= len {
        return Err(ParseError::Malformed);
    }
    let rem_e: u64 = len.wrapping_sub(j);
    if len >= 4 && rem_e <= 4 {
        let sh: u32 = (4u64.wrapping_sub(rem_e) << 3u64) as u32 & 31;
        let de: u32 = (load_u32_le(bytes, len.wrapping_sub(4)) ^ 0x3030_3030)
            .wrapping_shr(sh)
            .wrapping_shl(sh);
        if swar4_non_dec(de) != 0 {
            return f64_scan_exp_long(bytes, j, 0, eneg);
        }
        let ev: i64 = swar4_dec(de) as i64;
        return Ok(exp.wrapping_add(if eneg { 0i64.wrapping_sub(ev) } else { ev }));
    }
    let d0: u8 = bytes[j as usize].wrapping_sub(48);
    if d0 > 9 {
        return Err(ParseError::Malformed);
    }
    if rem_e == 1 {
        let ev: i64 = d0 as i64;
        return Ok(exp.wrapping_add(if eneg { 0i64.wrapping_sub(ev) } else { ev }));
    }
    Ok(exp.wrapping_add(f64_scan_exp_long(
        bytes,
        j.wrapping_add(1),
        d0 as i64,
        eneg,
    )?))
}
/// Scans decimal digits starting at `from` in `bytes` (`len >= 8`) using 8-byte SWAR chunks while
/// `w < 10^11` (skipping all-zero 8-byte chunks without multiplying when `w == 0`), then an
/// overlapping 8-byte tail or byte loop. Returns `(overflowed, w, at, stopped_at_dot)`.
#[inline(always)]
fn f64_scan_digits(bytes: &[u8], from: u64, len: u64, w0: u64) -> (bool, u64, u64, bool) {
    let mut i: u64 = from;
    let mut w: u64 = w0;
    let lim8: u64 = len.wrapping_sub(8);
    while i <= lim8 && w < 100000000000 {
        let di: u64 = load_u64_le(bytes, i) ^ 0x3030_3030_3030_3030;
        let badi: u64 = swar8_non_dec(di);
        if badi == 0 {
            if w == 0 && di == 0 {
                i = i.wrapping_add(8);
            } else {
                w = w.wrapping_mul(100000000).wrapping_add(swar8_dec(di));
                i = i.wrapping_add(8);
            }
        } else {
            let ki: u64 = (badi.trailing_zeros() as u64 >> 3u64) & 7;
            if ki != 0 {
                w = w
                    .wrapping_mul(POW10_U64[ki as usize])
                    .wrapping_add(swar8_dec(di << ((8u64.wrapping_sub(ki) << 3u64) & 63)));
                i = i.wrapping_add(ki);
            }
            return (false, w, i, ((di >> ((ki << 3u64) & 63)) & 255) == 0x1e);
        }
    }
    if i < len {
        let rem: u64 = len.wrapping_sub(i);
        if rem < 8 && w < MAX_W_TAIL[(rem & 7) as usize] {
            let (wt, it, dot): (u64, u64, bool) = f64_tail_digits(bytes, i, len, w);
            return (false, wt, it, dot);
        }
        while i < len {
            let d: u8 = bytes[i as usize].wrapping_sub(48);
            if d > 9 {
                break;
            }
            if w >= 1000000000000000000 {
                return (true, w, i, false);
            }
            w = w.wrapping_mul(10).wrapping_add(d as u64);
            i = i.wrapping_add(1);
        }
        return (false, w, i, i < len && bytes[i as usize] == b'.');
    }
    (false, w, i, false)
}
const F64_INF_BITS: u64 = 0x7FF0_0000_0000_0000;

/// High 64 bits of normalized `5^q * 2^(127 - floor(q * log2(5)))` for `q in -342..=326`
/// (669 entries, MSB bit 63 always set; identical for `floor` and `ceil` across the full range).
/// Split from `POW5_LO_CEIL` so x86-64/arm64 index at stride 8 with zero shift and stage-1
/// Eisel-Lemire packs 8 entries per 64-byte cache line.
const POW5_HI: [u64; 669] = [
    0xeef453d6923bd65a,
    0x9558b4661b6565f8,
    0xbaaee17fa23ebf76,
    0xe95a99df8ace6f53,
    0x91d8a02bb6c10594,
    0xb64ec836a47146f9,
    0xe3e27a444d8d98b7,
    0x8e6d8c6ab0787f72,
    0xb208ef855c969f4f,
    0xde8b2b66b3bc4723,
    0x8b16fb203055ac76,
    0xaddcb9e83c6b1793,
    0xd953e8624b85dd78,
    0x87d4713d6f33aa6b,
    0xa9c98d8ccb009506,
    0xd43bf0effdc0ba48,
    0x84a57695fe98746d,
    0xa5ced43b7e3e9188,
    0xcf42894a5dce35ea,
    0x818995ce7aa0e1b2,
    0xa1ebfb4219491a1f,
    0xca66fa129f9b60a6,
    0xfd00b897478238d0,
    0x9e20735e8cb16382,
    0xc5a890362fddbc62,
    0xf712b443bbd52b7b,
    0x9a6bb0aa55653b2d,
    0xc1069cd4eabe89f8,
    0xf148440a256e2c76,
    0x96cd2a865764dbca,
    0xbc807527ed3e12bc,
    0xeba09271e88d976b,
    0x93445b8731587ea3,
    0xb8157268fdae9e4c,
    0xe61acf033d1a45df,
    0x8fd0c16206306bab,
    0xb3c4f1ba87bc8696,
    0xe0b62e2929aba83c,
    0x8c71dcd9ba0b4925,
    0xaf8e5410288e1b6f,
    0xdb71e91432b1a24a,
    0x892731ac9faf056e,
    0xab70fe17c79ac6ca,
    0xd64d3d9db981787d,
    0x85f0468293f0eb4e,
    0xa76c582338ed2621,
    0xd1476e2c07286faa,
    0x82cca4db847945ca,
    0xa37fce126597973c,
    0xcc5fc196fefd7d0c,
    0xff77b1fcbebcdc4f,
    0x9faacf3df73609b1,
    0xc795830d75038c1d,
    0xf97ae3d0d2446f25,
    0x9becce62836ac577,
    0xc2e801fb244576d5,
    0xf3a20279ed56d48a,
    0x9845418c345644d6,
    0xbe5691ef416bd60c,
    0xedec366b11c6cb8f,
    0x94b3a202eb1c3f39,
    0xb9e08a83a5e34f07,
    0xe858ad248f5c22c9,
    0x91376c36d99995be,
    0xb58547448ffffb2d,
    0xe2e69915b3fff9f9,
    0x8dd01fad907ffc3b,
    0xb1442798f49ffb4a,
    0xdd95317f31c7fa1d,
    0x8a7d3eef7f1cfc52,
    0xad1c8eab5ee43b66,
    0xd863b256369d4a40,
    0x873e4f75e2224e68,
    0xa90de3535aaae202,
    0xd3515c2831559a83,
    0x8412d9991ed58091,
    0xa5178fff668ae0b6,
    0xce5d73ff402d98e3,
    0x80fa687f881c7f8e,
    0xa139029f6a239f72,
    0xc987434744ac874e,
    0xfbe9141915d7a922,
    0x9d71ac8fada6c9b5,
    0xc4ce17b399107c22,
    0xf6019da07f549b2b,
    0x99c102844f94e0fb,
    0xc0314325637a1939,
    0xf03d93eebc589f88,
    0x96267c7535b763b5,
    0xbbb01b9283253ca2,
    0xea9c227723ee8bcb,
    0x92a1958a7675175f,
    0xb749faed14125d36,
    0xe51c79a85916f484,
    0x8f31cc0937ae58d2,
    0xb2fe3f0b8599ef07,
    0xdfbdcece67006ac9,
    0x8bd6a141006042bd,
    0xaecc49914078536d,
    0xda7f5bf590966848,
    0x888f99797a5e012d,
    0xaab37fd7d8f58178,
    0xd5605fcdcf32e1d6,
    0x855c3be0a17fcd26,
    0xa6b34ad8c9dfc06f,
    0xd0601d8efc57b08b,
    0x823c12795db6ce57,
    0xa2cb1717b52481ed,
    0xcb7ddcdda26da268,
    0xfe5d54150b090b02,
    0x9efa548d26e5a6e1,
    0xc6b8e9b0709f109a,
    0xf867241c8cc6d4c0,
    0x9b407691d7fc44f8,
    0xc21094364dfb5636,
    0xf294b943e17a2bc4,
    0x979cf3ca6cec5b5a,
    0xbd8430bd08277231,
    0xece53cec4a314ebd,
    0x940f4613ae5ed136,
    0xb913179899f68584,
    0xe757dd7ec07426e5,
    0x9096ea6f3848984f,
    0xb4bca50b065abe63,
    0xe1ebce4dc7f16dfb,
    0x8d3360f09cf6e4bd,
    0xb080392cc4349dec,
    0xdca04777f541c567,
    0x89e42caaf9491b60,
    0xac5d37d5b79b6239,
    0xd77485cb25823ac7,
    0x86a8d39ef77164bc,
    0xa8530886b54dbdeb,
    0xd267caa862a12d66,
    0x8380dea93da4bc60,
    0xa46116538d0deb78,
    0xcd795be870516656,
    0x806bd9714632dff6,
    0xa086cfcd97bf97f3,
    0xc8a883c0fdaf7df0,
    0xfad2a4b13d1b5d6c,
    0x9cc3a6eec6311a63,
    0xc3f490aa77bd60fc,
    0xf4f1b4d515acb93b,
    0x991711052d8bf3c5,
    0xbf5cd54678eef0b6,
    0xef340a98172aace4,
    0x9580869f0e7aac0e,
    0xbae0a846d2195712,
    0xe998d258869facd7,
    0x91ff83775423cc06,
    0xb67f6455292cbf08,
    0xe41f3d6a7377eeca,
    0x8e938662882af53e,
    0xb23867fb2a35b28d,
    0xdec681f9f4c31f31,
    0x8b3c113c38f9f37e,
    0xae0b158b4738705e,
    0xd98ddaee19068c76,
    0x87f8a8d4cfa417c9,
    0xa9f6d30a038d1dbc,
    0xd47487cc8470652b,
    0x84c8d4dfd2c63f3b,
    0xa5fb0a17c777cf09,
    0xcf79cc9db955c2cc,
    0x81ac1fe293d599bf,
    0xa21727db38cb002f,
    0xca9cf1d206fdc03b,
    0xfd442e4688bd304a,
    0x9e4a9cec15763e2e,
    0xc5dd44271ad3cdba,
    0xf7549530e188c128,
    0x9a94dd3e8cf578b9,
    0xc13a148e3032d6e7,
    0xf18899b1bc3f8ca1,
    0x96f5600f15a7b7e5,
    0xbcb2b812db11a5de,
    0xebdf661791d60f56,
    0x936b9fcebb25c995,
    0xb84687c269ef3bfb,
    0xe65829b3046b0afa,
    0x8ff71a0fe2c2e6dc,
    0xb3f4e093db73a093,
    0xe0f218b8d25088b8,
    0x8c974f7383725573,
    0xafbd2350644eeacf,
    0xdbac6c247d62a583,
    0x894bc396ce5da772,
    0xab9eb47c81f5114f,
    0xd686619ba27255a2,
    0x8613fd0145877585,
    0xa798fc4196e952e7,
    0xd17f3b51fca3a7a0,
    0x82ef85133de648c4,
    0xa3ab66580d5fdaf5,
    0xcc963fee10b7d1b3,
    0xffbbcfe994e5c61f,
    0x9fd561f1fd0f9bd3,
    0xc7caba6e7c5382c8,
    0xf9bd690a1b68637b,
    0x9c1661a651213e2d,
    0xc31bfa0fe5698db8,
    0xf3e2f893dec3f126,
    0x986ddb5c6b3a76b7,
    0xbe89523386091465,
    0xee2ba6c0678b597f,
    0x94db483840b717ef,
    0xba121a4650e4ddeb,
    0xe896a0d7e51e1566,
    0x915e2486ef32cd60,
    0xb5b5ada8aaff80b8,
    0xe3231912d5bf60e6,
    0x8df5efabc5979c8f,
    0xb1736b96b6fd83b3,
    0xddd0467c64bce4a0,
    0x8aa22c0dbef60ee4,
    0xad4ab7112eb3929d,
    0xd89d64d57a607744,
    0x87625f056c7c4a8b,
    0xa93af6c6c79b5d2d,
    0xd389b47879823479,
    0x843610cb4bf160cb,
    0xa54394fe1eedb8fe,
    0xce947a3da6a9273e,
    0x811ccc668829b887,
    0xa163ff802a3426a8,
    0xc9bcff6034c13052,
    0xfc2c3f3841f17c67,
    0x9d9ba7832936edc0,
    0xc5029163f384a931,
    0xf64335bcf065d37d,
    0x99ea0196163fa42e,
    0xc06481fb9bcf8d39,
    0xf07da27a82c37088,
    0x964e858c91ba2655,
    0xbbe226efb628afea,
    0xeadab0aba3b2dbe5,
    0x92c8ae6b464fc96f,
    0xb77ada0617e3bbcb,
    0xe55990879ddcaabd,
    0x8f57fa54c2a9eab6,
    0xb32df8e9f3546564,
    0xdff9772470297ebd,
    0x8bfbea76c619ef36,
    0xaefae51477a06b03,
    0xdab99e59958885c4,
    0x88b402f7fd75539b,
    0xaae103b5fcd2a881,
    0xd59944a37c0752a2,
    0x857fcae62d8493a5,
    0xa6dfbd9fb8e5b88e,
    0xd097ad07a71f26b2,
    0x825ecc24c873782f,
    0xa2f67f2dfa90563b,
    0xcbb41ef979346bca,
    0xfea126b7d78186bc,
    0x9f24b832e6b0f436,
    0xc6ede63fa05d3143,
    0xf8a95fcf88747d94,
    0x9b69dbe1b548ce7c,
    0xc24452da229b021b,
    0xf2d56790ab41c2a2,
    0x97c560ba6b0919a5,
    0xbdb6b8e905cb600f,
    0xed246723473e3813,
    0x9436c0760c86e30b,
    0xb94470938fa89bce,
    0xe7958cb87392c2c2,
    0x90bd77f3483bb9b9,
    0xb4ecd5f01a4aa828,
    0xe2280b6c20dd5232,
    0x8d590723948a535f,
    0xb0af48ec79ace837,
    0xdcdb1b2798182244,
    0x8a08f0f8bf0f156b,
    0xac8b2d36eed2dac5,
    0xd7adf884aa879177,
    0x86ccbb52ea94baea,
    0xa87fea27a539e9a5,
    0xd29fe4b18e88640e,
    0x83a3eeeef9153e89,
    0xa48ceaaab75a8e2b,
    0xcdb02555653131b6,
    0x808e17555f3ebf11,
    0xa0b19d2ab70e6ed6,
    0xc8de047564d20a8b,
    0xfb158592be068d2e,
    0x9ced737bb6c4183d,
    0xc428d05aa4751e4c,
    0xf53304714d9265df,
    0x993fe2c6d07b7fab,
    0xbf8fdb78849a5f96,
    0xef73d256a5c0f77c,
    0x95a8637627989aad,
    0xbb127c53b17ec159,
    0xe9d71b689dde71af,
    0x9226712162ab070d,
    0xb6b00d69bb55c8d1,
    0xe45c10c42a2b3b05,
    0x8eb98a7a9a5b04e3,
    0xb267ed1940f1c61c,
    0xdf01e85f912e37a3,
    0x8b61313bbabce2c6,
    0xae397d8aa96c1b77,
    0xd9c7dced53c72255,
    0x881cea14545c7575,
    0xaa242499697392d2,
    0xd4ad2dbfc3d07787,
    0x84ec3c97da624ab4,
    0xa6274bbdd0fadd61,
    0xcfb11ead453994ba,
    0x81ceb32c4b43fcf4,
    0xa2425ff75e14fc31,
    0xcad2f7f5359a3b3e,
    0xfd87b5f28300ca0d,
    0x9e74d1b791e07e48,
    0xc612062576589dda,
    0xf79687aed3eec551,
    0x9abe14cd44753b52,
    0xc16d9a0095928a27,
    0xf1c90080baf72cb1,
    0x971da05074da7bee,
    0xbce5086492111aea,
    0xec1e4a7db69561a5,
    0x9392ee8e921d5d07,
    0xb877aa3236a4b449,
    0xe69594bec44de15b,
    0x901d7cf73ab0acd9,
    0xb424dc35095cd80f,
    0xe12e13424bb40e13,
    0x8cbccc096f5088cb,
    0xafebff0bcb24aafe,
    0xdbe6fecebdedd5be,
    0x89705f4136b4a597,
    0xabcc77118461cefc,
    0xd6bf94d5e57a42bc,
    0x8637bd05af6c69b5,
    0xa7c5ac471b478423,
    0xd1b71758e219652b,
    0x83126e978d4fdf3b,
    0xa3d70a3d70a3d70a,
    0xcccccccccccccccc,
    0x8000000000000000,
    0xa000000000000000,
    0xc800000000000000,
    0xfa00000000000000,
    0x9c40000000000000,
    0xc350000000000000,
    0xf424000000000000,
    0x9896800000000000,
    0xbebc200000000000,
    0xee6b280000000000,
    0x9502f90000000000,
    0xba43b74000000000,
    0xe8d4a51000000000,
    0x9184e72a00000000,
    0xb5e620f480000000,
    0xe35fa931a0000000,
    0x8e1bc9bf04000000,
    0xb1a2bc2ec5000000,
    0xde0b6b3a76400000,
    0x8ac7230489e80000,
    0xad78ebc5ac620000,
    0xd8d726b7177a8000,
    0x878678326eac9000,
    0xa968163f0a57b400,
    0xd3c21bcecceda100,
    0x84595161401484a0,
    0xa56fa5b99019a5c8,
    0xcecb8f27f4200f3a,
    0x813f3978f8940984,
    0xa18f07d736b90be5,
    0xc9f2c9cd04674ede,
    0xfc6f7c4045812296,
    0x9dc5ada82b70b59d,
    0xc5371912364ce305,
    0xf684df56c3e01bc6,
    0x9a130b963a6c115c,
    0xc097ce7bc90715b3,
    0xf0bdc21abb48db20,
    0x96769950b50d88f4,
    0xbc143fa4e250eb31,
    0xeb194f8e1ae525fd,
    0x92efd1b8d0cf37be,
    0xb7abc627050305ad,
    0xe596b7b0c643c719,
    0x8f7e32ce7bea5c6f,
    0xb35dbf821ae4f38b,
    0xe0352f62a19e306e,
    0x8c213d9da502de45,
    0xaf298d050e4395d6,
    0xdaf3f04651d47b4c,
    0x88d8762bf324cd0f,
    0xab0e93b6efee0053,
    0xd5d238a4abe98068,
    0x85a36366eb71f041,
    0xa70c3c40a64e6c51,
    0xd0cf4b50cfe20765,
    0x82818f1281ed449f,
    0xa321f2d7226895c7,
    0xcbea6f8ceb02bb39,
    0xfee50b7025c36a08,
    0x9f4f2726179a2245,
    0xc722f0ef9d80aad6,
    0xf8ebad2b84e0d58b,
    0x9b934c3b330c8577,
    0xc2781f49ffcfa6d5,
    0xf316271c7fc3908a,
    0x97edd871cfda3a56,
    0xbde94e8e43d0c8ec,
    0xed63a231d4c4fb27,
    0x945e455f24fb1cf8,
    0xb975d6b6ee39e436,
    0xe7d34c64a9c85d44,
    0x90e40fbeea1d3a4a,
    0xb51d13aea4a488dd,
    0xe264589a4dcdab14,
    0x8d7eb76070a08aec,
    0xb0de65388cc8ada8,
    0xdd15fe86affad912,
    0x8a2dbf142dfcc7ab,
    0xacb92ed9397bf996,
    0xd7e77a8f87daf7fb,
    0x86f0ac99b4e8dafd,
    0xa8acd7c0222311bc,
    0xd2d80db02aabd62b,
    0x83c7088e1aab65db,
    0xa4b8cab1a1563f52,
    0xcde6fd5e09abcf26,
    0x80b05e5ac60b6178,
    0xa0dc75f1778e39d6,
    0xc913936dd571c84c,
    0xfb5878494ace3a5f,
    0x9d174b2dcec0e47b,
    0xc45d1df942711d9a,
    0xf5746577930d6500,
    0x9968bf6abbe85f20,
    0xbfc2ef456ae276e8,
    0xefb3ab16c59b14a2,
    0x95d04aee3b80ece5,
    0xbb445da9ca61281f,
    0xea1575143cf97226,
    0x924d692ca61be758,
    0xb6e0c377cfa2e12e,
    0xe498f455c38b997a,
    0x8edf98b59a373fec,
    0xb2977ee300c50fe7,
    0xdf3d5e9bc0f653e1,
    0x8b865b215899f46c,
    0xae67f1e9aec07187,
    0xda01ee641a708de9,
    0x884134fe908658b2,
    0xaa51823e34a7eede,
    0xd4e5e2cdc1d1ea96,
    0x850fadc09923329e,
    0xa6539930bf6bff45,
    0xcfe87f7cef46ff16,
    0x81f14fae158c5f6e,
    0xa26da3999aef7749,
    0xcb090c8001ab551c,
    0xfdcb4fa002162a63,
    0x9e9f11c4014dda7e,
    0xc646d63501a1511d,
    0xf7d88bc24209a565,
    0x9ae757596946075f,
    0xc1a12d2fc3978937,
    0xf209787bb47d6b84,
    0x9745eb4d50ce6332,
    0xbd176620a501fbff,
    0xec5d3fa8ce427aff,
    0x93ba47c980e98cdf,
    0xb8a8d9bbe123f017,
    0xe6d3102ad96cec1d,
    0x9043ea1ac7e41392,
    0xb454e4a179dd1877,
    0xe16a1dc9d8545e94,
    0x8ce2529e2734bb1d,
    0xb01ae745b101e9e4,
    0xdc21a1171d42645d,
    0x899504ae72497eba,
    0xabfa45da0edbde69,
    0xd6f8d7509292d603,
    0x865b86925b9bc5c2,
    0xa7f26836f282b732,
    0xd1ef0244af2364ff,
    0x8335616aed761f1f,
    0xa402b9c5a8d3a6e7,
    0xcd036837130890a1,
    0x802221226be55a64,
    0xa02aa96b06deb0fd,
    0xc83553c5c8965d3d,
    0xfa42a8b73abbf48c,
    0x9c69a97284b578d7,
    0xc38413cf25e2d70d,
    0xf46518c2ef5b8cd1,
    0x98bf2f79d5993802,
    0xbeeefb584aff8603,
    0xeeaaba2e5dbf6784,
    0x952ab45cfa97a0b2,
    0xba756174393d88df,
    0xe912b9d1478ceb17,
    0x91abb422ccb812ee,
    0xb616a12b7fe617aa,
    0xe39c49765fdf9d94,
    0x8e41ade9fbebc27d,
    0xb1d219647ae6b31c,
    0xde469fbd99a05fe3,
    0x8aec23d680043bee,
    0xada72ccc20054ae9,
    0xd910f7ff28069da4,
    0x87aa9aff79042286,
    0xa99541bf57452b28,
    0xd3fa922f2d1675f2,
    0x847c9b5d7c2e09b7,
    0xa59bc234db398c25,
    0xcf02b2c21207ef2e,
    0x8161afb94b44f57d,
    0xa1ba1ba79e1632dc,
    0xca28a291859bbf93,
    0xfcb2cb35e702af78,
    0x9defbf01b061adab,
    0xc56baec21c7a1916,
    0xf6c69a72a3989f5b,
    0x9a3c2087a63f6399,
    0xc0cb28a98fcf3c7f,
    0xf0fdf2d3f3c30b9f,
    0x969eb7c47859e743,
    0xbc4665b596706114,
    0xeb57ff22fc0c7959,
    0x9316ff75dd87cbd8,
    0xb7dcbf5354e9bece,
    0xe5d3ef282a242e81,
    0x8fa475791a569d10,
    0xb38d92d760ec4455,
    0xe070f78d3927556a,
    0x8c469ab843b89562,
    0xaf58416654a6babb,
    0xdb2e51bfe9d0696a,
    0x88fcf317f22241e2,
    0xab3c2fddeeaad25a,
    0xd60b3bd56a5586f1,
    0x85c7056562757456,
    0xa738c6bebb12d16c,
    0xd106f86e69d785c7,
    0x82a45b450226b39c,
    0xa34d721642b06084,
    0xcc20ce9bd35c78a5,
    0xff290242c83396ce,
    0x9f79a169bd203e41,
    0xc75809c42c684dd1,
    0xf92e0c3537826145,
    0x9bbcc7a142b17ccb,
    0xc2abf989935ddbfe,
    0xf356f7ebf83552fe,
    0x98165af37b2153de,
    0xbe1bf1b059e9a8d6,
    0xeda2ee1c7064130c,
    0x9485d4d1c63e8be7,
    0xb9a74a0637ce2ee1,
    0xe8111c87c5c1ba99,
    0x910ab1d4db9914a0,
    0xb54d5e4a127f59c8,
    0xe2a0b5dc971f303a,
    0x8da471a9de737e24,
    0xb10d8e1456105dad,
    0xdd50f1996b947518,
    0x8a5296ffe33cc92f,
    0xace73cbfdc0bfb7b,
    0xd8210befd30efa5a,
    0x8714a775e3e95c78,
    0xa8d9d1535ce3b396,
    0xd31045a8341ca07c,
    0x83ea2b892091e44d,
    0xa4e4b66b68b65d60,
    0xce1de40642e3f4b9,
    0x80d2ae83e9ce78f3,
    0xa1075a24e4421730,
    0xc94930ae1d529cfc,
    0xfb9b7cd9a4a7443c,
    0x9d412e0806e88aa5,
    0xc491798a08a2ad4e,
    0xf5b5d7ec8acb58a2,
    0x9991a6f3d6bf1765,
    0xbff610b0cc6edd3f,
    0xeff394dcff8a948e,
    0x95f83d0a1fb69cd9,
    0xbb764c4ca7a4440f,
    0xea53df5fd18d5513,
    0x92746b9be2f8552c,
    0xb7118682dbb66a77,
    0xe4d5e82392a40515,
    0x8f05b1163ba6832d,
    0xb2c71d5bca9023f8,
    0xdf78e4b2bd342cf6,
    0x8bab8eefb6409c1a,
    0xae9672aba3d0c320,
    0xda3c0f568cc4f3e8,
    0x8865899617fb1871,
    0xaa7eebfb9df9de8d,
    0xd51ea6fa85785631,
    0x8533285c936b35de,
    0xa67ff273b8460356,
    0xd01fef10a657842c,
    0x8213f56a67f6b29b,
    0xa298f2c501f45f42,
    0xcb3f2f7642717713,
    0xfe0efb53d30dd4d7,
    0x9ec95d1463e8a506,
    0xc67bb4597ce2ce48,
    0xf81aa16fdc1b81da,
    0x9b10a4e5e9913128,
    0xc1d4ce1f63f57d72,
    0xf24a01a73cf2dccf,
    0x976e41088617ca01,
    0xbd49d14aa79dbc82,
    0xec9c459d51852ba2,
    0x93e1ab8252f33b45,
    0xb8da1662e7b00a17,
    0xe7109bfba19c0c9d,
    0x906a617d450187e2,
    0xb484f9dc9641e9da,
    0xe1a63853bbd26451,
    0x8d07e33455637eb2,
    0xb049dc016abc5e5f,
    0xdc5c5301c56b75f7,
    0x89b9b3e11b6329ba,
    0xac2820d9623bf429,
    0xd732290fbacaf133,
    0x867f59a9d4bed6c0,
    0xa81f301449ee8c70,
    0xd226fc195c6a2f8c,
    0x83585d8fd9c25db7,
    0xa42e74f3d032f525,
    0xcd3a1230c43fb26f,
    0x80444b5e7aa7cf85,
    0xa0555e361951c366,
    0xc86ab5c39fa63440,
    0xfa856334878fc150,
    0x9c935e00d4b9d8d2,
    0xc3b8358109e84f07,
    0xf4a642e14c6262c8,
    0x98e7e9cccfbd7dbd,
    0xbf21e44003acdd2c,
    0xeeea5d5004981478,
    0x95527a5202df0ccb,
    0xbaa718e68396cffd,
    0xe950df20247c83fd,
    0x91d28b7416cdd27e,
    0xb6472e511c81471d,
    0xe3d8f9e563a198e5,
    0x8e679c2f5e44ff8f,
    0xb201833b35d63f73,
    0xde81e40a034bcf4f,
    0x8b112e86420f6191,
    0xadd57a27d29339f6,
    0xd94ad8b1c7380874,
    0x87cec76f1c830548,
    0xa9c2794ae3a3c69a,
    0xd433179d9c8cb841,
    0x849feec281d7f328,
    0xa5c7ea73224deff3,
    0xcf39e50feae16bef,
    0x81842f29f2cce375,
    0xa1e53af46f801c53,
    0xca5e89b18b602368,
    0xfcf62c1dee382c42,
    0x9e19db92b4e31ba9,
    0xc5a05277621be293,
    0xf70867153aa2db38,
];

/// Cold wrapper around `pow5_stage2_mid` (~0.2% of Eisel-Lemire inputs) so it stays out of
/// `parse_f64_bytes`'s register allocation.
#[cold]
fn f64_stage2_mid(wn: u64, idx: u64) -> u64 {
    pow5_stage2_mid(wn, idx)
}
/// Cold Eisel-Lemire subnormal / overflow / underflow rounding path (5 params = 6 GPRs).
#[cold]
fn f64_eisel_edge(
    bytes: &[u8],
    upper: u64,
    lower: u64,
    be_m1: u64,
    sign_bit: u64,
) -> Result<f64, ParseError> {
    if be_m1 < 10000 {
        return Ok(f64::from_bits(sign_bit | F64_INF_BITS));
    }
    let k: u64 = 0u64.wrapping_sub(be_m1);
    if k > 53 {
        return Ok(f64::from_bits(sign_bit));
    }
    let sub_shift: u64 = 9u64.wrapping_add(upper >> 63u64).wrapping_add(k) & 63;
    let sub_mask: u64 = 1u64.wrapping_shl(sub_shift as u32).wrapping_sub(1);
    let rem_bits: u64 = upper & sub_mask;
    let m_sub: u64 = upper.wrapping_shr(sub_shift as u32);
    if (rem_bits == 0 && lower <= 1 && (m_sub & 3) == 1)
        || (rem_bits == sub_mask && lower >= 0xFFFF_FFFF_FFFF_FFFE)
    {
        return parse_f64_fallback(bytes);
    }
    Ok(f64::from_bits(sign_bit | (m_sub.wrapping_add(1) >> 1u64)))
}
/// Non-failing Eisel-Lemire normal-range conversion for `1 <= w <= 10^19`; returns
/// `0xFFFF_FFFF_FFFF_FFFF` on subnormals or ambiguous midpoint ties so callers fall back.
#[inline(always)]
fn f64_try_eisel_bits(w: u64, exp: i64, sign_bit: u64) -> u64 {
    let idx: u64 = exp.wrapping_add(342) as u64;
    if idx > 650 {
        return if exp < -342 {
            sign_bit
        } else {
            sign_bit | F64_INF_BITS
        };
    }
    let lz: u64 = w.leading_zeros() as u64;
    let wn: u64 = w << (lz & 63);
    let hi: u64 = POW5_HI[idx as usize];
    let mut upper: u64 = mul_hi(wn, hi);
    let mut lower: u64 = wn.wrapping_mul(hi);
    if (upper & 0x1ff) == 0x1ff {
        let lower2: u64 = lower.wrapping_add(f64_stage2_mid(wn, idx));
        if lower2 < lower {
            upper = upper.wrapping_add(1);
        }
        lower = lower2;
        if lower == 0xFFFF_FFFF_FFFF_FFFF && (upper & 0x1ff) == 0x1ff {
            return 0xFFFF_FFFF_FFFF_FFFF;
        }
    }
    let ub: u64 = upper >> 63u64;
    let shift: u64 = 9u64.wrapping_add(ub);
    let be_m1: u64 = ((217706i64.wrapping_mul(exp).wrapping_add(71106560) >> 16i64) as u64)
        .wrapping_add(ub)
        .wrapping_sub(lz);
    if be_m1 >= 2046 {
        return 0xFFFF_FFFF_FFFF_FFFF;
    }
    let m54: u64 = upper >> (shift & 63);
    if lower <= 1 && (m54 & 3) == 1 && (upper & (1u64 << (shift & 63)).wrapping_sub(1)) == 0 {
        return 0xFFFF_FFFF_FFFF_FFFF;
    }
    sign_bit | (be_m1 << 52u64).wrapping_add(m54.wrapping_add(1) >> 1u64)
}
/// Rounds a truncated 19-digit mantissa `w` with remaining digits `bytes[tail_from..mant_end]`
/// using the exact midpoint between `b1` and its successor, ties to even.
#[cold]
fn exact_f64_trunc_mid(
    bytes: &[u8],
    tail_from: u64,
    mant_end: u64,
    w: u64,
    exp: i64,
    b1: u64,
) -> u64 {
    let mut d: [u64; 44] = [0u64; 44];
    let mut b: [u64; 44] = [0u64; 44];
    d[0] = w;
    let mut e: i64 = exp;
    let mut nd: u64 = 0;
    let dn: u64 = big64_append_digits(&mut d, 1, 19, bytes, tail_from, mant_end, &mut e, &mut nd);
    let mut k: i64 = 0;
    let m: u64 = finite_f64_parts(b1, &mut k);
    let cmp: i8 = big64_cmp_once(
        &mut d,
        dn,
        e,
        2u64.wrapping_mul(m).wrapping_add(1),
        k.wrapping_sub(1),
        &mut b,
    );
    if cmp > 0 || (cmp == 0 && (b1 & 1) != 0) {
        b1.wrapping_add(1)
    } else {
        b1
    }
}
/// General decimal float path (inf/nan, exponents, short strings, or >16 bytes past the sign).
#[cold]
fn parse_f64_general(bytes: &[u8], start: u64, sign: f64) -> Result<f64, ParseError> {
    let len: u64 = bytes.len() as u64;
    let c0: u8 = bytes[start as usize];
    if c0.wrapping_sub(48) > 9 && c0 != b'.' {
        let rem: u64 = len.wrapping_sub(start);
        if rem == 3 {
            let b0: u8 = c0 | 32;
            let b1: u8 = bytes[start.wrapping_add(1) as usize] | 32;
            let b2: u8 = bytes[start.wrapping_add(2) as usize] | 32;
            if b0 == 105 && b1 == 110 && b2 == 102 {
                return Ok(sign / 0.0);
            }
            if b0 == 110 && b1 == 97 && b2 == 110 {
                return Ok(f64::NAN);
            }
        } else if rem == 8
            && (load_u64_le(bytes, start) | 0x2020_2020_2020_2020) == 0x7974_696e_6966_6e69
        {
            return Ok(sign / 0.0);
        }
        return Err(ParseError::Malformed);
    }
    let mut w: u64 = 0;
    let mut sig: u64 = 0;
    let mut exp: i64 = 0;
    let mut digits: u64 = 0;
    let mut dropped: bool = false;
    let mut seen_point: bool = false;
    let mut i: u64 = start;
    while i < len {
        let b: u8 = bytes[i as usize];
        let d: u8 = b.wrapping_sub(48);
        if d <= 9 {
            digits = digits.wrapping_add(1);
            if sig < 19 {
                if w > 0 || d != 0 {
                    w = w.wrapping_mul(10).wrapping_add(d as u64);
                    sig = sig.wrapping_add(1);
                }
                if seen_point {
                    exp = exp.wrapping_sub(1);
                }
            } else {
                dropped = true;
                if !seen_point {
                    exp = exp.wrapping_add(1);
                }
            }
            i = i.wrapping_add(1);
        } else if b == b'.' && !seen_point {
            seen_point = true;
            i = i.wrapping_add(1);
        } else {
            break;
        }
    }
    if digits == 0 {
        return Err(ParseError::Malformed);
    }
    let mut ep: i64 = 0;
    let mut end: u64 = i;
    if i < len && (bytes[i as usize] == b'e' || bytes[i as usize] == b'E') {
        let mut j: u64 = i.wrapping_add(1);
        let eneg: bool = j < len && bytes[j as usize] == b'-';
        if eneg || (j < len && bytes[j as usize] == b'+') {
            j = j.wrapping_add(1);
        }
        if j >= len || bytes[j as usize].wrapping_sub(48) > 9 {
            return Err(ParseError::Malformed);
        }
        let mut ev: i64 = 0;
        while j < len {
            let d: u8 = bytes[j as usize].wrapping_sub(48);
            if d > 9 {
                break;
            }
            if ev < 1000000000000 {
                ev = ev.wrapping_mul(10).wrapping_add(d as i64);
            }
            j = j.wrapping_add(1);
        }
        if ev > 1000000000000 {
            ev = 1000000000000;
        }
        ep = if eneg { 0i64.wrapping_sub(ev) } else { ev };
        end = j;
    }
    if end < len {
        return Err(ParseError::Malformed);
    }
    exp = exp.wrapping_add(ep);
    if w == 0 {
        Ok(sign * 0.0)
    } else if !dropped && w <= 9007199254740992 && (exp.wrapping_add(22) as u64) <= 44 {
        let x: f64 = w as i64 as f64;
        Ok(sign
            * (if exp >= 0 {
                x * POW10_F64[exp as u64 as usize]
            } else {
                x / POW10_F64[0i64.wrapping_sub(exp) as u64 as usize]
            }))
    } else if !dropped
        && w <= 9007199254740992
        && exp > 22
        && exp <= 37
        && w <= 9007199254740992 / POW10_F64[exp.wrapping_sub(22) as u64 as usize] as u64
    {
        Ok(sign * scale10_f64(w, exp))
    } else {
        Ok(sign * exact_f64(bytes, start, i, ep, scale10_f64(w, exp)))
    }
}
const POW10_U64: [u64; 23] = [
    1,
    10,
    100,
    1000,
    10000,
    100000,
    1000000,
    10000000,
    100000000,
    0,
    0xff00_0000_0000_0000,
    0xffff_0000_0000_0000,
    0xffff_ff00_0000_0000,
    0xffff_ffff_0000_0000,
    0xffff_ffff_ff00_0000,
    0xffff_ffff_ffff_0000,
    0xffff_ffff_ffff_ff00,
    0xffff_ffff_ffff_ffff,
    0,
    0xff00_0000,
    0xffff_0000,
    0xffff_ff00,
    0xffff_ffff,
];

/// Cold exponent tail for 5+ exponent digits (or exact error offset reporting), saturating at `10^12`.
#[cold]
fn f64_scan_exp_long(bytes: &[u8], from: u64, init: i64, eneg: bool) -> Result<i64, ParseError> {
    let len: u64 = bytes.len() as u64;
    let mut acc: i64 = init;
    let mut j: u64 = from;
    while j < len {
        let ed: u8 = bytes[j as usize].wrapping_sub(48);
        if ed > 9 {
            return Err(ParseError::Malformed);
        }
        if acc < 1000000000000 {
            acc = acc.wrapping_mul(10).wrapping_add(ed as i64);
        }
        j = j.wrapping_add(1);
    }
    if acc > 1000000000000 {
        acc = 1000000000000;
    }
    if eneg {
        Ok(0i64.wrapping_sub(acc))
    } else {
        Ok(acc)
    }
}
/// Maximum `w` before multiplying by `10^k` (`k in 1..=7`) while keeping `w < 10^19`.
const MAX_W_TAIL: [u64; 8] = [
    10000000000000000000,
    1000000000000000000,
    100000000000000000,
    10000000000000000,
    1000000000000000,
    100000000000000,
    10000000000000,
    1000000000000,
];

/// Stage-2 Eisel-Lemire low-word `wn.mul_hi(floor_lo)` from `POW5_LO_CEIL` (~0.2% of inputs).
/// Kept out-of-line in `std/math/float_scratch.blood` so `parse_f64` stage-1 holds `wn` in `%rdx` with zero spill.
fn pow5_stage2_mid(wn: u64, idx: u64) -> u64 {
    let lo: u64 =
        POW5_LO_CEIL[idx as usize].wrapping_sub(if idx.wrapping_sub(342) > 55 { 1 } else { 0 });
    mul_hi(wn, lo)
}
/// Appends validated digits from `bytes[from..to]` (skipping at most one `'.'`) to `d`,
/// decrementing `e` per appended digit, using 16-byte SIMD and 8-byte SWAR with a scalar tail
/// until `nd == 768`. Past 768 digits it sets a sticky bit for any nonzero digit and appends `1`.
#[inline]
fn big64_append_digits(
    d: &mut [u64],
    dn_in: u64,
    nd_in: u64,
    bytes: &[u8],
    from: u64,
    to: u64,
    e: &mut i64,
    out_nd: &mut u64,
) -> u64 {
    let mut dn: u64 = dn_in;
    let mut nd: u64 = nd_in;
    let mut i: u64 = from;
    while i < to && nd < 768 {
        let rem: u64 = to.wrapping_sub(i);
        if rem >= 16 && nd <= 752 {
            let dv: U8x16 = U8x16::load(bytes, i as usize) ^ U8x16::splat(48);
            if dv.le(U8x16::splat(9u8)).all() {
                dn = big64_mul_add(d, dn, 10000000000000000, simd16_dec(dv));
                nd = nd.wrapping_add(16);
                *e = (*e).wrapping_sub(16);
                i = i.wrapping_add(16);
                continue;
            }
        } else if rem >= 8 && nd <= 760 {
            let dw: u64 = load_u64_le(bytes, i) ^ 0x3030_3030_3030_3030;
            if swar8_non_dec(dw) == 0 {
                dn = big64_mul_add(d, dn, 100000000, swar8_dec(dw));
                nd = nd.wrapping_add(8);
                *e = (*e).wrapping_sub(8);
                i = i.wrapping_add(8);
                continue;
            }
        }
        let before: u64 = i;
        let mut held: u64 = 0;
        let mut chunk: u64 = 0;
        while i < to && held < 15 && nd.wrapping_add(held) < 768 {
            let b: u8 = bytes[i as usize];
            if b == b'.' {
                i = i.wrapping_add(1);
                break;
            }
            let dig: u8 = b.wrapping_sub(48);
            if dig > 9 {
                break;
            }
            chunk = chunk.wrapping_mul(10).wrapping_add(dig as u64);
            held = held.wrapping_add(1);
            i = i.wrapping_add(1);
        }
        if held != 0 {
            dn = big64_mul_add(d, dn, POW10_16[held as usize], chunk);
            nd = nd.wrapping_add(held);
            *e = (*e).wrapping_sub(held as i64);
            continue;
        }
        if i == before {
            break;
        }
    }
    if nd == 768 {
        let mut sticky: bool = false;
        while i < to && to.wrapping_sub(i) >= 16 {
            let dv: U8x16 = U8x16::load(bytes, i as usize) ^ U8x16::splat(48);
            if (!dv.eq(U8x16::splat(0u8))).any() && !dv.le(U8x16::splat(9u8)).all() {
                break;
            }
            if (!dv.eq(U8x16::splat(0u8))).any() {
                sticky = true;
            }
            i = i.wrapping_add(16);
        }
        while i < to {
            let c: u8 = bytes[i as usize];
            if c != b'0' && c != b'.' {
                sticky = true;
            }
            i = i.wrapping_add(1);
        }
        if sticky {
            dn = big64_mul_add(d, dn, 10, 1);
            nd = nd.wrapping_add(1);
            *e = (*e).wrapping_sub(1);
        }
    }
    *out_nd = nd;
    dn
}
fn finite_f64_parts(bits: u64, k: &mut i64) -> u64 {
    let field: u64 = bits >> 52;
    let fraction: u64 = bits & 4503599627370495;
    if field == 0 {
        *k = -1074;
        fraction
    } else {
        *k = field as i64 - 1075;
        fraction | 4503599627370496
    }
}
/// Compares `d * 2^e` against `n * 2^h`, scaling by `5^e` or `5^(-e)` once and comparing
/// logically without rounding. `[u64; 44]` holds both sides: for `digits <= 769` and
/// `-323 <= digits + e <= 309`, `d * 5^e < 10^309` needs at most 17 limbs and
/// `n * 5^(-e) < 2^54 * 5^1092` needs at most 41 limbs.
#[inline]
fn big64_cmp_once(d: &mut [u64], dn_in: u64, e: i64, n: u64, h: i64, b: &mut [u64]) -> i8 {
    let na: u64 = if e > 0 {
        big64_mul_pow5(d, dn_in, e as u64)
    } else {
        dn_in
    };
    b[0] = n;
    let nb: u64 = if e < 0 {
        big64_mul_pow5(b, 1, 0i64.wrapping_sub(e) as u64)
    } else {
        1
    };
    big64_cmp_pow2(d, na, e, b, nb, h)
}
/// `w * 10^e`: exact when `w <= 2^53` and `-22 <= e <= 22` (Clinger's fast path, one rounding),
/// otherwise the product of a few roundings, so it can be a few units off in the last place.
#[cold]
fn scale10_f64(w: u64, e: i64) -> f64 {
    let x: f64 = w as f64;
    if w <= 9007199254740992 && e >= -22 && e <= 22 {
        if e >= 0 {
            x * POW10_F64[e as u64 as usize]
        } else {
            x / POW10_F64[0i64.wrapping_sub(e) as u64 as usize]
        }
    } else if w <= 9007199254740992
        && e > 22
        && e <= 37
        && w <= 9007199254740992 / POW10_F64[e.wrapping_sub(22) as u64 as usize] as u64
    {
        w.wrapping_mul(POW10_F64[e.wrapping_sub(22) as u64 as usize] as u64) as f64 * 1e22
    } else if e >= 0 {
        {
            let (mut k, mut v): (i64, f64) = (e, x);
            loop {
                if k > 22 && v < 1.0 / 0.0 {
                    {
                        (k, v) = (k.wrapping_sub(22), v * 1e22);
                        continue;
                    };
                } else {
                    break v * POW10_F64[k.min(22) as u64 as usize];
                }
            }
        }
    } else {
        {
            let (mut k, mut v): (i64, f64) = (0i64.wrapping_sub(e), x);
            loop {
                if k > 22 && v > 0.0 {
                    {
                        (k, v) = (k.wrapping_sub(22), v / 1e22);
                        continue;
                    };
                } else {
                    break v / POW10_F64[k.min(22) as u64 as usize];
                }
            }
        }
    }
}
/// The `f64` nearest the digits of `bytes[from..to]` (with at most one `'.'`) times `10^ep`,
/// ties to even, starting from `guess`, which must be within a few units in the last place.
#[cold]
fn exact_f64(bytes: &[u8], from: u64, to: u64, ep: i64, guess: f64) -> f64 {
    let mut d: [u64; 44] = [0u64; 44];
    let mut e: i64 = ep;
    let mut digits: u64 = 0;
    let dn: u64 = big64_from_decimal(&mut d, bytes, from, to, &mut e, &mut digits);
    let magnitude: i64 = (digits as i64).wrapping_add(e);
    if magnitude >= 310 {
        1.0 / 0.0
    } else if magnitude <= -324 {
        0.0
    } else {
        nearest_f64(&mut d, dn, e, guess)
    }
}
/// Low 64 bits of normalized `ceil(5^q * 2^(127 - floor(q * log2(5))))` for `q in -342..=326`
/// (exact for `q in 0..=55`, `floor + 1` outside `0..=55`). Used directly by Dragonbox `f64`
/// formatting (`k in -292..=326`) and with `- 1` outside `0..=55` on stage-2 Eisel-Lemire hits.
const POW5_LO_CEIL: [u64; 669] = [
    0x113faa2906a13b40,
    0x4ac7ca59a424c508,
    0x5d79bcf00d2df64a,
    0xf4d82c2c107973dd,
    0x79071b9b8a4be86a,
    0x9748e2826cdee285,
    0xfd1b1b2308169b26,
    0xfe30f0f5e50e20f8,
    0xbdbd2d335e51a936,
    0xad2c788035e61383,
    0x4c3bcb5021afcc32,
    0xdf4abe242a1bbf3e,
    0xd71d6dad34a2af0e,
    0x8672648c40e5ad69,
    0x680efdaf511f18c3,
    0x0212bd1b2566def3,
    0x014bb630f7604b58,
    0x419ea3bd35385e2e,
    0x52064cac828675ba,
    0x7343efebd1940994,
    0x1014ebe6c5f90bf9,
    0xd41a26e077774ef7,
    0x8920b098955522b5,
    0x55b46e5f5d5535b1,
    0xeb2189f734aa831e,
    0xa5e9ec7501d523e5,
    0x47b233c92125366f,
    0x999ec0bb696e840b,
    0xc00670ea43ca250e,
    0x380406926a5e5729,
    0xc605083704f5ecf3,
    0xf7864a44c633682f,
    0x7ab3ee6afbe0211e,
    0x5960ea05bad82965,
    0x6fb92487298e33be,
    0xa5d3b6d479f8e057,
    0x8f48a4899877186d,
    0x331acdabfe94de88,
    0x9ff0c08b7f1d0b15,
    0x07ecf0ae5ee44dda,
    0xc9e82cd9f69d6151,
    0xbe311c083a225cd3,
    0x6dbd630a48aaf407,
    0x092cbbccdad5b109,
    0x25bbf56008c58ea6,
    0xaf2af2b80af6f24f,
    0x1af5af660db4aee2,
    0x50d98d9fc890ed4e,
    0xe50ff107bab528a1,
    0x1e53ed49a96272c9,
    0x25e8e89c13bb0f7b,
    0x77b191618c54e9ad,
    0xd59df5b9ef6a2418,
    0x4b0573286b44ad1e,
    0x4ee367f9430aec33,
    0x229c41f793cda740,
    0x6b43527578c11110,
    0x830a13896b78aaaa,
    0x23cc986bc656d554,
    0x2cbfbe86b7ec8aa9,
    0x7bf7d71432f3d6aa,
    0xdaf5ccd93fb0cc54,
    0xd1b3400f8f9cff69,
    0x23100809b9c21fa2,
    0xabd40a0c2832a78b,
    0x16c90c8f323f516d,
    0xae3da7d97f6792e4,
    0x99cd11cfdf41779d,
    0x40405643d711d584,
    0x482835ea666b2573,
    0xda3243650005eed0,
    0x90bed43e40076a83,
    0x5a7744a6e804a292,
    0x711515d0a205cb37,
    0x0d5a5b44ca873e04,
    0xe858790afe9486c3,
    0x626e974dbe39a873,
    0xfb0a3d212dc81290,
    0x7ce66634bc9d0b9a,
    0x1c1fffc1ebc44e81,
    0xa327ffb266b56221,
    0x4bf1ff9f0062baa9,
    0x6f773fc3603db4aa,
    0xcb550fb4384d21d4,
    0x7e2a53a146606a49,
    0x2eda7444cbfc426e,
    0xfa911155fefb5309,
    0x793555ab7eba27cb,
    0x4bc1558b2f3458df,
    0x9eb1aaedfb016f17,
    0x465e15a979c1cadd,
    0x0bfacd89ec191eca,
    0xcef980ec671f667c,
    0x82b7e12780e7401b,
    0xd1b2ecb8b0908811,
    0x861fa7e6dcb4aa16,
    0x67a791e093e1d49b,
    0xe0c8bb2c5c6d24e1,
    0x58fae9f773886e19,
    0xaf39a475506a899f,
    0x6d8406c952429604,
    0xc8e5087ba6d33b84,
    0xfb1e4a9a90880a65,
    0x5cf2eea09a550680,
    0xf42faa48c0ea481f,
    0xf13b94daf124da27,
    0x76c53d08d6b70859,
    0x54768c4b0c64ca6f,
    0xa9942f5dcf7dfd0a,
    0xd3f93b35435d7c4d,
    0xc47bc5014a1a6db0,
    0x359ab6419ca1091c,
    0xc30163d203c94b63,
    0x79e0de63425dcf1e,
    0x985915fc12f542e5,
    0x3e6f5b7b17b2939e,
    0xa705992ceecf9c43,
    0x50c6ff782a838354,
    0xa4f8bf5635246429,
    0x871b7795e136be9a,
    0x28e2557b59846e40,
    0x331aeada2fe589d0,
    0x3ff0d2c85def7622,
    0x0fed077a756b53aa,
    0xd3e8495912c62895,
    0x64712dd7abbbd95d,
    0xbd8d794d96aacfb4,
    0xecf0d7a0fc5583a1,
    0xf41686c49db57245,
    0x311c2875c522ced6,
    0x7d633293366b828c,
    0xae5dff9c02033198,
    0xd9f57f830283fdfd,
    0xd072df63c324fd7c,
    0x4247cb9e59f71e6e,
    0x52d9be85f074e609,
    0x67902e276c921f8c,
    0x00ba1cd8a3db53b7,
    0x80e8a40eccd228a5,
    0x6122cd128006b2ce,
    0x796b805720085f82,
    0xcbe3303674053bb1,
    0xbedbfc4411068a9d,
    0xee92fb5515482d45,
    0x751bdd152d4d1c4b,
    0xd262d45a78a0635e,
    0x86fb897116c87c35,
    0xd45d35e6ae3d4da1,
    0x8974836059cca10a,
    0x2bd1a438703fc94c,
    0x7b6306a34627ddd0,
    0x1a3bc84c17b1d543,
    0x20caba5f1d9e4a94,
    0x547eb47b7282ee9d,
    0xe99e619a4f23aa44,
    0x6405fa00e2ec94d5,
    0xde83bc408dd3dd05,
    0x9624ab50b148d446,
    0x3badd624dd9b0958,
    0xe54ca5d70a80e5d7,
    0x5e9fcf4ccd211f4d,
    0x7647c32000696720,
    0x29ecd9f40041e074,
    0xf468107100525891,
    0x7182148d4066eeb5,
    0xc6f14cd848405531,
    0xb8ada00e5a506a7d,
    0xa6d90811f0e4851d,
    0x908f4a166d1da664,
    0x9a598e4e043287ff,
    0x40eff1e1853f29fe,
    0xd12bee59e68ef47d,
    0x82bb74f8301958cf,
    0xe36a52363c1faf02,
    0xdc44e6c3cb279ac2,
    0x29ab103a5ef8c0ba,
    0x7415d448f6b6f0e8,
    0x111b495b3464ad22,
    0xcab10dd900beec35,
    0x3d5d514f40eea743,
    0x0cb4a5a3112a5113,
    0x47f0e785eaba72ac,
    0x59ed216765690f57,
    0x306869c13ec3532d,
    0x1e414218c73a13fc,
    0xe5d1929ef90898fb,
    0xdf45f746b74abf3a,
    0x6b8bba8c328eb784,
    0x066ea92f3f326565,
    0xc80a537b0efefebe,
    0xbd06742ce95f5f37,
    0x2c48113823b73705,
    0xf75a15862ca504c6,
    0x9a984d73dbe722fc,
    0xc13e60d0d2e0ebbb,
    0x318df905079926a9,
    0xfdf17746497f7053,
    0xfeb6ea8bedefa634,
    0xfe64a52ee96b8fc1,
    0x3dfdce7aa3c673b1,
    0x06bea10ca65c084f,
    0x486e494fcff30a63,
    0x5a89dba3c3efccfb,
    0xf89629465a75e01d,
    0xf6bbb397f1135824,
    0x746aa07ded582e2d,
    0xa8c2a44eb4571cdd,
    0x92f34d62616ce414,
    0x77b020baf9c81d18,
    0x0ace1474dc1d122f,
    0x0d819992132456bb,
    0x10e1fff697ed6c6a,
    0xca8d3ffa1ef463c2,
    0xbd308ff8a6b17cb3,
    0xac7cb3f6d05ddbdf,
    0x6bcdf07a423aa96c,
    0x86c16c98d2c953c7,
    0xe871c7bf077ba8b8,
    0x11471cd764ad4973,
    0xd598e40d3dd89bd0,
    0x4aff1d108d4ec2c4,
    0xcedf722a585139bb,
    0xc2974eb4ee658829,
    0x733d226229feea33,
    0x0806357d5a3f5260,
    0xca07c2dcb0cf26f8,
    0xfc89b393dd02f0b6,
    0xbbac2078d443ace3,
    0xd54b944b84aa4c0e,
    0x0a9e795e65d4df12,
    0x4d4617b5ff4a16d6,
    0x504bced1bf8e4e46,
    0xe45ec2862f71e1d7,
    0x5d767327bb4e5a4d,
    0x3a6a07f8d510f870,
    0x890489f70a55368c,
    0x2b45ac74ccea842f,
    0x3b0b8bc90012929e,
    0x09ce6ebb40173745,
    0xcc420a6a101d0516,
    0x9fa946824a12232e,
    0x47939822dc96abfa,
    0x59787e2b93bc56f8,
    0x57eb4edb3c55b65b,
    0xede622920b6b23f2,
    0xe95fab368e45ecee,
    0x11dbcb0218ebb415,
    0xd652bdc29f26a11a,
    0x4be76d3346f04960,
    0x6f70a4400c562ddc,
    0xcb4ccd500f6bb953,
    0x7e2000a41346a7a8,
    0x8ed400668c0c28c9,
    0x728900802f0f32fb,
    0x4f2b40a03ad2ffba,
    0xe2f610c84987bfa9,
    0x0dd9ca7d2df4d7ca,
    0x91503d1c79720dbc,
    0x75a44c6397ce912b,
    0xc986afbe3ee11abb,
    0xfbe85badce996169,
    0xfae27299423fb9c4,
    0xdccd879fc967d41b,
    0x5400e987bbc1c921,
    0x290123e9aab23b69,
    0xf9a0b6720aaf6522,
    0xf808e40e8d5b3e6a,
    0xb60b1d1230b20e05,
    0xb1c6f22b5e6f48c3,
    0x1e38aeb6360b1af4,
    0x25c6da63c38de1b1,
    0x579c487e5a38ad0f,
    0x2d835a9df0c6d852,
    0xf8e431456cf88e66,
    0x1b8e9ecb641b5900,
    0xe272467e3d222f40,
    0x5b0ed81dcc6abb10,
    0x98e947129fc2b4ea,
    0x3f2398d747b36225,
    0x8eec7f0d19a03aae,
    0x1953cf68300424ad,
    0x5fa8c3423c052dd8,
    0x3792f412cb06794e,
    0xe2bbd88bbee40bd1,
    0x5b6aceaeae9d0ec5,
    0xf245825a5a445276,
    0xeed6e2f0f0d56713,
    0x55464dd69685606c,
    0xaa97e14c3c26b887,
    0xd53dd99f4b3066a9,
    0xe546a8038efe402a,
    0xde98520472bdd034,
    0x963e66858f6d4441,
    0xdde7001379a44aa9,
    0x5560c018580d5d53,
    0xaab8f01e6e10b4a7,
    0xcab3961304ca70e9,
    0x3d607b97c5fd0d23,
    0x8cb89a7db77c506b,
    0x77f3608e92adb243,
    0x55f038b237591ed4,
    0x6b6c46dec52f6689,
    0x2323ac4b3b3da016,
    0xabec975e0a0d081b,
    0x96e7bd358c904a22,
    0x7e50d64177da2e55,
    0xdde50bd1d5d0b9ea,
    0x955e4ec64b44e865,
    0xbd5af13bef0b113f,
    0xecb1ad8aeacdd58f,
    0x67de18eda5814af3,
    0x80eacf948770ced8,
    0xa1258379a94d028e,
    0x096ee45813a04331,
    0x8bca9d6e188853fd,
    0x775ea264cf55347e,
    0x95364afe032a819e,
    0x3a83ddbd83f52205,
    0xc4926a9672793543,
    0x75b7053c0f178294,
    0x5324c68b12dd6339,
    0xd3f6fc16ebca5e04,
    0x88f4bb1ca6bcf585,
    0x2b31e9e3d06c32e6,
    0x3aff322e62439fd0,
    0x09befeb9fad487c3,
    0x4c2ebe687989a9b4,
    0x0f9d37014bf60a11,
    0x538484c19ef38c95,
    0x2865a5f206b06fba,
    0xf93f87b7442e45d4,
    0xf78f69a51539d749,
    0xb573440e5a884d1c,
    0x31680a88f8953031,
    0xfdc20d2b36ba7c3e,
    0x3d32907604691b4d,
    0xa63f9a49c2c1b110,
    0x0fcf80dc33721d54,
    0xd3c36113404ea4a9,
    0x645a1cac083126ea,
    0x3d70a3d70a3d70a4,
    0xcccccccccccccccd,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x0000000000000000,
    0x4000000000000000,
    0x5000000000000000,
    0xa400000000000000,
    0x4d00000000000000,
    0xf020000000000000,
    0x6c28000000000000,
    0xc732000000000000,
    0x3c7f400000000000,
    0x4b9f100000000000,
    0x1e86d40000000000,
    0x1314448000000000,
    0x17d955a000000000,
    0x5dcfab0800000000,
    0x5aa1cae500000000,
    0xf14a3d9e40000000,
    0x6d9ccd05d0000000,
    0xe4820023a2000000,
    0xdda2802c8a800000,
    0xd50b2037ad200000,
    0x4526f422cc340000,
    0x9670b12b7f410000,
    0x3c0cdd765f114000,
    0xa5880a69fb6ac800,
    0x8eea0d047a457a00,
    0x72a4904598d6d880,
    0x47a6da2b7f864750,
    0x999090b65f67d924,
    0xfff4b4e3f741cf6d,
    0xbff8f10e7a8921a5,
    0xaff72d52192b6a0e,
    0x9bf4f8a69f764491,
    0x02f236d04753d5b5,
    0x01d762422c946591,
    0x424d3ad2b7b97ef6,
    0xd2e0898765a7deb3,
    0x63cc55f49f88eb30,
    0x3cbf6b71c76b25fc,
    0x8bef464e3945ef7b,
    0x97758bf0e3cbb5ad,
    0x3d52eeed1cbea318,
    0x4ca7aaa863ee4bde,
    0x8fe8caa93e74ef6b,
    0xb3e2fd538e122b45,
    0x60dbbca87196b617,
    0xbc8955e946fe31ce,
    0x6babab6398bdbe42,
    0xc696963c7eed2dd2,
    0xfc1e1de5cf543ca3,
    0x3b25a55f43294bcc,
    0x49ef0eb713f39ebf,
    0x6e3569326c784338,
    0x49c2c37f07965405,
    0xdc33745ec97be907,
    0x69a028bb3ded71a4,
    0xc40832ea0d68ce0d,
    0xf50a3fa490c30191,
    0x792667c6da79e0fb,
    0x577001b891185939,
    0xed4c0226b55e6f87,
    0x544f8158315b05b5,
    0x696361ae3db1c722,
    0x03bc3a19cd1e38ea,
    0x04ab48a04065c724,
    0x62eb0d64283f9c77,
    0x3ba5d0bd324f8395,
    0xca8f44ec7ee3647a,
    0x7e998b13cf4e1ecc,
    0x9e3fedd8c321a67f,
    0xc5cfe94ef3ea101f,
    0xbba1f1d158724a13,
    0x2a8a6e45ae8edc98,
    0xf52d09d71a3293be,
    0x593c2626705f9c57,
    0x6f8b2fb00c77836d,
    0x0b6dfb9c0f956448,
    0x4724bd4189bd5ead,
    0x58edec91ec2cb658,
    0x2f2967b66737e3ee,
    0xbd79e0d20082ee75,
    0xecd8590680a3aa12,
    0xe80e6f4820cc9496,
    0x3109058d147fdcde,
    0xbd4b46f0599fd416,
    0x6c9e18ac7007c91b,
    0x03e2cf6bc604ddb1,
    0x84db8346b786151d,
    0xe612641865679a64,
    0x4fcb7e8f3f60c07f,
    0xe3be5e330f38f09e,
    0x5cadf5bfd3072cc6,
    0x73d9732fc7c8f7f7,
    0x2867e7fddcdd9afb,
    0xb281e1fd541501b9,
    0x1f225a7ca91a4227,
    0x3375788de9b06959,
    0x0052d6b1641c83af,
    0xc0678c5dbd23a49b,
    0xf840b7ba963646e1,
    0xb650e5a93bc3d899,
    0xa3e51f138ab4cebf,
    0xc66f336c36b10138,
    0xb80b0047445d4185,
    0xa60dc059157491e6,
    0x87c89837ad68db30,
    0x29babe4598c311fc,
    0xf4296dd6fef3d67b,
    0x1899e4a65f58660d,
    0x5ec05dcff72e7f90,
    0x76707543f4fa1f74,
    0x6a06494a791c53a9,
    0x0487db9d17636893,
    0x45a9d2845d3c42b7,
    0x0b8a2392ba45a9b3,
    0x8e6cac7768d7141f,
    0x3207d795430cd927,
    0x7f44e6bd49e807b9,
    0x5f16206c9c6209a7,
    0x36dba887c37a8c10,
    0xc2494954da2c978a,
    0xf2db9baa10b7bd6d,
    0x6f92829494e5acc8,
    0xcb772339ba1f17fa,
    0xff2a760414536efc,
    0xfef5138519684abb,
    0x7eb258665fc25d6a,
    0xef2f773ffbd97a62,
    0xaafb550ffacfd8fb,
    0x95ba2a53f983cf39,
    0xdd945a747bf26184,
    0x94f971119aeef9e5,
    0x7a37cd5601aab85e,
    0xac62e055c10ab33b,
    0x577b986b314d600a,
    0xed5a7e85fda0b80c,
    0x14588f13be847308,
    0x596eb2d8ae258fc9,
    0x6fca5f8ed9aef3bc,
    0x25de7bb9480d5855,
    0xaf561aa79a10ae6b,
    0x1b2ba1518094da05,
    0x90fb44d2f05d0843,
    0x353a1607ac744a54,
    0x42889b8997915ce9,
    0x69956135febada12,
    0x43fab9837e699096,
    0x94f967e45e03f4bc,
    0x1d1be0eebac278f6,
    0x6462d92a69731733,
    0x7d7b8f7503cfdcff,
    0x5cda735244c3d43f,
    0x3a0888136afa64a8,
    0x088aaa1845b8fdd1,
    0x8aad549e57273d46,
    0x36ac54e2f678864c,
    0x84576a1bb416a7de,
    0x656d44a2a11c51d6,
    0x9f644ae5a4b1b326,
    0x873d5d9f0dde1fef,
    0xa90cb506d155a7eb,
    0x09a7f12442d588f3,
    0x0c11ed6d538aeb30,
    0x8f1668c8a86da5fb,
    0xf96e017d694487bd,
    0x37c981dcc395a9ad,
    0x85bbe253f47b1418,
    0x93956d7478ccec8f,
    0x387ac8d1970027b3,
    0x06997b05fcc0319f,
    0x441fece3bdf81f04,
    0xd527e81cad7626c4,
    0x8a71e223d8d3b075,
    0xf6872d5667844e4a,
    0xb428f8ac016561dc,
    0xe13336d701beba53,
    0xecc0024661173474,
    0x27f002d7f95d0191,
    0x31ec038df7b441f5,
    0x7e67047175a15272,
    0x0f0062c6e984d387,
    0x52c07b78a3e60869,
    0xa7709a56ccdf8a83,
    0x88a66076400bb692,
    0x6acff893d00ea436,
    0x0583f6b8c4124d44,
    0xc3727a337a8b704b,
    0x744f18c0592e4c5d,
    0x1162def06f79df74,
    0x8addcb5645ac2ba9,
    0x6d953e2bd7173693,
    0xc8fa8db6ccdd0438,
    0x1d9c9892400a22a3,
    0x2503beb6d00cab4c,
    0x2e44ae64840fd61e,
    0x5ceaecfed289e5d3,
    0x7425a83e872c5f48,
    0xd12f124e28f7771a,
    0x82bd6b70d99aaa70,
    0x636cc64d1001550c,
    0x3c47f7e05401aa4f,
    0x65acfaec34810a72,
    0x7f1839a741a14d0e,
    0x1ede48111209a051,
    0x934aed0aab460433,
    0xf81da84d56178540,
    0x36251260ab9d668f,
    0xc1d72b7c6b42601a,
    0xb24cf65b8612f820,
    0xdee033f26797b628,
    0x169840ef017da3b2,
    0x8e1f289560ee864f,
    0xf1a6f2bab92a27e3,
    0xae10af696774b1dc,
    0xacca6da1e0a8ef2a,
    0x17fd090a58d32af4,
    0xddfc4b4cef07f5b1,
    0x4abdaf101564f98f,
    0x9d6d1ad41abe37f2,
    0x84c86189216dc5ee,
    0x32fd3cf5b4e49bb5,
    0x3fbc8c33221dc2a2,
    0x0fabaf3feaa5334b,
    0x29cb4d87f2a7400f,
    0x743e20e9ef511013,
    0x914da9246b255417,
    0x1ad089b6c2f7548f,
    0xa184ac2473b529b2,
    0xc9e5d72d90a2741f,
    0x7e2fa67c7a658893,
    0xddbb901b98feeab8,
    0x552a74227f3ea566,
    0xd53a88958f872760,
    0x8a892abaf368f138,
    0x2d2b7569b0432d86,
    0x9c3b29620e29fc74,
    0x8349f3ba91b47b90,
    0x241c70a936219a74,
    0xed238cd383aa0111,
    0xf4363804324a40ab,
    0xb143c6053edcd0d6,
    0xdd94b7868e94050b,
    0xca7cf2b4191c8327,
    0xfd1c2f611f63a3f1,
    0xbc633b39673c8ced,
    0xd5be0503e085d814,
    0x4b2d8644d8a74e19,
    0xddf8e7d60ed1219f,
    0xcabb90e5c942b504,
    0x3d6a751f3b936244,
    0x0cc512670a783ad5,
    0x27fb2b80668b24c6,
    0xb1f9f660802dedf7,
    0x5e7873f8a0396974,
    0xdb0b487b6423e1e9,
    0x91ce1a9a3d2cda63,
    0x7641a140cc7810fc,
    0xa9e904c87fcb0a9e,
    0x546345fa9fbdcd45,
    0xa97c177947ad4096,
    0x49ed8eabcccc485e,
    0x5c68f256bfff5a75,
    0x73832eec6fff3112,
    0xc831fd53c5ff7eac,
    0xba3e7ca8b77f5e56,
    0x28ce1bd2e55f35ec,
    0x7980d163cf5b81b4,
    0xd7e105bcc3326220,
    0x8dd9472bf3fefaa8,
    0xb14f98f6f0feb952,
    0x6ed1bf9a569f33d4,
    0x0a862f80ec4700c9,
    0xcd27bb612758c0fb,
    0x8038d51cb897789d,
    0xe0470a63e6bd56c4,
    0x1858ccfce06cac75,
    0x0f37801e0c43ebc9,
    0xd30560258f54e6bb,
    0x47c6b82ef32a206a,
    0x4cdc331d57fa5442,
    0xe0133fe4adf8e953,
    0x58180fddd97723a7,
    0x570f09eaa7ea7649,
    0x2cd2cc6551e513db,
    0xf8077f7ea65e58d2,
    0xfb04afaf27faf783,
    0x79c5db9af1f9b564,
    0x18375281ae7822bd,
    0x8f2293910d0b15b6,
    0xb2eb3875504ddb23,
    0x5fa60692a46151ec,
    0xdbc7c41ba6bcd334,
    0x12b9b522906c0801,
    0xd768226b34870a01,
    0xe6a1158300d46641,
    0x60495ae3c1097fd1,
    0x385bb19cb14bdfc5,
    0x46729e03dd9ed7b6,
    0x6c07a2c26a8346d2,
    0xc7098b7305241886,
    0xb8cbee4fc66d1ea8,
];

/// `x[0..n] = x[0..n] * m + add` in place for `m >= 1`, returning the new length after writing a
/// nonzero top carry to `x[n]`. Modular arithmetic is exact because every limb carries explicitly.
#[inline(always)]
fn big64_mul_add(x: &mut [u64], n: u64, m: u64, add: u64) -> u64 {
    let mut carry: u64 = add;
    let mut i: u64 = 0;
    while i < n {
        let xi: u64 = x[i as usize];
        let lo: u64 = xi.wrapping_mul(m);
        let sum: u64 = lo.wrapping_add(carry);
        carry = mul_hi(xi, m).wrapping_add(if sum < lo { 1 } else { 0 });
        x[i as usize] = sum;
        i = i.wrapping_add(1);
    }
    if carry != 0 {
        x[n as usize] = carry;
        n.wrapping_add(1)
    } else {
        n
    }
}
/// Multiplies `x[0..n]` in place by `5^e`, returning the new length.
#[inline]
fn big64_mul_pow5(x: &mut [u64], n_in: u64, e_in: u64) -> u64 {
    let mut n: u64 = n_in;
    let mut e: u64 = e_in;
    while e >= 27 {
        n = big64_mul_add(x, n, 7450580596923828125, 0);
        e = e.wrapping_sub(27);
    }
    if e != 0 {
        n = big64_mul_add(x, n, POW5_U64[e as usize], 0);
    }
    n
}
/// Returns the sign of `a * 2^e - b * 2^h`, shifting only the smaller-exponent side logically.
#[inline(always)]
fn big64_cmp_pow2(a: &[u64], na: u64, e: i64, b: &[u64], nb: u64, h: i64) -> i8 {
    if h >= e {
        big64_cmp_shl(a, na, b, nb, h.wrapping_sub(e) as u64)
    } else {
        0i8.wrapping_sub(big64_cmp_shl(b, nb, a, na, e.wrapping_sub(h) as u64))
    }
}
/// Reads the digits of `bytes[from..to]` (with at most one `'.'`) into `d`, skipping leading
/// zeros and setting `digits` to the significant-digit count held.
#[cold]
fn big64_from_decimal(
    d: &mut [u64],
    bytes: &[u8],
    from: u64,
    to: u64,
    e: &mut i64,
    digits: &mut u64,
) -> u64 {
    let mut i: u64 = from;
    let mut seen_point: bool = false;
    while i < to {
        let b: u8 = bytes[i as usize];
        if b == b'0' {
            if seen_point {
                *e = (*e).wrapping_sub(1);
            }
            i = i.wrapping_add(1);
        } else if b == b'.' && !seen_point {
            seen_point = true;
            i = i.wrapping_add(1);
        } else {
            break;
        }
    }
    if i == to {
        *digits = 0;
        return 0;
    }
    let first: u64 = i;
    if !seen_point {
        let mut j: u64 = i;
        let mut count: u64 = 0;
        while j < to && bytes[j as usize] != b'.' {
            count = count.wrapping_add(1);
            j = j.wrapping_add(1);
        }
        *e = (*e).wrapping_add(count as i64);
    }
    let mut nd: u64 = 0;
    let dn: u64 = big64_append_digits(d, 0, 0, bytes, first, to, e, &mut nd);
    *digits = nd;
    dn
}
/// The `f64` nearest `d * 10^e`, ties to even, stepped from `guess` until the value lies between
/// the midpoints to its neighbors.
#[cold]
fn nearest_f64(d: &mut [u64], dn: u64, e: i64, guess: f64) -> f64 {
    let mut p5: [u64; 44] = [0u64; 44];
    let mut b: [u64; 44] = [0u64; 44];
    p5[0] = 1;
    let mut pn: u64 = 1;
    let mut na: u64 = dn;
    if e > 0 {
        na = big64_mul_pow5(d, dn, e as u64);
    } else if e < 0 {
        pn = big64_mul_pow5(&mut p5, 1, 0i64.wrapping_sub(e) as u64);
    }
    let inf: u64 = F64_INF_BITS;
    let start: u64 = if guess == 1.0 / 0.0 {
        inf.wrapping_sub(1)
    } else {
        guess.to_bits()
    };
    let bits: u64 = {
        let mut bits: u64 = start;
        loop {
            let mut k: i64 = 0;
            let m: u64 = finite_f64_parts(bits, &mut k);
            let nb: u64 = big64_mul_copy(&mut b, &p5, pn, 2u64.wrapping_mul(m).wrapping_add(1));
            let above: i8 = big64_cmp_pow2(d, na, e, &b, nb, k.wrapping_sub(1));
            let mut below: i8 = 1;
            if above < 0 && bits != 0 {
                if m == 4503599627370496 && k > -1074 {
                    let nb2: u64 =
                        big64_mul_copy(&mut b, &p5, pn, 4u64.wrapping_mul(m).wrapping_sub(1));
                    below = big64_cmp_pow2(d, na, e, &b, nb2, k.wrapping_sub(2));
                } else {
                    let nb3: u64 =
                        big64_mul_copy(&mut b, &p5, pn, 2u64.wrapping_mul(m).wrapping_sub(1));
                    below = big64_cmp_pow2(d, na, e, &b, nb3, k.wrapping_sub(1));
                }
            }
            if above > 0 && bits.wrapping_add(1) == inf {
                break inf;
            } else if above > 0 {
                {
                    bits = bits.wrapping_add(1);
                    continue;
                };
            } else if above == 0 {
                break if bits % 2 == 0 {
                    bits
                } else {
                    bits.wrapping_add(1)
                };
            } else if below < 0 {
                {
                    bits = bits.wrapping_sub(1);
                    continue;
                };
            } else if below == 0 {
                break if bits % 2 == 0 {
                    bits
                } else {
                    bits.wrapping_sub(1)
                };
            } else {
                break bits;
            }
        }
    };
    f64::from_bits(bits)
}
/// Exact powers of five `5^0..=5^27` as `u64` (the largest fitting in 64 bits).
const POW5_U64: [u64; 28] = [
    1,
    5,
    25,
    125,
    625,
    3125,
    15625,
    78125,
    390625,
    1953125,
    9765625,
    48828125,
    244140625,
    1220703125,
    6103515625,
    30517578125,
    152587890625,
    762939453125,
    3814697265625,
    19073486328125,
    95367431640625,
    476837158203125,
    2384185791015625,
    11920928955078125,
    59604644775390625,
    298023223876953125,
    1490116119384765625,
    7450580596923828125,
];

/// Returns the sign of `a - (b << sh)` without allocating or shifting a big natural.
#[inline]
fn big64_cmp_shl(a: &[u64], na: u64, b: &[u64], nb: u64, sh: u64) -> i8 {
    if na == 0 {
        return if nb == 0 { 0 } else { -1 };
    }
    if nb == 0 {
        return 1;
    }
    let ba: u64 = (na << 6u64).wrapping_sub(a[na.wrapping_sub(1) as usize].leading_zeros() as u64);
    let bb: u64 = (nb << 6u64)
        .wrapping_sub(b[nb.wrapping_sub(1) as usize].leading_zeros() as u64)
        .wrapping_add(sh);
    if ba < bb {
        return -1;
    }
    if ba > bb {
        return 1;
    }
    let sw: u64 = sh >> 6u64;
    let sr: u64 = sh & 63;
    if sr == 0 {
        let mut i: u64 = na;
        while i > 0 {
            i = i.wrapping_sub(1);
            let av: u64 = a[i as usize];
            let bv: u64 = if i >= sw {
                b[i.wrapping_sub(sw) as usize]
            } else {
                0
            };
            if av < bv {
                return -1;
            }
            if av > bv {
                return 1;
            }
        }
        0
    } else {
        let rs: u64 = 64u64.wrapping_sub(sr);
        let mut i: u64 = na;
        while i > 0 {
            i = i.wrapping_sub(1);
            let av: u64 = a[i as usize];
            let mut bv: u64 = 0;
            if i >= sw {
                let j: u64 = i.wrapping_sub(sw);
                let hi: u64 = if j < nb {
                    b[j as usize].wrapping_shl(sr as u32)
                } else {
                    0
                };
                let lo: u64 = if j > 0 {
                    b[j.wrapping_sub(1) as usize].wrapping_shr(rs as u32)
                } else {
                    0
                };
                bv = hi | lo;
            }
            if av < bv {
                return -1;
            }
            if av > bv {
                return 1;
            }
        }
        0
    }
}
/// Writes `src[0..ns] * m` (`m >= 1`) into `dst`, returning the normalized length.
#[inline]
fn big64_mul_copy(dst: &mut [u64], src: &[u64], ns: u64, m: u64) -> u64 {
    if ns == 0 {
        return 0;
    }
    let mut carry: u64 = 0;
    let mut i: u64 = 0;
    while i < ns {
        let si: u64 = src[i as usize];
        let lo: u64 = si.wrapping_mul(m);
        let sum: u64 = lo.wrapping_add(carry);
        carry = mul_hi(si, m).wrapping_add(if sum < lo { 1 } else { 0 });
        dst[i as usize] = sum;
        i = i.wrapping_add(1);
    }
    if carry != 0 {
        dst[ns as usize] = carry;
        ns.wrapping_add(1)
    } else {
        ns
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    /// Rust's parser documents the same grammar and rounding.
    fn same(s: &str) {
        let got = parse_f64_bytes(s.as_bytes()).ok().map(f64::to_bits);
        let want = s.parse::<f64>().ok().map(f64::to_bits);
        let nan = |x: Option<u64>| x.is_some_and(|x| f64::from_bits(x).is_nan());
        assert!(
            got == want || nan(got) && nan(want),
            "{s:?}: {got:x?} {want:x?}"
        );
    }

    fn next(x: &mut u64) -> u64 {
        *x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *x ^ (*x >> 29)
    }

    #[test]
    fn numbers_of_all_sizes_read_back_and_agree_with_rust() {
        let mut r = 7;
        for _ in 0..40_000 {
            let x = f64::from_bits(next(&mut r));
            if x.is_finite() {
                same(&format!("{x}"));
                same(&format!("{x:e}"));
                same(&format!("{x:.17e}"));
                same(&format!("{x:.25e}"));
            }
            let (a, b) = (next(&mut r) >> (r % 64), next(&mut r) >> (r % 61));
            same(&format!("{a}.{b}"));
            same(&format!("-{a}.{b}e{}", (r % 700) as i64 - 350));
            same(&format!("+.{b}"));
            same(&format!("{a}{b}{a}"));
        }
    }

    #[test]
    fn ties_and_limits_agree_with_rust() {
        for bits in [
            0,
            1,
            2,
            0xf_ffff_ffff_ffff,
            0x10_0000_0000_0000,
            0x7fef_ffff_ffff_ffff,
            0x3ff0_0000_0000_0000,
        ] {
            // Exactly between two neighbors, and one digit to each side of it.
            let x = f64::from_bits(bits);
            let up = f64::from_bits(bits + 1);
            if up.is_finite() {
                let (a, b) = (format!("{x:.1100}"), format!("{up:.1100}"));
                let mut mid = Vec::new();
                let mut rem = 0;
                for (p, q) in a.bytes().zip(b.bytes()).skip(a.len().abs_diff(b.len())) {
                    if p == b'.' {
                        mid.push(b'.');
                        continue;
                    }
                    let sum = rem * 10 + (p - b'0') + (q - b'0');
                    mid.push(b'0' + sum / 2 % 10);
                    rem = sum % 2;
                }
                let mid = String::from_utf8(mid).unwrap();
                for s in [mid.clone(), format!("{mid}1"), format!("{mid}0")] {
                    same(&s);
                }
            }
        }
        for s in [
            "",
            "+",
            "-",
            ".",
            "e",
            "1e",
            "1e+",
            "1e-",
            ".e1",
            "1.",
            ".1",
            "1..2",
            "1.2.3",
            " 1",
            "1 ",
            "0x1",
            "1_0",
            "inf",
            "-Infinity",
            "+iNf",
            "nan",
            "-NaN",
            "infinit",
            "nano",
            "1e400",
            "1e-400",
            "-0",
            "-0.0e5",
            "0e999999999999999999999",
            "1e99999999999999999999",
            "1e-99999999999999999999",
            "2.2250738585072011e-308",
            "4.9406564584124654e-324",
            "2.4703282292062327e-324",
            "2.4703282292062328e-324",
            "1.7976931348623157e308",
            "1.7976931348623159e308",
            "9007199254740993",
            "9007199254740992.99999999999999999999",
            "18446744073709551616",
            "0.000000000000000000000000000001",
        ] {
            same(s);
        }
        for n in 0..60 {
            let (zeros, nines) = ("0".repeat(n), "9".repeat(n));
            for s in [
                format!("{zeros}1"),
                format!("0.{zeros}1"),
                format!("1{zeros}"),
                format!("1{zeros}.5"),
                nines.clone(),
                format!("{nines}.{nines}"),
                format!("0.{nines}"),
                format!("{nines}x"),
                format!("{nines}."),
                format!("{nines}e-{n}"),
            ] {
                same(&s);
            }
        }
    }
}
