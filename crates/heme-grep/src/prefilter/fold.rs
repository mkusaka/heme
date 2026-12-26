//! ASCII-folded literal search (`-i`), candidate anchor/hint scanners, UTF-8 scalar decoding,
//! and the `FoldNeedle` a Unicode-folded literal compiles to.
use crate::*;

mod pairs;
mod unicode;

pub use pairs::*;
pub use unicode::*;

/// Call-free 256-byte/iter AVX2 ASCII-folded single-byte finder (`(x | m) == c`).
pub fn next_fold_byte_hit256(a: &[u8], from: usize, c: u8, m: u8) -> usize {
    if m == 0 {
        return next_byte_hit256(a, from, c);
    }
    let n = a.len();
    if from >= n {
        return n;
    }
    let mut at = from;
    let vc = U8x32::splat(c);
    let vm = U8x32::splat(m);
    if n >= 256 && at <= n.wrapping_sub(256) {
        let limit256 = n.wrapping_sub(256);
        while at <= limit256 {
            let h0 = (U8x32::load(a, at) | vm).eq(vc);
            let h1 = (U8x32::load(a, at.wrapping_add(32)) | vm).eq(vc);
            let h2 = (U8x32::load(a, at.wrapping_add(64)) | vm).eq(vc);
            let h3 = (U8x32::load(a, at.wrapping_add(96)) | vm).eq(vc);
            let h4 = (U8x32::load(a, at.wrapping_add(128)) | vm).eq(vc);
            let h5 = (U8x32::load(a, at.wrapping_add(160)) | vm).eq(vc);
            let h6 = (U8x32::load(a, at.wrapping_add(192)) | vm).eq(vc);
            let h7 = (U8x32::load(a, at.wrapping_add(224)) | vm).eq(vc);
            if (((h0 | h1) | (h2 | h3)) | ((h4 | h5) | (h6 | h7))).any() {
                let lo0 = h0.bitmask() as usize | ((h1.bitmask() as usize) << 32);
                if lo0 != 0 {
                    return at.wrapping_add(lo0.trailing_zeros() as usize);
                }
                let lo1 = h2.bitmask() as usize | ((h3.bitmask() as usize) << 32);
                if lo1 != 0 {
                    return at
                        .wrapping_add(64)
                        .wrapping_add(lo1.trailing_zeros() as usize);
                }
                let hi0 = h4.bitmask() as usize | ((h5.bitmask() as usize) << 32);
                if hi0 != 0 {
                    return at
                        .wrapping_add(128)
                        .wrapping_add(hi0.trailing_zeros() as usize);
                }
                let hi1 = h6.bitmask() as usize | ((h7.bitmask() as usize) << 32);
                return at
                    .wrapping_add(192)
                    .wrapping_add(hi1.trailing_zeros() as usize);
            }
            at = at.wrapping_add(256);
        }
    }
    while n.wrapping_sub(at) >= 32 {
        let pm = (U8x32::load(a, at) | vm).eq(vc).bitmask();
        if pm != 0 {
            return at.wrapping_add((pm as usize).trailing_zeros() as usize);
        }
        at = at.wrapping_add(32);
    }
    while at < n {
        if (a[at] | m) == c {
            return at;
        }
        at = at.wrapping_add(1);
    }
    n
}

