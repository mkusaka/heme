//! `pkg/regex/pcre/prefilter.blood`.
use crate::*;

/// Maximum number of required literal runs collected during AST walk.
pub(crate) const PCRE_MAX_RUNS: u64 = 32;

/// Maximum number of top-level alternation branches tracked by `PcreBufPf.AltLits`.
pub(crate) const PCRE_MAX_ALT_LITS: u64 = 8;

/// One sound required literal (exact UTF-8 or per-byte ASCII-folded) plus AVX2 probe metadata.
#[derive(Clone, Debug)]
pub(crate) struct PcreLitSpec {
pub(crate) bytes: Vec<u8>,
pub(crate) fmask: u64,
pub(crate) o1: u64,
pub(crate) c1: u8,
pub(crate) m1: u8,
pub(crate) o2: u64,
pub(crate) c2: u8,
pub(crate) m2: u8,
pub(crate) any_fold: bool,
pub(crate) has_nl: bool,
pub(crate) has_cr: bool,
pub(crate) score: u64,
/// Byte mask a match's scalar immediately before this literal must satisfy. Only used by
/// whole-buffer candidate scanners; `pre_ne` is false when no sound constraint exists.
pub(crate) pre: ByteMask,
pub(crate) pre_ne: bool,
/// True when extracted from a positive lookbehind (may occur before the attempt start).
pub(crate) from_behind: bool,
/// Sound byte-offset bounds from the attempt start to this literal when `!from_behind`.
pub(crate) min_before: u64,
pub(crate) max_before: u64,
/// Non-ASCII Unicode case-fold twins (`U+017F` for `s`, `U+212A` for `k`) in this literal.
pub(crate) twins: AcFoldTwins,
/// Max extra UTF-8 bytes beyond `bytes.len()` from fold twins (at most `2 * LITERAL_LIMIT = 128`).
pub(crate) twin_extra: u8,
}

/// Whole-buffer SIMD candidate-line prefilter mode used by line searchers such as `bgrep -P`.
#[derive(Clone, Debug)]
pub(crate) enum PcreBufPf {
/// No whole-buffer literal/ASCII-skip prefilter; scan line-by-line with `PcreScratch`.
None,
/// One rarest required literal (optionally anchored at byte 0 of line).
Lit1 { req: PcreLitSpec, at_line_start: bool },
/// Two required literals: scan whole buffer for rarer `req1`, verify `req2` on candidate line.
Lit2 { req1: PcreLitSpec, req2: PcreLitSpec, at_line_start: bool },
/// Top-level alternation where every branch (`2..=8`) has a required literal.
AltLits { lits: Vec<PcreLitSpec>, any_nl: bool, any_cr: bool },
/// No required literal, but match-start is an ASCII-only `SkipKind` (e.g. `[A-Z]` range).
StartSkip(SkipKind),
}

/// Match-start jump strategy used inside `PcreMatcher.find_at` / `pcre_search_into_scratch`.
#[derive(Clone, Debug)]
pub(crate) enum PcreStartScan {
/// No SIMD start jump; step UTF-8 positions guarded by `start_mask` and `pos_masks`.
None,
/// Required literal at `pos - behind_shift` (`0` = prefix literal, `> 0` = fixed `PosBehind`).
Lit { lit: PcreLitSpec, behind_shift: u64 },
/// SIMD start-byte skip (`Byte`, `Byte2`, `Byte3`, `Fold2`, `Fold3`, `Range`).
Skip(SkipKind),
/// Leading `\b` + word-char start: AVX2 32-byte word-start scanner on ASCII, conservative on wide.
WordStart(u32),
}

/// Up to 4 fixed-offset ASCII `ByteMask`s starting at match-execution offset `pos + 0..3`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PcrePosMasks {
pub(crate) len: u8,
pub(crate) m0: ByteMask,
pub(crate) m1: ByteMask,
pub(crate) m2: ByteMask,
pub(crate) m3: ByteMask,
}

