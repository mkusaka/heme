//! Whole-buffer byte prefilter derived from the parsed AST: every match is guaranteed to satisfy
//! it, so a line searcher can skip non-matching spans with SIMD and verify only candidate lines
//! with the DFA. Computed strictly from `Parsed` (after escapes, groups, quantifiers, and inline
//! `(?i)`/`(?-i)` have been resolved into scalar sets), so it stays sound for every pattern.
use crate::*;

mod extract;

pub(crate) use extract::*;

/// How common each byte is in ordinary text, in one part in 10,000: measured over English prose,
/// source code, and JSON logs, clamped so rare bytes stay distinguishable. Shared with callers
/// such as `bgrep` so byte frequency lives in one place.
pub static BYTE_FREQ: [u16; 256] = [
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 114, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
    1, 1175, 3, 640, 6, 2, 2, 7, 6, 61, 61, 30, 5, 255, 101, 155, 78, 163, 128, 151, 84, 89, 74,
    107, 62, 66, 62, 253, 15, 10, 36, 18, 10, 2, 13, 16, 15, 10, 16, 21, 5, 4, 22, 1, 4, 10, 8, 23,
    28, 11, 1, 14, 22, 31, 7, 8, 5, 1, 1, 15, 15, 5, 15, 1, 69, 141, 399, 124, 228, 240, 660, 116,
    101, 150, 278, 8, 45, 256, 144, 277, 320, 172, 16, 325, 481, 490, 177, 89, 68, 26, 75, 4, 50,
    24, 50, 1, 1, 2, 1, 1, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, 1, 4, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1,
];

/// An ASCII byte-membership mask: bits `0..63` in `lo`, `64..127` in `hi`, and `wide` when any
/// UTF-8 byte `>= 128` is permitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ByteMask {
    pub(crate) lo: usize,
    pub(crate) hi: usize,
    pub(crate) wide: bool,
}

impl ByteMask {
    /// Whether `b` is allowed by `m`.
    #[inline]
    pub fn allows(self, b: u8) -> bool {
        if b < 64 {
            ((self.lo >> b as usize) & 1) != 0
        } else if b < 128 {
            ((self.hi >> (b - 64) as usize) & 1) != 0
        } else {
            self.wide
        }
    }
}

/// One ASCII byte required inside every match. When `fold` is true, `b` is lowercase `'a'..'z'`
/// and `(x | 32u8) == b` matches exactly `{b, b - 32u8}` across all 256 byte values. `prev` and
/// `next` over-approximate the adjacent bytes when `min_before > 0` and `min_after > 0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReqByte {
    pub b: u8,
    pub fold: bool,
    pub min_before: usize,
    pub min_after: usize,
    pub prev: ByteMask,
    pub next: ByteMask,
}

/// A sound required-byte prefilter for an unanchored or anchored line search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prefilter {
    None,
    /// One required byte, plus an optional second required byte guaranteed to sit at least
    /// `after_gap` bytes later in the same match.
    Byte {
        anchor: ReqByte,
        has_after: bool,
        after_b: u8,
        after_fold: bool,
        after_gap: usize,
    },
    /// Two required bytes separated by an exact fixed distance `gap` (`1..=64`).
    Pair {
        first: ReqByte,
        b2: u8,
        fold2: bool,
        gap: usize,
        min_after2: usize,
        prev2: ByteMask,
        next2: ByteMask,
    },
}

pub(crate) const MASK_EMPTY: ByteMask = ByteMask {
    lo: 0,
    hi: 0,
    wide: false,
};

pub(crate) const MASK_ANY: ByteMask = ByteMask {
    lo: usize::MAX,
    hi: usize::MAX,
    wide: true,
};

pub(crate) const PREFILTER_MAX_REQS: usize = 64;

pub(crate) const PREFILTER_MAX_GAP: usize = 64;

pub(crate) const PREFILTER_MAX_UNROLL: usize = 8;

/// Byte-length bounds of one AST node; `max == std.u64.MAX` means unbounded, `dead` marks an
/// impossible empty character set so extraction conservatively returns `Prefilter.None`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ByteBounds {
    pub(crate) min: usize,
    pub(crate) max: usize,
    pub(crate) dead: bool,
}

/// Over-approximation of a node's leading or trailing byte; `ne` is true only when every match
/// of the node consumes at least one byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EdgeMask {
    pub(crate) mask: ByteMask,
    pub(crate) ne: bool,
}

/// One exact or ASCII-folded required byte recorded during the left-to-right AST walk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ReqEntry {
    pub(crate) b: u8,
    pub(crate) fold: bool,
    pub(crate) seg: usize,
    pub(crate) seg_off: usize,
    pub(crate) min_before: usize,
    pub(crate) max_before: usize,
    pub(crate) min_after: usize,
    pub(crate) prev: ByteMask,
    pub(crate) next: ByteMask,
    pub(crate) before: ByteMask,
}

/// Running position state during `pf_collect`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WalkState {
    pub(crate) seg: usize,
    pub(crate) seg_off: usize,
    pub(crate) min_before: usize,
    pub(crate) max_before: usize,
    pub(crate) seen_mask: ByteMask,
    pub(crate) reqs: Vec<ReqEntry>,
    pub(crate) dead: bool,
    pub(crate) raw_ill: bool,
}

