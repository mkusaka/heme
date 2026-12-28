//! `pkg/walk/ignore.blood`.
use crate::*;

/// Sentinel returned by `base_sub_parent` when a rule's base directory does not cover `parent_rel`.
pub(crate) const NO_SUB: u64 = 18446744073709551615;

/// Maximum pattern byte length eligible for `u16`-indexed fast-path offsets.
pub(crate) const MAX_FAST_PAT: u64 = 65535;

/// Mask for the 1-based monotonic rule sequence packed in the low 56 bits of `score`.
pub(crate) const SCORE_SEQ_MASK: u64 = 0x00ff_ffff_ffff_ffff;

/// Packed `RuleMeta.flags` bit masks.
pub(crate) const FLAG_NEGATED: u8 = 1;

pub(crate) const FLAG_DIR_ONLY: u8 = 2;

pub(crate) const FLAG_EFF_ANCHORED: u8 = 4;

pub(crate) const FLAG_IS_ANCESTOR: u8 = 8;

pub(crate) const FLAG_IS_GIT_TIER: u8 = 16;

pub(crate) const FLAG_HAS_FIRST_HINT: u8 = 32;

pub(crate) const FLAG_EMPTY_BASE: u8 = 64;

/// Specialized matcher opcodes stored in `RuleMeta.match_kind`.
pub(crate) const MK_ALWAYS: u8 = 0;

pub(crate) const MK_LEAF_SUFFIX: u8 = 1;

pub(crate) const MK_LEAF_PREFIX: u8 = 2;

pub(crate) const MK_LEAF_AFFIX: u8 = 3;

pub(crate) const MK_LEAF_CONTAINS: u8 = 4;

pub(crate) const MK_LEAF_GLOB: u8 = 5;

pub(crate) const MK_PATH_LIT: u8 = 6;

pub(crate) const MK_PATH_PREFIX: u8 = 7;

pub(crate) const MK_GLOB: u8 = 8;

pub(crate) const MK_PATH_CONTAINS: u8 = 9;

/// Precedence tier for an ignore source: higher tiers override lower tiers even from parent
/// directories, matching `ripgrep 15.2.0`, with fd's `.fdignore` above every shared source.
#[derive(Clone, Copy, Debug)]
pub enum Tier {
Global,
Exclude,
Gitignore,
Ignore,
Rgignore,
FdIgnore,
}

pub(crate) fn tier_rank(t: Tier) -> u8 {
match t {
Tier::Global => 0,
Tier::Exclude => 1,
Tier::Gitignore => 2,
Tier::Ignore => 3,
Tier::Rgignore => 4,
Tier::FdIgnore => 5,
}
}

/// Whether a rule's base directory lies inside the walked root or strictly above it.
#[derive(Clone, Copy, Debug)]
pub enum BaseKind {
UnderRoot,
Ancestor,
}

/// Rule index bucket: literal final segment (`Exact`), literal trailing `.ext` (`Ext`), or `General`.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Bucket {
General,
Exact,
Ext,
}

/// One line of an ignore file: the directory it came from, the glob, its precedence tier, and
/// what it says about a match.
#[derive(Clone, Debug)]
pub(crate) struct Rule {
pub(crate) base: u64,
pub(crate) pattern: Str,
pub(crate) negated: bool,
pub(crate) dir_only: bool,
pub(crate) anchored: bool,
pub(crate) tier: u8,
}

/// Copy-only parallel metadata for `Ignore.rules[i]`: avoids copying `Rule.pattern` (`str`) in
/// hot rule loops and holds precomputed `(tier, index)` scores and fast-matcher offsets.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RuleMeta {
pub(crate) score: u64,
pub(crate) base: u64,
pub(crate) flags: u8,
pub(crate) match_kind: u8,
pub(crate) hint: u8,
pub(crate) bucket: Bucket,
pub(crate) key_off: u16,
pub(crate) key_len: u16,
pub(crate) p_off: u16,
pub(crate) p_len: u16,
pub(crate) s_off: u16,
pub(crate) s_len: u16,
}

/// Saved Bloom filter and max-score/tier watermarks taken before each added base for O(1) `rewind`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FilterSnap {
pub(crate) at_rule: u64,
pub(crate) exact_b0: u64,
pub(crate) exact_b1: u64,
pub(crate) ext_b0: u64,
pub(crate) ext_b1: u64,
pub(crate) max_ext_score: u64,
pub(crate) max_gen_score: u64,
pub(crate) max_tier: u8,
}

