//! Unicode simple-fold literal search (`-i`): masked verification and leftmost refinement.
use crate::*;

#[inline]
pub fn masked_holds(data: &[u8], at: usize, vals: &[u8], masks: &[u8]) -> bool {
    for i in 0..vals.len() {
        if (data[at.wrapping_add(i)] | masks[i]) != vals[i] {
            return false;
        }
    }
    true
}

#[inline]
pub fn first_masked_pair(
    data: &[u8],
    base: usize,
    last: usize,
    to: usize,
    mask: usize,
    vals: &[u8],
    masks: &[u8],
) -> usize {
    let mut m = mask;
    while m != 0 {
        let start = base + m.trailing_zeros() as usize;
        if start > last {
            return to;
        }
        if masked_holds(data, start, vals, masks) {
            return start;
        }
        m &= m - 1;
    }
    to
}

pub fn find_masked_pair(
    data: &[u8],
    from: usize,
    to: usize,
    vals: &[u8],
    masks: &[u8],
    p1: usize,
    p2: usize,
) -> usize {
    let m = vals.len();
    if m == 0 || from >= to || to > data.len() || to.wrapping_sub(from) < m {
        return to;
    }
    let c1 = vals[p1];
    let m1 = masks[p1];
    let c2 = vals[p2];
    let m2 = masks[p2];
    let starts = to.wrapping_sub(from).wrapping_sub(m).wrapping_add(1);
    let last = to.wrapping_sub(m);
    let a = &data[from.wrapping_add(p1)..from.wrapping_add(p1).wrapping_add(starts)];
    let b = &data[from.wrapping_add(p2)..from.wrapping_add(p2).wrapping_add(starts)];
    let mut at: usize = 0;
    if a.len() == starts && b.len() == starts {
        if starts >= 128 {
            let limit128 = starts.wrapping_sub(128);
            while at <= limit128 {
                let h0 = (U8x32::load(a, at) | U8x32::splat(m1)).eq(c1)
                    & (U8x32::load(b, at) | U8x32::splat(m2)).eq(c2);
                let h1 = (U8x32::load(a, at.wrapping_add(32)) | U8x32::splat(m1)).eq(c1)
                    & (U8x32::load(b, at.wrapping_add(32)) | U8x32::splat(m2)).eq(c2);
                let h2 = (U8x32::load(a, at.wrapping_add(64)) | U8x32::splat(m1)).eq(c1)
                    & (U8x32::load(b, at.wrapping_add(64)) | U8x32::splat(m2)).eq(c2);
                let h3 = (U8x32::load(a, at.wrapping_add(96)) | U8x32::splat(m1)).eq(c1)
                    & (U8x32::load(b, at.wrapping_add(96)) | U8x32::splat(m2)).eq(c2);
                if ((h0 | h1) | (h2 | h3)).any() {
                    let base = from.wrapping_add(at);
                    let lo = h0.bitmask() as usize | ((h1.bitmask() as usize) << 32);
                    let hit_lo = first_masked_pair(data, base, last, to, lo, vals, masks);
                    if hit_lo < to {
                        return hit_lo;
                    }
                    let hi = h2.bitmask() as usize | ((h3.bitmask() as usize) << 32);
                    let hit_hi =
                        first_masked_pair(data, base.wrapping_add(64), last, to, hi, vals, masks);
                    if hit_hi < to {
                        return hit_hi;
                    }
                }
                at = at.wrapping_add(128);
            }
        }
        while starts.wrapping_sub(at) >= 32 {
            let pm = ((U8x32::load(a, at) | U8x32::splat(m1)).eq(c1)
                & (U8x32::load(b, at) | U8x32::splat(m2)).eq(c2))
            .bitmask() as usize;
            let hit = first_masked_pair(data, from.wrapping_add(at), last, to, pm, vals, masks);
            if hit < to {
                return hit;
            }
            at = at.wrapping_add(32);
        }
        while at < starts {
            if (a[at] | m1) == c1
                && (b[at] | m2) == c2
                && masked_holds(data, from.wrapping_add(at), vals, masks)
            {
                return from.wrapping_add(at);
            }
            at = at.wrapping_add(1);
        }
    }
    to
}

