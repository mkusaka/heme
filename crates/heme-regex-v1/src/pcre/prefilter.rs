//! Sound AST prefilter analysis and SIMD candidate scanners for `PcreMatcher`.
//!
//! Walks the parsed `PcreAst` (where escapes, character classes, inline `(?i)`/`(?-i)`/`(?u)`/`(?-u)`,
//! and Unicode case-folding including `s`/`S`/`ſ` and `k`/`K`/`K` are already resolved into `Set`s)
//! to extract 100% sound whole-buffer and match-start prefilters with zero false negatives:
//! - Required literals (from main body, positive lookahead, positive lookbehind, and `\K`),
//! - Fixed-offset prefix + lookbehind literals (`(?<=LIT1)LIT2` with `behind_shift`),
//! - Required top-level alternation literals (`2..=8` branches where every branch has a literal),
//! - Start-byte `SkipKind` + 4-byte fixed-offset `ByteMask`s (intersected with leading `(?=...)`),
//! - Leading `\b` AVX2 ASCII word-start scanner (conservatively preserving all non-ASCII bytes).
use crate::*;

mod extract;

pub(crate) use extract::*;

/// Maximum number of required literal runs collected during AST walk.
pub(crate) const PCRE_MAX_RUNS: usize = 32;

/// Maximum number of top-level alternation branches tracked by `PcreBufPf.AltLits`.
pub(crate) const PCRE_MAX_ALT_LITS: usize = 8;

/// One sound required literal (exact UTF-8 or per-byte ASCII-folded) plus AVX2 probe metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PcreLitSpec {
    pub(crate) bytes: Vec<u8>,
    pub(crate) fmask: usize,
    pub(crate) o1: usize,
    pub(crate) c1: u8,
    pub(crate) m1: u8,
    pub(crate) o2: usize,
    pub(crate) c2: u8,
    pub(crate) m2: u8,
    pub(crate) any_fold: bool,
    pub(crate) has_nl: bool,
    pub(crate) has_cr: bool,
    pub(crate) score: usize,
    /// Byte mask a match's scalar immediately before this literal must satisfy. Only used by
    /// whole-buffer candidate scanners; `pre_ne` is false when no sound constraint exists.
    pub(crate) pre: ByteMask,
    pub(crate) pre_ne: bool,
}

/// Whole-buffer SIMD candidate-line prefilter mode used by line searchers such as `bgrep -P`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PcreBufPf {
    /// No whole-buffer literal/ASCII-skip prefilter; scan line-by-line with `PcreScratch`.
    None,
    /// One rarest required literal (optionally anchored at byte 0 of line).
    Lit1 {
        req: PcreLitSpec,
        at_line_start: bool,
    },
    /// Two required literals: scan whole buffer for rarer `req1`, verify `req2` on candidate line.
    Lit2 {
        req1: PcreLitSpec,
        req2: PcreLitSpec,
        at_line_start: bool,
    },
    /// Top-level alternation where every branch (`2..=8`) has a required literal.
    AltLits {
        lits: Vec<PcreLitSpec>,
        any_nl: bool,
        any_cr: bool,
    },
    /// No required literal, but match-start is an ASCII-only `SkipKind` (e.g. `[A-Z]` range).
    StartSkip { kind: SkipKind },
}

/// Match-start jump strategy used inside `PcreMatcher.find_at` / `pcre_search_into_scratch`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PcreStartScan {
    /// No SIMD start jump; step UTF-8 positions guarded by `start_mask` and `pos_masks`.
    None,
    /// Required literal at `pos - behind_shift` (`0` = prefix literal, `> 0` = fixed `PosBehind`).
    Lit {
        lit: PcreLitSpec,
        behind_shift: usize,
    },
    /// SIMD start-byte skip (`Byte`, `Byte2`, `Byte3`, `Fold2`, `Fold3`, `Range`).
    Skip { kind: SkipKind },
    /// Leading `\b` + word-char start: AVX2 32-byte word-start scanner on ASCII, conservative on wide.
    WordStart { word_set_id: u32 },
}

