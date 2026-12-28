//! `apps/bwc/count/words.blood`.
use crate::*;

/// Combines two 32-lane SIMD predicate masks into one 64-bit mask (`lo` in bits `0..32`, `hi` in `32..64`).
#[inline(always)]
pub(crate) fn mask64_of(lo: M8x32, hi: M8x32) -> u64 {
    lo.bitmask() as u64 | ((hi.bitmask() as u64) << 32u64)
}

/// Maximum bytes validated and accumulated per `u8` lane flush (`255 * 64 = 16320`, `255 <= 255`
/// in each of the two independent 32-lane accumulators `cnt0` and `cnt1`).
pub(crate) const UTF8_SPAN_MAX: u64 = 16320;

/// Keiser-Lemire UTF-8 lookup tables (each 16-byte table duplicated across both 128-bit lanes of
/// `u8x32` for `swizzle`). `byte_2_high` bit 0 (`TOO_SHORT = 0x01`) is set exclusively on
/// non-continuation bytes (`0x00..=0x7F`, `0xC0..=0xFF`), so `b2h & 1` counts scalar starts in
/// parallel with validation at zero extra table lookup. Runs 2x32-byte interleaved iterations with
/// independent error and count accumulators (`err0`/`err1`, `cnt0`/`cnt1`) plus a 32-byte tail.
/// Returns the non-continuation (scalar-start) byte count on success, or `std.u64.MAX` if any byte
/// in `d[at..at + step]` (including a sequence started in `d[at - 3..at]`) violates RFC 3629.
#[inline]
pub(crate) fn validate_count_utf8_span(d: &[u8], at: u64, step: u64) -> u64 {
    assert!(
        at >= 3
            && step <= UTF8_SPAN_MAX
            && at <= d.len() as u64
            && step <= (d.len() as u64).wrapping_sub(at)
    );
    let t_b1h: U8x32 = U8x32::from_array([
        0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x80, 0x80, 0x80, 0x80, 0x21, 0x01, 0x15,
        0x49, 0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x80, 0x80, 0x80, 0x80, 0x21, 0x01,
        0x15, 0x49,
    ]);
    let t_b1l: U8x32 = U8x32::from_array([
        0xe7, 0xa3, 0x83, 0x83, 0x8b, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xdb, 0xcb,
        0xcb, 0xe7, 0xa3, 0x83, 0x83, 0x8b, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xdb,
        0xcb, 0xcb,
    ]);
    let t_b2h: U8x32 = U8x32::from_array([
        0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0xe6, 0xae, 0xba, 0xba, 0x01, 0x01, 0x01,
        0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0xe6, 0xae, 0xba, 0xba, 0x01, 0x01,
        0x01, 0x01,
    ]);
    let v_0f: U8x32 = U8x32::splat(0x0f);
    let v_df: U8x32 = U8x32::splat(0xdf);
    let v_ef: U8x32 = U8x32::splat(0xef);
    let v_80: U8x32 = U8x32::splat(0x80);
    let v_one: U8x32 = U8x32::splat(1);
    let v_zero: U8x32 = U8x32::splat(0);
    let mut err0: U8x32 = v_zero;
    let mut err1: U8x32 = v_zero;
    let mut cnt0: U8x32 = v_zero;
    let mut cnt1: U8x32 = v_zero;
    let p3s = &d[at.wrapping_sub(3) as usize..at.wrapping_sub(3).wrapping_add(step) as usize];
    let p2s = &d[at.wrapping_sub(2) as usize..at.wrapping_sub(2).wrapping_add(step) as usize];
    let p1s = &d[at.wrapping_sub(1) as usize..at.wrapping_sub(1).wrapping_add(step) as usize];
    let cs = &d[at as usize..at.wrapping_add(step) as usize];
    if p3s.len() as u64 == step
        && p2s.len() as u64 == step
        && p1s.len() as u64 == step
        && cs.len() as u64 == step
        && step >= 32
    {
        let mut off: u64 = 0;
        if step >= 64 {
            let lim64: u64 = step.wrapping_sub(64);
            while off <= lim64 {
                let c0: U8x32 = U8x32::load(cs, off as usize);
                let p10: U8x32 = U8x32::load(p1s, off as usize);
                let p20: U8x32 = U8x32::load(p2s, off as usize);
                let p30: U8x32 = U8x32::load(p3s, off as usize);
                let off1: u64 = off.wrapping_add(32);
                let c1: U8x32 = U8x32::load(cs, off1 as usize);
                let p11: U8x32 = U8x32::load(p1s, off1 as usize);
                let p21: U8x32 = U8x32::load(p2s, off1 as usize);
                let p31: U8x32 = U8x32::load(p3s, off1 as usize);
                let b2h0: U8x32 = t_b2h.swizzle(c0.shr::<4>());
                let sc0: U8x32 = t_b1h.swizzle(p10.shr::<4>()) & t_b1l.swizzle(p10 & v_0f) & b2h0;
                let is340: U8x32 = p20.sat_sub(v_df) | p30.sat_sub(v_ef);
                err0 = err0 | (sc0 ^ (!is340.eq(v_zero)).select(v_80, v_zero));
                cnt0 = cnt0 + (b2h0 & v_one);
                let b2h1: U8x32 = t_b2h.swizzle(c1.shr::<4>());
                let sc1: U8x32 = t_b1h.swizzle(p11.shr::<4>()) & t_b1l.swizzle(p11 & v_0f) & b2h1;
                let is341: U8x32 = p21.sat_sub(v_df) | p31.sat_sub(v_ef);
                err1 = err1 | (sc1 ^ (!is341.eq(v_zero)).select(v_80, v_zero));
                cnt1 = cnt1 + (b2h1 & v_one);
                off = off.wrapping_add(64);
            }
        }
        if step.wrapping_sub(off) >= 32 {
            let c: U8x32 = U8x32::load(cs, off as usize);
            let p1: U8x32 = U8x32::load(p1s, off as usize);
            let p2: U8x32 = U8x32::load(p2s, off as usize);
            let p3: U8x32 = U8x32::load(p3s, off as usize);
            let b2h: U8x32 = t_b2h.swizzle(c.shr::<4>());
            let sc: U8x32 = t_b1h.swizzle(p1.shr::<4>()) & t_b1l.swizzle(p1 & v_0f) & b2h;
            let is34: U8x32 = p2.sat_sub(v_df) | p3.sat_sub(v_ef);
            err0 = err0 | (sc ^ (!is34.eq(v_zero)).select(v_80, v_zero));
            cnt0 = cnt0 + (b2h & v_one);
        }
    }
    if (!(err0 | err1).eq(v_zero)).any() {
        return u64::MAX;
    }
    sum_u8x32_lanes(cnt0).wrapping_add(sum_u8x32_lanes(cnt1))
}

