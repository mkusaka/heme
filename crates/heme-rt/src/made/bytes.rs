//! Translated from `std.bytes`.
#[cfg(test)]
pub use crate::made::bytes_cursor_tests as cursor_tests;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bytes/ops.blood
/// Unsigned lexicographic order. A proper prefix sorts before its extension.
#[inline]
pub fn cmp(a: &[u8], b: &[u8]) -> Ordering {
    let i = rt::bytes::common_prefix_len(a, b);
    if i == a.len() as u64 || i == b.len() as u64 {
        (a.len() as u64).cmp(&(b.len() as u64))
    } else {
        a[i as usize].cmp(&b[i as usize])
    }
}

// std/bytes/ops.blood
/// Number of consecutive equal bytes starting at offset zero, up to the shorter length.
#[inline(always)]
pub fn common_prefix_len(a: &[u8], b: &[u8]) -> u64 {
    let n: u64 = if a.len() < b.len() {
        a.len() as u64
    } else {
        b.len() as u64
    };
    if n >= 8 {
        let x0: u64 = load_u64_le(a, 0) ^ load_u64_le(b, 0);
        if x0 != 0 {
            return x0.trailing_zeros() as u64 >> 3u64;
        }
        if n <= 16 {
            let off: u64 = n.wrapping_sub(8);
            let x1: u64 = load_u64_le(a, off) ^ load_u64_le(b, off);
            return if x1 != 0 {
                off.wrapping_add((x1.trailing_zeros() as u64 >> 3u64))
            } else {
                n
            };
        }
        return rt::common_prefix_len_long(a, b);
    }
    if n == 0 || a[0] != b[0] {
        return 0;
    }
    let mut i: u64 = 1;
    while i < n {
        if a[i as usize] != b[i as usize] {
            return i;
        }
        i = i.wrapping_add(1);
    }
    n
}

// std/bytes.blood
/// How many bytes of `d` equal `c`: `count_byte(d, 10u8)` is `wc -l`.
/// Uses overlapping 8/16/32-byte popcount probes for `8..=64` bytes, 4-way `u8x32` wrapping byte
/// accumulators (up to 255 steps = 32,640 bytes before widening to `i16x16`, max `32,640 <= i16.MAX`)
/// for `>= 512` bytes, and 64/32-byte bitmask popcount for remaining tails.
pub fn count_byte(d: &[u8], c: u8) -> u64 {
    let n: u64 = d.len() as u64;
    if n < 32 {
        if n >= 16 {
            let v: U8x16 = U8x16::splat(c);
            let m0: u64 = U8x16::load(d, 0).eq(v).bitmask() as u64;
            let m1: u64 = U8x16::load(d, n.wrapping_sub(16) as usize).eq(v).bitmask() as u64;
            return (m0 | (m1.wrapping_shr(32u64.wrapping_sub(n) as u32) << 16u64)).count_ones()
                as u64;
        }
        if n >= 8 {
            let k: u64 = rt::eq_byte_mask_u64(load_u64_le(d, 0), c).count_ones() as u64;
            if n > 8 {
                let m1: u64 = rt::eq_byte_mask_u64(load_u64_le(d, n.wrapping_sub(8)), c);
                return k.wrapping_add(
                    m1.wrapping_shr((16u64.wrapping_sub(n) << 3u64) as u32)
                        .count_ones() as u64,
                );
            }
            return k;
        }
        let mut k: u64 = 0;
        for i in 0u64..n {
            if d[i as usize] == c {
                k = k.wrapping_add(1);
            }
        }
        return k;
    }
    let vc: U8x32 = U8x32::splat(c);
    if n <= 64 {
        let m0: u64 = U8x32::load(d, 0).eq(vc).bitmask() as u64;
        let m1: u64 = U8x32::load(d, n.wrapping_sub(32) as usize).eq(vc).bitmask() as u64;
        return (m0 | (m1.wrapping_shr(64u64.wrapping_sub(n) as u32) << 32u64)).count_ones() as u64;
    }
    let mut total: u64 = 0;
    let mut at: u64 = 0;
    if n >= 512 {
        let vz: U8x32 = U8x32::splat(0);
        let vo: U8x32 = U8x32::splat(1);
        while n.wrapping_sub(at) >= 128 {
            let rem: u64 = n.wrapping_sub(at) >> 7u64;
            let steps: u64 = if rem < 255 { rem } else { 255 };
            let span: u64 = steps << 7u64;
            let blk = &d[at as usize..at.wrapping_add(span) as usize];
            let blen: u64 = blk.len() as u64;
            if blen >= 128 {
                let mut a0: U8x32 = vz;
                let mut a1: U8x32 = vz;
                let mut a2: U8x32 = vz;
                let mut a3: U8x32 = vz;
                let mut j: u64 = 0;
                let lim: u64 = blen.wrapping_sub(128);
                while j <= lim {
                    let w0_: &[_; 128] = rt::window(blk, j);
                    a0 = a0 + U8x32::load(w0_, 0).eq(vc).select(vo, vz);
                    a1 = a1 + U8x32::load(w0_, 32).eq(vc).select(vo, vz);
                    a2 = a2 + U8x32::load(w0_, 64).eq(vc).select(vo, vz);
                    a3 = a3 + U8x32::load(w0_, 96).eq(vc).select(vo, vz);
                    j = j.wrapping_add(128);
                }
                let sum: I16x16 = (rt::widen_u8x32(a0) + rt::widen_u8x32(a1))
                    + (rt::widen_u8x32(a2) + rt::widen_u8x32(a3));
                total = total.wrapping_add(rt::sum_i16(sum) as u64);
            }
            at = at.wrapping_add(span);
        }
    }
    let s = &d[..n as usize];
    if s.len() as u64 == n && n >= 64 {
        let lim64: u64 = n.wrapping_sub(64);
        while at <= lim64 {
            let w1_: &[_; 64] = rt::window(s, at);
            let m0: u64 = U8x32::load(w1_, 0).eq(vc).bitmask() as u64;
            let m1: u64 = U8x32::load(w1_, 32).eq(vc).bitmask() as u64;
            total = total.wrapping_add((m0 | (m1 << 32u64)).count_ones() as u64);
            at = at.wrapping_add(64);
        }
        if at <= n.wrapping_sub(32) {
            total = total.wrapping_add(
                U8x32::load(s, at as usize).eq(vc).bitmask().count_ones() as u32 as u64
            );
            at = at.wrapping_add(32);
        }
        if at < n {
            let base: u64 = n.wrapping_sub(32);
            let m: u64 = U8x32::load(s, base as usize).eq(vc).bitmask() as u64;
            total = total
                .wrapping_add(m.wrapping_shr(at.wrapping_sub(base) as u32).count_ones() as u64);
        }
    }
    total
}

// std/bytes.blood
/// Validates and decodes one RFC 3629 UTF-8 scalar starting at `bytes[i]`, returning
/// `std.text.Decoded { c, len }` (`len` in `1..=4`). Shares [[utf8_second_bounds]] and
/// [[read_utf8_byte]] with [[std.bytes.utf8_step]], failing `std.Malformed { at }` at
/// `bytes.len` when `i >= bytes.len` or at the first invalid or truncated byte.
#[inline]
pub fn decode_utf8_at(bytes: &[u8], i: u64) -> Result<Decoded, Malformed> {
    if i >= bytes.len() as u64 {
        return Err(Malformed {
            at: bytes.len() as u64,
        });
    }
    let b0: u8 = bytes[i as usize];
    if b0 < 128 {
        return Ok(Decoded {
            c: rt::text::Char(b0 as u32),
            len: 1,
        });
    }
    rt::decode_utf8_non_ascii(bytes, i, b0)
}

