//! `apps/bwc/count/max_line.blood`.
use crate::*;

/// Evaluates one 6-table nibble LUT across both 32-byte halves of a 64-byte block, sharing loads
/// and precomputed nibble shifts.
#[inline(always)]
pub(crate) fn eval_ws_pair(
    th0: [u8; 32],
    tl0: [u8; 32],
    th1: [u8; 32],
    tl1: [u8; 32],
    th2: [u8; 32],
    tl2: [u8; 32],
    h00: U8x32,
    l00: U8x32,
    h01: U8x32,
    l01: U8x32,
    h02: U8x32,
    l02: U8x32,
    h10: U8x32,
    l10: U8x32,
    h11: U8x32,
    l11: U8x32,
    h12: U8x32,
    l12: U8x32,
) -> (U8x32, U8x32) {
    let t0h: U8x32 = U8x32::from_array(th0);
    let t0l: U8x32 = U8x32::from_array(tl0);
    let t1h: U8x32 = U8x32::from_array(th1);
    let t1l: U8x32 = U8x32::from_array(tl1);
    let t2h: U8x32 = U8x32::from_array(th2);
    let t2l: U8x32 = U8x32::from_array(tl2);
    let c0: U8x32 = t0h.swizzle(h00)
        & t0l.swizzle(l00)
        & t1h.swizzle(h01)
        & t1l.swizzle(l01)
        & t2h.swizzle(h02)
        & t2l.swizzle(l02);
    let c1: U8x32 = t0h.swizzle(h10)
        & t0l.swizzle(l10)
        & t1h.swizzle(h11)
        & t1l.swizzle(l11)
        & t2h.swizzle(h12)
        & t2l.swizzle(l12);
    (c0, c1)
}

/// Resolves remaining unclassified validated 2..=4-byte UTF-8 lead bits in `hard` inside
/// `d[at..at + 64]` (reading up to 3 trailing bytes in `d[at + 64..at + 67]`). Runs the branchless
/// Stage-2 `WS2`/`WS3`/`WS4` nibble-LUT pass first, then falls back to `WIDTH_DATA` only for the
/// sparse leftover leads (splitting BMP from 4-byte `>= 0xF0`).
pub(crate) fn resolve_hard_max_line64(d: &[u8], at: u64, hard: u64, w1: &mut u64, w2: &mut u64) {
    let n: u64 = d.len() as u64;
    if hard == 0 || at > n || n.wrapping_sub(at) < 67 {
        return;
    }
    let blk = &d[at as usize..at.wrapping_add(67) as usize];
    let mut r1: u64 = *w1 & !hard;
    let mut r2: u64 = *w2 & !hard;
    if blk.len() == 67 {
        let h1: u64 = hard & hard.wrapping_sub(1);
        if (h1 & h1.wrapping_sub(1)) == 0 {
            let mut srem: u64 = hard;
            while srem != 0 {
                let p: u64 = srem.trailing_zeros() as u64;
                srem = srem & srem.wrapping_sub(1);
                let w: u32 = load_u32_le(blk, p);
                let enc: u64 = if (w & 0xff) < 0xf0 {
                    lookup_width_bmp_enc(w)
                } else if (w & 0xffff) == 0x9ff0 {
                    let b2: u64 = ((w >> 16u32) & 0x3f) as u64;
                    let b3: u64 = ((w >> 24u32) & 0x3f) as u64;
                    let slot: u64 = WIDTH_DATA[WIDTH_F09F_OFF.wrapping_add(b2) as usize] as u64;
                    WIDTH_DATA[((slot << 6u64) | b3) as usize] as u64
                } else {
                    lookup_width_nonbmp_cold(w)
                };
                r1 = r1 | (enc & 1).wrapping_shl(p as u32);
                r2 = r2 | (enc >> 1u64).wrapping_shl(p as u32);
            }
            *w1 = r1;
            *w2 = r2;
            return;
        }
        let w0_: &[_; 66] = rt::window(blk, 0);
        let v0: U8x32 = U8x32::load(w0_, 0);
        let b01: U8x32 = U8x32::load(w0_, 1);
        let b02: U8x32 = U8x32::load(w0_, 2);
        let v1: U8x32 = U8x32::load(w0_, 32);
        let b11: U8x32 = U8x32::load(w0_, 33);
        let b12: U8x32 = U8x32::load(w0_, 34);
        let vf: U8x32 = U8x32::splat(0x0f);
        let vz: U8x32 = U8x32::splat(0);
        let h00: U8x32 = v0.shr::<4>();
        let l00: U8x32 = v0 & vf;
        let h01: U8x32 = b01.shr::<4>();
        let l01: U8x32 = b01 & vf;
        let h02: U8x32 = b02.shr::<4>();
        let l02: U8x32 = b02 & vf;
        let h10: U8x32 = v1.shr::<4>();
        let l10: U8x32 = v1 & vf;
        let h11: U8x32 = b11.shr::<4>();
        let l11: U8x32 = b11 & vf;
        let h12: U8x32 = b12.shr::<4>();
        let l12: U8x32 = b12 & vf;
        let (s30, s31) = eval_ws_pair(
            WS3_H0, WS3_L0, WS3_H1, WS3_L1, WS3_H2, WS3_L2, h00, l00, h01, l01, h02, l02, h10, l10,
            h11, l11, h12, l12,
        );
        let m_ws3: u64 = mask64_of(!s30.eq(vz), !s31.eq(vz)) & hard;
        r1 = r1 | m_ws3;
        r2 = r2 | m_ws3;
        let mut rem: u64 = hard & !m_ws3;
        let r1m: u64 = rem & rem.wrapping_sub(1);
        if rem == 0 {
            *w1 = r1;
            *w2 = r2;
            return;
        }
        if (r1m & r1m.wrapping_sub(1)) != 0 {
            if rem.count_ones() as u64 > 24 {
                let (a0, u0, d0): (u32, u32, u32) = classify_utf8_ext_32(v0, b01, b02);
                let (a1, u1, d1): (u32, u32, u32) = classify_utf8_ext_32(v1, b11, b12);
                r1 = r1 | ((u0 as u64 | ((u1 as u64) << 32u64)) & rem);
                r2 = r2 | ((d0 as u64 | ((d1 as u64) << 32u64)) & rem);
                rem = rem & !(a0 as u64 | ((a1 as u64) << 32u64));
            } else {
                let (s20, s21) = eval_ws_pair(
                    WS2_H0, WS2_L0, WS2_H1, WS2_L1, WS2_H2, WS2_L2, h00, l00, h01, l01, h02, l02,
                    h10, l10, h11, l11, h12, l12,
                );
                let (s40, s41) = eval_ws_pair(
                    WS4_H0, WS4_L0, WS4_H1, WS4_L1, WS4_H2, WS4_L2, h00, l00, h01, l01, h02, l02,
                    h10, l10, h11, l11, h12, l12,
                );
                let v60: U8x32 = U8x32::splat(0x60);
                let v80: U8x32 = U8x32::splat(0x80);
                let m_any: u64 = mask64_of(!(s20 | s40).eq(vz), !(s21 | s41).eq(vz)) & rem;
                let m_w0: u64 = mask64_of(
                    ((s20 | (s20 + s20)) | s40).ge(v80),
                    ((s21 | (s21 + s21)) | s41).ge(v80),
                ) & rem;
                r1 = r1 | (m_any & !m_w0);
                r2 = r2 | (mask64_of(!(s40 & v60).eq(vz), !(s41 & v60).eq(vz)) & rem);
                rem = rem & !m_any;
            }
        }
        if rem != 0 {
            let v_f0: U8x32 = U8x32::splat(0xf0);
            let hard4: u64 = rem & mask64_of(v0.ge(v_f0), v1.ge(v_f0));
            let mut m3: u64 = rem ^ hard4;
            while m3 != 0 {
                let p: u64 = m3.trailing_zeros() as u64;
                m3 = m3 & m3.wrapping_sub(1);
                let e: u64 = lookup_width_bmp_enc(load_u32_le(blk, p));
                r1 = r1 | (e & 1).wrapping_shl(p as u32);
                r2 = r2 | (e >> 1u64).wrapping_shl(p as u32);
            }
            let mut m4: u64 = hard4;
            while m4 != 0 {
                let p: u64 = m4.trailing_zeros() as u64;
                m4 = m4 & m4.wrapping_sub(1);
                let w: u32 = load_u32_le(blk, p);
                let enc: u64 = if (w & 0xffff) == 0x9ff0 {
                    let b2: u64 = ((w >> 16u32) & 0x3f) as u64;
                    let b3: u64 = ((w >> 24u32) & 0x3f) as u64;
                    let slot: u64 = WIDTH_DATA[WIDTH_F09F_OFF.wrapping_add(b2) as usize] as u64;
                    WIDTH_DATA[((slot << 6u64) | b3) as usize] as u64
                } else {
                    lookup_width_nonbmp_cold(w)
                };
                r1 = r1 | (enc & 1).wrapping_shl(p as u32);
                r2 = r2 | (enc >> 1u64).wrapping_shl(p as u32);
            }
        }
    }
    *w1 = r1;
    *w2 = r2;
}

