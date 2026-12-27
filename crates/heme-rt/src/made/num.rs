//! Translated from `std.num`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/parse.blood
#[inline]
pub fn digit_value(b: u8) -> u8 {
    rt::DIGIT_LUT[b as u64 as usize]
}

// std/parse.blood
/// `s` as a boolean: strictly `"true"` or `"false"`, case-sensitive. Any other text fails
/// `Malformed { at: 0 }`.
#[inline]
pub fn parse_bool(s: &str) -> Result<bool, Malformed> {
    if s == "true" {
        Ok(true)
    } else if s == "false" {
        Ok(false)
    } else {
        Err(Malformed { at: 0 })
    }
}

// std/parse/float.blood
/// Parses an `f32` from `s`, delegating zero-copy to `std.num.parse_f32_bytes`.
#[inline]
pub fn parse_f32(s: &str) -> Result<f32, Malformed> {
    rt::num::parse_f32_bytes(s.as_bytes())
}

// std/parse/float.blood
/// A decimal number with the same syntax and `Malformed { at }` offsets as `parse_f64_bytes`,
/// rounded once directly to the nearest `f32` (ties to even), yielding signed infinity or zero out
/// of range and quiet `NaN` for `nan`. Every binary32 midpoint is exact in `f64`, so double
/// rounding can occur only when the correctly rounded `f64` equals an exact `f32` midpoint; only
/// that case compares the original decimal against the midpoint via `f32_midpoint_cmp`.
#[inline]
pub fn parse_f32_bytes(bytes: &[u8]) -> Result<f32, Malformed> {
    let v: f64 = rt::num::parse_f64_bytes(bytes)?;
    let vb: u64 = v.to_bits();
    let fe: u64 = (vb >> 52u64) & 0x7ff;
    if (vb & 0x1fff_ffff) != 0x1000_0000 && fe < 0x7ff && fe.wrapping_sub(873) >= 24 {
        return Ok(v as f32);
    }
    rt::parse_f32_slow(bytes, vb)
}

// std/parse/float.blood
/// Parses an `f64` from `s`, delegating zero-copy to `std.num.parse_f64_bytes`.
#[inline]
pub fn parse_f64(s: &str) -> Result<f64, Malformed> {
    rt::num::parse_f64_bytes(s.as_bytes())
}