/// Complete compiled prefilter plan stored on `PcreMatcher`.
#[derive(Clone, Debug)]
pub(crate) struct PcrePlan {
pub(crate) start_scan: PcreStartScan,
pub(crate) start_mask: ByteMask,
pub(crate) pos_masks: PcrePosMasks,
pub(crate) min_match_bytes: u64,
pub(crate) min_behind_bytes: u64,
pub(crate) min_line_bytes: u64,
pub(crate) buf_pf: PcreBufPf,
/// Candidate-start anchor: a leading possessive `X+` (with optional `Y*` gap) before a
/// mandatory literal, so a search only tries starts inside the maximal `X` run before each
/// literal hit. `use_lit == false` keeps only the run-end skip.
pub(crate) anchor: PcreRunAnchor,
/// ASCII bytes forbidden at `hay[pos - 1]` by leading `(?<![...])`; `wide` is always false.
pub(crate) prev_forbid: ByteMask,
}

/// Start-position anchor derived from the compiled program (see `PcrePlan.anchor`).
#[derive(Clone, Debug)]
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
PcreRunAnchor { ok: false, use_lit: false, lit: pcre_lit_finish(Vec::new(), 0), x_set: 0, has_gap: false, gap_set: 0, follow_mask: MASK_ANY, run_skip_ok: false }
}

/// Build a `PcreLitSpec` with optimal 2-byte AVX2 probe offsets and rarity score.
pub(crate) fn pcre_lit_finish(bytes: Vec<u8>, fmask: u64) -> PcreLitSpec {
let probes = literal_probes(&bytes, fmask, LiteralUse::Probe);
PcreLitSpec { bytes, fmask, o1: probes.o1, c1: probes.c1, m1: probes.m1, o2: probes.o2, c2: probes.c2, m2: probes.m2, any_fold: fmask != 0, has_nl: probes.has_nl, has_cr: probes.has_cr, score: probes.score, pre: MASK_ANY, pre_ne: false, from_behind: false, min_before: 0, max_before: u64::MAX, twins: AcFoldTwins::AsciiOnly, twin_extra: 0 }
}

pub(crate) fn pcre_lit_clone(lit: &PcreLitSpec) -> PcreLitSpec {
PcreLitSpec { bytes: rt::clone_vec(&lit.bytes), fmask: lit.fmask, o1: lit.o1, c1: lit.c1, m1: lit.m1, o2: lit.o2, c2: lit.c2, m2: lit.m2, any_fold: lit.any_fold, has_nl: lit.has_nl, has_cr: lit.has_cr, score: lit.score, pre: lit.pre, pre_ne: lit.pre_ne, from_behind: lit.from_behind, min_before: lit.min_before, max_before: lit.max_before, twins: lit.twins, twin_extra: lit.twin_extra }
}

#[inline]
pub(crate) fn pcre_exact_holds(d: &[u8], at: u64, bv: &[u8]) -> bool {
at <= d.len() as u64 && (d.len() as u64).wrapping_sub(at) >= bv.len() as u64 && lead_exact_eq(d, at, bv)
}

pub(crate) fn pcre_next_byte256(a: &[u8], from: u64, c: u8) -> u64 {
let n: u64 = a.len() as u64;
if from >= n {
return n;
}
let mut at: u64 = from;
let vc: U8x32 = U8x32::splat(c);
if n.wrapping_sub(at) >= 32 {
let pm0: u32 = U8x32::load(a, at as usize).eq(vc).bitmask();
if pm0 != 0 {
return at.wrapping_add((pm0 as u64).trailing_zeros() as u64);
}
at = at.wrapping_add(32);
}
if n >= 256 && at <= n.wrapping_sub(256) {
let lim256: u64 = n.wrapping_sub(256);
while at <= lim256 {
let w0_: &[_; 256] = rt::window(a, at);
let h0: M8x32 = U8x32::load(w0_, 0).eq(vc);
let h1: M8x32 = U8x32::load(w0_, 32).eq(vc);
let h2: M8x32 = U8x32::load(w0_, 64).eq(vc);
let h3: M8x32 = U8x32::load(w0_, 96).eq(vc);
let h4: M8x32 = U8x32::load(w0_, 128).eq(vc);
let h5: M8x32 = U8x32::load(w0_, 160).eq(vc);
let h6: M8x32 = U8x32::load(w0_, 192).eq(vc);
let h7: M8x32 = U8x32::load(w0_, 224).eq(vc);
if (((h0 | h1) | (h2 | h3)) | ((h4 | h5) | (h6 | h7))).any() {
let m01: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32);
if m01 != 0 {
return at.wrapping_add(m01.trailing_zeros() as u64);
}
let m23: u64 = h2.bitmask() as u64 | ((h3.bitmask() as u64) << 32);
if m23 != 0 {
return at.wrapping_add(64).wrapping_add(m23.trailing_zeros() as u64);
}
let m45: u64 = h4.bitmask() as u64 | ((h5.bitmask() as u64) << 32);
if m45 != 0 {
return at.wrapping_add(128).wrapping_add(m45.trailing_zeros() as u64);
}
let m67: u64 = h6.bitmask() as u64 | ((h7.bitmask() as u64) << 32);
return at.wrapping_add(192).wrapping_add(m67.trailing_zeros() as u64);
}
at = at.wrapping_add(256);
}
}
while n.wrapping_sub(at) >= 32 {
let pm: u32 = U8x32::load(a, at as usize).eq(vc).bitmask();
if pm != 0 {
return at.wrapping_add((pm as u64).trailing_zeros() as u64);
}
at = at.wrapping_add(32);
}
while at < n {
if a[at as usize] == c {
return at;
}
at = at.wrapping_add(1);
}
n
}