/// Call-free 128-byte/iter AVX2 ASCII-folded 2-byte pair finder.
pub fn next_fold_pair_hit128(
    a: &[u8],
    b: &[u8],
    from: usize,
    c1: u8,
    m1: u8,
    c2: u8,
    m2: u8,
) -> usize {
    let n = a.len();
    if b.len() != n || from >= n {
        return n;
    }
    let mut at = from;
    let vc1 = U8x32::splat(c1);
    let vm1 = U8x32::splat(m1);
    let vc2 = U8x32::splat(c2);
    let vm2 = U8x32::splat(m2);
    if n >= 128 && at <= n.wrapping_sub(128) {
        let limit128 = n.wrapping_sub(128);
        while at <= limit128 {
            let h0 = (U8x32::load(a, at) | vm1).eq(vc1) & (U8x32::load(b, at) | vm2).eq(vc2);
            let h1 = (U8x32::load(a, at.wrapping_add(32)) | vm1).eq(vc1)
                & (U8x32::load(b, at.wrapping_add(32)) | vm2).eq(vc2);
            let h2 = (U8x32::load(a, at.wrapping_add(64)) | vm1).eq(vc1)
                & (U8x32::load(b, at.wrapping_add(64)) | vm2).eq(vc2);
            let h3 = (U8x32::load(a, at.wrapping_add(96)) | vm1).eq(vc1)
                & (U8x32::load(b, at.wrapping_add(96)) | vm2).eq(vc2);
            if ((h0 | h1) | (h2 | h3)).any() {
                let lo = h0.bitmask() as usize | ((h1.bitmask() as usize) << 32);
                if lo != 0 {
                    return at.wrapping_add(lo.trailing_zeros() as usize);
                }
                let hi = h2.bitmask() as usize | ((h3.bitmask() as usize) << 32);
                return at
                    .wrapping_add(64)
                    .wrapping_add(hi.trailing_zeros() as usize);
            }
            at = at.wrapping_add(128);
        }
    }
    while n.wrapping_sub(at) >= 32 {
        let pm =
            ((U8x32::load(a, at) | vm1).eq(vc1) & (U8x32::load(b, at) | vm2).eq(vc2)).bitmask();
        if pm != 0 {
            return at.wrapping_add((pm as usize).trailing_zeros() as usize);
        }
        at = at.wrapping_add(32);
    }
    while at < n {
        if (a[at] | m1) == c1 && (b[at] | m2) == c2 {
            return at;
        }
        at = at.wrapping_add(1);
    }
    n
}

#[inline]
pub fn fold_pack_u32(needle: &[u8], off: usize) -> (u32, u32) {
    let mut lo: u32 = 0;
    let mut mk: u32 = 0;
    let mut i: usize = 0;
    while i < 4 {
        let c = ascii_lower(needle[off.wrapping_add(i)]);
        let m = fold_mask(c);
        let sh = i.wrapping_mul(8) as u32;
        lo |= (c as u32).wrapping_shl(sh as u32);
        mk |= (m as u32).wrapping_shl(sh as u32);
        i = i.wrapping_add(1);
    }
    (lo, mk)
}

#[inline(always)]
pub fn accum_cand64_fold_u32(
    s0: &[u8],
    d_hi: &[u8],
    data: &[u8],
    at: usize,
    cand: usize,
    vnl: U8x32,
    c_lo: u32,
    m_lo: u32,
    c_hi: u32,
    m_hi: u32,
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
        if (load_u32_le(data, pos) | m_lo) == c_lo && (load_u32_le(d_hi, pos) | m_hi) == c_hi {
            hits = hits.wrapping_add(1);
            rem = advance_after_match(rem, bit, nl_m, borrow);
        } else {
            rem &= rem.wrapping_sub(1);
        }
    }
    hits
}

pub fn accum_cand64_fold_gen(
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
        if fold_holds(data, at.wrapping_add(bit), needle) {
            hits = hits.wrapping_add(1);
            rem = advance_after_match(rem, bit, nl_m, borrow);
        } else {
            rem &= rem.wrapping_sub(1);
        }
    }
    hits
}

pub fn count_lit_fold_tail(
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
        } else if borrow == 0 && fold_holds(data, at, needle) {
            count = count.wrapping_add(1);
            borrow = 1;
        }
        at = at.wrapping_add(1);
    }
    count
}

pub fn count_lit_fold_rare_prefix(
    data: &[u8],
    needle: &[u8],
    k1: usize,
    c1: u8,
    m1: u8,
) -> (usize, usize) {
    count_lit_rare_prefix_inner(data, needle, k1, c1, m1, true)
}