/// Branchless SIMD `-L` scanner for invalid/binary UTF-8 spans. Invalid bytes and codepoints
/// `>= U+110000` (including Linux 5/6-byte sequences) always have display width 0 and never end
/// lines or emit tabs, so only ASCII bytes and complete valid 1..=4-byte RFC 3629 UTF-8 starts
/// contribute width.
pub(crate) fn scan_max_line_utf8_invalid(
    d: &[u8],
    start: u64,
    stop: u64,
    linepos: &mut u64,
    max_line: &mut u64,
) -> u64 {
    let n: u64 = d.len() as u64;
    if start >= n || stop <= start || n.wrapping_sub(start) < 72 {
        return start;
    }
    let max_end: u64 = n.wrapping_sub(8);
    let req_end: u64 = if stop < max_end { stop } else { max_end };
    if req_end < start || req_end.wrapping_sub(start) < 64 {
        return start;
    }
    let span: u64 = req_end.wrapping_sub(start) & !63;
    let s0 = &d[start as usize..start.wrapping_add(span) as usize];
    let s1 = &d[start.wrapping_add(1) as usize..start.wrapping_add(span).wrapping_add(1) as usize];
    let s2 = &d[start.wrapping_add(2) as usize..start.wrapping_add(span).wrapping_add(2) as usize];
    let s3 = &d[start.wrapping_add(3) as usize..start.wrapping_add(span).wrapping_add(3) as usize];
    let sr = &d[start as usize..start.wrapping_add(span).wrapping_add(3) as usize];
    let v_0f: U8x32 = U8x32::splat(0x0f);
    let v_80: U8x32 = U8x32::splat(0x80);
    let v_40: U8x32 = U8x32::splat(0x40);
    let v_ff: U8x32 = U8x32::splat(0xff);
    let v_61: U8x32 = U8x32::splat(0x61);
    let v_67: U8x32 = U8x32::splat(0x67);
    let v_7e: U8x32 = U8x32::splat(0x7e);
    let v_zero: U8x32 = U8x32::splat(0);
    let v_nl: U8x32 = U8x32::splat(10);
    let v_fe: U8x32 = U8x32::splat(0xfe);
    let v_12: U8x32 = U8x32::splat(12);
    let v_32: U8x32 = U8x32::splat(32);
    let v_95: U8x32 = U8x32::splat(95);
    let t_h0: U8x32 = U8x32::from_array(UTF8_START_H0);
    let t_l0: U8x32 = U8x32::from_array(UTF8_START_L0_RFC);
    let t_h1: U8x32 = U8x32::from_array(UTF8_START_H1);
    let mut lp_cur: u64 = *linepos;
    let mut ml_cur: u64 = *max_line;
    let mut off: u64 = 0;
    if s0.len() as u64 == span
        && s1.len() as u64 == span
        && s2.len() as u64 == span
        && s3.len() as u64 == span
        && sr.len() as u64 == span.wrapping_add(3)
        && span >= 64
    {
        let lim: u64 = span.wrapping_sub(64);
        while off <= lim {
            let w1_: &[_; 64] = rt::window(s0, off);
            let v0: U8x32 = U8x32::load(w1_, 0);
            let v1: U8x32 = U8x32::load(w1_, 32);
            let ends: u64 = mask64_of(
                v0.eq(v_nl) | (v0 & v_fe).eq(v_12),
                v1.eq(v_nl) | (v1 & v_fe).eq(v_12),
            );
            if !(v0 | v1).ge(v_80).any() {
                let (lp, ml): (u64, u64) =
                    advance_linepos_ascii_block(ml_cur, lp_cur, v0, v1, v_32, v_95, ends);
                lp_cur = lp;
                ml_cur = ml;
                off = off.wrapping_add(64);
                continue;
            }
            let mut w1: u64 = mask64_of((v0 - v_32).lt(v_95), (v1 - v_32).lt(v_95));
            let mut w2: u64 = 0;
            let off1: u64 = off.wrapping_add(32);
            let ok0: U8x32 = t_h0.swizzle(v0.shr::<4>())
                & t_l0.swizzle(v0 & v_0f)
                & t_h1.swizzle(U8x32::load(s1, off as usize).shr::<4>())
                & (U8x32::load(s2, off as usize) - v_80)
                    .lt(v_40)
                    .select(v_ff, v_61)
                & (U8x32::load(s3, off as usize) - v_80)
                    .lt(v_40)
                    .select(v_ff, v_67);
            let ok1: U8x32 = t_h0.swizzle(v1.shr::<4>())
                & t_l0.swizzle(v1 & v_0f)
                & t_h1.swizzle(U8x32::load(s1, off1 as usize).shr::<4>())
                & (U8x32::load(s2, off1 as usize) - v_80)
                    .lt(v_40)
                    .select(v_ff, v_61)
                & (U8x32::load(s3, off1 as usize) - v_80)
                    .lt(v_40)
                    .select(v_ff, v_67);
            let mb: u64 = mask64_of(!(ok0 & v_7e).eq(v_zero), !(ok1 & v_7e).eq(v_zero));
            let hard: u64 = classify_utf8_leads_64(v0, v1, mb, &mut w1, &mut w2);
            if hard != 0 {
                resolve_hard_max_line64(sr, off, hard, &mut w1, &mut w2);
            }
            let tab: u64 = mask64_of(v0.eq(U8x32::splat(9u8)), v1.eq(U8x32::splat(9u8)));
            if tab == 0 {
                let (lp, ml): (u64, u64) = advance_linepos(ml_cur, lp_cur, w1, w2, ends);
                lp_cur = lp;
                ml_cur = ml;
            } else {
                let (lp, ml): (u64, u64) = advance_tabs(ml_cur, lp_cur, w1, w2, ends, tab);
                lp_cur = lp;
                ml_cur = ml;
            }
            off = off.wrapping_add(64);
        }
    }
    *linepos = lp_cur;
    *max_line = ml_cur;
    let mut out_at: u64 = start.wrapping_add(off);
    let skip_lim: u64 = if n.wrapping_sub(out_at) > 5 {
        out_at.wrapping_add(5)
    } else {
        n
    };
    while out_at < skip_lim && (d[out_at as usize] & 192) == 128 {
        out_at = out_at.wrapping_add(1);
    }
    out_at
}

