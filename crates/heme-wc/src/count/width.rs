//! `apps/bwc/count/width.blood`.
use crate::*;

/// `linepos` and `max_line` after a 64-byte block where every non-end byte is width 1 (no tabs or
/// other controls): avoids all masked popcounts and merges 0- and 1-newline blocks branchlessly.
#[inline(always)]
pub(crate) fn advance_linepos_ascii(max_line: u64, linepos: u64, ends: u64) -> (u64, u64) {
    let first: u64 = ends.trailing_zeros() as u64;
    let span0: u64 = sat_add(linepos, first);
    let mut best: u64 = if ends != 0 && span0 > max_line {
        span0
    } else {
        max_line
    };
    let mut rest: u64 = ends & ends.wrapping_sub(1);
    if rest == 0 {
        return (
            if ends == 0 {
                span0
            } else {
                63u64.wrapping_sub(first)
            },
            best,
        );
    }
    let mut prev: u64 = first;
    while rest != 0 {
        let cur: u64 = rest.trailing_zeros() as u64;
        let span: u64 = cur.wrapping_sub(prev).wrapping_sub(1);
        if span > best {
            best = span;
        }
        prev = cur;
        rest = rest & rest.wrapping_sub(1);
    }
    (63u64.wrapping_sub(prev), best)
}

/// `linepos` and `max_line` after a 64-byte block whose `w1` bits each add one column, whose
/// `w2` bits (zero when no scalar is double width) each add a second, and whose `ends` bits end a
/// line: the longest line before, between and after those ends. Callers guarantee `w1` and `w2`
/// are disjoint from `ends`.
#[inline(always)]
pub(crate) fn advance_linepos(
    max_line: u64,
    linepos: u64,
    w1: u64,
    w2: u64,
    ends: u64,
) -> (u64, u64) {
    let m0: u64 = (ends & 0u64.wrapping_sub(ends)).wrapping_sub(1);
    let mut rest: u64 = ends & ends.wrapping_sub(1);
    let head: u64 = ((w1 & m0).count_ones() as u64).wrapping_add((w2 & m0).count_ones() as u64);
    let span0: u64 = sat_add(linepos, head);
    let mut best: u64 = if ends != 0 && span0 > max_line {
        span0
    } else {
        max_line
    };
    if rest == 0 {
        return (
            if ends == 0 {
                span0
            } else {
                ((w1 & !m0).count_ones() as u64).wrapping_add((w2 & !m0).count_ones() as u64)
            },
            best,
        );
    }
    let mut prev: u64 = ends.trailing_zeros() as u64;
    while rest != 0 {
        let cur: u64 = rest.trailing_zeros() as u64;
        let mask: u64 = 1u64
            .wrapping_shl(cur.wrapping_sub(prev).wrapping_sub(1) as u32)
            .wrapping_sub(1);
        let sh: u64 = prev.wrapping_add(1);
        let span: u64 = ((w1.wrapping_shr(sh as u32) & mask).count_ones() as u64)
            .wrapping_add((w2.wrapping_shr(sh as u32) & mask).count_ones() as u64);
        if span > best {
            best = span;
        }
        prev = cur;
        rest = rest & rest.wrapping_sub(1);
    }
    let tail_sh: u64 = prev.wrapping_add(1);
    (
        (shr(w1, tail_sh).count_ones() as u64).wrapping_add(shr(w2, tail_sh).count_ones() as u64),
        best,
    )
}

/// `linepos` and `max_line` after a 64-byte block holding tabs: each tab advances to the next
/// eight-column stop and each line end closes the line, so a block costs one step per tab and
/// newline instead of one per byte, and the printable run between them is a `popcount`.
#[inline(always)]
pub(crate) fn advance_tabs(
    max_line: u64,
    linepos: u64,
    w1: u64,
    w2: u64,
    ends: u64,
    tab: u64,
) -> (u64, u64) {
    let mut best: u64 = max_line;
    let mut pos: u64 = linepos;
    let mut prev: u64 = 0;
    let mut rest: u64 = ends | tab;
    while rest != 0 {
        let p: u64 = rest.trailing_zeros() as u64;
        let mask: u64 = 1u64
            .wrapping_shl(p.wrapping_sub(prev) as u32)
            .wrapping_sub(1);
        pos = sat_add(
            pos,
            ((w1.wrapping_shr(prev as u32) & mask).count_ones() as u64)
                .wrapping_add((w2.wrapping_shr(prev as u32) & mask).count_ones() as u64),
        );
        if (tab.wrapping_shr(p as u32) & 1) != 0 {
            pos = sat_add(pos, 8u64.wrapping_sub((pos & 7)));
        } else {
            if pos > best {
                best = pos;
            }
            pos = 0;
        }
        prev = p.wrapping_add(1);
        rest = rest & rest.wrapping_sub(1);
    }
    (
        sat_add(
            pos,
            (shr(w1, prev).count_ones() as u64).wrapping_add(shr(w2, prev).count_ones() as u64),
        ),
        best,
    )
}

/// Advances `pos` across `[start, end_excl)` (`start <= end_excl <= 64`) of width-1 printable
/// ASCII and tabs in `lt`, summing consecutive tab gaps `<= 16` via prefix-OR reach masks.
#[inline(always)]
pub(crate) fn advance_tabs_ascii_span(pos: u64, start: u64, end_excl: u64, lt: u64) -> u64 {
    if lt == 0 {
        return sat_add(pos, end_excl.wrapping_sub(start));
    }
    let t0: u64 = lt.trailing_zeros() as u64;
    let p0: u64 = sat_add(pos, t0.wrapping_sub(start));
    let mut cur: u64 = sat_add(p0, 8u64.wrapping_sub((p0 & 7)));
    let lt_rest: u64 = lt & lt.wrapping_sub(1);
    if lt_rest == 0 {
        return sat_add(cur, end_excl.wrapping_sub(t0).wrapping_sub(1));
    }
    let r2: u64 = lt | (lt << 1u64);
    let r4: u64 = r2 | (r2 << 2u64);
    let r8: u64 = r4 | (r4 << 4u64);
    let long1: u64 = lt_rest & !(r8 << 1u64);
    let r16: u64 = r8 | (r8 << 8u64);
    if (long1 & !(r16 << 1u64)) == 0 {
        cur = sat_add(
            cur,
            (lt_rest.count_ones() as u64).wrapping_add(long1.count_ones() as u64) << 3u64,
        );
        let last: u64 = 63u64.wrapping_sub(lt.leading_zeros() as u64);
        return sat_add(cur, end_excl.wrapping_sub(last).wrapping_sub(1));
    }
    let mut prev: u64 = t0.wrapping_add(1);
    let mut rem: u64 = lt_rest;
    while rem != 0 {
        let p: u64 = rem.trailing_zeros() as u64;
        cur = sat_add(cur, p.wrapping_sub(prev));
        cur = sat_add(cur, 8u64.wrapping_sub((cur & 7)));
        prev = p.wrapping_add(1);
        rem = rem & rem.wrapping_sub(1);
    }
    sat_add(cur, end_excl.wrapping_sub(prev))
}