/// Whether `fn_.scalars` matches `data[at..to]` under simple Unicode folding; returns exclusive end
/// byte on hit, or `NO_POS` on miss. (Matched byte width can differ from the needle's byte width,
/// e.g. `s` matches 2-byte `ſ`, `k` matches 3-byte `K`, `ß` matches 3-byte `ẞ`.)
#[inline]
pub fn uni_fold_end_at(data: &[u8], at: usize, to: usize, scalars: &[u32]) -> usize {
    let mut p = at;
    for k in 0..scalars.len() {
        if p >= to {
            return NO_POS;
        }
        let dec = decode_utf8_at(data, p);
        if dec.width == 0 || p + dec.width > to {
            return NO_POS;
        }
        if fold_u32(dec.scalar) != scalars[k] {
            return NO_POS;
        }
        p += dec.width;
    }
    p
}

/// First simple-Unicode-folded match of `fn_` in `data[from..to]`. Dispatches pure-ASCII `s`/`k`
/// needles around `ſ`/`K` twins, exact single-bit-masked UTF-8 needles directly via SIMD byte
/// anchors with zero UTF-8 decoding or line rewinding, and variable-width needles via bounded
/// `[anchor_min_off..=anchor_max_off]` local verification (`O(N)` strict).
pub fn find_uni_fold(data: &[u8], from: usize, to: usize, fn_: &FoldNeedle) -> Option<Submatch> {
    let scalars = &fn_.scalars[..];
    if from >= to || scalars.is_empty() {
        return None;
    }
    if !fn_.ascii.is_empty() {
        let raw = &fn_.ascii[..];
        if !needs_uni_fold(raw) {
            let asc = find_fold(data, from, to, raw);
            return if asc < to {
                Some(Submatch {
                    start: asc,
                    end: asc + raw.len(),
                })
            } else {
                None
            };
        }
        let mut cur = from;
        while cur < to {
            let hit = next_ascii_fold_twin(data, cur, to);
            let scan_from: usize = if hit >= to {
                to
            } else {
                cur + line_begin(&data[cur..to], hit - cur)
            };
            if scan_from > cur {
                let asc = find_fold(data, cur, scan_from, raw);
                if asc < scan_from {
                    return Some(Submatch {
                        start: asc,
                        end: asc + raw.len(),
                    });
                }
            }
            if hit >= to {
                return None;
            }
            let le = find_byte(data, hit, to, NL);
            let mut p = scan_from;
            while p < le {
                let end = uni_fold_end_at(data, p, le, scalars);
                if end != NO_POS {
                    return Some(Submatch { start: p, end });
                }
                let dec = decode_utf8_at(data, p);
                p += if dec.width > 0 { dec.width } else { 1 };
            }
            if le >= to {
                return None;
            }
            cur = le + 1;
        }
        return None;
    }
    if fn_.has_anchor {
        let vals = &fn_.exact_val[..];
        let single = fn_.anchor_b0 == fn_.anchor_b1;
        if !vals.is_empty() {
            let masks = &fn_.exact_mask[..];
            if to - from < vals.len() {
                return None;
            }
            if fn_.has_pair {
                let hit =
                    find_masked_pair(data, from, to, vals, masks, fn_.pair_first, fn_.pair_second);
                return if hit < to {
                    Some(Submatch {
                        start: hit,
                        end: hit + vals.len(),
                    })
                } else {
                    None
                };
            }
            let off = fn_.anchor_min_off;
            let limit = to - (vals.len() - off - 1);
            let mut cur = from + off;
            while cur < limit {
                let hit: usize = if single {
                    find_byte(data, cur, limit, fn_.anchor_b0)
                } else {
                    find_byte2(data, cur, limit, fn_.anchor_b0, fn_.anchor_b1)
                };
                if hit >= limit {
                    return None;
                }
                let cand = hit - off;
                if masked_holds(data, cand, vals, masks) {
                    return Some(Submatch {
                        start: cand,
                        end: cand + vals.len(),
                    });
                }
                cur = hit + 1;
            }
            return None;
        }
        let min_off = fn_.anchor_min_off;
        let max_off = fn_.anchor_max_off;
        if to - from < fn_.min_len || to - from <= min_off {
            return None;
        }
        if fn_.has_sec && min_off == max_off {
            let starts = to - from - fn_.min_len + 1;
            let a = &data[from + min_off..from + min_off + starts];
            let b = &data[from + fn_.sec_off..from + fn_.sec_off + starts];
            let mut at: usize = 0;
            let ab0 = fn_.anchor_b0;
            let ab1 = fn_.anchor_b1;
            let sb0 = fn_.sec_b0;
            let sb1 = fn_.sec_b1;
            if a.len() == starts && b.len() == starts {
                while starts - at >= 64 {
                    let h0 = eq_pair32(U8x32::load(a, at), ab0, ab1)
                        & eq_pair32(U8x32::load(b, at), sb0, sb1);
                    let h1 = eq_pair32(U8x32::load(a, at + 32), ab0, ab1)
                        & eq_pair32(U8x32::load(b, at + 32), sb0, sb1);
                    if (h0 | h1).any() {
                        let mut m = h0.bitmask() as usize | ((h1.bitmask() as usize) << 32);
                        while m != 0 {
                            let cand = from + at + m.trailing_zeros() as usize;
                            let end = uni_fold_end_at(data, cand, to, scalars);
                            if end != NO_POS {
                                return Some(Submatch { start: cand, end });
                            }
                            m &= m - 1;
                        }
                    }
                    at += 64;
                }
                while at < starts {
                    if (a[at] == ab0 || a[at] == ab1) && (b[at] == sb0 || b[at] == sb1) {
                        let end = uni_fold_end_at(data, from + at, to, scalars);
                        if end != NO_POS {
                            return Some(Submatch {
                                start: from + at,
                                end,
                            });
                        }
                    }
                    at += 1;
                }
            }
            return None;
        }
        let mut cur = from + min_off;
        let mut tested_to = from;
        while cur < to {
            let hit: usize = if single {
                find_byte(data, cur, to, fn_.anchor_b0)
            } else {
                find_byte2(data, cur, to, fn_.anchor_b0, fn_.anchor_b1)
            };
            if hit >= to {
                return None;
            }
            let hi = hit - min_off;
            let raw_lo: usize = hit.saturating_sub(max_off);
            let mut p: usize = if raw_lo > tested_to {
                raw_lo
            } else {
                tested_to
            };
            while p <= hi {
                if p + fn_.min_len <= to {
                    let end = uni_fold_end_at(data, p, to, scalars);
                    if end != NO_POS {
                        return Some(Submatch { start: p, end });
                    }
                }
                p += 1;
            }
            if hi + 1 > tested_to {
                tested_to = hi + 1;
            }
            cur = hit + 1;
        }
        return None;
    }
    let mut p = from;
    while p < to {
        let end = uni_fold_end_at(data, p, to, scalars);
        if end != NO_POS {
            return Some(Submatch { start: p, end });
        }
        let dec = decode_utf8_at(data, p);
        p += if dec.width > 0 { dec.width } else { 1 };
    }
    None
}

