//! Path matching, rule evaluation, and the verdicts of the ignore stack.

use super::index::lookup_bucket;
use super::{
    FLAG_DIR_ONLY, FLAG_EFF_ANCHORED, FLAG_EMPTY_BASE, FLAG_HAS_FIRST_HINT, FLAG_IS_ANCESTOR,
    FLAG_IS_GIT_TIER, FLAG_NEGATED, HintBucket, Ignore, MaskBucket, MatchKind, RuleMeta,
    SCORE_SEQ_MASK, score_tier,
};
use crate::glob::class::{byte_eq, find_byte_ci};
use crate::glob::matching::{glob_at_plain, has_byte, leaf_seg_fast, match_ancestor_anchored_into};
use crate::glob::{EntryScratch, path_bytes_eq};
use crate::simd::{for_each_equal, for_each_subset};
use crate::walk::{CaseMode, EntryKind};

/// The two 64-bit Bloom masks of a key, from its first and last byte, already folded, and its
/// length.
#[inline]
fn bloom_bits_pair(first: u8, last: u8, len: usize) -> (u64, u64) {
    let (c0, c1, len) = (u64::from(first), u64::from(last), len as u64);
    let h0 = (c0 * 37) ^ (c1 * 17) ^ len.wrapping_mul(13);
    let h1 = (c0 * 7) ^ (c1 * 53) ^ len.wrapping_mul(29) ^ (c0 >> 2);
    (1 << (h0 & 63), 1 << (h1 & 63))
}

/// The two 64-bit Bloom masks of a non-empty key.
#[inline]
pub(super) fn bloom_bits(key: &[u8], case_mode: CaseMode) -> (u64, u64) {
    let first = case_mode.fold(key[0]);
    let last = case_mode.fold(key[key.len() - 1]);
    bloom_bits_pair(first, last, key.len())
}

/// Whether the segments `seq`, which neither start nor end with `/` and end with `last`, occur in
/// `text[ts..te]` between separators or its ends.
pub(crate) fn has_seg_seq(
    text: &[u8],
    ts: usize,
    te: usize,
    seq: &[u8],
    last: u8,
    case_mode: CaseMode,
) -> bool {
    let len = seq.len();
    if te <= ts || te - ts < len || len == 0 {
        return false;
    }
    let mut pos = ts + len - 1;
    let last = case_mode.fold(last);
    while pos < te {
        let hit = find_byte_ci(text, pos, te, last, case_mode.is_fold());
        if hit >= te {
            return false;
        }
        let end = hit + 1;
        let start = end - len;
        if (end == te || text[end] == b'/')
            && (start == ts || text[start - 1] == b'/')
            && (len == 1 || path_bytes_eq(seq, &text[start..end], case_mode))
        {
            return true;
        }
        pos = end;
    }
    false
}

/// Where the part of `rel` below `base` starts, or `None` when `base` does not cover it.
fn base_sub(base: &[u8], rel: &[u8], case_mode: CaseMode) -> Option<usize> {
    if base.is_empty() {
        return Some(0);
    }
    let covered = rel.len() > base.len()
        && rel[base.len()] == b'/'
        && path_bytes_eq(&rel[..base.len()], base, case_mode);
    covered.then_some(base.len() + 1)
}

/// `base_sub` for `parent_rel/name`, without joining them.
#[inline]
pub(crate) fn base_sub_parent(
    base: &[u8],
    parent_rel: &[u8],
    case_mode: CaseMode,
) -> Option<usize> {
    let len = base.len();
    if len == 0 {
        return Some(0);
    }
    let covered = parent_rel.len() >= len
        && (parent_rel.len() == len || parent_rel[len] == b'/')
        && path_bytes_eq(&parent_rel[..len], base, case_mode);
    covered.then_some(len + 1)
}

/// The best match so far: its score, 0 for none, and whether it ignores the entry.
#[derive(Clone, Copy, Default)]
struct Best {
    score: u64,
    ignored: bool,
}

impl Best {
    #[inline]
    fn take(&mut self, meta: &RuleMeta) {
        self.score = meta.score;
        self.ignored = meta.flags & FLAG_NEGATED == 0;
    }
}