/// Fast `advance_tabs` for 64-byte blocks where `(width | ends | tab) == u64.MAX`.
pub(crate) fn advance_tabs_ascii(max_line: u64, linepos: u64, ends: u64, tab: u64) -> (u64, u64) {
    let mut best: u64 = max_line;
    let mut pos: u64 = linepos;
    let mut start: u64 = 0;
    let mut rest: u64 = ends;
    while rest != 0 {
        let e: u64 = rest.trailing_zeros() as u64;
        let line_mask: u64 = 1u64.wrapping_shl(e as u32).wrapping_sub(1)
            & !1u64.wrapping_shl(start as u32).wrapping_sub(1);
        let end_pos: u64 = advance_tabs_ascii_span(pos, start, e, tab & line_mask);
        if end_pos > best {
            best = end_pos;
        }
        pos = 0;
        start = e.wrapping_add(1);
        rest = rest & rest.wrapping_sub(1);
    }
    if start == 64 {
        return (0, best);
    }
    (
        advance_tabs_ascii_span(
            pos,
            start,
            64,
            tab & !1u64.wrapping_shl(start as u32).wrapping_sub(1),
        ),
        best,
    )
}

/// Advances `(linepos, max_line)` across a 64-byte single-byte block that has at least one tab
/// or non-printing control. Kept as a single non-inlined dispatch so callers' printable-ASCII
/// fast loops keep their exact register layout and zero extra instructions.
#[cold]
pub(crate) fn advance_nonprint_ascii(
    max_line: u64,
    linepos: u64,
    width: u64,
    ends: u64,
    tab: u64,
) -> (u64, u64) {
    if tab == 0 {
        advance_linepos(max_line, linepos, width, 0, ends)
    } else if (width | ends | tab) == u64::MAX {
        advance_tabs_ascii(max_line, linepos, ends, tab)
    } else {
        advance_tabs(max_line, linepos, width, 0, ends, tab)
    }
}

/// Non-saturating `advance_tabs_ascii_span` for callers that prove `pos <= u64.MAX - 8 * (n - start)`.
#[inline(always)]
pub(crate) fn advance_tabs_span_nowrap(pos: u64, start: u64, end_excl: u64, lt: u64) -> u64 {
    if lt == 0 {
        return pos.wrapping_add(end_excl.wrapping_sub(start));
    }
    let t0: u64 = lt.trailing_zeros() as u64;
    let mut cur: u64 = (pos.wrapping_add(t0.wrapping_sub(start)) | 7).wrapping_add(1);
    let lt_rest: u64 = lt & lt.wrapping_sub(1);
    if lt_rest == 0 {
        return cur.wrapping_add(end_excl.wrapping_sub(t0).wrapping_sub(1));
    }
    let r2: u64 = lt | (lt << 1u64);
    let r4: u64 = r2 | (r2 << 2u64);
    let r8: u64 = r4 | (r4 << 4u64);
    let long1: u64 = lt_rest & !(r8 << 1u64);
    let r16: u64 = r8 | (r8 << 8u64);
    if (long1 & !(r16 << 1u64)) == 0 {
        return cur
            .wrapping_add(
                ((lt_rest.count_ones() as u64).wrapping_add(long1.count_ones() as u64) << 3u64),
            )
            .wrapping_add(
                end_excl
                    .wrapping_sub(63u64.wrapping_sub(lt.leading_zeros() as u64))
                    .wrapping_sub(1),
            );
    }
    let mut prev: u64 = t0.wrapping_add(1);
    let mut rem: u64 = lt_rest;
    while rem != 0 {
        let p: u64 = rem.trailing_zeros() as u64;
        cur = (cur.wrapping_add(p.wrapping_sub(prev)) | 7).wrapping_add(1);
        prev = p.wrapping_add(1);
        rem = rem & rem.wrapping_sub(1);
    }
    cur.wrapping_add(end_excl.wrapping_sub(prev))
}

