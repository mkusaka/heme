//! `std.text.fmt_f64_fixed` of Blood, fixed-point text of a REAL, and what it calls. Translated
//! from `std/text/float.blood`, `std/text/fmt.blood` and `std/bits.blood`.
use super::bytes::{load_u64_le, store_u16_le, store_u32_le, store_u64_le};
use crate::CompactString;

/// Blood's `str` keeps up to 23 bytes in place, as this does.
type Str = CompactString;

/// Bytes that are known to be UTF-8 as text.
#[inline]
fn raw_str_view(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).expect("checked UTF-8")
}

/// The high 64 bits of a product.
#[inline(always)]
fn mul_hi(a: u64, b: u64) -> u64 {
    ((u128::from(a) * u128::from(b)) >> 64) as u64
}

/// `decimals` narrowed to the most `push_f64` rounds exactly; a larger count is clamped so a
/// formatter never traps on a width it cannot honour.
#[inline(always)]
fn fixed_decimals(decimals: u64) -> u8 {
    (if decimals > 18 { 18 } else { decimals }) as u8
}

/// `x` as an owned `str` with exactly `decimals` digits after the point (no point and no digits
/// when 0), the rounding half away from zero: `fmt_f64_fixed(2.0 / 3.0, 2)` is `0.67`, `-0.0`
/// keeps its sign, and NaN and the infinities print `NaN`, `inf` and `-inf`. `decimals` above 18
/// is clamped to 18.
pub fn fmt_f64_fixed(x: f64, decimals: u64) -> CompactString {
    let mut out = CompactString::default();
    push_f64(&mut out, x, fixed_decimals(decimals));
    out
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

#[inline(always)]
fn push_f64_fixed_impl(s: &mut Str, x: f64, decimals: u8, trim: bool, round: FixedRound) {
    assert!(decimals <= 18);
    let bits: u64 = x.to_bits();
    let neg: bool = (bits >> 63u64) != 0;
    let ieee_exp: u64 = (bits >> 52u64) & 0x7ff;
    let ieee_mant: u64 = bits & 0x000f_ffff_ffff_ffff;
    if ieee_exp == 0x7ff {
        push_f64_special(s, neg, ieee_mant);
        return;
    }
    let is_sub: bool = ieee_exp == 0;
    let k: i64 = if is_sub {
        -1074
    } else {
        (ieee_exp as i64).wrapping_sub(1075)
    };
    let m: u64 = if is_sub {
        ieee_mant
    } else {
        ieee_mant | 0x0010_0000_0000_0000
    };
    let d: u64 = decimals as u64;
    if try_push_fixed_u64(s, neg, m, k, d, trim, round) {
        return;
    }
    push_f64_big(s, neg, m, k, d, trim, round);
}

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

/// Appends the `total <= 24` ASCII text bytes packed in `(w0, w1, w2)` (all bytes `< 0x80`).
/// Empty targets move the exact `raw_str_view` SSO string directly (`to_str` fast path, zero heap
/// allocations). Non-empty targets slice a constant-length `raw_str_view` (`16` when
/// `total <= 16`, else `23`) so `str_from_utf8_unchecked` avoids dynamic unaligned tail loads
/// spanning two 8-byte stores (which stall store-to-load forwarding).
#[inline(always)]
fn dbx_push_packed(s: &mut Str, w0: u64, w1: u64, w2: u64, total: u64) {
    if total > 23 {
        ryu_push_split(s, w0, w1, w2, total);
        return;
    }
    if s.is_empty() {
        let mut out: [u8; 24] = [0; 24];
        store_u64_le(&mut out, 0, w0);
        store_u64_le(&mut out, 8, w1);
        store_u64_le(&mut out, 16, w2);
        s.push_str(raw_str_view(&out[..total as usize]));
        return;
    }
    if total <= 16 {
        let mut out: [u8; 16] = [0; 16];
        store_u64_le(&mut out, 0, w0);
        store_u64_le(&mut out, 8, w1);
        let whole = raw_str_view(&out[..16]);
        let sv = &whole[..total as usize];
        s.push_str(sv);
    } else {
        let mut out: [u8; 24] = [0; 24];
        store_u64_le(&mut out, 0, w0);
        store_u64_le(&mut out, 8, w1);
        store_u64_le(&mut out, 16, w2);
        let whole = raw_str_view(&out[..23]);
        let sv = &whole[..total as usize];
        s.push_str(sv);
    }
}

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

/// Exact fixed-point formatting of `m * 2^k` with `d` decimal places (`0 <= d <= 18`) under `round`
/// whenever the rounded scaled integer fits in `u64`, using pure-register raw-BCD SWAR packing
/// (zero variable divisions, zero `write_decimal` calls, zero `while frac % 10 == 0` loops, zero
/// heap allocations).
#[inline(always)]
fn try_push_fixed_u64(
    s: &mut Str,
    neg: bool,
    m: u64,
    k: i64,
    d: u64,
    trim: bool,
    round: FixedRound,
) -> bool {
    assert!(d <= 18);
    let p: Wide = mul_wide(m, FIXED_POW5[d as usize]);
    let sh: i64 = k.wrapping_add(d as i64);
    let q: u64 = if sh < 0 {
        let r: u64 = 0i64.wrapping_sub(sh) as u64;
        if r < 64 {
            if p.hi.wrapping_shr(r as u32) != 0 {
                return false;
            }
            let q0: u64 =
                p.lo.wrapping_shr(r as u32) | p.hi.wrapping_shl(64u64.wrapping_sub(r) as u32);
            let half: u64 = p.lo.wrapping_shr(r.wrapping_sub(1) as u32) & 1;
            let sticky: bool =
                (p.lo & 1u64.wrapping_shl(r.wrapping_sub(1) as u32).wrapping_sub(1)) != 0;
            let up: u64 = fixed_round_up(half, q0, sticky, round);
            if up != 0 && q0 == u64::MAX {
                return false;
            }
            q0.wrapping_add(up)
        } else if r == 64 {
            let q0: u64 = p.hi;
            let half: u64 = p.lo >> 63u64;
            let sticky: bool = (p.lo & 0x7fff_ffff_ffff_ffff) != 0;
            q0.wrapping_add(fixed_round_up(half, q0, sticky, round))
        } else if r <= 96 {
            let sr: u64 = r.wrapping_sub(64);
            let q0: u64 = p.hi.wrapping_shr(sr as u32);
            let half: u64 = p.hi.wrapping_shr(sr.wrapping_sub(1) as u32) & 1;
            let sticky: bool = p.lo != 0
                || (p.hi & 1u64.wrapping_shl(sr.wrapping_sub(1) as u32).wrapping_sub(1)) != 0;
            q0.wrapping_add(fixed_round_up(half, q0, sticky, round))
        } else {
            0
        }
    } else {
        if p.hi != 0 {
            return false;
        }
        let su: u64 = sh as u64;
        if su >= 64 {
            if p.lo != 0 {
                return false;
            }
            0
        } else if su > 0 && p.lo.wrapping_shr(64u64.wrapping_sub(su) as u32) != 0 {
            return false;
        } else {
            p.lo.wrapping_shl(su as u32)
        }
    };
    if q == 0 {
        if trim || d == 0 {
            if neg {
                s.push_str("-0");
            } else {
                s.push_str("0");
            }
        } else {
            let (w0, w1, w2, total) = dbx_sign_cmov(
                neg,
                0x3030_3030_3030_2e30,
                DBX_ZEROS,
                DBX_ZEROS,
                d.wrapping_add(2),
            );
            dbx_push_packed(s, w0, w1, w2, total);
        }
        return true;
    }
    if q >= 10000000000000000 {
        push_fixed_u64_hi(s, neg, q, d, trim);
        return true;
    }
    let (d0, d1, klen, d_eff) = if q < 100000000 {
        let bcd: u64 = dbx_pack_8_bcd(q as u32);
        let lead: u64 = bcd.trailing_zeros() as u64 & 56;
        let w: u64 = (bcd | DBX_ZEROS).wrapping_shr(lead as u32);
        let kl: u64 = 8u64.wrapping_sub(lead >> 3u64);
        if trim {
            let tz: u64 = bcd.leading_zeros() as u64 >> 3u64;
            let drop: u64 = if tz < d { tz } else { d };
            (w, 0, kl.wrapping_sub(drop), d.wrapping_sub(drop))
        } else {
            (w, 0, kl, d)
        }
    } else {
        let hi_all: u64 = q / 100000000;
        let lo8: u32 = q.wrapping_sub(hi_all.wrapping_mul(100000000)) as u32;
        let f0_bcd: u64 = dbx_pack_8_bcd(hi_all as u32);
        let f1_bcd: u64 = dbx_pack_8_bcd(lo8);
        let lead: u64 = f0_bcd.trailing_zeros() as u64 & 56;
        let f0: u64 = f0_bcd | DBX_ZEROS;
        let f1: u64 = f1_bcd | DBX_ZEROS;
        let r0: u64 =
            f0.wrapping_shr(lead as u32) | ((f1 << 8u64) << (56u64.wrapping_sub(lead) & 63));
        let r1: u64 = f1.wrapping_shr(lead as u32);
        let kl: u64 = 16u64.wrapping_sub(lead >> 3u64);
        if trim {
            let tz: u64 = if lo8 != 0 {
                f1_bcd.leading_zeros() as u64 >> 3u64
            } else {
                8u64.wrapping_add(f0_bcd.leading_zeros() as u64 >> 3u64)
            };
            let drop: u64 = if tz < d { tz } else { d };
            (r0, r1, kl.wrapping_sub(drop), d.wrapping_sub(drop))
        } else {
            (r0, r1, kl, d)
        }
    };
    let (p0, p1, p2, len) = fixed_insert_dot(d0, d1, 0, klen, d_eff);
    let (w0, w1, w2, total) = dbx_sign_cmov(neg, p0, p1, p2, len);
    dbx_push_packed(s, w0, w1, w2, total);
    true
}

/// Out-of-line formatter for non-finite `f64` values (`NaN`, `inf`, `-inf`).
#[cold]
fn push_f64_special(s: &mut Str, neg: bool, ieee_mant: u64) {
    if ieee_mant != 0 {
        s.push_str("NaN");
    } else if neg {
        s.push_str("-inf");
    } else {
        s.push_str("inf");
    }
}

/// Exact big-natural fallback for [[std.text.push_f64]], [[std.text.push_f64_trimmed]], and
/// [[std.text.push_f64_ties_even]] when `round(m * 10^d * 2^k) >= 2^64`. Formats directly into a
/// 352-byte stack buffer with constant `/ 10^9` division and pushes in `<= 23`-byte SSO chunks
/// (zero temporary heap allocations). When `k >= 0`, `m * 2^k` is an exact integer so
/// `big_mul_pow5` and rounding are skipped completely.
#[cold]
fn push_f64_big(s: &mut Str, neg: bool, m: u64, k: i64, d: u64, trim: bool, round: FixedRound) {
    let mut n: [u32; 40] = [0; 40];
    let mut buf: [u8; 352] = [48; 352];
    if k >= 0 {
        let ku: u64 = k as u64;
        let w: u64 = ku >> 5u64;
        let b: u64 = ku & 31;
        let lo: u64 = (m & 0xffff_ffff).wrapping_shl(b as u32);
        let hi: u64 = (m >> 32u64)
            .wrapping_shl(b as u32)
            .wrapping_add(lo >> 32u64);
        let n1: u32 = (hi & 0xffff_ffff) as u32;
        let top: u32 = (hi >> 32u64) as u32;
        n[w as usize] = (lo & 0xffff_ffff) as u32;
        n[w.wrapping_add(1) as usize] = n1;
        let len: u64 = if top != 0 {
            n[w.wrapping_add(2) as usize] = top;
            w.wrapping_add(3)
        } else if n1 != 0 {
            w.wrapping_add(2)
        } else {
            w.wrapping_add(1)
        };
        let mut start: u64 = format_big_dec_at_end(&mut n, len, &mut buf);
        if neg {
            start = start.wrapping_sub(1);
            buf[start as usize] = 45;
        }
        let mut end: u64 = 320;
        if d > 0 && !trim {
            buf[320] = 46;
            end = 321u64.wrapping_add(d);
        }
        push_ascii_sso_chunks(s, &buf, start, end);
        return;
    }
    let mut len: u64 = big_set(&mut n, m);
    len = big_mul_pow5(&mut n, len, d);
    len = big_shl(&mut n, len, d);
    let shift: u64 = 0i64.wrapping_sub(k) as u64;
    let half_bit: u64 = shift.wrapping_sub(1);
    let half: u64 = if big_bit(&n, len, half_bit) { 1 } else { 0 };
    let sticky: bool =
        matches!(round, FixedRound::TiesEven) && half != 0 && big_has_low_bits(&n, len, half_bit);
    len = big_shr(&mut n, len, shift);
    let q0_lo: u64 = if len > 0 { n[0] as u64 } else { 0 };
    if fixed_round_up(half, q0_lo, sticky, round) != 0 {
        len = big_mul_add(&mut n, len, 1, 1);
    }
    let start: u64 = format_big_dec_at_end(&mut n, len, &mut buf);
    // Shift integer digits left by 1 (actually `buf[start..320]` has `>= 20 > d` digits)
    // and insert `.` at `320 - d` (defensively handles `320 - start <= d` too).
    // Shift integer digits left by 1 (actually `buf[start..320]` has `>= 20 > d` digits)
    // and insert `.` at `320 - d` (defensively handles `320 - start <= d` too).
    let mut out_start: u64 = start;
    let mut end: u64 = 320;
    if d > 0 {
        let min_start: u64 = 320u64.wrapping_sub(d).wrapping_sub(1);
        if out_start > min_start {
            out_start = min_start;
        }
        let split: u64 = 320u64.wrapping_sub(d);
        let mut i: u64 = out_start;
        while i < split {
            buf[i.wrapping_sub(1) as usize] = buf[i as usize];
            i = i.wrapping_add(1);
        }
        buf[split.wrapping_sub(1) as usize] = 46;
        out_start = out_start.wrapping_sub(1);
        if trim {
            while end > split && buf[end.wrapping_sub(1) as usize] == 48 {
                end = end.wrapping_sub(1);
            }
            if end == split {
                end = split.wrapping_sub(1);
            }
        }
    }
    if neg {
        out_start = out_start.wrapping_sub(1);
        buf[out_start as usize] = 45;
    }
    push_ascii_sso_chunks(s, &buf, out_start, end);
}

const DBX_ZEROS: u64 = 0x3030303030303030;

/// Pure-register SWAR: packs 8 zero-padded raw BCD digits (`0..=9`, before adding ASCII `'0'`) of
/// `v < 10^8` into little-endian `u64`, so callers run `trailing_zeros` / `leading_zeros` directly
/// in parallel with `| DBX_ZEROS` without a `DEC_POW10` lookup or round-trip `xor`.
#[inline(always)]
fn dbx_pack_8_bcd(v: u32) -> u64 {
    let hi: u32 = v / 10000;
    let lo: u32 = v.wrapping_sub(hi.wrapping_mul(10000));
    let q: u64 = hi as u64 | ((lo as u64) << 32u64);
    let c: u64 = (q.wrapping_mul(5243) >> 19u64) & 0x007f_0000_007f;
    let p: u64 = (q << 16u64).wrapping_sub(c.wrapping_mul(6553599));
    let t: u64 = (p.wrapping_mul(103) >> 10u64) & 0x000f_000f_000f_000f;
    (p << 8u64).wrapping_sub(t.wrapping_mul(2559))
}

/// Branchless variant of [[dbx_sign]] used by [[push_f64_ryu]] so a 50/50 sign stream stays on
/// `cmov` instead of mispredicting (leaving shared [[dbx_sign]] untouched for `std.json.put_f32`
/// and `std.json.put_f64`).
#[inline(always)]
fn dbx_sign_cmov(neg: bool, p0: u64, p1: u64, p2: u64, len: u64) -> (u64, u64, u64, u64) {
    let s0: u64 = 45 | (p0 << 8u64);
    let s1: u64 = (p0 >> 56u64) | (p1 << 8u64);
    let s2: u64 = (p1 >> 56u64) | (p2 << 8u64);
    let w0: u64 = if neg { s0 } else { p0 };
    let w1: u64 = if neg { s1 } else { p1 };
    let w2: u64 = if neg { s2 } else { p2 };
    (w0, w1, w2, len.wrapping_add(if neg { 1 } else { 0 }))
}

/// Packs `0 <= x < 10^16` into two zero-padded little-endian ASCII digit words via [[swar_pack_8]].
#[inline(always)]
fn swar_pack_16(x: u64) -> (u64, u64) {
    let hi8: u32 = (x / 100000000) as u32;
    let lo8: u32 = x.wrapping_sub((hi8 as u64).wrapping_mul(100000000)) as u32;
    (swar_pack_8(hi8), swar_pack_8(lo8))
}

/// Out-of-line push for the sole 24-byte case (`-d.dddddddddddddddde-ddd`), split into two inline
/// SSO chunks (`<= 23` bytes each) so `raw_str_view` never heap-allocates.
#[cold]
fn ryu_push_split(s: &mut Str, w0: u64, w1: u64, w2: u64, total: u64) {
    let mut out: [u8; 24] = [0; 24];
    store_u64_le(&mut out, 0, w0);
    store_u64_le(&mut out, 8, w1);
    store_u64_le(&mut out, 16, w2);
    s.push_str(raw_str_view(&out[..16]));
    s.push_str(raw_str_view(&out[16..total as usize]));
}

/// Writes `10^8 <= x < 10^16` (`9..=16` digits, `dlen = decimal_len(x)`) into
/// `out[at..at + dlen]` using [[swar_pack_16]] and two overlapping unaligned word stores.
/// Callers guarantee the digit band; `requires` carries only the bounds contract.
#[inline(always)]
fn write_decimal_mid_big_at(out: &mut [u8], at: u64, x: u64, dlen: u64) {
    assert!(at <= out.len() as u64 && dlen <= (out.len() as u64).wrapping_sub(at));
    let (f0, f1) = swar_pack_16(x);
    let sh: u64 = 16u64.wrapping_sub(dlen) << 3u64;
    let w0: u64 = if sh == 0 {
        f0
    } else {
        f0.wrapping_shr(sh as u32) | f1.wrapping_shl(64u64.wrapping_sub(sh) as u32)
    };
    store_u64_le(out, at, w0);
    store_u64_le(out, at.wrapping_add(dlen).wrapping_sub(8), f1);
}

/// Leading zero digits of the 4-digit high block `hi4` (`10^16 <= x <= u64.MAX`), `0..=3`.
#[inline(always)]
fn hi4_leading_zeros(hi4: u32) -> u64 {
    let result = (|| -> u64 {
        u64::wrapping_add(
            if hi4 < 1000 { 1 } else { 0 },
            if hi4 < 100 { 1 } else { 0 },
        )
        .wrapping_add(if hi4 < 10 { 1 } else { 0 })
    })();
    let r = result;
    assert!(r <= 3);
    result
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
    let mut buf: [u8; 16] = [0; 16];
    swar_write_16(&mut buf, hi4, mhi, mlo, lhi);
    store_u64_le(out, at, load_u64_le(&buf, off));
    store_u64_le(
        out,
        at.wrapping_add(8).wrapping_sub(off),
        load_u64_le(&buf, 8),
    );
    store_u32_le(out, at.wrapping_add(16).wrapping_sub(off), swar_pack_4(llo));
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

/// Exact powers of 5 for `0..=18` (`5^18 = 3_814_697_265_625 < 2^42`, so `m * 5^d < 2^95` for
/// every finite binary64 significand `m < 2^53`).
const FIXED_POW5: [u64; 19] = [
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
];

/// `1` when the fractional part (`half` at bit `-1`, `sticky` = any lower fractional bit set)
/// rounds `q0` up in magnitude under `round`, else `0`.
#[inline(always)]
fn fixed_round_up(half: u64, q0: u64, sticky: bool, round: FixedRound) -> u64 {
    let ties_even: bool = matches!(round, FixedRound::TiesEven);
    if half != 0 && (!ties_even || (q0 & 1) != 0 || sticky) {
        1
    } else {
        0
    }
}

/// Inserts a decimal point into the `klen` (`1..=20`) left-aligned ASCII digits packed in
/// `(d0, d1, d2)` with `d_eff` (`0..=18`) fractional places (all trailing bytes past `klen` are
/// `< 0x80`). Prepends `"0.000..."` when `klen <= d_eff`. Output length is `<= 21`.
#[inline(always)]
fn fixed_insert_dot(d0: u64, d1: u64, d2: u64, klen: u64, d_eff: u64) -> (u64, u64, u64, u64) {
    if d_eff == 0 {
        return (d0, d1, d2, klen);
    }
    if klen > d_eff {
        let at: u64 = klen.wrapping_sub(d_eff);
        if at < 8 {
            let sh: u64 = at << 3u64;
            let mask: u64 = 1u64.wrapping_shl(sh as u32).wrapping_sub(1);
            (
                (d0 & mask) | 46u64.wrapping_shl(sh as u32) | ((d0 & !mask) << 8u64),
                (d0 >> 56u64) | (d1 << 8u64),
                (d1 >> 56u64) | (d2 << 8u64),
                klen.wrapping_add(1),
            )
        } else if at < 16 {
            let sh: u64 = at.wrapping_sub(8) << 3u64;
            let mask: u64 = 1u64.wrapping_shl(sh as u32).wrapping_sub(1);
            (
                d0,
                (d1 & mask) | 46u64.wrapping_shl(sh as u32) | ((d1 & !mask) << 8u64),
                (d1 >> 56u64) | (d2 << 8u64),
                klen.wrapping_add(1),
            )
        } else {
            let sh: u64 = at.wrapping_sub(16) << 3u64;
            let mask: u64 = 1u64.wrapping_shl(sh as u32).wrapping_sub(1);
            (
                d0,
                d1,
                (d2 & mask) | 46u64.wrapping_shl(sh as u32) | ((d2 & !mask) << 8u64),
                klen.wrapping_add(1),
            )
        }
    } else {
        let pfx_bytes: u64 = d_eff.wrapping_sub(klen).wrapping_add(2);
        let out_len: u64 = d_eff.wrapping_add(2);
        let z0: u64 = 0x3030_3030_3030_2e30;
        if pfx_bytes < 8 {
            let pfx: u64 = pfx_bytes << 3u64;
            let rsh: u64 = 64u64.wrapping_sub(pfx);
            (
                (z0 & 1u64.wrapping_shl(pfx as u32).wrapping_sub(1)) | d0.wrapping_shl(pfx as u32),
                d0.wrapping_shr(rsh as u32) | d1.wrapping_shl(pfx as u32),
                d1.wrapping_shr(rsh as u32) | d2.wrapping_shl(pfx as u32),
                out_len,
            )
        } else if pfx_bytes < 16 {
            let pfx: u64 = pfx_bytes.wrapping_sub(8) << 3u64;
            let p1: u64 = (DBX_ZEROS & 1u64.wrapping_shl(pfx as u32).wrapping_sub(1))
                | d0.wrapping_shl(pfx as u32);
            let p2: u64 = if pfx == 0 {
                d1
            } else {
                d0.wrapping_shr(64u64.wrapping_sub(pfx) as u32) | d1.wrapping_shl(pfx as u32)
            };
            (z0, p1, p2, out_len)
        } else {
            let pfx: u64 = pfx_bytes.wrapping_sub(16) << 3u64;
            (
                z0,
                DBX_ZEROS,
                (DBX_ZEROS & 1u64.wrapping_shl(pfx as u32).wrapping_sub(1))
                    | d0.wrapping_shl(pfx as u32),
                out_len,
            )
        }
    }
}

/// Out-of-line formatter for `10^16 <= q <= u64.MAX` (`17..=20` digits), keeping
/// [[try_push_fixed_u64]]'s common `q < 10^16` path compact.
fn push_fixed_u64_hi(s: &mut Str, neg: bool, q: u64, d: u64, trim: bool) {
    let q1: u64 = q / 100000000;
    let lo8: u32 = q.wrapping_sub(q1.wrapping_mul(100000000)) as u32;
    let hi4: u32 = (q / 10000000000000000) as u32;
    let mid8: u32 = q1.wrapping_sub((hi4 as u64).wrapping_mul(100000000)) as u32;
    let h_bcd: u32 = dbx_pack_4_bcd(hi4);
    let m_bcd: u64 = dbx_pack_8_bcd(mid8);
    let l_bcd: u64 = dbx_pack_8_bcd(lo8);
    let off_bits: u64 = h_bcd.trailing_zeros() as u32 as u64 & 24;
    let hlen: u64 = 4u64.wrapping_sub(off_bits >> 3u64);
    let hsh: u64 = hlen << 3u64;
    let hrsh: u64 = 64u64.wrapping_sub(hsh);
    let hw: u64 = (h_bcd as u64 | 0x3030_3030).wrapping_shr(off_bits as u32);
    let mw: u64 = m_bcd | DBX_ZEROS;
    let lw: u64 = l_bcd | DBX_ZEROS;
    let r0: u64 = hw | mw.wrapping_shl(hsh as u32);
    let r1: u64 = mw.wrapping_shr(hrsh as u32) | lw.wrapping_shl(hsh as u32);
    let r2: u64 = lw.wrapping_shr(hrsh as u32);
    let mut kl: u64 = 16u64.wrapping_add(hlen);
    let mut d_eff: u64 = d;
    if trim {
        let tz: u64 = if lo8 != 0 {
            l_bcd.leading_zeros() as u64 >> 3u64
        } else if mid8 != 0 {
            8u64.wrapping_add(m_bcd.leading_zeros() as u64 >> 3u64)
        } else {
            16u64.wrapping_add(h_bcd.leading_zeros() as u32 as u64 >> 3u64)
        };
        let drop: u64 = if tz < d { tz } else { d };
        kl = kl.wrapping_sub(drop);
        d_eff = d_eff.wrapping_sub(drop);
    }
    let (p0, p1, p2, len) = fixed_insert_dot(r0, r1, r2, kl, d_eff);
    let (w0, w1, w2, total) = dbx_sign_cmov(neg, p0, p1, p2, len);
    dbx_push_packed(s, w0, w1, w2, total);
}

/// Converts big-natural `x[0..n]` (`n >= 1`, at most 309 decimal digits) into `buf[start..320]`
/// using constant division by `10^9` (multiply-shift, no hardware `div`) and [[dbx_pack_8_bcd]],
/// returning `start`.
fn format_big_dec_at_end(x: &mut [u32; 40], n0: u64, buf: &mut [u8; 352]) -> u64 {
    let mut n: u64 = n0;
    let mut pos: u64 = 320;
    while n > 0 {
        let mut r: u64 = 0;
        let mut i: u64 = n;
        while i > 0 {
            i = i.wrapping_sub(1);
            let t: u64 = (r << 32u64) | x[i as usize] as u64;
            let q: u64 = t / 1000000000;
            r = t.wrapping_sub(q.wrapping_mul(1000000000));
            x[i as usize] = q as u32;
        }
        while n > 0 && x[n.wrapping_sub(1) as usize] == 0 {
            n = n.wrapping_sub(1);
        }
        if n > 0 || r >= 100000000 {
            let top: u64 = r / 100000000;
            let lo8: u32 = r.wrapping_sub(top.wrapping_mul(100000000)) as u32;
            pos = pos.wrapping_sub(9);
            buf[pos as usize] = 48u8.wrapping_add(top as u8);
            store_u64_le(buf, pos.wrapping_add(1), dbx_pack_8_bcd(lo8) | DBX_ZEROS);
        } else {
            let dlen: u64 = decimal_len(r);
            pos = pos.wrapping_sub(dlen);
            let _ = write_decimal(buf, pos, r);
        }
    }
    pos
}

fn big_bit(x: &[u32], n: u64, i: u64) -> bool {
    i / 32 < n && (x[(i / 32) as usize] >> (i % 32) as u32) & 1 == 1
}

/// Appends `buf[start..end]` (all ASCII) via inline `<= 23`-byte SSO chunks so pre-reserved
/// destinations incur zero temporary heap allocations.
#[inline(always)]
fn push_ascii_sso_chunks(s: &mut Str, buf: &[u8], start: u64, end: u64) {
    let mut at: u64 = start;
    while end.wrapping_sub(at) > 23 {
        s.push_str(raw_str_view(
            &buf[at as usize..at.wrapping_add(23) as usize],
        ));
        at = at.wrapping_add(23);
    }
    if at < end {
        s.push_str(raw_str_view(&buf[at as usize..end as usize]));
    }
}

/// std.num big naturals, for exact float parsing and formatting. A number is the words
/// `x[0..n]` of a `[u32]`, least significant first, with no zero top word (0 is `n == 0`); the
/// caller sizes `x` for the largest result. Each operation works in place and returns the new
/// length.
///
/// `x * m + add`.
fn big_mul_add(x: &mut [u32], n: u64, m: u32, add: u32) -> u64 {
    if m == 0 {
        if add == 0 {
            return 0;
        } else {
            x[0] = add;
            return 1;
        }
    }
    let mut carry: u64 = add as u64;
    for i in 0..n {
        let t: u64 = x[i as usize] as u64 * m as u64 + carry;
        x[i as usize] = (t & 4294967295) as u32;
        carry = t >> 32;
    }
    if carry > 0 {
        x[n as usize] = carry as u32;
        n + 1
    } else {
        n
    }
}

fn big_mul_pow5(x: &mut [u32], n: u64, e: u64) -> u64 {
    if n == 0 || e == 0 {
        return n;
    }
    let rest: u64 = e % 13;
    let len: u64 = {
        let (mut i, mut len): (u64, u64) = (0, n);
        loop {
            if i == e / 13 {
                break len;
            } else {
                {
                    (i, len) = (i + 1, big_mul_add(x, len, 1220703125, 0));
                    continue;
                };
            }
        }
    };
    let p: u32 = {
        let (mut i, mut p): (u64, u32) = (0, 1);
        loop {
            if i == rest {
                break p;
            } else {
                {
                    (i, p) = (i + 1, p * 5);
                    continue;
                };
            }
        }
    };
    big_mul_add(x, len, p, 0)
}

/// `x / 2^bits`, rounded down.
fn big_shr(x: &mut [u32], n: u64, bits: u64) -> u64 {
    let w: u64 = bits / 32;
    if w >= n {
        0
    } else {
        let r: u32 = (bits % 32) as u32;
        for i in 0..n - w {
            let high: u32 = if i + w + 1 < n && r > 0 {
                x[(i + w + 1) as usize] << (32 - r)
            } else {
                0
            };
            x[i as usize] = (x[(i + w) as usize] >> r) | high;
        }
        {
            let mut len: u64 = n - w;
            loop {
                if len > 0 && x[(len - 1) as usize] == 0 {
                    {
                        len -= 1;
                        continue;
                    };
                } else {
                    break len;
                }
            }
        }
    }
}

/// Sets `x` to `v` and returns its length.
fn big_set(x: &mut [u32], v: u64) -> u64 {
    if v == 0 {
        0
    } else {
        x[0] = (v & 4294967295) as u32;
        let hi: u32 = (v >> 32) as u32;
        if hi == 0 {
            1
        } else {
            x[1] = hi;
            2
        }
    }
}

fn big_shl(x: &mut [u32], n: u64, bits: u64) -> u64 {
    if n == 0 || bits == 0 {
        n
    } else {
        let w: u64 = bits / 32;
        let r: u32 = (bits % 32) as u32;
        let top: u32 = if r == 0 {
            0
        } else {
            x[(n - 1) as usize] >> (32 - r)
        };
        if top != 0 {
            x[(n + w) as usize] = top;
        }
        {
            let mut i: u64 = n;
            loop {
                if i == 0 {
                    break;
                } else {
                    let low: u32 = if i >= 2 && r > 0 {
                        x[(i - 2) as usize] >> (32 - r)
                    } else {
                        0
                    };
                    x[(i - 1 + w) as usize] = (x[(i - 1) as usize] << r) | low;
                    {
                        i -= 1;
                        continue;
                    };
                }
            }
        }
        for i in 0..w {
            x[i as usize] = 0;
        }
        if top == 0 { n + w } else { n + w + 1 }
    }
}

/// Whether any bit strictly below `bits` (`0..bits`) is set in big-natural `x[0..n]`.
fn big_has_low_bits(x: &[u32], n: u64, bits: u64) -> bool {
    let full: u64 = bits >> 5u64;
    let stop: u64 = if full < n { full } else { n };
    let mut i: u64 = 0;
    while i < stop {
        if x[i as usize] != 0 {
            return true;
        }
        i = i.wrapping_add(1);
    }
    let rem: u32 = (bits & 31) as u32;
    rem != 0 && full < n && (x[full as usize] & 1u32.wrapping_shl(rem).wrapping_sub(1)) != 0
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

/// Pure-register SWAR: packs 4 zero-padded raw BCD digits (`0..=9`) of `v < 10_000` into `u32`.
#[inline(always)]
fn dbx_pack_4_bcd(v: u32) -> u32 {
    let c: u32 = v.wrapping_mul(5243) >> 19u32;
    let p: u32 = (v << 16u32).wrapping_sub(c.wrapping_mul(6553599));
    let t: u32 = (p.wrapping_mul(103) >> 10u32) & 0x000f_000f;
    (p << 8u32).wrapping_sub(t.wrapping_mul(2559))
}

/// The number of decimal digits of `x`, including one for zero.
#[inline(always)]
fn decimal_len(x: u64) -> u64 {
    let t: u64 = 64u64
        .wrapping_sub((x | 1).leading_zeros() as u64)
        .wrapping_mul(1233)
        >> 12;
    t.wrapping_add(1)
        .wrapping_sub(if x < DEC_POW10[t as usize] { 1 } else { 0 })
}

/// Appends `x` with exactly `decimals` digits after the point (none and no point when 0),
/// rounding its exact value half away from zero: `push_f64(mut s, 2.0 / 3.0, 2)` appends
/// `0.67`, and `1e300` all 301 digits. NaN appends `NaN` and infinities `inf` or `-inf`.
pub fn push_f64(s: &mut Str, x: f64, decimals: u8) {
    assert!(decimals <= 18);
    push_f64_fixed_impl(s, x, decimals, false, FixedRound::HalfAway);
}

/// Writes the decimal digits that fit starting at `at`. Returns the logical end even if
/// the output is short (an empty output therefore measures the encoding).
#[inline]
fn write_decimal(out: &mut [u8], at: u64, x: u64) -> u64 {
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

/// Rounding rule for fixed-point decimal formatting (`push_f{64,32}` and `push_f{64,32}_ties_even`).
#[derive(Clone, Copy, Debug)]
enum FixedRound {
    HalfAway,
    #[expect(
        dead_code,
        reason = "Blood's formatter has it; the engine rounds ties away"
    )]
    TiesEven,
}

/// A `u64`×`u64` product split into its high and low halves: `hi * 2^64 + lo` is the exact
/// product, the closest the language has to a `u128`.
#[derive(Clone, Copy, Debug)]
struct Wide {
    pub hi: u64,
    pub lo: u64,
}

fn mul_wide(lhs: u64, rhs: u64) -> Wide {
    Wide {
        hi: mul_hi(lhs, rhs),
        lo: lhs.wrapping_mul(rhs),
    }
}

#[cfg(test)]
mod tests {
    use super::fmt_f64_fixed;

    /// The same through the exact formatter of the standard library.
    fn plain(x: f64, decimals: u64) -> String {
        let p = decimals.min(18) as usize;
        if !x.is_finite() {
            return if x.is_nan() {
                "NaN".to_string()
            } else {
                (if x < 0.0 { "-inf" } else { "inf" }).to_string()
            };
        }
        // The formatter rounds exact ties to even. A tie has one more digit, a 5,
        // and a power-of-two denominator no larger than 2^(p + 1).
        let scaled = x * (1u64 << (p + 1)) as f64;
        if scaled.is_finite() && scaled.fract() == 0.0 {
            let s = format!("{x:.*}", p + 1);
            if s.ends_with('5') {
                return round_up_last(s, p);
            }
        }
        format!("{x:.p$}")
    }

    /// Drop the final digit of `s` and add one in the place before it.
    fn round_up_last(s: String, p: usize) -> String {
        let mut b = s.into_bytes();
        b.pop();
        if p == 0 {
            b.pop();
        }
        let mut i = b.len();
        loop {
            if i == 0 || b[i - 1] == b'-' {
                b.insert(i, b'1');
                break;
            }
            i -= 1;
            match b[i] {
                b'.' => {}
                b'9' => b[i] = b'0',
                _ => {
                    b[i] += 1;
                    break;
                }
            }
        }
        String::from_utf8(b).expect("digits are ASCII")
    }

    #[test]
    fn fixed_formatting_agrees_with_the_exact_formatter() {
        let check = |x: f64| {
            for p in [0, 1, 2, 3, 6, 15, 17, 18, 40] {
                assert_eq!(fmt_f64_fixed(x, p), plain(x, p), "{x:e} at {p}");
            }
        };
        for x in [
            0.0,
            0.5,
            2.5,
            0.125,
            1.005,
            9.5,
            0.9999999999,
            5e-324,
            f64::MIN_POSITIVE,
            f64::MAX,
            f64::INFINITY,
            f64::NAN,
            4503599627370495.5,
            4503599627370496.0,
            9007199254740991.0,
            18446744073709551615.0,
        ] {
            check(x);
            check(-x);
        }
        // Around every power of two, where the shift changes.
        for e in 0..2047u64 {
            for m in [0, 1, (1 << 52) - 1, 1 << 51] {
                check(f64::from_bits(e << 52 | m));
            }
        }
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        for i in 0..20_000u64 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            check(f64::from_bits(state));
            // Everyday sizes, and exact ties at each precision.
            check((state >> 24) as f64 / 1e6);
            check((state >> 40) as f64 / (1u64 << (i % 20)) as f64);
        }
    }
}