/// Cold wrapper around `scan_max_line_utf8_invalid` so `scan_max_line_utf8_only` keeps its
/// ASCII loop free of caller-save spills while `scan_max_line_utf8_invalid` compiles at full speed.
#[cold]
pub(crate) fn scan_max_line_utf8_invalid_cold(
    d: &[u8],
    start: u64,
    stop: u64,
    linepos: &mut u64,
    max_line: &mut u64,
) -> u64 {
    scan_max_line_utf8_invalid(d, start, stop, linepos, max_line)
}

/// Pre-validated 64-byte UTF-8 `-mL` scanner over `s[start..stop]`, returning the exact
/// non-continuation (scalar-start) count into `chars` alongside `(linepos, max_line)`.
pub(crate) fn scan_max_line_utf8_valid_span_chars(
    s: &[u8],
    start: u64,
    stop: u64,
    linepos: &mut u64,
    max_line: &mut u64,
    chars: &mut u64,
) -> u64 {
    let n: u64 = s.len() as u64;
    let end: u64 = if stop < n { stop } else { n };
    if start >= end || end.wrapping_sub(start) < 67 {
        return start;
    }
    let span: u64 = end.wrapping_sub(start).wrapping_sub(3) & !63;
    let sv = &s[start as usize..start.wrapping_add(span) as usize];
    let sr = &s[start as usize..start.wrapping_add(span).wrapping_add(3) as usize];
    let v_nl: U8x32 = U8x32::splat(10);
    let v_fe: U8x32 = U8x32::splat(0xfe);
    let v_12: U8x32 = U8x32::splat(12);
    let v_32: U8x32 = U8x32::splat(32);
    let v_95: U8x32 = U8x32::splat(95);
    let v_80: U8x32 = U8x32::splat(128);
    let v_c0: U8x32 = U8x32::splat(192);
    let mut lp_cur: u64 = *linepos;
    let mut ml_cur: u64 = *max_line;
    let mut ch_cur: u64 = 0;
    let mut off: u64 = 0;
    if sv.len() as u64 == span && sr.len() as u64 == span.wrapping_add(3) && span >= 64 {
        let lim: u64 = span.wrapping_sub(64);
        while off <= lim {
            let w2_: &[_; 64] = rt::window(sv, off);
            let v0: U8x32 = U8x32::load(w2_, 0);
            let v1: U8x32 = U8x32::load(w2_, 32);
            if !(v0 | v1).ge(v_80).any() {
                break;
            }
            let ends: u64 = mask64_of(
                v0.eq(v_nl) | (v0 & v_fe).eq(v_12),
                v1.eq(v_nl) | (v1 & v_fe).eq(v_12),
            );
            let tab: u64 = mask64_of(v0.eq(U8x32::splat(9u8)), v1.eq(U8x32::splat(9u8)));
            let mut w1: u64 = mask64_of((v0 - v_32).lt(v_95), (v1 - v_32).lt(v_95));
            let mut w2: u64 = 0;
            let leads: u64 = mask64_of(v0.ge(v_c0), v1.ge(v_c0));
            ch_cur = ch_cur
                .wrapping_add((leads | !mask64_of(v0.ge(v_80), v1.ge(v_80))).count_ones() as u64);
            let hard: u64 = classify_utf8_leads_64(v0, v1, leads, &mut w1, &mut w2);
            if hard != 0 {
                resolve_hard_max_line64(sr, off, hard, &mut w1, &mut w2);
            }
            if tab == 0 {
                let (lp, ml): (u64, u64) = advance_linepos(ml_cur, lp_cur, w1, w2, ends);
                lp_cur = lp;
                ml_cur = ml;
            } else {
                let (lp, ml): (u64, u64) = advance_tabs(ml_cur, lp_cur, w1, w2, ends, tab);
                lp_cur = lp;
                ml_cur = ml;
            }
            off = off.wrapping_add(64);
        }
    }
    *linepos = lp_cur;
    *max_line = ml_cur;
    *chars = ch_cur;
    let mut out_at: u64 = start.wrapping_add(off);
    let skip_lim: u64 = if end.wrapping_sub(out_at) > 3 {
        out_at.wrapping_add(3)
    } else {
        end
    };
    while out_at < skip_lim && (s[out_at as usize] & 192) == 128 {
        out_at = out_at.wrapping_add(1);
    }
    out_at
}