/// Maximum bytes accumulated per `u8` lane flush in `count_utf8_chars_simd` (`127 * 64 = 8128`;
/// each 64-byte iteration adds at most 2 to each lane of `inv`, so `254 <= 255`).
pub(crate) const UTF8_COUNT_CHUNK: u64 = 8128;

/// Nibble-lookup tables classifying `(b0, b1)` into disjoint valid-UTF-8-start class bits:
/// - `0x01`: ASCII `0x00..=0x7F` (any `b1`)
/// - `0x20`: 2-byte `0xC2..=0xCF` (`b1 in 0x80..=0xBF`)
/// - `0x40`: 2-byte `0xD0..=0xDF` (`b1 in 0x80..=0xBF`)
/// - `0x02`: 3-byte `0xE0..=0xEC, 0xEE..=0xEF` (`b1 in 0xA0..=0xBF`, needs `cont(b2)`)
/// - `0x04`: 3-byte `0xE1..=0xEF` (`b1 in 0x80..=0x9F`, needs `cont(b2)`)
/// - `0x08`: 4-byte `0xF0..=0xF7` Linux / `0xF0..=0xF3` RFC (`b1 in 0x90..=0xBF`, needs `cont(b2..=b3)`)
/// - `0x10`: 4-byte `0xF1..=0xF7` Linux / `0xF1..=0xF4` RFC (`b1 in 0x80..=0x8F`, needs `cont(b2..=b3)`)
/// - `0x80`: 5/6-byte candidate `0xF8..=0xFD` (Linux only, `b1 in 0x80..=0xBF`, needs `cont(b2..=b3)` plus fixup)
pub(crate) const UTF8_START_H0: [u8; 32] = rt::bytes::repeat_lut16_to_32([
    0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x20, 0x40, 0x06, 0x98,
]);

pub(crate) const UTF8_START_L0_LINUX: [u8; 32] = rt::bytes::repeat_lut16_to_32([
    0x4b, 0x5f, 0x7f, 0x7f, 0x7f, 0x7f, 0x7f, 0x7f, 0xe7, 0xe7, 0xe7, 0xe7, 0xe7, 0xe5, 0x67, 0x67,
]);

pub(crate) const UTF8_START_L0_RFC: [u8; 32] = rt::bytes::repeat_lut16_to_32([
    0x4b, 0x5f, 0x7f, 0x7f, 0x77, 0x67, 0x67, 0x67, 0x67, 0x67, 0x67, 0x67, 0x67, 0x65, 0x67, 0x67,
]);

pub(crate) const UTF8_START_H1: [u8; 32] = rt::bytes::repeat_lut16_to_32([
    0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0xf5, 0xed, 0xeb, 0xeb, 0x01, 0x01, 0x01, 0x01,
]);

