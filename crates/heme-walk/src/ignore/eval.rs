//! `pkg/walk/ignore/eval.blood`.
use crate::*;

/// Computes the two 64-bit Bloom masks from already-loaded (and folded) endpoint bytes and length.
#[inline]
pub(crate) fn bloom_bits_pair(c0b: u8, c1b: u8, len: u64) -> (u64, u64) {
let c0: u64 = c0b as u64;
let c1: u64 = c1b as u64;
let h0: u64 = (c0.wrapping_mul(37) ^ c1.wrapping_mul(17) ^ len.wrapping_mul(13)) & 63;
let h1: u64 = (c0.wrapping_mul(7) ^ c1.wrapping_mul(53) ^ len.wrapping_mul(29) ^ (c0 >> 2u64)) & 63;
(1u64.wrapping_shl(h0 as u32), 1u64.wrapping_shl(h1 as u32))
}

/// Computes the two 64-bit Bloom filter masks for non-empty byte slice `s[lo..hi]`.
#[inline]
pub(crate) fn bloom_bits(s: &[u8], lo: u64, hi: u64, case_mode: CaseMode) -> (u64, u64) {
let fold: bool = matches!(case_mode, CaseMode::Insensitive);
let c0b: u8 = if fold {
s[lo as usize].to_ascii_lowercase()
} else {
s[lo as usize]
};
let c1b: u8 = if fold {
s[hi.wrapping_sub(1) as usize].to_ascii_lowercase()
} else {
s[hi.wrapping_sub(1) as usize]
};
bloom_bits_pair(c0b, c1b, hi.wrapping_sub(lo))
}

#[inline]
pub(crate) fn path_bytes_eq_in(flavor: PathFlavor, a: &[u8], ao: u64, b: &[u8], bo: u64, len: u64, case_mode: CaseMode) -> bool {
match flavor {
PathFlavor::Posix => {
if !matches!(case_mode, CaseMode::Insensitive) {
rt::bytes::eq(&a[ao as usize..ao.wrapping_add(len) as usize], &b[bo as usize..bo.wrapping_add(len) as usize])
} else {
bytes_eq_ci(a, ao, b, bo, len)
}
},
PathFlavor::Windows => {
for i in 0u64..len {
let ca: u8 = a[ao.wrapping_add(i) as usize];
let cb: u8 = b[bo.wrapping_add(i) as usize];
if !byte_eq(ca, cb, case_mode) && !((ca == 47 || ca == 92) && (cb == 47 || cb == 92)) {
return false;
}
}
true
},
}
}

/// Whether literal segment sequence `pat[po..po+plen]` (non-empty, not starting/ending with `/`)
/// occurs in `text[ts..te]` bounded by `ts`/separator on the left and `te`/separator on the right.
pub(crate) fn has_seg_seq_in(flavor: PathFlavor, text: &[u8], ts: u64, te: u64, pat: &[u8], po: u64, plen: u64, last_b: u8, case_mode: CaseMode) -> bool {
if te <= ts || te.wrapping_sub(ts) < plen || plen == 0 {
return false;
}
let mut pos: u64 = ts.wrapping_add(plen).wrapping_sub(1);
let fold: bool = matches!(case_mode, CaseMode::Insensitive);
let last_lo: u8 = if fold {
last_b.to_ascii_lowercase()
} else {
last_b
};
while pos < te {
let hit: u64 = find_byte_ci(text, pos, te, last_lo, fold);
if hit >= te {
return false;
}
let end: u64 = hit.wrapping_add(1);
if (end == te || rt::path::is_sep_in(flavor, text[end as usize])) && (end.wrapping_sub(plen) == ts || rt::path::is_sep_in(flavor, text[end.wrapping_sub(plen).wrapping_sub(1) as usize])) && (plen == 1 || path_bytes_eq_in(flavor, pat, po, text, end.wrapping_sub(plen), plen, case_mode)) {
return true;
}
pos = end;
}
false
}

pub(crate) fn base_sub_in(flavor: PathFlavor, base: &[u8], rel: &[u8], case_mode: CaseMode) -> u64 {
if base.is_empty() {
return 0;
}
if rel.len() > base.len() && rt::path::is_sep_in(flavor, rel[base.len()]) && path_bytes_eq_in(flavor, rel, 0, base, 0, base.len() as u64, case_mode) {
(base.len() as u64).wrapping_add(1)
} else {
(rel.len() as u64).wrapping_add(1)
}
}

pub(crate) fn base_sub(base: &[u8], rel: &[u8], case_mode: CaseMode) -> u64 {
base_sub_in(rt::path::host_flavor(), base, rel, case_mode)
}

/// Computes `base_sub(base, "$parent_rel/$name")` under `flavor` without allocating the joined
/// buffer. Under `PathFlavor.Windows`, `'/'` and `'\\'` match equivalently; under `PathFlavor.Posix`,
/// only `'/'` acts as a separator so literal backslashes stay untouched. `CaseMode.Insensitive`
/// compares the base prefix ASCII-case-insensitively so `add("Sub", ...)` matches a walked `sub`
/// directory.
pub(crate) fn base_sub_parent_in(flavor: PathFlavor, base: &[u8], parent_rel: &[u8], case_mode: CaseMode) -> u64 {
let blen: u64 = base.len() as u64;
if blen == 0 {
return 0;
}
let plen: u64 = parent_rel.len() as u64;
if plen < blen {
return NO_SUB;
}
if plen == blen {
if path_bytes_eq_in(flavor, parent_rel, 0, base, 0, blen, case_mode) {
blen.wrapping_add(1)
} else {
NO_SUB
}
} else if rt::path::is_sep_in(flavor, parent_rel[blen as usize]) && path_bytes_eq_in(flavor, parent_rel, 0, base, 0, blen, case_mode) {
blen.wrapping_add(1)
} else {
NO_SUB
}
}

