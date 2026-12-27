//! Text to integers, as Blood's `std.num` reads them. Translated from `std/parse.blood`.
use super::ParseError;
use super::bytes::{load_u32_le, load_u64_le};
use heme_simd::{U8x16, U8x32};

/// `bytes` in decimal as a whole-slice `i64`, with an optional leading `+` or `-`. No spaces,
/// `_`, or trailing bytes: trim or slice first. Fails `Malformed { at }` at the first invalid
/// byte (`bytes.len` when empty or a lone sign) and `Overflow` outside `i64.MIN..=i64.MAX`. For
/// prefix parsing from a cursor in radix `2..=36`, use [[std.bytes.parse_i64]].
#[inline]
pub fn parse_i64_bytes(bytes: &[u8]) -> Result<i64, ParseError> {
    let len: u64 = bytes.len() as u64;
    if len.wrapping_sub(1) < 3 {
        let b0: u8 = bytes[0];
        let neg: bool = b0 == b'-';
        let from: u64 = if neg || b0 == b'+' { 1 } else { 0 };
        if from >= len {
            return Err(ParseError::Malformed);
        }
        let c0: u8 = bytes[from as usize].wrapping_sub(48);
        if c0 > 9 {
            return Err(ParseError::Malformed);
        }
        let mut mag: u64 = c0 as u64;
        let i1: u64 = from.wrapping_add(1);
        if i1 < len {
            let c1: u8 = bytes[i1 as usize].wrapping_sub(48);
            if c1 > 9 {
                return Err(ParseError::Malformed);
            }
            mag = mag.wrapping_mul(10).wrapping_add(c1 as u64);
            let i2: u64 = from.wrapping_add(2);
            if i2 < len {
                let c2: u8 = bytes[i2 as usize].wrapping_sub(48);
                if c2 > 9 {
                    return Err(ParseError::Malformed);
                }
                mag = mag.wrapping_mul(10).wrapping_add(c2 as u64);
            }
        }
        let sm: i64 = if neg { -1 } else { 0 };
        return Ok((mag as i64 ^ sm).wrapping_sub(sm));
    }
    parse_i64_wide(bytes)
}

/// `s` in decimal, with an optional leading `+`. No spaces or `_`: trim first.
#[inline(always)]
pub fn parse_u64(s: &str) -> Result<u64, ParseError> {
    let b = s.as_bytes();
    let len: u64 = b.len() as u64;
    if len.wrapping_sub(1) < 3 {
        let c0: u64 = (b[0] as u64).wrapping_sub(48);
        if c0 <= 9 {
            let mut n: u64 = c0;
            if len >= 2 {
                let c1: u64 = (b[1] as u64).wrapping_sub(48);
                if c1 > 9 {
                    return Err(ParseError::Malformed);
                }
                n = n.wrapping_mul(10).wrapping_add(c1);
                if len == 3 {
                    let c2: u64 = (b[2] as u64).wrapping_sub(48);
                    if c2 > 9 {
                        return Err(ParseError::Malformed);
                    }
                    n = n.wrapping_mul(10).wrapping_add(c2);
                }
            }
            return Ok(n);
        }
        if b[0] != b'+' {
            return Err(ParseError::Malformed);
        }
        if len == 1 {
            return Err(ParseError::Malformed);
        }
        let p1: u64 = (b[1] as u64).wrapping_sub(48);
        if p1 > 9 {
            return Err(ParseError::Malformed);
        }
        let mut pn: u64 = p1;
        if len == 3 {
            let p2: u64 = (b[2] as u64).wrapping_sub(48);
            if p2 > 9 {
                return Err(ParseError::Malformed);
            }
            pn = pn.wrapping_mul(10).wrapping_add(p2);
        }
        return Ok(pn);
    }
    if len.wrapping_sub(8) <= 12 {
        return parse_u64_wide(b);
    }
    parse_u64_small(b)
}

/// `s` in base `radix` (2 to 36), with an optional leading `+`: `parse_u64_radix("ff", 16)` is 255.
#[inline]
pub fn parse_u64_radix(s: &str, radix: u8) -> Result<u64, ParseError> {
    assert!(radix >= 2 && radix <= 36);
    if radix == 10 {
        return parse_u64(s);
    }
    let b = s.as_bytes();
    let from: u64 = if !b.is_empty() && b[0] == b'+' { 1 } else { 0 };
    if radix == 16 {
        return parse_hex_bytes(b, from);
    }
    if radix == 2 {
        return parse_bin_bytes(b, from);
    }
    if radix == 8 {
        return parse_oct_bytes(b, from);
    }
    parse_digits_general(b, from, radix)
}

/// `s` in decimal, with an optional leading `+` or `-`, delegating zero-copy to
/// [[std.num.parse_i64_bytes]].
#[inline]
pub fn parse_i64(s: &str) -> Result<i64, ParseError> {
    parse_i64_bytes(s.as_bytes())
}