/// Both scans borrow the literal stored once on `PikeProg`. Only the small skip descriptor
/// travels by value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LeadSkip {
    None,
    Exact {
        full: bool,
        o1: usize,
        c1: u8,
        o2: usize,
        c2: u8,
    },
    Fold {
        full: bool,
        o1: usize,
        c1: u8,
        m1: u8,
        o2: usize,
        c2: u8,
        m2: u8,
        fmask: usize,
    },
    Byte3 {
        a: u8,
        b: u8,
        c: u8,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LeadExtract {
    pub(crate) lead: LeadSkip,
    pub(crate) lit: String,
}

/// An ASCII lead can use memchr/memmem directly for its exact part. A folded
/// lead uses two probes and verifies the per-byte mask before reporting a hit.
pub(crate) fn extract_lead(parsed: &Parsed, wrap_word: bool) -> LeadExtract {
    let a = literal_prefix(
        &parsed.parts,
        &parsed.sets,
        parsed.root,
        0,
        LiteralUse::Lead,
    );
    let can_full =
        !a.extra && !wrap_word && !parsed.anchored && !parsed.mixed_anchor && !parsed.has_multiline;
    let bytes = &a.bytes[..];
    let mut exact: usize = 0;
    while exact < bytes.len() && ((a.fmask >> exact) & 1) == 0 {
        exact += 1;
    }
    if exact >= 2 || (can_full && exact == 1 && bytes.len() == 1) {
        let ex = &bytes[..exact];
        let probes = literal_probes(ex, 0, LiteralUse::Lead);
        return LeadExtract {
            lead: LeadSkip::Exact {
                full: can_full && exact == bytes.len(),
                o1: probes.o1,
                c1: probes.c1,
                o2: probes.o2,
                c2: probes.c2,
            },
            lit: from_utf8_lossy(ex),
        };
    }
    if a.fmask != 0 && !bytes.is_empty() {
        let probes = literal_probes(bytes, a.fmask, LiteralUse::Lead);
        return LeadExtract {
            lead: LeadSkip::Fold {
                full: can_full,
                o1: probes.o1,
                c1: probes.c1,
                m1: probes.m1,
                o2: probes.o2,
                c2: probes.c2,
                m2: probes.m2,
                fmask: a.fmask,
            },
            lit: from_utf8_lossy(bytes),
        };
    }
    if let SkipKind::Byte3 { a: upper, b, c } = a.twin {
        return LeadExtract {
            lead: LeadSkip::Byte3 { a: upper, b, c },
            lit: String::new(),
        };
    }
    LeadExtract {
        lead: LeadSkip::None,
        lit: String::new(),
    }
}

/// Exact ASCII per-byte folded equality against `lit` (lowercase where `fmask` bit is 1).
#[inline]
pub(crate) fn eq_fold_lit(d: &[u8], at: usize, lit: &[u8], fmask: usize) -> bool {
    assert!(at <= d.len() && d.len().wrapping_sub(at) >= lit.len());
    let mut k: usize = 0;
    while k < lit.len() {
        let mk: u8 = if ((fmask.wrapping_shr((k & 63) as u32)) & 1) != 0 {
            32
        } else {
            0
        };
        if (d[at.wrapping_add(k)] | mk) != lit[k] {
            return false;
        }
        k = k.wrapping_add(1);
    }
    true
}

#[cold]
pub(crate) fn fold_first_in_mask(
    d: &[u8],
    lit: &[u8],
    fmask: usize,
    base: usize,
    mask_in: usize,
) -> usize {
    assert!(base <= d.len() && lit.len() >= 2);
    let n = lit.len();
    let mut mask = mask_in;
    while mask != 0 {
        let cand = base.wrapping_add(mask.trailing_zeros() as usize);
        if cand <= d.len().wrapping_sub(n) && eq_fold_lit(d, cand, lit, fmask) {
            return cand;
        }
        mask = mask & mask.wrapping_sub(1);
    }
    d.len()
}

/// Earliest offset `>= from` in `d` matching folded ASCII `lit`, or `d.len`.
pub(crate) fn lead_fold_next(
    d: &[u8],
    from: usize,
    lit: &[u8],
    o1: usize,
    c1: u8,
    m1: u8,
    o2: usize,
    c2: u8,
    m2: u8,
    fmask: usize,
) -> usize {
    assert!(from <= d.len());
    let n = lit.len();
    if n == 0 {
        return from;
    }
    if d.len().wrapping_sub(from) < n {
        return d.len();
    }
    if n == 1 {
        return pf_scan_byte(d, from, d.len(), c1, m1 != 0);
    }
    let starts = d.len().wrapping_sub(from).wrapping_sub(n).wrapping_add(1);
    let mut at: usize = 0;
    if starts >= 64 && o1 < n && o2 < n {
        let a = &d[from.wrapping_add(o1)..from.wrapping_add(o1).wrapping_add(starts)];
        let b = &d[from.wrapping_add(o2)..from.wrapping_add(o2).wrapping_add(starts)];
        if a.len() == starts && b.len() == starts {
            let vm1 = U8x32::splat(m1);
            let vc1 = U8x32::splat(c1);
            let vm2 = U8x32::splat(m2);
            let vc2 = U8x32::splat(c2);
            if starts >= 128 {
                let lim128 = starts.wrapping_sub(128);
                while at <= lim128 {
                    let h0 =
                        (U8x32::load(a, at) | vm1).eq(vc1) & (U8x32::load(b, at) | vm2).eq(vc2);
                    let h1 = (U8x32::load(a, at.wrapping_add(32)) | vm1).eq(vc1)
                        & (U8x32::load(b, at.wrapping_add(32)) | vm2).eq(vc2);
                    let h2 = (U8x32::load(a, at.wrapping_add(64)) | vm1).eq(vc1)
                        & (U8x32::load(b, at.wrapping_add(64)) | vm2).eq(vc2);
                    let h3 = (U8x32::load(a, at.wrapping_add(96)) | vm1).eq(vc1)
                        & (U8x32::load(b, at.wrapping_add(96)) | vm2).eq(vc2);
                    if ((h0 | h1) | (h2 | h3)).any() {
                        let ma = h0.bitmask() as usize | ((h1.bitmask() as usize) << 32);
                        if ma != 0 {
                            let hit = fold_first_in_mask(d, lit, fmask, from.wrapping_add(at), ma);
                            if hit < d.len() {
                                return hit;
                            }
                        }
                        let mb = h2.bitmask() as usize | ((h3.bitmask() as usize) << 32);
                        if mb != 0 {
                            let hit = fold_first_in_mask(
                                d,
                                lit,
                                fmask,
                                from.wrapping_add(at).wrapping_add(64),
                                mb,
                            );
                            if hit < d.len() {
                                return hit;
                            }
                        }
                    }
                    at = at.wrapping_add(128);
                }
            }
            if at >= starts {
                return d.len();
            }
            if starts.wrapping_sub(at) >= 64 {
                let h0 = (U8x32::load(a, at) | vm1).eq(vc1) & (U8x32::load(b, at) | vm2).eq(vc2);
                let h1 = (U8x32::load(a, at.wrapping_add(32)) | vm1).eq(vc1)
                    & (U8x32::load(b, at.wrapping_add(32)) | vm2).eq(vc2);
                if (h0 | h1).any() {
                    let mask = h0.bitmask() as usize | ((h1.bitmask() as usize) << 32);
                    let hit = fold_first_in_mask(d, lit, fmask, from.wrapping_add(at), mask);
                    if hit < d.len() {
                        return hit;
                    }
                }
                at = at.wrapping_add(64);
                if at >= starts {
                    return d.len();
                }
            }
        }
    }
    let last = d.len().wrapping_sub(n).wrapping_add(o1).wrapping_add(1);
    let mut scan = from.wrapping_add(at).wrapping_add(o1);
    let f1 = m1 != 0;
    while scan < last {
        let hit = pf_scan_byte(d, scan, last, c1, f1);
        if hit >= last {
            return d.len();
        }
        let cand = hit.wrapping_sub(o1);
        if (d[cand.wrapping_add(o2)] | m2) == c2 && eq_fold_lit(d, cand, lit, fmask) {
            return cand;
        }
        scan = hit.wrapping_add(1);
    }
    d.len()
}

/// Earliest byte offset `>= from` in `d` where a match of `lead` can begin, or `d.len`.
pub(crate) fn lead_next(lead: LeadSkip, lit: &[u8], d: &[u8], from: usize) -> usize {
    assert!(from <= d.len());
    match lead {
        LeadSkip::None => from,
        LeadSkip::Exact { o1, c1, o2, c2, .. } => {
            if lit.len() >= 2 && d.len() - from >= 128 && o1 < lit.len() && o2 < lit.len() {
                find_exact_rare_simd(d, from, lit, o1, c1, o2, c2)
            } else {
                find_run(d, from, d.len(), lit)
            }
        }
        LeadSkip::Fold {
            o1,
            c1,
            m1,
            o2,
            c2,
            m2,
            fmask,
            ..
        } => lead_fold_next(d, from, lit, o1, c1, m1, o2, c2, m2, fmask),
        LeadSkip::Byte3 { a, b, c } => find_byte3(d, from, d.len(), a, b, c),
    }
}

/// Earliest offset `>= from` where `d[p]` lies in ASCII `lo..=lo+span` (`lo + span <= 127`), or `d.len`.
pub(crate) fn skip_range(d: &[u8], from: usize, lo: u8, span: u8) -> usize {
    assert!(from <= d.len());
    let mut at = from;
    if d.len().wrapping_sub(at) >= 64 {
        let lim64 = d.len().wrapping_sub(64);
        while at <= lim64 {
            let h0 = (U8x32::load(d, at) - U8x32::splat(lo)).le(span);
            let h1 = (U8x32::load(d, at.wrapping_add(32)) - U8x32::splat(lo)).le(span);
            if (h0 | h1).any() {
                let m = h0.bitmask() as usize | ((h1.bitmask() as usize) << 32);
                return at.wrapping_add(m.trailing_zeros() as usize);
            }
            at = at.wrapping_add(64);
        }
    }
    while d.len().wrapping_sub(at) >= 32 {
        let pm = (U8x32::load(d, at) - U8x32::splat(lo)).le(span).bitmask();
        if pm != 0 {
            return at.wrapping_add((pm as usize).trailing_zeros() as usize);
        }
        at = at.wrapping_add(32);
    }
    while at < d.len() {
        if d[at].wrapping_sub(lo) <= span {
            return at;
        }
        at = at.wrapping_add(1);
    }
    d.len()
}

/// Earliest offset `>= from` where `(d[p] | 32u8)` is `a`, `b`, or `c` (`a,b,c` in `'a'..'z'`), or `d.len`.
pub(crate) fn skip_fold3(d: &[u8], from: usize, a: u8, b: u8, c: u8) -> usize {
    assert!(from <= d.len());
    let mut at = from;
    if d.len().wrapping_sub(at) >= 64 {
        let lim64 = d.len().wrapping_sub(64);
        while at <= lim64 {
            let v0 = U8x32::load(d, at) | U8x32::splat(32);
            let v1 = U8x32::load(d, at.wrapping_add(32)) | U8x32::splat(32);
            let h0 = v0.eq(a) | v0.eq(b) | v0.eq(c);
            let h1 = v1.eq(a) | v1.eq(b) | v1.eq(c);
            if (h0 | h1).any() {
                let m = h0.bitmask() as usize | ((h1.bitmask() as usize) << 32);
                return at.wrapping_add(m.trailing_zeros() as usize);
            }
            at = at.wrapping_add(64);
        }
    }
    while d.len().wrapping_sub(at) >= 32 {
        let v = U8x32::load(d, at) | U8x32::splat(32);
        let pm = (v.eq(a) | v.eq(b) | v.eq(c)).bitmask();
        if pm != 0 {
            return at.wrapping_add((pm as usize).trailing_zeros() as usize);
        }
        at = at.wrapping_add(32);
    }
    while at < d.len() {
        let v = d[at] | 32;
        if v == a || v == b || v == c {
            return at;
        }
        at = at.wrapping_add(1);
    }
    d.len()
}

pub(crate) const PF_SWAR_LO: usize = 0x0101_0101_0101_0101;

pub(crate) const PF_SWAR_HI: usize = 0x8080_8080_8080_8080;

pub(crate) const PF_SWAR_CASE: usize = 0x2020_2020_2020_2020;

/// Long-span (`>= 128` B) AVX2 byte scan kept out-of-line so callers stay compact.
pub(crate) fn pf_scan_byte_far(d: &[u8], from: usize, to: usize, b: u8, fold: bool) -> usize {
    assert!(from <= to && to <= d.len());
    if fold {
        return find_byte2(d, from, to, b, b.wrapping_sub(32));
    }
    let mut at = from;
    if to.wrapping_sub(at) >= 32 {
        let pm = U8x32::load(d, at).eq(b).bitmask();
        if pm != 0 {
            return at.wrapping_add((pm as usize).trailing_zeros() as usize);
        }
        at = at.wrapping_add(32);
    }
    if to.wrapping_sub(at) >= 96 {
        let h0 = U8x32::load(d, at).eq(b);
        let h1 = U8x32::load(d, at.wrapping_add(32)).eq(b);
        let h2 = U8x32::load(d, at.wrapping_add(64)).eq(b);
        if ((h0 | h1) | h2).any() {
            let m0 = h0.bitmask() as usize | ((h1.bitmask() as usize) << 32);
            if m0 != 0 {
                return at.wrapping_add(m0.trailing_zeros() as usize);
            }
            let m1 = h2.bitmask() as usize;
            return at
                .wrapping_add(64)
                .wrapping_add(m1.trailing_zeros() as usize);
        }
        at = at.wrapping_add(96);
    }
    if to.wrapping_sub(at) >= 128 {
        let h0 = U8x32::load(d, at).eq(b);
        let h1 = U8x32::load(d, at.wrapping_add(32)).eq(b);
        let h2 = U8x32::load(d, at.wrapping_add(64)).eq(b);
        let h3 = U8x32::load(d, at.wrapping_add(96)).eq(b);
        if ((h0 | h1) | (h2 | h3)).any() {
            let m0 = h0.bitmask() as usize | ((h1.bitmask() as usize) << 32);
            if m0 != 0 {
                return at.wrapping_add(m0.trailing_zeros() as usize);
            }
            let m1 = h2.bitmask() as usize | ((h3.bitmask() as usize) << 32);
            return at
                .wrapping_add(64)
                .wrapping_add(m1.trailing_zeros() as usize);
        }
        at = at.wrapping_add(128);
    }
    find_byte(d, at, to, b)
}

/// Fast single/ASCII-folded byte scan in `d[from..to]`: inline 8B SWAR for `< 128` bytes
/// (1 mask even when `fold == true` via `| 0x20`), AVX2 `pf_scan_byte_far` for longer spans.
#[inline]
pub(crate) fn pf_scan_byte(d: &[u8], from: usize, to: usize, b: u8, fold: bool) -> usize {
    assert!(from <= to && to <= d.len());
    let mask: u8 = if fold { 32 } else { 0 };
    if from >= to {
        return to;
    }
    if (d[from] | mask) == b {
        return from;
    }
    let mut at = from.wrapping_add(1);
    if to.wrapping_sub(at) >= 128 {
        return pf_scan_byte_far(d, at, to, b, fold);
    }
    let pat = (b as usize).wrapping_mul(PF_SWAR_LO);
    let cm: usize = if fold { PF_SWAR_CASE } else { 0 };
    while to.wrapping_sub(at) >= 8 {
        let x = (load_u64_le(d, at) | cm) ^ pat;
        let h = x.wrapping_sub(PF_SWAR_LO) & !x & PF_SWAR_HI;
        if h != 0 {
            return at.wrapping_add(h.trailing_zeros() as usize >> 3);
        }
        at = at.wrapping_add(8);
    }
    while at < to {
        if (d[at] | mask) == b {
            return at;
        }
        at = at.wrapping_add(1);
    }
    to
}

#[inline]
pub(crate) fn inner_pair_ctx_ok(
    d: &[u8],
    p: usize,
    gap: usize,
    min_before: usize,
    min_after2: usize,
    prev: ByteMask,
    next: ByteMask,
    prev2: ByteMask,
    next2: ByteMask,
) -> bool {
    assert!(
        gap >= 1
            && p >= min_before
            && gap <= d.len()
            && p < d.len().wrapping_sub(gap)
            && min_after2 < d.len().wrapping_sub(p).wrapping_sub(gap)
    );
    (min_before == 0 || prev.allows(d[p.wrapping_sub(1)]))
        && next.allows(d[p.wrapping_add(1)])
        && prev2.allows(d[p.wrapping_add(gap).wrapping_sub(1)])
        && (min_after2 == 0 || next2.allows(d[p.wrapping_add(gap).wrapping_add(1)]))
}

#[cold]
pub(crate) fn inner_pair_first_in_mask(
    d: &[u8],
    base: usize,
    end_p: usize,
    gap: usize,
    min_before: usize,
    min_after2: usize,
    prev: ByteMask,
    next: ByteMask,
    prev2: ByteMask,
    next2: ByteMask,
    mask_in: usize,
) -> usize {
    assert!(
        gap >= 1
            && gap <= d.len()
            && min_after2 <= d.len().wrapping_sub(gap)
            && end_p == d.len().wrapping_sub(gap).wrapping_sub(min_after2)
            && base >= min_before
            && base <= end_p
    );
    let mut mask = mask_in;
    while mask != 0 {
        let tz = mask.trailing_zeros() as usize;
        if tz >= end_p.wrapping_sub(base) {
            return d.len();
        }
        let p = base.wrapping_add(tz);
        if inner_pair_ctx_ok(d, p, gap, min_before, min_after2, prev, next, prev2, next2) {
            return p;
        }
        mask = mask & mask.wrapping_sub(1);
    }
    d.len()
}

/// Earliest offset `p` in `from + min_before .. d.len - gap - min_after2` satisfying a fixed-gap
/// `InnerSkip.Pair` anchor and its adjacent byte masks, or `d.len`.
/// Mirrors `lead_fold_next` with a 4×-unrolled 128 B/iter dual-probe `u8x32` loop (plus 64 B /
/// 32 B steps and a `pf_scan_byte` tail) so common primary bytes (e.g. `'h'` in Unicode
/// `(?i)sherlock`) never drop out of SIMD on every single-byte hit. Keep the `u8x32.load`
/// expressions inline (like `lead_fold_next`) so `prove` eliminates every inner-loop bounds check.
pub(crate) fn inner_pair_find(
    d: &[u8],
    from: usize,
    b1: u8,
    fold1: bool,
    b2: u8,
    fold2: bool,
    gap: usize,
    pick2: bool,
    min_before: usize,
    min_after2: usize,
    prev: ByteMask,
    next: ByteMask,
    prev2: ByteMask,
    next2: ByteMask,
) -> usize {
    assert!(from <= d.len());
    let avail = d.len().wrapping_sub(from);
    if gap == 0
        || min_before >= avail
        || avail.wrapping_sub(min_before) <= gap
        || avail.wrapping_sub(min_before).wrapping_sub(gap) <= min_after2
    {
        return d.len();
    }
    let start_p = from.wrapping_add(min_before);
    let end_p = d.len().wrapping_sub(gap).wrapping_sub(min_after2);
    let starts = end_p.wrapping_sub(start_p);
    let mut at: usize = 0;
    if starts >= 32 {
        let a = &d[start_p..end_p];
        let b = &d[start_p.wrapping_add(gap)..end_p.wrapping_add(gap)];
        if a.len() == starts && b.len() == starts {
            let vm1 = U8x32::splat(if fold1 { 32 } else { 0 });
            let vc1 = U8x32::splat(b1);
            let vm2 = U8x32::splat(if fold2 { 32 } else { 0 });
            let vc2 = U8x32::splat(b2);
            if starts >= 128 {
                let lim128 = starts.wrapping_sub(128);
                while at <= lim128 {
                    let h0 =
                        (U8x32::load(a, at) | vm1).eq(vc1) & (U8x32::load(b, at) | vm2).eq(vc2);
                    let h1 = (U8x32::load(a, at.wrapping_add(32)) | vm1).eq(vc1)
                        & (U8x32::load(b, at.wrapping_add(32)) | vm2).eq(vc2);
                    let h2 = (U8x32::load(a, at.wrapping_add(64)) | vm1).eq(vc1)
                        & (U8x32::load(b, at.wrapping_add(64)) | vm2).eq(vc2);
                    let h3 = (U8x32::load(a, at.wrapping_add(96)) | vm1).eq(vc1)
                        & (U8x32::load(b, at.wrapping_add(96)) | vm2).eq(vc2);
                    if ((h0 | h1) | (h2 | h3)).any() {
                        let ma = h0.bitmask() as usize | ((h1.bitmask() as usize) << 32);
                        if ma != 0 {
                            let hit = inner_pair_first_in_mask(
                                d,
                                start_p.wrapping_add(at),
                                end_p,
                                gap,
                                min_before,
                                min_after2,
                                prev,
                                next,
                                prev2,
                                next2,
                                ma,
                            );
                            if hit < d.len() {
                                return hit;
                            }
                        }
                        let mb = h2.bitmask() as usize | ((h3.bitmask() as usize) << 32);
                        if mb != 0 {
                            let hit = inner_pair_first_in_mask(
                                d,
                                start_p.wrapping_add(at).wrapping_add(64),
                                end_p,
                                gap,
                                min_before,
                                min_after2,
                                prev,
                                next,
                                prev2,
                                next2,
                                mb,
                            );
                            if hit < d.len() {
                                return hit;
                            }
                        }
                    }
                    at = at.wrapping_add(128);
                }
            }
            if at >= starts {
                return d.len();
            }
            if starts.wrapping_sub(at) >= 64 {
                let h0 = (U8x32::load(a, at) | vm1).eq(vc1) & (U8x32::load(b, at) | vm2).eq(vc2);
                let h1 = (U8x32::load(a, at.wrapping_add(32)) | vm1).eq(vc1)
                    & (U8x32::load(b, at.wrapping_add(32)) | vm2).eq(vc2);
                if (h0 | h1).any() {
                    let mask = h0.bitmask() as usize | ((h1.bitmask() as usize) << 32);
                    let hit = inner_pair_first_in_mask(
                        d,
                        start_p.wrapping_add(at),
                        end_p,
                        gap,
                        min_before,
                        min_after2,
                        prev,
                        next,
                        prev2,
                        next2,
                        mask,
                    );
                    if hit < d.len() {
                        return hit;
                    }
                }
                at = at.wrapping_add(64);
                if at >= starts {
                    return d.len();
                }
            }
            if starts.wrapping_sub(at) >= 32 {
                let pm = ((U8x32::load(a, at) | vm1).eq(vc1) & (U8x32::load(b, at) | vm2).eq(vc2))
                    .bitmask();
                if pm != 0 {
                    let hit = inner_pair_first_in_mask(
                        d,
                        start_p.wrapping_add(at),
                        end_p,
                        gap,
                        min_before,
                        min_after2,
                        prev,
                        next,
                        prev2,
                        next2,
                        pm as usize,
                    );
                    if hit < d.len() {
                        return hit;
                    }
                }
                at = at.wrapping_add(32);
                if at >= starts {
                    return d.len();
                }
            }
        }
    }
    let sb: u8 = if pick2 { b2 } else { b1 };
    let sf = if pick2 { fold2 } else { fold1 };
    let ob: u8 = if pick2 { b1 } else { b2 };
    let om: u8 = if pick2 {
        if fold1 { 32 } else { 0 }
    } else {
        if fold2 { 32 } else { 0 }
    };
    let soff: usize = if pick2 { gap } else { 0 };
    let ooff: usize = if pick2 { 0 } else { gap };
    let end_s = end_p.wrapping_add(soff);
    let mut scan = start_p.wrapping_add(at).wrapping_add(soff);
    while scan < end_s {
        let hs = pf_scan_byte(d, scan, end_s, sb, sf);
        if hs >= end_s {
            return d.len();
        }
        let p = hs.wrapping_sub(soff);
        if (d[p.wrapping_add(ooff)] | om) == ob
            && inner_pair_ctx_ok(d, p, gap, min_before, min_after2, prev, next, prev2, next2)
        {
            return p;
        }
        scan = hs.wrapping_add(1);
    }
    d.len()
}

/// Earliest offset `>= from` matching an inner anchor (`d.len` if none).
pub(crate) fn inner_find_hit(inner: InnerSkip, d: &[u8], from: usize) -> usize {
    assert!(from <= d.len());
    match inner {
        InnerSkip::None => from,
        InnerSkip::Byte {
            b,
            fold,
            min_before,
            min_after,
            prev,
            next,
            ..
        } => {
            let avail = d.len().wrapping_sub(from);
            if min_before >= avail || avail.wrapping_sub(min_before) <= min_after {
                return d.len();
            }
            let end_p = d.len().wrapping_sub(min_after);
            let mut scan = from.wrapping_add(min_before);
            while scan < end_p {
                let hit = pf_scan_byte(d, scan, end_p, b, fold);
                if hit >= end_p {
                    return d.len();
                }
                if (min_before == 0 || prev.allows(d[hit.wrapping_sub(1)]))
                    && (min_after == 0 || next.allows(d[hit.wrapping_add(1)]))
                {
                    return hit;
                }
                scan = hit.wrapping_add(1);
            }
            d.len()
        }
        InnerSkip::Pair {
            b1,
            fold1,
            b2,
            fold2,
            gap,
            pick2,
            min_before,
            min_after2,
            prev,
            next,
            prev2,
            next2,
            ..
        } => inner_pair_find(
            d, from, b1, fold1, b2, fold2, gap, pick2, min_before, min_after2, prev, next, prev2,
            next2,
        ),
    }
}

/// Last newline (`0x0a`) in `d[floor..hit]`, returning `nl + 1`, or `floor` when none.
/// Scans backward in 32-byte `u8x32` blocks (`leading_zeros` picks the last newline) and never
/// loads below `floor`.
#[inline]
pub(crate) fn rfind_nl_after(d: &[u8], floor: usize, hit: usize) -> usize {
    assert!(floor <= hit && hit <= d.len());
    let mut p = hit;
    while p.wrapping_sub(floor) >= 32 {
        let base = p.wrapping_sub(32);
        let pm = U8x32::load(d, base).eq(10).bitmask();
        if pm != 0 {
            return base
                .wrapping_add(32)
                .wrapping_sub(pm.leading_zeros() as usize);
        }
        p = base;
    }
    while p > floor {
        p = p.wrapping_sub(1);
        if d[p] == 10 {
            return p.wrapping_add(1);
        }
    }
    floor
}

/// Minimum bytes before `inner`'s anchor byte.
#[inline(always)]
pub(crate) fn inner_min_before(inner: InnerSkip) -> usize {
    match inner {
        InnerSkip::None => 0,
        InnerSkip::Byte { min_before, .. } => min_before,
        InnerSkip::Pair { min_before, .. } => min_before,
    }
}

/// Back `floor` up over at most 3 UTF-8 continuation bytes so a bounded skip never splits a
/// valid multi-byte scalar (which would decode as ill-formed UTF-8 and corrupt `\b`/`\B`).
#[inline]
pub(crate) fn align_utf8_floor(d: &[u8], from: usize, floor: usize) -> usize {
    assert!(from <= floor && floor <= d.len());
    let mut p = floor;
    let mut steps: usize = 0;
    while p > from && p < d.len() && (d[p] & 192) == 128 && steps < 3 {
        p = p.wrapping_sub(1);
        steps = steps.wrapping_add(1);
    }
    p
}

/// Safe match-start floor derived from `inner` hit `hit` when searching from `from`.
#[inline]
pub(crate) fn inner_start_floor(inner: InnerSkip, d: &[u8], from: usize, hit: usize) -> usize {
    assert!(from <= hit && hit <= d.len());
    match inner {
        InnerSkip::None => from,
        InnerSkip::Byte {
            max_before,
            line_bound,
            before,
            use_before,
            ..
        }
        | InnerSkip::Pair {
            max_before,
            line_bound,
            before,
            use_before,
            ..
        } => {
            let cap: usize =
                if !line_bound && hit > max_before && hit.wrapping_sub(max_before) > from {
                    hit.wrapping_sub(max_before)
                } else {
                    from
                };
            if use_before {
                let mut p = hit;
                while p > cap && before.allows(d[p.wrapping_sub(1)]) {
                    p = p.wrapping_sub(1);
                }
                return if p > from && p < d.len() && (d[p] & 192) == 128 {
                    align_utf8_floor(d, from, p)
                } else {
                    p
                };
            }
            if !line_bound {
                if cap > from {
                    align_utf8_floor(d, from, cap)
                } else {
                    from
                }
            } else {
                rfind_nl_after(d, from, hit)
            }
        }
    }
}

/// Line-bounded filters are useful only with enough input to skip. For a common byte
/// sample the first block: scan directly if it is already there, but retain the SIMD
/// rejection when the entire haystack lacks it.
#[inline]
pub(crate) fn inner_ready(inner: InnerSkip, d: &[u8], from: usize) -> bool {
    match inner {
        InnerSkip::None => false,
        InnerSkip::Byte {
            line_bound,
            b,
            fold,
            ..
        } => {
            if !line_bound {
                return true;
            }
            let freq = entry_freq(b, fold);
            if freq <= 16 {
                return d.len() - from >= 32;
            }
            if d.len() - from < 128 {
                return false;
            }
            freq <= 250 || pf_scan_byte(d, from, from + 128, b, fold) == from + 128
        }
        InnerSkip::Pair { line_bound, .. } => !line_bound || d.len() - from >= 128,
    }
}

/// Whether `inner` should take precedence over `lead` (e.g. `(?i)service` Unicode `s`/`ſ` twin).
pub(crate) fn prefer_inner(lead: LeadSkip, inner: InnerSkip) -> bool {
    // A distant fixed anchor points back to an exact start, even beyond the prefix cap.
    match inner {
        InnerSkip::Byte {
            min_before,
            max_before,
            ..
        }
        | InnerSkip::Pair {
            min_before,
            max_before,
            ..
        } => {
            if min_before >= PREFILTER_MAX_REQS && min_before == max_before {
                return true;
            }
        }
        InnerSkip::None => {
            return false;
        }
    }
    match lead {
        LeadSkip::None => true,
        LeadSkip::Byte3 { .. } => true,
        LeadSkip::Fold { full, o1, o2, .. } => !full && o1 == o2,
        LeadSkip::Exact { .. } => false,
    }
}

/// Compress a 128-bit ASCII start-byte mask (`lo` = `0..63`, `hi` = `64..127`) into `SkipKind`.
pub(crate) fn skip_from_ascii_mask(lo_mask: usize, hi_mask: usize) -> SkipKind {
    let mut cnt: usize = 0;
    let mut b0: u8 = 0;
    let mut b1: u8 = 0;
    let mut b2: u8 = 0;
    let mut lo: u8 = 128;
    let mut hi: u8 = 0;
    for b in 0..128usize {
        let on = if b < 64 {
            ((lo_mask >> b) & 1) != 0
        } else {
            ((hi_mask >> (b - 64)) & 1) != 0
        };
        if on {
            let bu = b as u8;
            if cnt == 0 {
                b0 = bu;
                lo = bu;
            } else if cnt == 1 {
                b1 = bu;
            } else if cnt == 2 {
                b2 = bu;
            }
            hi = bu;
            cnt += 1;
        }
    }
    if cnt == 0 {
        return SkipKind::None;
    }
    if cnt == 1 {
        return SkipKind::Byte { b: b0 };
    }
    if cnt == 2 {
        return SkipKind::Byte2 { a: b0, b: b1 };
    }
    if cnt == 3 {
        return SkipKind::Byte3 {
            a: b0,
            b: b1,
            c: b2,
        };
    }
    // Exact symmetric ASCII letter pairs `{c, c + 32}` (4 or 6 bytes -> Fold2 / Fold3).
    if lo_mask == 0 && (cnt == 4 || cnt == 6) {
        let up = (hi_mask >> 1) & 0x3ff_ffff;
        let dn = (hi_mask >> 33) & 0x3ff_ffff;
        let only_alpha = (hi_mask & !((0x3ff_ffff << 1) | (0x3ff_ffff << 33))) == 0;
        if only_alpha && up == dn {
            let mut fc: usize = 0;
            let mut f0: u8 = 0;
            let mut f1: u8 = 0;
            let mut f2: u8 = 0;
            for k in 0..26usize {
                if ((dn >> k) & 1) != 0 {
                    let ch = (97 + k) as u8;
                    if fc == 0 {
                        f0 = ch;
                    } else if fc == 1 {
                        f1 = ch;
                    } else {
                        f2 = ch;
                    }
                    fc += 1;
                }
            }
            if fc == 2 {
                return SkipKind::Fold2 { a: f0, b: f1 };
            }
            if fc == 3 {
                return SkipKind::Fold3 {
                    a: f0,
                    b: f1,
                    c: f2,
                };
            }
        }
    }
    if hi.wrapping_sub(lo) <= 32 {
        SkipKind::Range {
            lo,
            span: hi.wrapping_sub(lo),
        }
    } else {
        SkipKind::None
    }
}

/// Compress a non-empty pure-ASCII `EdgeMask` into `SkipKind` (or `SkipKind.None` when empty/wide).
#[inline]
pub(crate) fn edge_to_ascii_skip(em: EdgeMask) -> SkipKind {
    if !em.ne || em.mask.wide {
        return SkipKind::None;
    }
    skip_from_ascii_mask(em.mask.lo, em.mask.hi)
}

/// Extract a sound ASCII leading `SkipKind` from a parsed AST (used by PikeVM).
pub(crate) fn extract_ast_skip(parsed: &Parsed) -> SkipKind {
    edge_to_ascii_skip(pf_edge(
        &parsed.parts,
        &parsed.sets,
        parsed.root,
        EdgeSide::First,
        0,
    ))
}

/// Fast 1-byte inline check whether `v` can leave an idle state under `skip`.
// Wrapping `v - lo` checks `lo <= v <= lo + span` in one unsigned compare.
#[inline]
pub(crate) fn skip_hits_byte(skip: SkipKind, v: u8) -> bool {
    match skip {
        SkipKind::None => true,
        SkipKind::Byte { b } => v == b,
        SkipKind::Byte2 { a, b } => v == a || v == b,
        SkipKind::Byte3 { a, b, c } => v == a || v == b || v == c,
        SkipKind::Fold2 { a, b } => {
            let lv = v | 32;
            lv == a || lv == b
        }
        SkipKind::Fold3 { a, b, c } => {
            let lv = v | 32;
            lv == a || lv == b || lv == c
        }
        SkipKind::Range { lo, span } => v.wrapping_sub(lo) <= span,
    }
}

/// Earliest offset `>= from` in `d` matching `skip`, or `d.len`.
/// Shares one `find_byte3` call site across `Byte2`/`Byte3` so ELF stays compact.
#[inline]
pub(crate) fn skip_next(skip: SkipKind, d: &[u8], from: usize) -> usize {
    assert!(from <= d.len());
    match skip {
        SkipKind::None => from,
        SkipKind::Byte { b } => find_byte(d, from, d.len(), b),
        SkipKind::Byte2 { a, b } => find_byte3(d, from, d.len(), a, b, b),
        SkipKind::Byte3 { a, b, c } => find_byte3(d, from, d.len(), a, b, c),
        SkipKind::Fold2 { a, b } => skip_fold3(d, from, a, b, b),
        SkipKind::Fold3 { a, b, c } => skip_fold3(d, from, a, b, c),
        SkipKind::Range { lo, span } => skip_range(d, from, lo, span),
    }
}