/// Sticky 64-byte loop for printable ASCII + line-ends + tabs when `linepos <= u64.MAX - 8 * (n - start)`.
/// Exits on any non-printable/non-ASCII byte or after 16 consecutive tab-free blocks.
#[inline(always)]
pub(crate) fn scan_ascii_tabs_core(
    s: &[u8],
    start: u64,
    linepos: &mut u64,
    max_line: &mut u64,
    lines: &mut u64,
    words: &mut u64,
    in_word: &mut bool,
    want_lw: bool,
) -> u64 {
    let n: u64 = s.len() as u64;
    if n < 64 || start > n.wrapping_sub(64) {
        return start;
    }
    let rem_n: u64 = n.wrapping_sub(start);
    if rem_n > (u64::MAX >> 3u64) || *linepos > u64::MAX.wrapping_sub((rem_n << 3u64)) {
        return start;
    }
    let lim: u64 = n.wrapping_sub(64);
    let mut at: u64 = start;
    let mut lp: u64 = *linepos;
    let mut ml: u64 = *max_line;
    let mut dl: u64 = *lines;
    let mut dw: u64 = *words;
    let mut pw: u64 = if *in_word { 1 } else { 0 };
    let mut clean: u64 = 0;
    let v_nl: U8x32 = U8x32::splat(10);
    let v_fe: U8x32 = U8x32::splat(0xfe);
    let v_12: U8x32 = U8x32::splat(12);
    let v_32: U8x32 = U8x32::splat(32);
    let v_95: U8x32 = U8x32::splat(95);
    let v_tab: U8x32 = U8x32::splat(9);
    let ws_lut: U8x32 = ascii_ws_lut();
    let v_0f: U8x32 = U8x32::splat(0x0f);
    while at <= lim {
        let w0_: &[_; 64] = rt::window(s, at);
        let v0: U8x32 = U8x32::load(w0_, 0);
        let v1: U8x32 = U8x32::load(w0_, 32);
        let nl0: M8x32 = v0.eq(v_nl);
        let nl1: M8x32 = v1.eq(v_nl);
        let e0: M8x32 = nl0 | (v0 & v_fe).eq(v_12);
        let e1: M8x32 = nl1 | (v1 & v_fe).eq(v_12);
        let p0: M8x32 = (v0 - v_32).lt(v_95);
        let p1: M8x32 = (v1 - v_32).lt(v_95);
        let t0: M8x32 = v0.eq(v_tab);
        let t1: M8x32 = v1.eq(v_tab);
        if !((p0 | e0 | t0) & (p1 | e1 | t1)).all() {
            break;
        }
        let ends: u64 = mask64_of(e0, e1);
        let tab: u64 = mask64_of(t0, t1);
        if want_lw {
            if ends != 0 {
                dl = dl.wrapping_add(mask64_of(nl0, nl1).count_ones() as u64);
            }
            let white: u64 = mask64_of(
                ws_lut.swizzle(v0 & v_0f).eq(v0),
                ws_lut.swizzle(v1 & v_0f).eq(v1),
            );
            let (sw, npw): (u64, u64) = count_word_starts(!white, 64, pw);
            dw = dw.wrapping_add(sw);
            pw = npw;
        }
        if tab == 0 {
            let (nlp, nml): (u64, u64) = advance_linepos_ascii(ml, lp, ends);
            lp = nlp;
            ml = nml;
            clean = clean.wrapping_add(1);
            at = at.wrapping_add(64);
            if clean == 16 {
                break;
            }
        } else {
            let mut st: u64 = 0;
            let mut rest: u64 = ends;
            while rest != 0 {
                let e: u64 = rest.trailing_zeros() as u64;
                let ep: u64 = advance_tabs_span_nowrap(
                    lp,
                    st,
                    e,
                    tab & 1u64.wrapping_shl(e as u32).wrapping_sub(1)
                        & !1u64.wrapping_shl(st as u32).wrapping_sub(1),
                );
                if ep > ml {
                    ml = ep;
                }
                lp = 0;
                st = e.wrapping_add(1);
                rest = rest & rest.wrapping_sub(1);
            }
            if st < 64 {
                lp = advance_tabs_span_nowrap(
                    lp,
                    st,
                    64,
                    tab & !1u64.wrapping_shl(st as u32).wrapping_sub(1),
                );
            }
            clean = 0;
            at = at.wrapping_add(64);
        }
    }
    *linepos = lp;
    *max_line = ml;
    *lines = dl;
    *words = dw;
    *in_word = pw != 0;
    at
}

pub(crate) fn scan_ascii_tabs_only(
    s: &[u8],
    start: u64,
    linepos: &mut u64,
    max_line: &mut u64,
) -> u64 {
    let mut dl: u64 = 0;
    let mut dw: u64 = 0;
    let mut iw: bool = false;
    scan_ascii_tabs_core(
        s, start, linepos, max_line, &mut dl, &mut dw, &mut iw, false,
    )
}

pub(crate) fn scan_ascii_tabs_lw(
    s: &[u8],
    start: u64,
    linepos: &mut u64,
    max_line: &mut u64,
    lines: &mut u64,
    words: &mut u64,
    in_word: &mut bool,
) -> u64 {
    scan_ascii_tabs_core(s, start, linepos, max_line, lines, words, in_word, true)
}

#[cold]
pub(crate) fn scan_ascii_tabs_only_cold(
    s: &[u8],
    start: u64,
    linepos: &mut u64,
    max_line: &mut u64,
) -> u64 {
    scan_ascii_tabs_only(s, start, linepos, max_line)
}

#[cold]
pub(crate) fn scan_ascii_tabs_lw_cold(
    s: &[u8],
    start: u64,
    linepos: &mut u64,
    max_line: &mut u64,
    lines: &mut u64,
    words: &mut u64,
    in_word: &mut bool,
) -> u64 {
    scan_ascii_tabs_lw(s, start, linepos, max_line, lines, words, in_word)
}

/// Advances `(linepos, max_line)` across a 64-byte ASCII or single-byte block given its
/// precomputed line-end mask `ends` (`\n`, `\x0c`, `\r`). Printable ASCII (`0x20..=0x7e`) adds
/// one column, `\t` advances to the next 8-column stop, and other controls (including `\x0b`
/// and `\x7f`) and high bytes contribute zero width without ending the line.
#[inline(always)]
pub(crate) fn advance_linepos_ascii_block(
    max_line: u64,
    linepos: u64,
    v0: U8x32,
    v1: U8x32,
    v_32: U8x32,
    v_95: U8x32,
    ends: u64,
) -> (u64, u64) {
    let width: u64 = mask64_of((v0 - v_32).lt(v_95), (v1 - v_32).lt(v_95));
    if (width | ends) == u64::MAX {
        return advance_linepos_ascii(max_line, linepos, ends);
    }
    advance_nonprint_ascii(
        max_line,
        linepos,
        width,
        ends,
        mask64_of(v0.eq(U8x32::splat(9u8)), v1.eq(U8x32::splat(9u8))),
    )
}

/// Packs 64 consecutive scalars starting at `base` into a bitmask whose bit `i` is `1` iff
/// `char_width(base + i, Encoding.Utf8) == target`.
pub(crate) const fn width_mask64(base: u32, target: u64) -> u64 {
    let mut mask: u64 = 0;
    let mut i: u32 = 0;
    while i < 64 {
        if char_width(base.wrapping_add(i), Encoding::Utf8) == target {
            mask |= 1u64.wrapping_shl(i as u64 as u32);
        }
        i = i.wrapping_add(1);
    }
    mask
}