// std/bytes.blood
/// Calls `line(text, mut out)` for each line of `src` as `std.bytes.next_line` reads them: split
/// at each `\n`, with a `\r` before it dropped, and no empty line after a final `\n` (the lines of
/// `"a\r\n\nb"` are `a`, an empty line, then `b`). The line body of a `std.os.filter`:
/// `std.os.filter(|s: [u8], mut o: std.bytes.Bytes| -> () { std.bytes.each_line(s, mut o, f) })`.
pub fn each_line(src: &[u8], out: &mut Bytes, mut line: impl FnMut(&[u8], &mut Bytes)) {
    let n: u64 = src.len() as u64;
    {
        let mut at: u64 = 0;
        loop {
            if at >= n {
                break;
            } else {
                let mut next: u64 = at;
                let end: u64 = rt::bytes::next_line(src, &mut next);
                line(&src[at as usize..end as usize], out);
                {
                    at = next;
                    continue;
                };
            }
        }
    }
}

// std/bytes.blood
/// Encodes Unicode scalar `cp` as UTF-8 into `dst[at..at + width]` and returns `width` (`1..=4`).
/// Fails `std.Malformed { at }` when `cp` is a surrogate (`0xD800..=0xDFFF`) or above `0x10FFFF`.
/// Traps `bounds_check` before writing any byte when `at + width > dst.len`.
#[inline]
pub fn encode_utf8_at(dst: &mut [u8], at: u64, cp: u32) -> Result<u64, Malformed> {
    if cp < 0x80 {
        dst[at as usize] = cp as u8;
        Ok(1)
    } else if cp < 0x800 {
        if at > dst.len() as u64 || (dst.len() as u64).wrapping_sub(at) < 2 {
            let _ = dst[dst.len()];
        }
        dst[at as usize] = 0xC0 | (cp >> 6u32) as u8;
        dst[at.wrapping_add(1) as usize] = 0x80 | (cp & 0x3F) as u8;
        Ok(2)
    } else if cp > 0x10FFFF || (cp >= 0xD800 && cp <= 0xDFFF) {
        Err(Malformed { at })
    } else if cp < 0x10000 {
        if at > dst.len() as u64 || (dst.len() as u64).wrapping_sub(at) < 3 {
            let _ = dst[dst.len()];
        }
        dst[at as usize] = 0xE0 | (cp >> 12u32) as u8;
        dst[at.wrapping_add(1) as usize] = 0x80 | ((cp >> 6u32) & 0x3F) as u8;
        dst[at.wrapping_add(2) as usize] = 0x80 | (cp & 0x3F) as u8;
        Ok(3)
    } else {
        if at > dst.len() as u64 || (dst.len() as u64).wrapping_sub(at) < 4 {
            let _ = dst[dst.len()];
        }
        dst[at as usize] = 0xF0 | (cp >> 18u32) as u8;
        dst[at.wrapping_add(1) as usize] = 0x80 | ((cp >> 12u32) & 0x3F) as u8;
        dst[at.wrapping_add(2) as usize] = 0x80 | ((cp >> 6u32) & 0x3F) as u8;
        dst[at.wrapping_add(3) as usize] = 0x80 | (cp & 0x3F) as u8;
        Ok(4)
    }
}

// std/bytes.blood
/// Whether `d` ends with `suffix`. An empty suffix matches every slice.
#[inline]
pub fn ends_with(d: &[u8], suffix: &[u8]) -> bool {
    suffix.len() <= d.len() && rt::bytes::eq(&d[d.len() - suffix.len()..d.len()], suffix)
}

// std/bytes.blood
/// Whether `a` and `b` hold the same bytes: checks lengths first, returns `true` for empty slices,
/// compares `4..=16` bytes inline with overlapping scalar loads, and delegates all other lengths
/// to `eq_other` (which handles `1..=3` and `17..=64` bytes, forwarding longer pairs to `eq_long`).
#[inline]
pub fn eq(a: &[u8], b: &[u8]) -> bool {
    let n: u64 = a.len() as u64;
    if n != b.len() as u64 {
        false
    } else if n == 0 {
        true
    } else if n >= 8 && n <= 16 {
        let t = n.wrapping_sub(8);
        ((load_u64_le(a, 0) ^ load_u64_le(b, 0)) | (load_u64_le(a, t) ^ load_u64_le(b, t))) == 0
    } else if n >= 4 && n < 8 {
        let t = n.wrapping_sub(4);
        ((load_u32_le(a, 0) ^ load_u32_le(b, 0)) | (load_u32_le(a, t) ^ load_u32_le(b, t))) == 0
    } else {
        rt::eq_other(a, b)
    }
}

// std/bytes/ops.blood
/// Whether `bytes[from..to]` is `lit` ignoring ASCII case. Other bytes compare exactly.
pub fn eq_ignore_ascii_case(bytes: &[u8], from: u64, to: u64, lit: &str) -> bool {
    assert!(from <= to && to <= bytes.len() as u64);
    let n: u64 = lit.len() as u64;
    if to.wrapping_sub(from) != n {
        return false;
    }
    let sub = &bytes[from as usize..to as usize];
    let lb = lit.as_bytes();
    let mut i: u64 = 0;
    if sub.len() as u64 == n && lb.len() as u64 == n && n >= 64 {
        let lim64: u64 = n.wrapping_sub(64);
        while i <= lim64 {
            let w2_: &[_; 64] = rt::window(sub, i);
            let a0: U8x32 = U8x32::load(w2_, 0).to_ascii_lower();
            let w3_: &[_; 64] = rt::window(lb, i);
            let b0: U8x32 = U8x32::load(w3_, 0).to_ascii_lower();
            let a1: U8x32 = U8x32::load(w2_, 32).to_ascii_lower();
            let b1: U8x32 = U8x32::load(w3_, 32).to_ascii_lower();
            if ((!a0.eq(b0)) | (!a1.eq(b1))).any() {
                return false;
            }
            i = i.wrapping_add(64);
        }
    }
    if n.wrapping_sub(i) >= 32 {
        let a: U8x32 = U8x32::load(sub, i as usize).to_ascii_lower();
        let b: U8x32 = U8x32::load(lb, i as usize).to_ascii_lower();
        if (!a.eq(b)).any() {
            return false;
        }
        i = i.wrapping_add(32);
    }
    if n.wrapping_sub(i) >= 16 {
        let a: U8x16 = U8x16::load(sub, i as usize).to_ascii_lower();
        let b: U8x16 = U8x16::load(lb, i as usize).to_ascii_lower();
        if (!a.eq(b)).any() {
            return false;
        }
        i = i.wrapping_add(16);
    }
    'find_2: {
        for k in i..n {
            if sub[k as usize].to_ascii_lowercase() != lb[k as usize].to_ascii_lowercase() {
                break 'find_2 false;
            }
        }
        true
    }
}

// std/bytes.blood
/// What `std.os.filter(body)` would print for stdin `input`, with no I/O: a filter's test is
/// `std.bytes.filter_str("in", body)? == "out"`. Fails `Malformed` when the output isn't
/// UTF-8 rather than hiding the bytes; push bytes into a `Bytes` and call `body` directly to
/// test raw input or output.
pub fn filter_str(input: &str, body: impl FnOnce(&[u8], &mut Bytes)) -> Result<Str, Malformed> {
    let raw = input.as_bytes();
    let mut out: Bytes = Bytes::with_capacity(256);
    body(raw, &mut out);
    rt::bytes_into_str(out)
}