/// Whether the literal `lit` occurs in `text[ts..te]`. `last` is its last byte, folded.
fn contains_hint(
    text: &[u8],
    ts: usize,
    te: usize,
    lit: &[u8],
    last: u8,
    case_mode: CaseMode,
) -> bool {
    let len = lit.len();
    if te - ts < len {
        return false;
    }
    let first = case_mode.fold(lit[0]);
    let mut pos = ts + len - 1;
    while pos < te {
        let hit = find_byte_ci(text, pos, te, last, case_mode.is_fold());
        if hit >= te {
            return false;
        }
        let st = hit + 1 - len;
        if len == 1
            || (case_mode.fold(text[st]) == first
                && (len == 2 || path_bytes_eq(lit, &text[st..st + len], case_mode)))
        {
            return true;
        }
        pos = hit + 1;
    }
    false
}

/// Whether the anchored literal `pat` of an ancestor is `prefix/rel`.
fn match_ancestor_lit(pat: &[u8], prefix: &[u8], rel: &[u8]) -> bool {
    pat.strip_prefix(prefix)
        .and_then(|rest| rest.strip_prefix(b"/"))
        == Some(rel)
}

/// Whether `prefix/rel` is below the directory `dir` of an ancestor's rule `dir/**`.
fn match_ancestor_prefix(dir: &[u8], prefix: &[u8], rel: &[u8]) -> bool {
    if dir.len() == prefix.len() {
        return dir == prefix;
    }
    if dir.len() < prefix.len() {
        return prefix[dir.len()] == b'/' && prefix.starts_with(dir);
    }
    dir.strip_prefix(prefix)
        .and_then(|rest| rest.strip_prefix(b"/"))
        .is_some_and(|rest| {
            rel.len() > rest.len() && rel[rest.len()] == b'/' && rel.starts_with(rest)
        })
}

/// What stays the same while the general rules are scanned for one entry.
#[derive(Clone, Copy)]
struct ScanQuery<'q> {
    git_floor: u64,
    /// The whole relative path, or the name alone for a split query.
    text: &'q [u8],
    /// Where the leaf name starts in `text`.
    leaf: usize,
    /// The parent, without the last separator. Empty in the root.
    parent: &'q [u8],
    kind: EntryKind,
    /// Whether `text` is only the name.
    is_entry: bool,
    has_parent: bool,
    first: u8,
    last: u8,
    parent_first: u8,
}

fn byte_mask32(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0, |mask, b| mask | 1 << (b & 31))
}

impl Ignore {
    #[inline]
    fn base(&self, meta: &RuleMeta) -> &[u8] {
        &self.bases[meta.base as usize]
    }

    /// Whether a rule that looks only at the leaf name matches `text[ls..le]`.
    fn match_leaf_rule(&self, idx: usize, m: &RuleMeta, text: &[u8], ls: usize, le: usize) -> bool {
        if m.match_kind == MatchKind::Always {
            return true;
        }
        let mode = self.case_mode;
        let leaf = &text[ls..le];
        let pat = self.rules[idx].pattern.as_slice();
        let prefix = || &pat[m.p_off as usize..][..m.p_len as usize];
        let suffix = || &pat[m.s_off as usize..][..m.s_len as usize];
        match m.match_kind {
            MatchKind::LeafSuffix => {
                let len = m.s_len as usize;
                if leaf.len() < len || mode.fold(leaf[leaf.len() - 1]) != m.hint {
                    return false;
                }
                len == 1 || path_bytes_eq(suffix(), &leaf[leaf.len() - len..], mode)
            }
            MatchKind::LeafPrefix => {
                let len = m.p_len as usize;
                if leaf.len() < len || mode.fold(leaf[0]) != m.hint {
                    return false;
                }
                len == 1 || path_bytes_eq(prefix(), &leaf[..len], mode)
            }
            MatchKind::LeafAffix => {
                let (plen, slen) = (m.p_len as usize, m.s_len as usize);
                if leaf.len() < plen + slen || mode.fold(leaf[0]) != m.hint {
                    return false;
                }
                path_bytes_eq(prefix(), &leaf[..plen], mode)
                    && path_bytes_eq(suffix(), &leaf[leaf.len() - slen..], mode)
            }
            MatchKind::LeafContains => contains_hint(text, ls, le, prefix(), m.hint, mode),
            _ => {
                let po = m.p_off as usize;
                leaf_seg_fast(pat, po, po + m.p_len as usize, text, ls, le, mode)
            }
        }
    }