/// Builds a 4-word width mask table starting at `base` from `char_width`.
pub(crate) const fn width_mask_table_4(base: u32, target: u64) -> [u64; 4] {
    let mut out: [u64; 4] = [0u64; 4];
    let mut cur: u32 = base;
    let mut i_next__: u64 = 0;
    while i_next__ < 4u64 {
        let i = i_next__;
        i_next__ += 1;

        out[i as usize] = width_mask64(cur, target);
        cur = cur.wrapping_add(64);
    }
    out
}

/// Builds a 7-word width mask table starting at `base` from `char_width`.
pub(crate) const fn width_mask_table_7(base: u32, target: u64) -> [u64; 7] {
    let mut out: [u64; 7] = [0u64; 7];
    let mut cur: u32 = base;
    let mut i_next__: u64 = 0;
    while i_next__ < 7u64 {
        let i = i_next__;
        i_next__ += 1;

        out[i as usize] = width_mask64(cur, target);
        cur = cur.wrapping_add(64);
    }
    out
}

/// Builds a 30-word width mask table starting at `base` from `char_width`.
pub(crate) const fn width_mask_table_30(base: u32, target: u64) -> [u64; 30] {
    let mut out: [u64; 30] = [0u64; 30];
    let mut cur: u32 = base;
    let mut i_next__: u64 = 0;
    while i_next__ < 30u64 {
        let i = i_next__;
        i_next__ += 1;

        out[i as usize] = width_mask64(cur, target);
        cur = cur.wrapping_add(64);
    }
    out
}

/// Builds a 32-word width mask table starting at `base` from `char_width`.
pub(crate) const fn width_mask_table_32(base: u32, target: u64) -> [u64; 32] {
    let mut out: [u64; 32] = [0u64; 32];
    let mut cur: u32 = base;
    let mut i_next__: u64 = 0;
    while i_next__ < 32u64 {
        let i = i_next__;
        i_next__ += 1;

        out[i as usize] = width_mask64(cur, target);
        cur = cur.wrapping_add(64);
    }
    out
}

/// Zero-width bitmasks for `U+0900..=U+097F` (Devanagari; every other codepoint in range has width 1),
/// generated at compile time from `char_width`.
pub(crate) const DEV_W0_0: u64 = width_mask64(0x0900, 0);

pub(crate) const DEV_W0_1: u64 = width_mask64(0x0940, 0);

/// Zero-width bitmasks for `U+0080..=U+07FF` (indexed by `(cp >> 6) - 2`; all others have width 1),
/// generated at compile time from `char_width`.
pub(crate) const LAT_W0: [u64; 30] = width_mask_table_30(0x0080, 0);

/// Width-2 and width-0 bitmasks for `U+3000..=U+30FF` (CJK punctuation, Hiragana, Katakana),
/// generated at compile time from `char_width`.
pub(crate) const KANA_W2: [u64; 4] = width_mask_table_4(0x3000, 2);

pub(crate) const KANA_W0: [u64; 4] = width_mask_table_4(0x3000, 0);

/// Width-2 bitmasks for `U+1F300..=U+1FAFF` (emoji blocks; all other codepoints in range have width 1),
/// generated at compile time from `char_width`.
pub(crate) const EMO_W2: [u64; 32] = width_mask_table_32(0x1f300, 2);

/// Width-2 bitmasks for `U+2600..=U+27BF` (Misc Symbols & Dingbats; all others in range have width 1),
/// generated at compile time from `char_width`.
pub(crate) const SYM_W2: [u64; 7] = width_mask_table_7(0x2600, 2);

/// Cold lookup tables and `char_width` fallback for non-trivial Unicode scalars outside the
/// inline fast path of `fast_utf8_width`. Kept `@cold` so `std.text.char_width` / `grapheme_entry`
/// never inline into the hot 64-byte SIMD loops of `scan_max_line_utf8_only`/`all`.
#[cold]
pub(crate) const fn utf8_width_tables(cp: u32) -> u64 {
    if cp < 0x0800 {
        if cp < 0x0080 {
            return if cp >= 32 && cp < 127 { 1 } else { 0 };
        }
        let idx: u64 = (cp >> 6).wrapping_sub(2) as u64;
        let bit: u64 = (cp & 63) as u64;
        return if (LAT_W0[idx as usize].wrapping_shr(bit as u32) & 1) != 0 {
            0
        } else {
            1
        };
    }
    if cp.wrapping_sub(0x0900) < 0x0080 {
        let word: u64 = if cp < 0x0940 { DEV_W0_0 } else { DEV_W0_1 };
        return if (word.wrapping_shr((cp & 63) as u64 as u32) & 1) != 0 {
            0
        } else {
            1
        };
    }
    if cp.wrapping_sub(0x3000) < 0x0100 {
        let idx: u64 = (cp.wrapping_sub(0x3000) >> 6) as u64;
        let bit: u64 = (cp & 63) as u64;
        if (KANA_W2[idx as usize].wrapping_shr(bit as u32) & 1) != 0 {
            return 2;
        }
        return if (KANA_W0[idx as usize].wrapping_shr(bit as u32) & 1) != 0 {
            0
        } else {
            1
        };
    }
    if cp.wrapping_sub(0x2000) < 0x0070 {
        if (cp >= 0x200b && cp <= 0x200f) || (cp >= 0x2028 && cp <= 0x202e) || cp >= 0x2060 {
            return 0;
        }
        return 1;
    }
    if cp.wrapping_sub(0x2070) < 0x0060 || cp.wrapping_sub(0x2100) < 0x0200 {
        return 1;
    }
    if cp.wrapping_sub(0x2600) < 0x01c0 {
        let idx: u64 = (cp.wrapping_sub(0x2600) >> 6) as u64;
        let bit: u64 = (cp & 63) as u64;
        return 1u64.wrapping_add((SYM_W2[idx as usize].wrapping_shr(bit as u32) & 1));
    }
    if cp.wrapping_sub(0x1f300) < 0x0800 {
        let idx: u64 = (cp.wrapping_sub(0x1f300) >> 6) as u64;
        let bit: u64 = (cp & 63) as u64;
        return 1u64.wrapping_add((EMO_W2[idx as usize].wrapping_shr(bit as u32) & 1));
    }
    if cp >= 1114112 {
        return 0;
    }
    char_width(cp, Encoding::Utf8)
}