/// Branchless paired-`u8x32` character counter for arbitrary valid or invalid/binary UTF-8 spans
/// (including Linux glibc 5/6-byte minimally encoded sequences). Requires `c.need == 0` on entry;
/// counts exact complete valid starts directly in byte-lane accumulators without `vpmovmskb`
/// bitmask extraction or stack spills, flushed every `UTF8_COUNT_CHUNK` (8,128) bytes. Because
/// valid UTF-8 starts and continuation bytes (`0x80..=0xBF`) are disjoint and an aborted lead
/// never swallows the following valid start, this matches `step()` identically across both valid
/// and malformed inputs. Returns `(new_at, added_chars)` leaving `c.need == 0` after consuming up
/// to 5 trailing continuation bytes of a final counted multi-byte sequence.
pub(crate) fn count_utf8_chars_simd(d: &[u8], start: u64, stop: u64) -> (u64, u64) {
    let n: u64 = d.len() as u64;
    if start >= n || stop <= start || n.wrapping_sub(start) < 72 {
        return (start, 0);
    }
    let max_end: u64 = n.wrapping_sub(8);
    let req_end: u64 = if stop < max_end { stop } else { max_end };
    if req_end < start || req_end.wrapping_sub(start) < 64 {
        return (start, 0);
    }
    let total_span: u64 = req_end.wrapping_sub(start) & !63;
    let is_linux: bool = cfg!(target_os = "linux");
    let t_h0: U8x32 = U8x32::from_array(UTF8_START_H0);
    let t_l0: U8x32 = U8x32::from_array(if is_linux {
        UTF8_START_L0_LINUX
    } else {
        UTF8_START_L0_RFC
    });
    let t_h1: U8x32 = U8x32::from_array(UTF8_START_H1);
    let v_0f: U8x32 = U8x32::splat(0x0f);
    let v_80: U8x32 = U8x32::splat(0x80);
    let v_40: U8x32 = U8x32::splat(0x40);
    let v_ff: U8x32 = U8x32::splat(0xff);
    let v_61: U8x32 = U8x32::splat(0x61);
    let v_67: U8x32 = U8x32::splat(0x67);
    let v_zero: U8x32 = U8x32::splat(0);
    let v_one: U8x32 = U8x32::splat(1);
    let mut chars: u64 = 0;
    let mut cur: u64 = start;
    let span_end: u64 = start.wrapping_add(total_span);
    while cur < span_end {
        let rem: u64 = span_end.wrapping_sub(cur);
        let chunk: u64 = if rem > UTF8_COUNT_CHUNK {
            UTF8_COUNT_CHUNK
        } else {
            rem
        };
        let s0 = &d[cur as usize..cur.wrapping_add(chunk) as usize];
        let s1 = &d[cur.wrapping_add(1) as usize..cur.wrapping_add(chunk).wrapping_add(1) as usize];
        let s2 = &d[cur.wrapping_add(2) as usize..cur.wrapping_add(chunk).wrapping_add(2) as usize];
        let s3 = &d[cur.wrapping_add(3) as usize..cur.wrapping_add(chunk).wrapping_add(3) as usize];
        let sf = &d[cur as usize..cur.wrapping_add(chunk).wrapping_add(6) as usize];
        let mut inv0: U8x32 = v_zero;
        let mut inv1: U8x32 = v_zero;
        let mut ext_bad: u64 = 0;
        if s0.len() as u64 == chunk
            && s1.len() as u64 == chunk
            && s2.len() as u64 == chunk
            && s3.len() as u64 == chunk
            && sf.len() as u64 == chunk.wrapping_add(6)
            && chunk >= 64
        {
            let lim: u64 = chunk.wrapping_sub(64);
            let mut off: u64 = 0;
            while off <= lim {
                let a0: U8x32 = U8x32::load(s0, off as usize);
                let a1: U8x32 = U8x32::load(s1, off as usize);
                let a2: U8x32 = U8x32::load(s2, off as usize);
                let a3: U8x32 = U8x32::load(s3, off as usize);
                let off1: u64 = off.wrapping_add(32);
                let b0: U8x32 = U8x32::load(s0, off1 as usize);
                let b1: U8x32 = U8x32::load(s1, off1 as usize);
                let b2: U8x32 = U8x32::load(s2, off1 as usize);
                let b3: U8x32 = U8x32::load(s3, off1 as usize);
                let ok0: U8x32 = t_h0.swizzle(a0.shr::<4>())
                    & t_l0.swizzle(a0 & v_0f)
                    & t_h1.swizzle(a1.shr::<4>())
                    & (a2 - v_80).lt(v_40).select(v_ff, v_61)
                    & (a3 - v_80).lt(v_40).select(v_ff, v_67);
                inv0 = inv0 + ok0.eq(v_zero).select(v_one, v_zero);
                let ok1: U8x32 = t_h0.swizzle(b0.shr::<4>())
                    & t_l0.swizzle(b0 & v_0f)
                    & t_h1.swizzle(b1.shr::<4>())
                    & (b2 - v_80).lt(v_40).select(v_ff, v_61)
                    & (b3 - v_80).lt(v_40).select(v_ff, v_67);
                inv1 = inv1 + ok1.eq(v_zero).select(v_one, v_zero);
                if is_linux && (ok0 | ok1).ge(v_80).any() {
                    let mut rest: u64 = mask64_of(ok0.ge(v_80), ok1.ge(v_80));
                    while rest != 0 {
                        let p: u64 = rest.trailing_zeros() as u64;
                        rest = rest & rest.wrapping_sub(1);
                        let idx: u64 = off.wrapping_add(p);
                        let lb: u8 = sf[idx as usize];
                        let c1: u8 = sf[idx.wrapping_add(1) as usize];
                        let c4: u8 = sf[idx.wrapping_add(4) as usize];
                        let ok_ext: bool = if (c4 & 192) != 128 {
                            false
                        } else if lb < 0xfc {
                            lb != 0xf8 || c1 >= 0x88
                        } else {
                            (sf[idx.wrapping_add(5) as usize] & 192) == 128
                                && (lb != 0xfc || c1 >= 0x84)
                        };
                        if !ok_ext {
                            ext_bad = ext_bad.wrapping_add(1);
                        }
                    }
                }
                off = off.wrapping_add(64);
            }
        }
        chars = chars.wrapping_add(
            chunk
                .wrapping_sub(sum_u8x32_lanes(inv0))
                .wrapping_sub(sum_u8x32_lanes(inv1))
                .wrapping_sub(ext_bad),
        );
        cur = cur.wrapping_add(chunk);
    }
    let mut out_at: u64 = cur;
    let skip_lim: u64 = if n.wrapping_sub(out_at) > 5 {
        out_at.wrapping_add(5)
    } else {
        n
    };
    while out_at < skip_lim && (d[out_at as usize] & 192) == 128 {
        out_at = out_at.wrapping_add(1);
    }
    (out_at, chars)
}