pub(crate) fn eval_raw_rules_full(ig: &Ignore, rel: &[u8], leaf: u64, kind: EntryKind, best: &mut u64, state: &mut bool, anc_buf: &mut Bytes) {
let mut k: u64 = ig.raw_rules.len() as u64;
while k > 0 {
k = k.wrapping_sub(1);
let rr = &ig.raw_rules[k as usize];
if rr.score <= *best {
continue;
}
if (rr.score & SCORE_SEQ_MASK) <= ig.git_floor && rr.is_git {
continue;
}
if rr.dir_only && !matches!(kind, EntryKind::Dir) {
continue;
}
let pat = &rr.pattern[..];
let hit: bool = if rr.is_anc {
if rr.anchored {
match_ancestor_anchored_into(pat, &ig.bases[rr.base as usize], rel, ig.case_mode, anc_buf)
} else {
leaf_seg_fast(pat, 0, pat.len() as u64, rel, leaf, rel.len() as u64, ig.case_mode)
}
} else {
let sub: u64 = base_sub(&ig.bases[rr.base as usize], rel, ig.case_mode);
if sub > rel.len() as u64 {
false
} else if rr.anchored {
glob_at_plain(pat, 0, rel, sub, ig.case_mode)
} else {
leaf_seg_fast(pat, 0, pat.len() as u64, rel, leaf, rel.len() as u64, ig.case_mode)
}
};
if hit {
*best = rr.score;
*state = !rr.negated;
}
}
}

pub(crate) fn eval_raw_rules_entry_in(flavor: PathFlavor, ig: &Ignore, git_floor: u64, parent_rel: &[u8], name: &[u8], kind: EntryKind, best: &mut u64, state: &mut bool, scratch: &mut EntryScratch) {
let mut k: u64 = ig.raw_rules.len() as u64;
while k > 0 {
k = k.wrapping_sub(1);
let rr = &ig.raw_rules[k as usize];
if rr.score <= *best {
continue;
}
if (rr.score & SCORE_SEQ_MASK) <= git_floor && rr.is_git {
continue;
}
if rr.dir_only && !matches!(kind, EntryKind::Dir) {
continue;
}
let pat = &rr.pattern[..];
let hit: bool = if !rr.anchored {
if rr.is_anc {
leaf_seg_fast(pat, 0, pat.len() as u64, name, 0, name.len() as u64, ig.case_mode)
} else {
let sub: u64 = base_sub_parent_in(flavor, &ig.bases[rr.base as usize], parent_rel, ig.case_mode);
sub != NO_SUB && leaf_seg_fast(pat, 0, pat.len() as u64, name, 0, name.len() as u64, ig.case_mode)
}
} else if parent_rel.is_empty() {
if rr.is_anc {
match_ancestor_anchored_into(pat, &ig.bases[rr.base as usize], name, ig.case_mode, &mut scratch.anc_buf)
} else {
let sub: u64 = base_sub_in(flavor, &ig.bases[rr.base as usize], name, ig.case_mode);
sub <= name.len() as u64 && glob_at_plain(pat, 0, name, sub, ig.case_mode)
}
} else {
if !scratch.ready {
fill_joined_rel_in(flavor, &mut scratch.buf, parent_rel, name);
scratch.ready = true;
}
let full = &scratch.buf[..];
if rr.is_anc {
match_ancestor_anchored_into(pat, &ig.bases[rr.base as usize], full, ig.case_mode, &mut scratch.anc_buf)
} else {
let sub: u64 = base_sub_in(flavor, &ig.bases[rr.base as usize], full, ig.case_mode);
sub <= full.len() as u64 && glob_at_plain(pat, 0, full, sub, ig.case_mode)
}
};
if hit {
*best = rr.score;
*state = !rr.negated;
}
}
}

pub(crate) fn contains_range_hint(text: &[u8], ts: u64, te: u64, pat: &[u8], po: u64, plen: u64, last_b: u8, mode: CaseMode) -> bool {
if te.wrapping_sub(ts) < plen {
return false;
}
let fold: bool = matches!(mode, CaseMode::Insensitive);
let first_b: u8 = if fold {
pat[po as usize].to_ascii_lowercase()
} else {
pat[po as usize]
};
let mut pos: u64 = ts.wrapping_add(plen).wrapping_sub(1);
while pos < te {
let hit: u64 = find_byte_ci(text, pos, te, last_b, fold);
if hit >= te {
return false;
}
let st: u64 = hit.wrapping_add(1).wrapping_sub(plen);
let f: u8 = if fold {
text[st as usize].to_ascii_lowercase()
} else {
text[st as usize]
};
if plen == 1 || (f == first_b && (plen == 2 || (if !fold {
rt::bytes::eq(&pat[po as usize..po.wrapping_add(plen) as usize], &text[st as usize..st.wrapping_add(plen) as usize])
} else {
bytes_eq_ci(pat, po, text, st, plen)
}))) {
return true;
}
pos = hit.wrapping_add(1);
}
false
}