// std/bytes/ops.blood
/// The offset of the first `needle` in `buf[from..to]`, or `to` when there is none; an empty
/// needle is at `from`. This is the one search for a run of bytes, under `std.text.find` and
/// its family too. It looks for the needle's two rarest bytes at their distance apart
/// ([[BYTE_RANK]]) and compares the whole needle only where both are, so text without them
/// passes at under half an instruction a byte. When the pair is everywhere and the needle is
/// not, it is the plain loop: up to `needle.len` comparisons at each offset.
#[inline]
pub fn find(buf: &[u8], from: u64, to: u64, needle: &[u8]) -> u64 {
    assert!(from <= to && to <= buf.len() as u64);
    let result__ = (|| -> u64 {
        let m: u64 = needle.len() as u64;
        if m == 0 {
            from
        } else if to.wrapping_sub(from) < m {
            to
        } else if m >= 4 && m <= 8 {
            let (k1, k2) = rt::bytes::find_pair_offsets(needle);
            if k1 >= m || k2 >= m {
                return to;
            }
            let tail: u64 = m.wrapping_sub(4);
            let w0: u32 = load_u32_le(needle, 0);
            let w1: u32 = load_u32_le(needle, tail);
            from.wrapping_add(rt::find_pair_u32(
                &buf[from as usize..to as usize],
                k1,
                k2,
                tail,
                needle[k1 as usize],
                needle[k2 as usize],
                w0,
                w1,
            ))
        } else if m == 1 {
            rt::find_byte_one(buf, from, to, needle[0])
        } else {
            from.wrapping_add(rt::find_pair_slice(
                &buf[from as usize..to as usize],
                needle,
            ))
        }
    })();
    let r = result__;
    assert!(r >= from && r <= to);
    result__
}

// std/bytes/ops.blood
/// First offset of either byte, independent of needle order.
#[inline]
pub fn find_any2(haystack: &[u8], a: u8, b: u8) -> Option<u64> {
    let hit = rt::bytes::find_byte2(haystack, 0, haystack.len() as u64, a, b);
    if hit < haystack.len() as u64 {
        Some(hit)
    } else {
        None
    }
}

// std/bytes/ops.blood
/// The offset of the first `needle` in `buf[from..to]`, or `to` when there is none. Under 16
/// bytes, scans inline with a scalar byte loop ([[find_byte_near]]). For `16..=31` bytes, probes
/// two overlapping 16-byte blocks with `match16_any` at `from` and `find_last16` at `to - 16`.
/// From 32 bytes, probes up to three inline 32-byte blocks at `from`, `from + 32`, and
/// `from + 64`, using an overlapping `find_last32` tail at `to - 32` for `32..=128`, and hands
/// `to - from > 128` to the out-of-line [[find_byte_wide]] (passed `from` directly, starting
/// [[find_mid_rest]] at `from + 96`, up to six 2x16-byte OR-reduced steps via `.any()`,
/// deferring `.bitmask()` until a hit on 16-lane masks to avoid wide-mask scalarization on NEON;
/// and [[find_byte_far]] for 256-byte (8x32) skips when `to - from > FIND_BYTE_MID_LIMIT`).
#[inline(always)]
pub fn find_byte(buf: &[u8], from: u64, to: u64, needle: u8) -> u64 {
    assert!(from <= to && to <= buf.len() as u64);
    let result__: u64 = {
        let rem: u64 = to.wrapping_sub(from);
        if rem < 16 {
            rt::find_byte_near(buf, from, to, needle)
        } else if rem < 32 {
            let b0: u32 =
                rt::match16_any(U8x16::load(buf, from as usize), needle, needle, needle).bitmask();
            if b0 != 0 {
                from.wrapping_add(b0.trailing_zeros() as u32 as u64)
            } else {
                rt::find_last16(buf, to, needle, needle, needle)
            }
        } else {
            let nv: U8x32 = U8x32::splat(needle);
            let b0: u32 = U8x32::load(buf, from as usize).eq(nv).bitmask();
            if b0 != 0 {
                from.wrapping_add(b0.trailing_zeros() as u32 as u64)
            } else if rem <= 64 {
                rt::find_last32(buf, to, needle, needle, needle)
            } else {
                let b1: u32 = U8x32::load(buf, from.wrapping_add(32) as usize)
                    .eq(nv)
                    .bitmask();
                if b1 != 0 {
                    from.wrapping_add(32)
                        .wrapping_add(b1.trailing_zeros() as u32 as u64)
                } else if rem <= 96 {
                    rt::find_last32(buf, to, needle, needle, needle)
                } else {
                    let b2: u32 = U8x32::load(buf, from.wrapping_add(64) as usize)
                        .eq(nv)
                        .bitmask();
                    if b2 != 0 {
                        from.wrapping_add(64)
                            .wrapping_add(b2.trailing_zeros() as u32 as u64)
                    } else if rem <= 128 {
                        rt::find_last32(buf, to, needle, needle, needle)
                    } else {
                        rt::find_byte_wide(buf, from, to, needle)
                    }
                }
            }
        }
    };
    let r = result__;
    assert!(r >= from && r <= to);
    result__
}

// std/bytes/ops.blood
/// The first of either needle in `buf[from..to]`, or `to`.
#[inline]
pub fn find_byte2(buf: &[u8], from: u64, to: u64, a: u8, b: u8) -> u64 {
    assert!(from <= to && to <= buf.len() as u64);
    let result__: u64 = {
        let rem: u64 = to.wrapping_sub(from);
        if rem < 16 {
            rt::find_byte2_near(buf, from, to, a, b)
        } else {
            let mid_to: u64 = if rem > rt::FIND_MID_LIMIT {
                from.wrapping_add(rt::FIND_MID_LIMIT)
            } else {
                to
            };
            let r: u64 = rt::find_simd_prefix(buf, from, mid_to, a, b, b);
            if r == mid_to && mid_to < to {
                rt::find_byte2_far(&buf[..to as usize], mid_to, a, b)
            } else {
                r
            }
        }
    };
    let r = result__;
    assert!(r >= from && r <= to);
    result__
}

// std/bytes/ops.blood
/// The offset of the first `a`, `b` or `c` in `buf[from..to]`, or `to` when there is none:
/// shares [[find_simd_prefix]] with [[std.bytes.find_byte2]], with [[find_byte3_near]] under 16
/// bytes and [[find_byte3_far]] past `FIND_MID_LIMIT`.
#[inline]
pub fn find_byte3(buf: &[u8], from: u64, to: u64, a: u8, b: u8, c: u8) -> u64 {
    assert!(from <= to && to <= buf.len() as u64);
    let result__: u64 = {
        let rem: u64 = to.wrapping_sub(from);
        if rem < 16 {
            rt::find_byte3_near(buf, from, to, a, b, c)
        } else {
            let mid_to: u64 = if rem > rt::FIND_MID_LIMIT {
                from.wrapping_add(rt::FIND_MID_LIMIT)
            } else {
                to
            };
            let r: u64 = rt::find_simd_prefix(buf, from, mid_to, a, b, c);
            if r == mid_to && mid_to < to {
                rt::find_byte3_far(&buf[..to as usize], mid_to, a, b, c)
            } else {
                r
            }
        }
    };
    let r = result__;
    assert!(r >= from && r <= to);
    result__
}

// std/bytes/ops.blood
/// First offset of `needle` in the whole slice. The range kernel [[std.bytes.find_byte]]
/// uses the end of its range for a miss; this returns `None`.
#[inline]
pub fn find_byte_opt(haystack: &[u8], needle: u8) -> Option<u64> {
    let hit = rt::bytes::find_byte(haystack, 0, haystack.len() as u64, needle);
    if hit < haystack.len() as u64 {
        Some(hit)
    } else {
        None
    }
}