/// SWAR signed decimal parser for lengths `>= 4` (and `0`), taking a decoded byte slice once.
fn parse_i64_wide(b: &[u8]) -> Result<i64, ParseError> {
    let len: u64 = b.len() as u64;
    if len.wrapping_sub(8) <= 12 {
        let w0: u64 = load_u64_le(b, 0);
        let b0: u64 = w0 & 255;
        let neg: bool = b0 == 45;
        let has_sign: bool = (b0.wrapping_sub(43) & 253) == 0;
        let d0: u64 = (w0 ^ 0x3030_3030_3030_3030)
            & (if has_sign {
                0xFFFF_FFFF_FFFF_FF00
            } else {
                0xFFFF_FFFF_FFFF_FFFF
            });
        let bad0: u64 = swar8_non_dec(d0);
        if bad0 != 0 {
            return Err(ParseError::Malformed);
        }
        let n0: u64 = swar8_dec(d0);
        let mag: u64 = if len <= 16 {
            if len == 8 {
                n0
            } else if len == 9 {
                let last: u64 = b[8].wrapping_sub(48) as u64;
                if last > 9 {
                    return Err(ParseError::Malformed);
                } else {
                    n0.wrapping_mul(10).wrapping_add(last)
                }
            } else {
                let tail: u64 = len.wrapping_sub(8);
                let d1: u64 = load_u64_le(b, tail) ^ 0x3030_3030_3030_3030;
                let bad1: u64 = swar8_non_dec(d1);
                if bad1 != 0 {
                    return Err(ParseError::Malformed);
                }
                n0.wrapping_mul(POW10_U64[tail as usize])
                    .wrapping_add(swar8_dec(
                        d1 & (0xFFFF_FFFF_FFFF_FFFFu64 << ((8u64.wrapping_sub(tail) << 3u64) & 63)),
                    ))
            }
        } else {
            if len == 20 && !has_sign {
                return parse_i64_slow(b);
            }
            let d1: u64 = load_u64_le(b, 8) ^ 0x3030_3030_3030_3030;
            let bad1: u64 = swar8_non_dec(d1);
            if bad1 != 0 {
                return Err(ParseError::Malformed);
            }
            let n1: u64 = n0.wrapping_mul(100_000_000).wrapping_add(swar8_dec(d1));
            let tail: u64 = len.wrapping_sub(16);
            let off: u64 = len.wrapping_sub(8);
            let d2: u64 = load_u64_le(b, off) ^ 0x3030_3030_3030_3030;
            let bad2: u64 = swar8_non_dec(d2);
            if bad2 != 0 {
                return Err(ParseError::Malformed);
            }
            let m: u64 = n1
                .wrapping_mul(POW10_U64[(tail & 7) as usize])
                .wrapping_add(swar8_dec(
                    d2 & (0xFFFF_FFFF_FFFF_FFFFu64 << ((8u64.wrapping_sub(tail) << 3u64) & 63)),
                ));
            return signed_i64_from_mag(m, neg);
        };
        let sm: i64 = if neg { -1 } else { 0 };
        return Ok((mag as i64 ^ sm).wrapping_sub(sm));
    }
    if len.wrapping_sub(4) < 4 {
        let w0: u32 = load_u32_le(b, 0);
        let b0: u32 = w0 & 255;
        let neg: bool = b0 == 45;
        let has_sign: bool = (b0.wrapping_sub(43) & 253) == 0;
        let d0: u32 = (w0 ^ 0x3030_3030) & (if has_sign { 0xFFFF_FF00 } else { 0xFFFF_FFFF });
        let bad0: u32 = swar4_non_dec(d0);
        if bad0 != 0 {
            return Err(ParseError::Malformed);
        }
        let hi: u64 = swar4_dec(d0);
        let mag: u64 = if len == 4 {
            hi
        } else {
            let tail: u64 = len.wrapping_sub(4);
            let d1: u32 = load_u32_le(b, tail) ^ 0x3030_3030;
            let bad1: u32 = swar4_non_dec(d1);
            if bad1 != 0 {
                return Err(ParseError::Malformed);
            }
            let m1: u32 =
                d1 & (0xFFFF_FFFFu32 << (((4u64.wrapping_sub(tail) as u32) << 3u32) & 31));
            hi.wrapping_mul(POW10_U64[(tail & 3) as usize])
                .wrapping_add(swar4_dec(m1))
        };
        let sm: i64 = if neg { -1 } else { 0 };
        return Ok((mag as i64 ^ sm).wrapping_sub(sm));
    }
    parse_i64_slow(b)
}