/// Checks whether a leaf-only rule (`match_kind <= MK_LEAF_GLOB`) matches `text[ls..le]`.
pub(crate) fn match_leaf_rule(ig: &Ignore, idx: u64, m: RuleMeta, text: &[u8], ls: u64, le: u64) -> bool {
let mk: u8 = m.match_kind;
if mk == MK_ALWAYS {
return true;
}
let llen: u64 = le.wrapping_sub(ls);
let mode: CaseMode = ig.case_mode;
let fold: bool = matches!(mode, CaseMode::Insensitive);
if mk == MK_LEAF_SUFFIX {
let slen: u64 = m.s_len as u64;
if llen < slen || (if fold {
text[le.wrapping_sub(1) as usize].to_ascii_lowercase()
} else {
text[le.wrapping_sub(1) as usize]
}) != m.hint {
return false;
}
let pb = ig.rules[idx as usize].pattern.as_bytes();
let so: u64 = m.s_off as u64;
return slen == 1 || (if !fold {
rt::bytes::eq(&pb[so as usize..so.wrapping_add(slen) as usize], &text[le.wrapping_sub(slen) as usize..le as usize])
} else {
bytes_eq_ci(pb, so, text, le.wrapping_sub(slen), slen)
});
}
if mk == MK_LEAF_PREFIX {
let plen: u64 = m.p_len as u64;
if llen < plen || (if fold {
text[ls as usize].to_ascii_lowercase()
} else {
text[ls as usize]
}) != m.hint {
return false;
}
let pb = ig.rules[idx as usize].pattern.as_bytes();
let po: u64 = m.p_off as u64;
return plen == 1 || (if !fold {
rt::bytes::eq(&pb[po as usize..po.wrapping_add(plen) as usize], &text[ls as usize..ls.wrapping_add(plen) as usize])
} else {
bytes_eq_ci(pb, po, text, ls, plen)
});
}
if mk == MK_LEAF_AFFIX {
let plen: u64 = m.p_len as u64;
let slen: u64 = m.s_len as u64;
if llen < plen.wrapping_add(slen) || (if fold {
text[ls as usize].to_ascii_lowercase()
} else {
text[ls as usize]
}) != m.hint {
return false;
}
let pb = ig.rules[idx as usize].pattern.as_bytes();
let po: u64 = m.p_off as u64;
let so: u64 = m.s_off as u64;
return if !fold {
rt::bytes::eq(&pb[po as usize..po.wrapping_add(plen) as usize], &text[ls as usize..ls.wrapping_add(plen) as usize]) && rt::bytes::eq(&pb[so as usize..so.wrapping_add(slen) as usize], &text[le.wrapping_sub(slen) as usize..le as usize])
} else {
bytes_eq_ci(pb, po, text, ls, plen) && bytes_eq_ci(pb, so, text, le.wrapping_sub(slen), slen)
};
}
if mk == MK_LEAF_CONTAINS {
return contains_range_hint(text, ls, le, ig.rules[idx as usize].pattern.as_bytes(), m.p_off as u64, m.p_len as u64, m.hint, mode);
}
let po: u64 = m.p_off as u64;
leaf_seg_fast(ig.rules[idx as usize].pattern.as_bytes(), po, po.wrapping_add(m.p_len as u64), text, ls, le, mode)
}

pub(crate) fn match_ancestor_lit(pat: &str, prefix: &[u8], rel: &[u8]) -> bool {
let plen: u64 = prefix.len() as u64;
if pat.len() as u64 != plen.wrapping_add(1).wrapping_add(rel.len() as u64) || pat.as_bytes()[plen as usize] != b'/' {
return false;
}
bytes_eq_exact(pat, 0, prefix, 0, plen) && bytes_eq_exact(pat, plen.wrapping_add(1), rel, 0, rel.len() as u64)
}

pub(crate) fn match_ancestor_prefix(pat: &str, p_len: u64, prefix: &[u8], rel: &[u8]) -> bool {
let total: u64 = (prefix.len() as u64).wrapping_add(1).wrapping_add(rel.len() as u64);
if total <= p_len {
return false;
}
if p_len == prefix.len() as u64 {
return bytes_eq_exact(pat, 0, prefix, 0, p_len);
}
if p_len < prefix.len() as u64 {
return prefix[p_len as usize] == 47 && bytes_eq_exact(pat, 0, prefix, 0, p_len);
}
let rem: u64 = p_len.wrapping_sub(prefix.len() as u64).wrapping_sub(1);
pat.as_bytes()[prefix.len()] == b'/' && rel[rem as usize] == 47 && bytes_eq_exact(pat, 0, prefix, 0, prefix.len() as u64) && bytes_eq_exact(pat, (prefix.len() as u64).wrapping_add(1), rel, 0, rem)
}