    /// Whether the rule cannot apply, whatever the names are.
    #[inline]
    fn rule_is_out(m: &RuleMeta, git_floor: u64, kind: EntryKind, best: &Best) -> bool {
        m.score <= best.score
            || (m.score & SCORE_SEQ_MASK <= git_floor && m.flags & FLAG_IS_GIT_TIER != 0)
            || (m.flags & FLAG_DIR_ONLY != 0 && kind != EntryKind::Dir)
    }

    /// Evaluates rule `idx` for the whole relative path `rel`, whose leaf starts at `leaf`.
    #[expect(clippy::too_many_arguments)]
    fn eval_rule(
        &self,
        idx: usize,
        m: &RuleMeta,
        git_floor: u64,
        rel: &[u8],
        leaf: usize,
        kind: EntryKind,
        best: &mut Best,
        anc_buf: &mut Vec<u8>,
    ) {
        if Self::rule_is_out(m, git_floor, kind, best) {
            return;
        }
        let is_anc = m.flags & FLAG_IS_ANCESTOR != 0;
        let eff_anc = m.flags & FLAG_EFF_ANCHORED != 0;
        let mode = self.case_mode;
        let sub = || {
            if m.flags & FLAG_EMPTY_BASE != 0 {
                Some(0)
            } else {
                base_sub(self.base(m), rel, mode)
            }
        };
        if m.match_kind <= MatchKind::LeafGlob {
            if is_anc && eff_anc {
                return;
            }
            if !self.match_leaf_rule(idx, m, rel, leaf, rel.len()) {
                return;
            }
            if !is_anc {
                let Some(sub) = sub() else { return };
                if eff_anc && leaf != sub {
                    return;
                }
            }
            best.take(m);
            return;
        }
        let pat = self.rules[idx].pattern.as_slice();
        let has_hint = m.flags & FLAG_HAS_FIRST_HINT != 0;
        let hit = if is_anc {
            let base = self.base(m);
            if has_hint && (base.is_empty() || mode.fold(base[0]) != m.hint) {
                false
            } else if !mode.is_fold() && m.match_kind == MatchKind::PathLit {
                match_ancestor_lit(pat, base, rel)
            } else if !mode.is_fold() && m.match_kind == MatchKind::PathPrefix {
                match_ancestor_prefix(&pat[..m.p_len as usize], base, rel)
            } else {
                match_ancestor_anchored_into(pat, base, rel, mode, anc_buf)
            }
        } else {
            let Some(sub) = sub() else { return };
            let below = &rel[sub..];
            if has_hint && (below.is_empty() || mode.fold(below[0]) != m.hint) {
                return;
            }
            let plen = m.p_len as usize;
            match m.match_kind {
                MatchKind::PathLit => below.len() == plen && path_bytes_eq(pat, below, mode),
                MatchKind::PathPrefix => {
                    below.len() > plen
                        && below[plen] == b'/'
                        && path_bytes_eq(&pat[..plen], &below[..plen], mode)
                }
                MatchKind::PathContains => {
                    let parent_end = if leaf > sub { leaf - 1 } else { sub };
                    let seq = &pat[m.p_off as usize..][..plen];
                    has_seg_seq(rel, sub, parent_end, seq, m.hint, mode)
                }
                _ => glob_at_plain(pat, 0, rel, if eff_anc { sub } else { leaf }, mode),
            }
        };
        if hit {
            best.take(m);
        }
    }