/// SWAR unsigned decimal parser for lengths 8..=20, taking a decoded byte slice once.
#[inline(always)]
fn parse_u64_wide(b: &[u8]) -> Result<u64, ParseError> {
    assert!(b.len() >= 8 && b.len() <= 20);
    let len: u64 = b.len() as u64;
    let w0: u64 = load_u64_le(b, 0);
    let mut d0: u64 = w0 ^ 0x3030_3030_3030_3030;
    let bad0: u64 = swar8_non_dec(d0);
    if bad0 != 0 {
        // '+' is 0x2b: 0x2b ^ 0x30 = 0x1b, 0x1b + 0x06 = 0x21 (no carry into byte 1).
        if (d0 & 255) != 0x1b {
            return Err(ParseError::Malformed);
        }
        let rest_bad: u64 = bad0 & 0xFFFF_FFFF_FFFF_FF00;
        if rest_bad != 0 {
            return Err(ParseError::Malformed);
        }
        d0 &= 0xFFFF_FFFF_FFFF_FF00;
    }
    let n: u64 = swar8_dec(d0);
    if len <= 16 {
        let tail: u64 = len.wrapping_sub(8);
        // Mask zero bytes pass swar8_non_dec(0) == 0; mask keeps only new tail digits.
        let d1: u64 = load_u64_le(b, tail) ^ 0x3030_3030_3030_3030;
        let m1: u64 = d1 & POW10_U64[9u64.wrapping_add(tail) as usize];
        let bad1: u64 = swar8_non_dec(m1);
        if bad1 != 0 {
            return Err(ParseError::Malformed);
        }
        return Ok(n
            .wrapping_mul(POW10_U64[tail as usize])
            .wrapping_add(swar8_dec(m1)));
    }
    let d1: u64 = load_u64_le(b, 8) ^ 0x3030_3030_3030_3030;
    let bad1: u64 = swar8_non_dec(d1);
    if bad1 != 0 {
        return Err(ParseError::Malformed);
    }
    let hi16: u64 = n.wrapping_mul(100_000_000).wrapping_add(swar8_dec(d1));
    let tail: u64 = len.wrapping_sub(16);
    let d2: u32 = load_u32_le(b, len.wrapping_sub(4)) ^ 0x3030_3030;
    let m2: u32 = d2 & POW10_U64[18u64.wrapping_add(tail) as usize] as u32;
    let bad2: u32 = swar4_non_dec(m2);
    if bad2 != 0 {
        return Err(ParseError::Malformed);
    }
    let lo: u64 = swar4_dec(m2);
    if len == 20 && (hi16 > 1844674407370955 || (hi16 == 1844674407370955 && lo > 1615)) {
        return Err(ParseError::Overflow);
    }
    Ok(hi16.wrapping_mul(POW10_U64[tail as usize]).wrapping_add(lo))
}

/// Fallback decimal parser for lengths outside 8..=20: 4..=7 SWAR fast path, 0 fails Malformed at 0, and 1..=3 / > 20 via [[decimal]].
#[inline(always)]
fn parse_u64_small(b: &[u8]) -> Result<u64, ParseError> {
    let len: u64 = b.len() as u64;
    if len.wrapping_sub(4) < 4 {
        let w0: u32 = load_u32_le(b, 0);
        let mut d0: u32 = w0 ^ 0x3030_3030;
        let bad0: u32 = swar4_non_dec(d0);
        if bad0 != 0 {
            // '+' is 0x2b: same 0x1b low-byte check as the 8-byte window.
            if (d0 & 255) != 0x1b {
                return Err(ParseError::Malformed);
            }
            let rest_bad: u32 = bad0 & 0xFFFF_FF00;
            if rest_bad != 0 {
                return Err(ParseError::Malformed);
            }
            d0 &= 0xFFFF_FF00;
        }
        let hi: u64 = swar4_dec(d0);
        if len == 4 {
            return Ok(hi);
        }
        let tail: u64 = len.wrapping_sub(4);
        // Mask zero bytes pass swar4_non_dec(0) == 0; mask keeps only new tail digits.
        let d1: u32 = load_u32_le(b, tail) ^ 0x3030_3030;
        let m1: u32 = d1 & POW10_U64[18u64.wrapping_add(tail) as usize] as u32;
        let bad1: u32 = swar4_non_dec(m1);
        if bad1 != 0 {
            return Err(ParseError::Malformed);
        }
        return Ok(hi
            .wrapping_mul(POW10_U64[tail as usize])
            .wrapping_add(swar4_dec(m1)));
    }
    if len == 0 {
        return Err(ParseError::Malformed);
    }
    decimal(b, if b[0] == b'+' { 1 } else { 0 })
}