#[inline]
pub fn eq_pair32(v: U8x32, b0: u8, b1: u8) -> M8x32 {
    if b0 == b1 {
        v.eq(b0)
    } else {
        let diff = b0 ^ b1;
        if (diff & diff.wrapping_sub(1)) == 0 {
            (v | U8x32::splat(diff)).eq(b0 | diff)
        } else {
            v.eq(b0) | v.eq(b1)
        }
    }
}

#[inline]
pub fn verify_fold_at_hit(
    data: &[u8],
    min_start: usize,
    to: usize,
    hit: usize,
    fn_: &FoldNeedle,
    word: bool,
) -> Option<Submatch> {
    if hit < fn_.anchor_min_off {
        return None;
    }
    let vals = &fn_.exact_val[..];
    if !vals.is_empty() {
        let cand = hit - fn_.anchor_min_off;
        if cand < min_start || cand + vals.len() > to {
            return None;
        }
        if masked_holds(data, cand, vals, &fn_.exact_mask[..])
            && (!word || word_ok(data, cand, cand + vals.len()))
        {
            return Some(Submatch {
                start: cand,
                end: cand + vals.len(),
            });
        }
        return None;
    }
    if fn_.has_sec && fn_.anchor_min_off == fn_.anchor_max_off {
        let cand = hit - fn_.anchor_min_off;
        if cand < min_start || cand + fn_.min_len > to {
            return None;
        }
        let sb = data[cand + fn_.sec_off];
        if sb != fn_.sec_b0 && sb != fn_.sec_b1 {
            return None;
        }
        let end = uni_fold_end_at(data, cand, to, &fn_.scalars[..]);
        if end != NO_POS && (!word || word_ok(data, cand, end)) {
            return Some(Submatch { start: cand, end });
        }
        return None;
    }
    let hi = hit - fn_.anchor_min_off;
    if hi < min_start {
        return None;
    }
    let raw_lo: usize = hit.saturating_sub(fn_.anchor_max_off);
    let mut p: usize = if raw_lo > min_start {
        raw_lo
    } else {
        min_start
    };
    let scalars = &fn_.scalars[..];
    while p <= hi {
        if p + fn_.min_len <= to {
            let end = uni_fold_end_at(data, p, to, scalars);
            if end != NO_POS && (!word || word_ok(data, p, end)) {
                return Some(Submatch { start: p, end });
            }
        }
        p += 1;
    }
    None
}