    /// Evaluates rule `idx` for the split path `parent_rel` and `name`. The two are joined only
    /// when a rule of several segments needs that.
    #[expect(clippy::too_many_arguments)]
    fn eval_rule_entry(
        &self,
        idx: usize,
        m: &RuleMeta,
        git_floor: u64,
        parent_rel: &[u8],
        name: &[u8],
        kind: EntryKind,
        best: &mut Best,
        scratch: &mut EntryScratch,
    ) {
        if Self::rule_is_out(m, git_floor, kind, best) {
            return;
        }
        let is_anc = m.flags & FLAG_IS_ANCESTOR != 0;
        let eff_anc = m.flags & FLAG_EFF_ANCHORED != 0;
        let mode = self.case_mode;
        let leaf = if parent_rel.is_empty() {
            0
        } else {
            parent_rel.len() + 1
        };
        let sub = || {
            if m.flags & FLAG_EMPTY_BASE != 0 {
                Some(0)
            } else {
                base_sub_parent(self.base(m), parent_rel, mode)
            }
        };
        if m.match_kind <= MatchKind::LeafGlob {
            if (is_anc && eff_anc) || !self.match_leaf_rule(idx, m, name, 0, name.len()) {
                return;
            }
            if !is_anc {
                let Some(sub) = sub() else { return };
                if eff_anc && leaf != sub {
                    return;
                }
            }
            best.take(m);
            return;
        }
        if parent_rel.is_empty() {
            let anc_buf = &mut scratch.anc_buf;
            self.eval_rule(idx, m, git_floor, name, 0, kind, best, anc_buf);
            return;
        }
        let has_hint = m.flags & FLAG_HAS_FIRST_HINT != 0;
        if is_anc {
            let base = self.base(m);
            if has_hint && (base.is_empty() || !byte_eq(base[0], m.hint, mode)) {
                return;
            }
        } else {
            let Some(sub) = sub() else { return };
            // The part of the parent below the base, or nothing when the base is the parent.
            let below = parent_rel.get(sub..).unwrap_or_default();
            if has_hint {
                let Some(&first) = below.first().or_else(|| name.first()) else {
                    return;
                };
                if !byte_eq(first, m.hint, mode) {
                    return;
                }
            }
            let pat = self.rules[idx].pattern.as_slice();
            let plen = m.p_len as usize;
            let hit = match m.match_kind {
                MatchKind::PathPrefix => {
                    (below.len() == plen || (below.len() > plen && below[plen] == b'/'))
                        && path_bytes_eq(&pat[..plen], &below[..plen], mode)
                }
                MatchKind::PathContains => {
                    let seq = &pat[m.p_off as usize..][..plen];
                    has_seg_seq(below, 0, below.len(), seq, m.hint, mode)
                }
                MatchKind::PathLit => {
                    !below.is_empty()
                        && plen == below.len() + 1 + name.len()
                        && pat[below.len()] == b'/'
                        && path_bytes_eq(&pat[..below.len()], below, mode)
                        && path_bytes_eq(&pat[below.len() + 1..], name, mode)
                }
                _ => {
                    self.eval_rule_joined(
                        idx, m, git_floor, parent_rel, name, leaf, kind, best, scratch,
                    );
                    return;
                }
            };
            if hit {
                best.take(m);
            }
            return;
        }
        self.eval_rule_joined(
            idx, m, git_floor, parent_rel, name, leaf, kind, best, scratch,
        );
    }

    #[expect(clippy::too_many_arguments)]
    fn eval_rule_joined(
        &self,
        idx: usize,
        m: &RuleMeta,
        git_floor: u64,
        parent_rel: &[u8],
        name: &[u8],
        leaf: usize,
        kind: EntryKind,
        best: &mut Best,
        scratch: &mut EntryScratch,
    ) {
        scratch.fill(parent_rel, name);
        let EntryScratch { buf, anc_buf, .. } = scratch;
        self.eval_rule(idx, m, git_floor, buf, leaf, kind, best, anc_buf);
    }

    /// Evaluates every rule with the key whose last rule is `head`.
    fn scan_chain(
        &self,
        head: u32,
        q: &ScanQuery<'_>,
        best: &mut Best,
        scratch: &mut EntryScratch,
    ) {
        let mut head = head as usize;
        while head > 0 {
            let i = head - 1;
            head = self.prev_rule[i] as usize;
            self.eval_query(i, &self.meta[i], q, best, scratch);
        }
    }

    #[inline]
    fn eval_query(
        &self,
        i: usize,
        m: &RuleMeta,
        q: &ScanQuery<'_>,
        best: &mut Best,
        scratch: &mut EntryScratch,
    ) {
        if q.is_entry {
            self.eval_rule_entry(i, m, q.git_floor, q.parent, q.text, q.kind, best, scratch);
        } else {
            let anc_buf = &mut scratch.anc_buf;
            self.eval_rule(i, m, q.git_floor, q.text, q.leaf, q.kind, best, anc_buf);
        }
    }