/// Pre-validated 64-byte UTF-8 `-L` scanner over `s[start..stop]` (caller guarantees `s[start..stop]`
/// is valid RFC 3629 UTF-8 starting and ending on scalar boundaries). Advances a full 64 bytes per
/// step (stopping with at least 3 trailing bytes in bounds for 4-byte reads), returns early on an
/// all-ASCII 64-byte block, classifies uniform lead bytes via `classify_utf8_leads_64`, resolves
/// remaining mixed leads via `resolve_hard_max_line64`, and skips up to 3 trailing continuation
/// bytes on return so the offset lands on a scalar boundary.
pub(crate) fn scan_max_line_utf8_valid_span(
    s: &[u8],
    start: u64,
    stop: u64,
    linepos: &mut u64,
    max_line: &mut u64,
) -> u64 {
    let n: u64 = s.len() as u64;
    let end: u64 = if stop < n { stop } else { n };
    if start >= end || end.wrapping_sub(start) < 67 {
        return start;
    }
    let span: u64 = end.wrapping_sub(start).wrapping_sub(3) & !63;
    let sv = &s[start as usize..start.wrapping_add(span) as usize];
    let sr = &s[start as usize..start.wrapping_add(span).wrapping_add(3) as usize];
    let v_nl: U8x32 = U8x32::splat(10);
    let v_fe: U8x32 = U8x32::splat(0xfe);
    let v_12: U8x32 = U8x32::splat(12);
    let v_32: U8x32 = U8x32::splat(32);
    let v_95: U8x32 = U8x32::splat(95);
    let v_80: U8x32 = U8x32::splat(128);
    let v_c0: U8x32 = U8x32::splat(192);
    let mut lp_cur: u64 = *linepos;
    let mut ml_cur: u64 = *max_line;
    let mut off: u64 = 0;
    if sv.len() as u64 == span && sr.len() as u64 == span.wrapping_add(3) && span >= 64 {
        let lim: u64 = span.wrapping_sub(64);
        while off <= lim {
            let w3_: &[_; 64] = rt::window(sv, off);
            let v0: U8x32 = U8x32::load(w3_, 0);
            let v1: U8x32 = U8x32::load(w3_, 32);
            if !(v0 | v1).ge(v_80).any() {
                break;
            }
            let ends: u64 = mask64_of(
                v0.eq(v_nl) | (v0 & v_fe).eq(v_12),
                v1.eq(v_nl) | (v1 & v_fe).eq(v_12),
            );
            let tab: u64 = mask64_of(v0.eq(U8x32::splat(9u8)), v1.eq(U8x32::splat(9u8)));
            let mut w1: u64 = mask64_of((v0 - v_32).lt(v_95), (v1 - v_32).lt(v_95));
            let mut w2: u64 = 0;
            let leads: u64 = mask64_of(v0.ge(v_c0), v1.ge(v_c0));
            let hard: u64 = classify_utf8_leads_64(v0, v1, leads, &mut w1, &mut w2);
            if hard != 0 {
                resolve_hard_max_line64(sr, off, hard, &mut w1, &mut w2);
            }
            if tab == 0 {
                let (lp, ml): (u64, u64) = advance_linepos(ml_cur, lp_cur, w1, w2, ends);
                lp_cur = lp;
                ml_cur = ml;
            } else {
                let (lp, ml): (u64, u64) = advance_tabs(ml_cur, lp_cur, w1, w2, ends, tab);
                lp_cur = lp;
                ml_cur = ml;
            }
            off = off.wrapping_add(64);
        }
    }
    *linepos = lp_cur;
    *max_line = ml_cur;
    let mut out_at: u64 = start.wrapping_add(off);
    let skip_lim: u64 = if end.wrapping_sub(out_at) > 3 {
        out_at.wrapping_add(3)
    } else {
        end
    };
    while out_at < skip_lim && (s[out_at as usize] & 192) == 128 {
        out_at = out_at.wrapping_add(1);
    }
    out_at
}

