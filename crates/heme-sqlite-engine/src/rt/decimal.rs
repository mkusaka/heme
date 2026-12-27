//! Integers as decimal text, as Blood's `std.text` writes them. Translated from
//! `std/text/fmt.blood`; the two that append are `std.bytes.Bytes.push_u64` and `push_i64`.
use super::bytes::BytesExt;
use super::bytes::{load_u64_le, store_u16_le, store_u32_le, store_u64_le};

/// `Bytes.push_u64`: the digits go straight to their place. Blood writes into the spare part of the
/// buffer; here it is part of the text for that moment, because room that nothing was written to
/// cannot be lent out safely.
#[inline]
pub fn push_u64_text(b: &mut Vec<u8>, x: u64) {
    if x < 10 {
        b.push_byte(b'0' + x as u8);
        return;
    }
    let start = b.len();
    if b.capacity() - start >= 20 {
        b.extend_from_slice(&[0; 20]);
        let end = write_decimal_fit20(&mut b[start..start + 20], 0, x, true);
        b.truncate(start + end as usize);
        return;
    }
    let digits = decimal_len(x);
    b.make_room(digits);
    b.resize(start + digits as usize, 0);
    write_decimal(&mut b[start..], 0, x);
}

/// `Bytes.push_i64`, as `push_u64_text`.
#[inline]
pub fn push_i64_text(b: &mut Vec<u8>, x: i64) {
    if x >= 0 {
        push_u64_text(b, x as u64);
        return;
    }
    let start = b.len();
    let mag = unsigned_abs(x);
    let width = 1 + decimal_len(mag);
    b.make_room(width);
    b.extend_from_slice(&[b'-'; 1]);
    b.resize(start + width as usize, 0);
    write_decimal(&mut b[start + 1..], 0, mag);
}

/// Powers of ten for O(1) [[std.text.decimal_len]]; index 0 is 0 so `decimal_len(0)` is 1.
const DEC_POW10: [u64; 20] = [
    0,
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
    10000000000000000,
    100000000000000000,
    1000000000000000000,
    10000000000000000000,
];

/// Packs 8 zero-padded ASCII decimal digits of `v` (`v < 100_000_000`) into a little-endian `u64`
/// using pure SWAR (0 memory loads, 0 branches).
#[inline(always)]
fn swar_pack_8(v: u32) -> u64 {
    let hi: u32 = v / 10000;
    let lo: u32 = v.wrapping_sub(hi.wrapping_mul(10000));
    let q: u64 = hi as u64 | ((lo as u64) << 32u64);
    let c: u64 = (q.wrapping_mul(5243) >> 19u64) & 0x007f_0000_007f;
    let p: u64 = (q << 16u64).wrapping_sub(c.wrapping_mul(6553599));
    let t: u64 = (p.wrapping_mul(103) >> 10u64) & 0x000f_000f_000f_000f;
    (p << 8u64)
        .wrapping_sub(t.wrapping_mul(2559))
        .wrapping_add(0x3030_3030_3030_3030)
}

/// Pairs `"00"`..`"99"` as ASCII bytes, indexed `2 * n` and `2 * n + 1`.
const DEC_PAIRS: [u8; 200] = [
    48, 48, 48, 49, 48, 50, 48, 51, 48, 52, 48, 53, 48, 54, 48, 55, 48, 56, 48, 57, 49, 48, 49, 49,
    49, 50, 49, 51, 49, 52, 49, 53, 49, 54, 49, 55, 49, 56, 49, 57, 50, 48, 50, 49, 50, 50, 50, 51,
    50, 52, 50, 53, 50, 54, 50, 55, 50, 56, 50, 57, 51, 48, 51, 49, 51, 50, 51, 51, 51, 52, 51, 53,
    51, 54, 51, 55, 51, 56, 51, 57, 52, 48, 52, 49, 52, 50, 52, 51, 52, 52, 52, 53, 52, 54, 52, 55,
    52, 56, 52, 57, 53, 48, 53, 49, 53, 50, 53, 51, 53, 52, 53, 53, 53, 54, 53, 55, 53, 56, 53, 57,
    54, 48, 54, 49, 54, 50, 54, 51, 54, 52, 54, 53, 54, 54, 54, 55, 54, 56, 54, 57, 55, 48, 55, 49,
    55, 50, 55, 51, 55, 52, 55, 53, 55, 54, 55, 55, 55, 56, 55, 57, 56, 48, 56, 49, 56, 50, 56, 51,
    56, 52, 56, 53, 56, 54, 56, 55, 56, 56, 56, 57, 57, 48, 57, 49, 57, 50, 57, 51, 57, 52, 57, 53,
    57, 54, 57, 55, 57, 56, 57, 57,
];