    fn eval_general(&self, i: u32, q: &ScanQuery<'_>, best: &mut Best, scratch: &mut EntryScratch) {
        let i = i as usize;
        let m = &self.meta[i];
        if Self::rule_is_out(m, q.git_floor, q.kind, best) {
            return;
        }
        if m.match_kind == MatchKind::LeafAffix
            && (q.text.len() - q.leaf < m.p_len as usize + m.s_len as usize
                || q.last != m.key_off as u8)
        {
            return;
        }
        self.eval_query(i, m, q, best, scratch);
    }

    /// Evaluates the general rules. Those with a hint byte or mask are found with vector scans. No
    /// two rules have the same score, so the order does not matter.
    fn scan_general(&self, q: &ScanQuery<'_>, best: &mut Best, scratch: &mut EntryScratch) {
        const FIRST_OF_ROOT: u8 = FLAG_HAS_FIRST_HINT | FLAG_EMPTY_BASE;
        for &i in self.gen_rest.iter().rev() {
            let m = &self.meta[i as usize];
            if q.has_parent && m.flags & FIRST_OF_ROOT == FIRST_OF_ROOT {
                let first = if q.parent.is_empty() {
                    q.first
                } else {
                    q.parent_first
                };
                if first != m.hint {
                    continue;
                }
            }
            self.eval_general(i, q, best, scratch);
        }
        let mut hints = |bucket: &HintBucket, needle, best: &mut Best| {
            for_each_equal(&bucket.hints, needle, |k| {
                self.eval_general(bucket.idxs[k], q, best, scratch);
            });
        };
        let name = &q.text[q.leaf..];
        let path_hints = q.has_parent && !q.parent.is_empty();
        if path_hints {
            hints(&self.gen_pf, q.parent_first, best);
        }
        if !name.is_empty() {
            hints(&self.gen_lb, q.last, best);
            hints(&self.gen_fb, q.first, best);
        }
        let mut masks = |bucket: &MaskBucket, bytes: &[u8], best: &mut Best| {
            if !bucket.idxs.is_empty() {
                for_each_subset(&bucket.masks, byte_mask32(bytes), |k| {
                    self.eval_general(bucket.idxs[k], q, best, scratch);
                });
            }
        };
        if path_hints {
            masks(&self.gen_pc, q.parent, best);
        }
        if !name.is_empty() {
            masks(&self.gen_nc, name, best);
        }
        // A path that starts with a slash, or a name with one inside, has no parent to take the
        // hints from.
        if !q.has_parent && (q.leaf == 1 || (q.is_entry && has_byte(name, b'/'))) {
            for &i in self.gen_pf.idxs.iter().chain(&self.gen_pc.idxs) {
                self.eval_general(i, q, best, scratch);
            }
        }
    }

    fn eval_raw_rules(&self, q: &ScanQuery<'_>, best: &mut Best, scratch: &mut EntryScratch) {
        let mode = self.case_mode;
        let name = &q.text[q.leaf..];
        for rule in self.raw_rules.iter().rev() {
            if rule.score <= best.score
                || (rule.score & SCORE_SEQ_MASK <= q.git_floor && rule.is_git)
                || (rule.dir_only && q.kind != EntryKind::Dir)
            {
                continue;
            }
            let pat = rule.pattern.as_slice();
            let base = self.bases[rule.base as usize].as_slice();
            let hit = if rule.anchored {
                if q.is_entry && !q.parent.is_empty() {
                    scratch.fill(q.parent, q.text);
                }
                let EntryScratch { buf, anc_buf, .. } = &mut *scratch;
                let full = if q.is_entry && !q.parent.is_empty() {
                    buf.as_slice()
                } else {
                    q.text
                };
                if rule.is_anc {
                    match_ancestor_anchored_into(pat, base, full, mode, anc_buf)
                } else {
                    base_sub(base, full, mode)
                        .is_some_and(|sub| glob_at_plain(pat, 0, full, sub, mode))
                }
            } else {
                let covered = rule.is_anc
                    || if q.is_entry {
                        base_sub_parent(base, q.parent, mode).is_some()
                    } else {
                        base_sub(base, q.text, mode).is_some()
                    };
                covered && leaf_seg_fast(pat, 0, pat.len(), name, 0, name.len(), mode)
            };
            if hit {
                best.score = rule.score;
                best.ignored = !rule.negated;
            }
        }
    }

