//! SIMD byte and literal line-counting kernels (`count_byte_avx2`, `count_lit_*`).
use crate::*;

/// Combines one 64-byte newline mask and exact match-start mask via carry-propagating unsigned
/// subtraction. Because the needle contains no newline, the masks are disjoint: each match starts
/// a borrow cleared only by the next newline, leaving only the first match per line set in
/// `d2 & match_mask`. `borrow` (`0` or `1`) carries across 64-byte boundaries.
#[inline(always)]
pub fn accum_line_mask(nl_mask: usize, match_mask: usize, borrow: &mut usize) -> usize {
    let d1 = nl_mask.wrapping_sub(match_mask);
    let b1: usize = if nl_mask < match_mask { 1 } else { 0 };
    let d2 = d1.wrapping_sub(*borrow);
    *borrow = b1 | (if d1 < *borrow { 1 } else { 0 });
    (d2 & match_mask).count_ones() as usize
}

#[inline]
pub fn sum_u8x32(v: U8x32) -> usize {
    let arr = v.to_array();
    let mut s: usize = 0;
    let mut i: usize = 0;
    while i < 32 {
        s = s.wrapping_add(arr[i] as usize);
        i = i.wrapping_add(1);
    }
    s
}

/// AVX2 256-byte/iter byte counter accumulating 8 `u8x32` lane vectors for up to 255 iterations
/// (65,280 bytes) before widening, amortizing horizontal reductions over large slices.
pub fn count_byte_avx2(data: &[u8], c: u8) -> usize {
    let n = data.len();
    let mut at: usize = 0;
    let mut total: usize = 0;
    if n < 32 {
        while at < n {
            if data[at] == c {
                total = total.wrapping_add(1);
            }
            at = at.wrapping_add(1);
        }
        return total;
    }
    let vc = U8x32::splat(c);
    if n >= 8192 {
        let vzero = U8x32::splat(0);
        let vone = U8x32::splat(1);
        while n.wrapping_sub(at) >= 256 {
            let rem_steps = n.wrapping_sub(at) >> 8;
            let steps: usize = if rem_steps < 255 { rem_steps } else { 255 };
            let span = steps << 8;
            let blk = &data[at..at.wrapping_add(span)];
            let blen = blk.len();
            if blen >= 256 {
                let mut acc0 = vzero;
                let mut acc1 = vzero;
                let mut acc2 = vzero;
                let mut acc3 = vzero;
                let mut acc4 = vzero;
                let mut acc5 = vzero;
                let mut acc6 = vzero;
                let mut acc7 = vzero;
                let mut j: usize = 0;
                let limit256 = blen.wrapping_sub(256);
                while j <= limit256 {
                    acc0 += U8x32::load(blk, j).eq(vc).select(vone, vzero);
                    acc1 += U8x32::load(blk, j.wrapping_add(32))
                        .eq(vc)
                        .select(vone, vzero);
                    acc2 += U8x32::load(blk, j.wrapping_add(64))
                        .eq(vc)
                        .select(vone, vzero);
                    acc3 += U8x32::load(blk, j.wrapping_add(96))
                        .eq(vc)
                        .select(vone, vzero);
                    acc4 += U8x32::load(blk, j.wrapping_add(128))
                        .eq(vc)
                        .select(vone, vzero);
                    acc5 += U8x32::load(blk, j.wrapping_add(160))
                        .eq(vc)
                        .select(vone, vzero);
                    acc6 += U8x32::load(blk, j.wrapping_add(192))
                        .eq(vc)
                        .select(vone, vzero);
                    acc7 += U8x32::load(blk, j.wrapping_add(224))
                        .eq(vc)
                        .select(vone, vzero);
                    j = j.wrapping_add(256);
                }
                total = total.wrapping_add(
                    sum_u8x32(acc0)
                        .wrapping_add(sum_u8x32(acc1))
                        .wrapping_add(sum_u8x32(acc2))
                        .wrapping_add(sum_u8x32(acc3)),
                );
                total = total.wrapping_add(
                    sum_u8x32(acc4)
                        .wrapping_add(sum_u8x32(acc5))
                        .wrapping_add(sum_u8x32(acc6))
                        .wrapping_add(sum_u8x32(acc7)),
                );
            }
            at = at.wrapping_add(span);
        }
    }
    if n >= 64 && at <= n.wrapping_sub(64) {
        let limit64 = n.wrapping_sub(64);
        while at <= limit64 {
            let m0 = U8x32::load(data, at).eq(vc).bitmask();
            let m1 = U8x32::load(data, at.wrapping_add(32)).eq(vc).bitmask();
            total = total.wrapping_add((m0 as usize | ((m1 as usize) << 32)).count_ones() as usize);
            at = at.wrapping_add(64);
        }
    }
    if n.wrapping_sub(at) >= 32 {
        total = total.wrapping_add(U8x32::load(data, at).eq(vc).bitmask().count_ones() as usize);
        at = at.wrapping_add(32);
    }
    if at < n {
        let base = n.wrapping_sub(32);
        let m = U8x32::load(data, base).eq(vc).bitmask() as usize;
        total = total
            .wrapping_add((m.wrapping_shr(at.wrapping_sub(base) as u32)).count_ones() as usize);
    }
    total
}