pub fn count_lit_fold_pair_u32(
    data: &[u8],
    needle: &[u8],
    k1: usize,
    k2: usize,
    c1: u8,
    m1: u8,
    c2: u8,
    m2: u8,
) -> usize {
    count_lit_pair_word(
        data,
        needle,
        k1,
        k2,
        PairWordMode::FoldU32 { c1, m1, c2, m2 },
    )
}

pub fn count_lit_fold_pair_gen(
    data: &[u8],
    needle: &[u8],
    k1: usize,
    k2: usize,
    c1: u8,
    m1: u8,
    c2: u8,
    m2: u8,
) -> usize {
    count_lit_pair_scan(data, needle, k1, k2, PairScanMode::Fold { c1, m1, c2, m2 })
}

/// SIMD line counter for an ASCII case-folded, non-empty literal `needle` containing no `\n`.
pub fn count_lit_fold_lines_simd(data: &[u8], needle: &[u8], pr: LitScanProbe) -> usize {
    let n = data.len();
    let m = needle.len();
    if m == 0 || n < m {
        return 0;
    }
    let ok_pr = m >= 2
        && pr.has_pair
        && pr.k1 < m
        && pr.k2 < m
        && pr.k1 != pr.k2
        && ascii_lower(needle[pr.k1]) == pr.c1
        && fold_mask(pr.c1) == pr.m1
        && ascii_lower(needle[pr.k2]) == pr.c2
        && fold_mask(pr.c2) == pr.m2;
    let k1: usize = if ok_pr { pr.k1 } else { 0 };
    let k2: usize = if ok_pr {
        pr.k2
    } else if m >= 2 {
        m.wrapping_sub(1)
    } else {
        0
    };
    let c1: u8 = if ok_pr {
        pr.c1
    } else {
        ascii_lower(needle[k1])
    };
    let m1: u8 = if ok_pr { pr.m1 } else { fold_mask(c1) };
    let c2: u8 = if ok_pr {
        pr.c2
    } else {
        ascii_lower(needle[k2])
    };
    let m2: u8 = if ok_pr { pr.m2 } else { fold_mask(c2) };
    let starts = n.wrapping_sub(m).wrapping_add(1);
    let mut pre_cnt: usize = 0;
    let mut off: usize = 0;
    if starts >= 256 {
        let pick2 = m >= 2 && freq_fold(c2) < freq_fold(c1);
        let rk: usize = if pick2 { k2 } else { k1 };
        let rc: u8 = if pick2 { c2 } else { c1 };
        let rm: u8 = if pick2 { m2 } else { m1 };
        if freq_fold(rc) <= 100 {
            let (pc, done_at) = count_lit_fold_rare_prefix(data, needle, rk, rc, rm);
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
    let rest: usize = if (4..=8).contains(&m) {
        count_lit_fold_pair_u32(rem, needle, k1, k2, c1, m1, c2, m2)
    } else {
        count_lit_fold_pair_gen(rem, needle, k1, k2, c1, m1, c2, m2)
    };
    pre_cnt.wrapping_add(rest)
}

/// First ASCII case-folded `needle` in `data[from..to]` using precomputed `LitScanProbe` with
/// spill-free call-free AVX2 helpers (256B/iter rare-byte adaptive prefix, 128B/iter pair scan).
pub fn find_fold_with_probe(
    data: &[u8],
    from: usize,
    to: usize,
    needle: &[u8],
    pr: LitScanProbe,
) -> usize {
    let m = needle.len();
    if m == 0 || from >= to || to > data.len() || to.wrapping_sub(from) < m {
        return to;
    }
    if !pr.has_pair {
        let lim_s = &data[..to];
        let mut p = from;
        let c0 = ascii_lower(needle[0]);
        let m0 = fold_mask(c0);
        while p.wrapping_add(m) <= to {
            let at = next_fold_byte_hit256(lim_s, p, c0, m0);
            if at.wrapping_add(m) > to {
                return to;
            }
            if fold_holds(data, at, needle) {
                return at;
            }
            p = at.wrapping_add(1);
        }
        return to;
    }
    let c1 = pr.c1;
    let m1 = pr.m1;
    let c2 = pr.c2;
    let m2 = pr.m2;
    let starts = to.wrapping_sub(from).wrapping_sub(m).wrapping_add(1);
    let a = &data[from.wrapping_add(pr.k1)..from.wrapping_add(pr.k1).wrapping_add(starts)];
    let b = &data[from.wrapping_add(pr.k2)..from.wrapping_add(pr.k2).wrapping_add(starts)];
    if a.len() == starts && b.len() == starts {
        let mut at: usize = 0;
        if starts >= 256 {
            let pick2 = freq_fold(c2) < freq_fold(c1);
            let rc: u8 = if pick2 { c2 } else { c1 };
            let rm: u8 = if pick2 { m2 } else { m1 };
            if freq_fold(rc) <= 100 {
                let mut fp: usize = 0;
                while at < starts {
                    let hit: usize = if pick2 {
                        next_fold_byte_hit256(b, at, rc, rm)
                    } else {
                        next_fold_byte_hit256(a, at, rc, rm)
                    };
                    if hit >= starts {
                        return to;
                    }
                    if fold_holds(data, from.wrapping_add(hit), needle) {
                        return from.wrapping_add(hit);
                    }
                    fp = fp.wrapping_add(1);
                    at = hit.wrapping_add(1);
                    if (at >> 11) < fp {
                        break;
                    }
                }
            }
        }
        while at < starts {
            let hit = next_fold_pair_hit128(a, b, at, c1, m1, c2, m2);
            if hit >= starts {
                return to;
            }
            if fold_holds(data, from.wrapping_add(hit), needle) {
                return from.wrapping_add(hit);
            }
            at = hit.wrapping_add(1);
        }
    }
    to
}

#[inline]
pub fn find_lit_probe(
    data: &[u8],
    from: usize,
    to: usize,
    needle: &[u8],
    fold: bool,
    pr: LitScanProbe,
) -> usize {
    if from >= to || to > data.len() {
        if to <= data.len() { to } else { data.len() }
    } else if fold {
        find_fold_with_probe(data, from, to, needle, pr)
    } else if pr.has_pair {
        let mut lp = pr;
        find_exact_adaptive(data, from, to, needle, &mut lp)
    } else if needle.len() == 1 {
        find_byte(data, from, to, pr.c1)
    } else {
        from
    }
}

/// First ASCII case-folded `needle` at or after `from` inside `data[..to]`, probing two distinct
/// folded bytes via 128-byte AVX2 `(x | m) == c`, or `std.bytes.find_byte2` for single-byte / repeated needles.
pub fn find_fold(data: &[u8], from: usize, to: usize, needle: &[u8]) -> usize {
    if needle.is_empty() || from >= to || to - from < needle.len() {
        return to;
    }
    find_fold_with_probe(data, from, to, needle, make_lit_probe(needle, true))
}

#[inline]
pub fn byte_ctx_ok(data: &[u8], p: usize, anchor: heme_regex::ReqByte) -> bool {
    (anchor.min_before == 0 || anchor.prev.allows(data[p - 1]))
        && (anchor.min_after == 0 || anchor.next.allows(data[p + 1]))
}

#[inline]
pub fn pair_ctx_ok(
    data: &[u8],
    p: usize,
    first: heme_regex::ReqByte,
    gap: usize,
    min_after2: usize,
    prev2: heme_regex::ByteMask,
    next2: heme_regex::ByteMask,
) -> bool {
    if first.min_before > 0 && !first.prev.allows(data[p - 1]) {
        return false;
    }
    if min_after2 > 0 && !next2.allows(data[p + gap + 1]) {
        return false;
    }
    gap <= 1 || (first.next.allows(data[p + 1]) && prev2.allows(data[p + gap - 1]))
}

#[inline]
pub fn byte_mask64(data: &[u8], at: usize, c: u8, fold: bool) -> usize {
    assert!(at <= data.len() && data.len() - at >= 64);
    if fold {
        mask64_fold(data, at, c, 32)
    } else {
        mask64(data, at, c)
    }
}

#[inline]
pub fn first_byte_mask(
    data: &[u8],
    base: usize,
    last_p: usize,
    mask: usize,
    anchor: heme_regex::ReqByte,
) -> usize {
    let mut m = mask;
    while m != 0 {
        let p = base + m.trailing_zeros() as usize;
        if p > last_p {
            return data.len();
        }
        if byte_ctx_ok(data, p, anchor) {
            return p;
        }
        m &= m - 1;
    }
    data.len()
}

/// 4-stage (eager 64B, SIMD 256B skip, 64B tail, scalar tail) single-byte prefilter scanner,
/// specialized by constant `fold` at call sites so LLVM emits zero folding ops for exact bytes.
#[inline]
pub fn scan_byte_hit(
    data: &[u8],
    from: usize,
    last_p: usize,
    anchor: heme_regex::ReqByte,
    fold: bool,
) -> usize {
    let c = anchor.b;
    let fm: u8 = if fold { 32 } else { 0 };
    let mut at = from;
    if at <= last_p && at + 64 <= data.len() {
        let hit = first_byte_mask(data, at, last_p, byte_mask64(data, at, c, fold), anchor);
        if hit < data.len() {
            return hit;
        }
        at += 64;
    }
    while at <= last_p && at + 256 <= data.len() {
        let any = if fold {
            block_has_byte_fold(&data[at..at + 256], c, 32)
        } else {
            block_has_byte(&data[at..at + 256], c)
        };
        if any {
            let mut r = at;
            while r < at + 256 {
                let hit = first_byte_mask(data, r, last_p, byte_mask64(data, r, c, fold), anchor);
                if hit < data.len() {
                    return hit;
                }
                r += 64;
            }
        }
        at += 256;
    }
    while at <= last_p && at + 64 <= data.len() {
        let hit = first_byte_mask(data, at, last_p, byte_mask64(data, at, c, fold), anchor);
        if hit < data.len() {
            return hit;
        }
        at += 64;
    }
    while at <= last_p {
        if (data[at] | fm) == c && byte_ctx_ok(data, at, anchor) {
            return at;
        }
        at += 1;
    }
    data.len()
}

/// Next candidate offset `p` in `from..=last_p` matching `anchor` and adjacent masks, or `data.len`.
pub fn next_byte_hit(
    data: &[u8],
    from: usize,
    last_p: usize,
    anchor: heme_regex::ReqByte,
) -> usize {
    if anchor.fold {
        scan_byte_hit(data, from, last_p, anchor, true)
    } else {
        scan_byte_hit(data, from, last_p, anchor, false)
    }
}

#[inline]
pub fn pair_mask64(
    data: &[u8],
    at: usize,
    gap: usize,
    c1: u8,
    m1: u8,
    c2: u8,
    m2: u8,
    folded: bool,
) -> usize {
    assert!(
        at <= data.len()
            && gap <= data.len().wrapping_sub(at)
            && data.len().wrapping_sub(at).wrapping_sub(gap) >= 64
    );
    // Combine lanes in SIMD before `.bitmask()` so LLVM does not SLP-unpack two `u64` masks via `vpinsrb`.
    let a = &data[at..at.wrapping_add(64)];
    let b = &data[at.wrapping_add(gap)..at.wrapping_add(gap).wrapping_add(64)];
    let v1 = U8x32::splat(c1);
    let v2 = U8x32::splat(c2);
    if folded {
        let k1 = U8x32::splat(m1);
        let k2 = U8x32::splat(m2);
        let lo = ((U8x32::load(a, 0) | k1).eq(v1) & (U8x32::load(b, 0) | k2).eq(v2)).bitmask();
        let hi = ((U8x32::load(a, 32) | k1).eq(v1) & (U8x32::load(b, 32) | k2).eq(v2)).bitmask();
        lo as usize | ((hi as usize) << 32)
    } else {
        let lo = (U8x32::load(a, 0).eq(v1) & U8x32::load(b, 0).eq(v2)).bitmask();
        let hi = (U8x32::load(a, 32).eq(v1) & U8x32::load(b, 32).eq(v2)).bitmask();
        lo as usize | ((hi as usize) << 32)
    }
}

#[inline]
pub fn first_pair_mask(
    data: &[u8],
    base: usize,
    last_p: usize,
    mask: usize,
    first: heme_regex::ReqByte,
    gap: usize,
    min_after2: usize,
    prev2: heme_regex::ByteMask,
    next2: heme_regex::ByteMask,
) -> usize {
    let mut m = mask;
    while m != 0 {
        let p = base + m.trailing_zeros() as usize;
        if p > last_p {
            return data.len();
        }
        if pair_ctx_ok(data, p, first, gap, min_after2, prev2, next2) {
            return p;
        }
        m &= m - 1;
    }
    data.len()
}

/// 4-stage fixed-gap byte-pair prefilter scanner, specialized by constant `folded`.
#[inline]
pub fn scan_pair_hit(
    data: &[u8],
    from: usize,
    last_p: usize,
    first: heme_regex::ReqByte,
    b2: u8,
    fold2: bool,
    gap: usize,
    min_after2: usize,
    prev2: heme_regex::ByteMask,
    next2: heme_regex::ByteMask,
    folded: bool,
) -> usize {
    let c1 = first.b;
    let m1: u8 = if folded && first.fold { 32 } else { 0 };
    let m2: u8 = if folded && fold2 { 32 } else { 0 };
    let mut at = from;
    if at <= last_p && at + 64 + gap <= data.len() {
        let m = pair_mask64(data, at, gap, c1, m1, b2, m2, folded);
        let hit = first_pair_mask(data, at, last_p, m, first, gap, min_after2, prev2, next2);
        if hit < data.len() {
            return hit;
        }
        at += 64;
    }
    while at <= last_p && at + 256 + gap <= data.len() {
        let any = if folded {
            lit_block_pair_fold(
                &data[at..at + 256],
                &data[at + gap..at + gap + 256],
                c1,
                m1,
                b2,
                m2,
            )
        } else {
            lit_block_pair(&data[at..at + 256], &data[at + gap..at + gap + 256], c1, b2)
        };
        if any {
            let mut r = at;
            while r < at + 256 {
                let m = pair_mask64(data, r, gap, c1, m1, b2, m2, folded);
                let hit = first_pair_mask(data, r, last_p, m, first, gap, min_after2, prev2, next2);
                if hit < data.len() {
                    return hit;
                }
                r += 64;
            }
        }
        at += 256;
    }
    while at <= last_p && at + 64 + gap <= data.len() {
        let m = pair_mask64(data, at, gap, c1, m1, b2, m2, folded);
        let hit = first_pair_mask(data, at, last_p, m, first, gap, min_after2, prev2, next2);
        if hit < data.len() {
            return hit;
        }
        at += 64;
    }
    while at <= last_p {
        if (data[at] | m1) == c1
            && (data[at + gap] | m2) == b2
            && pair_ctx_ok(data, at, first, gap, min_after2, prev2, next2)
        {
            return at;
        }
        at += 1;
    }
    data.len()
}

/// Next candidate offset `p` in `from..=last_p` holding `(first.b, b2)` separated by `gap` and
/// satisfying their adjacent byte masks, or `data.len`.
pub fn next_pair_hit(
    data: &[u8],
    from: usize,
    last_p: usize,
    first: heme_regex::ReqByte,
    b2: u8,
    fold2: bool,
    gap: usize,
    min_after2: usize,
    prev2: heme_regex::ByteMask,
    next2: heme_regex::ByteMask,
) -> usize {
    if !first.fold && !fold2 {
        scan_pair_hit(
            data, from, last_p, first, b2, false, gap, min_after2, prev2, next2, false,
        )
    } else {
        scan_pair_hit(
            data, from, last_p, first, b2, fold2, gap, min_after2, prev2, next2, true,
        )
    }
}