    #[inline]
    fn verdict_for(&self, q: &ScanQuery<'_>, scratch: &mut EntryScratch) -> Best {
        let mut best = Best::default();
        let name = &q.text[q.leaf..];
        let is_dir = q.kind == EntryKind::Dir;
        let filters = &self.filters;
        if (is_dir || self.exact_files > 0) && filters.exact_b0 != 0 && !name.is_empty() {
            let (b0, b1) = bloom_bits_pair(q.first, q.last, name.len());
            if filters.exact_b0 & b0 != 0
                && filters.exact_b1 & b1 != 0
                && let Some(head) = lookup_bucket(&self.exact, name, self.case_mode)
            {
                self.scan_chain(head, q, &mut best, scratch);
            }
        }
        if best.score < filters.max_ext_score
            && (is_dir || self.ext_files > 0)
            && let Some(dot) = name.iter().rposition(|&b| b == b'.')
            && dot + 1 < name.len()
        {
            let ext = &name[dot + 1..];
            let (b0, b1) = bloom_bits_pair(self.case_mode.fold(ext[0]), q.last, ext.len());
            if filters.ext_b0 & b0 != 0
                && filters.ext_b1 & b1 != 0
                && let Some(head) = lookup_bucket(&self.ext, ext, self.case_mode)
            {
                self.scan_chain(head, q, &mut best, scratch);
            }
        }
        if best.score < filters.max_gen_score && (is_dir || self.general_files > 0) {
            self.scan_general(q, &mut best, scratch);
        }
        if !self.raw_rules.is_empty() {
            self.eval_raw_rules(q, &mut best, scratch);
        }
        best
    }

    /// What the rules say about the relative path `rel`: `Some(true)` when it is ignored,
    /// `Some(false)` when a `!` rule includes it again, and `None` without a match.
    pub fn verdict(&self, rel: impl AsRef<[u8]>, kind: EntryKind) -> Option<bool> {
        let rel = rel.as_ref();
        if !self.has_any_rules() {
            return None;
        }
        let leaf = crate::glob::class::leaf_start_bytes(rel, 0);
        let fold = |b: Option<&u8>| self.case_mode.fold(b.copied().unwrap_or(0));
        let name = &rel[leaf..];
        let parent = &rel[..leaf.saturating_sub(1)];
        let query = ScanQuery {
            git_floor: self.git_floor,
            text: rel,
            leaf,
            parent,
            kind,
            is_entry: false,
            has_parent: leaf != 1,
            first: fold(name.first()),
            last: fold(name.last()),
            parent_first: fold(parent.first()),
        };
        let best = self.verdict_for(&query, &mut EntryScratch::new());
        (best.score > 0).then_some(best.ignored)
    }

    /// Whether the relative path `rel` is ignored.
    pub fn ignored(&self, rel: impl AsRef<[u8]>, kind: EntryKind) -> bool {
        self.verdict(rel, kind) == Some(true)
    }

    /// The verdict for the split path `parent_rel` and `name`, with the rank of the tier that
    /// decided, so that a caller can weigh the shared root rules against those of a directory.
    /// `skip_git` masks every rule of the git tiers.
    #[inline]
    pub(crate) fn verdict_ranked_entry(
        &self,
        parent_rel: &[u8],
        name: &[u8],
        kind: EntryKind,
        skip_git: bool,
        scratch: &mut EntryScratch,
    ) -> Option<(u8, bool)> {
        if !self.has_any_rules() {
            return None;
        }
        let fold = |b: Option<&u8>| self.case_mode.fold(b.copied().unwrap_or(0));
        let query = ScanQuery {
            git_floor: if skip_git { u64::MAX } else { self.git_floor },
            text: name,
            leaf: 0,
            parent: parent_rel,
            kind,
            is_entry: true,
            has_parent: !parent_rel.is_empty(),
            first: fold(name.first()),
            last: fold(name.last()),
            parent_first: fold(parent_rel.first()),
        };
        let best = self.verdict_for(&query, scratch);
        (best.score > 0).then_some((score_tier(best.score), best.ignored))
    }

    /// The verdict for the split path `parent_rel` and `name`.
    #[inline]
    pub(crate) fn verdict_entry(
        &self,
        parent_rel: &[u8],
        name: &[u8],
        kind: EntryKind,
        scratch: &mut EntryScratch,
    ) -> Option<bool> {
        self.verdict_ranked_entry(parent_rel, name, kind, false, scratch)
            .map(|(_, ignored)| ignored)
    }
}