#[inline(always)]
pub fn clear_borrow_nl64(s0: &[u8], at: usize, vnl: U8x32) -> usize {
    assert!(at <= s0.len() && s0.len().wrapping_sub(at) >= 64);
    if (U8x32::load(s0, at).eq(vnl) | U8x32::load(s0, at.wrapping_add(32)).eq(vnl)).any() {
        0
    } else {
        1
    }
}

#[inline(always)]
pub fn nl_mask64_32(s: &[u8], at: usize, vnl: U8x32) -> usize {
    assert!(at <= s.len() && s.len().wrapping_sub(at) >= 64);
    let m0 = U8x32::load(s, at).eq(vnl).bitmask();
    let m1 = U8x32::load(s, at.wrapping_add(32)).eq(vnl).bitmask();
    m0 as usize | ((m1 as usize) << 32)
}

#[inline(always)]
pub fn begin_cand_borrow(cand: usize, nl_m: usize, borrow: &mut usize) -> usize {
    if *borrow == 0 {
        cand
    } else if nl_m == 0 {
        0
    } else {
        *borrow = 0;
        let cursor = (nl_m.trailing_zeros() as usize).wrapping_add(1);
        if cursor >= 64 {
            0
        } else {
            cand & 0xffff_ffff_ffff_ffffusize.wrapping_shl(cursor as u32)
        }
    }
}

#[inline(always)]
pub fn advance_after_match(rem: usize, bit: usize, nl_m: usize, borrow: &mut usize) -> usize {
    let after: usize = if bit.wrapping_add(1) >= 64 {
        0
    } else {
        nl_m.wrapping_shr(bit.wrapping_add(1) as u32)
    };
    if after == 0 {
        *borrow = 1;
        return 0;
    }
    let next_start = bit
        .wrapping_add(2)
        .wrapping_add(after.trailing_zeros() as usize);
    if next_start >= 64 {
        0
    } else {
        rem & 0xffff_ffff_ffff_ffffusize.wrapping_shl(next_start as u32)
    }
}

#[inline(always)]
pub fn accum_cand64_u32(
    s0: &[u8],
    d_hi: &[u8],
    data: &[u8],
    at: usize,
    cand: usize,
    vnl: U8x32,
    n_lo: u32,
    n_hi: u32,
    borrow: &mut usize,
) -> usize {
    assert!(
        at <= s0.len()
            && s0.len().wrapping_sub(at) >= 64
            && at <= data.len()
            && data.len().wrapping_sub(at) >= 67
            && at <= d_hi.len()
            && d_hi.len().wrapping_sub(at) >= 67
    );
    let nl_m = nl_mask64_32(s0, at, vnl);
    let mut rem = begin_cand_borrow(cand, nl_m, borrow);
    let mut hits: usize = 0;
    while rem != 0 {
        let bit = rem.trailing_zeros() as usize;
        let pos = at.wrapping_add(bit);
        if load_u32_le(data, pos) == n_lo && load_u32_le(d_hi, pos) == n_hi {
            hits = hits.wrapping_add(1);
            rem = advance_after_match(rem, bit, nl_m, borrow);
        } else {
            rem &= rem.wrapping_sub(1);
        }
    }
    hits
}

#[inline(always)]
pub fn accum_cand64_u64(
    s0: &[u8],
    d_hi: &[u8],
    data: &[u8],
    at: usize,
    cand: usize,
    vnl: U8x32,
    n_lo: usize,
    n_hi: usize,
    borrow: &mut usize,
) -> usize {
    assert!(
        at <= s0.len()
            && s0.len().wrapping_sub(at) >= 64
            && at <= data.len()
            && data.len().wrapping_sub(at) >= 71
            && at <= d_hi.len()
            && d_hi.len().wrapping_sub(at) >= 71
    );
    let nl_m = nl_mask64_32(s0, at, vnl);
    let mut rem = begin_cand_borrow(cand, nl_m, borrow);
    let mut hits: usize = 0;
    while rem != 0 {
        let bit = rem.trailing_zeros() as usize;
        let pos = at.wrapping_add(bit);
        if load_u64_le(data, pos) == n_lo && load_u64_le(d_hi, pos) == n_hi {
            hits = hits.wrapping_add(1);
            rem = advance_after_match(rem, bit, nl_m, borrow);
        } else {
            rem &= rem.wrapping_sub(1);
        }
    }
    hits
}

pub fn accum_cand64_long(
    s0: &[u8],
    data: &[u8],
    at: usize,
    cand: usize,
    needle: &[u8],
    borrow: &mut usize,
) -> usize {
    assert!(at <= s0.len() && s0.len().wrapping_sub(at) >= 64);
    let vnl = U8x32::splat(NL);
    let nl_m = nl_mask64_32(s0, at, vnl);
    let mut rem = begin_cand_borrow(cand, nl_m, borrow);
    let mut hits: usize = 0;
    while rem != 0 {
        let bit = rem.trailing_zeros() as usize;
        if lit_holds_long(data, at.wrapping_add(bit), needle) {
            hits = hits.wrapping_add(1);
            rem = advance_after_match(rem, bit, nl_m, borrow);
        } else {
            rem &= rem.wrapping_sub(1);
        }
    }
    hits
}