/// Evaluates rule `idx` against full relative byte path `rel` with precomputed `leaf` under `flavor`.
pub(crate) fn eval_rule_in(flavor: PathFlavor, ig: &Ignore, idx: u64, m: RuleMeta, rel: &[u8], leaf: u64, kind: EntryKind, best: &mut u64, state: &mut bool, anc_buf: &mut Bytes) {
if m.score <= *best {
return;
}
if (m.score & SCORE_SEQ_MASK) <= ig.git_floor && (m.flags & FLAG_IS_GIT_TIER) != 0 {
return;
}
if (m.flags & FLAG_DIR_ONLY) != 0 && !matches!(kind, EntryKind::Dir) {
return;
}
let mk: u8 = m.match_kind;
let is_anc: bool = (m.flags & FLAG_IS_ANCESTOR) != 0;
let eff_anc: bool = (m.flags & FLAG_EFF_ANCHORED) != 0;
if mk <= MK_LEAF_GLOB {
if is_anc {
if eff_anc {
return;
}
if !match_leaf_rule(ig, idx, m, rel, leaf, rel.len() as u64) {
return;
}
} else {
if !match_leaf_rule(ig, idx, m, rel, leaf, rel.len() as u64) {
return;
}
let sub: u64 = if (m.flags & FLAG_EMPTY_BASE) != 0 {
0
} else {
base_sub_in(flavor, &ig.bases[m.base as usize], rel, ig.case_mode)
};
if sub > rel.len() as u64 || (eff_anc && leaf != sub) {
return;
}
}
*best = m.score;
*state = (m.flags & FLAG_NEGATED) == 0;
return;
}
let fold: bool = matches!(ig.case_mode, CaseMode::Insensitive);
let hit: bool = if is_anc {
let base = &ig.bases[m.base as usize];
if (m.flags & FLAG_HAS_FIRST_HINT) != 0 && (base.is_empty() || (if fold {
base[0].to_ascii_lowercase()
} else {
base[0]
}) != m.hint) {
false
} else if !fold && mk == MK_PATH_LIT {
match_ancestor_lit(&ig.rules[idx as usize].pattern, base, rel)
} else if !fold && mk == MK_PATH_PREFIX {
match_ancestor_prefix(&ig.rules[idx as usize].pattern, m.p_len as u64, base, rel)
} else {
match_ancestor_anchored_into(ig.rules[idx as usize].pattern.as_bytes(), base, rel, ig.case_mode, anc_buf)
}
} else {
let sub: u64 = if (m.flags & FLAG_EMPTY_BASE) != 0 {
0
} else {
base_sub_in(flavor, &ig.bases[m.base as usize], rel, ig.case_mode)
};
if sub > rel.len() as u64 {
false
} else if (m.flags & FLAG_HAS_FIRST_HINT) != 0 && (sub >= rel.len() as u64 || (if fold {
rel[sub as usize].to_ascii_lowercase()
} else {
rel[sub as usize]
}) != m.hint) {
false
} else if mk == MK_PATH_LIT {
let plen: u64 = m.p_len as u64;
(rel.len() as u64).wrapping_sub(sub) == plen && path_bytes_eq_in(flavor, ig.rules[idx as usize].pattern.as_bytes(), 0, rel, sub, plen, ig.case_mode)
} else if mk == MK_PATH_PREFIX {
let plen: u64 = m.p_len as u64;
(rel.len() as u64).wrapping_sub(sub) > plen && rt::path::is_sep_in(flavor, rel[sub.wrapping_add(plen) as usize]) && path_bytes_eq_in(flavor, ig.rules[idx as usize].pattern.as_bytes(), 0, rel, sub, plen, ig.case_mode)
} else if mk == MK_PATH_CONTAINS {
let par_end: u64 = if matches!(flavor, PathFlavor::Posix) {
if leaf > sub {
leaf.wrapping_sub(1)
} else {
sub
}
} else {
let mut k: u64 = rel.len() as u64;
while k > sub && !rt::path::is_sep_in(flavor, rel[k.wrapping_sub(1) as usize]) {
k = k.wrapping_sub(1);
}
if k > sub {
k.wrapping_sub(1)
} else {
sub
}
};
has_seg_seq_in(flavor, rel, sub, par_end, ig.rules[idx as usize].pattern.as_bytes(), m.p_off as u64, m.p_len as u64, m.hint, ig.case_mode)
} else {
glob_at_plain(ig.rules[idx as usize].pattern.as_bytes(), 0, rel, if eff_anc {
sub
} else {
leaf
}, ig.case_mode)
}
};
if hit {
*best = m.score;
*state = (m.flags & FLAG_NEGATED) == 0;
}
}

pub(crate) fn eval_rule(ig: &Ignore, idx: u64, m: RuleMeta, rel: &[u8], leaf: u64, kind: EntryKind, best: &mut u64, state: &mut bool, anc_buf: &mut Bytes) {
eval_rule_in(rt::path::host_flavor(), ig, idx, m, rel, leaf, kind, best, state, anc_buf);
}

impl Ignore {
pub(crate) fn scan_chain(&self, start: u64, rel: &[u8], leaf: u64, kind: EntryKind, best: &mut u64, state: &mut bool, anc_buf: &mut Bytes) {
let mut head: u64 = start;
while head > 0 {
let i: u64 = head.wrapping_sub(1);
head = self.prev_rule[i as usize];
eval_rule(self, i, self.meta[i as usize], rel, leaf, kind, best, state, anc_buf);
}
}
}