pub fn refine_fold_leftmost(
    data: &[u8],
    min_start: usize,
    to: usize,
    fns: &[FoldNeedle],
    word: bool,
    init_start: usize,
    init_end: usize,
    init_idx: usize,
    checked_to: usize,
) -> Submatch {
    let mut best_start = init_start;
    let mut best_end = init_end;
    let mut best_idx = init_idx;
    for k in 0..fns.len() {
        let fn_ = &fns[k];
        let lim: usize = if best_start + fn_.anchor_max_off + 1 < to {
            best_start + fn_.anchor_max_off + 1
        } else {
            to
        };
        let lo_h: usize = if checked_to > min_start + fn_.anchor_min_off {
            checked_to
        } else {
            min_start + fn_.anchor_min_off
        };
        let ab0 = fn_.anchor_b0;
        let ab1 = fn_.anchor_b1;
        let mut h = lo_h;
        while h < lim {
            let b = data[h];
            if (b == ab0 || b == ab1)
                && let Some(sm) = verify_fold_at_hit(data, min_start, to, h, fn_, word)
                && (sm.start < best_start || (sm.start == best_start && k < best_idx))
            {
                best_start = sm.start;
                best_end = sm.end;
                best_idx = k;
            }
            h += 1;
        }
    }
    Submatch {
        start: best_start,
        end: best_end,
    }
}

pub fn check_fold_scalar_range(
    data: &[u8],
    min_start: usize,
    to: usize,
    h_from: usize,
    h_to: usize,
    fns: &[FoldNeedle],
    word: bool,
) -> Option<Submatch> {
    let mut best_start = to;
    let mut best_end: usize = 0;
    let mut best_idx = fns.len();
    let mut h = h_from;
    while h < h_to {
        let b = data[h];
        for k in 0..fns.len() {
            let fn_ = &fns[k];
            if (b == fn_.anchor_b0 || b == fn_.anchor_b1)
                && let Some(sm) = verify_fold_at_hit(data, min_start, to, h, fn_, word)
                && (sm.start < best_start || (sm.start == best_start && k < best_idx))
            {
                best_start = sm.start;
                best_end = sm.end;
                best_idx = k;
            }
        }
        if best_start < to {
            return Some(refine_fold_leftmost(
                data,
                min_start,
                to,
                fns,
                word,
                best_start,
                best_end,
                best_idx,
                h + 1,
            ));
        }
        h += 1;
    }
    None
}