/// Up to 4 fixed-offset ASCII `ByteMask`s starting at match-execution offset `pos + 0..3`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PcrePosMasks {
    pub(crate) len: u8,
    pub(crate) m0: ByteMask,
    pub(crate) m1: ByteMask,
    pub(crate) m2: ByteMask,
    pub(crate) m3: ByteMask,
}

/// Complete compiled prefilter plan stored on `PcreMatcher`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PcrePlan {
    pub(crate) start_scan: PcreStartScan,
    pub(crate) start_mask: ByteMask,
    pub(crate) pos_masks: PcrePosMasks,
    pub(crate) min_match_bytes: usize,
    pub(crate) min_behind_bytes: usize,
    pub(crate) min_line_bytes: usize,
    pub(crate) buf_pf: PcreBufPf,
    /// Candidate-start anchor: a leading possessive `X+` (with optional `Y*` gap) before a
    /// mandatory literal, so a search only tries starts inside the maximal `X` run before each
    /// literal hit. `use_lit == false` keeps only the run-end skip.
    pub(crate) anchor: PcreRunAnchor,
}

/// Start-position anchor derived from the compiled program (see `PcrePlan.anchor`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PcreRunAnchor {
    pub(crate) ok: bool,
    pub(crate) use_lit: bool,
    pub(crate) lit: PcreLitSpec,
    pub(crate) x_set: u32,
    pub(crate) has_gap: bool,
    pub(crate) gap_set: u32,
    /// First byte a match may need right after the `X+` run (sound run-end skip).
    pub(crate) follow_mask: ByteMask,
    pub(crate) run_skip_ok: bool,
}

pub(crate) fn pcre_run_anchor_none() -> PcreRunAnchor {
    PcreRunAnchor {
        ok: false,
        use_lit: false,
        lit: pcre_lit_finish(Vec::new(), 0),
        x_set: 0,
        has_gap: false,
        gap_set: 0,
        follow_mask: MASK_ANY,
        run_skip_ok: false,
    }
}

/// Build a `PcreLitSpec` with optimal 2-byte AVX2 probe offsets and rarity score.
pub(crate) fn pcre_lit_finish(bytes: Vec<u8>, fmask: usize) -> PcreLitSpec {
    let probes = literal_probes(&bytes[..], fmask, LiteralUse::Probe);
    PcreLitSpec {
        bytes,
        fmask,
        o1: probes.o1,
        c1: probes.c1,
        m1: probes.m1,
        o2: probes.o2,
        c2: probes.c2,
        m2: probes.m2,
        any_fold: fmask != 0,
        has_nl: probes.has_nl,
        has_cr: probes.has_cr,
        score: probes.score,
        pre: MASK_ANY,
        pre_ne: false,
    }
}

pub(crate) fn pcre_lit_clone(lit: &PcreLitSpec) -> PcreLitSpec {
    PcreLitSpec {
        bytes: lit.bytes.clone(),
        fmask: lit.fmask,
        o1: lit.o1,
        c1: lit.c1,
        m1: lit.m1,
        o2: lit.o2,
        c2: lit.c2,
        m2: lit.m2,
        any_fold: lit.any_fold,
        has_nl: lit.has_nl,
        has_cr: lit.has_cr,
        score: lit.score,
        pre: lit.pre,
        pre_ne: lit.pre_ne,
    }
}

#[inline]
pub(crate) fn pcre_exact_holds(d: &[u8], at: usize, bv: &[u8]) -> bool {
    at <= d.len() && d.len().wrapping_sub(at) >= bv.len() && lead_exact_eq(d, at, bv)
}