/// Dedicated SWAR/SIMD hexadecimal parser (`1..=16` hex digits on the hot path, push-free for
/// `1..=7` and `16` digits, and leading-zero stripping for `> 16` bytes).
fn parse_hex_bytes(b: &[u8], from: u64) -> Result<u64, ParseError> {
    let len: u64 = b.len() as u64;
    if from >= len {
        return Err(ParseError::Malformed);
    }
    let rem: u64 = len.wrapping_sub(from);
    if rem == 16 {
        return parse_hex_16_at(b, from);
    }
    if rem < 4 {
        let d0: u8 = DIGIT_LUT[b[from as usize] as u64 as usize];
        if d0 >= 16 {
            return Err(ParseError::Malformed);
        }
        let mut acc: u64 = d0 as u64;
        let i1: u64 = from.wrapping_add(1);
        if i1 < len {
            let d1: u8 = DIGIT_LUT[b[i1 as usize] as u64 as usize];
            if d1 >= 16 {
                return Err(ParseError::Malformed);
            }
            acc = (acc << 4u64) | d1 as u64;
            let i2: u64 = from.wrapping_add(2);
            if i2 < len {
                let d2: u8 = DIGIT_LUT[b[i2 as usize] as u64 as usize];
                if d2 >= 16 {
                    return Err(ParseError::Malformed);
                }
                acc = (acc << 4u64) | d2 as u64;
            }
        }
        return Ok(acc);
    }
    if rem < 8 {
        let w0: u32 = load_u32_le(b, from);
        let b0: u32 = swar4_non_hex(w0);
        if b0 != 0 {
            return Err(ParseError::Malformed);
        }
        let hi: u64 = swar4_hex(w0);
        if rem == 4 {
            return Ok(hi);
        }
        let tail: u64 = rem.wrapping_sub(4);
        let w1: u32 = load_u32_le(b, len.wrapping_sub(4));
        let b1: u32 = swar4_non_hex(w1);
        if b1 != 0 {
            return Err(ParseError::Malformed);
        }
        return Ok(hi.wrapping_shl((tail << 2u64) as u32)
            | (swar4_hex(w1) & 0xffffu64.wrapping_shr((4u64.wrapping_sub(tail) << 2u64) as u32)));
    }
    if rem == 8 {
        let w0: u64 = load_u64_le(b, from);
        let b0: u64 = swar8_non_hex(w0);
        if b0 != 0 {
            return Err(ParseError::Malformed);
        }
        return Ok(swar8_hex(w0));
    }
    if rem < 16 {
        return parse_hex_9_15(b, from);
    }
    parse_hex_long(b, from)
}

fn parse_bin_bytes(b: &[u8], from: u64) -> Result<u64, ParseError> {
    let len: u64 = b.len() as u64;
    if from >= len {
        return Err(ParseError::Malformed);
    }
    if len.wrapping_sub(from) <= 64 {
        return parse_bin_upto64(b, from, len);
    }
    let i: u64 = skip_zeros(b, from);
    if i == len {
        return Ok(0);
    }
    if len.wrapping_sub(i) <= 64 {
        return parse_bin_upto64(b, i, len);
    }
    let _ = parse_bin_upto64(b, i, i.wrapping_add(64))?;
    if b[i.wrapping_add(64) as usize].wrapping_sub(48) > 1 {
        return Err(ParseError::Malformed);
    }
    Err(ParseError::Overflow)
}

fn parse_oct_bytes(b: &[u8], from: u64) -> Result<u64, ParseError> {
    let len: u64 = b.len() as u64;
    if from >= len {
        return Err(ParseError::Malformed);
    }
    if len.wrapping_sub(from) <= 21 {
        return parse_oct_upto21(b, from, len);
    }
    let i: u64 = skip_zeros(b, from);
    if i == len {
        return Ok(0);
    }
    let rem: u64 = len.wrapping_sub(i);
    if rem <= 21 {
        return parse_oct_upto21(b, i, len);
    }
    let acc: u64 = parse_oct_upto21(b, i, i.wrapping_add(21))?;
    let d21: u8 = b[i.wrapping_add(21) as usize].wrapping_sub(48);
    if d21 > 7 {
        return Err(ParseError::Malformed);
    }
    if acc >= 0x2000_0000_0000_0000 {
        return Err(ParseError::Overflow);
    }
    if rem > 22 {
        if b[i.wrapping_add(22) as usize].wrapping_sub(48) > 7 {
            return Err(ParseError::Malformed);
        }
        return Err(ParseError::Overflow);
    }
    Ok((acc << 3u64) | d21 as u64)
}