/// Fast path for `-m` (and `-lm`/`-cm`/`-lcm`): pure-ASCII chunks and spans skip ahead with
/// `std.bytes.is_ascii` / `find_non_ascii`, while any non-ASCII span (valid, mixed, or invalid)
/// runs directly through `count_utf8_chars_simd` with adaptive span growth (`256 -> 65536` bytes,
/// resetting after each ASCII skip) so sparse non-ASCII text jumps back to `find_non_ascii`
/// quickly and dense valid/invalid UTF-8 runs at full SIMD speed with zero re-validation.
pub(crate) fn scan_chars_only(c: &mut Counts, d: &[u8], w: Wants) {
    if w.lines {
        c.lines = sat_add(c.lines, count_newlines(d));
    }
    let n: u64 = d.len() as u64;
    let mut at: u64 = 0;
    let mut chars: u64 = 0;
    if c.need == 0 {
        let first: u64 = rt::bytes::find_non_ascii(d, 0, n);
        if first == n {
            c.chars = sat_add(c.chars, n);
            return;
        }
        at = first;
        chars = first;
    }
    while at < n && c.need > 0 {
        let b: u8 = d[at as usize];
        if (b & 192) == 128 && b >= c.lo && b <= c.hi {
            c.need = c.need.wrapping_sub(1);
            c.lo = 128;
            c.hi = 191;
            if c.need == 0 {
                c.cp = 0;
                chars = chars.wrapping_add(1);
            }
            at = at.wrapping_add(1);
        } else {
            c.need = 0;
            c.cp = 0;
            c.lo = 128;
            c.hi = 191;
            break;
        }
    }
    let mut span_cap: u64 = 256;
    while n.wrapping_sub(at) >= 72 {
        let w0_: &[_; 64] = rt::window(d, at);
        let p0: U8x32 = U8x32::load(w0_, 0);
        let p1: U8x32 = U8x32::load(w0_, 32);
        if !(p0 | p1).ge(U8x32::splat(128u8)).any() {
            let next_hi: u64 = rt::bytes::find_non_ascii(d, at.wrapping_add(64), n);
            chars = chars.wrapping_add(next_hi.wrapping_sub(at));
            at = next_hi;
            span_cap = 256;
            continue;
        }
        let max_end: u64 = n.wrapping_sub(8);
        let stop: u64 = if max_end.wrapping_sub(at) > span_cap {
            at.wrapping_add(span_cap)
        } else {
            max_end
        };
        let (next_at, added): (u64, u64) = count_utf8_chars_simd(d, at, stop);
        chars = chars.wrapping_add(added);
        at = next_at;
        if span_cap < 65536 {
            let grown: u64 = span_cap << 2u64;
            span_cap = if grown > 65536 { 65536 } else { grown };
        }
    }
    c.chars = sat_add(c.chars, chars);
    let nw: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: true,
        max_line: false,
    };
    while at < n {
        step(c, d[at as usize], nw);
        at = at.wrapping_add(1);
    }
}

/// Horizontal sum of 32 unsigned byte lanes (max `32 * 255 = 8160`).
#[inline(always)]
pub(crate) fn sum_u8x32_lanes(v: U8x32) -> u64 {
    let a: [u8; 32] = v.to_array();
    let sum: I16x16 =
        I16x16::widen(U8x16::load(&a[..32], 0)) + I16x16::widen(U8x16::load(&a[..32], 16));
    rt::sum_i16(sum) as u64
}

/// ASCII white-space low-nibble lookup (`swizzle(lut, v & 0x0F) == v` iff `v in {9..=13, 32}`).
#[inline(always)]
pub(crate) fn ascii_ws_lut() -> U8x32 {
    U8x32::from_array([
        0x20, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x00,
        0x00, 0x20, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
        0x00, 0x00,
    ])
}

/// Counts word starts (0-to-1 transitions) across the low `len` bits of word-byte mask `wm`
/// (`len <= 64`, ignoring bits at or above `len`), given the prior byte's word bit `prev_word`
/// (`0` or `1`). Returns `(starts, next_prev_word)`; an empty span (`len == 0`) returns
/// `(0, prev_word & 1)`.
#[inline(always)]
pub(crate) fn count_word_starts(wm: u64, len: u64, prev_word: u64) -> (u64, u64) {
    let prev: u64 = prev_word & 1;
    if len == 0 {
        return (0, prev);
    }
    let n: u64 = if len > 64 { 64 } else { len };
    let valid: u64 = wm & u64::MAX.wrapping_shr(64u64.wrapping_sub(n) as u32);
    let starts: u64 = (valid & !((valid << 1u64) | prev)).count_ones() as u64;
    (starts, valid.wrapping_shr(n.wrapping_sub(1) as u32) & 1)
}