// std/parse/float.blood
/// A decimal number: an optional sign, digits with an optional `.` (at least one digit on some
/// side), then an optional exponent (`e` or `E`, an optional sign, digits); or `inf`, `infinity`
/// or `nan` in any case. Gives the nearest `f64` (ties to even), and an infinity or zero out of
/// range, as in Rust. Uses 128-bit SIMD and SWAR scanning, exact integer/short-decimal hardware
/// conversion, and 128-bit Eisel-Lemire for `<= 19` significant digits before falling back to
/// `parse_f64_general`.
#[inline]
pub fn parse_f64_bytes(bytes: &[u8]) -> Result<f64, Malformed> {
    let len: u64 = bytes.len() as u64;
    if len == 0 {
        return Err(Malformed { at: 0 });
    }
    let b0: u8 = bytes[0];
    let neg: bool = b0 == b'-';
    let start: u64 = if neg || b0 == b'+' { 1 } else { 0 };
    let sb: u64 = (if neg { 1 } else { 0 }) << 63u64;
    let rem: u64 = len.wrapping_sub(start);
    let mut w: u64 = 0;
    let mut i: u64 = 0;
    let mut exp: i64 = 0;
    if rem >= 16 {
        let d4: u32 = load_u32_le(bytes, start) ^ 0x3030_3030;
        let bad4: u32 = rt::swar4_non_dec(d4);
        if bad4 == 0 {
            if rem == 16 {
                let d16: U8x16 = U8x16::load(bytes, start as usize) ^ U8x16::splat(48);
                if !d16.gt(U8x16::splat(9u8)).any() {
                    // 16 digits (`< 10^16 < 2^63`): signed `i64 -> f64` rounds once to nearest-even.
                    // 16 digits (`< 10^16 < 2^63`): signed `i64 -> f64` rounds once to nearest-even.
                    return Ok(f64::from_bits(
                        (rt::simd16_dec(d16) as i64 as f64).to_bits() | sb,
                    ));
                }
            }
            return rt::parse_f64_long_int(bytes, start, 0, false);
        }
        let tz4: u32 = bad4.trailing_zeros() as u32 & 24;
        if tz4 != 0 && (d4.wrapping_shr(tz4) & 255) == 0x1e {
            w = rt::swar4_dec(d4 << (32u32.wrapping_sub(tz4) & 31));
            let frac_start: u64 = start.wrapping_add((tz4 >> 3u32) as u64).wrapping_add(1);
            let rem_f: u64 = len.wrapping_sub(frac_start);
            // `rem >= 16` and `tz4 >> 3 <= 3`, so `len >= 16` and `rem_f >= 12`.
            // `rem >= 16` and `tz4 >> 3 <= 3`, so `len >= 16` and `rem_f >= 12`.
            if rem_f < 16 {
                let raw16: U8x16 =
                    U8x16::load(bytes, len.wrapping_sub(16) as usize) ^ U8x16::splat(48);
                let d16: U8x16 = raw16 & U8x16::load(&rt::SIMD_DEC_MASK[..32], rem_f as usize);
                if d16.gt(U8x16::splat(9u8)).any() {
                    return rt::parse_f64_long_int(bytes, frac_start.wrapping_sub(1), w, true);
                }
                w = w
                    .wrapping_mul(rt::POW10_16[(rem_f & 15) as usize])
                    .wrapping_add(rt::simd16_dec(d16));
                return rt::f64_from_parts(bytes, w, 0i64.wrapping_sub(rem_f as i64), sb);
            }
            let d16: U8x16 = U8x16::load(bytes, frac_start as usize) ^ U8x16::splat(48);
            let bad_m: u32 = d16.gt(U8x16::splat(9u8)).bitmask();
            if bad_m == 0 {
                w = w
                    .wrapping_mul(10000000000000000)
                    .wrapping_add(rt::simd16_dec(d16));
                i = frac_start.wrapping_add(16);
                if i < len {
                    if w == 0 {
                        return rt::parse_f64_trunc(bytes, i, 0, -16, true);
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
                        return rt::parse_f64_trunc(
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
                        .wrapping_mul(rt::POW10_16[(kf & 15) as usize])
                        .wrapping_add(rt::simd16_dec(
                            d16.swizzle(U8x16::load(&rt::SIMD_DEC_SHUF[..32], kf as usize)),
                        ));
                }
                i = frac_start.wrapping_add(kf);
            }
            exp = 0i64.wrapping_sub(i.wrapping_sub(frac_start) as i64);
        } else if tz4 != 0 {
            w = rt::swar4_dec(d4 << (32u32.wrapping_sub(tz4) & 31));
            i = start.wrapping_add((tz4 >> 3u32) as u64);
        } else {
            return rt::parse_f64_fallback(bytes);
        }
    } else if rem >= 8 {
        let d0: u64 = load_u64_le(bytes, start) ^ 0x3030_3030_3030_3030;
        let bad0: u64 = rt::swar8_non_dec(d0);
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
                    w = rt::swar8_dec(packed0);
                    if rem == 8 {
                        let mag: f64 = w as i64 as f64
                            / rt::POW10_F64[(7u64.wrapping_sub(dot_lane) & 7) as usize];
                        return Ok(f64::from_bits(mag.to_bits() | sb));
                    }
                    let (wt, it, _): (u64, u64, bool) =
                        rt::f64_tail_digits(bytes, start.wrapping_add(8), len, w);
                    w = wt;
                    i = it;
                    if i == len {
                        // `rem in 9..=15` with `.` => at most 14 digits (`< 2^53`) and `<= 14` frac digits.
                        // `rem in 9..=15` with `.` => at most 14 digits (`< 2^53`) and `<= 14` frac digits.
                        let mag: f64 = w as i64 as f64
                            / rt::POW10_F64[(len.wrapping_sub(frac_start) & 15) as usize];
                        return Ok(f64::from_bits(mag.to_bits() | sb));
                    }
                    exp = 0i64.wrapping_sub(i.wrapping_sub(frac_start) as i64);
                } else {
                    let elane: u64 = (bad0b.trailing_zeros() as u64 >> 3u64) & 7;
                    if elane <= dot_lane.wrapping_add(1) && dot_lane == 0 {
                        return rt::parse_f64_fallback(bytes);
                    }
                    w = rt::swar8_dec(packed0 << ((8u64.wrapping_sub(elane) << 3u64) & 63));
                    i = start.wrapping_add(elane);
                    exp = 0i64.wrapping_sub(elane.wrapping_sub(dot_lane).wrapping_sub(1) as i64);
                }
            } else {
                if dot_lane == 0 {
                    return rt::parse_f64_fallback(bytes);
                }
                w = rt::swar8_dec(d0 << ((8u64.wrapping_sub(dot_lane) << 3u64) & 63));
                i = start.wrapping_add(dot_lane);
            }
        } else {
            let w0: u64 = rt::swar8_dec(d0);
            if rem == 8 {
                return Ok(f64::from_bits((w0 as i64 as f64).to_bits() | sb));
            }
            let (wt, it, dot): (u64, u64, bool) =
                rt::f64_tail_digits(bytes, start.wrapping_add(8), len, w0);
            if dot {
                return rt::parse_f64_long_int(bytes, it, wt, true);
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
        let bad: u64 = rt::swar8_non_dec(d8);
        if bad == 0 {
            return Ok(f64::from_bits(
                (rt::swar8_dec(d8) as i64 as f64).to_bits() | sb,
            ));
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
                let mag: f64 = rt::swar8_dec(packed) as i64 as f64
                    / rt::POW10_F64[(7u64.wrapping_sub(dot_lane) & 7) as usize];
                return Ok(f64::from_bits(mag.to_bits() | sb));
            }
            let elane: u64 = (bad2.trailing_zeros() as u64 >> 3u64) & 7;
            if elane <= dot_lane.wrapping_add(1) && dot_lane <= base {
                return rt::parse_f64_fallback(bytes);
            }
            w = rt::swar8_dec(packed << ((8u64.wrapping_sub(elane) << 3u64) & 63));
            i = start.wrapping_add(elane).wrapping_sub(base);
            exp = 0i64.wrapping_sub(elane.wrapping_sub(dot_lane).wrapping_sub(1) as i64);
        } else {
            let lane: u64 = tz >> 3u64;
            if lane <= base {
                return rt::parse_f64_fallback(bytes);
            }
            w = rt::swar8_dec(d8 << ((8u64.wrapping_sub(lane) << 3u64) & 63));
            i = start.wrapping_add(lane).wrapping_sub(base);
        }
    } else {
        return rt::parse_f64_tiny(bytes, start, sb);
    }
    if i < len {
        exp = rt::f64_scan_exp(bytes, i, exp)?;
    }
    rt::f64_from_parts(bytes, w, exp, sb)
}