/// Writes `x` in decimal into `out[at..at + dlen]` (`dlen <= 20`) under the `requires` contract
/// of 20 writable bytes from `at` (every store stays in bounds; `write_decimal` keeps 2
/// runtime-unreachable fast-path bounds checks). `spare = true` lets the small `100..10^8` path
/// use one wild 8-byte store into spare bytes at `out[at + dlen..]` (only for `Bytes.push_u64` /
/// `Bytes.push_i64`, which discard those spare bytes); `spare = false` keeps
/// `std.text.write_decimal` from touching bytes past `at + dlen`.
#[inline(always)]
fn write_decimal_fit20(out: &mut [u8], at: u64, x: u64, spare: bool) -> u64 {
    assert!(at <= out.len() as u64 && (out.len() as u64).wrapping_sub(at) >= 20);
    if x >= 10000000000000000 {
        let hi4: u32 = (x / 10000000000000000) as u32;
        let off: u64 = hi4_leading_zeros(hi4);
        write_decimal_hi_at(out, at, x, hi4, off);
        return at.wrapping_add(20).wrapping_sub(off);
    }
    if x >= 100000000 {
        let dlen: u64 = decimal_len(x);
        write_decimal_mid_big_at(out, at, x, dlen);
        return at.wrapping_add(dlen);
    }
    if x < 100 {
        if x < 10 {
            out[at as usize] = 48u8.wrapping_add(x as u8);
            return at.wrapping_add(1);
        }
        let pair: u64 = x << 1u64;
        out[at as usize] = DEC_PAIRS[pair as usize];
        out[at.wrapping_add(1) as usize] = DEC_PAIRS[pair.wrapping_add(1) as usize];
        return at.wrapping_add(2);
    }
    // `x` is in `100..10^8` here, so `3 <= dlen <= 8`.
    // `x` is in `100..10^8` here, so `3 <= dlen <= 8`.
    let dlen: u64 = decimal_len(x);
    let w: u64 = swar_pack_8(x as u32).wrapping_shr((8u64.wrapping_sub(dlen) << 3u64) as u32);
    if spare {
        store_u64_le(out, at, w);
    } else {
        write_decimal_mid_small_at(out, at, w, dlen);
    }
    at.wrapping_add(dlen)
}

/// Writes `10^16 <= x <= u64.MAX` (`17..=20` digits) into `out[at..at + dlen]` via [[swar_write_16]]
/// into a 16-byte stack buffer plus one direct register `u32` store for the low 4 digits (no
/// cross-store STLF stall, zero heap/Arena allocation).
#[inline(always)]
fn write_decimal_hi(out: &mut [u8], at: u64, x: u64) -> u64 {
    let hi4: u32 = (x / 10000000000000000) as u32;
    let off: u64 = hi4_leading_zeros(hi4);
    let dlen: u64 = 20u64.wrapping_sub(off);
    let end: u64 = at.wrapping_add(dlen);
    if at > out.len() as u64 || 20u64.wrapping_sub(off) > (out.len() as u64).wrapping_sub(at) {
        return write_decimal_short(out, at, x, dlen);
    }
    write_decimal_hi_at(out, at, x, hi4, off);
    end
}