/// Shared non-ASCII UTF-8 `-L` (and optional `-m`) run scanner carrying `valid_until`: when
/// `at < valid_until` (with `c.need == 0`), `s[at..valid_until]` is already proven valid RFC 3629
/// UTF-8 starting and ending on scalar boundaries, avoiding redundant re-validation on sparse
/// non-ASCII input.
pub(crate) fn scan_max_line_utf8_nonascii_impl(
    s: &[u8],
    start: u64,
    c: &mut Counts,
    linepos: &mut u64,
    max_line: &mut u64,
    span_cap: &mut u64,
    bad_streak: &mut u64,
    valid_until: &mut u64,
    want_chars: bool,
) -> u64 {
    let n: u64 = s.len() as u64;
    if start >= n || n < 64 {
        return start;
    }
    let w: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: want_chars,
        max_line: true,
    };
    let mut at: u64 = start;
    let lim: u64 = n.wrapping_sub(64);
    let mut lp: u64 = *linepos;
    let mut ml: u64 = *max_line;
    let mut cap: u64 = (if *span_cap < 128 {
        128
    } else if *span_cap > UTF8_SPAN_MAX {
        UTF8_SPAN_MAX
    } else {
        *span_cap
    }) & !31;
    let mut bad: u64 = *bad_streak;
    let mut vu: u64 = if *valid_until <= n && c.need == 0 {
        *valid_until
    } else {
        0
    };
    while at <= lim {
        if c.need == 0 {
            let w4_: &[_; 64] = rt::window(s, at);
            let v0: U8x32 = U8x32::load(w4_, 0);
            let v1: U8x32 = U8x32::load(w4_, 32);
            if !(v0 | v1).ge(U8x32::splat(128u8)).any() {
                break;
            }
        }
        if at < 3 || c.need > 0 {
            vu = 0;
            c.linepos = lp;
            c.max_line = ml;
            let goal: u64 = if n < 3 { n } else { 3 };
            while at < goal || (at < n && c.need > 0) {
                step(c, s[at as usize], w);
                at = at.wrapping_add(1);
            }
            lp = c.linepos;
            ml = c.max_line;
            continue;
        }
        if at < vu && vu.wrapping_sub(at) >= 67 {
            let mut added_ch: u64 = 0;
            let next_ok: u64 = if want_chars {
                scan_max_line_utf8_valid_span_chars(s, at, vu, &mut lp, &mut ml, &mut added_ch)
            } else {
                scan_max_line_utf8_valid_span(s, at, vu, &mut lp, &mut ml)
            };
            if next_ok > at {
                if want_chars {
                    c.chars = sat_add(c.chars, added_ch);
                }
                at = next_ok;
                continue;
            }
            vu = 0;
        }
        let rem: u64 = n.wrapping_sub(at);
        if rem >= 96 && rt::bytes::utf8_rewind_incomplete(s, at) == at {
            let step_len: u64 = if rem >= cap { cap } else { rem & !31 };
            let cnt: u64 = if step_len >= 96 {
                validate_count_utf8_span(s, at, step_len)
            } else {
                u64::MAX
            };
            if cnt != u64::MAX {
                let rw: u64 = rt::bytes::utf8_rewind_incomplete(s, at.wrapping_add(step_len));
                if rw > at && rw.wrapping_sub(at) >= 67 {
                    vu = rw;
                    let mut added_ch: u64 = 0;
                    let next_ok: u64 = if want_chars {
                        scan_max_line_utf8_valid_span_chars(
                            s,
                            at,
                            rw,
                            &mut lp,
                            &mut ml,
                            &mut added_ch,
                        )
                    } else {
                        scan_max_line_utf8_valid_span(s, at, rw, &mut lp, &mut ml)
                    };
                    if next_ok > at {
                        if want_chars {
                            c.chars = sat_add(c.chars, added_ch);
                        }
                        at = next_ok;
                        bad = 0;
                        if cap < UTF8_SPAN_MAX {
                            let grown: u64 = cap << 2u64;
                            cap = if grown > UTF8_SPAN_MAX {
                                UTF8_SPAN_MAX
                            } else {
                                grown
                            };
                        }
                        continue;
                    }
                }
                vu = 0;
            } else {
                vu = 0;
                if bad < 2 {
                    bad = bad.wrapping_add(1);
                }
                cap = 128;
            }
        } else {
            vu = 0;
            if bad < 2 {
                bad = bad.wrapping_add(1);
            }
            cap = 128;
        }
        if rem >= 72 {
            let skip: u64 = if bad >= 2 { 65536 } else { 512 };
            let inv_stop: u64 = if rem > skip { at.wrapping_add(skip) } else { n };
            let next_at: u64 = scan_max_line_utf8_invalid_cold(s, at, inv_stop, &mut lp, &mut ml);
            if next_at > at {
                if want_chars {
                    let mut mc: Counts = Counts::new(c.enc);
                    let cw: Wants = Wants {
                        lines: false,
                        words: false,
                        bytes: false,
                        chars: true,
                        max_line: false,
                    };
                    scan_chars_only(&mut mc, &s[at as usize..next_at as usize], cw);
                    c.chars = sat_add(c.chars, mc.chars);
                }
                at = next_at;
                continue;
            }
        }
        c.linepos = lp;
        c.max_line = ml;
        at = walk_utf8_max_line_scalar(s, at, at.wrapping_add(64), w, c);
        lp = c.linepos;
        ml = c.max_line;
    }
    *linepos = lp;
    *max_line = ml;
    *span_cap = cap;
    *bad_streak = bad;
    *valid_until = vu;
    at
}

