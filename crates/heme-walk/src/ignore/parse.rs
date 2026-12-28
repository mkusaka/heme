//! `pkg/walk/ignore/parse.blood`.
use crate::*;

impl Ignore {
pub(crate) fn push_base_bytes(&mut self, base: &[u8], is_anc: bool) -> u64 {
let id: u64 = self.bases.len() as u64;
self.snaps.push(FilterSnap { at_rule: self.rules.len() as u64, exact_b0: self.exact_b0, exact_b1: self.exact_b1, ext_b0: self.ext_b0, ext_b1: self.ext_b1, max_ext_score: self.max_ext_score, max_gen_score: self.max_gen_score, max_tier: self.max_tier });
let mut b: Bytes = Bytes::with_capacity(base.len());
rt::push_bytes(&mut b, base);
self.bases.push(b);
self.is_ancestor.push(is_anc);
id
}
}

impl Ignore {
/// Adds the rules in `text`, each relative to `base` (`""` at the root). A line that is empty, a
/// `#` comment, or only a `!`, `/` or `!/` is skipped without reading past its end.
pub fn add(&mut self, base: &str, text: &str) {
self.add_tiered(base, BaseKind::UnderRoot, text, Tier::Gitignore);
}
}

/// Byte length of an optional leading UTF-8 BOM (`0xEF 0xBB 0xBF`).
#[inline]
pub(crate) fn bom_len(data: &[u8]) -> u64 {
if data.len() >= 3 && data[0] == 0xEF && data[1] == 0xBB && data[2] == 0xBF {
3
} else {
0
}
}

/// Most brace-expanded variants one ignore file may add to its rules.
pub(crate) const MAX_BRACE_FILE_VARIANTS: u64 = 65_536;

/// What brace expansion may still add for one ignore file. A line past it stays one literal rule,
/// as a group past `MAX_BRACE_VARIANTS` or `MAX_BRACE_BYTES` does, so a `MAX_IGNORE_FILE_BYTES`
/// file adds at most `MAX_BRACE_FILE_VARIANTS` expanded rules and its own size again in expanded
/// bytes, never `MAX_BRACE_VARIANTS` times either.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BraceBudget {
pub(crate) variants: u64,
pub(crate) bytes: u64,
}

impl BraceBudget {
pub(crate) fn file() -> BraceBudget {
BraceBudget { variants: MAX_BRACE_FILE_VARIANTS, bytes: MAX_IGNORE_FILE_BYTES }
}
}

impl BraceBudget {
/// Charges `variants` expanded rules holding `bytes` to `budget`, or returns `false` (charging
/// nothing) when they do not fit.
pub(crate) fn take(&mut self, variants: u64, bytes: u64) -> bool {
if variants > self.variants || bytes > self.bytes {
return false;
}
self.variants = self.variants - variants;
self.bytes = self.bytes - bytes;
true
}
}

impl Ignore {
/// Adds `text` rules at explicit `kind` (`UnderRoot` or `Ancestor`) and precedence `tier`,
/// stripping an optional leading UTF-8 BOM on line 1, an optional trailing `\r`, and unescaped
/// trailing ASCII spaces (`' '`) per `gitignore(5)` (preserving `\ `-escaped spaces and trailing
/// `\t`), and pre-expanding `{a,b}` braces once up to `MAX_BRACE_VARIANTS` per line and
/// `BraceBudget.file` per call.
pub fn add_tiered_bytes(&mut self, base: &[u8], kind: BaseKind, text: &str, tier: Tier) {
let is_anc: bool = matches!(kind, BaseKind::Ancestor);
let id: u64 = self.push_base_bytes(base, is_anc);
let rank: u8 = tier_rank(tier);
let mut budget: BraceBudget = BraceBudget::file();
let mut lo: u64 = bom_len(text.as_bytes());
let n: u64 = text.len() as u64;
let bytes = text.as_bytes();
while lo < n {
let hi: u64 = rt::bytes::find_byte(bytes, lo, n, b'\n');
if hi > lo {
self.add_line_range(id, is_anc, text, lo, hi, rank, &mut budget);
}
lo = hi.wrapping_add(1);
}
}
}

impl Ignore {
pub fn add_tiered(&mut self, base: &str, kind: BaseKind, text: &str, tier: Tier) {
self.add_tiered_bytes(base.as_bytes(), kind, text, tier);
}
}