/// Contiguous hint-byte index for SIMD scanning of single-byte-prefiltered general rules.
#[derive(Clone, Debug)]
pub(crate) struct HintBucket {
pub(crate) hints: Vec<u8>,
pub(crate) idxs: Vec<u32>,
}

/// Contiguous 32-bit byte-mask index for SIMD scanning of `contains` general rules.
#[derive(Clone, Debug)]
pub(crate) struct MaskBucket {
pub(crate) masks: Vec<u32>,
pub(crate) idxs: Vec<u32>,
}

pub(crate) fn trunc_rule_idxs(idxs: &mut Vec<u32>, at_rule: u64) -> u64 {
let mut n: u64 = idxs.len() as u64;
while n > 0 && idxs[(n - 1) as usize] as u64 >= at_rule {
n -= 1;
}
idxs.truncate(n as usize);
n
}

/// Classification output produced once per inserted rule.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RulePlan {
pub(crate) bucket: Bucket,
pub(crate) match_kind: u8,
pub(crate) eff_anchored: bool,
pub(crate) has_first_hint: bool,
pub(crate) hint: u8,
pub(crate) key_off: u16,
pub(crate) key_len: u16,
pub(crate) p_off: u16,
pub(crate) p_len: u16,
pub(crate) s_off: u16,
pub(crate) s_len: u16,
}

/// A stack of ignore files: the directories that contributed rules (as raw OS path bytes so
/// rules inside non-UTF-8 directories stay scoped losslessly), and the rules in load order.
/// Raw byte-slice ignore rule for non-UTF-8 (e.g. Latin-1) lines in ignore files.
#[derive(Clone, Debug)]
pub(crate) struct RawRule {
pub(crate) base: u64,
pub(crate) pattern: Bytes,
pub(crate) negated: bool,
pub(crate) dir_only: bool,
pub(crate) anchored: bool,
pub(crate) score: u64,
pub(crate) is_anc: bool,
pub(crate) is_git: bool,
}

#[derive(Clone, Debug)]
pub struct Ignore {
pub(crate) bases: Vec<Bytes>,
pub(crate) rules: Vec<Rule>,
pub(crate) raw_rules: Vec<RawRule>,
pub(crate) is_ancestor: Vec<bool>,
/// Combined UTF-8 and raw rule count masking earlier Git-tier rules (`Exclude` and
/// `Gitignore`, whose 1-based `score & SCORE_SEQ_MASK` is `<= git_floor`) inside a nested
/// repository or submodule.
pub(crate) git_floor: u64,
pub(crate) exact: Map<Str, u64>,
pub(crate) ext: Map<Str, u64>,
pub(crate) prev_rule: Vec<u64>,
pub(crate) meta: Vec<RuleMeta>,
pub(crate) general: Vec<u64>,
/// `rg --ignore-file-case-insensitive`: rules and queried paths compare under ASCII fold.
/// Rule patterns keep their exact bytes (so `[...]` classes, `[[:upper:]]` and ranges like
/// `[A-_]` still mean what the file says); only the `exact`/`ext` bucket keys and Bloom
/// masks are stored folded, and the matchers fold literal bytes while matching.
pub(crate) case_mode: CaseMode,
pub(crate) exact_files: u64,
pub(crate) ext_files: u64,
pub(crate) general_files: u64,
pub(crate) exact_b0: u64,
pub(crate) exact_b1: u64,
pub(crate) ext_b0: u64,
pub(crate) ext_b1: u64,
pub(crate) max_ext_score: u64,
pub(crate) max_gen_score: u64,
pub(crate) max_tier: u8,
pub(crate) gen_fb: HintBucket,
pub(crate) gen_lb: HintBucket,
pub(crate) gen_pf: HintBucket,
pub(crate) gen_nc: MaskBucket,
pub(crate) gen_pc: MaskBucket,
pub(crate) gen_rest: Vec<u32>,
pub(crate) snaps: Vec<FilterSnap>,
}