/// Single-byte locale 64-byte paired-`u8x32` word (and optional newline) counter.
pub(crate) fn scan_words_single(c: &mut Counts, d: &[u8], want_lines: bool) {
    let n: u64 = d.len() as u64;
    let nw: Wants = Wants {
        lines: false,
        words: true,
        bytes: false,
        chars: false,
        max_line: false,
    };
    let mut at: u64 = 0;
    let mut words: u64 = 0;
    let mut lines: u64 = 0;
    let mut prev_word: u64 = if c.in_word { 1 } else { 0 };
    let ws_lut: U8x32 = ascii_ws_lut();
    let v_0f: U8x32 = U8x32::splat(0x0f);
    let v_a0: U8x32 = U8x32::splat(160);
    let s = &d[..n as usize];
    if s.len() as u64 == n && n >= 64 {
        let lim: u64 = n.wrapping_sub(64);
        if want_lines {
            let v_nl: U8x32 = U8x32::splat(10);
            let v_zero: U8x32 = U8x32::splat(0);
            let mut nl_acc: U8x32 = v_zero;
            let mut nl_iters: u64 = 0;
            while at <= lim {
                let w1_: &[_; 64] = rt::window(s, at);
                let v0: U8x32 = U8x32::load(w1_, 0);
                let v1: U8x32 = U8x32::load(w1_, 32);
                nl_acc = nl_acc + v0.eq(v_nl).select_u8(1, 0) + v1.eq(v_nl).select_u8(1, 0);
                let white: u64 = mask64_of(
                    ws_lut.swizzle(v0 & v_0f).eq(v0) | v0.eq(v_a0),
                    ws_lut.swizzle(v1 & v_0f).eq(v1) | v1.eq(v_a0),
                );
                let wm: u64 = !white;
                let (dw, next_word): (u64, u64) = count_word_starts(wm, 64, prev_word);
                words = words.wrapping_add(dw);
                prev_word = next_word;
                at = at.wrapping_add(64);
                nl_iters = nl_iters.wrapping_add(1);
                if nl_iters == 127 {
                    lines = lines.wrapping_add(sum_u8x32_lanes(nl_acc));
                    nl_acc = v_zero;
                    nl_iters = 0;
                }
            }
            lines = lines.wrapping_add(sum_u8x32_lanes(nl_acc));
        } else {
            while at <= lim {
                let w2_: &[_; 64] = rt::window(s, at);
                let v0: U8x32 = U8x32::load(w2_, 0);
                let v1: U8x32 = U8x32::load(w2_, 32);
                let white: u64 = mask64_of(
                    ws_lut.swizzle(v0 & v_0f).eq(v0) | v0.eq(v_a0),
                    ws_lut.swizzle(v1 & v_0f).eq(v1) | v1.eq(v_a0),
                );
                let wm: u64 = !white;
                let (dw, next_word): (u64, u64) = count_word_starts(wm, 64, prev_word);
                words = words.wrapping_add(dw);
                prev_word = next_word;
                at = at.wrapping_add(64);
            }
        }
    }
    if want_lines {
        c.lines = sat_add(c.lines, lines);
    }
    c.words = sat_add(c.words, words);
    c.in_word = prev_word != 0;
    while at < n {
        let b: u8 = d[at as usize];
        if want_lines && b == 10 {
            c.lines = sat_add(c.lines, 1);
        }
        step(c, b, nw);
        at = at.wrapping_add(1);
    }
}

/// Returns true iff any byte in `(v0, v1)` is in `{0xC2, 0xE1, 0xE2, 0xE3}`, the only four
/// lead bytes that can begin any of the 19 non-ASCII Unicode white-space sequences.
#[inline(always)]
pub(crate) fn has_ws_lead_64(v0: U8x32, v1: U8x32) -> bool {
    let v_df: U8x32 = U8x32::splat(0xdf);
    let v_c2: U8x32 = U8x32::splat(0xc2);
    let v_fd: U8x32 = U8x32::splat(0xfd);
    let v_e1: U8x32 = U8x32::splat(0xe1);
    ((v0 & v_df).eq(v_c2) | (v0 & v_fd).eq(v_e1) | (v1 & v_df).eq(v_c2) | (v1 & v_fd).eq(v_e1))
        .any()
}