/// Decodes raw bytes as UTF-8, returning `None` on any invalid sequence.
pub(crate) fn decode_utf8_line(line: &[u8]) -> Option<Str> {
match 'try_2: {
Ok(Some(match bytes_to_str(line) { Ok(v) => v, Err(e) => break 'try_2 Err(e) }))
} { Ok(v) => v, Err(Malformed { .. }) => None, }
}

/// Returns the trimmed end offset in `src[start..raw_end]`, stripping a single trailing `\r` and
/// any unescaped trailing ASCII spaces (`' '`) per Git `gitignore(5)`.
pub(crate) fn trim_ignore_end_bytes(src: &[u8], start: u64, raw_end: u64) -> u64 {
let mut end: u64 = raw_end;
if end > start && src[end.wrapping_sub(1) as usize] == 13 {
end = end.wrapping_sub(1);
}
while end > start && src[end.wrapping_sub(1) as usize] == 32 {
if trailing_bs_odd(src, start, end.wrapping_sub(1)) {
break;
}
end = end.wrapping_sub(1);
}
end
}

impl Ignore {
pub(crate) fn add_raw_line_range(&mut self, base_id: u64, is_anc: bool, src: &[u8], start: u64, raw_end: u64, rank: u8) {
let end: u64 = trim_ignore_end_bytes(src, start, raw_end);
if end <= start || src[start as usize] == 35 {
return;
}
let mut lo: u64 = start;
let mut hi: u64 = end;
let negated: bool = src[lo as usize] == 33;
if negated {
lo = lo.wrapping_add(1);
}
let mut dir_only: bool = false;
if hi > lo && src[hi.wrapping_sub(1) as usize] == 47 {
dir_only = true;
hi = hi.wrapping_sub(1);
}
let lead: bool = hi > lo && src[lo as usize] == 47;
if lead {
lo = lo.wrapping_add(1);
}
if hi <= lo || trailing_bs_odd(src, lo, hi) {
return;
}
let anchored: bool = lead || has_byte_range(src, lo, hi, 47);
let seq: u64 = (self.rules.len() as u64).wrapping_add(self.raw_rules.len() as u64).wrapping_add(1);
let score: u64 = ((rank as u64) << 56u64) | seq;
let mut pat: Bytes = Bytes::with_capacity(hi.wrapping_sub(lo) as usize);
rt::push_bytes(&mut pat, &src[lo as usize..hi as usize]);
if rank > self.max_tier {
self.max_tier = rank;
}
self.raw_rules.push(RawRule { base: base_id, pattern: pat, negated, dir_only, anchored, score, is_anc, is_git: rank == 1 || rank == 2 });
}
}

impl Ignore {
/// Decodes raw ignore-file bytes line-by-line under raw OS byte directory `base`, stripping an
/// optional leading UTF-8 BOM on line 1. Valid UTF-8 lines are parsed via `add_line_range` (with
/// brace expansion); lines containing invalid UTF-8 sequences are stored as raw-byte rules via
/// `add_raw_line_range` rather than skipped.
pub fn add_bytes_tiered_raw(&mut self, base: &[u8], kind: BaseKind, data: &[u8], tier: Tier) {
let whole_ok: bool = match 'try_4: {
self.add_tiered_bytes(base, kind, &(match bytes_to_str(data) { Ok(v) => v, Err(e) => break 'try_4 Err(e) }), tier);
Ok(true)
} { Ok(v) => v, Err(Malformed { .. }) => false, };
if whole_ok {
return;
}
let is_anc: bool = matches!(kind, BaseKind::Ancestor);
let id: u64 = self.push_base_bytes(base, is_anc);
let rank: u8 = tier_rank(tier);
let mut budget: BraceBudget = BraceBudget::file();
let mut lo: u64 = bom_len(data);
while lo < data.len() as u64 {
let hi: u64 = rt::bytes::find_byte(data, lo, data.len() as u64, 10);
if hi > lo {
if let Some(line) = decode_utf8_line(&data[lo as usize..hi as usize]) {
self.add_line_range(id, is_anc, &line, 0, line.len() as u64, rank, &mut budget);
} else {
self.add_raw_line_range(id, is_anc, data, lo, hi, rank);
}
}
if hi >= data.len() as u64 {
break;
}
lo = hi.wrapping_add(1);
}
}
}

impl Ignore {
/// Decodes raw ignore-file bytes line-by-line under UTF-8 directory `base`, delegating to
/// `Ignore.add_bytes_tiered_raw` so valid UTF-8 lines become standard rules and lines containing
/// invalid UTF-8 sequences are preserved as raw-byte rules instead of dropping the rest of the file.
pub fn add_bytes_tiered(&mut self, base: &str, kind: BaseKind, data: &[u8], tier: Tier) {
self.add_bytes_tiered_raw(base.as_bytes(), kind, data, tier);
}
}

impl Ignore {
/// Normalizes one brace-expanded ignore variant: strips a single trailing `'/'` (`dir_only`) when
/// the outer rule did not already end in `'/'`, strips a single leading `'/'` (`anchored`) when
/// the outer rule did not already start with `'/'`, skips empty or dangling-backslash variants,
/// and computes `anchored` per variant before indexing into `ig`.
pub(crate) fn push_brace_variant(&mut self, base_id: u64, is_anc: bool, raw: Str, negated: bool, outer_dir_only: bool, outer_lead: bool, rank: u8) {
let mut lo: u64 = 0;
let mut hi: u64 = raw.len() as u64;
let mut dir_only: bool = outer_dir_only;
if !outer_dir_only && hi > lo && raw.as_bytes()[hi.wrapping_sub(1) as usize] == b'/' {
dir_only = true;
hi = hi.wrapping_sub(1);
}
let mut lead: bool = outer_lead;
if !outer_lead && hi > lo && raw.as_bytes()[lo as usize] == b'/' {
lead = true;
lo = lo.wrapping_add(1);
}
if hi <= lo || trailing_bs_odd(raw.as_bytes(), lo, hi) {
return;
}
let anchored: bool = lead || has_byte_range(raw.as_bytes(), lo, hi, 47);
let pat: Str = if lo == 0 && hi == raw.len() as u64 {
raw
} else {
Str::from(&raw[lo as usize..hi as usize])
};
self.push_rule(base_id, is_anc, pat, negated, dir_only, anchored, rank);
}
}

impl Ignore {
/// Fast zero-`Vec` emitter for a single flat unescaped `{a,b,c}` brace group (`*.{c,h}`, `{a,b}`).
/// Returns `true` when handled directly, or `false` to fall back to `expand_braces` (also when
/// the expansion would pass `MAX_BRACE_BYTES` or what is left of `budget`).
pub(crate) fn try_push_flat_brace(&mut self, base_id: u64, is_anc: bool, src: &str, lo: u64, hi: u64, negated: bool, dir_only: bool, outer_lead: bool, rank: u8, budget: &mut BraceBudget) -> bool {
let mut open: u64 = hi;
let mut close: u64 = hi;
let mut alts: u64 = 0;
let mut seg_lo: u64 = 0;
let mut i: u64 = lo;
while i < hi {
let b: u8 = src.as_bytes()[i as usize];
if b == b'\\' || b == b'[' {
return false;
}
if b == b'{' {
if open < hi {
return false;
}
open = i;
seg_lo = i.wrapping_add(1);
} else if b == b'}' {
if open == hi || close < hi {
return false;
}
if i > seg_lo {
alts = alts.wrapping_add(1);
}
close = i;
} else if b == 44 && open < hi && close == hi {
if i > seg_lo {
alts = alts.wrapping_add(1);
}
seg_lo = i.wrapping_add(1);
}
i = i.wrapping_add(1);
}
if close >= hi || alts == 0 || alts > MAX_BRACE_VARIANTS {
return false;
}
let pre_len: u64 = open.wrapping_sub(lo);
let suf_lo: u64 = close.wrapping_add(1);
let suf_len: u64 = hi.wrapping_sub(suf_lo);
// Each variant repeats the prefix and suffix; the alternatives (and their commas) appear once.
let grow: u64 = alts.wrapping_mul(pre_len.wrapping_add(suf_len)).wrapping_add(close.wrapping_sub(open).wrapping_sub(1));
if grow > MAX_BRACE_BYTES || !budget.take(alts, grow) {
return false;
}
let mut alo: u64 = open.wrapping_add(1);
let mut k: u64 = alo;
while k <= close {
if k == close || src.as_bytes()[k as usize] == 44 {
let alen: u64 = k.wrapping_sub(alo);
if alen > 0 {
let built: Str = if pre_len == 0 && suf_len == 0 {
Str::from(&src[alo as usize..k as usize])
} else if suf_len == 0 {
rt::str_concat(&src[lo as usize..open as usize], &src[alo as usize..k as usize])
} else if pre_len == 0 {
rt::str_concat(&src[alo as usize..k as usize], &src[suf_lo as usize..hi as usize])
} else {
let blen: u64 = pre_len.wrapping_add(alen).wrapping_add(suf_len);
let mut tmp: Str = if blen <= 23 {
Str::new()
} else {
Str::with_capacity(blen as usize)
};
tmp.push_str(&src[lo as usize..open as usize]);
tmp.push_str(&src[alo as usize..k as usize]);
tmp.push_str(&src[suf_lo as usize..hi as usize]);
tmp
};
self.push_brace_variant(base_id, is_anc, built, negated, dir_only, outer_lead, rank);
}
alo = k.wrapping_add(1);
}
k = k.wrapping_add(1);
}
true
}
}

impl Ignore {
pub(crate) fn add_line_range(&mut self, base_id: u64, is_anc: bool, src: &str, start: u64, raw_end: u64, rank: u8, budget: &mut BraceBudget) {
let end: u64 = trim_ignore_end_bytes(src.as_bytes(), start, raw_end);
if end <= start || src.as_bytes()[start as usize] == 35 {
return;
}
let mut lo: u64 = start;
let mut hi: u64 = end;
let negated: bool = src.as_bytes()[lo as usize] == b'!';
if negated {
lo = lo.wrapping_add(1);
}
let mut dir_only: bool = false;
if hi > lo && src.as_bytes()[hi.wrapping_sub(1) as usize] == b'/' {
dir_only = true;
hi = hi.wrapping_sub(1);
}
let lead: bool = hi > lo && src.as_bytes()[lo as usize] == b'/';
if lead {
lo = lo.wrapping_add(1);
}
if hi <= lo || trailing_bs_odd(src.as_bytes(), lo, hi) {
return;
}
let mut has_slash: bool = false;
let mut has_brace: bool = false;
let mut si: u64 = lo;
while si < hi {
let sb: u8 = src.as_bytes()[si as usize];
if sb == 47 {
has_slash = true;
} else if sb == 123 {
has_brace = true;
}
si = si.wrapping_add(1);
}
let anchored: bool = lead || has_slash;
if !has_brace {
self.push_rule(base_id, is_anc, Str::from(&src[lo as usize..hi as usize]), negated, dir_only, anchored, rank);
} else if !self.try_push_flat_brace(base_id, is_anc, src, lo, hi, negated, dir_only, lead, rank, budget) {
let variants: Vec<Str> = expand_braces(&Str::from(&src[lo as usize..hi as usize]));
let mut bytes: u64 = 0;
for v in variants.iter() {
bytes = bytes.wrapping_add(v.len() as u64);
}
if variants.len() > 1 && !budget.take(variants.len() as u64, bytes) {
// Over this file's budget: the line stays one literal rule, like a capped group.
self.push_brace_variant(base_id, is_anc, Str::from(&src[lo as usize..hi as usize]), negated, dir_only, lead, rank);
return;
}
for i in 0..variants.len() as u64 {
if !variants[i as usize].is_empty() {
self.push_brace_variant(base_id, is_anc, variants[i as usize].clone(), negated, dir_only, lead, rank);
}
}
}
}
}

impl Ignore {
pub(crate) fn push_rule(&mut self, base: u64, is_anc: bool, pattern_in: Str, negated: bool, dir_only: bool, anchored: bool, tier: u8) {
let pattern: Str = pattern_in;
let idx: u64 = self.rules.len() as u64;
let plan: RulePlan = classify_rule(&pattern, anchored);
let is_file_rule: bool = !dir_only;
let seq: u64 = idx.wrapping_add(self.raw_rules.len() as u64).wrapping_add(1);
let score: u64 = ((tier as u64) << 56u64) | seq;
if tier > self.max_tier {
self.max_tier = tier;
}
let mut flags: u8 = 0;
if negated {
flags = flags | FLAG_NEGATED;
}
if dir_only {
flags = flags | FLAG_DIR_ONLY;
}
if plan.eff_anchored {
flags = flags | FLAG_EFF_ANCHORED;
}
if is_anc {
flags = flags | FLAG_IS_ANCESTOR;
}
if tier == 1 || tier == 2 {
flags = flags | FLAG_IS_GIT_TIER;
}
if plan.has_first_hint {
flags = flags | FLAG_HAS_FIRST_HINT;
}
let empty_base: bool = !is_anc && self.bases[base as usize].is_empty();
if empty_base {
flags = flags | FLAG_EMPTY_BASE;
}
let hint: u8 = if matches!(self.case_mode, CaseMode::Insensitive) {
plan.hint.to_ascii_lowercase()
} else {
plan.hint
};
let m_klo: u16 = if matches!(self.case_mode, CaseMode::Insensitive) && matches!(plan.bucket, Bucket::General) && plan.match_kind == MK_LEAF_AFFIX {
((plan.key_off & 0xff) as u8).to_ascii_lowercase() as u16
} else {
plan.key_off
};
let prev: u64 = match plan.bucket {
Bucket::Exact => {
let klo: u64 = plan.key_off as u64;
let khi: u64 = klo.wrapping_add(plan.key_len as u64);
if is_file_rule {
self.exact_files = self.exact_files.wrapping_add(1);
}
let (b0, b1) = bloom_bits(pattern.as_bytes(), klo, khi, self.case_mode);
self.exact_b0 = self.exact_b0 | b0;
self.exact_b1 = self.exact_b1 | b1;
{ let case_mode = self.case_mode; bucket_push_fold(&mut self.exact, &pattern, klo, khi, case_mode, idx.wrapping_add(1)) }
},
Bucket::Ext => {
let klo: u64 = plan.key_off as u64;
let khi: u64 = klo.wrapping_add(plan.key_len as u64);
if is_file_rule {
self.ext_files = self.ext_files.wrapping_add(1);
}
let (b0, b1) = bloom_bits(pattern.as_bytes(), klo, khi, self.case_mode);
self.ext_b0 = self.ext_b0 | b0;
self.ext_b1 = self.ext_b1 | b1;
if score > self.max_ext_score {
self.max_ext_score = score;
}
{ let case_mode = self.case_mode; bucket_push_fold(&mut self.ext, &pattern, klo, khi, case_mode, idx.wrapping_add(1)) }
},
Bucket::General => {
if is_file_rule {
self.general_files = self.general_files.wrapping_add(1);
}
if score > self.max_gen_score {
self.max_gen_score = score;
}
self.general.push(idx);
let i32_idx: u32 = idx as u32;
let mk: u8 = plan.match_kind;
if mk == MK_LEAF_PREFIX || mk == MK_LEAF_AFFIX {
self.gen_fb.hints.push(hint);
self.gen_fb.idxs.push(i32_idx);
} else if mk == MK_LEAF_SUFFIX {
self.gen_lb.hints.push(hint);
self.gen_lb.idxs.push(i32_idx);
} else if mk == MK_PATH_PREFIX && empty_base {
self.gen_pf.hints.push(hint);
self.gen_pf.idxs.push(i32_idx);
} else if mk == MK_LEAF_CONTAINS {
self.gen_nc.masks.push(m_klo as u32 | ((plan.key_len as u32) << 16u32));
self.gen_nc.idxs.push(i32_idx);
} else if mk == MK_PATH_CONTAINS && !is_anc {
self.gen_pc.masks.push(m_klo as u32 | ((plan.key_len as u32) << 16u32));
self.gen_pc.idxs.push(i32_idx);
} else {
self.gen_rest.push(i32_idx);
}
0
},
};
self.rules.push(Rule { base, pattern, negated, dir_only, anchored, tier });
self.prev_rule.push(prev);
self.meta.push(RuleMeta { score, base, flags, match_kind: plan.match_kind, hint, bucket: plan.bucket, key_off: m_klo, key_len: plan.key_len, p_off: plan.p_off, p_len: plan.p_len, s_off: plan.s_off, s_len: plan.s_len });
}
}