pub(crate) fn pcre_next_byte256(a: &[u8], from: usize, c: u8) -> usize {
    let n = a.len();
    if from >= n {
        return n;
    }
    let mut at = from;
    let vc = U8x32::splat(c);
    if n.wrapping_sub(at) >= 32 {
        let pm0 = U8x32::load(a, at).eq(vc).bitmask();
        if pm0 != 0 {
            return at.wrapping_add((pm0 as usize).trailing_zeros() as usize);
        }
        at = at.wrapping_add(32);
    }
    if n >= 256 && at <= n.wrapping_sub(256) {
        let lim256 = n.wrapping_sub(256);
        while at <= lim256 {
            let h0 = U8x32::load(a, at).eq(vc);
            let h1 = U8x32::load(a, at.wrapping_add(32)).eq(vc);
            let h2 = U8x32::load(a, at.wrapping_add(64)).eq(vc);
            let h3 = U8x32::load(a, at.wrapping_add(96)).eq(vc);
            let h4 = U8x32::load(a, at.wrapping_add(128)).eq(vc);
            let h5 = U8x32::load(a, at.wrapping_add(160)).eq(vc);
            let h6 = U8x32::load(a, at.wrapping_add(192)).eq(vc);
            let h7 = U8x32::load(a, at.wrapping_add(224)).eq(vc);
            if (((h0 | h1) | (h2 | h3)) | ((h4 | h5) | (h6 | h7))).any() {
                let m01 = h0.bitmask() as usize | ((h1.bitmask() as usize) << 32);
                if m01 != 0 {
                    return at.wrapping_add(m01.trailing_zeros() as usize);
                }
                let m23 = h2.bitmask() as usize | ((h3.bitmask() as usize) << 32);
                if m23 != 0 {
                    return at
                        .wrapping_add(64)
                        .wrapping_add(m23.trailing_zeros() as usize);
                }
                let m45 = h4.bitmask() as usize | ((h5.bitmask() as usize) << 32);
                if m45 != 0 {
                    return at
                        .wrapping_add(128)
                        .wrapping_add(m45.trailing_zeros() as usize);
                }
                let m67 = h6.bitmask() as usize | ((h7.bitmask() as usize) << 32);
                return at
                    .wrapping_add(192)
                    .wrapping_add(m67.trailing_zeros() as usize);
            }
            at = at.wrapping_add(256);
        }
    }
    while n.wrapping_sub(at) >= 32 {
        let pm = U8x32::load(a, at).eq(vc).bitmask();
        if pm != 0 {
            return at.wrapping_add((pm as usize).trailing_zeros() as usize);
        }
        at = at.wrapping_add(32);
    }
    while at < n {
        if a[at] == c {
            return at;
        }
        at = at.wrapping_add(1);
    }
    n
}