// std/bytes/ops.blood
/// The offset of the first byte in `d[from..to]` that is not ASCII (`>= 128u8`), or `to`
/// when every byte is ASCII. Skips 256 bytes a step by OR-reducing eight 32-byte SIMD loads,
/// then 32-byte and 16-byte SIMD masks, an 8-byte SWAR word, and single bytes, so a step costs a
/// hit, not a byte. Never reads past `to`.
pub fn find_non_ascii(d: &[u8], from: u64, to: u64) -> u64 {
    assert!(from <= to && to <= d.len() as u64);
    let result__ = (|| -> u64 {
        let n: u64 = to.wrapping_sub(from);
        let sub = &d[from as usize..to as usize];
        let mut at: u64 = 0;
        if sub.len() as u64 == n {
            if n >= 256 {
                let limit256: u64 = n.wrapping_sub(256);
                while at <= limit256 {
                    let w4_: &[_; 256] = rt::window(sub, at);
                    let v0: U8x32 = U8x32::load(w4_, 0) | U8x32::load(w4_, 32);
                    let v1: U8x32 = U8x32::load(w4_, 64) | U8x32::load(w4_, 96);
                    let v2: U8x32 = U8x32::load(w4_, 128) | U8x32::load(w4_, 160);
                    let v3: U8x32 = U8x32::load(w4_, 192) | U8x32::load(w4_, 224);
                    let hi: U8x32 = (v0 | v1) | (v2 | v3);
                    if hi.ge(U8x32::splat(128u8)).any() {
                        break;
                    }
                    at = at.wrapping_add(256);
                }
                if at == n {
                    return to;
                }
            }
            if n >= 64 {
                let limit64: u64 = n.wrapping_sub(64);
                while at <= limit64 {
                    let w5_: &[_; 64] = rt::window(sub, at);
                    let m0: u32 = U8x32::load(w5_, 0).ge(U8x32::splat(128u8)).bitmask();
                    let m1: u32 = U8x32::load(w5_, 32).ge(U8x32::splat(128u8)).bitmask();
                    let m: u64 = m0 as u64 | ((m1 as u64) << 32u64);
                    if m != 0 {
                        return from
                            .wrapping_add(at)
                            .wrapping_add(m.trailing_zeros() as u64);
                    }
                    at = at.wrapping_add(64);
                }
                if at == n {
                    return to;
                }
            }
            if n >= 32 && at <= n.wrapping_sub(32) {
                let m: u32 = U8x32::load(sub, at as usize)
                    .ge(U8x32::splat(128u8))
                    .bitmask();
                if m != 0 {
                    return from
                        .wrapping_add(at)
                        .wrapping_add(m.trailing_zeros() as u32 as u64);
                }
                at = at.wrapping_add(32);
            }
            if n >= 16 && at <= n.wrapping_sub(16) {
                let m: u32 = U8x16::load(sub, at as usize)
                    .ge(U8x16::splat(128u8))
                    .bitmask();
                if m != 0 {
                    return from
                        .wrapping_add(at)
                        .wrapping_add(m.trailing_zeros() as u32 as u64);
                }
                at = at.wrapping_add(16);
            }
            if n >= 8 && at <= n.wrapping_sub(8) {
                let h: u64 = load_u64_le(sub, at) & 0x8080_8080_8080_8080;
                if h != 0 {
                    return from
                        .wrapping_add(at)
                        .wrapping_add((h.trailing_zeros() as u64 >> 3u64));
                }
                at = at.wrapping_add(8);
            }
            while at < n && sub[at as usize] < 128 {
                at = at.wrapping_add(1);
            }
        }
        from.wrapping_add(at)
    })();
    let r = result__;
    assert!(r >= from && r <= to);
    result__
}

// std/bytes/ops.blood
/// Two distinct offsets `(k1, k2)` into `needle` for [[std.bytes.find]]: `k1` is its rarest byte
/// by [[BYTE_RANK]] (first on tie), and `k2` is the rarest offset holding a different byte value
/// (`needle[k2] != needle[k1]`) so needles with repeated punctuation such as `"status":500` never
/// probe the same byte twice. When every byte in `needle` is equal (e.g. `"aaaa"`), `k2` pairs
/// with the far end.
#[inline(always)]
pub fn find_pair_offsets(needle: &[u8]) -> (u64, u64) {
    assert!(needle.len() >= 2);
    let n: u64 = needle.len() as u64;
    let mut k1: u64 = 0;
    let mut c1: u8 = needle[0];
    let mut r1: u64 = rt::BYTE_RANK[c1 as u64 as usize] as u64;
    let mut k2: u64 = n;
    let mut r2: u64 = 256;
    for i in 1..n {
        let b: u8 = needle[i as usize];
        let r: u64 = rt::BYTE_RANK[b as u64 as usize] as u64;
        if r < r1 {
            k2 = k1;
            r2 = r1;
            k1 = i;
            c1 = b;
            r1 = r;
        } else if b != c1 && r < r2 {
            k2 = i;
            r2 = r;
        }
    }
    if k2 == n {
        k2 = n.wrapping_sub(1);
    }
    (k1, k2)
}

// std/bytes/ops.blood
/// The first offset `i` in `d[from..to]` where `(lo[d[i] & 15] & hi[d[i] >> 4]) != 0`, or `to`.
/// Probes 32 bytes inline, strides by 64 (2x32), then finishes with overlapping SIMD loads (never
/// reading past `to`) and a scalar loop when `to < 16`.
#[inline(always)]
pub fn find_stop_nibble(d: &[u8], from: u64, to: u64, lo: [u8; 16], hi: [u8; 16]) -> u64 {
    assert!(from <= to && to <= d.len() as u64);
    let result__: u64 =
        { rt::find_stop_nibble_probe(d, from, to, lo, hi, 0, 0, NibbleStopMode::Match) };
    let r = result__;
    assert!(r >= from && r <= to);
    result__
}

// std/bytes/ops.blood
/// The first offset `i` in `d[from..to]` where `(lo[d[i] & 15] & hi[d[i] >> 4]) == 0`, or `to`.
/// The complement of [[std.bytes.find_stop_nibble]], for allow-list nibble tables.
#[inline(always)]
pub fn find_stop_nibble_not(d: &[u8], from: u64, to: u64, lo: [u8; 16], hi: [u8; 16]) -> u64 {
    assert!(from <= to && to <= d.len() as u64);
    let result__: u64 =
        { rt::find_stop_nibble_probe(d, from, to, lo, hi, 0, 0, NibbleStopMode::NotMatch) };
    let r = result__;
    assert!(r >= from && r <= to);
    result__
}

// std/bytes/ops.blood
/// The first offset `i` in `d[from..to]` matching `(lo[d[i] & 15] & hi[d[i] >> 4]) != 0`, `a`, or
/// `b`, or `to`. Lets callers keep one constant base table and add two dynamic delimiter bytes.
#[inline(always)]
pub fn find_stop_nibble_or2(
    d: &[u8],
    from: u64,
    to: u64,
    lo: [u8; 16],
    hi: [u8; 16],
    a: u8,
    b: u8,
) -> u64 {
    assert!(from <= to && to <= d.len() as u64);
    let result__: u64 =
        { rt::find_stop_nibble_probe(d, from, to, lo, hi, a, b, NibbleStopMode::MatchOr2) };
    let r = result__;
    assert!(r >= from && r <= to);
    result__
}

// std/bytes/ops.blood
/// The `c`s at or after `from`: `let h = std.bytes.hits(10u8, 0)`, then `h.next(d)` until None.
pub fn hits(c: u8, from: u64) -> Hits {
    Hits {
        c,
        base: from,
        mask: 0,
        ahead: from,
    }
}

// std/bytes.blood
/// Whether every byte of `d` is ASCII (under 128), without allocating or copying: no byte
/// at or above `128` in the whole view.
#[inline]
pub fn is_ascii(d: &[u8]) -> bool {
    if d.len() <= 64 {
        rt::is_ascii_short(d)
    } else {
        rt::skip_ascii_ge64(d) == d.len() as u64
    }
}