/// UTF-8 64-byte paired-`u8x32` word (and optional newline) counter without `-m`.
/// Every byte except ASCII white space and the 19 Unicode white-space sequences (all beginning with
/// `0xC2`, `0xE1`, `0xE2`, or `0xE3`, each a self-synchronizing UTF-8 lead that cannot be swallowed
/// by a prior sequence) is a word byte — including all invalid UTF-8 sequences — so UTF-8
/// validation and scalar fallback are unnecessary. The loop stops at least 6 bytes before `d.len()`
/// so `step` drains any trailing multi-byte sequence (including 6-byte glibc sequences on Linux)
/// into `c` identically across chunk boundaries.
pub(crate) fn scan_words_utf8(c: &mut Counts, d: &[u8], want_lines: bool) {
    let n: u64 = d.len() as u64;
    let nw: Wants = Wants {
        lines: false,
        words: true,
        bytes: false,
        chars: false,
        max_line: false,
    };
    let mut at: u64 = 0;
    let mut lines: u64 = 0;
    while at < n && c.need > 0 {
        let b: u8 = d[at as usize];
        if want_lines && b == 10 {
            lines = lines.wrapping_add(1);
        }
        step(c, b, nw);
        at = at.wrapping_add(1);
    }
    let mut words: u64 = 0;
    let mut prev_word: u64 = if c.in_word { 1 } else { 0 };
    let limit: u64 = if n > 6 { n.wrapping_sub(6) } else { 0 };
    let ws_lut: U8x32 = ascii_ws_lut();
    let v_0f: U8x32 = U8x32::splat(0x0f);
    let v_80: U8x32 = U8x32::splat(0x80);
    let s = &d[..limit as usize];
    if s.len() as u64 == limit && limit >= 64 && at <= limit.wrapping_sub(64) {
        let lim: u64 = limit.wrapping_sub(64);
        let mut off: u64 = at;
        if want_lines {
            let v_nl: U8x32 = U8x32::splat(10);
            let v_zero: U8x32 = U8x32::splat(0);
            let mut nl_acc: U8x32 = v_zero;
            let mut nl_iters: u64 = 0;
            while off <= lim {
                let w3_: &[_; 64] = rt::window(s, off);
                let v0: U8x32 = U8x32::load(w3_, 0);
                let v1: U8x32 = U8x32::load(w3_, 32);
                if (v0 | v1).ge(v_80).any() && has_ws_lead_64(v0, v1) {
                    if nl_iters != 0 {
                        lines = lines.wrapping_add(sum_u8x32_lanes(nl_acc));
                    }
                    let mut lw: u64 = words;
                    let mut ll: u64 = lines;
                    let mut lp: u64 = prev_word;
                    off = scan_words_utf8_wide_cold(d, off, limit, true, &mut lw, &mut ll, &mut lp);
                    words = lw;
                    lines = ll;
                    prev_word = lp & 1;
                    nl_acc = v_zero;
                    nl_iters = 0;
                    continue;
                }
                nl_acc = nl_acc + v0.eq(v_nl).select_u8(1, 0) + v1.eq(v_nl).select_u8(1, 0);
                let white: u64 = mask64_of(
                    ws_lut.swizzle(v0 & v_0f).eq(v0),
                    ws_lut.swizzle(v1 & v_0f).eq(v1),
                );
                let (dw, next_word): (u64, u64) = count_word_starts(!white, 64, prev_word);
                words = words.wrapping_add(dw);
                prev_word = next_word;
                off = off.wrapping_add(64);
                nl_iters = nl_iters.wrapping_add(1);
                if nl_iters == 127 {
                    lines = lines.wrapping_add(sum_u8x32_lanes(nl_acc));
                    nl_acc = v_zero;
                    nl_iters = 0;
                }
            }
            if nl_iters != 0 {
                lines = lines.wrapping_add(sum_u8x32_lanes(nl_acc));
            }
        } else {
            while off <= lim {
                let w4_: &[_; 64] = rt::window(s, off);
                let v0: U8x32 = U8x32::load(w4_, 0);
                let v1: U8x32 = U8x32::load(w4_, 32);
                let white: u64 = mask64_of(
                    ws_lut.swizzle(v0 & v_0f).eq(v0),
                    ws_lut.swizzle(v1 & v_0f).eq(v1),
                );
                if (v0 | v1).ge(v_80).any() && has_ws_lead_64(v0, v1) {
                    let mut lw: u64 = words;
                    let mut ll: u64 = 0;
                    let mut lp: u64 = prev_word;
                    off =
                        scan_words_utf8_wide_cold(d, off, limit, false, &mut lw, &mut ll, &mut lp);
                    words = lw;
                    prev_word = lp & 1;
                    continue;
                }
                let (dw, next_word): (u64, u64) = count_word_starts(!white, 64, prev_word);
                words = words.wrapping_add(dw);
                prev_word = next_word;
                off = off.wrapping_add(64);
            }
        }
        at = off;
    }
    if want_lines {
        c.lines = sat_add(c.lines, lines);
    }
    c.words = sat_add(c.words, words);
    c.in_word = prev_word != 0;
    while at < n {
        let b: u8 = d[at as usize];
        if want_lines && b == 10 {
            c.lines = sat_add(c.lines, 1);
        }
        step(c, b, nw);
        at = at.wrapping_add(1);
    }
}

/// Branchless 3-stage nibble-swizzle detector for all 19 non-ASCII Unicode white-space sequences
/// over 32 bytes `(v, n1, n2)` (where `n1` is offset `+1` and `n2` is offset `+2`). Bit 7 (`0x80`)
/// marks `C2 A0` (`U+00A0`); bits `0..=5` match `E3 80 80` (`0x01`), `E2 80 80..=8A` (`0x02`),
/// `E2 81 9F` (`0x04`), `E2 81 A0` (`0x08`), `E2 80 {A8,A9,AF}` (`0x10`), and `E1 9A 80` (`0x20`).
/// Returns `(nbsp_mask32, tri_mask32)` with zero branches across all 16,777,216 byte triples.
#[inline(always)]
pub(crate) fn wide_space_nibble32(v: U8x32, v_lo: U8x32, n1: U8x32, n2: U8x32) -> (u32, u32) {
    let t0_hi: U8x32 = U8x32::from_array([
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x80, 0x00, 0x3f,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x80, 0x00,
        0x3f, 0x00,
    ]);
    let t0_lo: U8x32 = U8x32::from_array([
        0x00, 0x20, 0x9e, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x20, 0x9e, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00,
    ]);
    let t1_hi: U8x32 = U8x32::from_array([
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1f, 0x20, 0x80, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1f, 0x20, 0x80, 0x00, 0x00, 0x00,
        0x00, 0x00,
    ]);
    let t1_lo: U8x32 = U8x32::from_array([
        0x93, 0x0c, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x20, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x93, 0x0c, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x20, 0x00, 0x00, 0x00,
        0x00, 0x00,
    ]);
    let t2_hi: U8x32 = U8x32::from_array([
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x23, 0x04, 0x18, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x23, 0x04, 0x18, 0x00, 0x00, 0x00,
        0x00, 0x00,
    ]);
    let t2_lo: U8x32 = U8x32::from_array([
        0x2b, 0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x12, 0x12, 0x02, 0x00, 0x00, 0x00, 0x00,
        0x14, 0x2b, 0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x02, 0x12, 0x12, 0x02, 0x00, 0x00, 0x00,
        0x00, 0x14,
    ]);
    let v_0f: U8x32 = U8x32::splat(0x0f);
    let c0: U8x32 = t0_hi.swizzle(v.shr::<4>()) & t0_lo.swizzle(v_lo);
    let c1: U8x32 = t1_hi.swizzle(n1.shr::<4>()) & t1_lo.swizzle(n1 & v_0f);
    let pair: U8x32 = c0 & c1;
    let c2: U8x32 = t2_hi.swizzle(n2.shr::<4>()) & t2_lo.swizzle(n2 & v_0f);
    let nbsp: u32 = pair.ge(U8x32::splat(128u8)).bitmask();
    let tri: u32 = (!(pair & c2).eq(U8x32::splat(0u8))).bitmask();
    (nbsp, tri)
}