/// Shared scalar tail for `count_literal_lines_simd` tiers once `< 64` start positions remain.
#[inline]
pub fn count_lit_tail(
    data: &[u8],
    needle: &[u8],
    at_in: usize,
    starts: usize,
    borrow_in: usize,
) -> usize {
    let m = needle.len();
    let n = data.len();
    if m == 0 || n < m {
        return 0;
    }
    let lim = n.wrapping_sub(m).wrapping_add(1);
    let stop: usize = if starts < lim { starts } else { lim };
    let mut at = at_in;
    let mut borrow: usize = if borrow_in != 0 { 1 } else { 0 };
    let mut count: usize = 0;
    while at < stop {
        if data[at] == NL {
            borrow = 0;
        } else if borrow == 0 && lit_holds(data, at, needle) {
            count = count.wrapping_add(1);
            borrow = 1;
        }
        at = at.wrapping_add(1);
    }
    count
}

#[inline]
pub fn count_lit_rare_prefix_inner(
    data: &[u8],
    needle: &[u8],
    k1: usize,
    c1: u8,
    m1: u8,
    fold: bool,
) -> (usize, usize) {
    let n = data.len();
    let m = needle.len();
    if m == 0 || n < m || k1 >= m || (needle[k1] | m1) != c1 || c1 == NL {
        return (0, 0);
    }
    let starts = n.wrapping_sub(m).wrapping_add(1);
    if starts < 256 {
        return (0, 0);
    }
    let a = &data[k1..k1.wrapping_add(starts)];
    if a.len() != starts {
        return (0, 0);
    }
    let mut at: usize = 0;
    let mut count: usize = 0;
    let mut events: usize = 0;
    let shift: usize = if m == 1 { 10 } else { 11 };
    while at < starts {
        let hit: usize = if fold {
            next_fold_byte_hit256(a, at, c1, m1)
        } else {
            next_byte_hit256(a, at, c1)
        };
        if hit >= starts {
            return (count, starts);
        }
        events = events.wrapping_add(1);
        let matched = if m == 1 {
            true
        } else if fold {
            fold_holds(data, hit, needle)
        } else {
            lit_holds(data, hit, needle)
        };
        if matched {
            count = count.wrapping_add(1);
            let nl = find_byte(data, hit.wrapping_add(m), n, NL);
            if nl >= n || nl.wrapping_add(1) >= starts {
                return (count, starts);
            }
            at = nl.wrapping_add(1);
        } else {
            at = hit.wrapping_add(1);
        }
        if events >= 4 && at.wrapping_shr(shift as u32) < events {
            return (count, at);
        }
    }
    (count, starts)
}

/// Adaptive 256-byte/iter rare-byte prefix counter reusing `next_byte_hit256`.
/// Returns `(matched_lines, next_at)` where `next_at` always starts an unmatched line (`borrow == 0`),
/// or `starts` when the entire slice was consumed. Bails back to the 128-byte/iter SIMD borrow tier
/// once hit/false-positive density exceeds 1 per 1 KiB (`m == 1`) or 1 per 2 KiB (`m >= 2`).
pub fn count_lit_rare_prefix(data: &[u8], needle: &[u8], k1: usize, c1: u8) -> (usize, usize) {
    count_lit_rare_prefix_inner(data, needle, k1, c1, 0, false)
}