// std/bytes.blood
/// Whether `c` is a space in the C locale (`isspace`): tab, newline, vertical tab, form feed,
/// carriage return or space. Unlike `std.text.is_ascii_space`, it includes vertical tab (11).
pub fn is_space(c: u8) -> bool {
    c == b' ' || (c >= b'\t' && c <= b'\r')
}

// std/bytes.blood
/// Whether `bytes` is well-formed UTF-8, without allocating or copying. Call
/// `std.bytes.validate_utf8` when you need the byte offset of the first invalid byte.
#[inline]
pub fn is_valid_utf8(bytes: &[u8]) -> bool {
    match 'try_1: {
        match rt::bytes::validate_utf8(bytes) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(Malformed { .. }) => false,
    }
}

// std/bytes.blood
/// Whether `bytes[from..to]` is well-formed UTF-8, without allocating or copying.
///
/// When `from..to` is preceded by three ASCII bytes (`from >= 3`) and followed by an ASCII byte at
/// `bytes[to]` with at least 32 readable bytes (`to <= bytes.len - 32`), validates 32-byte chunks
/// directly in `bytes` via [[kl_eval32]] until `bytes[to]` is covered (reading at most 31 bytes
/// past `to`). On any edge window or nonzero error lane (including invalid bytes in the lookahead),
/// falls back to [[std.bytes.is_valid_utf8]] on `bytes[from..to]`.
pub fn is_valid_utf8_range(bytes: &[u8], from: u64, to: u64) -> bool {
    assert!(from <= to && to <= bytes.len() as u64);
    let n: u64 = bytes.len() as u64;
    if from >= 3
        && from < to
        && n >= 32
        && to <= n.wrapping_sub(32)
        && bytes[to as usize] < 128
        && (load_u32_le(bytes, from.wrapping_sub(3)) & 0x0080_8080) == 0
    {
        let prev_hi: U8x32 = U8x32::from_array(rt::UTF8_PREV_HI);
        let prev_lo: U8x32 = U8x32::from_array(rt::UTF8_PREV_LO);
        let cur_hi: U8x32 = U8x32::from_array(rt::UTF8_CUR_HI);
        let nib: U8x32 = U8x32::splat(15);
        let sh4: U8x32 = U8x32::splat(4);
        let lead3: U8x32 = U8x32::splat(96);
        let lead4: U8x32 = U8x32::splat(112);
        let mut pairs: U8x32 = U8x32::splat(0);
        let mut conts: U8x32 = U8x32::splat(0);
        let mut p: u64 = from;
        // Stop once `p > to` so ASCII `bytes[to]` closes and checks any trailing multi-byte lead.
        // `to <= n - 32` keeps `p - 3..p + 32` in bounds and `p += 32` non-wrapping for any slice.
        // Stop once `p > to` so ASCII `bytes[to]` closes and checks any trailing multi-byte lead.
        // `to <= n - 32` keeps `p - 3..p + 32` in bounds and `p += 32` non-wrapping for any slice.
        while p <= to {
            let (pair, cont) = rt::kl_eval32(
                U8x32::load(bytes, p.wrapping_sub(3) as usize),
                U8x32::load(bytes, p.wrapping_sub(2) as usize),
                U8x32::load(bytes, p.wrapping_sub(1) as usize),
                U8x32::load(bytes, p as usize),
                prev_hi,
                prev_lo,
                cur_hi,
                nib,
                sh4,
                lead3,
                lead4,
            );
            pairs = pairs | pair;
            conts = conts | cont;
            p = p.wrapping_add(32);
        }
        if rt::kl_is_valid(pairs, conts) {
            return true;
        }
    }
    rt::bytes::is_valid_utf8(&bytes[from as usize..to as usize])
}

// std/bytes.blood
/// The two bytes `at..at + 2` as a two's-complement big-endian `i16`, trapping `bounds_check` past `bytes.len`.
#[inline(always)]
pub fn load_i16_be(bytes: &[u8], at: u64) -> i16 {
    load_u16_be(bytes, at) as i16
}

// std/bytes.blood
/// The two bytes `at..at + 2` as a two's-complement little-endian `i16`, trapping `bounds_check` past `bytes.len`.
#[inline(always)]
pub fn load_i16_le(bytes: &[u8], at: u64) -> i16 {
    load_u16_le(bytes, at) as i16
}

// std/bytes.blood
/// The three bytes `at..at + 3` as a sign-extended two's-complement big-endian `i32`. Reads
/// exactly three bytes, trapping `bounds_check` past `bytes.len`.
#[inline(always)]
pub fn load_i24_be(bytes: &[u8], at: u64) -> i32 {
    (rt::bytes::load_u24_be(bytes, at) << 8u32) as i32 >> 8i32
}

// std/bytes.blood
/// The three bytes `at..at + 3` as a sign-extended two's-complement little-endian `i32`. Reads
/// exactly three bytes, trapping `bounds_check` past `bytes.len`.
#[inline(always)]
pub fn load_i24_le(bytes: &[u8], at: u64) -> i32 {
    (rt::bytes::load_u24_le(bytes, at) << 8u32) as i32 >> 8i32
}

// std/bytes.blood
/// The four bytes `at..at + 4` as a two's-complement big-endian `i32`, trapping `bounds_check` past `bytes.len`.
#[inline(always)]
pub fn load_i32_be(bytes: &[u8], at: u64) -> i32 {
    load_u32_be(bytes, at) as i32
}

// std/bytes.blood
/// The four bytes `at..at + 4` as a two's-complement little-endian `i32`, trapping `bounds_check` past `bytes.len`.
#[inline(always)]
pub fn load_i32_le(bytes: &[u8], at: u64) -> i32 {
    load_u32_le(bytes, at) as i32
}

// std/bytes.blood
/// The eight bytes `at..at + 8` as a two's-complement big-endian `i64`, trapping `bounds_check` past `bytes.len`.
#[inline(always)]
pub fn load_i64_be(bytes: &[u8], at: u64) -> i64 {
    load_u64_be(bytes, at) as i64
}

// std/bytes.blood
/// The eight bytes `at..at + 8` as a two's-complement little-endian `i64`, trapping `bounds_check` past `bytes.len`.
#[inline(always)]
pub fn load_i64_le(bytes: &[u8], at: u64) -> i64 {
    load_u64_le(bytes, at) as i64
}

// std/bytes.blood
/// The three bytes `at..at + 3` as a zero-extended big-endian `u32`. Reads exactly three
/// bytes, trapping `bounds_check` past `bytes.len`.
#[inline(always)]
pub fn load_u24_be(bytes: &[u8], at: u64) -> u32 {
    let hi = load_u16_be(bytes, at) as u32;
    (hi << 8) | bytes[(at + 2) as usize] as u32
}

// std/bytes.blood
/// The three bytes `at..at + 3` as a zero-extended little-endian `u32`. Reads exactly three
/// bytes, trapping `bounds_check` past `bytes.len`.
#[inline(always)]
pub fn load_u24_le(bytes: &[u8], at: u64) -> u32 {
    let lo = load_u16_le(bytes, at) as u32;
    lo | ((bytes[(at + 2) as usize] as u32) << 16)
}

// std/bytes/ops.blood
/// Bit `i` set where `d[at + i]` is `c`, for the 64 bytes at `at` (two 32-byte SIMD loads).
#[inline]
pub fn mask64(d: &[u8], at: u64, c: u8) -> u64 {
    assert!(at <= d.len() as u64 && (d.len() as u64).wrapping_sub(at) >= 64);
    let w = &d[at as usize..at.wrapping_add(64) as usize];
    let w6_: &[_; 64] = rt::window(w, 0);
    let m0: u32 = U8x32::load(w6_, 0).eq(U8x32::splat(c)).bitmask();
    let m1: u32 = U8x32::load(w6_, 32).eq(U8x32::splat(c)).bitmask();
    m0 as u64 | ((m1 as u64) << 32u64)
}