/// Table-driven radix-2..36 loop kept cold so base-10/16/2/8 hot paths stay flat.
#[cold]
fn parse_digits_general(b: &[u8], from: u64, radix: u8) -> Result<u64, ParseError> {
    assert!(radix >= 2 && radix <= 36);
    let len: u64 = b.len() as u64;
    if from >= len {
        return Err(ParseError::Malformed);
    }
    let safe: u64 = RADIX_SAFE_DIGITS[radix as u64 as usize] as u64;
    let r: u64 = radix as u64;
    let mut i: u64 = from;
    let mut acc: u64 = 0;
    if len.wrapping_sub(i) <= safe {
        while i < len {
            let d: u8 = DIGIT_LUT[b[i as usize] as u64 as usize];
            if d >= radix {
                return Err(ParseError::Malformed);
            }
            acc = acc.wrapping_mul(r).wrapping_add(d as u64);
            i = i.wrapping_add(1);
        }
        return Ok(acc);
    }
    i = skip_zeros(b, i);
    if i == len {
        return Ok(0);
    }
    let fast_end: u64 = if len.wrapping_sub(i) < safe {
        len
    } else {
        i.wrapping_add(safe)
    };
    while i < fast_end {
        let d: u8 = DIGIT_LUT[b[i as usize] as u64 as usize];
        if d >= radix {
            return Err(ParseError::Malformed);
        }
        acc = acc.wrapping_mul(r).wrapping_add(d as u64);
        i = i.wrapping_add(1);
    }
    while i < len {
        let d: u8 = DIGIT_LUT[b[i as usize] as u64 as usize];
        if d >= radix {
            return Err(ParseError::Malformed);
        }
        acc = acc
            .checked_mul(r)
            .ok_or(ParseError::Overflow)?
            .checked_add(d as u64)
            .ok_or(ParseError::Overflow)?;
        i = i.wrapping_add(1);
    }
    Ok(acc)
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

/// Cold signed fallback for `len > 20` or unsigned 20-byte literals.
#[cold]
fn parse_i64_slow(b: &[u8]) -> Result<i64, ParseError> {
    if b.is_empty() {
        return Err(ParseError::Malformed);
    }
    let b0: u8 = b[0];
    let neg: bool = b0 == b'-';
    let from: u64 = if neg || b0 == b'+' { 1 } else { 0 };
    let mag: u64 = decimal(b, from)?;
    signed_i64_from_mag(mag, neg)
}

/// Converts unsigned magnitude `mag` and sign `neg` into `i64`, failing `Overflow` outside
/// `i64.MIN..=i64.MAX` (so `9223372036854775808` is accepted only when `neg` is true).
#[inline]
fn signed_i64_from_mag(mag: u64, neg: bool) -> Result<i64, ParseError> {
    let limit: u64 = if neg {
        9223372036854775808
    } else {
        9223372036854775807
    };
    if mag > limit {
        return Err(ParseError::Overflow);
    }
    let sm: i64 = if neg { -1 } else { 0 };
    Ok((mag as i64 ^ sm).wrapping_sub(sm))
}

#[inline(always)]
fn swar4_non_dec(d: u32) -> u32 {
    (d | d.wrapping_add(0x0606_0606)) & 0xF0F0_F0F0
}

#[inline(always)]
fn swar4_dec(d: u32) -> u64 {
    let a1: u32 = (d.wrapping_mul(2561) >> 8u32) & 0x00FF_00FF;
    (a1.wrapping_mul(6553601) >> 16u32) as u64
}

#[inline(always)]
fn parse_hex_16_at(b: &[u8], at: u64) -> Result<u64, ParseError> {
    if at > b.len() as u64 || (b.len() as u64).wrapping_sub(at) < 16 {
        return Err(ParseError::Malformed);
    }
    let v: U8x16 = U8x16::load(b, at as usize);
    let d: U8x16 = v + U8x16::splat(208);
    let l: U8x16 = (d | U8x16::splat(32)) + U8x16::splat(207);
    let bad: u32 = (d.gt(U8x16::splat(9)) & l.gt(U8x16::splat(5))).bitmask();
    if bad != 0 {
        return Err(ParseError::Malformed);
    }
    Ok((swar8_hex(load_u64_le(b, at)) << 32u64) | swar8_hex(load_u64_le(b, at.wrapping_add(8))))
}

const DIGIT_LUT: [u8; 256] = [
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 255, 255, 255,
    255, 255, 255, 255, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28,
    29, 30, 31, 32, 33, 34, 35, 255, 255, 255, 255, 255, 255, 10, 11, 12, 13, 14, 15, 16, 17, 18,
    19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
];

#[inline(always)]
fn swar4_non_hex(w: u32) -> u32 {
    let w7: u32 = w & 0x7f7f_7f7f;
    let lo7: u32 = w7 | 0x2020_2020;
    let ok: u32 = (w7.wrapping_add(0x5050_5050) & !w7.wrapping_add(0x4646_4646)
        | lo7.wrapping_add(0x1f1f_1f1f) & !lo7.wrapping_add(0x1919_1919))
        & !w;
    (ok & 0x8080_8080) ^ 0x8080_8080
}

#[inline(always)]
fn swar4_hex(w: u32) -> u64 {
    let v: u32 = (w & 0x0f0f_0f0f).wrapping_add(((w & 0x4040_4040) >> 6u32).wrapping_mul(9));
    let v1: u32 = (v << 4u32).wrapping_add(v >> 8u32) & 0x00ff_00ff;
    (((v1 << 8u32) | (v1 >> 16u32)) & 0xffff) as u64
}

#[inline(always)]
fn swar8_non_hex(w: u64) -> u64 {
    let w7: u64 = w & 0x7f7f_7f7f_7f7f_7f7f;
    let lo7: u64 = w7 | 0x2020_2020_2020_2020;
    let ok: u64 = (w7.wrapping_add(0x5050_5050_5050_5050)
        & !w7.wrapping_add(0x4646_4646_4646_4646)
        | lo7.wrapping_add(0x1f1f_1f1f_1f1f_1f1f) & !lo7.wrapping_add(0x1919_1919_1919_1919))
        & !w;
    (ok & 0x8080_8080_8080_8080) ^ 0x8080_8080_8080_8080
}

#[inline(always)]
fn swar8_hex(w: u64) -> u64 {
    let v: u64 = (w & 0x0f0f_0f0f_0f0f_0f0f)
        .wrapping_add(((w & 0x4040_4040_4040_4040) >> 6).wrapping_mul(9));
    let v1: u64 = (v << 4).wrapping_add(v >> 8) & 0x00ff_00ff_00ff_00ff;
    let v2: u64 = (v1 << 8).wrapping_add(v1 >> 16) & 0x0000_ffff_0000_ffff;
    ((v2 << 16) | (v2 >> 32)) & 0xffff_ffff
}

fn parse_hex_9_15(b: &[u8], from: u64) -> Result<u64, ParseError> {
    let len: u64 = b.len() as u64;
    if from > len || len.wrapping_sub(from) < 9 {
        return Err(ParseError::Malformed);
    }
    let tail: u64 = len.wrapping_sub(from).wrapping_sub(8);
    let w0: u64 = load_u64_le(b, from);
    let b0: u64 = swar8_non_hex(w0);
    if b0 != 0 {
        return Err(ParseError::Malformed);
    }
    let w1: u64 = load_u64_le(b, len.wrapping_sub(8));
    let b1: u64 = swar8_non_hex(w1);
    if b1 != 0 {
        return Err(ParseError::Malformed);
    }
    Ok(swar8_hex(w0).wrapping_shl((tail << 2u64) as u32)
        | (swar8_hex(w1) & 0xffff_ffffu64.wrapping_shr((8u64.wrapping_sub(tail) << 2u64) as u32)))
}

#[cold]
fn parse_hex_long(b: &[u8], from: u64) -> Result<u64, ParseError> {
    let i: u64 = skip_zeros(b, from);
    let len: u64 = b.len() as u64;
    if i == len {
        return Ok(0);
    }
    let rem: u64 = len.wrapping_sub(i);
    if rem < 16 {
        return parse_hex_bytes(b, i);
    }
    let v: u64 = parse_hex_16_at(b, i)?;
    if rem > 16 {
        if DIGIT_LUT[b[i.wrapping_add(16) as usize] as u64 as usize] >= 16 {
            return Err(ParseError::Malformed);
        }
        return Err(ParseError::Overflow);
    }
    Ok(v)
}

#[inline(always)]
fn parse_bin_upto64(b: &[u8], from: u64, end: u64) -> Result<u64, ParseError> {
    assert!(from <= end && end <= b.len() as u64 && end.wrapping_sub(from) <= 64);
    let mut i: u64 = from;
    let mut acc: u64 = 0;
    if end.wrapping_sub(i) >= 32 {
        let z: U8x32 = U8x32::splat(48);
        let o: U8x32 = U8x32::splat(1);
        if end.wrapping_sub(i) == 64 {
            let v0: U8x32 = U8x32::load(b, i as usize) ^ z;
            let bad0: u32 = v0.gt(o).bitmask();
            if bad0 != 0 {
                return Err(ParseError::Malformed);
            }
            let v1: U8x32 = U8x32::load(b, i.wrapping_add(32) as usize) ^ z;
            let bad1: u32 = v1.gt(o).bitmask();
            if bad1 != 0 {
                return Err(ParseError::Malformed);
            }
            return Ok(
                (((v1.eq(o).bitmask() as u64) << 32u64) | v0.eq(o).bitmask() as u64).reverse_bits(),
            );
        }
        let v0: U8x32 = U8x32::load(b, i as usize) ^ z;
        let bad0: u32 = v0.gt(o).bitmask();
        if bad0 != 0 {
            return Err(ParseError::Malformed);
        }
        acc = v0.eq(o).bitmask().reverse_bits() as u64;
        i = i.wrapping_add(32);
    }
    while i.wrapping_add(8) <= end {
        let d: u64 = load_u64_le(b, i) ^ 0x3030_3030_3030_3030;
        let bad: u64 = d & 0xFEFE_FEFE_FEFE_FEFE;
        if bad != 0 {
            return Err(ParseError::Malformed);
        }
        acc = (acc << 8u64) | (d.wrapping_mul(0x8040_2010_0804_0201) >> 56u64);
        i = i.wrapping_add(8);
    }
    while i < end {
        let d: u8 = b[i as usize].wrapping_sub(48);
        if d > 1 {
            return Err(ParseError::Malformed);
        }
        acc = (acc << 1u64) | d as u64;
        i = i.wrapping_add(1);
    }
    Ok(acc)
}

/// Advances past consecutive ASCII `'0'` bytes from `from`, 32 bytes at a time when available.
#[inline]
fn skip_zeros(b: &[u8], from: u64) -> u64 {
    let len: u64 = b.len() as u64;
    let mut i: u64 = from;
    if i <= len && len.wrapping_sub(i) >= 32 {
        let z32: U8x32 = U8x32::splat(48);
        while len.wrapping_sub(i) >= 32 {
            let m: u32 = (!U8x32::load(b, i as usize).eq(z32)).bitmask();
            if m != 0 {
                return i.wrapping_add(m.trailing_zeros() as u32 as u64);
            }
            i = i.wrapping_add(32);
        }
    }
    while i <= len && len.wrapping_sub(i) >= 8 && load_u64_le(b, i) == 0x3030_3030_3030_3030 {
        i = i.wrapping_add(8);
    }
    while i < len && b[i as usize] == 48 {
        i = i.wrapping_add(1);
    }
    i
}

#[inline(always)]
fn parse_oct_upto21(b: &[u8], from: u64, end: u64) -> Result<u64, ParseError> {
    assert!(from <= end && end <= b.len() as u64 && end.wrapping_sub(from) <= 21);
    let mut i: u64 = from;
    let mut acc: u64 = 0;
    if end.wrapping_sub(i) >= 8 {
        while end.wrapping_sub(i) >= 8 {
            let d: u64 = load_u64_le(b, i) ^ 0x3030_3030_3030_3030;
            let bad: u64 = d & 0xF8F8_F8F8_F8F8_F8F8;
            if bad != 0 {
                return Err(ParseError::Malformed);
            }
            acc = (acc << 24u64) | swar8_oct(d);
            i = i.wrapping_add(8);
        }
        if i < end {
            let tail: u64 = end.wrapping_sub(i);
            let d: u64 = load_u64_le(b, end.wrapping_sub(8)) ^ 0x3030_3030_3030_3030;
            let bad: u64 = d & 0xF8F8_F8F8_F8F8_F8F8;
            if bad != 0 {
                return Err(ParseError::Malformed);
            }
            let m: u64 = d & (0xFFFF_FFFF_FFFF_FFFFu64 << ((8u64.wrapping_sub(tail) << 3u64) & 63));
            return Ok(acc.wrapping_shl(tail.wrapping_mul(3) as u32) | swar8_oct(m));
        }
        return Ok(acc);
    }
    while i < end {
        let d: u8 = b[i as usize].wrapping_sub(48);
        if d > 7 {
            return Err(ParseError::Malformed);
        }
        acc = (acc << 3u64) | d as u64;
        i = i.wrapping_add(1);
    }
    Ok(acc)
}

const RADIX_SAFE_DIGITS: [u8; 37] = [
    0, 0, 64, 40, 32, 27, 24, 22, 21, 20, 19, 18, 17, 17, 16, 16, 16, 15, 15, 15, 14, 14, 14, 14,
    13, 13, 13, 13, 13, 13, 13, 12, 12, 12, 12, 12, 12,
];

#[inline(always)]
fn swar8_oct(d: u64) -> u64 {
    let v1: u64 = ((d << 3u64) | (d >> 8u64)) & 0x003f_003f_003f_003f;
    let v2: u64 = ((v1 << 6u64) | (v1 >> 16u64)) & 0x0000_0fff_0000_0fff;
    ((v2 << 12u64) | (v2 >> 32u64)) & 0x00ff_ffff
}

/// Cold decimal fallback for `len > 20`, leading-zero runs, and signed-short unsigned inputs.
/// Strips leading ASCII `'0'`s in 8-byte chunks, then checks each digit left-to-right before it
/// can overflow so `Malformed` beats `Overflow` on that byte, not past an earlier overflow.
#[cold]
fn decimal(b: &[u8], from: u64) -> Result<u64, ParseError> {
    let len: u64 = b.len() as u64;
    if from >= len {
        return Err(ParseError::Malformed);
    }
    let mut i: u64 = skip_zeros(b, from);
    if i == len {
        return Ok(0);
    }
    let rem: u64 = len.wrapping_sub(i);
    if rem <= 19 {
        let mut val: u64 = 0;
        while len.wrapping_sub(i) >= 8 {
            let d: u64 = load_u64_le(b, i) ^ 0x3030_3030_3030_3030;
            let bad: u64 = swar8_non_dec(d);
            if bad != 0 {
                return Err(ParseError::Malformed);
            }
            val = val.wrapping_mul(100_000_000).wrapping_add(swar8_dec(d));
            i = i.wrapping_add(8);
        }
        while i < len {
            let d: u8 = b[i as usize].wrapping_sub(48);
            if d > 9 {
                return Err(ParseError::Malformed);
            }
            val = val.wrapping_mul(10).wrapping_add(d as u64);
            i = i.wrapping_add(1);
        }
        return Ok(val);
    }
    let d0: u64 = load_u64_le(b, i) ^ 0x3030_3030_3030_3030;
    let bad0: u64 = swar8_non_dec(d0);
    if bad0 != 0 {
        return Err(ParseError::Malformed);
    }
    let d1: u64 = load_u64_le(b, i.wrapping_add(8)) ^ 0x3030_3030_3030_3030;
    let bad1: u64 = swar8_non_dec(d1);
    if bad1 != 0 {
        return Err(ParseError::Malformed);
    }
    let d2: u32 = load_u32_le(b, i.wrapping_add(16)) ^ 0x3030_3030;
    let bad2: u32 = swar4_non_dec(d2);
    if bad2 != 0 {
        return Err(ParseError::Malformed);
    }
    let hi16: u64 = swar8_dec(d0)
        .wrapping_mul(100_000_000)
        .wrapping_add(swar8_dec(d1));
    let lo4: u64 = swar4_dec(d2);
    if hi16 > 1844674407370955 || (hi16 == 1844674407370955 && lo4 > 1615) {
        return Err(ParseError::Overflow);
    }
    if rem > 20 {
        if b[i.wrapping_add(20) as usize].wrapping_sub(48) > 9 {
            return Err(ParseError::Malformed);
        }
        return Err(ParseError::Overflow);
    }
    Ok(hi16.wrapping_mul(10000).wrapping_add(lo4))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::num::{IntErrorKind, ParseIntError};

    fn of<T>(r: Result<T, ParseIntError>) -> Result<T, ParseError> {
        r.map_err(|e| match e.kind() {
            IntErrorKind::PosOverflow | IntErrorKind::NegOverflow => ParseError::Overflow,
            _ => ParseError::Malformed,
        })
    }

    /// Rust's parsers have the same grammar. They say which error comes first in another order when a
    /// number is too large and has a wrong byte as well, so only success counts there.
    fn same(s: &str) {
        assert_eq!(parse_i64(s).ok(), s.parse::<i64>().ok(), "{s:?}");
        assert_eq!(
            parse_i64_bytes(s.as_bytes()).ok(),
            s.parse::<i64>().ok(),
            "{s:?}"
        );
        assert_eq!(parse_u64(s).ok(), s.parse::<u64>().ok(), "{s:?}");
        for radix in [2, 8, 10, 16, 36] {
            let want = u64::from_str_radix(s, radix).ok();
            assert_eq!(
                parse_u64_radix(s, radix as u8).ok(),
                want,
                "{s:?} in {radix}"
            );
        }
        let digits = s.trim_start_matches(['+', '-']);
        if !digits.is_empty()
            && digits.bytes().all(|b| b.is_ascii_digit())
            && s.len() - digits.len() < 2
        {
            assert_eq!(parse_i64(s), of(s.parse::<i64>()), "{s:?}");
            if !s.starts_with('-') {
                assert_eq!(parse_u64(s), of(s.parse::<u64>()), "{s:?}");
            }
        }
    }

    #[test]
    fn numbers_of_every_length_agree_with_rust() {
        let mut x = 7u64;
        for i in 0..60_000 {
            x = x
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let v = (x ^ (x >> 29)) >> (i % 64);
            for s in [
                format!("{v}"),
                format!("-{v}"),
                format!("+{v}"),
                format!("{v:x}"),
                format!("{v:o}"),
                format!("{v:b}"),
                format!("{v:030}"),
            ] {
                same(&s);
            }
        }
        for v in [
            i128::from(i64::MIN),
            i128::from(i64::MAX),
            i128::from(u64::MAX),
            0,
        ] {
            for d in -3..=3 {
                same(&(v + d).to_string());
                same(&format!("{:x}", (v + d).unsigned_abs()));
                same(&format!("{:o}", (v + d).unsigned_abs()));
                same(&format!("{:b}", (v + d).unsigned_abs()));
            }
        }
    }

    #[test]
    fn a_wrong_byte_at_any_place_is_refused() {
        for n in 0..70 {
            for plain in ["1".repeat(n), "0".repeat(n), "7".repeat(n)] {
                same(&plain);
                for at in 0..n {
                    for c in [
                        "/", ":", " ", "+", "-", "_", "g", "G", "@", "`", "a", "F", "\0", "\u{e9}",
                    ] {
                        same(&format!("{}{c}{}", &plain[..at], &plain[at + 1..]));
                    }
                }
            }
        }
        for s in ["", "+", "-", "+-1", "--1", "-0", "+0", "0x10", " 1", "1 "] {
            same(s);
        }
    }
}