/// Combines low/high 32-byte `(nbsp, tri)` lead masks from `wide_space_nibble32` into the
/// 64-byte `(wide_mask, next_carry)` pair (`next_carry` in `{0, 1, 3}`).
#[inline(always)]
pub(crate) fn pack_wide_space_64(nb0: u32, t0: u32, nb1: u32, t1: u32) -> (u64, u64) {
    let nbsp: u64 = nb0 as u64 | ((nb1 as u64) << 32u64);
    let tri: u64 = t0 as u64 | ((t1 as u64) << 32u64);
    let wide: u64 = nbsp | (nbsp << 1u64) | tri | (tri << 1u64) | (tri << 2u64);
    let next_carry: u64 = (nbsp >> 63u64) | ((tri >> 62u64) & 1) | (tri >> 63u64).wrapping_mul(3);
    (wide, next_carry)
}

/// Non-ASCII 64-byte span loop for `scan_words_utf8`. Processes `d[start..limit]` (requiring
/// `limit + 2 <= d.len()` for 2-byte lookahead) until an all-ASCII 64-byte block with no carried
/// whitespace or the end of `limit`. Accumulates deltas from zero and adds them into `words` (and
/// `lines` when `want_lines` is set) with `u64` saturation on return. Advances past any trailing
/// carried continuation bytes on exit.
pub(crate) fn scan_words_utf8_wide(
    d: &[u8],
    start: u64,
    limit: u64,
    want_lines: bool,
    words: &mut u64,
    lines: &mut u64,
    prev_word: &mut u64,
) -> u64 {
    let n: u64 = d.len() as u64;
    let end: u64 = if limit > n { n } else { limit };
    if n < 2 || end > n.wrapping_sub(2) || start >= end || end.wrapping_sub(start) < 64 {
        return start;
    }
    let span: u64 = end.wrapping_sub(start) & !63;
    let s0 = &d[start as usize..start.wrapping_add(span) as usize];
    let s1 = &d[start.wrapping_add(1) as usize..start.wrapping_add(span).wrapping_add(1) as usize];
    let s2 = &d[start.wrapping_add(2) as usize..start.wrapping_add(span).wrapping_add(2) as usize];
    let ws_lut: U8x32 = ascii_ws_lut();
    let v_0f: U8x32 = U8x32::splat(0x0f);
    let v_80: U8x32 = U8x32::splat(0x80);
    let mut dw: u64 = 0;
    let mut dl: u64 = 0;
    let mut lp: u64 = *prev_word & 1;
    let mut carry_ws: u64 = 0;
    let mut off: u64 = 0;
    if s0.len() as u64 == span && s1.len() as u64 == span && s2.len() as u64 == span && span >= 64 {
        let lim: u64 = span.wrapping_sub(64);
        if want_lines {
            let v_nl: U8x32 = U8x32::splat(10);
            let v_zero: U8x32 = U8x32::splat(0);
            let mut nl_acc: U8x32 = v_zero;
            let mut nl_iters: u64 = 0;
            while off <= lim {
                let w5_: &[_; 64] = rt::window(s0, off);
                let v0: U8x32 = U8x32::load(w5_, 0);
                let v1: U8x32 = U8x32::load(w5_, 32);
                let has_hi: u32 = (v0 | v1).ge(v_80).bitmask();
                if has_hi == 0 && carry_ws == 0 {
                    break;
                }
                nl_acc = nl_acc + v0.eq(v_nl).select_u8(1, 0) + v1.eq(v_nl).select_u8(1, 0);
                let v0_lo: U8x32 = v0 & v_0f;
                let v1_lo: U8x32 = v1 & v_0f;
                let white: u64 =
                    mask64_of(ws_lut.swizzle(v0_lo).eq(v0), ws_lut.swizzle(v1_lo).eq(v1))
                        | carry_ws;
                let (nb0, t0): (u32, u32) = wide_space_nibble32(
                    v0,
                    v0_lo,
                    U8x32::load(s1, off as usize),
                    U8x32::load(s2, off as usize),
                );
                let (nb1, t1): (u32, u32) = wide_space_nibble32(
                    v1,
                    v1_lo,
                    U8x32::load(s1, off.wrapping_add(32) as usize),
                    U8x32::load(s2, off.wrapping_add(32) as usize),
                );
                let (wide, nc): (u64, u64) = pack_wide_space_64(nb0, t0, nb1, t1);
                carry_ws = nc;
                let (step_w, next_word): (u64, u64) = count_word_starts(!(white | wide), 64, lp);
                dw = dw.wrapping_add(step_w);
                lp = next_word;
                off = off.wrapping_add(64);
                nl_iters = nl_iters.wrapping_add(1);
                if nl_iters == 127 {
                    dl = dl.wrapping_add(sum_u8x32_lanes(nl_acc));
                    nl_acc = v_zero;
                    nl_iters = 0;
                }
            }
            if nl_iters != 0 {
                dl = dl.wrapping_add(sum_u8x32_lanes(nl_acc));
            }
        } else {
            while off <= lim {
                let w6_: &[_; 64] = rt::window(s0, off);
                let v0: U8x32 = U8x32::load(w6_, 0);
                let v1: U8x32 = U8x32::load(w6_, 32);
                let has_hi: u32 = (v0 | v1).ge(v_80).bitmask();
                if has_hi == 0 && carry_ws == 0 {
                    break;
                }
                let v0_lo: U8x32 = v0 & v_0f;
                let v1_lo: U8x32 = v1 & v_0f;
                let white: u64 =
                    mask64_of(ws_lut.swizzle(v0_lo).eq(v0), ws_lut.swizzle(v1_lo).eq(v1))
                        | carry_ws;
                let (nb0, t0): (u32, u32) = wide_space_nibble32(
                    v0,
                    v0_lo,
                    U8x32::load(s1, off as usize),
                    U8x32::load(s2, off as usize),
                );
                let (nb1, t1): (u32, u32) = wide_space_nibble32(
                    v1,
                    v1_lo,
                    U8x32::load(s1, off.wrapping_add(32) as usize),
                    U8x32::load(s2, off.wrapping_add(32) as usize),
                );
                let (wide, nc): (u64, u64) = pack_wide_space_64(nb0, t0, nb1, t1);
                carry_ws = nc;
                let (step_w, next_word): (u64, u64) = count_word_starts(!(white | wide), 64, lp);
                dw = dw.wrapping_add(step_w);
                lp = next_word;
                off = off.wrapping_add(64);
            }
        }
    }
    *words = sat_add(*words, dw);
    if want_lines {
        *lines = sat_add(*lines, dl);
    }
    *prev_word = lp;
    let mut out_at: u64 = start.wrapping_add(off);
    if carry_ws != 0 {
        let skip: u64 = if carry_ws == 3 { 2 } else { 1 };
        if n.wrapping_sub(out_at) >= skip {
            out_at = out_at.wrapping_add(skip);
        }
    }
    out_at
}