/// Writes `10^8 <= x < 10^16` (`9..=16` digits) into `out[at..]` using [[swar_pack_16]] and at
/// most two overlapping unaligned word stores when the full encoding fits.
#[inline(always)]
fn write_decimal_mid_big(out: &mut [u8], at: u64, x: u64) -> u64 {
    let dlen: u64 = decimal_len(x);
    let end: u64 = at.wrapping_add(dlen);
    if at < out.len() as u64 && dlen <= (out.len() as u64).wrapping_sub(at) {
        write_decimal_mid_big_at(out, at, x, dlen);
        return end;
    }
    write_decimal_short(out, at, x, dlen)
}

/// Writes `100 <= x < 10^8` (`3..=8` digits) into `out[at..]` using one [[swar_pack_8]] and
/// overlapping unaligned stores when the full encoding fits.
#[inline(always)]
fn write_decimal_mid_small(out: &mut [u8], at: u64, x: u64) -> u64 {
    let dlen: u64 = decimal_len(x);
    let end: u64 = at.wrapping_add(dlen);
    if at < out.len() as u64 && dlen <= (out.len() as u64).wrapping_sub(at) {
        let w: u64 = swar_pack_8(x as u32).wrapping_shr((8u64.wrapping_sub(dlen) << 3u64) as u32);
        write_decimal_mid_small_at(out, at, w, dlen);
        return end;
    }
    write_decimal_short(out, at, x, dlen)
}

/// Packs `0 <= x < 10^16` into two zero-padded little-endian ASCII digit words via [[swar_pack_8]].
#[inline(always)]
fn swar_pack_16(x: u64) -> (u64, u64) {
    let hi8: u32 = (x / 100000000) as u32;
    let lo8: u32 = x.wrapping_sub((hi8 as u64).wrapping_mul(100000000)) as u32;
    (swar_pack_8(hi8), swar_pack_8(lo8))
}

/// Leading zero digits of the 4-digit high block `hi4` (`10^16 <= x <= u64.MAX`), `0..=3`.
#[inline(always)]
fn hi4_leading_zeros(hi4: u32) -> u64 {
    let result__: u64 = {
        u64::wrapping_add(
            if hi4 < 1000 { 1 } else { 0 },
            if hi4 < 100 { 1 } else { 0 },
        )
        .wrapping_add(if hi4 < 10 { 1 } else { 0 })
    };
    let r = result__;
    assert!(r <= 3);
    result__
}

/// Writes `10^16 <= x <= u64.MAX` (`17..=20` digits) into `out[at..at + dlen]` via [[swar_write_16]]
/// into a 16-byte stack buffer plus one direct register `u32` store for the low 4 digits. The
/// caller proves `20 - off` writable bytes from `at`.
#[inline(always)]
fn write_decimal_hi_at(out: &mut [u8], at: u64, x: u64, hi4: u32, off: u64) {
    assert!(
        off <= 3
            && at <= out.len() as u64
            && 20u64.wrapping_sub(off) <= (out.len() as u64).wrapping_sub(at)
    );
    let q1: u64 = x / 100000000;
    let lo8: u32 = x.wrapping_sub(q1.wrapping_mul(100000000)) as u32;
    let mid8: u32 = q1.wrapping_sub((hi4 as u64).wrapping_mul(100000000)) as u32;
    let mhi: u32 = mid8 / 10000;
    let mlo: u32 = mid8.wrapping_sub(mhi.wrapping_mul(10000));
    let lhi: u32 = lo8 / 10000;
    let llo: u32 = lo8.wrapping_sub(lhi.wrapping_mul(10000));
    let mut buf: [u8; 16] = [0u8; 16];
    swar_write_16(&mut buf, hi4, mhi, mlo, lhi);
    store_u64_le(out, at, load_u64_le(&buf, off));
    store_u64_le(
        out,
        at.wrapping_add(8).wrapping_sub(off),
        load_u64_le(&buf, 8),
    );
    store_u32_le(out, at.wrapping_add(16).wrapping_sub(off), swar_pack_4(llo));
}