pub fn count_lit_m1(data: &[u8], needle: &[u8], b0: u8) -> usize {
    let n = data.len();
    if n == 0 || needle.len() != 1 || needle[0] != b0 {
        return 0;
    }
    let mut at: usize = 0;
    let mut count: usize = 0;
    let mut borrow: usize = 0;
    let vnl = U8x32::splat(NL);
    let vc0 = U8x32::splat(b0);
    let s0 = &data[..n];
    if n >= 64 && s0.len() == n {
        if n >= 128 {
            let limit128 = n.wrapping_sub(128);
            while at <= limit128 {
                let v0 = U8x32::load(s0, at);
                let v1 = U8x32::load(s0, at.wrapping_add(32));
                let v2 = U8x32::load(s0, at.wrapping_add(64));
                let v3 = U8x32::load(s0, at.wrapping_add(96));
                let h0 = v0.eq(vc0);
                let h1 = v1.eq(vc0);
                let h2 = v2.eq(vc0);
                let h3 = v3.eq(vc0);
                if ((h0 | h1) | (h2 | h3)).any() {
                    let mm0 = h0.bitmask() as usize | ((h1.bitmask() as usize) << 32);
                    if mm0 != 0 {
                        let nl0 =
                            v0.eq(vnl).bitmask() as usize | ((v1.eq(vnl).bitmask() as usize) << 32);
                        count = count.wrapping_add(accum_line_mask(nl0, mm0, &mut borrow));
                    } else if borrow != 0 && (v0.eq(vnl) | v1.eq(vnl)).any() {
                        borrow = 0;
                    }
                    let mm1 = h2.bitmask() as usize | ((h3.bitmask() as usize) << 32);
                    if mm1 != 0 {
                        let nl1 =
                            v2.eq(vnl).bitmask() as usize | ((v3.eq(vnl).bitmask() as usize) << 32);
                        count = count.wrapping_add(accum_line_mask(nl1, mm1, &mut borrow));
                    } else if borrow != 0 && (v2.eq(vnl) | v3.eq(vnl)).any() {
                        borrow = 0;
                    }
                } else if borrow != 0
                    && ((v0.eq(vnl) | v1.eq(vnl)) | (v2.eq(vnl) | v3.eq(vnl))).any()
                {
                    borrow = 0;
                }
                at = at.wrapping_add(128);
            }
        }
        let limit64 = n.wrapping_sub(64);
        while at <= limit64 {
            let v0 = U8x32::load(s0, at);
            let v1 = U8x32::load(s0, at.wrapping_add(32));
            let h0 = v0.eq(vc0);
            let h1 = v1.eq(vc0);
            if (h0 | h1).any() || borrow != 0 {
                let mm = h0.bitmask() as usize | ((h1.bitmask() as usize) << 32);
                let nl = v0.eq(vnl).bitmask() as usize | ((v1.eq(vnl).bitmask() as usize) << 32);
                count = count.wrapping_add(accum_line_mask(nl, mm, &mut borrow));
            }
            at = at.wrapping_add(64);
        }
    }
    count.wrapping_add(count_lit_tail(data, needle, at, n, borrow))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LitSmallSpec {
    pub k1: usize,
    pub k2: usize,
    pub kr1: usize,
    pub kr2: usize,
    pub b1: u8,
    pub b2: u8,
    pub extra: u8,
}

#[inline(always)]
pub fn step_lit_half64(s0: &[u8], at: usize, mm: usize, borrow: &mut usize) -> usize {
    let vnl = U8x32::splat(NL);
    if mm != 0 {
        accum_line_mask(nl_mask64_32(s0, at, vnl), mm, borrow)
    } else if *borrow != 0 {
        *borrow = clear_borrow_nl64(s0, at, vnl);
        0
    } else {
        0
    }
}

#[inline(always)]
pub fn refine_lit_mask64(
    sr1: &[u8],
    sr2: &[u8],
    at: usize,
    h0: M8x32,
    h1: M8x32,
    spec: LitSmallSpec,
) -> usize {
    if !(h0 | h1).any() {
        return 0;
    }
    let mut m0 = h0;
    let mut m1 = h1;
    if spec.extra >= 1 {
        let vcr1 = U8x32::splat(spec.b1);
        m0 &= U8x32::load(sr1, at).eq(vcr1);
        m1 &= U8x32::load(sr1, at.wrapping_add(32)).eq(vcr1);
    }
    if spec.extra >= 2 {
        let vcr2 = U8x32::splat(spec.b2);
        m0 &= U8x32::load(sr2, at).eq(vcr2);
        m1 &= U8x32::load(sr2, at.wrapping_add(32)).eq(vcr2);
    }
    m0.bitmask() as usize | ((m1.bitmask() as usize) << 32)
}

#[inline(always)]
pub fn count_lit_pair_small(data: &[u8], needle: &[u8], spec: LitSmallSpec) -> usize {
    let starts = data.len().wrapping_sub(needle.len().wrapping_sub(1));
    let mut at: usize = 0;
    let mut count: usize = 0;
    let mut borrow: usize = 0;
    let s0 = &data[..starts];
    let sa = &data[spec.k1..spec.k1.wrapping_add(starts)];
    let sb = &data[spec.k2..spec.k2.wrapping_add(starts)];
    let sr1 = &data[spec.kr1..spec.kr1.wrapping_add(starts)];
    let sr2 = &data[spec.kr2..spec.kr2.wrapping_add(starts)];
    if starts >= 64
        && s0.len() == starts
        && sa.len() == starts
        && sb.len() == starts
        && sr1.len() == starts
        && sr2.len() == starts
    {
        let vca = U8x32::splat(needle[spec.k1]);
        let vcb = U8x32::splat(needle[spec.k2]);
        if starts >= 128 {
            let limit128 = starts.wrapping_sub(128);
            while at <= limit128 {
                let h0 = U8x32::load(sa, at).eq(vca) & U8x32::load(sb, at).eq(vcb);
                let h1 = U8x32::load(sa, at.wrapping_add(32)).eq(vca)
                    & U8x32::load(sb, at.wrapping_add(32)).eq(vcb);
                let h2 = U8x32::load(sa, at.wrapping_add(64)).eq(vca)
                    & U8x32::load(sb, at.wrapping_add(64)).eq(vcb);
                let h3 = U8x32::load(sa, at.wrapping_add(96)).eq(vca)
                    & U8x32::load(sb, at.wrapping_add(96)).eq(vcb);
                if ((h0 | h1) | (h2 | h3)).any() || borrow != 0 {
                    let mm0 = refine_lit_mask64(sr1, sr2, at, h0, h1, spec);
                    count = count.wrapping_add(step_lit_half64(s0, at, mm0, &mut borrow));
                    let mm1 = refine_lit_mask64(sr1, sr2, at.wrapping_add(64), h2, h3, spec);
                    count = count.wrapping_add(step_lit_half64(
                        s0,
                        at.wrapping_add(64),
                        mm1,
                        &mut borrow,
                    ));
                }
                at = at.wrapping_add(128);
            }
        }
        let limit64 = starts.wrapping_sub(64);
        while at <= limit64 {
            let h0 = U8x32::load(sa, at).eq(vca) & U8x32::load(sb, at).eq(vcb);
            let h1 = U8x32::load(sa, at.wrapping_add(32)).eq(vca)
                & U8x32::load(sb, at.wrapping_add(32)).eq(vcb);
            if (h0 | h1).any() || borrow != 0 {
                let mm = refine_lit_mask64(sr1, sr2, at, h0, h1, spec);
                count = count.wrapping_add(step_lit_half64(s0, at, mm, &mut borrow));
            }
            at = at.wrapping_add(64);
        }
    }
    count.wrapping_add(count_lit_tail(data, needle, at, starts, borrow))
}

pub fn count_lit_m2(data: &[u8], needle: &[u8]) -> usize {
    if data.len() < 2 || needle.len() != 2 {
        return 0;
    }
    count_lit_pair_small(
        data,
        needle,
        LitSmallSpec {
            k1: 0,
            k2: 1,
            kr1: 0,
            kr2: 0,
            b1: 0,
            b2: 0,
            extra: 0,
        },
    )
}

pub fn count_lit_m3(data: &[u8], needle: &[u8], k1: usize, k2: usize) -> usize {
    if data.len() < 3 || needle.len() != 3 || k1 >= 3 || k2 >= 3 || k1 == k2 {
        return 0;
    }
    let kr = 3usize.wrapping_sub(k1).wrapping_sub(k2);
    count_lit_pair_small(
        data,
        needle,
        LitSmallSpec {
            k1,
            k2,
            kr1: kr,
            kr2: kr,
            b1: needle[kr],
            b2: 0,
            extra: 1,
        },
    )
}

pub fn count_lit_m4(data: &[u8], needle: &[u8], k1: usize, k2: usize) -> usize {
    if data.len() < 4 || needle.len() != 4 || k1 >= 4 || k2 >= 4 || k1 == k2 {
        return 0;
    }
    let mut kr1: usize = 0;
    while kr1 == k1 || kr1 == k2 {
        kr1 = kr1.wrapping_add(1);
    }
    let kr2 = 6usize.wrapping_sub(k1).wrapping_sub(k2).wrapping_sub(kr1);
    count_lit_pair_small(
        data,
        needle,
        LitSmallSpec {
            k1,
            k2,
            kr1,
            kr2,
            b1: needle[kr1],
            b2: needle[kr2],
            extra: 2,
        },
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairWordMode {
    U32,
    U64,
    FoldU32 { c1: u8, m1: u8, c2: u8, m2: u8 },
}

/// Shared 128/64-byte SIMD pair-probe literal line counter across `count_lit_pair_u32`,
/// `count_lit_pair_u64`, and `count_lit_fold_pair_u32`. Inlined so `mode` folds away.
#[inline(always)]
pub fn count_lit_pair_word(
    data: &[u8],
    needle: &[u8],
    k1: usize,
    k2: usize,
    mode: PairWordMode,
) -> usize {
    let n = data.len();
    let m = needle.len();
    let is_u64 = matches!(mode, PairWordMode::U64);
    let is_fold = matches!(mode, PairWordMode::FoldU32 { .. });
    let min_m: usize = if is_u64 { 8 } else { 4 };
    let max_m: usize = if is_u64 { 16 } else { 8 };
    if m < min_m || m > max_m || n < m || k1 >= m || k2 >= m {
        return 0;
    }
    let starts = n.wrapping_sub(m).wrapping_add(1);
    let mut at: usize = 0;
    let mut count: usize = 0;
    let mut borrow: usize = 0;
    let s0 = &data[..starts];
    let a = &data[k1..k1.wrapping_add(starts)];
    let b = &data[k2..k2.wrapping_add(starts)];
    let d_hi = &data[m.wrapping_sub(min_m)..n];
    let need_hi = starts.wrapping_add(min_m).wrapping_sub(1);
    if starts >= 64
        && s0.len() == starts
        && a.len() == starts
        && b.len() == starts
        && data.len() >= need_hi
        && d_hi.len() >= need_hi
    {
        let vnl = U8x32::splat(NL);
        let (b1, b2, m1b, m2b) = match mode {
            PairWordMode::FoldU32 { c1, m1, c2, m2 } => (c1, c2, m1, m2),
            _ => (needle[k1], needle[k2], 0, 0),
        };
        let vc1 = U8x32::splat(b1);
        let vc2 = U8x32::splat(b2);
        let vm1 = U8x32::splat(m1b);
        let vm2 = U8x32::splat(m2b);
        let n_lo32: u32 = if is_u64 { 0 } else { load_u32_le(needle, 0) };
        let n_hi32: u32 = if is_u64 {
            0
        } else {
            load_u32_le(needle, m.wrapping_sub(4))
        };
        let n_lo64: usize = if is_u64 { load_u64_le(needle, 0) } else { 0 };
        let n_hi64: usize = if is_u64 {
            load_u64_le(needle, m.wrapping_sub(8))
        } else {
            0
        };
        let (c_lo, m_lo) = if is_fold {
            fold_pack_u32(needle, 0)
        } else {
            (0, 0)
        };
        let (c_hi, m_hi) = if is_fold {
            fold_pack_u32(needle, m.wrapping_sub(4))
        } else {
            (0, 0)
        };
        if starts >= 128 {
            let limit128 = starts.wrapping_sub(128);
            while at <= limit128 {
                let h0 = if is_fold {
                    (U8x32::load(a, at) | vm1).eq(vc1) & (U8x32::load(b, at) | vm2).eq(vc2)
                } else {
                    U8x32::load(a, at).eq(vc1) & U8x32::load(b, at).eq(vc2)
                };
                let h1 = if is_fold {
                    (U8x32::load(a, at.wrapping_add(32)) | vm1).eq(vc1)
                        & (U8x32::load(b, at.wrapping_add(32)) | vm2).eq(vc2)
                } else {
                    U8x32::load(a, at.wrapping_add(32)).eq(vc1)
                        & U8x32::load(b, at.wrapping_add(32)).eq(vc2)
                };
                let h2 = if is_fold {
                    (U8x32::load(a, at.wrapping_add(64)) | vm1).eq(vc1)
                        & (U8x32::load(b, at.wrapping_add(64)) | vm2).eq(vc2)
                } else {
                    U8x32::load(a, at.wrapping_add(64)).eq(vc1)
                        & U8x32::load(b, at.wrapping_add(64)).eq(vc2)
                };
                let h3 = if is_fold {
                    (U8x32::load(a, at.wrapping_add(96)) | vm1).eq(vc1)
                        & (U8x32::load(b, at.wrapping_add(96)) | vm2).eq(vc2)
                } else {
                    U8x32::load(a, at.wrapping_add(96)).eq(vc1)
                        & U8x32::load(b, at.wrapping_add(96)).eq(vc2)
                };
                if ((h0 | h1) | (h2 | h3)).any() || borrow != 0 {
                    let c0 = h0.bitmask() as usize | ((h1.bitmask() as usize) << 32);
                    if c0 != 0 {
                        count = count.wrapping_add(if is_u64 {
                            accum_cand64_u64(
                                s0,
                                d_hi,
                                data,
                                at,
                                c0,
                                vnl,
                                n_lo64,
                                n_hi64,
                                &mut borrow,
                            )
                        } else if is_fold {
                            accum_cand64_fold_u32(
                                s0,
                                d_hi,
                                data,
                                at,
                                c0,
                                vnl,
                                c_lo,
                                m_lo,
                                c_hi,
                                m_hi,
                                &mut borrow,
                            )
                        } else {
                            accum_cand64_u32(
                                s0,
                                d_hi,
                                data,
                                at,
                                c0,
                                vnl,
                                n_lo32,
                                n_hi32,
                                &mut borrow,
                            )
                        });
                    } else if borrow != 0 {
                        borrow = clear_borrow_nl64(s0, at, vnl);
                    }
                    let c1m = h2.bitmask() as usize | ((h3.bitmask() as usize) << 32);
                    if c1m != 0 {
                        count = count.wrapping_add(if is_u64 {
                            accum_cand64_u64(
                                s0,
                                d_hi,
                                data,
                                at.wrapping_add(64),
                                c1m,
                                vnl,
                                n_lo64,
                                n_hi64,
                                &mut borrow,
                            )
                        } else if is_fold {
                            accum_cand64_fold_u32(
                                s0,
                                d_hi,
                                data,
                                at.wrapping_add(64),
                                c1m,
                                vnl,
                                c_lo,
                                m_lo,
                                c_hi,
                                m_hi,
                                &mut borrow,
                            )
                        } else {
                            accum_cand64_u32(
                                s0,
                                d_hi,
                                data,
                                at.wrapping_add(64),
                                c1m,
                                vnl,
                                n_lo32,
                                n_hi32,
                                &mut borrow,
                            )
                        });
                    } else if borrow != 0 {
                        borrow = clear_borrow_nl64(s0, at.wrapping_add(64), vnl);
                    }
                }
                at = at.wrapping_add(128);
            }
        }
        let limit64 = starts.wrapping_sub(64);
        while at <= limit64 {
            let h0 = if is_fold {
                (U8x32::load(a, at) | vm1).eq(vc1) & (U8x32::load(b, at) | vm2).eq(vc2)
            } else {
                U8x32::load(a, at).eq(vc1) & U8x32::load(b, at).eq(vc2)
            };
            let h1 = if is_fold {
                (U8x32::load(a, at.wrapping_add(32)) | vm1).eq(vc1)
                    & (U8x32::load(b, at.wrapping_add(32)) | vm2).eq(vc2)
            } else {
                U8x32::load(a, at.wrapping_add(32)).eq(vc1)
                    & U8x32::load(b, at.wrapping_add(32)).eq(vc2)
            };
            if (h0 | h1).any() {
                let cand = h0.bitmask() as usize | ((h1.bitmask() as usize) << 32);
                count = count.wrapping_add(if is_u64 {
                    accum_cand64_u64(s0, d_hi, data, at, cand, vnl, n_lo64, n_hi64, &mut borrow)
                } else if is_fold {
                    accum_cand64_fold_u32(
                        s0,
                        d_hi,
                        data,
                        at,
                        cand,
                        vnl,
                        c_lo,
                        m_lo,
                        c_hi,
                        m_hi,
                        &mut borrow,
                    )
                } else {
                    accum_cand64_u32(s0, d_hi, data, at, cand, vnl, n_lo32, n_hi32, &mut borrow)
                });
            } else if borrow != 0 {
                borrow = clear_borrow_nl64(s0, at, vnl);
            }
            at = at.wrapping_add(64);
        }
    }
    count.wrapping_add(if is_fold {
        count_lit_fold_tail(data, needle, at, starts, borrow)
    } else {
        count_lit_tail(data, needle, at, starts, borrow)
    })
}

pub fn count_lit_pair_u32(data: &[u8], needle: &[u8], k1: usize, k2: usize) -> usize {
    count_lit_pair_word(data, needle, k1, k2, PairWordMode::U32)
}

pub fn count_lit_pair_u64(data: &[u8], needle: &[u8], k1: usize, k2: usize) -> usize {
    count_lit_pair_word(data, needle, k1, k2, PairWordMode::U64)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairScanMode {
    Long,
    Fold { c1: u8, m1: u8, c2: u8, m2: u8 },
}

/// Shared 128/64-byte SIMD pair-probe literal line counter across `count_lit_pair_long`
/// and `count_lit_fold_pair_gen`. Inlined so `mode` folds away.
#[inline(always)]
pub fn count_lit_pair_scan(
    data: &[u8],
    needle: &[u8],
    k1: usize,
    k2: usize,
    mode: PairScanMode,
) -> usize {
    let n = data.len();
    let m = needle.len();
    let is_fold = matches!(mode, PairScanMode::Fold { .. });
    let min_m: usize = if is_fold { 1 } else { 8 };
    if m < min_m || n < m || k1 >= m || k2 >= m {
        return 0;
    }
    let starts = n.wrapping_sub(m).wrapping_add(1);
    let mut at: usize = 0;
    let mut count: usize = 0;
    let mut borrow: usize = 0;
    let s0 = &data[..starts];
    let a = &data[k1..k1.wrapping_add(starts)];
    let b = &data[k2..k2.wrapping_add(starts)];
    if starts >= 64 && s0.len() == starts && a.len() == starts && b.len() == starts {
        let vnl = U8x32::splat(NL);
        let (b1, b2, m1b, m2b) = match mode {
            PairScanMode::Fold { c1, m1, c2, m2 } => (c1, c2, m1, m2),
            PairScanMode::Long => (needle[k1], needle[k2], 0, 0),
        };
        let vc1 = U8x32::splat(b1);
        let vc2 = U8x32::splat(b2);
        let vm1 = U8x32::splat(m1b);
        let vm2 = U8x32::splat(m2b);
        if starts >= 128 {
            let limit128 = starts.wrapping_sub(128);
            while at <= limit128 {
                let mut c0: usize = 0;
                let mut c1m: usize = 0;
                while at <= limit128 {
                    let h0 = if is_fold {
                        (U8x32::load(a, at) | vm1).eq(vc1) & (U8x32::load(b, at) | vm2).eq(vc2)
                    } else {
                        U8x32::load(a, at).eq(vc1) & U8x32::load(b, at).eq(vc2)
                    };
                    let h1 = if is_fold {
                        (U8x32::load(a, at.wrapping_add(32)) | vm1).eq(vc1)
                            & (U8x32::load(b, at.wrapping_add(32)) | vm2).eq(vc2)
                    } else {
                        U8x32::load(a, at.wrapping_add(32)).eq(vc1)
                            & U8x32::load(b, at.wrapping_add(32)).eq(vc2)
                    };
                    let h2 = if is_fold {
                        (U8x32::load(a, at.wrapping_add(64)) | vm1).eq(vc1)
                            & (U8x32::load(b, at.wrapping_add(64)) | vm2).eq(vc2)
                    } else {
                        U8x32::load(a, at.wrapping_add(64)).eq(vc1)
                            & U8x32::load(b, at.wrapping_add(64)).eq(vc2)
                    };
                    let h3 = if is_fold {
                        (U8x32::load(a, at.wrapping_add(96)) | vm1).eq(vc1)
                            & (U8x32::load(b, at.wrapping_add(96)) | vm2).eq(vc2)
                    } else {
                        U8x32::load(a, at.wrapping_add(96)).eq(vc1)
                            & U8x32::load(b, at.wrapping_add(96)).eq(vc2)
                    };
                    if ((h0 | h1) | (h2 | h3)).any() || borrow != 0 {
                        c0 = h0.bitmask() as usize | ((h1.bitmask() as usize) << 32);
                        c1m = h2.bitmask() as usize | ((h3.bitmask() as usize) << 32);
                        break;
                    }
                    at = at.wrapping_add(128);
                }
                if at > limit128 {
                    break;
                }
                if (c0 | c1m) != 0 {
                    if c0 != 0 {
                        count = count.wrapping_add(if is_fold {
                            accum_cand64_fold_gen(s0, data, at, c0, needle, &mut borrow)
                        } else {
                            accum_cand64_long(s0, data, at, c0, needle, &mut borrow)
                        });
                    } else if borrow != 0 {
                        borrow = clear_borrow_nl64(s0, at, vnl);
                    }
                    if c1m != 0 {
                        count = count.wrapping_add(if is_fold {
                            accum_cand64_fold_gen(
                                s0,
                                data,
                                at.wrapping_add(64),
                                c1m,
                                needle,
                                &mut borrow,
                            )
                        } else {
                            accum_cand64_long(
                                s0,
                                data,
                                at.wrapping_add(64),
                                c1m,
                                needle,
                                &mut borrow,
                            )
                        });
                    } else if borrow != 0 {
                        borrow = clear_borrow_nl64(s0, at.wrapping_add(64), vnl);
                    }
                } else if borrow != 0 {
                    let nl_any = (U8x32::load(s0, at).eq(vnl)
                        | U8x32::load(s0, at.wrapping_add(32)).eq(vnl))
                        | (U8x32::load(s0, at.wrapping_add(64)).eq(vnl)
                            | U8x32::load(s0, at.wrapping_add(96)).eq(vnl));
                    if nl_any.any() {
                        borrow = 0;
                    }
                }
                at = at.wrapping_add(128);
            }
        }
        let limit64 = starts.wrapping_sub(64);
        while at <= limit64 {
            let h0 = if is_fold {
                (U8x32::load(a, at) | vm1).eq(vc1) & (U8x32::load(b, at) | vm2).eq(vc2)
            } else {
                U8x32::load(a, at).eq(vc1) & U8x32::load(b, at).eq(vc2)
            };
            let h1 = if is_fold {
                (U8x32::load(a, at.wrapping_add(32)) | vm1).eq(vc1)
                    & (U8x32::load(b, at.wrapping_add(32)) | vm2).eq(vc2)
            } else {
                U8x32::load(a, at.wrapping_add(32)).eq(vc1)
                    & U8x32::load(b, at.wrapping_add(32)).eq(vc2)
            };
            if (h0 | h1).any() {
                let cand = h0.bitmask() as usize | ((h1.bitmask() as usize) << 32);
                count = count.wrapping_add(if is_fold {
                    accum_cand64_fold_gen(s0, data, at, cand, needle, &mut borrow)
                } else {
                    accum_cand64_long(s0, data, at, cand, needle, &mut borrow)
                });
            } else if borrow != 0 {
                borrow = clear_borrow_nl64(s0, at, vnl);
            }
            at = at.wrapping_add(64);
        }
    }
    count.wrapping_add(if is_fold {
        count_lit_fold_tail(data, needle, at, starts, borrow)
    } else {
        count_lit_tail(data, needle, at, starts, borrow)
    })
}

pub fn count_lit_pair_long(data: &[u8], needle: &[u8], k1: usize, k2: usize) -> usize {
    count_lit_pair_scan(data, needle, k1, k2, PairScanMode::Long)
}

/// 128-byte/iter (`4x u8x32`) + 64-byte/iter (`2x u8x32`) SIMD line counter for an exact,
/// case-sensitive, non-empty literal `needle` of any length containing no `\n`. Starts with
/// adaptive 256-byte/iter single-byte scanning (`count_lit_rare_prefix`) when the rarer probe
/// byte has `BYTE_FREQ <= 32`, then dispatches each length tier into its own compact helper to keep
/// each scan loop small and limit vector register pressure.
pub fn count_literal_lines_simd(data: &[u8], needle: &[u8], pr: LitScanProbe) -> usize {
    let n = data.len();
    let m = needle.len();
    if m == 0 || n < m {
        return 0;
    }
    let starts = n.wrapping_sub(m).wrapping_add(1);
    let ok_pr = m >= 2
        && pr.has_pair
        && pr.k1 < m
        && pr.k2 < m
        && pr.k1 != pr.k2
        && needle[pr.k1] == pr.c1
        && needle[pr.k2] == pr.c2;
    let k1: usize = if ok_pr { pr.k1 } else { 0 };
    let k2: usize = if ok_pr {
        pr.k2
    } else if m >= 2 {
        m.wrapping_sub(1)
    } else {
        0
    };
    let mut pre_cnt: usize = 0;
    let mut off: usize = 0;
    if starts >= 256 {
        let mut rk = k1;
        if m >= 2
            && (heme_regex::BYTE_FREQ[needle[k2] as usize] as usize)
                < heme_regex::BYTE_FREQ[needle[k1] as usize] as usize
        {
            rk = k2;
        }
        let rc = needle[rk];
        if heme_regex::BYTE_FREQ[rc as usize] as usize <= 32 {
            let (pc, done_at) = count_lit_rare_prefix(data, needle, rk, rc);
            if done_at >= starts {
                return pc;
            }
            pre_cnt = pc;
            off = done_at;
        }
    }
    let rem = if off == 0 { data } else { &data[off..n] };
    if rem.len() < m {
        return pre_cnt;
    }
    let rest: usize = if m == 1 {
        count_lit_m1(rem, needle, needle[0])
    } else if m == 2 {
        count_lit_m2(rem, needle)
    } else if m == 3 {
        count_lit_m3(rem, needle, k1, k2)
    } else if m == 4 {
        count_lit_m4(rem, needle, k1, k2)
    } else if m <= 8 {
        count_lit_pair_u32(rem, needle, k1, k2)
    } else if m <= 16 {
        count_lit_pair_u64(rem, needle, k1, k2)
    } else {
        count_lit_pair_long(rem, needle, k1, k2)
    };
    pre_cnt.wrapping_add(rest)
}