/// Fast inline display width matching `char_width(cp, Encoding.Utf8)` across all scalars.
/// Handles ASCII, Latin-1/Extended (`U+0080..=U+02FF`), common CJK, Hangul, Fullwidth, variation
/// selectors, and out-of-range values inline; delegates table-backed and rare ranges to the
/// `@cold` `utf8_width_tables` helper to keep caller frames small.
#[inline(always)]
pub(crate) const fn fast_utf8_width(cp: u32) -> u64 {
    if cp < 0x0300 {
        if cp < 0x0080 {
            return if cp >= 32 && cp < 127 { 1 } else { 0 };
        }
        return if cp >= 0x00a0 { 1 } else { 0 };
    }
    if cp.wrapping_sub(0x4000) < 0x6000 {
        return 2;
    }
    if cp.wrapping_sub(0xac00) <= (0xd7a3 - 0xac00) || cp.wrapping_sub(0xff01) <= (0xff60 - 0xff01)
    {
        return 2;
    }
    if cp.wrapping_sub(0xfe00) < 0x0010 {
        return 0;
    }
    if cp >= 1114112 {
        return 0;
    }
    utf8_width_tables(cp)
}

/// Tight local-register UTF-8 scalar walker for invalid blocks when `-L` is requested.
/// Advances at least to `stop` and drains any pending scalar through `d.len()`, updating `c` once.
#[cold]
pub(crate) fn walk_utf8_max_line_scalar(
    d: &[u8],
    start: u64,
    stop: u64,
    w: Wants,
    c: &mut Counts,
) -> u64 {
    let n: u64 = d.len() as u64;
    let mut at: u64 = start;
    let want_lines: bool = w.lines;
    let want_words: bool = w.words;
    let want_chars: bool = w.chars;
    let mut lines: u64 = 0;
    let mut words: u64 = 0;
    let mut chars: u64 = 0;
    let mut linepos: u64 = c.linepos;
    let mut max_line: u64 = c.max_line;
    let mut in_word: bool = c.in_word;
    let mut need: u8 = c.need;
    let mut cp: u32 = c.cp;
    let mut lo: u8 = if need == 0 { 128 } else { c.lo };
    let mut hi: u8 = if need == 0 { 191 } else { c.hi };
    while at < n && (at < stop || need > 0) {
        let b: u8 = d[at as usize];
        at = at.wrapping_add(1);
        if b < 128 {
            if need > 0 {
                need = 0;
                cp = 0;
                lo = 128;
                hi = 191;
                if want_words && !in_word {
                    words = words.wrapping_add(1);
                    in_word = true;
                }
            }
            if want_chars {
                chars = chars.wrapping_add(1);
            }
            if b >= 32 && b < 127 {
                linepos = sat_add(linepos, 1);
                if want_words {
                    if b == 32 {
                        in_word = false;
                    } else if !in_word {
                        words = words.wrapping_add(1);
                        in_word = true;
                    }
                }
            } else if b == 10 || b == 12 || b == 13 {
                if want_lines && b == 10 {
                    lines = lines.wrapping_add(1);
                }
                if linepos > max_line {
                    max_line = linepos;
                }
                linepos = 0;
                if want_words {
                    in_word = false;
                }
            } else if b == 9 {
                linepos = sat_add(linepos, 8u64.wrapping_sub((linepos & 7)));
                if want_words {
                    in_word = false;
                }
            } else if want_words {
                if b == 11 {
                    in_word = false;
                } else if !in_word {
                    words = words.wrapping_add(1);
                    in_word = true;
                }
            }
        } else if need > 0 {
            if (b & 192) == 128 && b >= lo && b <= hi {
                cp = (cp << 6) | (b & 63) as u32;
                need = need.wrapping_sub(1);
                lo = 128;
                hi = 191;
                if need == 0 {
                    if want_chars {
                        chars = chars.wrapping_add(1);
                    }
                    linepos = sat_add(linepos, fast_utf8_width(cp));
                    if want_words {
                        if is_word_space(cp) {
                            in_word = false;
                        } else if !in_word {
                            words = words.wrapping_add(1);
                            in_word = true;
                        }
                    }
                }
            } else {
                need = 0;
                cp = 0;
                lo = 128;
                hi = 191;
                if want_words && !in_word {
                    words = words.wrapping_add(1);
                    in_word = true;
                }
                start_utf8_lead(b, &mut need, &mut cp, &mut lo, &mut hi);
            }
        } else {
            start_utf8_lead(b, &mut need, &mut cp, &mut lo, &mut hi);
            if need == 0 && want_words && !in_word {
                words = words.wrapping_add(1);
                in_word = true;
            }
        }
    }
    if want_lines {
        c.lines = sat_add(c.lines, lines);
    }
    c.words = sat_add(c.words, words);
    c.chars = sat_add(c.chars, chars);
    c.linepos = linepos;
    c.max_line = max_line;
    c.in_word = in_word;
    c.need = need;
    c.cp = cp;
    c.lo = if need == 0 { 128 } else { lo };
    c.hi = if need == 0 { 191 } else { hi };
    at
}