// std/parse.blood
/// `s` in decimal as an `i16` (`-32768..=32767`), with an optional leading `+` or `-`.
#[inline]
pub fn parse_i16(s: &str) -> Result<i16, rt::OneOf2<Malformed, Overflow>> {
    let v: i64 = rt::num::parse_i64(s)?;
    if v < i16::MIN as i64 || v > i16::MAX as i64 {
        return Err(rt::OneOf2::B(Overflow {}));
    }
    Ok(v as i16)
}

// std/parse.blood
/// `s` in decimal as an `i32` (`-2147483648..=2147483647`), with an optional leading `+` or `-`.
#[inline]
pub fn parse_i32(s: &str) -> Result<i32, rt::OneOf2<Malformed, Overflow>> {
    let v: i64 = rt::num::parse_i64(s)?;
    if v < i32::MIN as i64 || v > i32::MAX as i64 {
        return Err(rt::OneOf2::B(Overflow {}));
    }
    Ok(v as i32)
}

// std/parse.blood
/// `s` in decimal, with an optional leading `+` or `-`, delegating zero-copy to
/// [[std.num.parse_i64_bytes]].
#[inline]
pub fn parse_i64(s: &str) -> Result<i64, rt::OneOf2<Malformed, Overflow>> {
    rt::num::parse_i64_bytes(s.as_bytes())
}