// std/bytes/ops.blood
/// Bit `i` set where `d[at + i]` is `a` or `b`, for the 64 bytes at `at`.
#[inline]
pub fn mask64_2(d: &[u8], at: u64, a: u8, b: u8) -> u64 {
    assert!(at <= d.len() as u64 && (d.len() as u64).wrapping_sub(at) >= 64);
    let w = &d[at as usize..at.wrapping_add(64) as usize];
    let w7_: &[_; 64] = rt::window(w, 0);
    let v0: U8x32 = U8x32::load(w7_, 0);
    let v1: U8x32 = U8x32::load(w7_, 32);
    let m0: u32 = (v0.eq(U8x32::splat(a)) | v0.eq(U8x32::splat(b))).bitmask();
    let m1: u32 = (v1.eq(U8x32::splat(a)) | v1.eq(U8x32::splat(b))).bitmask();
    m0 as u64 | ((m1 as u64) << 32u64)
}

// std/bytes/ops.blood
/// Bit `i` set where `d[at + i]` is `a`, `b` or `c`, for the 64 bytes at `at`, each byte loaded
/// once via two 32-byte SIMD loads.
#[inline]
pub fn mask64_3(d: &[u8], at: u64, a: u8, b: u8, c: u8) -> u64 {
    assert!(at <= d.len() as u64 && (d.len() as u64).wrapping_sub(at) >= 64);
    let w = &d[at as usize..at.wrapping_add(64) as usize];
    let w8_: &[_; 64] = rt::window(w, 0);
    let v0: U8x32 = U8x32::load(w8_, 0);
    let v1: U8x32 = U8x32::load(w8_, 32);
    let m0: u32 =
        (v0.eq(U8x32::splat(a)) | v0.eq(U8x32::splat(b)) | v0.eq(U8x32::splat(c))).bitmask();
    let m1: u32 =
        (v1.eq(U8x32::splat(a)) | v1.eq(U8x32::splat(b)) | v1.eq(U8x32::splat(c))).bitmask();
    m0 as u64 | ((m1 as u64) << 32u64)
}

// std/bytes/ops.blood
/// Bit `i` set where `d[at + i]` is `a`, `b`, `c` or `e`, for the 64 bytes at `at`.
#[inline]
pub fn mask64_4(d: &[u8], at: u64, a: u8, b: u8, c: u8, e: u8) -> u64 {
    assert!(at <= d.len() as u64 && (d.len() as u64).wrapping_sub(at) >= 64);
    let w = &d[at as usize..at.wrapping_add(64) as usize];
    let w9_: &[_; 64] = rt::window(w, 0);
    let v0: U8x32 = U8x32::load(w9_, 0);
    let v1: U8x32 = U8x32::load(w9_, 32);
    let m0: u32 = (v0.eq(U8x32::splat(a))
        | v0.eq(U8x32::splat(b))
        | v0.eq(U8x32::splat(c))
        | v0.eq(U8x32::splat(e)))
    .bitmask();
    let m1: u32 = (v1.eq(U8x32::splat(a))
        | v1.eq(U8x32::splat(b))
        | v1.eq(U8x32::splat(c))
        | v1.eq(U8x32::splat(e)))
    .bitmask();
    m0 as u64 | ((m1 as u64) << 32u64)
}

// std/bytes.blood
/// The exclusive end of the next line, advancing `at` past its `\n`: the line stops before the
/// `\n` or the end of `src`, and one `\r` just before that is dropped (Go's `ScanLines` rule), so
/// a last line `"a\r"` reads as `a` like `"a\r\n"`. [[std.bytes.each_line]] calls it;
/// [[std.text.lines]] (`std/text/ops`) and [[std.text.lines_views]] (`std/text/split`) share this
/// rule while scanning LF/CR directly, and `std.io` line readers scan buffered chunks via
/// [[std.bytes.find_byte]]. Start at zero and read while `at < src.len`.
#[inline(always)]
pub fn next_line(src: &[u8], at: &mut u64) -> u64 {
    assert!(*at < src.len() as u64);
    let start: u64 = *at;
    let nl: u64 = rt::bytes::find_byte(src, start, src.len() as u64, 10);
    *at = if nl == src.len() as u64 { nl } else { nl + 1 };
    if nl > start && src[(nl - 1) as usize] == 13 {
        nl - 1
    } else {
        nl
    }
}

// std/bytes.blood
/// Reads an optional leading `+` or `-` followed by one or more ASCII digits from `at` in radix
/// 2..=36, leaving `at` on the first non-digit (or EOF). Values outside `i64.MIN..=i64.MAX`
/// (including `+9223372036854775808` and `9223372036854775808`) fail `Overflow` instead of
/// wrapping. On `Malformed` (empty, EOF, lone sign, or non-digit) or `Overflow`, `at` is
/// unchanged.
///
/// This is the prefix form, matching [[std.bytes.parse_u64]]. For a whole decimal `[u8]` slice
/// that rejects trailing bytes, use [[std.num.parse_i64_bytes]] (or [[std.text.parse_i64]] for
/// `str`).
pub fn parse_i64(
    src: &[u8],
    radix: u8,
    at: &mut u64,
) -> Result<i64, rt::OneOf2<Malformed, Overflow>> {
    assert!(*at <= src.len() as u64 && radix >= 2 && radix <= 36);
    let start: u64 = *at;
    if start == src.len() as u64 {
        return Err(rt::OneOf2::A(Malformed { at: start }));
    }
    let b0: u8 = src[start as usize];
    let neg: bool = b0 == b'-';
    let mut cur: u64 = if neg || b0 == b'+' { start + 1 } else { start };
    let mag: u64 = rt::bytes::parse_u64(src, radix, &mut cur)?;
    let value: i64 = rt::signed_i64_from_mag(mag, neg).map_err(rt::OneOf2::B)?;
    *at = cur;
    Ok(value)
}

// std/bytes.blood
/// Reads one or more ASCII digits from `at` in radix 2..=36, leaving the cursor at the
/// first non-digit (or EOF). On malformed input or overflow the cursor is unchanged.
///
/// This is the prefix form: it never requires the digits to be the whole slice, so
/// `parse_u64("80x", 10, mut at)` answers 80 and leaves `at` on the `x` for the caller to
/// refuse or read next. A whole string that must be a number takes [[std.text.parse_u64]]
/// (`"80x"` and `""` fail there).
///
/// At `radix == 10`: no number of 19 digits or fewer overflows a `u64` (its largest has 20), so
/// the first 19 digits take a loop with no overflow checks, as fast as a hand-written one under
/// `--release`; a longer run, and any other radix, goes on in `checked_digits`.
pub fn parse_u64(
    src: &[u8],
    radix: u8,
    at: &mut u64,
) -> Result<u64, rt::OneOf2<Malformed, Overflow>> {
    assert!(*at <= src.len() as u64 && radix >= 2 && radix <= 36);
    let start: u64 = *at;
    let mut value: u64 = 0;
    let mut end: u64 = start;
    if radix == 10 {
        let quick: u64 = if src.len() as u64 - start > 19 {
            start + 19
        } else {
            src.len() as u64
        };
        let run = &src[start as usize..quick as usize];
        for i in 0..run.len() as u64 {
            let d: u8 = run[i as usize].wrapping_sub(48);
            if d > 9 {
                break;
            }
            value = value.wrapping_mul(10).wrapping_add(d as u64);
            end = start + i + 1;
        }
    }
    if (end == start + 19 && end < src.len() as u64) || radix != 10 {
        let to: u64 = rt::digits_end(src, radix, end);
        value = rt::checked_digits(src, radix, end, to, value).map_err(rt::OneOf2::B)?;
        end = to;
    }
    if end == start {
        Err(rt::OneOf2::A(Malformed { at: start }))
    } else {
        *at = end;
        Ok(value)
    }
}