/// Shared 2-swizzle nibble-table classifier for UTF-8 lead bytes: sets `w1`/`w2` for leads
/// proven uniformly width-1, width-2, or width-0 (with no word spaces or controls) and returns
/// the remaining `hard` lead bitmask.
#[inline(always)]
pub(crate) fn classify_utf8_leads_64(
    v0: U8x32,
    v1: U8x32,
    leads: u64,
    w1: &mut u64,
    w2: &mut u64,
) -> u64 {
    let t_hi: U8x32 = U8x32::from_array([
        0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x00, 0x00, 0x00, 0x00, 0x21, 0x02, 0x14,
        0x08, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x00, 0x00, 0x00, 0x00, 0x21, 0x02,
        0x14, 0x08,
    ]);
    let t_lo: U8x32 = U8x32::from_array([
        0x82, 0x8a, 0x88, 0x83, 0x9b, 0x93, 0x91, 0x91, 0x91, 0x91, 0x83, 0x91, 0xb0, 0x80, 0x85,
        0x81, 0x82, 0x8a, 0x88, 0x83, 0x9b, 0x93, 0x91, 0x91, 0x91, 0x91, 0x83, 0x91, 0xb0, 0x80,
        0x85, 0x81,
    ]);
    let v_0f: U8x32 = U8x32::splat(0x0f);
    let cls0: U8x32 = t_hi.swizzle(v0.shr::<4>()) & t_lo.swizzle(v0 & v_0f);
    let cls1: U8x32 = t_hi.swizzle(v1.shr::<4>()) & t_lo.swizzle(v1 & v_0f);
    let v_zero: U8x32 = U8x32::splat(0);
    let v_10: U8x32 = U8x32::splat(0x10);
    let v_20: U8x32 = U8x32::splat(0x20);
    let fast_any: u64 = mask64_of(!cls0.eq(v_zero), !cls1.eq(v_zero));
    let w2_fast: u64 = mask64_of(!(cls0 & v_10).eq(v_zero), !(cls1 & v_10).eq(v_zero)) & leads;
    let w0_fast: u64 = mask64_of(!(cls0 & v_20).eq(v_zero), !(cls1 & v_20).eq(v_zero)) & leads;
    *w1 = *w1 | (leads & !w0_fast);
    *w2 = *w2 | w2_fast;
    leads & !fast_any
}

/// Packed two-stage UTF-8 display-width table generated at compile time from `char_width` /
/// `fast_utf8_width` (single source of truth):
/// - `0..16384` (`256 * 64`): row entries encoding width as `0` (width 0), `1` (width 1), `3`
///   (width 2), so `w1 |= (enc & 1) << p` and `w2 |= (enc >> 1) << p` with zero branches.
///   Slots `0`, `1`, `2` are uniform all-0, all-1, and all-3 rows; slots `3..` hold the mixed
///   64-codepoint rows of `U+0800..=U+FFFF` and `U+1F000..=U+1FFFF`.
/// - `16384..20480` (`64 * 64`): `pair_slot[((b0 & 63) << 6) | (b1 & 63)]` for all 2-byte and
///   3-byte UTF-8 leads `0xC2..=0xEF` (2-byte leads map to uniform slots `0`, `1`, or `2`, so
///   indexing `rows` with `b2 & 63` is branchless and identical for any `b2`).
/// - `20480..20544` (`64`): `f09f_slot[b2 & 63]` for `U+1F000..=U+1FFFF` (`0xF0 0x9F b2 b3`).
pub(crate) const WIDTH_PAIR_OFF: u64 = 16384;

pub(crate) const WIDTH_F09F_OFF: u64 = 20480;

#[inline(always)]
pub(crate) const fn encode_width_bits(cw: u64) -> u8 {
    if cw == 2 {
        3
    } else if cw == 1 {
        1
    } else {
        0
    }
}

pub(crate) const fn build_width_data() -> [u8; 20544] {
    let mut out: [u8; 20544] = [0u8; 20544];
    let mut i_next__: u64 = 0u64;
    while i_next__ < 64 {
        let i = i_next__;
        i_next__ += 1;

        out[64u64.wrapping_add(i) as usize] = 1;
        out[128u64.wrapping_add(i) as usize] = 3;
    }
    let mut next_slot: u64 = 3;
    // 2-byte UTF-8: b0 in 0xC2..=0xDF, b1 in 0x80..=0xBF -> U+0080..=U+07FF.
    let mut b0_next__: u64 = 0xc2u64;
    while b0_next__ < 0xe0 {
        let b0 = b0_next__;
        b0_next__ += 1;

        let hi: u64 = (b0 & 63) << 6u64;
        let mut lo_next__: u64 = 0u64;
        while lo_next__ < 64 {
            let lo = lo_next__;
            lo_next__ += 1;

            let cp: u32 = (((b0 & 31) << 6u64) | lo) as u32;
            let cw: u64 = fast_utf8_width(cp);
            out[WIDTH_PAIR_OFF.wrapping_add(hi).wrapping_add(lo) as usize] = if cw == 2 {
                2
            } else if cw == 1 {
                1
            } else {
                0
            };
        }
    }
    // 3-byte UTF-8: b0 in 0xE0..=0xEF, b1 in 0x80..=0xBF -> U+0800..=U+FFFF (excluding surrogates).
    let mut b0_next__: u64 = 0xe0u64;
    while b0_next__ < 0xf0 {
        let b0 = b0_next__;
        b0_next__ += 1;

        let hi: u64 = (b0 & 63) << 6u64;
        let mut lo_next__: u64 = 0u64;
        while lo_next__ < 64 {
            let lo = lo_next__;
            lo_next__ += 1;

            let b1: u64 = 0x80u64.wrapping_add(lo);
            if (b0 == 0xe0 && b1 < 0xa0) || (b0 == 0xed && b1 >= 0xa0) {
                continue;
            }
            let base: u32 = (((b0 & 15) << 12u64) | (lo << 6u64)) as u32;
            let w0: u64 = fast_utf8_width(base);
            let mut uniform: bool = true;
            let mut k_next__: u32 = 1u32;
            while k_next__ < 64 {
                let k = k_next__;
                k_next__ += 1;

                if fast_utf8_width(base.wrapping_add(k)) != w0 {
                    uniform = false;
                    break;
                }
            }
            if uniform {
                out[WIDTH_PAIR_OFF.wrapping_add(hi).wrapping_add(lo) as usize] = if w0 == 2 {
                    2
                } else if w0 == 1 {
                    1
                } else {
                    0
                };
            } else {
                // `slot` is stored in a `u8` (0..=2 reserved for uniform rows; 3..=255 for mixed).
                // Exceeding 253 mixed rows traps at const-eval instead of silently writing slot 0.
                assert!(next_slot < 256);
                let row_off: u64 = next_slot << 6u64;
                let mut k_next__: u64 = 0u64;
                while k_next__ < 64 {
                    let k = k_next__;
                    k_next__ += 1;

                    out[row_off.wrapping_add(k) as usize] =
                        encode_width_bits(fast_utf8_width(base.wrapping_add(k as u32)));
                }
                out[WIDTH_PAIR_OFF.wrapping_add(hi).wrapping_add(lo) as usize] = next_slot as u8;
                next_slot = next_slot.wrapping_add(1);
            }
        }
    }
    // 4-byte emoji block: 0xF0 0x9F b2 b3 -> U+1F000..=U+1FFFF.
    let mut lo_next__: u64 = 0u64;
    while lo_next__ < 64 {
        let lo = lo_next__;
        lo_next__ += 1;

        let base: u32 = 0x1f000u32.wrapping_add(((lo as u32) << 6u32));
        let w0: u64 = fast_utf8_width(base);
        let mut uniform: bool = true;
        let mut k_next__: u32 = 1u32;
        while k_next__ < 64 {
            let k = k_next__;
            k_next__ += 1;

            if fast_utf8_width(base.wrapping_add(k)) != w0 {
                uniform = false;
                break;
            }
        }
        if uniform {
            out[WIDTH_F09F_OFF.wrapping_add(lo) as usize] = if w0 == 2 {
                2
            } else if w0 == 1 {
                1
            } else {
                0
            };
        } else {
            assert!(next_slot < 256);
            let row_off: u64 = next_slot << 6u64;
            let mut k_next__: u64 = 0u64;
            while k_next__ < 64 {
                let k = k_next__;
                k_next__ += 1;

                out[row_off.wrapping_add(k) as usize] =
                    encode_width_bits(fast_utf8_width(base.wrapping_add(k as u32)));
            }
            out[WIDTH_F09F_OFF.wrapping_add(lo) as usize] = next_slot as u8;
            next_slot = next_slot.wrapping_add(1);
        }
    }
    out
}