#[inline]
pub(crate) fn pcre_next_pair128(a: &[u8], b: &[u8], from: u64, c1: u8, c2: u8) -> u64 {
pcre_next_pair128_masked(a, b, from, c1, 0, c2, 0)
}

#[inline]
pub(crate) fn pcre_next_pair128_masked(a: &[u8], b: &[u8], from: u64, c1: u8, m1: u8, c2: u8, m2: u8) -> u64 {
let n: u64 = a.len() as u64;
if b.len() as u64 != n || from >= n {
return n;
}
let mut at: u64 = from;
let vc1: U8x32 = U8x32::splat(c1);
let vc2: U8x32 = U8x32::splat(c2);
let vm1: U8x32 = U8x32::splat(m1);
let vm2: U8x32 = U8x32::splat(m2);
if n.wrapping_sub(at) >= 32 {
let pm0: u32 = ((U8x32::load(a, at as usize) | vm1).eq(vc1) & (U8x32::load(b, at as usize) | vm2).eq(vc2)).bitmask();
if pm0 != 0 {
return at.wrapping_add((pm0 as u64).trailing_zeros() as u64);
}
at = at.wrapping_add(32);
}
if n >= 128 && at <= n.wrapping_sub(128) {
let lim128: u64 = n.wrapping_sub(128);
while at <= lim128 {
let w1_: &[_; 128] = rt::window(a, at);
let w2_: &[_; 128] = rt::window(b, at);
let h0: M8x32 = (U8x32::load(w1_, 0) | vm1).eq(vc1) & (U8x32::load(w2_, 0) | vm2).eq(vc2);
let h1: M8x32 = (U8x32::load(w1_, 32) | vm1).eq(vc1) & (U8x32::load(w2_, 32) | vm2).eq(vc2);
let h2: M8x32 = (U8x32::load(w1_, 64) | vm1).eq(vc1) & (U8x32::load(w2_, 64) | vm2).eq(vc2);
let h3: M8x32 = (U8x32::load(w1_, 96) | vm1).eq(vc1) & (U8x32::load(w2_, 96) | vm2).eq(vc2);
if ((h0 | h1) | (h2 | h3)).any() {
let lo: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32);
if lo != 0 {
return at.wrapping_add(lo.trailing_zeros() as u64);
}
let hi: u64 = h2.bitmask() as u64 | ((h3.bitmask() as u64) << 32);
return at.wrapping_add(64).wrapping_add(hi.trailing_zeros() as u64);
}
at = at.wrapping_add(128);
}
}
while n.wrapping_sub(at) >= 32 {
let pm: u32 = ((U8x32::load(a, at as usize) | vm1).eq(vc1) & (U8x32::load(b, at as usize) | vm2).eq(vc2)).bitmask();
if pm != 0 {
return at.wrapping_add((pm as u64).trailing_zeros() as u64);
}
at = at.wrapping_add(32);
}
while at < n {
if (a[at as usize] | m1) == c1 && (b[at as usize] | m2) == c2 {
return at;
}
at = at.wrapping_add(1);
}
n
}