/// Writes `10^8 <= x < 10^16` (`9..=16` digits, `dlen = decimal_len(x)`) into
/// `out[at..at + dlen]` using [[swar_pack_16]] and two overlapping unaligned word stores.
/// Callers guarantee the digit band; `requires` carries only the bounds contract.
#[inline(always)]
fn write_decimal_mid_big_at(out: &mut [u8], at: u64, x: u64, dlen: u64) {
    assert!(at <= out.len() as u64 && dlen <= (out.len() as u64).wrapping_sub(at));
    let (f0, f1): (u64, u64) = swar_pack_16(x);
    let sh: u64 = 16u64.wrapping_sub(dlen) << 3u64;
    let w0: u64 = if sh == 0 {
        f0
    } else {
        f0.wrapping_shr(sh as u32) | f1.wrapping_shl(64u64.wrapping_sub(sh) as u32)
    };
    store_u64_le(out, at, w0);
    store_u64_le(out, at.wrapping_add(dlen).wrapping_sub(8), f1);
}

/// Writes the pre-shifted `100 <= x < 10^8` (`3..=8` digits, `dlen = decimal_len(x)`) SWAR
/// payload `w` into `out[at..at + dlen]` with exact overlapping stores. Callers guarantee the
/// digit band; `requires` carries only the bounds contract.
#[inline(always)]
fn write_decimal_mid_small_at(out: &mut [u8], at: u64, w: u64, dlen: u64) {
    assert!(at <= out.len() as u64 && dlen <= (out.len() as u64).wrapping_sub(at));
    if dlen == 8 {
        store_u64_le(out, at, w);
    } else if dlen >= 4 {
        store_u32_le(out, at, w as u32);
        store_u32_le(
            out,
            at.wrapping_add(dlen).wrapping_sub(4),
            w.wrapping_shr((dlen.wrapping_sub(4) << 3u64) as u32) as u32,
        );
    } else {
        store_u16_le(out, at, w as u16);
        out[at.wrapping_add(2) as usize] = (w >> 16u64) as u8;
    }
}

/// Fallback for [[std.text.write_decimal]] when the caller's slice is shorter than `dlen` (writes
/// the prefix that fits and returns the logical end): one division by 10^(dlen - rem) plus a
/// [[swar_pack_8]] pack for the first `8` bytes, and the byte-at-a-time loop beyond that.
fn write_decimal_short(out: &mut [u8], at: u64, x: u64, dlen: u64) -> u64 {
    let end: u64 = at.wrapping_add(dlen);
    if at >= out.len() as u64 {
        return end;
    }
    let rem: u64 = (out.len() as u64).wrapping_sub(at);
    if rem < dlen && rem <= 8 {
        let q: u64 = x / DEC_POW10[dlen.wrapping_sub(rem) as usize];
        let w: u64 = swar_pack_8(q as u32).wrapping_shr((8u64.wrapping_sub(rem) << 3u64) as u32);
        if rem >= 3 {
            write_decimal_mid_small_at(out, at, w, rem);
        } else if rem == 2 {
            store_u16_le(out, at, w as u16);
        } else {
            out[at as usize] = w as u8;
        }
        return end;
    }
    {
        let (mut k, mut v): (u64, u64) = (dlen, x);
        loop {
            if v < 10 {
                let o1: u64 = k.wrapping_sub(1);
                if o1 < rem {
                    out[at.wrapping_add(o1) as usize] = 48u8.wrapping_add(v as u8);
                }
                break;
            }
            let pair: u64 = (v % 100) << 1u64;
            let o2: u64 = k.wrapping_sub(2);
            let o1: u64 = k.wrapping_sub(1);
            if o2 < rem {
                out[at.wrapping_add(o2) as usize] = DEC_PAIRS[pair as usize];
            }
            if o1 < rem {
                out[at.wrapping_add(o1) as usize] = DEC_PAIRS[pair.wrapping_add(1) as usize];
            }
            if v < 100 {
                break;
            } else {
                {
                    (k, v) = (o2, v / 100);
                    continue;
                };
            }
        }
    }
    end
}