impl Ignore {
pub fn empty() -> Ignore {
Ignore { bases: Vec::new(), rules: Vec::new(), raw_rules: Vec::new(), is_ancestor: Vec::new(), git_floor: 0, exact: rt::Map::new(), ext: rt::Map::new(), prev_rule: Vec::new(), meta: Vec::new(), general: Vec::new(), case_mode: CaseMode::Sensitive, exact_files: 0, ext_files: 0, general_files: 0, exact_b0: 0, exact_b1: 0, ext_b0: 0, ext_b1: 0, max_ext_score: 0, max_gen_score: 0, max_tier: 0, gen_fb: HintBucket { hints: Vec::new(), idxs: Vec::new() }, gen_lb: HintBucket { hints: Vec::new(), idxs: Vec::new() }, gen_pf: HintBucket { hints: Vec::new(), idxs: Vec::new() }, gen_nc: MaskBucket { masks: Vec::new(), idxs: Vec::new() }, gen_pc: MaskBucket { masks: Vec::new(), idxs: Vec::new() }, gen_rest: Vec::new(), snaps: Vec::new() }
}
}

impl Ignore {
/// Combined count of UTF-8 and raw-byte ignore rules currently loaded in `ig`.
#[inline]
pub(crate) fn total_rules(&self) -> u64 {
self.rules.len() as u64 + self.raw_rules.len() as u64
}
}

impl Ignore {
/// Whether `ig` holds any UTF-8 or raw-byte ignore rules.
#[inline]
pub fn has_any_rules(&self) -> bool {
!self.rules.is_empty() || !self.raw_rules.is_empty()
}
}

impl Ignore {
/// Fixes whether this stack folds ASCII case. Bucket keys and Bloom masks are indexed folded, so
/// it is only ever set on a stack that has no rules yet (every loader sets it before its first file).
pub fn set_fold(&mut self, case_mode: CaseMode) {
if self.has_any_rules() {
return;
}
self.case_mode = case_mode;
}
}

impl Ignore {
/// Whether this stack compares ignore rules case-insensitively.
#[inline]
pub fn is_fold(&self) -> bool {
matches!(self.case_mode, CaseMode::Insensitive)
}
}

impl Ignore {
pub(crate) fn rebuild_filters(&mut self) {
self.exact_b0 = 0;
self.exact_b1 = 0;
self.ext_b0 = 0;
self.ext_b1 = 0;
self.max_ext_score = 0;
self.max_gen_score = 0;
self.max_tier = 0;
for i in 0..self.meta.len() as u64 {
let m: RuleMeta = self.meta[i as usize];
let tr: u8 = (m.score >> 56u64) as u8;
if tr > self.max_tier {
self.max_tier = tr;
}
match m.bucket {
Bucket::Exact => {
let klo: u64 = m.key_off as u64;
let (b0, b1) = bloom_bits(self.rules[i as usize].pattern.as_bytes(), klo, klo.wrapping_add(m.key_len as u64), self.case_mode);
self.exact_b0 = self.exact_b0 | b0;
self.exact_b1 = self.exact_b1 | b1;
},
Bucket::Ext => {
let klo: u64 = m.key_off as u64;
let (b0, b1) = bloom_bits(self.rules[i as usize].pattern.as_bytes(), klo, klo.wrapping_add(m.key_len as u64), self.case_mode);
self.ext_b0 = self.ext_b0 | b0;
self.ext_b1 = self.ext_b1 | b1;
if m.score > self.max_ext_score {
self.max_ext_score = m.score;
}
},
Bucket::General => if m.score > self.max_gen_score {
self.max_gen_score = m.score;
},
}
}
for r in self.raw_rules.iter() {
let tr: u8 = (r.score >> 56u64) as u8;
if tr > self.max_tier {
self.max_tier = tr;
}
}
}
}

impl Ignore {
/// The stack's size, which `rewind` cuts it back to when a directory's walk ends.
#[inline]
pub fn mark(&self) -> (u64, u64) {
(self.bases.len() as u64, self.rules.len() as u64)
}
}