pub(crate) fn pcre_next_pair128(a: &[u8], b: &[u8], from: usize, c1: u8, c2: u8) -> usize {
    let n = a.len();
    if b.len() != n || from >= n {
        return n;
    }
    let mut at = from;
    let vc1 = U8x32::splat(c1);
    let vc2 = U8x32::splat(c2);
    if n.wrapping_sub(at) >= 32 {
        let pm0 = (U8x32::load(a, at).eq(vc1) & U8x32::load(b, at).eq(vc2)).bitmask();
        if pm0 != 0 {
            return at.wrapping_add((pm0 as usize).trailing_zeros() as usize);
        }
        at = at.wrapping_add(32);
    }
    if n >= 128 && at <= n.wrapping_sub(128) {
        let lim128 = n.wrapping_sub(128);
        while at <= lim128 {
            let h0 = U8x32::load(a, at).eq(vc1) & U8x32::load(b, at).eq(vc2);
            let h1 = U8x32::load(a, at.wrapping_add(32)).eq(vc1)
                & U8x32::load(b, at.wrapping_add(32)).eq(vc2);
            let h2 = U8x32::load(a, at.wrapping_add(64)).eq(vc1)
                & U8x32::load(b, at.wrapping_add(64)).eq(vc2);
            let h3 = U8x32::load(a, at.wrapping_add(96)).eq(vc1)
                & U8x32::load(b, at.wrapping_add(96)).eq(vc2);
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
        let pm = (U8x32::load(a, at).eq(vc1) & U8x32::load(b, at).eq(vc2)).bitmask();
        if pm != 0 {
            return at.wrapping_add((pm as usize).trailing_zeros() as usize);
        }
        at = at.wrapping_add(32);
    }
    while at < n {
        if a[at] == c1 && b[at] == c2 {
            return at;
        }
        at = at.wrapping_add(1);
    }
    n
}

pub(crate) fn pcre_exact_lit_find(lit: &PcreLitSpec, d: &[u8], from: usize) -> usize {
    let bv = &lit.bytes[..];
    let m = bv.len();
    if from >= d.len() || d.len().wrapping_sub(from) < m {
        return d.len();
    }
    if lit.o1 >= m || lit.o2 >= m {
        return find_run(d, from, d.len(), bv);
    }
    let starts = d.len().wrapping_sub(from).wrapping_sub(m).wrapping_add(1);
    let a = &d[from.wrapping_add(lit.o1)..from.wrapping_add(lit.o1).wrapping_add(starts)];
    if a.len() != starts {
        return find_run(d, from, d.len(), bv);
    }
    let mut at: usize = 0;
    if starts >= 2048 {
        let mut fp: usize = 0;
        while at < starts {
            let hit = pcre_next_byte256(a, at, lit.c1);
            if hit >= starts {
                return d.len();
            }
            if pcre_exact_holds(d, from.wrapping_add(hit), bv) {
                return from.wrapping_add(hit);
            }
            fp = fp.wrapping_add(1);
            at = hit.wrapping_add(1);
            if fp >= 8 && at < fp.wrapping_mul(2048) {
                break;
            }
        }
    }
    if lit.o1 == lit.o2 {
        while at < starts {
            let hit = pcre_next_byte256(a, at, lit.c1);
            if hit >= starts {
                return d.len();
            }
            if pcre_exact_holds(d, from.wrapping_add(hit), bv) {
                return from.wrapping_add(hit);
            }
            at = hit.wrapping_add(1);
        }
        return d.len();
    }
    let b = &d[from.wrapping_add(lit.o2)..from.wrapping_add(lit.o2).wrapping_add(starts)];
    if b.len() != starts {
        return find_run(d, from, d.len(), bv);
    }
    while at < starts {
        let hit = pcre_next_pair128(a, b, at, lit.c1, lit.c2);
        if hit >= starts {
            return d.len();
        }
        if pcre_exact_holds(d, from.wrapping_add(hit), bv) {
            return from.wrapping_add(hit);
        }
        at = hit.wrapping_add(1);
    }
    d.len()
}

/// Earliest occurrence `>= from` of `lit` in `d`, or `d.len`.
#[inline]
pub(crate) fn pcre_lit_find(lit: &PcreLitSpec, d: &[u8], from: usize) -> usize {
    let bv = &lit.bytes[..];
    if bv.is_empty() {
        return if from <= d.len() { from } else { d.len() };
    }
    if from >= d.len() || d.len() - from < bv.len() {
        return d.len();
    }
    if !lit.any_fold {
        if bv.len() == 1 {
            find_byte(d, from, d.len(), bv[0])
        } else {
            pcre_exact_lit_find(lit, d, from)
        }
    } else {
        lead_fold_next(
            d, from, bv, lit.o1, lit.c1, lit.m1, lit.o2, lit.c2, lit.m2, lit.fmask,
        )
    }
}

/// Exact or per-byte ASCII-folded check of `lit` at `d[at..]`.
#[inline]
pub(crate) fn pcre_lit_holds_at(lit: &PcreLitSpec, d: &[u8], at: usize) -> bool {
    let bv = &lit.bytes[..];
    if at > d.len() || d.len() - at < bv.len() {
        return false;
    }
    if !lit.any_fold {
        pcre_exact_holds(d, at, bv)
    } else {
        eq_fold_lit(d, at, bv, lit.fmask)
    }
}

impl PcreMatcher {
    /// Minimum line byte length required for `m` to match any single line.
    pub fn min_line_bytes(&self) -> usize {
        self.plan.min_line_bytes
    }
}

impl PcreMatcher {
    /// Whether `m` has a sound whole-buffer SIMD prefilter valid under `crlf` mode.
    pub fn has_buf_prefilter(&self, crlf: bool) -> bool {
        match &self.plan.buf_pf {
            PcreBufPf::None => false,
            PcreBufPf::Lit1 { req, .. } => !req.has_nl && (!crlf || !req.has_cr),
            PcreBufPf::Lit2 { req1, req2, .. } => {
                !req1.has_nl && !req2.has_nl && (!crlf || (!req1.has_cr && !req2.has_cr))
            }
            PcreBufPf::AltLits { any_nl, any_cr, .. } => !*any_nl && (!crlf || !*any_cr),
            PcreBufPf::StartSkip { .. } => true,
        }
    }
}

impl PcreMatcher {
    /// Whether offsets returned by `find_buf_candidate` are exact sound match-start floors on their line.
    pub fn buf_candidate_is_start(&self) -> bool {
        !self.has_start_search && matches!(self.plan.buf_pf, PcreBufPf::StartSkip { .. })
    }
}

impl PcreMatcher {
    /// Whether the scanner uses scratch to try the last winning alternative first.
    pub fn buf_prefilter_needs_scratch(&self) -> bool {
        matches!(self.plan.buf_pf, PcreBufPf::AltLits { .. })
    }
}

pub(crate) fn pcre_next_line(data: &[u8], at: usize, crlf: bool) -> usize {
    let end = if crlf {
        find_byte2(data, at, data.len(), b'\r', b'\n')
    } else {
        find_byte(data, at, data.len(), b'\n')
    };
    if end == data.len() {
        return end;
    }
    if crlf && data[end] == b'\r' && end + 1 < data.len() && data[end + 1] == b'\n' {
        end + 2
    } else {
        end + 1
    }
}

impl PcreMatcher {
    /// Scratch-free whole-buffer candidate scanner for `Lit1`, `Lit2`, and `StartSkip` prefilters
    /// (avoids allocating `PcreScratch` on chunks containing zero prefilter hits).
    pub fn find_buf_candidate_fast(&self, data: &[u8], from: usize, crlf: bool) -> usize {
        if from >= data.len() {
            return data.len();
        }
        match &self.plan.buf_pf {
            PcreBufPf::None | PcreBufPf::AltLits { .. } => from,
            PcreBufPf::Lit1 { req, at_line_start }
            | PcreBufPf::Lit2 {
                req1: req,
                at_line_start,
                ..
            } => {
                let mut cur = from;
                while cur < data.len() {
                    let p = pcre_lit_find(req, data, cur);
                    if p >= data.len() {
                        return data.len();
                    }
                    if self.plan.anchor.use_lit && !pcre_lit_pre_ok(req, data, p) {
                        cur = p + 1;
                        continue;
                    }
                    if *at_line_start && !pike_assertion(AssertKind::StartLine { crlf }, data, p) {
                        cur = pcre_next_line(data, p, crlf);
                        continue;
                    }
                    return p;
                }
                data.len()
            }
            PcreBufPf::StartSkip { kind } => {
                let mut cur = from;
                let pm = self.plan.pos_masks;
                let min_m = self.plan.min_match_bytes;
                while cur < data.len() {
                    let p = skip_next(*kind, data, cur);
                    if p >= data.len() {
                        return data.len();
                    }
                    if self.anchored && !pike_assertion(AssertKind::StartLine { crlf }, data, p) {
                        cur = pcre_next_line(data, p, crlf);
                        continue;
                    }
                    if data.len() - p < min_m {
                        return data.len();
                    }
                    if pm.len >= 2 && !pcre_pos_masks_ok(pm, data, p) {
                        cur = p + 1;
                        continue;
                    }
                    return p;
                }
                data.len()
            }
        }
    }
}

/// Scratch may come from a different matcher. The preferred arm affects only
/// probe order; never reuse a hit or miss. Bound rare-arm scans to windows
/// partitioning literal starts, so a matching line need not rescan the whole file.
pub(crate) fn pcre_alt_lits_next(
    lits: &[PcreLitSpec],
    data: &[u8],
    from: usize,
    sc: &mut PcreScratch,
) -> usize {
    let first = if sc.alt_first < lits.len() {
        sc.alt_first
    } else {
        0
    };
    if pcre_lit_holds_at(&lits[first], data, from) {
        return from;
    }
    let mut cur = from;
    while cur < data.len() {
        let stop = if data.len() - cur > 4096 {
            cur + 4096
        } else {
            data.len()
        };
        let mut best = stop;
        for j in 0..lits.len() {
            let i = if j == 0 {
                first
            } else if j == first {
                0
            } else {
                j
            };
            let extra = lits[i].bytes.len() - 1;
            let end = if data.len() - best < extra {
                data.len()
            } else {
                best + extra
            };
            let hit = pcre_lit_find(&lits[i], &data[..end], cur);
            if hit < best {
                sc.alt_first = i;
                best = hit;
                if best == cur {
                    break;
                }
            }
        }
        if best < stop {
            return best;
        }
        cur = stop;
    }
    data.len()
}

impl PcreMatcher {
    /// Earliest candidate byte offset `>= from` in `data` under `m`'s whole-buffer SIMD prefilter,
    /// or `data.len` if no candidate exists.
    pub fn find_buf_candidate(
        &self,
        data: &[u8],
        from: usize,
        crlf: bool,
        sc: &mut PcreScratch,
    ) -> usize {
        if from >= data.len() {
            return data.len();
        }
        if let PcreBufPf::AltLits { lits, .. } = &self.plan.buf_pf {
            return pcre_alt_lits_next(lits, data, from, sc);
        }
        self.find_buf_candidate_fast(data, from, crlf)
    }
}

/// Whether a required-literal hit at `at` satisfies the literal's necessary predecessor class.
#[inline]
pub(crate) fn pcre_lit_pre_ok(lit: &PcreLitSpec, d: &[u8], at: usize) -> bool {
    if !lit.pre_ne {
        return true;
    }
    if at == 0 {
        return false;
    }
    lit.pre.allows(d[at - 1])
}

impl PcreMatcher {
    /// Fast candidate-line check (minimum byte length + secondary required literal) before invoking VM.
    #[inline]
    pub fn line_passes_prefilter(&self, line: &[u8]) -> bool {
        if line.len() < self.plan.min_line_bytes {
            return false;
        }
        if let PcreBufPf::Lit2 { req2, .. } = &self.plan.buf_pf {
            let mut at: usize = 0;
            loop {
                let hit = pcre_lit_find(req2, line, at);
                if hit >= line.len() {
                    return false;
                }
                if !self.plan.anchor.use_lit || pcre_lit_pre_ok(req2, line, hit) {
                    break;
                }
                at = hit + 1;
            }
        }
        true
    }
}

/// Byte mask mirror of a compiled `PcreSet`: ASCII bits plus `wide` when any scalar >= 128.
#[inline]
pub(crate) fn pcre_pset_mask(s: &PcreSet) -> ByteMask {
    ByteMask {
        lo: s.ascii_lo,
        hi: s.ascii_hi,
        wide: !s.wide.is_empty(),
    }
}

/// Whether `s` matches any wide Unicode scalar (`128..PAT_SCALARS`); every `PcreSet.wide` entry
/// sits at or above 128, so a range below the raw band is exactly that.
pub(crate) fn pcre_pset_has_wide_scalars(s: &PcreSet) -> bool {
    for i in 0..s.wide.len() {
        if s.wide[i].lo < PAT_SCALARS {
            return true;
        }
    }
    false
}

/// Whether `s` matches any raw `(?-u)` byte (`PAT_RAW_BASE..PAT_RAW_END`).
pub(crate) fn pcre_pset_has_raw_bytes(s: &PcreSet) -> bool {
    let n = s.wide.len();
    n > 0 && s.wide[n - 1].hi > PAT_SCALARS
}

/// Whether two `PcreSet`s share no scalar (ASCII bits and sorted wide ranges both disjoint).
pub(crate) fn pcre_pset_disjoint(a: &PcreSet, b: &PcreSet) -> bool {
    if (a.ascii_lo & b.ascii_lo) != 0 || (a.ascii_hi & b.ascii_hi) != 0 {
        return false;
    }
    // A raw `(?-u)` byte and a wide Unicode scalar overlap in the haystack: the byte can be the
    // lead or continuation byte of that scalar's UTF-8 form, so neither set proves disjoint.
    if (pcre_pset_has_wide_scalars(a) && pcre_pset_has_raw_bytes(b))
        || (pcre_pset_has_raw_bytes(a) && pcre_pset_has_wide_scalars(b))
    {
        return false;
    }
    let mut i: usize = 0;
    let mut j: usize = 0;
    while i < a.wide.len() && j < b.wide.len() {
        let ra = a.wide[i];
        let rb = b.wide[j];
        if ra.hi <= rb.lo {
            i += 1;
        } else if rb.hi <= ra.lo {
            j += 1;
        } else {
            return false;
        }
    }
    true
}

/// Start offset of the maximal `s` run ending at `end` (a unit boundary).
pub(crate) fn pcre_run_start(s: &PcreSet, hay: &[u8], end: usize) -> usize {
    let mut p = end;
    loop {
        let w = pcre_set_prev_unit(s, hay, p);
        if w == 0 {
            break;
        }
        p -= w;
    }
    p
}

/// End offset of the maximal `s` run starting at `from` (a unit boundary).
pub(crate) fn pcre_run_end(s: &PcreSet, hay: &[u8], from: usize) -> usize {
    let mut p = from;
    while p < hay.len() {
        let w = pcre_set_unit(s, hay, p);
        if w == 0 {
            break;
        }
        p += w;
    }
    p
}

/// Start of the `s` run ending at `end`, walking back at most `max_units` units.
pub(crate) fn pcre_gap_start(s: &PcreSet, hay: &[u8], end: usize, max_units: usize) -> usize {
    let mut p = end;
    let mut n: usize = 0;
    while n < max_units {
        let w = pcre_set_prev_unit(s, hay, p);
        if w == 0 {
            break;
        }
        p -= w;
        n += 1;
    }
    p
}

/// First-byte mask of a consuming op plus whether falling off its start is position-only
/// (a required atom that cannot depend on captures), enabling the run-end skip.
pub(crate) fn pcre_op_first_mask(op: PcreOp, lits: &[u8], sets: &[PcreSet]) -> (ByteMask, bool) {
    match op {
        PcreOp::Byte { b } => (mask_from_byte(b), true),
        PcreOp::Bytes { off, .. } => (mask_from_byte(lits[off as usize]), true),
        PcreOp::Char { ch } => (
            if ch < 128 {
                mask_from_byte(ch as u8)
            } else {
                MASK_ANY
            },
            true,
        ),
        PcreOp::Set { id } => (pcre_pset_mask(&sets[id as usize]), true),
        PcreOp::RepSet { set_id, min, .. } => (pcre_pset_mask(&sets[set_id as usize]), min >= 1),
        PcreOp::RepSetLazy { set_id, min, .. } => {
            (pcre_pset_mask(&sets[set_id as usize]), min >= 1)
        }
        _ => (MASK_ANY, false),
    }
}

/// Derive the leading `X+` (optional `Y*`) start anchor from the emitted program.
pub(crate) fn pcre_extract_run_anchor(
    ops: &[PcreOp],
    lits: &[u8],
    sets: &[PcreSet],
) -> PcreRunAnchor {
    let mut i: usize = 0;
    while i < ops.len() {
        match ops[i] {
            PcreOp::CapOpen { .. }
            | PcreOp::CapClose { .. }
            | PcreOp::Save { .. }
            | PcreOp::Anchor { .. }
            | PcreOp::WordBound { .. } => {
                i += 1;
            }
            _ => {
                break;
            }
        }
    }
    if i >= ops.len() {
        return pcre_run_anchor_none();
    }
    let x_set: u32;
    if let PcreOp::RepSet {
        set_id: xs,
        min: xmin,
        ..
    } = ops[i]
    {
        if xmin < 1 {
            return pcre_run_anchor_none();
        }
        x_set = xs;
    } else {
        return pcre_run_anchor_none();
    }
    let xset = &sets[x_set as usize];
    let xmask = pcre_pset_mask(xset);
    i += 1;
    while i < ops.len() {
        match ops[i] {
            PcreOp::CapOpen { .. } | PcreOp::CapClose { .. } | PcreOp::Save { .. } => {
                i += 1;
            }
            _ => {
                break;
            }
        }
    }
    if i >= ops.len() {
        return pcre_run_anchor_none();
    }
    let mut has_gap = false;
    let mut gap_set: u32 = 0;
    if let PcreOp::RepSet {
        set_id: ys,
        min: ymin,
        max: ymax,
        ..
    } = ops[i]
        && ymin == 0
        && ymax == u32::MAX
    {
        let yset = &sets[ys as usize];
        if pcre_pset_disjoint(xset, yset) {
            has_gap = true;
            gap_set = ys;
            i += 1;
            while i < ops.len() {
                match ops[i] {
                    PcreOp::CapOpen { .. } | PcreOp::CapClose { .. } | PcreOp::Save { .. } => {
                        i += 1;
                    }
                    _ => {
                        break;
                    }
                }
            }
        }
    }
    if i >= ops.len() {
        return pcre_run_anchor_none();
    }
    let direct_lit =
        matches!(ops[i], PcreOp::Byte { .. }) || matches!(ops[i], PcreOp::Bytes { .. });
    if direct_lit {
        let mut lb: Vec<u8> = Vec::new();
        match ops[i] {
            PcreOp::Byte { b } => {
                lb.push(b);
            }
            PcreOp::Bytes { off, len } => {
                let o = off as usize;
                let l = len as usize;
                for k in 0..l {
                    lb.push(lits[o + k]);
                }
            }
            _ => {}
        }
        let lit = pcre_lit_finish(lb, 0);
        if lit.bytes.is_empty() || lit.bytes[0] >= 128 {
            return pcre_run_anchor_none();
        }
        // The literal's first byte must be disjoint from X, so no shorter X run can be followed
        // by it whether or not the VM marked X possessive (e.g. `(w+)s*==`).
        if xmask.allows(lit.bytes[0]) {
            return pcre_run_anchor_none();
        }
        // An optional `Y*` gap may itself hold the literal's first byte, and then the byte before a
        // literal hit does not end the `X+` run: `(a+)[^a]*=\1z` would try every start of the run
        // for every `=` and lose the run-end skip. Fall through to the mask path instead.
        let gap_holds_lit = has_gap && pcre_pset_mask(&sets[gap_set as usize]).allows(lit.bytes[0]);
        if !gap_holds_lit {
            return PcreRunAnchor {
                ok: true,
                use_lit: true,
                lit,
                x_set,
                has_gap,
                gap_set,
                follow_mask: MASK_ANY,
                run_skip_ok: false,
            };
        }
    }
    let (fm0, skip_ok) = pcre_op_first_mask(ops[i], lits, sets);
    // An optional `Y*` gap sits between the `X+` run and this atom, so the byte right after the
    // run may be a `Y` byte and must satisfy the run-end check too. `pcre_pset_mask` sets `wide`
    // for a non-ASCII gap set, so the union stays a sound over-approximation.
    let fm = if has_gap {
        mask_union(fm0, pcre_pset_mask(&sets[gap_set as usize]))
    } else {
        fm0
    };
    let mut disjoint_follow = true;
    let mut j: usize = 0;
    while j < 256 {
        if fm.allows(j as u8) && xmask.allows(j as u8) {
            disjoint_follow = false;
            break;
        }
        j += 1;
    }
    PcreRunAnchor {
        ok: true,
        use_lit: false,
        lit: pcre_lit_finish(Vec::new(), 0),
        x_set,
        has_gap,
        gap_set,
        follow_mask: fm,
        run_skip_ok: skip_ok && disjoint_follow,
    }
}