/// Handles a contiguous non-ASCII UTF-8 run for `scan_max_line_utf8_only`, alternating validated
/// `validate_count_utf8_span` + `scan_max_line_utf8_valid_span` runs with adaptive backoff to
/// `scan_max_line_utf8_invalid` on invalid UTF-8 and scalar fallback for short tails. Returns the
/// new offset once it lands on an all-ASCII 64-byte block (with `c.need == 0`) or `n - at < 64`.
/// Shared non-ASCII UTF-8 `-L` (and optional `-m`) run scanner. When `want_chars` is true, reuses
/// the exact non-continuation count already returned by `validate_count_utf8_span` on validated
/// spans so `-mL` / `-lwcmL` avoid a redundant `scan_chars_only` pass.
pub(crate) fn scan_max_line_utf8_nonascii_core(
    s: &[u8],
    start: u64,
    c: &mut Counts,
    linepos: &mut u64,
    max_line: &mut u64,
    span_cap: &mut u64,
    bad_streak: &mut u64,
    want_chars: bool,
) -> u64 {
    let mut vu: u64 = 0;
    scan_max_line_utf8_nonascii_impl(
        s, start, c, linepos, max_line, span_cap, bad_streak, &mut vu, want_chars,
    )
}

pub(crate) fn scan_max_line_utf8_nonascii(
    s: &[u8],
    start: u64,
    c: &mut Counts,
    linepos: &mut u64,
    max_line: &mut u64,
    span_cap: &mut u64,
    bad_streak: &mut u64,
) -> u64 {
    scan_max_line_utf8_nonascii_core(s, start, c, linepos, max_line, span_cap, bad_streak, false)
}

/// Cold wrapper around `scan_max_line_utf8_nonascii` so `scan_max_line_utf8_only` keeps its
/// ASCII inner loop registers resident with no spills inside the loop body.
#[cold]
pub(crate) fn scan_max_line_utf8_nonascii_cold(
    s: &[u8],
    start: u64,
    c: &mut Counts,
    linepos: &mut u64,
    max_line: &mut u64,
    span_cap: &mut u64,
    bad_streak: &mut u64,
) -> u64 {
    scan_max_line_utf8_nonascii(s, start, c, linepos, max_line, span_cap, bad_streak)
}

/// Cold wrapper with `-m` counting fused for `scan_max_line_utf8_all`.
#[cold]
pub(crate) fn scan_max_line_utf8_nonascii_chars_cold(
    s: &[u8],
    start: u64,
    c: &mut Counts,
    linepos: &mut u64,
    max_line: &mut u64,
    span_cap: &mut u64,
    bad_streak: &mut u64,
) -> u64 {
    scan_max_line_utf8_nonascii_core(s, start, c, linepos, max_line, span_cap, bad_streak, true)
}

#[cold]
pub(crate) fn scan_max_line_utf8_nonascii_v_cold(
    s: &[u8],
    start: u64,
    c: &mut Counts,
    linepos: &mut u64,
    max_line: &mut u64,
    span_cap: &mut u64,
    bad_streak: &mut u64,
    valid_until: &mut u64,
) -> u64 {
    scan_max_line_utf8_nonascii_impl(
        s,
        start,
        c,
        linepos,
        max_line,
        span_cap,
        bad_streak,
        valid_until,
        false,
    )
}

#[cold]
pub(crate) fn scan_max_line_utf8_nonascii_vc_cold(
    s: &[u8],
    start: u64,
    c: &mut Counts,
    linepos: &mut u64,
    max_line: &mut u64,
    span_cap: &mut u64,
    bad_streak: &mut u64,
    valid_until: &mut u64,
) -> u64 {
    scan_max_line_utf8_nonascii_impl(
        s,
        start,
        c,
        linepos,
        max_line,
        span_cap,
        bad_streak,
        valid_until,
        true,
    )
}