/// Single-pass AVX2 search for 2..=4 Unicode-folded literals where every needle carries a
/// 1- or 2-byte anchor (fusing fixed-offset secondary byte probes directly into the vector loop
/// for 2-needle queries such as `café|straße` and `αθήνα|μόσχα`). Preserves leftmost-first order.
pub fn find_uni_fold_small(
    data: &[u8],
    from: usize,
    to: usize,
    fns: &[FoldNeedle],
    word: bool,
) -> Option<Submatch> {
    if from >= to || fns.len() < 2 || fns.len() > 4 {
        return None;
    }
    let mut min_off = usize::MAX;
    let mut back_pad: usize = 0;
    let mut fwd_pad: usize = 0;
    for k in 0..fns.len() {
        let f = &fns[k];
        if f.anchor_min_off < min_off {
            min_off = f.anchor_min_off;
        }
        if f.has_sec {
            if f.sec_off < f.anchor_min_off {
                let d = f.anchor_min_off.wrapping_sub(f.sec_off);
                if d > back_pad {
                    back_pad = d;
                }
            } else {
                let d = f.sec_off.wrapping_sub(f.anchor_min_off);
                if d > fwd_pad {
                    fwd_pad = d;
                }
            }
        }
    }
    if to.wrapping_sub(from) <= min_off {
        return None;
    }
    let scan_lo = from.wrapping_add(min_off);
    let mut loop_lo = scan_lo;
    if loop_lo < back_pad {
        loop_lo = back_pad;
    }
    if loop_lo > to {
        loop_lo = to;
    }
    if loop_lo > scan_lo
        && let Some(sm) = check_fold_scalar_range(data, from, to, scan_lo, loop_lo, fns, word)
    {
        return Some(sm);
    }
    let loop_hi: usize = to.saturating_sub(fwd_pad);
    let mut at = loop_lo;
    if fns.len() == 2 && loop_hi >= loop_lo.wrapping_add(64) {
        let f0 = &fns[0];
        let f1 = &fns[1];
        let a00 = f0.anchor_b0;
        let a01 = f0.anchor_b1;
        let a10 = f1.anchor_b0;
        let a11 = f1.anchor_b1;
        let d0 = a00 ^ a01;
        let d1 = a10 ^ a11;
        let ok_mask = (d0 & d0.wrapping_sub(1)) == 0 && (d1 & d1.wrapping_sub(1)) == 0;
        let hs0 = f0.has_sec && f0.anchor_min_off == f0.anchor_max_off;
        let hs1 = f1.has_sec && f1.anchor_min_off == f1.anchor_max_off;
        let s00 = f0.sec_b0;
        let s01 = f0.sec_b1;
        let s10 = f1.sec_b0;
        let s11 = f1.sec_b1;
        let neg0 = hs0 && f0.sec_off < f0.anchor_min_off;
        let off0: usize = if !hs0 {
            0
        } else if neg0 {
            f0.anchor_min_off.wrapping_sub(f0.sec_off)
        } else {
            f0.sec_off.wrapping_sub(f0.anchor_min_off)
        };
        let neg1 = hs1 && f1.sec_off < f1.anchor_min_off;
        let off1: usize = if !hs1 {
            0
        } else if neg1 {
            f1.anchor_min_off.wrapping_sub(f1.sec_off)
        } else {
            f1.sec_off.wrapping_sub(f1.anchor_min_off)
        };
        if ok_mask && loop_hi >= loop_lo.wrapping_add(128) {
            // Fast 128-byte unrolled single-load anchor scan; secondary bytes load ONLY when an
            // anchor byte matches inside the 128-byte chunk (cuts loads by 3x on normal text).
            let m0 = U8x32::splat(d0);
            let c0 = U8x32::splat(a00 | d0);
            let m1 = U8x32::splat(d1);
            let c1 = U8x32::splat(a10 | d1);
            let lim128 = loop_hi.wrapping_sub(128);
            while at <= lim128 {
                let v0 = U8x32::load(data, at);
                let v1 = U8x32::load(data, at.wrapping_add(32));
                let v2 = U8x32::load(data, at.wrapping_add(64));
                let v3 = U8x32::load(data, at.wrapping_add(96));
                let h0a = (v0 | m0).eq(c0) | (v0 | m1).eq(c1);
                let h1a = (v1 | m0).eq(c0) | (v1 | m1).eq(c1);
                let h2a = (v2 | m0).eq(c0) | (v2 | m1).eq(c1);
                let h3a = (v3 | m0).eq(c0) | (v3 | m1).eq(c1);
                if ((h0a | h1a) | (h2a | h3a)).any() {
                    let mut best_start = to;
                    let mut best_end: usize = 0;
                    let mut best_idx: usize = 2;
                    let mut lo = h0a.bitmask() as usize | ((h1a.bitmask() as usize) << 32);
                    while lo != 0 {
                        let h = at.wrapping_add(lo.trailing_zeros() as usize);
                        let b = data[h];
                        if (b | d0) == (a00 | d0)
                            && let Some(sm) = verify_fold_at_hit(data, from, to, h, f0, word)
                            && sm.start < best_start
                        {
                            best_start = sm.start;
                            best_end = sm.end;
                            best_idx = 0;
                        }
                        if (b | d1) == (a10 | d1)
                            && let Some(sm) = verify_fold_at_hit(data, from, to, h, f1, word)
                            && (sm.start < best_start || (sm.start == best_start && 1 < best_idx))
                        {
                            best_start = sm.start;
                            best_end = sm.end;
                            best_idx = 1;
                        }
                        lo &= lo.wrapping_sub(1);
                    }
                    if best_start < to {
                        return Some(refine_fold_leftmost(
                            data,
                            from,
                            to,
                            fns,
                            word,
                            best_start,
                            best_end,
                            best_idx,
                            at.wrapping_add(64),
                        ));
                    }
                    let mut hi = h2a.bitmask() as usize | ((h3a.bitmask() as usize) << 32);
                    while hi != 0 {
                        let h = at
                            .wrapping_add(64)
                            .wrapping_add(hi.trailing_zeros() as usize);
                        let b = data[h];
                        if (b | d0) == (a00 | d0)
                            && let Some(sm) = verify_fold_at_hit(data, from, to, h, f0, word)
                            && sm.start < best_start
                        {
                            best_start = sm.start;
                            best_end = sm.end;
                            best_idx = 0;
                        }
                        if (b | d1) == (a10 | d1)
                            && let Some(sm) = verify_fold_at_hit(data, from, to, h, f1, word)
                            && (sm.start < best_start || (sm.start == best_start && 1 < best_idx))
                        {
                            best_start = sm.start;
                            best_end = sm.end;
                            best_idx = 1;
                        }
                        hi &= hi.wrapping_sub(1);
                    }
                    if best_start < to {
                        return Some(refine_fold_leftmost(
                            data,
                            from,
                            to,
                            fns,
                            word,
                            best_start,
                            best_end,
                            best_idx,
                            at.wrapping_add(128),
                        ));
                    }
                }
                at = at.wrapping_add(128);
            }
        }
        let lim64 = loop_hi.wrapping_sub(64);
        while at <= lim64 {
            let va = U8x32::load(data, at);
            let vb = U8x32::load(data, at.wrapping_add(32));
            let mut m0a = eq_pair32(va, a00, a01);
            let mut m0b = eq_pair32(vb, a00, a01);
            if hs0 {
                let p0: usize = if neg0 {
                    at.wrapping_sub(off0)
                } else {
                    at.wrapping_add(off0)
                };
                m0a &= eq_pair32(U8x32::load(data, p0), s00, s01);
                m0b &= eq_pair32(U8x32::load(data, p0.wrapping_add(32)), s00, s01);
            }
            let mut m1a = eq_pair32(va, a10, a11);
            let mut m1b = eq_pair32(vb, a10, a11);
            if hs1 {
                let p1: usize = if neg1 {
                    at.wrapping_sub(off1)
                } else {
                    at.wrapping_add(off1)
                };
                m1a &= eq_pair32(U8x32::load(data, p1), s10, s11);
                m1b &= eq_pair32(U8x32::load(data, p1.wrapping_add(32)), s10, s11);
            }
            if ((m0a | m1a) | (m0b | m1b)).any() {
                let mut best_start = to;
                let mut best_end: usize = 0;
                let mut best_idx: usize = 2;
                let mut mk0 = m0a.bitmask() as usize | ((m0b.bitmask() as usize) << 32);
                while mk0 != 0 {
                    let h = at.wrapping_add(mk0.trailing_zeros() as usize);
                    if let Some(sm) = verify_fold_at_hit(data, from, to, h, f0, word) {
                        if sm.start < best_start {
                            best_start = sm.start;
                            best_end = sm.end;
                            best_idx = 0;
                        }
                        break;
                    }
                    mk0 &= mk0.wrapping_sub(1);
                }
                let mut mk1 = m1a.bitmask() as usize | ((m1b.bitmask() as usize) << 32);
                while mk1 != 0 {
                    let h = at.wrapping_add(mk1.trailing_zeros() as usize);
                    if let Some(sm) = verify_fold_at_hit(data, from, to, h, f1, word) {
                        if sm.start < best_start {
                            best_start = sm.start;
                            best_end = sm.end;
                            best_idx = 1;
                        }
                        break;
                    }
                    mk1 &= mk1.wrapping_sub(1);
                }
                if best_start < to {
                    return Some(refine_fold_leftmost(
                        data,
                        from,
                        to,
                        fns,
                        word,
                        best_start,
                        best_end,
                        best_idx,
                        at.wrapping_add(64),
                    ));
                }
            }
            at = at.wrapping_add(64);
        }
    } else if fns.len() >= 3 && to.wrapping_sub(at) >= 64 {
        let lim64 = to.wrapping_sub(64);
        let n_fn = fns.len();
        let f0 = &fns[0];
        let f1 = &fns[1];
        let f2 = &fns[2];
        let f3 = if n_fn == 4 { &fns[3] } else { &fns[2] };
        while at <= lim64 {
            let va = U8x32::load(data, at);
            let vb = U8x32::load(data, at.wrapping_add(32));
            let mut ha = eq_pair32(va, f0.anchor_b0, f0.anchor_b1)
                | eq_pair32(va, f1.anchor_b0, f1.anchor_b1)
                | eq_pair32(va, f2.anchor_b0, f2.anchor_b1);
            let mut hb = eq_pair32(vb, f0.anchor_b0, f0.anchor_b1)
                | eq_pair32(vb, f1.anchor_b0, f1.anchor_b1)
                | eq_pair32(vb, f2.anchor_b0, f2.anchor_b1);
            if n_fn == 4 {
                ha |= eq_pair32(va, f3.anchor_b0, f3.anchor_b1);
                hb |= eq_pair32(vb, f3.anchor_b0, f3.anchor_b1);
            }
            if (ha | hb).any() {
                let mut m = ha.bitmask() as usize | ((hb.bitmask() as usize) << 32);
                let mut best_start = to;
                let mut best_end: usize = 0;
                let mut best_idx = n_fn;
                while m != 0 {
                    let h = at.wrapping_add(m.trailing_zeros() as usize);
                    let b = data[h];
                    for k in 0..n_fn {
                        let fk = &fns[k];
                        if (b == fk.anchor_b0 || b == fk.anchor_b1)
                            && let Some(sm) = verify_fold_at_hit(data, from, to, h, fk, word)
                            && (sm.start < best_start || (sm.start == best_start && k < best_idx))
                        {
                            best_start = sm.start;
                            best_end = sm.end;
                            best_idx = k;
                        }
                    }
                    m &= m.wrapping_sub(1);
                }
                if best_start < to {
                    return Some(refine_fold_leftmost(
                        data,
                        from,
                        to,
                        fns,
                        word,
                        best_start,
                        best_end,
                        best_idx,
                        at.wrapping_add(64),
                    ));
                }
            }
            at = at.wrapping_add(64);
        }
    }
    check_fold_scalar_range(data, from, to, at, to, fns, word)
}