/// Packs 4 zero-padded ASCII decimal digits of `v` (`v < 10_000`) into a little-endian `u32`
/// using pure SWAR (0 memory loads, 0 branches).
#[inline(always)]
fn swar_pack_4(v: u32) -> u32 {
    let c: u32 = v.wrapping_mul(5243) >> 19u32;
    let p: u32 = (v << 16u32).wrapping_sub(c.wrapping_mul(6553599));
    let t: u32 = (p.wrapping_mul(103) >> 10u32) & 0x000f_000f;
    (p << 8u32)
        .wrapping_sub(t.wrapping_mul(2559))
        .wrapping_add(0x3030_3030)
}

/// Writes 16 zero-padded digits for `(hi4, mhi, mlo, lhi)` into `dst[0..16]` as four scalar
/// [[swar_pack_4]] stores.
#[inline(always)]
fn swar_write_16(dst: &mut [u8], hi4: u32, mhi: u32, mlo: u32, lhi: u32) {
    store_u32_le(dst, 0, swar_pack_4(hi4));
    store_u32_le(dst, 4, swar_pack_4(mhi));
    store_u32_le(dst, 8, swar_pack_4(mlo));
    store_u32_le(dst, 12, swar_pack_4(lhi));
}

/// The number of decimal digits of `x`, including one for zero.
#[inline(always)]
pub fn decimal_len(x: u64) -> u64 {
    let t: u64 = 64u64
        .wrapping_sub((x | 1).leading_zeros() as u64)
        .wrapping_mul(1233)
        >> 12;
    t.wrapping_add(1)
        .wrapping_sub(if x < DEC_POW10[t as usize] { 1 } else { 0 })
}

/// Writes the decimal digits that fit starting at `at`. Returns the logical end even if
/// the output is short (an empty output therefore measures the encoding).
#[inline]
pub fn write_decimal(out: &mut [u8], at: u64, x: u64) -> u64 {
    if at <= out.len() as u64 && (out.len() as u64).wrapping_sub(at) >= 20 {
        return write_decimal_fit20(out, at, x, false);
    }
    if x >= 10000000000000000 {
        return write_decimal_hi(out, at, x);
    }
    if x < 100000000 {
        if x < 100 {
            if x < 10 {
                if at < out.len() as u64 {
                    out[at as usize] = 48u8.wrapping_add(x as u8);
                }
                return at.wrapping_add(1);
            }
            let pair: u64 = x << 1u64;
            if at < out.len() as u64 {
                out[at as usize] = DEC_PAIRS[pair as usize];
                let next: u64 = at.wrapping_add(1);
                if next < out.len() as u64 {
                    out[next as usize] = DEC_PAIRS[pair.wrapping_add(1) as usize];
                }
            }
            return at.wrapping_add(2);
        }
        return write_decimal_mid_small(out, at, x);
    }
    write_decimal_mid_big(out, at, x)
}

/// Writes `x` in decimal with a leading `-` when it is negative, the most negative i64 exact.
#[inline]
pub fn write_i64(out: &mut [u8], at: u64, x: i64) -> u64 {
    if x < 0 {
        let mag: u64 = unsigned_abs(x);
        if at < out.len() as u64 {
            out[at as usize] = 45;
            write_decimal(out, at.wrapping_add(1), mag)
        } else {
            at.wrapping_add(1).wrapping_add(decimal_len(mag))
        }
    } else {
        write_decimal(out, at, x as u64)
    }
}

/// The magnitude of `x`, the most negative i64 exact: i64.MIN's is 2^63.
fn unsigned_abs(x: i64) -> u64 {
    if x < 0 {
        0u64.wrapping_sub(x as u64)
    } else {
        x as u64
    }
}