/// Single-byte locale 64-byte paired-`u8x32` max-line counter (with or without `-l`/`-w`; `scan` counts `-m` as bytes).
pub(crate) fn scan_max_line_single(c: &mut Counts, d: &[u8], w: Wants) {
    let n: u64 = d.len() as u64;
    let want_lines: bool = w.lines;
    let want_words: bool = w.words;
    let mut at: u64 = 0;
    let mut lines: u64 = 0;
    let mut words: u64 = 0;
    let mut linepos: u64 = c.linepos;
    let mut max_line: u64 = c.max_line;
    let mut in_word: bool = c.in_word;
    let v_nl: U8x32 = U8x32::splat(10);
    let v_fe: U8x32 = U8x32::splat(0xfe);
    let v_12: U8x32 = U8x32::splat(12);
    let v_32: U8x32 = U8x32::splat(32);
    let v_95: U8x32 = U8x32::splat(95);
    let s = &d[..n as usize];
    if s.len() as u64 == n && n >= 64 {
        let lim: u64 = n.wrapping_sub(64);
        if !want_lines && !want_words {
            while at <= lim {
                let w5_: &[_; 64] = rt::window(s, at);
                let v0: U8x32 = U8x32::load(w5_, 0);
                let v1: U8x32 = U8x32::load(w5_, 32);
                let e0: M8x32 = v0.eq(v_nl) | (v0 & v_fe).eq(v_12);
                let e1: M8x32 = v1.eq(v_nl) | (v1 & v_fe).eq(v_12);
                let p0: M8x32 = (v0 - v_32).lt(v_95);
                let p1: M8x32 = (v1 - v_32).lt(v_95);
                if ((p0 | e0) & (p1 | e1)).all() {
                    let (lp, ml): (u64, u64) =
                        advance_linepos_ascii(max_line, linepos, mask64_of(e0, e1));
                    linepos = lp;
                    max_line = ml;
                    at = at.wrapping_add(64);
                    continue;
                }
                let ends: u64 = mask64_of(e0, e1);
                let width: u64 = mask64_of(p0, p1);
                let tab: u64 = mask64_of(v0.eq(U8x32::splat(9u8)), v1.eq(U8x32::splat(9u8)));
                let (lp, ml): (u64, u64) =
                    advance_nonprint_ascii(max_line, linepos, width, ends, tab);
                linepos = lp;
                max_line = ml;
                at = at.wrapping_add(64);
                if tab != 0 && (width | ends | tab) == u64::MAX {
                    let mut lp_c: u64 = linepos;
                    let mut ml_c: u64 = max_line;
                    at = scan_ascii_tabs_only_cold(s, at, &mut lp_c, &mut ml_c);
                    linepos = lp_c;
                    max_line = ml_c;
                }
            }
        } else {
            while at <= lim {
                let w6_: &[_; 64] = rt::window(s, at);
                let v0: U8x32 = U8x32::load(w6_, 0);
                let v1: U8x32 = U8x32::load(w6_, 32);
                let nl0: M8x32 = v0.eq(v_nl);
                let nl1: M8x32 = v1.eq(v_nl);
                let ends: u64 = mask64_of(nl0 | (v0 & v_fe).eq(v_12), nl1 | (v1 & v_fe).eq(v_12));
                if want_lines && ends != 0 {
                    lines = lines.wrapping_add(mask64_of(nl0, nl1).count_ones() as u64);
                }
                if want_words {
                    let prev: u64 = if in_word { 1 } else { 0 };
                    let white: u64 = mask64_of(
                        v0.eq(v_32)
                            | (v0 - U8x32::splat(9u8)).lt(U8x32::splat(5u8))
                            | v0.eq(U8x32::splat(160u8)),
                        v1.eq(v_32)
                            | (v1 - U8x32::splat(9u8)).lt(U8x32::splat(5u8))
                            | v1.eq(U8x32::splat(160u8)),
                    );
                    let word: u64 = !white;
                    let (dw, next_word): (u64, u64) = count_word_starts(word, 64, prev);
                    words = words.wrapping_add(dw);
                    in_word = next_word != 0;
                }
                let width: u64 = mask64_of((v0 - v_32).lt(v_95), (v1 - v_32).lt(v_95));
                if (width | ends) == u64::MAX {
                    let (lp, ml): (u64, u64) = advance_linepos_ascii(max_line, linepos, ends);
                    linepos = lp;
                    max_line = ml;
                    at = at.wrapping_add(64);
                } else {
                    let tab: u64 = mask64_of(v0.eq(U8x32::splat(9u8)), v1.eq(U8x32::splat(9u8)));
                    let (lp, ml): (u64, u64) =
                        advance_nonprint_ascii(max_line, linepos, width, ends, tab);
                    linepos = lp;
                    max_line = ml;
                    at = at.wrapping_add(64);
                    if want_lines && want_words && tab != 0 && (width | ends | tab) == u64::MAX {
                        let mut lp_c: u64 = linepos;
                        let mut ml_c: u64 = max_line;
                        let mut l_c: u64 = lines;
                        let mut w_c: u64 = words;
                        let mut iw_c: bool = in_word;
                        at = scan_ascii_tabs_lw_cold(
                            s, at, &mut lp_c, &mut ml_c, &mut l_c, &mut w_c, &mut iw_c,
                        );
                        linepos = lp_c;
                        max_line = ml_c;
                        lines = l_c;
                        words = w_c;
                        in_word = iw_c;
                    }
                }
            }
        }
    }
    if want_lines {
        c.lines = sat_add(c.lines, lines);
    }
    c.linepos = linepos;
    c.max_line = max_line;
    c.words = sat_add(c.words, words);
    c.in_word = in_word;
    while at < n {
        let b: u8 = d[at as usize];
        if want_lines && b == b'\n' {
            c.lines = sat_add(c.lines, 1);
        }
        step(c, b, w);
        at = at.wrapping_add(1);
    }
}