impl Ignore {
pub fn rewind(&mut self, mark: (u64, u64)) {
let (at_base, at_rule) = mark;
if at_base == self.bases.len() as u64 && at_rule == self.rules.len() as u64 {
return;
}
let mut i: u64 = self.rules.len() as u64;
let mut restored_filters: bool = false;
if at_base == 0 && at_rule == 0 {
self.exact_b0 = 0;
self.exact_b1 = 0;
self.ext_b0 = 0;
self.ext_b1 = 0;
self.max_ext_score = 0;
self.max_gen_score = 0;
self.max_tier = 0;
restored_filters = true;
} else if at_base < self.snaps.len() as u64 && self.snaps[at_base as usize].at_rule == at_rule {
let sn: FilterSnap = self.snaps[at_base as usize];
self.exact_b0 = sn.exact_b0;
self.exact_b1 = sn.exact_b1;
self.ext_b0 = sn.ext_b0;
self.ext_b1 = sn.ext_b1;
self.max_ext_score = sn.max_ext_score;
self.max_gen_score = sn.max_gen_score;
self.max_tier = sn.max_tier;
restored_filters = true;
}
let mut popped_gen: bool = false;
if at_rule == 0 && i > 64 {
if self.exact.len() > 0 {
self.exact.clear();
}
if self.ext.len() > 0 {
self.ext.clear();
}
popped_gen = !self.general.is_empty();
self.general.truncate(0);
self.exact_files = 0;
self.ext_files = 0;
self.general_files = 0;
} else {
while i > at_rule {
i = i.wrapping_sub(1);
let m: RuleMeta = self.meta[i as usize];
let prev: u64 = self.prev_rule[i as usize];
let is_file_rule: bool = (m.flags & FLAG_DIR_ONLY) == 0;
match m.bucket {
Bucket::Exact => {
let klo: u64 = m.key_off as u64;
{ let pattern = &self.rules[i as usize].pattern; let khi = klo.wrapping_add(m.key_len as u64); let case_mode = self.case_mode; bucket_pop_fold(&mut self.exact, pattern, klo, khi, case_mode, prev) };
if is_file_rule {
self.exact_files = self.exact_files.wrapping_sub(1);
}
},
Bucket::Ext => {
let klo: u64 = m.key_off as u64;
{ let pattern = &self.rules[i as usize].pattern; let khi = klo.wrapping_add(m.key_len as u64); let case_mode = self.case_mode; bucket_pop_fold(&mut self.ext, pattern, klo, khi, case_mode, prev) };
if is_file_rule {
self.ext_files = self.ext_files.wrapping_sub(1);
}
},
Bucket::General => {
self.general.truncate((self.general.len() as u64).wrapping_sub(1) as usize);
if is_file_rule {
self.general_files = self.general_files.wrapping_sub(1);
}
popped_gen = true;
},
}
}
}
if popped_gen {
self.gen_fb.hints.truncate(trunc_rule_idxs(&mut self.gen_fb.idxs, at_rule) as usize);
self.gen_lb.hints.truncate(trunc_rule_idxs(&mut self.gen_lb.idxs, at_rule) as usize);
self.gen_pf.hints.truncate(trunc_rule_idxs(&mut self.gen_pf.idxs, at_rule) as usize);
self.gen_nc.masks.truncate(trunc_rule_idxs(&mut self.gen_nc.idxs, at_rule) as usize);
self.gen_pc.masks.truncate(trunc_rule_idxs(&mut self.gen_pc.idxs, at_rule) as usize);
let _ = trunc_rule_idxs(&mut self.gen_rest, at_rule);
}
let mut rlen: u64 = self.raw_rules.len() as u64;
while rlen > 0 && self.raw_rules[rlen.wrapping_sub(1) as usize].base >= at_base {
rlen = rlen.wrapping_sub(1);
}
self.raw_rules.truncate(rlen as usize);
self.bases.truncate(at_base as usize);
self.is_ancestor.truncate(at_base as usize);
self.snaps.truncate(at_base as usize);
self.rules.truncate(at_rule as usize);
self.prev_rule.truncate(at_rule as usize);
self.meta.truncate(at_rule as usize);
if !restored_filters {
self.rebuild_filters();
}
let total: u64 = self.total_rules();
if self.git_floor > total {
self.git_floor = total;
}
}
}

impl Ignore {
/// Sets `git_floor` to the current combined UTF-8 and raw rule count, returning the previous floor
/// for frame restore.
pub fn enter_repo(&mut self) -> u64 {
let prev: u64 = self.git_floor;
self.git_floor = self.total_rules();
prev
}
}

impl Ignore {
#[inline]
pub fn peek_repo(&self) -> u64 {
self.git_floor
}
}

impl Ignore {
#[inline]
pub fn restore_repo(&mut self, prev: u64) {
let total: u64 = self.total_rules();
self.git_floor = if prev <= total {
prev
} else {
total
};
}
}