pub(crate) const WIDTH_DATA: [u8; 20544] = build_width_data();

/// Branchless lookup of the encoded display width (`0` = 0, `1` = 1, `3` = 2) for a validated
/// 2- or 3-byte UTF-8 sequence starting at little-endian word `w` (`b0 = w & 0xff`).
#[inline(always)]
pub(crate) fn lookup_width_bmp_enc(w: u32) -> u64 {
    let b0: u64 = (w & 0x3f) as u64;
    let b1: u64 = ((w >> 8u32) & 0x3f) as u64;
    let b2: u64 = ((w >> 16u32) & 0x3f) as u64;
    let slot: u64 = WIDTH_DATA[WIDTH_PAIR_OFF.wrapping_add(((b0 << 6u64) | b1)) as usize] as u64;
    WIDTH_DATA[((slot << 6u64) | b2) as usize] as u64
}

/// Cold encoded-width fallback for 4-byte UTF-8 sequences outside `U+1F000..=U+1FFFF` (`F0 9F`).
#[cold]
pub(crate) fn lookup_width_nonbmp_cold(w: u32) -> u64 {
    let cp: u32 = ((w & 7) << 18u32)
        | (((w >> 8u32) & 0x3f) << 12u32)
        | (((w >> 16u32) & 0x3f) << 6u32)
        | ((w >> 24u32) & 0x3f);
    encode_width_bits(fast_utf8_width(cp)) as u64
}

/// Stage-2 (3x6 nibble-LUT) classifier for validated `(b0, b1, b2)` triples left unresolved by
/// `classify_utf8_leads_64` (invoked only inside `resolve_hard_max_line64`, so uniform Latin,
/// Greek, Cyrillic, and Han `E4..=E9`/`EB..=EC` blocks never pay for it). Exhaustively verified
/// against `WIDTH_DATA` and `fast_utf8_width` across all 2-, 3-, and 4-byte RFC 3629 sequences:
/// - `WS2_*`: bits `0..=5` w1 (`C2 Ax/Bx`, `D2/D7/D8/DD Ax/Bx`, `D2/D7/DD/DE/DF 9x`, `D9 80..=8A`,
///   Devanagari `E0 A4 9x..=Bx` excl. `xA`/`xC`, `E2 8x 9x/Bx`), bits `6..=7` w0
///   (`E0 A5 81..=88`/`8D`, `E2 80 8B..=8E`/`AB..=AE`).
/// - `WS3_*`: bits `0..=7` w2 (Hiragana/Katakana/CJK `E3 80..=83`/`85`/`89..=8F`/`Bx`, Hangul
///   `EA Bx`/`ED 80..=8D`/`90..=9D`, fullwidth `EF BC 9x..=Bx`).
/// - `WS4_*`: bits `0..=4` w1 (`E2 80 80..=87`/`A0..=A7`, `E2 98 8x`/`Ax`/`Bx`, `E2 9D Ax`/`Bx`,
///   `E2 98 9x` excl. `94`/`95`, `E0 A4 83..=8F`), bits `5..=6` w2 (uniform emoji
///   `F0 9F {92,98,9A} xx`, fullwidth `EF BC/BD 81..=8F`), bit `7` w0 (`EF B8 80..=8F` VS1..16).
pub(crate) const WS2_H0: [u8; 32] = rt::bytes::repeat_lut16_to_32([
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x0e, 0xf0, 0x00,
]);

pub(crate) const WS2_L0: [u8; 32] = rt::bytes::repeat_lut16_to_32([
    0x50, 0x00, 0xa7, 0x00, 0x00, 0x00, 0x00, 0x06, 0x02, 0x08, 0x00, 0x00, 0x00, 0x06, 0x04, 0x04,
]);

pub(crate) const WS2_H1: [u8; 32] = rt::bytes::repeat_lut16_to_32([
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xa8, 0x04, 0x53, 0x03, 0x00, 0x00, 0x00, 0x00,
]);

pub(crate) const WS2_L1: [u8; 32] = rt::bytes::repeat_lut16_to_32([
    0xaf, 0x2f, 0x2f, 0x0f, 0x3f, 0x6f, 0x2f, 0x2f, 0x2f, 0x2f, 0x2f, 0x27, 0x07, 0x27, 0x27, 0x07,
]);