// std/bytes.blood
/// Writes `b` at `at` if it fits, and moves `at` past it either way, so a writer fills a slice it
/// sized by counting first: `at > out.len` afterwards means `out` needed `at` bytes.
pub fn put_byte(out: &mut [u8], at: &mut u64, b: u8) {
    if *at < out.len() as u64 {
        out[*at as usize] = b;
    }
    *at = *at + 1;
}

// std/bytes/ops.blood
/// Repeats a 16-byte lookup table twice for in-lane 32-byte [[std.simd.u8x32.swizzle]].
/// Safe to call inside `const` initializers so callers write each 16-byte nibble table once.
#[inline]
pub const fn repeat_lut16_to_32(t: [u8; 16]) -> [u8; 32] {
    [
        t[0], t[1], t[2], t[3], t[4], t[5], t[6], t[7], t[8], t[9], t[10], t[11], t[12], t[13],
        t[14], t[15], t[0], t[1], t[2], t[3], t[4], t[5], t[6], t[7], t[8], t[9], t[10], t[11],
        t[12], t[13], t[14], t[15],
    ]
}

// std/bytes/ops.blood
/// Repeats a 16-byte lookup table four times for in-lane 64-byte [[std.simd.u8x64.swizzle]].
/// Safe to call inside `const` initializers so callers write each 16-byte nibble table once.
#[inline]
pub fn repeat_lut16_to_64(t: [u8; 16]) -> [u8; 64] {
    [
        t[0], t[1], t[2], t[3], t[4], t[5], t[6], t[7], t[8], t[9], t[10], t[11], t[12], t[13],
        t[14], t[15], t[0], t[1], t[2], t[3], t[4], t[5], t[6], t[7], t[8], t[9], t[10], t[11],
        t[12], t[13], t[14], t[15], t[0], t[1], t[2], t[3], t[4], t[5], t[6], t[7], t[8], t[9],
        t[10], t[11], t[12], t[13], t[14], t[15], t[0], t[1], t[2], t[3], t[4], t[5], t[6], t[7],
        t[8], t[9], t[10], t[11], t[12], t[13], t[14], t[15],
    ]
}

// std/bytes.blood
/// Last starting offset of `needle` in `d`, or `None` on a miss; an empty `needle` returns
/// `Some(d.len())` (matching [[std.text.rfind]]). Slice `d[lo..hi]` to bound the search window and
/// add `lo` to a returned offset. Uses [[std.bytes.rfind_byte]] for the reverse SIMD scan.
pub fn rfind(d: &[u8], needle: &[u8]) -> Option<u64> {
    let m: u64 = needle.len() as u64;
    let n: u64 = d.len() as u64;
    if m == 0 {
        Some(n)
    } else if m > n {
        None
    } else if m == 1 {
        rt::bytes::rfind_byte(d, needle[0])
    } else {
        let first: u8 = needle[0];
        let tail_off: u64 = m - 1;
        let last_b: u8 = needle[tail_off as usize];
        let mut lim: u64 = n - m + 1;
        loop {
            let Some(at) = rt::bytes::rfind_byte(&d[..lim as usize], first) else {
                break None;
            };
            if d[(at + tail_off) as usize] == last_b
                && rt::bytes::eq(&d[at as usize..(at + m) as usize], needle)
            {
                break Some(at);
            }
            if at == 0 {
                break None;
            }
            lim = at;
        }
    }
}

// std/bytes.blood
/// Last offset of `c` in `d`, or `None` on a miss. Uses overlapping 8/16/32-byte probes for
/// `8..=64` bytes, probes the trailing 64 bytes for longer slices, then skips 256-byte OR-reduced
/// `u8x32` blocks before refining 64 and 32 bytes.
pub fn rfind_byte(d: &[u8], c: u8) -> Option<u64> {
    let n: u64 = d.len() as u64;
    if n < 32 {
        if n >= 16 {
            let v: U8x16 = U8x16::splat(c);
            let m1: u32 = U8x16::load(d, n.wrapping_sub(16) as usize).eq(v).bitmask();
            if m1 != 0 {
                return Some(
                    n.wrapping_add(15)
                        .wrapping_sub(m1.leading_zeros() as u32 as u64),
                );
            }
            let m0: u32 = U8x16::load(d, 0).eq(v).bitmask();
            return if m0 != 0 {
                Some(31u64.wrapping_sub(m0.leading_zeros() as u32 as u64))
            } else {
                None
            };
        }
        if n >= 8 {
            let m1: u64 = rt::eq_byte_mask_u64(load_u64_le(d, n.wrapping_sub(8)), c);
            if m1 != 0 {
                return Some(
                    n.wrapping_sub(1)
                        .wrapping_sub((m1.leading_zeros() as u64 >> 3u64)),
                );
            }
            let m0: u64 = rt::eq_byte_mask_u64(load_u64_le(d, 0), c);
            return if m0 != 0 {
                Some(7u64.wrapping_sub((m0.leading_zeros() as u64 >> 3u64)))
            } else {
                None
            };
        }
        return 'find_1: {
            for k in 0u64..n {
                let i: u64 = n.wrapping_sub(1).wrapping_sub(k);
                if d[i as usize] == c {
                    break 'find_1 Some(i);
                }
            }
            None
        };
    }
    let vc: U8x32 = U8x32::splat(c);
    if n < 64 {
        let m1: u32 = U8x32::load(d, n.wrapping_sub(32) as usize).eq(vc).bitmask();
        if m1 != 0 {
            return Some(
                n.wrapping_sub(1)
                    .wrapping_sub(m1.leading_zeros() as u32 as u64),
            );
        }
        let m0: u32 = U8x32::load(d, 0).eq(vc).bitmask();
        return if m0 != 0 {
            Some(31u64.wrapping_sub(m0.leading_zeros() as u32 as u64))
        } else {
            None
        };
    }
    let t0: u64 = U8x32::load(d, n.wrapping_sub(64) as usize).eq(vc).bitmask() as u64;
    let t1: u64 = U8x32::load(d, n.wrapping_sub(32) as usize).eq(vc).bitmask() as u64;
    let tail: u64 = t0 | (t1 << 32u64);
    if tail != 0 {
        return Some(n.wrapping_sub(1).wrapping_sub(tail.leading_zeros() as u64));
    }
    if n == 64 {
        return None;
    }
    let s = &d[..n.wrapping_sub(64) as usize];
    let mut cur: u64 = s.len() as u64;
    while cur >= 256 {
        let b: u64 = cur.wrapping_sub(256);
        let w10_: &[_; 256] = rt::window(s, b);
        let q0: M8x32 = U8x32::load(w10_, 0).eq(vc) | U8x32::load(w10_, 32).eq(vc);
        let q1: M8x32 = U8x32::load(w10_, 64).eq(vc) | U8x32::load(w10_, 96).eq(vc);
        let q2: M8x32 = U8x32::load(w10_, 128).eq(vc) | U8x32::load(w10_, 160).eq(vc);
        let q3: M8x32 = U8x32::load(w10_, 192).eq(vc) | U8x32::load(w10_, 224).eq(vc);
        if ((q0 | q1) | (q2 | q3)).any() {
            break;
        }
        cur = b;
    }
    while cur >= 64 {
        let b: u64 = cur.wrapping_sub(64);
        let w11_: &[_; 64] = rt::window(s, b);
        let m0: u64 = U8x32::load(w11_, 0).eq(vc).bitmask() as u64;
        let m1: u64 = U8x32::load(w11_, 32).eq(vc).bitmask() as u64;
        let hits: u64 = m0 | (m1 << 32u64);
        if hits != 0 {
            return Some(
                cur.wrapping_sub(1)
                    .wrapping_sub(hits.leading_zeros() as u64),
            );
        }
        cur = b;
    }
    if cur >= 32 {
        let m1: u32 = U8x32::load(s, cur.wrapping_sub(32) as usize)
            .eq(vc)
            .bitmask();
        if m1 != 0 {
            return Some(
                cur.wrapping_sub(1)
                    .wrapping_sub(m1.leading_zeros() as u32 as u64),
            );
        }
    }
    if cur > 0 {
        let m0: u32 = U8x32::load(d, 0).eq(vc).bitmask();
        if m0 != 0 {
            return Some(31u64.wrapping_sub(m0.leading_zeros() as u32 as u64));
        }
    }
    None
}