/// UTF-8 64-byte paired-`u8x32` max-line counter, optionally fusing `-m` character counts.
/// Kept `@inline(always)` with compile-time-constant `want_chars` so `scan_max_line_utf8_only`
/// compiles identically to the `-L`-only path while `scan_max_line_utf8_all` avoids a second pass.
#[inline(always)]
pub(crate) fn scan_max_line_utf8_only_core(c: &mut Counts, d: &[u8], want_chars: bool) {
    let n: u64 = d.len() as u64;
    let w: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: want_chars,
        max_line: true,
    };
    let mut at: u64 = 0;
    while at < n && c.need > 0 {
        step(c, d[at as usize], w);
        at = at.wrapping_add(1);
    }
    let mut linepos: u64 = c.linepos;
    let mut max_line: u64 = c.max_line;
    let mut chars: u64 = 0;
    let v_nl: U8x32 = U8x32::splat(10);
    let v_fe: U8x32 = U8x32::splat(0xfe);
    let v_12: U8x32 = U8x32::splat(12);
    let v_32: U8x32 = U8x32::splat(32);
    let v_95: U8x32 = U8x32::splat(95);
    let s = &d[..n as usize];
    if s.len() as u64 == n && n >= 64 {
        let mut span_cap: u64 = UTF8_SPAN_MAX;
        let mut bad_streak: u64 = 0;
        let mut valid_until: u64 = 0;
        if n >= 96 {
            let lim: u64 = n.wrapping_sub(96);
            while at <= lim {
                let w7_: &[_; 64] = rt::window(s, at);
                let v0: U8x32 = U8x32::load(w7_, 0);
                let v1: U8x32 = U8x32::load(w7_, 32);
                let e0: M8x32 = v0.eq(v_nl) | (v0 & v_fe).eq(v_12);
                let e1: M8x32 = v1.eq(v_nl) | (v1 & v_fe).eq(v_12);
                let p0: M8x32 = (v0 - v_32).lt(v_95);
                let p1: M8x32 = (v1 - v_32).lt(v_95);
                if ((p0 | e0) & (p1 | e1)).all() {
                    let (lp, ml): (u64, u64) =
                        advance_linepos_ascii(max_line, linepos, mask64_of(e0, e1));
                    linepos = lp;
                    max_line = ml;
                    if want_chars {
                        chars = chars.wrapping_add(64);
                    }
                    at = at.wrapping_add(64);
                    continue;
                }
                if !(v0 | v1).ge(U8x32::splat(128u8)).any() {
                    let ends: u64 = mask64_of(e0, e1);
                    let width: u64 = mask64_of(p0, p1);
                    let tab: u64 = mask64_of(v0.eq(U8x32::splat(9u8)), v1.eq(U8x32::splat(9u8)));
                    let (lp, ml): (u64, u64) =
                        advance_nonprint_ascii(max_line, linepos, width, ends, tab);
                    linepos = lp;
                    max_line = ml;
                    let prev_at: u64 = at;
                    at = at.wrapping_add(64);
                    if tab != 0 && (width | ends | tab) == u64::MAX {
                        let mut lp_c: u64 = linepos;
                        let mut ml_c: u64 = max_line;
                        at = scan_ascii_tabs_only_cold(s, at, &mut lp_c, &mut ml_c);
                        linepos = lp_c;
                        max_line = ml_c;
                    }
                    if want_chars {
                        chars = chars.wrapping_add(at.wrapping_sub(prev_at));
                    }
                    continue;
                }
                if want_chars && chars != 0 {
                    c.chars = sat_add(c.chars, chars);
                    chars = 0;
                }
                let mut lp_c: u64 = linepos;
                let mut ml_c: u64 = max_line;
                let mut cap_c: u64 = span_cap;
                let mut bad_c: u64 = bad_streak;
                let mut vu_c: u64 = valid_until;
                at = if want_chars {
                    scan_max_line_utf8_nonascii_vc_cold(
                        s, at, c, &mut lp_c, &mut ml_c, &mut cap_c, &mut bad_c, &mut vu_c,
                    )
                } else {
                    scan_max_line_utf8_nonascii_v_cold(
                        s, at, c, &mut lp_c, &mut ml_c, &mut cap_c, &mut bad_c, &mut vu_c,
                    )
                };
                linepos = lp_c;
                max_line = ml_c;
                span_cap = cap_c;
                bad_streak = bad_c;
                valid_until = vu_c;
            }
        }
        if at <= n.wrapping_sub(64) {
            if want_chars && chars != 0 {
                c.chars = sat_add(c.chars, chars);
                chars = 0;
            }
            let mut lp_c: u64 = linepos;
            let mut ml_c: u64 = max_line;
            let mut cap_c: u64 = span_cap;
            let mut bad_c: u64 = bad_streak;
            at = if want_chars {
                scan_max_line_utf8_nonascii_chars_cold(
                    s, at, c, &mut lp_c, &mut ml_c, &mut cap_c, &mut bad_c,
                )
            } else {
                scan_max_line_utf8_nonascii_cold(
                    s, at, c, &mut lp_c, &mut ml_c, &mut cap_c, &mut bad_c,
                )
            };
            linepos = lp_c;
            max_line = ml_c;
        }
    }
    if want_chars && chars != 0 {
        c.chars = sat_add(c.chars, chars);
    }
    c.linepos = linepos;
    c.max_line = max_line;
    while at < n {
        step(c, d[at as usize], w);
        at = at.wrapping_add(1);
    }
}

/// UTF-8 64-byte paired-`u8x32` max-line counter for `-L` alone (no `-l`/`-w`/`-m`).
pub(crate) fn scan_max_line_utf8_only(c: &mut Counts, d: &[u8]) {
    scan_max_line_utf8_only_core(c, d, false);
}

/// UTF-8 max-line counter combined with `-l`, `-w`, and/or `-m`. Pure-ASCII chunks take the
/// single-pass single-byte scanner (adding `d.len()` characters when `-m` is set); non-ASCII chunks
/// compose the specialized UTF-8 word/line, character, and max-line scanners over the same chunk,
/// preserving exact `(need, cp, lo, hi)` across chunk boundaries from `scan_max_line_utf8_only`.
pub(crate) fn scan_max_line_utf8_all(c: &mut Counts, d: &[u8], w: Wants) {
    let n: u64 = d.len() as u64;
    if n == 0 {
        return;
    }
    if c.need == 0 && rt::bytes::is_ascii(d) {
        if w.chars {
            c.chars = sat_add(c.chars, n);
        }
        let sw: Wants = Wants {
            lines: w.lines,
            words: w.words,
            bytes: false,
            chars: false,
            max_line: true,
        };
        scan_max_line_single(c, d, sw);
        return;
    }
    if w.words {
        let mut wc: Counts = Counts {
            lines: 0,
            words: 0,
            bytes: 0,
            chars: 0,
            max_line: 0,
            in_word: c.in_word,
            linepos: 0,
            need: c.need,
            cp: c.cp,
            lo: c.lo,
            hi: c.hi,
            enc: c.enc,
        };
        scan_words_utf8(&mut wc, d, w.lines);
        if w.lines {
            c.lines = sat_add(c.lines, wc.lines);
        }
        c.words = sat_add(c.words, wc.words);
        c.in_word = wc.in_word;
    } else if w.lines {
        c.lines = sat_add(c.lines, count_newlines(d));
    }
    if w.chars {
        scan_max_line_utf8_only_core(c, d, true);
    } else {
        scan_max_line_utf8_only(c, d);
    }
}

/// Single-pass `-L` (with or without `-l`/`-w`/`-m`).
pub(crate) fn scan_max_line(c: &mut Counts, d: &[u8], w: Wants) {
    if matches!(c.enc, Encoding::Single) {
        scan_max_line_single(c, d, w);
    } else if !w.lines && !w.words && !w.chars {
        scan_max_line_utf8_only(c, d);
    } else {
        scan_max_line_utf8_all(c, d, w);
    }
}

/// Counts `'\n'` bytes via `std.bytes.count_byte` (4-way `u8x32` batched accumulators, hoisted slice).
#[inline]
pub(crate) fn count_newlines(d: &[u8]) -> u64 {
    rt::bytes::count_byte(d, 10)
}