/// Evaluates rule `idx` against split raw byte slices `(parent_rel, name)` under `flavor`,
/// materializing `scratch.buf` only when a multi-segment rule actually needs `"$parent_rel/$name"`.
pub(crate) fn eval_rule_entry_in(flavor: PathFlavor, ig: &Ignore, idx: u64, m: RuleMeta, git_floor: u64, parent_rel: &[u8], name: &[u8], kind: EntryKind, best: &mut u64, state: &mut bool, scratch: &mut EntryScratch) {
if m.score <= *best {
return;
}
if (m.score & SCORE_SEQ_MASK) <= git_floor && (m.flags & FLAG_IS_GIT_TIER) != 0 {
return;
}
if (m.flags & FLAG_DIR_ONLY) != 0 && !matches!(kind, EntryKind::Dir) {
return;
}
let mk: u8 = m.match_kind;
let is_anc: bool = (m.flags & FLAG_IS_ANCESTOR) != 0;
let eff_anc: bool = (m.flags & FLAG_EFF_ANCHORED) != 0;
let leaf: u64 = if parent_rel.is_empty() {
0
} else {
(parent_rel.len() as u64).wrapping_add(1)
};
if mk <= MK_LEAF_GLOB {
if is_anc {
if eff_anc || !match_leaf_rule(ig, idx, m, name, 0, name.len() as u64) {
return;
}
} else {
if !match_leaf_rule(ig, idx, m, name, 0, name.len() as u64) {
return;
}
let sub: u64 = if (m.flags & FLAG_EMPTY_BASE) != 0 {
0
} else {
base_sub_parent_in(flavor, &ig.bases[m.base as usize], parent_rel, ig.case_mode)
};
if sub == NO_SUB || (eff_anc && leaf != sub) {
return;
}
}
*best = m.score;
*state = (m.flags & FLAG_NEGATED) == 0;
return;
}
if parent_rel.is_empty() {
eval_rule_in(flavor, ig, idx, m, name, 0, kind, best, state, &mut scratch.anc_buf);
return;
}
if is_anc {
let base = &ig.bases[m.base as usize];
if (m.flags & FLAG_HAS_FIRST_HINT) != 0 && (base.is_empty() || !byte_eq(base[0], m.hint, ig.case_mode)) {
return;
}
} else {
let sub: u64 = if (m.flags & FLAG_EMPTY_BASE) != 0 {
0
} else {
base_sub_parent_in(flavor, &ig.bases[m.base as usize], parent_rel, ig.case_mode)
};
if sub == NO_SUB {
return;
}
if (m.flags & FLAG_HAS_FIRST_HINT) != 0 {
let fb: u8 = if sub < parent_rel.len() as u64 {
parent_rel[sub as usize]
} else if !name.is_empty() {
name[0]
} else {
return;
};
if !byte_eq(fb, m.hint, ig.case_mode) {
return;
}
}
if mk == MK_PATH_PREFIX {
let plen: u64 = m.p_len as u64;
if (sub.wrapping_add(plen) == parent_rel.len() as u64 || (sub.wrapping_add(plen) < parent_rel.len() as u64 && rt::path::is_sep_in(flavor, parent_rel[sub.wrapping_add(plen) as usize]))) && path_bytes_eq_in(flavor, ig.rules[idx as usize].pattern.as_bytes(), 0, parent_rel, sub, plen, ig.case_mode) {
*best = m.score;
*state = (m.flags & FLAG_NEGATED) == 0;
}
return;
}
if mk == MK_PATH_CONTAINS {
if sub < parent_rel.len() as u64 && has_seg_seq_in(flavor, parent_rel, sub, parent_rel.len() as u64, ig.rules[idx as usize].pattern.as_bytes(), m.p_off as u64, m.p_len as u64, m.hint, ig.case_mode) {
*best = m.score;
*state = (m.flags & FLAG_NEGATED) == 0;
}
return;
}
if mk == MK_PATH_LIT {
let plen: u64 = m.p_len as u64;
if sub < parent_rel.len() as u64 {
let pr_len: u64 = (parent_rel.len() as u64).wrapping_sub(sub);
let pat = &ig.rules[idx as usize].pattern;
if plen == pr_len.wrapping_add(1).wrapping_add(name.len() as u64) && pat.as_bytes()[pr_len as usize] == b'/' && path_bytes_eq_in(flavor, pat.as_bytes(), 0, parent_rel, sub, pr_len, ig.case_mode) && path_bytes_eq_in(flavor, pat.as_bytes(), pr_len.wrapping_add(1), name, 0, name.len() as u64, ig.case_mode) {
*best = m.score;
*state = (m.flags & FLAG_NEGATED) == 0;
}
}
return;
}
}
if !scratch.ready {
fill_joined_rel_in(flavor, &mut scratch.buf, parent_rel, name);
scratch.ready = true;
}
eval_rule_in(flavor, ig, idx, m, &scratch.buf, leaf, kind, best, state, &mut scratch.anc_buf);
}

impl Ignore {
pub(crate) fn scan_chain_entry_in(&self, flavor: PathFlavor, start: u64, git_floor: u64, parent_rel: &[u8], name: &[u8], kind: EntryKind, best: &mut u64, state: &mut bool, scratch: &mut EntryScratch) {
let mut head: u64 = start;
while head > 0 {
let i: u64 = head.wrapping_sub(1);
head = self.prev_rule[i as usize];
eval_rule_entry_in(flavor, self, i, self.meta[i as usize], git_floor, parent_rel, name, kind, best, state, scratch);
}
}
}

/// Looks up UTF-8 rule key `key` in a bucket map, cleanly missing on non-UTF-8 slices (since
/// ignore rule keys are always valid UTF-8).
#[inline]
pub(crate) fn lookup_bucket_bytes(m: &Map<Str, u64>, key: &[u8], case_mode: CaseMode) -> Option<u64> {
if matches!(case_mode, CaseMode::Insensitive) {
let has_upper: bool = 'find_9: { for i in 0u64..key.len() as u64 {
let b: u8 = key[i as usize];
if b >= b'A' && b <= b'Z' {
break 'find_9 true;
}
}
false
 };
if !has_upper {
return m.lookup_bytes(key);
}
if key.len() <= 32 {
let mut tmp: [u8; 32] = [0u8; 32];
for i in 0u64..key.len() as u64 {
tmp[i as usize] = key[i as usize].to_ascii_lowercase();
}
return m.lookup_bytes(&tmp[..key.len()]);
}
if key.len() <= 256 {
let mut tmp: [u8; 256] = [0u8; 256];
for i in 0u64..key.len() as u64 {
tmp[i as usize] = key[i as usize].to_ascii_lowercase();
}
return m.lookup_bytes(&tmp[..key.len()]);
}
let mut low: Bytes = Bytes::with_capacity(key.len());
lower_ascii_into(&mut low, key);
return m.lookup_bytes(&low);
}
m.lookup_bytes(key)
}