// std/bytes.blood
/// Writes `b` at byte `i` of `v`. Traps `bounds_check` at or past `v.len()`, matching
/// [[std.bytes.Bytes.set]] without colliding with [[std.Vec.set]].
#[inline]
pub fn set_byte(v: &mut Vec<u8>, i: u64, b: u8) {
    let cur: u64 = v.len() as u64;
    v[(if i < cur { i } else { cur }) as usize] = b;
}

// std/bytes.blood
/// Copies `bytes` into an owned `str` when every byte is ASCII, failing `Malformed { at }` at
/// the first byte `>= 128`. Short pure-ASCII inputs (`<= 64` bytes) return inline via
/// [[is_ascii_short]]; longer or non-ASCII inputs go through [[to_str_ascii_slow]].
#[inline]
pub fn to_str_ascii(bytes: &[u8]) -> Result<Str, Malformed> {
    if bytes.len() <= 64 && rt::is_ascii_short(bytes) {
        return Ok(Str::from(rt::raw_str_view(bytes)));
    }
    rt::to_str_ascii_slow(bytes)
}

// std/bytes.blood
/// Borrows `d` without ASCII whitespace at either end: space and bytes 9 through 13
/// (tab, LF, vertical tab, form feed, CR). Non-ASCII bytes are never trimmed.
pub fn trim_ascii(d: &[u8]) -> &[u8] {
    rt::bytes::trim_ascii_end(rt::bytes::trim_ascii_start(d))
}

// std/bytes.blood
/// Borrows `d` without trailing [[std.bytes.is_space]] bytes, including vertical tab.
pub fn trim_ascii_end(d: &[u8]) -> &[u8] {
    let mut end = d.len() as u64;
    while end > 0 && rt::bytes::is_space(d[(end - 1) as usize]) {
        end -= 1;
    }
    &d[..end as usize]
}

// std/bytes.blood
/// Borrows `d` without leading [[std.bytes.is_space]] bytes, including vertical tab.
pub fn trim_ascii_start(d: &[u8]) -> &[u8] {
    let mut start: u64 = 0;
    while start < d.len() as u64 && rt::bytes::is_space(d[start as usize]) {
        start += 1;
    }
    &d[start as usize..d.len()]
}

// std/bytes.blood
/// Rewinds `at` past any trailing incomplete UTF-8 lead (`<= 3` bytes) in `bytes[0..at]`.
/// Checks lead-byte thresholds only, even for malformed input. Use [[std.bytes.utf8_safe_prefix_len]]
/// to retain only prefixes that could still form a valid scalar.
#[inline]
pub fn utf8_rewind_incomplete(bytes: &[u8], at: u64) -> u64 {
    assert!(at <= bytes.len() as u64);
    if at >= 1 && bytes[(at - 1) as usize] >= 192 {
        at - 1
    } else if at >= 2 && bytes[(at - 2) as usize] >= 224 {
        at - 2
    } else if at >= 3 && bytes[(at - 3) as usize] >= 240 {
        at - 3
    } else {
        at
    }
}

// std/bytes.blood
/// Longest prefix length at or before `min(at, bytes.len)` that does not end with a valid proper
/// prefix (1 to 3 bytes) of an RFC 3629 multi-byte UTF-8 scalar, reusing [[utf8_second_bounds]].
/// Returns `min(at, bytes.len)` immediately on trailing ASCII, complete sequences, and bytes that
/// cannot begin a valid scalar (invalid leads `0xC0..=0xC1`/`0xF5..=0xFF`, lone continuations,
/// overlongs, UTF-16 surrogates, and `> U+10FFFF` prefixes), so streaming decoders never stall.
#[inline]
pub fn utf8_safe_prefix_len(bytes: &[u8], at: u64) -> u64 {
    let lim: u64 = if at < bytes.len() as u64 {
        at
    } else {
        bytes.len() as u64
    };
    if lim == 0 {
        return 0;
    }
    let b1: u8 = bytes[lim.wrapping_sub(1) as usize];
    if b1 < 128 {
        return lim;
    }
    if b1 >= 194 && b1 <= 244 {
        return lim.wrapping_sub(1);
    }
    if (b1 & 192) != 128 || lim < 2 {
        return lim;
    }
    let b2: u8 = bytes[lim.wrapping_sub(2) as usize];
    if (b2 & 192) != 128 {
        if b2 >= 224 && b2 <= 244 {
            let (lo, hi): (u8, u8) = rt::utf8_second_bounds(b2);
            if b1 >= lo && b1 <= hi {
                return lim.wrapping_sub(2);
            }
        }
        return lim;
    }
    if lim < 3 {
        return lim;
    }
    let b3: u8 = bytes[lim.wrapping_sub(3) as usize];
    if b3 >= 240 && b3 <= 244 {
        let (lo, hi): (u8, u8) = rt::utf8_second_bounds(b3);
        if b2 >= lo && b2 <= hi {
            return lim.wrapping_sub(3);
        }
    }
    lim
}

// std/bytes.blood
/// Validates one UTF-8 scalar starting at `bytes[i]` (`i` in bounds) and returns its byte width
/// (`1..=4`), refusing a surrogate, an overlong form, a value past U+10FFFF and a cut-off
/// sequence. The one UTF-8 validator every decoder shares: `std.bytes.validate_utf8`,
/// `std.bytes.to_str`, `std.text.from_utf8_lossy`, and byte-at-a-time callers.
pub fn utf8_step(bytes: &[u8], i: u64) -> Result<u64, Malformed> {
    utf8_step_here(bytes, i)
}

/// `utf8_step` in place of the call.
#[inline(always)]
pub fn utf8_step_here(bytes: &[u8], i: u64) -> Result<u64, Malformed> {
    let b: u8 = bytes[i as usize];
    if b < 128 {
        return Ok(1);
    }
    rt::utf8_step_non_ascii(bytes, i, b)
}

// std/bytes.blood
/// Validates that `bytes` is well-formed UTF-8 without allocating or copying, failing with
/// `Malformed { at }` at the first invalid byte (matching `std.bytes.utf8_step`).
///
/// Short pure-ASCII inputs (`<= 64` bytes) return inline via [[is_ascii_short]]. Longer or
/// non-ASCII inputs delegate to [[validate_utf8_slow]], which skips pure-ASCII prefixes via
/// [[skip_ascii_ge64]] and checks multi-byte runs with the Keiser-Lemire lookup algorithm.
#[inline]
pub fn validate_utf8(bytes: &[u8]) -> Result<(), Malformed> {
    if bytes.len() <= 64 && rt::is_ascii_short(bytes) {
        return Ok(());
    }
    rt::validate_utf8_slow(bytes)
}

// std/bytes_tests.blood
#[cfg(test)]
/// Internal splice reaching `priv fn spare_write_exact_uninit`.
#[cfg(test)]
pub(crate) fn fill_exact_for_tests(w: &mut SpareWriter, count: u64, byte: u8) {
    rt::spare_write_exact_uninit(w, count, |dst| {
        let mut i: u64 = 0;
        while i < dst.len() as u64 {
            dst[i as usize] = byte;
            i = i.wrapping_add(1);
        }
    });
}