/// Cold trampoline around `scan_words_utf8_wide` so `scan_words_utf8`'s pure-ASCII inner loops
/// keep all YMM constants resident with no spills inside the loop bodies (any `mut` out-parameter
/// stack traffic is confined to the cold call site).
#[cold]
pub(crate) fn scan_words_utf8_wide_cold(
    d: &[u8],
    start: u64,
    limit: u64,
    want_lines: bool,
    words: &mut u64,
    lines: &mut u64,
    prev_word: &mut u64,
) -> u64 {
    scan_words_utf8_wide(d, start, limit, want_lines, words, lines, prev_word)
}

/// UTF-8 word and character counter (`-wm`, `-lwm`, `-wcm`, `-lwcm`). Pure-ASCII chunks take the
/// single-pass single-byte word scanner and add `d.len()` characters; non-ASCII chunks compose the
/// branchless UTF-8 word/line scanner and the Keiser-Lemire + branchless-invalid character scanner
/// over the same chunk (keeping `c`'s exact post-chunk `(need, cp, lo, hi)` from `scan_words_utf8`).
pub(crate) fn scan_words_chars_utf8(c: &mut Counts, d: &[u8], want_lines: bool) {
    let n: u64 = d.len() as u64;
    if n == 0 {
        return;
    }
    if c.need == 0 && rt::bytes::is_ascii(d) {
        c.chars = sat_add(c.chars, n);
        scan_words_single(c, d, want_lines);
        return;
    }
    let mut mc: Counts = Counts {
        lines: 0,
        words: 0,
        bytes: 0,
        chars: 0,
        max_line: 0,
        in_word: false,
        linepos: 0,
        need: c.need,
        cp: c.cp,
        lo: c.lo,
        hi: c.hi,
        enc: c.enc,
    };
    let cw: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: true,
        max_line: false,
    };
    scan_words_utf8(c, d, want_lines);
    scan_chars_only(&mut mc, d, cw);
    c.chars = sat_add(c.chars, mc.chars);
}

/// Fast single-pass 64-byte word counter (`-w`, `-lw`, `-wc`, `-lwc`, `-wm`, `-lwm`, `-wcm`, `-lwcm`).
pub(crate) fn scan_words_fast(c: &mut Counts, d: &[u8], w: Wants) {
    if matches!(c.enc, Encoding::Single) {
        scan_words_single(c, d, w.lines);
    } else if !w.chars {
        scan_words_utf8(c, d, w.lines);
    } else {
        scan_words_chars_utf8(c, d, w.lines);
    }
}

/// `w >> s`, and zero when `s` leaves the word (a shift by 64 is undefined in LLVM).
#[inline(always)]
pub(crate) fn shr(w: u64, s: u64) -> u64 {
    if s >= 64 { 0 } else { w >> s }
}