pub(crate) const WS2_H2: [u8; 32] = rt::bytes::repeat_lut16_to_32([
    0x0f, 0x0f, 0x0f, 0x0f, 0x0f, 0x0f, 0x0f, 0x0f, 0xcf, 0x3f, 0x9f, 0x3f, 0x0f, 0x0f, 0x0f, 0x0f,
]);

pub(crate) const WS2_L2: [u8; 32] = rt::bytes::repeat_lut16_to_32([
    0x3f, 0x7f, 0x7f, 0x7f, 0x7f, 0x7f, 0x7f, 0x7f, 0x7f, 0x3f, 0x2f, 0xbf, 0xaf, 0xff, 0xbf, 0x3f,
]);

pub(crate) const WS3_H0: [u8; 32] = rt::bytes::repeat_lut16_to_32([
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0x00,
]);

pub(crate) const WS3_L0: [u8; 32] = rt::bytes::repeat_lut16_to_32([
    0x00, 0x00, 0x00, 0x9f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x80, 0x00, 0x00, 0x40, 0x00, 0x20,
]);

pub(crate) const WS3_H1: [u8; 32] = rt::bytes::repeat_lut16_to_32([
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x5f, 0x40, 0x00, 0xa0, 0x00, 0x00, 0x00, 0x00,
]);

pub(crate) const WS3_L1: [u8; 32] = rt::bytes::repeat_lut16_to_32([
    0xc5, 0xce, 0xd3, 0xc7, 0xc0, 0xc7, 0xc0, 0xc0, 0xc0, 0xc7, 0xc7, 0xc7, 0xe7, 0xc7, 0x87, 0x87,
]);

pub(crate) const WS3_H2: [u8; 32] = rt::bytes::repeat_lut16_to_32([
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xc9, 0xf4, 0xe2, 0xe2, 0x00, 0x00, 0x00, 0x00,
]);

pub(crate) const WS3_L2: [u8; 32] = rt::bytes::repeat_lut16_to_32([
    0xf7, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xef, 0xef, 0xef, 0xef, 0xff, 0xff, 0xff, 0xff, 0xff,
]);

pub(crate) const WS4_H0: [u8; 32] = rt::bytes::repeat_lut16_to_32([
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xdf, 0x20,
]);

pub(crate) const WS4_L0: [u8; 32] = rt::bytes::repeat_lut16_to_32([
    0x30, 0x00, 0x0f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xc0,
]);

pub(crate) const WS4_H1: [u8; 32] = rt::bytes::repeat_lut16_to_32([
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x2e, 0x10, 0xc0, 0x00, 0x00, 0x00, 0x00,
]);

pub(crate) const WS4_L1: [u8; 32] = rt::bytes::repeat_lut16_to_32([
    0x07, 0x06, 0x06, 0x06, 0x16, 0x06, 0x06, 0x00, 0x8e, 0x00, 0x00, 0x00, 0x40, 0x44, 0x00, 0x26,
]);

pub(crate) const WS4_H2: [u8; 32] = rt::bytes::repeat_lut16_to_32([
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xd3, 0x28, 0x07, 0x06, 0x00, 0x00, 0x00, 0x00,
]);

pub(crate) const WS4_L2: [u8; 32] = rt::bytes::repeat_lut16_to_32([
    0x8f, 0xcf, 0xef, 0xdf, 0xd7, 0xd7, 0xdf, 0xdf, 0xfe, 0xde, 0xfe, 0xde, 0xde, 0xde, 0xde, 0xde,
]);

/// Evaluates `WS2`/`WS3`/`WS4` across 32 `(b0, b1, b2)` lanes using 3 `bitmask()` extractions.
#[inline(always)]
pub(crate) fn classify_utf8_ext_32(b0: U8x32, b1: U8x32, b2: U8x32) -> (u32, u32, u32) {
    let v_0f: U8x32 = U8x32::splat(0x0f);
    let h0: U8x32 = b0.shr::<4>();
    let l0: U8x32 = b0 & v_0f;
    let h1: U8x32 = b1.shr::<4>();
    let l1: U8x32 = b1 & v_0f;
    let h2: U8x32 = b2.shr::<4>();
    let l2: U8x32 = b2 & v_0f;
    let c2: U8x32 = U8x32::from_array(WS2_H0).swizzle(h0)
        & U8x32::from_array(WS2_L0).swizzle(l0)
        & U8x32::from_array(WS2_H1).swizzle(h1)
        & U8x32::from_array(WS2_L1).swizzle(l1)
        & U8x32::from_array(WS2_H2).swizzle(h2)
        & U8x32::from_array(WS2_L2).swizzle(l2);
    let c3: U8x32 = U8x32::from_array(WS3_H0).swizzle(h0)
        & U8x32::from_array(WS3_L0).swizzle(l0)
        & U8x32::from_array(WS3_H1).swizzle(h1)
        & U8x32::from_array(WS3_L1).swizzle(l1)
        & U8x32::from_array(WS3_H2).swizzle(h2)
        & U8x32::from_array(WS3_L2).swizzle(l2);
    let c4: U8x32 = U8x32::from_array(WS4_H0).swizzle(h0)
        & U8x32::from_array(WS4_L0).swizzle(l0)
        & U8x32::from_array(WS4_H1).swizzle(h1)
        & U8x32::from_array(WS4_L1).swizzle(l1)
        & U8x32::from_array(WS4_H2).swizzle(h2)
        & U8x32::from_array(WS4_L2).swizzle(l2);
    let v_zero: U8x32 = U8x32::splat(0);
    let v_60: U8x32 = U8x32::splat(0x60);
    let v_80: U8x32 = U8x32::splat(0x80);
    let m_any: u32 = (!(c2 | c3 | c4).eq(v_zero)).bitmask();
    let m_w0: u32 = ((c2 | (c2 + c2)) | c4).ge(v_80).bitmask();
    let m_w2: u32 = (!(c3 | (c4 & v_60)).eq(v_zero)).bitmask();
    (m_any, m_any & !m_w0, m_w2)
}