// std/parse.blood
/// `bytes` in decimal as a whole-slice `i64`, with an optional leading `+` or `-`. No spaces,
/// `_`, or trailing bytes: trim or slice first. Fails `Malformed { at }` at the first invalid
/// byte (`bytes.len` when empty or a lone sign) and `Overflow` outside `i64.MIN..=i64.MAX`. For
/// prefix parsing from a cursor in radix `2..=36`, use [[std.bytes.parse_i64]].
#[inline]
pub fn parse_i64_bytes(bytes: &[u8]) -> Result<i64, rt::OneOf2<Malformed, Overflow>> {
    let len: u64 = bytes.len() as u64;
    if len.wrapping_sub(1) < 3 {
        let b0: u8 = bytes[0];
        let neg: bool = b0 == b'-';
        let from: u64 = if neg || b0 == b'+' { 1 } else { 0 };
        if from >= len {
            return Err(rt::OneOf2::A(Malformed { at: len }));
        }
        let c0: u8 = bytes[from as usize].wrapping_sub(48);
        if c0 > 9 {
            return Err(rt::OneOf2::A(Malformed { at: from }));
        }
        let mut mag: u64 = c0 as u64;
        let i1: u64 = from.wrapping_add(1);
        if i1 < len {
            let c1: u8 = bytes[i1 as usize].wrapping_sub(48);
            if c1 > 9 {
                return Err(rt::OneOf2::A(Malformed { at: i1 }));
            }
            mag = mag.wrapping_mul(10).wrapping_add(c1 as u64);
            let i2: u64 = from.wrapping_add(2);
            if i2 < len {
                let c2: u8 = bytes[i2 as usize].wrapping_sub(48);
                if c2 > 9 {
                    return Err(rt::OneOf2::A(Malformed { at: i2 }));
                }
                mag = mag.wrapping_mul(10).wrapping_add(c2 as u64);
            }
        }
        let sm: i64 = if neg { -1 } else { 0 };
        return Ok((mag as i64 ^ sm).wrapping_sub(sm));
    }
    rt::parse_i64_wide(bytes)
}

// std/parse.blood
/// `s` in base `radix` (2 to 36), with an optional leading `+` or `-`:
/// `parse_i64_radix("-ff", 16)` is `-255`.
#[inline]
pub fn parse_i64_radix(s: &str, radix: u8) -> Result<i64, rt::OneOf2<Malformed, Overflow>> {
    assert!(radix >= 2 && radix <= 36);
    if radix == 10 {
        return rt::num::parse_i64(s);
    }
    let b = s.as_bytes();
    if b.is_empty() {
        return Err(rt::OneOf2::A(Malformed { at: 0 }));
    }
    let b0: u8 = b[0];
    let neg: bool = b0 == b'-';
    let from: u64 = if neg || b0 == b'+' { 1 } else { 0 };
    let mag: u64 = if radix == 16 {
        rt::parse_hex_bytes(b, from)?
    } else if radix == 2 {
        rt::parse_bin_bytes(b, from)?
    } else if radix == 8 {
        rt::parse_oct_bytes(b, from)?
    } else {
        rt::parse_digits_general(b, from, radix)?
    };
    Ok(rt::signed_i64_from_mag(mag, neg).map_err(rt::OneOf2::B)?)
}

// std/parse.blood
/// `s` in decimal as an `i8` (`-128..=127`), with an optional leading `+` or `-`.
#[inline]
pub fn parse_i8(s: &str) -> Result<i8, rt::OneOf2<Malformed, Overflow>> {
    let v: i64 = rt::num::parse_i64(s)?;
    if v < i8::MIN as i64 || v > i8::MAX as i64 {
        return Err(rt::OneOf2::B(Overflow {}));
    }
    Ok(v as i8)
}