pub(crate) fn pcre_exact_lit_find(lit: &PcreLitSpec, d: &[u8], from: u64) -> u64 {
let bv = &lit.bytes[..];
let m: u64 = bv.len() as u64;
if from >= d.len() as u64 || (d.len() as u64).wrapping_sub(from) < m {
return d.len() as u64;
}
if lit.o1 >= m || lit.o2 >= m {
return rt::bytes::find(d, from, d.len() as u64, bv);
}
let starts: u64 = (d.len() as u64).wrapping_sub(from).wrapping_sub(m).wrapping_add(1);
let a = &d[from.wrapping_add(lit.o1) as usize..from.wrapping_add(lit.o1).wrapping_add(starts) as usize];
if a.len() as u64 != starts {
return rt::bytes::find(d, from, d.len() as u64, bv);
}
let mut at: u64 = 0;
if starts >= 2048 {
let mut fp: u64 = 0;
while at < starts {
let hit: u64 = pcre_next_byte256(a, at, lit.c1);
if hit >= starts {
return d.len() as u64;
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
let hit: u64 = pcre_next_byte256(a, at, lit.c1);
if hit >= starts {
return d.len() as u64;
}
if pcre_exact_holds(d, from.wrapping_add(hit), bv) {
return from.wrapping_add(hit);
}
at = hit.wrapping_add(1);
}
return d.len() as u64;
}
let b = &d[from.wrapping_add(lit.o2) as usize..from.wrapping_add(lit.o2).wrapping_add(starts) as usize];
if b.len() as u64 != starts {
return rt::bytes::find(d, from, d.len() as u64, bv);
}
while at < starts {
let hit: u64 = pcre_next_pair128(a, b, at, lit.c1, lit.c2);
if hit >= starts {
return d.len() as u64;
}
if pcre_exact_holds(d, from.wrapping_add(hit), bv) {
return from.wrapping_add(hit);
}
at = hit.wrapping_add(1);
}
d.len() as u64
}

#[inline]
pub(crate) fn pcre_twins_union(a: AcFoldTwins, b: AcFoldTwins) -> AcFoldTwins {
if matches!(a, AcFoldTwins::AsciiOnly) {
return b;
}
if matches!(b, AcFoldTwins::AsciiOnly) || a == b {
return a;
}
AcFoldTwins::Both
}

/// Like `fixed_scalar`, also accepting Unicode `s`/`k` fold twins (`U+017F`, `U+212A`).
pub(crate) fn pcre_fixed_or_twin(s: &Set) -> (FixedScalar, AcFoldTwins, u8) {
let fs: FixedScalar = fixed_scalar(s);
if fs.width != 0 {
return (fs, AcFoldTwins::AsciiOnly, 0);
}
if let SkipKind::Byte3 { c, .. } = literal_twin(s) {
if c == 0xc5 {
return (FixedScalar { scalar: b's' as u64, width: 1, fold: true }, AcFoldTwins::LongS, 1);
}
if c == 0xe2 {
return (FixedScalar { scalar: b'k' as u64, width: 1, fold: true }, AcFoldTwins::Kelvin, 2);
}
}
(fs, AcFoldTwins::AsciiOnly, 0)
}

/// Earliest `U+017F` or `U+212A` starting in `from..to`, verifying trailing bytes against
/// `d.len()` via `first_fold_twin` (which requires the full 2- or 3-byte encoding inside `scan_to`).
#[inline]
pub(crate) fn pcre_first_twin(d: &[u8], from: u64, to: u64, twins: AcFoldTwins) -> u64 {
let n: u64 = d.len() as u64;
let stop: u64 = if to < n {
to
} else {
n
};
if from >= stop || matches!(twins, AcFoldTwins::AsciiOnly) {
return to;
}
let scan_to: u64 = if n - stop >= 2 {
stop + 2
} else {
n
};
let tw: u64 = first_fold_twin(twins, d, from, scan_to);
if tw < stop {
tw
} else {
to
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PcreTwinMode {
/// Unbudgeted line-oriented candidate scan; clamps twin floors past `\n`/`\r`.
Line,
/// Budgeted whole-buffer search; clamps probes to `limit - work` with O(1) twin floors.
Budgeted,
}

/// Conservative start floor `>= from` for a twin-bearing hit containing the twin at `tw`.
#[inline]
pub(crate) fn pcre_twin_floor(lit: &PcreLitSpec, d: &[u8], from: u64, tw: u64, stop: u64, mode: PcreTwinMode) -> u64 {
let tw_w: u64 = if d[tw as usize] == 0xe2 {
3
} else {
2
};
let max_w: u64 = lit.bytes.len() as u64 + lit.twin_extra as u64;
let back: u64 = if max_w > tw_w {
max_w - tw_w
} else {
0
};
let cand: u64 = if tw > from && tw - from > back {
tw - back
} else {
from
};
if matches!(mode, PcreTwinMode::Line) && cand < stop && (!lit.has_nl || !lit.has_cr) {
let mut i: u64 = tw;
while i > cand {
i -= 1;
let b: u8 = d[i as usize];
if (!lit.has_nl && b == b'\n') || (!lit.has_cr && b == b'\r') {
return i + 1;
}
}
}
cand
}

/// Earliest occurrence `>= from` of `lit` in `d`, or `d.len`.
#[inline]
pub(crate) fn pcre_lit_find(lit: &PcreLitSpec, d: &[u8], from: u64) -> u64 {
let bv = &lit.bytes[..];
if bv.is_empty() {
return if from <= d.len() as u64 {
from
} else {
d.len() as u64
};
}
if from >= d.len() as u64 || d.len() as u64 - from < bv.len() as u64 {
return d.len() as u64;
}
if !lit.any_fold {
if bv.len() == 1 {
rt::bytes::find_byte(d, from, d.len() as u64, bv[0])
} else {
pcre_exact_lit_find(lit, d, from)
}
} else if matches!(lit.twins, AcFoldTwins::AsciiOnly) {
lead_fold_next(d, from, bv, lit.o1, lit.c1, lit.m1, lit.o2, lit.c2, lit.m2, lit.fmask)
} else {
let mut w: u64 = 0;
let mut hold: u64 = 0;
let mut tw: PcreTwinCursors = pcre_twin_init();
match pcre_lit_find_twin(lit, d, from, d.len() as u64, &mut hold, &mut tw, PcreTwinMode::Line, &mut w, 0) {
ScanStep::Hit(end) => end,
ScanStep::Miss | ScanStep::OverBudget => d.len() as u64,
}
}
}

/// Exact or per-byte ASCII-folded check of `lit` at `d[at..]`.
#[inline]
pub(crate) fn pcre_lit_holds_at(lit: &PcreLitSpec, d: &[u8], at: u64) -> bool {
let bv = &lit.bytes[..];
if at > d.len() as u64 || d.len() as u64 - at < bv.len() as u64 {
return false;
}
if !lit.any_fold {
pcre_exact_holds(d, at, bv)
} else if eq_fold_lit(d, at, bv, lit.fmask) {
true
} else if !matches!(lit.twins, AcFoldTwins::AsciiOnly) {
let max_w: u64 = bv.len() as u64 + lit.twin_extra as u64;
let end: u64 = if d.len() as u64 - at < max_w {
d.len() as u64
} else {
at + max_w
};
pcre_first_twin(d, at, end, lit.twins) < end
} else {
false
}
}

impl PcreMatcher {
/// Minimum line byte length required for `m` to match any single line.
pub fn min_line_bytes(&self) -> u64 {
self.plan.min_line_bytes
}
}

impl PcreMatcher {
/// Whether `m` has a sound whole-buffer SIMD prefilter valid under `crlf` mode.
pub fn has_buf_prefilter(&self, crlf: bool) -> bool {
match &self.plan.buf_pf {
PcreBufPf::None => false,
PcreBufPf::Lit1 { req, .. } => !req.has_nl && (!crlf || !req.has_cr),
PcreBufPf::Lit2 { req1, req2, .. } => !req1.has_nl && !req2.has_nl && (!crlf || (!req1.has_cr && !req2.has_cr)),
PcreBufPf::AltLits { any_nl, any_cr, .. } => !*any_nl && (!crlf || !*any_cr),
PcreBufPf::StartSkip(..) => true,
}
}
}

impl PcreMatcher {
/// Whether offsets returned by `find_buf_candidate` are exact sound match-start floors on their line.
pub fn buf_candidate_is_start(&self) -> bool {
!self.has_start_search && matches!(self.plan.buf_pf, PcreBufPf::StartSkip(..))
}
}

impl PcreMatcher {
/// Whether the scanner uses scratch to try the last winning alternative first.
pub fn buf_prefilter_needs_scratch(&self) -> bool {
matches!(self.plan.buf_pf, PcreBufPf::AltLits { .. })
}
}

pub(crate) fn pcre_next_line(data: &[u8], at: u64, crlf: bool) -> u64 {
let end = if crlf {
rt::bytes::find_byte2(data, at, data.len() as u64, b'\r', b'\n')
} else {
rt::bytes::find_byte(data, at, data.len() as u64, b'\n')
};
if end == data.len() as u64 {
return end;
}
if crlf && data[end as usize] == b'\r' && end + 1 < data.len() as u64 && data[(end + 1) as usize] == b'\n' {
end + 2
} else {
end + 1
}
}

impl PcreMatcher {
/// Scratch-free whole-buffer candidate scanner for `Lit1`, `Lit2`, and `StartSkip` prefilters
/// (avoids allocating `PcreScratch` on chunks containing zero prefilter hits).
pub fn find_buf_candidate_fast(&self, data: &[u8], from: u64, crlf: bool) -> u64 {
if from >= data.len() as u64 {
return data.len() as u64;
}
match &self.plan.buf_pf {
PcreBufPf::None | PcreBufPf::AltLits { .. } => from,
PcreBufPf::Lit1 { req, at_line_start } | PcreBufPf::Lit2 { req1: req, at_line_start, .. } => {
let mut cur: u64 = from;
while cur < data.len() as u64 {
let p: u64 = pcre_lit_find(req, data, cur);
if p >= data.len() as u64 {
return data.len() as u64;
}
if self.plan.anchor.use_lit && !pcre_lit_pre_ok(req, data, p) {
cur = p + 1;
continue;
}
if *at_line_start && !pike_assertion(AssertKind::StartLine(crlf), data, p) {
cur = pcre_next_line(data, p, crlf);
continue;
}
return p;
}
data.len() as u64
},
PcreBufPf::StartSkip(kind) => {
let mut cur: u64 = from;
let pm: PcrePosMasks = self.plan.pos_masks;
let min_m: u64 = self.plan.min_match_bytes;
while cur < data.len() as u64 {
let p: u64 = skip_next(*kind, data, cur);
if p >= data.len() as u64 {
return data.len() as u64;
}
if self.anchored && !pike_assertion(AssertKind::StartLine(crlf), data, p) {
cur = pcre_next_line(data, p, crlf);
continue;
}
if data.len() as u64 - p < min_m {
return data.len() as u64;
}
if pm.len >= 2 && !pcre_pos_masks_ok(pm, data, p) {
cur = p + 1;
continue;
}
return p;
}
data.len() as u64
},
}
}
}

/// Scratch may come from a different matcher. The preferred arm affects only
/// probe order; never reuse a hit or miss. Bound rare-arm scans to windows
/// partitioning literal starts, so a matching line need not rescan the whole file.
pub(crate) fn pcre_alt_lits_next(lits: &Vec<PcreLitSpec>, data: &[u8], from: u64, sc: &mut PcreScratch) -> u64 {
let first = if sc.alt_first < lits.len() as u64 {
sc.alt_first
} else {
0
};
if pcre_lit_holds_at(&lits[first as usize], data, from) {
return from;
}
let mut tw: PcreTwinCursors = pcre_twin_init();
let mut cur = from;
while cur < data.len() as u64 {
let stop = if data.len() as u64 - cur > PCRE_GATE_WIN {
cur + PCRE_GATE_WIN
} else {
data.len() as u64
};
let mut best = stop;
for j in 0..lits.len() as u64 {
let i = if j == 0 {
first
} else if j == first {
0
} else {
j
};
let hit: u64 = if !matches!(lits[i as usize].twins, AcFoldTwins::AsciiOnly) {
let mut w: u64 = 0;
let mut hold: u64 = 0;
match pcre_lit_find_twin(&lits[i as usize], data, cur, best, &mut hold, &mut tw, PcreTwinMode::Line, &mut w, 0) {
ScanStep::Hit(end) => end,
ScanStep::Miss | ScanStep::OverBudget => best,
}
} else {
let extra = lits[i as usize].bytes.len() as u64 - 1;
let end = if data.len() as u64 - best < extra {
data.len() as u64
} else {
best + extra
};
pcre_lit_find(&lits[i as usize], &data[..end as usize], cur)
};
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
data.len() as u64
}

impl PcreMatcher {
/// Earliest candidate byte offset `>= from` in `data` under `m`'s whole-buffer SIMD prefilter,
/// or `data.len` if no candidate exists.
pub fn find_buf_candidate(&self, data: &[u8], from: u64, crlf: bool, sc: &mut PcreScratch) -> u64 {
if from >= data.len() as u64 {
return data.len() as u64;
}
if let PcreBufPf::AltLits { lits, .. } = &self.plan.buf_pf {
return pcre_alt_lits_next(lits, data, from, sc);
}
self.find_buf_candidate_fast(data, from, crlf)
}
}

/// Whether a required-literal hit at `at` satisfies the literal's necessary predecessor class.
#[inline]
pub(crate) fn pcre_lit_pre_ok(lit: &PcreLitSpec, d: &[u8], at: u64) -> bool {
if !lit.pre_ne || !matches!(lit.twins, AcFoldTwins::AsciiOnly) {
return true;
}
if at == 0 {
return false;
}
lit.pre.allows(d[(at - 1) as usize])
}

impl PcreMatcher {
/// Fast candidate-line check (minimum byte length + secondary required literal) before invoking VM.
#[inline]
pub fn line_passes_prefilter(&self, line: &[u8]) -> bool {
if (line.len() as u64) < self.plan.min_line_bytes {
return false;
}
if let PcreBufPf::Lit2 { req2, .. } = &self.plan.buf_pf {
let mut at: u64 = 0;
loop {
let hit = pcre_lit_find(req2, line, at);
if hit >= line.len() as u64 {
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
ByteMask { lo: s.ascii_lo, hi: s.ascii_hi, wide: !s.wide.is_empty() }
}

/// Whether `s` matches any wide Unicode scalar (`128..PAT_SCALARS`); every `PcreSet.wide` entry
/// sits at or above 128, so a range below the raw band is exactly that.
pub(crate) fn pcre_pset_has_wide_scalars(s: &PcreSet) -> bool {
for i in 0..s.wide.len() as u64 {
if s.wide[i as usize].lo < PAT_SCALARS {
return true;
}
}
false
}

/// Whether `s` matches any raw `(?-u)` byte (`PAT_RAW_BASE..PAT_RAW_END`).
pub(crate) fn pcre_pset_has_raw_bytes(s: &PcreSet) -> bool {
let n: u64 = s.wide.len() as u64;
n > 0 && s.wide[(n - 1) as usize].hi > PAT_SCALARS
}

/// Whether two `PcreSet`s share no scalar (ASCII bits and sorted wide ranges both disjoint).
pub(crate) fn pcre_pset_disjoint(a: &PcreSet, b: &PcreSet) -> bool {
if (a.ascii_lo & b.ascii_lo) != 0 || (a.ascii_hi & b.ascii_hi) != 0 {
return false;
}
// A raw `(?-u)` byte and a wide Unicode scalar overlap in the haystack: the byte can be the
// lead or continuation byte of that scalar's UTF-8 form, so neither set proves disjoint.
if (pcre_pset_has_wide_scalars(a) && pcre_pset_has_raw_bytes(b)) || (pcre_pset_has_raw_bytes(a) && pcre_pset_has_wide_scalars(b)) {
return false;
}
let mut i: u64 = 0;
let mut j: u64 = 0;
while i < a.wide.len() as u64 && j < b.wide.len() as u64 {
let ra: Chars = a.wide[i as usize];
let rb: Chars = b.wide[j as usize];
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
pub(crate) fn pcre_run_start(s: &PcreSet, hay: &[u8], end: u64) -> u64 {
let mut p: u64 = end;
loop {
let w: u64 = pcre_set_prev_unit(s, hay, p);
if w == 0 {
break;
}
p -= w;
}
p
}

/// End offset of the maximal `s` run starting at `from` (a unit boundary).
pub(crate) fn pcre_run_end(s: &PcreSet, hay: &[u8], from: u64) -> u64 {
let mut p: u64 = from;
while p < hay.len() as u64 {
let w: u64 = pcre_set_unit(s, hay, p);
if w == 0 {
break;
}
p += w;
}
p
}

/// Start of the `s` run ending at `end`, walking back at most `max_units` units.
pub(crate) fn pcre_gap_start(s: &PcreSet, hay: &[u8], end: u64, max_units: u64) -> u64 {
let mut p: u64 = end;
let mut n: u64 = 0;
while n < max_units {
let w: u64 = pcre_set_prev_unit(s, hay, p);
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
pub(crate) fn pcre_op_first_mask(op: PcreOp, lits: &Vec<u8>, sets: &Vec<PcreSet>) -> (ByteMask, bool) {
match op {
PcreOp::Byte(b) => (mask_from_byte(b), true),
PcreOp::Bytes { off, len: _ } => (mask_from_byte(lits[off as u64 as usize]), true),
PcreOp::Char(ch) => (if ch < 128 {
mask_from_byte(ch as u8)
} else {
MASK_ANY
}, true),
PcreOp::Set(id) => (pcre_pset_mask(&sets[id as u64 as usize]), true),
PcreOp::RepSet { set_id, min, .. } => (pcre_pset_mask(&sets[set_id as u64 as usize]), min >= 1),
PcreOp::RepSetLazy { set_id, min, .. } => (pcre_pset_mask(&sets[set_id as u64 as usize]), min >= 1),
_ => (MASK_ANY, false),
}
}

/// Derive the leading `X+` (optional `Y*`) start anchor from the emitted program.
pub(crate) fn pcre_extract_run_anchor(ops: &Vec<PcreOp>, lits: &Vec<u8>, sets: &Vec<PcreSet>) -> PcreRunAnchor {
let mut i: u64 = 0;
while i < ops.len() as u64 {
match ops[i as usize] {
PcreOp::CapOpen(..) | PcreOp::CapClose(..) | PcreOp::Save(..) | PcreOp::Anchor(..) | PcreOp::WordBound { .. } => { i += 1; },
_ => break,
}
}
if i >= ops.len() as u64 {
return pcre_run_anchor_none();
}
let mut x_set: u32 = 0;
if let PcreOp::RepSet { set_id: xs, min: xmin, .. } = ops[i as usize] {
if xmin < 1 {
return pcre_run_anchor_none();
}
x_set = xs;
} else {
return pcre_run_anchor_none();
}
let xset = &sets[x_set as u64 as usize];
let xmask: ByteMask = pcre_pset_mask(xset);
i += 1;
while i < ops.len() as u64 {
match ops[i as usize] {
PcreOp::CapOpen(..) | PcreOp::CapClose(..) | PcreOp::Save(..) => { i += 1; },
_ => break,
}
}
if i >= ops.len() as u64 {
return pcre_run_anchor_none();
}
let mut has_gap: bool = false;
let mut gap_set: u32 = 0;
if let PcreOp::RepSet { set_id: ys, min: ymin, max: ymax, .. } = ops[i as usize] {
if ymin == 0 && ymax == u32::MAX {
let yset = &sets[ys as u64 as usize];
if pcre_pset_disjoint(xset, yset) {
has_gap = true;
gap_set = ys;
i += 1;
while i < ops.len() as u64 {
match ops[i as usize] {
PcreOp::CapOpen(..) | PcreOp::CapClose(..) | PcreOp::Save(..) => { i += 1; },
_ => break,
}
}
}
}
}
if i >= ops.len() as u64 {
return pcre_run_anchor_none();
}
let direct_lit: bool = matches!(ops[i as usize], PcreOp::Byte(..)) || matches!(ops[i as usize], PcreOp::Bytes { .. });
if direct_lit {
let mut lb: Vec<u8> = Vec::new();
match ops[i as usize] {
PcreOp::Byte(b) => lb.push(b),
PcreOp::Bytes { off, len } => {
let o: u64 = off as u64;
let l: u64 = len as u64;
for k in 0..l {
lb.push(lits[(o + k) as usize]);
}
},
_ => {},
}
let lit: PcreLitSpec = pcre_lit_finish(lb, 0);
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
let gap_holds_lit: bool = has_gap && pcre_pset_mask(&sets[gap_set as u64 as usize]).allows(lit.bytes[0]);
if !gap_holds_lit {
return PcreRunAnchor { ok: true, use_lit: true, lit, x_set, has_gap, gap_set, follow_mask: MASK_ANY, run_skip_ok: false };
}
}
let (fm0, skip_ok) = pcre_op_first_mask(ops[i as usize], lits, sets);
// An optional `Y*` gap sits between the `X+` run and this atom, so the byte right after the
// run may be a `Y` byte and must satisfy the run-end check too. `pcre_pset_mask` sets `wide`
// for a non-ASCII gap set, so the union stays a sound over-approximation.
let fm: ByteMask = if has_gap {
mask_union(fm0, pcre_pset_mask(&sets[gap_set as u64 as usize]))
} else {
fm0
};
let mut disjoint_follow: bool = true;
let mut j: u64 = 0;
while j < 256 {
if fm.allows(j as u8) && xmask.allows(j as u8) {
disjoint_follow = false;
break;
}
j += 1;
}
PcreRunAnchor { ok: true, use_lit: false, lit: pcre_lit_finish(Vec::new(), 0), x_set, has_gap, gap_set, follow_mask: fm, run_skip_ok: skip_ok && disjoint_follow }
}