impl Ignore {
/// The ignore stack's explicit verdict for raw byte path `rel`: `Some(true)` when ignored,
/// `Some(false)` when re-included by a `!` rule, or `None` when no rule matched. A folded stack
/// (`--ignore-file-case-insensitive`) folds literal bytes inside the matchers; `rel` itself is
/// never rewritten, so callers' path bytes keep their exact case.
pub fn verdict_bytes(&self, rel: &[u8], kind: EntryKind) -> Option<bool> {
verdict_bytes_plain(self, rel, kind)
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ScanQuery {
pub(crate) flavor: PathFlavor,
pub(crate) git_floor: u64,
pub(crate) nlo: u64,
pub(crate) nhi: u64,
pub(crate) plen: u64,
pub(crate) kind: EntryKind,
pub(crate) is_entry: bool,
pub(crate) is_dir: bool,
pub(crate) has_parent: bool,
pub(crate) fb: u8,
pub(crate) lb: u8,
pub(crate) pf: u8,
}

pub(crate) fn byte_mask32(buf: &[u8], lo: u64, hi: u64) -> u32 {
let mut m: u32 = 0;
for k in lo..hi {
m |= 1u32.wrapping_shl((buf[k as usize] & 31) as u32);
}
m
}

pub(crate) fn eval_gen_idx(ig: &Ignore, meta_v: &[RuleMeta], q: ScanQuery, i: u64, nbuf: &[u8], pbuf: &[u8], best: &mut u64, state: &mut bool, scratch: &mut EntryScratch) {
let m: RuleMeta = meta_v[i as usize];
if m.score <= *best || ((m.flags & FLAG_DIR_ONLY) != 0 && !q.is_dir) {
return;
}
if q.git_floor > 0 && (m.score & SCORE_SEQ_MASK) <= q.git_floor && (m.flags & FLAG_IS_GIT_TIER) != 0 {
return;
}
if m.match_kind == MK_LEAF_AFFIX && (q.nhi.wrapping_sub(q.nlo) < (m.p_len as u64).wrapping_add(m.s_len as u64) || q.lb != (m.key_off & 0xff) as u8) {
return;
}
if q.is_entry {
eval_rule_entry_in(q.flavor, ig, i, m, q.git_floor, pbuf, nbuf, q.kind, best, state, scratch);
} else {
eval_rule_in(q.flavor, ig, i, m, nbuf, q.nlo, q.kind, best, state, &mut scratch.anc_buf);
}
}

pub(crate) fn scan_hints(ig: &Ignore, meta_v: &[RuleMeta], q: ScanQuery, b: &HintBucket, needle: u8, nbuf: &[u8], pbuf: &[u8], best: &mut u64, state: &mut bool, scratch: &mut EntryScratch) {
let hv = &b.hints[..];
let iv = &b.idxs[..];
let n: u64 = hv.len() as u64;
let mut k: u64 = 0;
let vn: U8x16 = U8x16::splat(needle);
while k.wrapping_add(16) <= n {
let mut mm: u32 = U8x16::load(hv, k as usize).eq(vn).bitmask();
while mm != 0 {
eval_gen_idx(ig, meta_v, q, iv[k.wrapping_add(mm.trailing_zeros() as u32 as u64) as usize] as u64, nbuf, pbuf, best, state, scratch);
mm &= mm.wrapping_sub(1);
}
k = k.wrapping_add(16);
}
while k < n {
if hv[k as usize] == needle {
eval_gen_idx(ig, meta_v, q, iv[k as usize] as u64, nbuf, pbuf, best, state, scratch);
}
k = k.wrapping_add(1);
}
}

pub(crate) fn scan_masks(ig: &Ignore, meta_v: &[RuleMeta], q: ScanQuery, b: &MaskBucket, have: u32, nbuf: &[u8], pbuf: &[u8], best: &mut u64, state: &mut bool, scratch: &mut EntryScratch) {
let mv = &b.masks[..];
let iv = &b.idxs[..];
let n: u64 = mv.len() as u64;
let mut k: u64 = 0;
let vh: U32x4 = U32x4::splat(have);
while k.wrapping_add(4) <= n {
let vm: U32x4 = U32x4::load(mv, k as usize);
let mut mm: u32 = (vh & vm).eq(vm).bitmask();
while mm != 0 {
eval_gen_idx(ig, meta_v, q, iv[k.wrapping_add(mm.trailing_zeros() as u32 as u64) as usize] as u64, nbuf, pbuf, best, state, scratch);
mm &= mm.wrapping_sub(1);
}
k = k.wrapping_add(4);
}
while k < n {
if (have & mv[k as usize]) == mv[k as usize] {
eval_gen_idx(ig, meta_v, q, iv[k as usize] as u64, nbuf, pbuf, best, state, scratch);
}
k = k.wrapping_add(1);
}
}

/// Evaluates partitioned `ig.general` buckets with SIMD hint-byte and 32-bit mask scans.
/// Every rule has a distinct 1-based sequence in `score`, so taking max `score` is order-invariant.
pub(crate) fn scan_general(ig: &Ignore, q: ScanQuery, nbuf: &[u8], pbuf: &[u8], best: &mut u64, state: &mut bool, scratch: &mut EntryScratch) {
let meta_v = &ig.meta[..];
let rv = &ig.gen_rest[..];
let mut g: u64 = rv.len() as u64;
while g > 0 {
g = g.wrapping_sub(1);
let i: u64 = rv[g as usize] as u64;
let m: RuleMeta = meta_v[i as usize];
if q.has_parent && (m.flags & (FLAG_HAS_FIRST_HINT | FLAG_EMPTY_BASE)) == (FLAG_HAS_FIRST_HINT | FLAG_EMPTY_BASE) && (if q.plen > 0 {
q.pf
} else {
q.fb
}) != m.hint {
continue;
}
eval_gen_idx(ig, meta_v, q, i, nbuf, pbuf, best, state, scratch);
}
if !ig.gen_pf.idxs.is_empty() || !ig.gen_pc.idxs.is_empty() {
if q.has_parent {
if q.plen > 0 {
if !ig.gen_pf.idxs.is_empty() {
scan_hints(ig, meta_v, q, &ig.gen_pf, q.pf, nbuf, pbuf, best, state, scratch);
}
if !ig.gen_pc.idxs.is_empty() {
scan_masks(ig, meta_v, q, &ig.gen_pc, byte_mask32(pbuf, 0, q.plen), nbuf, pbuf, best, state, scratch);
}
}
} else if !matches!(q.flavor, PathFlavor::Posix) || (!q.is_entry && q.nlo == 1) || (q.is_entry && has_byte_range(nbuf, q.nlo, q.nhi, 47)) {
for &r in ig.gen_pf.idxs.iter() {
eval_gen_idx(ig, meta_v, q, r as u64, nbuf, pbuf, best, state, scratch);
}
for &r in ig.gen_pc.idxs.iter() {
eval_gen_idx(ig, meta_v, q, r as u64, nbuf, pbuf, best, state, scratch);
}
}
}
if q.nhi > q.nlo {
if !ig.gen_nc.idxs.is_empty() {
scan_masks(ig, meta_v, q, &ig.gen_nc, byte_mask32(nbuf, q.nlo, q.nhi), nbuf, pbuf, best, state, scratch);
}
if !ig.gen_lb.idxs.is_empty() {
scan_hints(ig, meta_v, q, &ig.gen_lb, q.lb, nbuf, pbuf, best, state, scratch);
}
if !ig.gen_fb.idxs.is_empty() {
scan_hints(ig, meta_v, q, &ig.gen_fb, q.fb, nbuf, pbuf, best, state, scratch);
}
}
}

/// `Ignore.verdict_bytes` over raw byte path `rel`.
pub(crate) fn verdict_bytes_plain(ig: &Ignore, rel: &[u8], kind: EntryKind) -> Option<bool> {
if !ig.has_any_rules() {
return None;
}
let mut best: u64 = 0;
let mut state: bool = false;
let n: u64 = rel.len() as u64;
let mut leaf: u64 = n;
let mut dot: u64 = n;
while leaf > 0 {
let b: u8 = rel[leaf.wrapping_sub(1) as usize];
if b == 47 {
break;
}
if b == 46 && dot == n {
dot = leaf.wrapping_sub(1);
}
leaf = leaf.wrapping_sub(1);
}
let is_dir: bool = matches!(kind, EntryKind::Dir);
let fold: bool = matches!(ig.case_mode, CaseMode::Insensitive);
let llen: u64 = n.wrapping_sub(leaf);
let fb: u8 = if llen > 0 {
let b: u8 = rel[leaf as usize];
if fold {
b.to_ascii_lowercase()
} else {
b
}
} else {
0
};
let lb: u8 = if llen > 0 {
let b: u8 = rel[n.wrapping_sub(1) as usize];
if fold {
b.to_ascii_lowercase()
} else {
b
}
} else {
0
};
let mut sc: EntryScratch = EntryScratch::new();
if (is_dir || ig.exact_files > 0) && ig.exact_b0 != 0 && llen > 0 {
let (b0, b1) = bloom_bits_pair(fb, lb, llen);
if (ig.exact_b0 & b0) != 0 && (ig.exact_b1 & b1) != 0 {
if let Some(head) = lookup_bucket_bytes(&ig.exact, &rel[leaf as usize..n as usize], ig.case_mode) {
ig.scan_chain(head, rel, leaf, kind, &mut best, &mut state, &mut sc.anc_buf);
}
}
}
if best < ig.max_ext_score && (is_dir || ig.ext_files > 0) && dot.wrapping_add(1) < n {
let elo: u64 = dot.wrapping_add(1);
let eb: u8 = rel[elo as usize];
let ef: u8 = if fold {
eb.to_ascii_lowercase()
} else {
eb
};
let (b0, b1) = bloom_bits_pair(ef, lb, n.wrapping_sub(elo));
if (ig.ext_b0 & b0) != 0 && (ig.ext_b1 & b1) != 0 {
if let Some(head) = lookup_bucket_bytes(&ig.ext, &rel[elo as usize..n as usize], ig.case_mode) {
ig.scan_chain(head, rel, leaf, kind, &mut best, &mut state, &mut sc.anc_buf);
}
}
}
if best < ig.max_gen_score && (is_dir || ig.general_files > 0) {
let flavor: PathFlavor = rt::path::host_flavor();
let plen: u64 = if leaf > 0 {
leaf.wrapping_sub(1)
} else {
0
};
let pf: u8 = if plen > 0 {
let b: u8 = rel[0];
if fold {
b.to_ascii_lowercase()
} else {
b
}
} else {
0
};
let q: ScanQuery = ScanQuery { flavor, git_floor: ig.git_floor, nlo: leaf, nhi: n, plen, kind, is_entry: false, is_dir, has_parent: matches!(flavor, PathFlavor::Posix) && leaf != 1, fb, lb, pf };
scan_general(ig, q, rel, rel, &mut best, &mut state, &mut sc);
}
if !ig.raw_rules.is_empty() {
eval_raw_rules_full(ig, rel, leaf, kind, &mut best, &mut state, &mut sc.anc_buf);
}
if best > 0 {
Some(state)
} else {
None
}
}

impl Ignore {
/// The ignore stack's explicit verdict for UTF-8 `rel`: `Some(true)` when ignored, `Some(false)`
/// when re-included by a `!` rule, or `None` when no rule matched.
pub fn verdict(&self, rel: &str, kind: EntryKind) -> Option<bool> {
self.verdict_bytes(rel.as_bytes(), kind)
}
}

/// Zero-alloc ranked verdict over split raw byte slices `(parent_rel, name)`, returning
/// `Some((tier_rank, ignored))` so callers composing a shared root `Ignore` with a nested
/// directory `Ignore` resolve cross-tier precedence without copying rules. When `skip_git`
/// is true, `Tier.Exclude` and `Tier.Gitignore` rules are masked via `git_floor = u64.MAX`.
pub(crate) fn ignore_verdict_ranked_entry_in(flavor: PathFlavor, ig: &Ignore, parent_rel: &[u8], name: &[u8], kind: EntryKind, skip_git: bool, scratch: &mut EntryScratch) -> Option<(u8, bool)> {
ignore_verdict_ranked_entry_plain(flavor, ig, parent_rel, name, kind, skip_git, scratch)
}

/// The ranked verdict body: matchers fold case themselves, so `parent_rel`/`name` are never
/// rewritten and `scratch` only ever holds the caller's exact-case joined path.
pub(crate) fn ignore_verdict_ranked_entry_plain(flavor: PathFlavor, ig: &Ignore, parent_rel: &[u8], name: &[u8], kind: EntryKind, skip_git: bool, scratch: &mut EntryScratch) -> Option<(u8, bool)> {
if !ig.has_any_rules() {
return None;
}
let git_floor: u64 = if skip_git {
u64::MAX
} else {
ig.git_floor
};
let mut best: u64 = 0;
let mut state: bool = false;
let is_dir: bool = matches!(kind, EntryKind::Dir);
let fold: bool = matches!(ig.case_mode, CaseMode::Insensitive);
let nlen: u64 = name.len() as u64;
let fb: u8 = if nlen > 0 {
let b: u8 = name[0];
if fold {
b.to_ascii_lowercase()
} else {
b
}
} else {
0
};
let lb: u8 = if nlen > 0 {
let b: u8 = name[nlen.wrapping_sub(1) as usize];
if fold {
b.to_ascii_lowercase()
} else {
b
}
} else {
0
};
if (is_dir || ig.exact_files > 0) && ig.exact_b0 != 0 && nlen > 0 {
let (b0, b1) = bloom_bits_pair(fb, lb, nlen);
if (ig.exact_b0 & b0) != 0 && (ig.exact_b1 & b1) != 0 {
if let Some(head) = lookup_bucket_bytes(&ig.exact, name, ig.case_mode) {
ig.scan_chain_entry_in(flavor, head, git_floor, parent_rel, name, kind, &mut best, &mut state, scratch);
}
}
}
if best < ig.max_ext_score && (is_dir || ig.ext_files > 0) && nlen > 1 {
let mut dot: u64 = nlen;
while dot > 0 {
dot = dot.wrapping_sub(1);
if name[dot as usize] == 46 {
let elo: u64 = dot.wrapping_add(1);
if elo < nlen {
let eb: u8 = name[elo as usize];
let ef: u8 = if fold {
eb.to_ascii_lowercase()
} else {
eb
};
let (b0, b1) = bloom_bits_pair(ef, lb, nlen.wrapping_sub(elo));
if (ig.ext_b0 & b0) != 0 && (ig.ext_b1 & b1) != 0 {
if let Some(head) = lookup_bucket_bytes(&ig.ext, &name[elo as usize..nlen as usize], ig.case_mode) {
ig.scan_chain_entry_in(flavor, head, git_floor, parent_rel, name, kind, &mut best, &mut state, scratch);
}
}
}
break;
}
}
}
if best < ig.max_gen_score && (is_dir || ig.general_files > 0) {
let has_parent: bool = !parent_rel.is_empty();
let pf: u8 = if has_parent {
let b: u8 = parent_rel[0];
if fold {
b.to_ascii_lowercase()
} else {
b
}
} else {
0
};
let q: ScanQuery = ScanQuery { flavor, git_floor, nlo: 0, nhi: nlen, plen: parent_rel.len() as u64, kind, is_entry: true, is_dir, has_parent, fb, lb, pf };
scan_general(ig, q, name, parent_rel, &mut best, &mut state, scratch);
}
if !ig.raw_rules.is_empty() {
eval_raw_rules_entry_in(flavor, ig, git_floor, parent_rel, name, kind, &mut best, &mut state, scratch);
}
if best > 0 {
Some(((best >> 56u64) as u8, state))
} else {
None
}
}

#[inline]
pub(crate) fn ignore_verdict_ranked_entry(ig: &Ignore, parent_rel: &[u8], name: &[u8], kind: EntryKind, skip_git: bool, scratch: &mut EntryScratch) -> Option<(u8, bool)> {
ignore_verdict_ranked_entry_in(rt::path::host_flavor(), ig, parent_rel, name, kind, skip_git, scratch)
}

/// Zero-alloc variant of `Ignore.verdict_bytes` under explicit `flavor`.
#[inline]
pub(crate) fn ignore_verdict_entry_in(flavor: PathFlavor, ig: &Ignore, parent_rel: &[u8], name: &[u8], kind: EntryKind, scratch: &mut EntryScratch) -> Option<bool> {
match ignore_verdict_ranked_entry_in(flavor, ig, parent_rel, name, kind, false, scratch) {
Some(value) => Some(value.1),
None => None,
}
}

/// Zero-alloc variant of `Ignore.verdict_bytes` for `Walk.next` and `RawWalk.next`.
#[inline]
pub(crate) fn ignore_verdict_entry(ig: &Ignore, parent_rel: &[u8], name: &[u8], kind: EntryKind, scratch: &mut EntryScratch) -> Option<bool> {
ignore_verdict_entry_in(rt::path::host_flavor(), ig, parent_rel, name, kind, scratch)
}

impl Ignore {
/// Whether raw byte path `rel` is ignored: every applicable rule is tried by precedence tier,
/// and the last match in the highest matching tier decides (a `!` rule re-includes).
pub fn ignored_bytes(&self, rel: &[u8], kind: EntryKind) -> bool {
match self.verdict_bytes(rel, kind) {
Some(value) => value,
None => false,
}
}
}

impl Ignore {
/// Whether `rel` is ignored: every applicable rule is tried by precedence tier, and the last
/// match in the highest matching tier decides (a `!` rule re-includes).
pub fn ignored(&self, rel: &str, kind: EntryKind) -> bool {
self.ignored_bytes(rel.as_bytes(), kind)
}
}