// std/parse.blood
/// `s` in decimal as a `u16` (`0..=65535`), with an optional leading `+`.
#[inline]
pub fn parse_u16(s: &str) -> Result<u16, rt::OneOf2<Malformed, Overflow>> {
    let v: u64 = rt::num::parse_u64(s)?;
    if v > u16::MAX as u64 {
        return Err(rt::OneOf2::B(Overflow {}));
    }
    Ok(v as u16)
}

// std/parse.blood
/// `s` in decimal as a `u32` (`0..=4294967295`), with an optional leading `+`.
#[inline]
pub fn parse_u32(s: &str) -> Result<u32, rt::OneOf2<Malformed, Overflow>> {
    let v: u64 = rt::num::parse_u64(s)?;
    if v > u32::MAX as u64 {
        return Err(rt::OneOf2::B(Overflow {}));
    }
    Ok(v as u32)
}

// std/parse.blood
/// `s` in decimal, with an optional leading `+`. No spaces or `_`: trim first.
#[inline(always)]
pub fn parse_u64(s: &str) -> Result<u64, rt::OneOf2<Malformed, Overflow>> {
    let b = s.as_bytes();
    let len: u64 = b.len() as u64;
    if len.wrapping_sub(1) < 3 {
        let c0: u64 = (b[0] as u64).wrapping_sub(48);
        if c0 <= 9 {
            let mut n: u64 = c0;
            if len >= 2 {
                let c1: u64 = (b[1] as u64).wrapping_sub(48);
                if c1 > 9 {
                    return Err(rt::OneOf2::A(Malformed { at: 1 }));
                }
                n = n.wrapping_mul(10).wrapping_add(c1);
                if len == 3 {
                    let c2: u64 = (b[2] as u64).wrapping_sub(48);
                    if c2 > 9 {
                        return Err(rt::OneOf2::A(Malformed { at: 2 }));
                    }
                    n = n.wrapping_mul(10).wrapping_add(c2);
                }
            }
            return Ok(n);
        }
        if b[0] != b'+' {
            return Err(rt::OneOf2::A(Malformed { at: 0 }));
        }
        if len == 1 {
            return Err(rt::OneOf2::A(Malformed { at: 1 }));
        }
        let p1: u64 = (b[1] as u64).wrapping_sub(48);
        if p1 > 9 {
            return Err(rt::OneOf2::A(Malformed { at: 1 }));
        }
        let mut pn: u64 = p1;
        if len == 3 {
            let p2: u64 = (b[2] as u64).wrapping_sub(48);
            if p2 > 9 {
                return Err(rt::OneOf2::A(Malformed { at: 2 }));
            }
            pn = pn.wrapping_mul(10).wrapping_add(p2);
        }
        return Ok(pn);
    }
    if len.wrapping_sub(8) <= 12 {
        return rt::parse_u64_wide(b);
    }
    rt::parse_u64_small(b)
}

// std/parse.blood
/// `s` in base `radix` (2 to 36), with an optional leading `+`: `parse_u64_radix("ff", 16)` is 255.
#[inline]
pub fn parse_u64_radix(s: &str, radix: u8) -> Result<u64, rt::OneOf2<Malformed, Overflow>> {
    assert!(radix >= 2 && radix <= 36);
    if radix == 10 {
        return rt::num::parse_u64(s);
    }
    let b = s.as_bytes();
    let from: u64 = if !b.is_empty() && b[0] == b'+' { 1 } else { 0 };
    if radix == 16 {
        return rt::parse_hex_bytes(b, from);
    }
    if radix == 2 {
        return rt::parse_bin_bytes(b, from);
    }
    if radix == 8 {
        return rt::parse_oct_bytes(b, from);
    }
    rt::parse_digits_general(b, from, radix)
}

// std/parse.blood
/// `s` in decimal as a `u8` (`0..=255`), with an optional leading `+`.
#[inline]
pub fn parse_u8(s: &str) -> Result<u8, rt::OneOf2<Malformed, Overflow>> {
    let v: u64 = rt::num::parse_u64(s)?;
    if v > u8::MAX as u64 {
        return Err(rt::OneOf2::B(Overflow {}));
    }
    Ok(v as u8)
}
