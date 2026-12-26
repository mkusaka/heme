//! The ignore rules a walk carries. Each line of a global gitignore, `.git/info/exclude`,
//! `.gitignore`, `.ignore`, `.rgignore` or `.fdignore` is one rule. The source gives its
//! precedence tier, as in ripgrep, and the last match within the highest matching tier decides.
//!
//! A rule with a literal last segment is indexed in `exact`, one whose last segment ends with a
//! literal `.ext` in `ext`, and every other one stays general. Two 64-bit Bloom masks per map skip
//! the lookup for most names. `RuleMeta` holds each rule's precomputed score, flags and matcher
//! opcode, so a query rarely reads the pattern itself, and `mark` and `rewind` cut the stack back
//! when a directory's walk ends.

pub(crate) mod eval;
pub(crate) mod index;
pub(crate) mod parse;

use crate::walk::CaseMode;
use eval::bloom_bits;
use index::{RuleMap, bucket_pop_fold};

/// The longest pattern whose offsets fit the `u16` fields of the fast matchers.
const MAX_FAST_PAT: usize = 65_535;

/// The bits of a score that hold the rule's 1-based number.
pub(crate) const SCORE_SEQ_MASK: u64 = 0x00ff_ffff_ffff_ffff;

/// The rank of the tier in a score.
#[inline]
fn score_tier(score: u64) -> u8 {
    (score >> 56) as u8
}

/// The bits of `RuleMeta::flags`.
const FLAG_NEGATED: u8 = 1;
const FLAG_DIR_ONLY: u8 = 2;
const FLAG_EFF_ANCHORED: u8 = 4;
const FLAG_IS_ANCESTOR: u8 = 8;
const FLAG_IS_GIT_TIER: u8 = 16;
const FLAG_HAS_FIRST_HINT: u8 = 32;
const FLAG_EMPTY_BASE: u8 = 64;

/// The specialized matcher of a rule. Up to `LeafGlob` they only look at the leaf name.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum MatchKind {
    Always,
    LeafSuffix,
    LeafPrefix,
    LeafAffix,
    LeafContains,
    LeafGlob,
    PathLit,
    PathPrefix,
    Glob,
    PathContains,
}

/// The precedence of an ignore source. A higher tier wins over a lower one, even over one from a
/// deeper directory, as in ripgrep 15.2.0. fd's `.fdignore` is above every shared source.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Tier {
    Global,
    Exclude,
    Gitignore,
    Ignore,
    Rgignore,
    FdIgnore,
}

impl Tier {
    pub(crate) fn rank(self) -> u8 {
        self as u8
    }
}

/// Whether the directory of a rule lies inside the walked root or above it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BaseKind {
    UnderRoot,
    Ancestor,
}

/// Where a rule is indexed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Bucket {
    General,
    /// By its literal last segment.
    Exact,
    /// By the literal `.ext` its last segment ends with.
    Ext,
}

/// The pattern of a rule. Everything a query needs besides it is in `RuleMeta`.
#[derive(Clone)]
pub(crate) struct Rule {
    pub(crate) pattern: Vec<u8>,
    /// The line itself, for the reference matcher of the tests.
    #[cfg(test)]
    pub(crate) line: TestLine,
}

#[cfg(test)]
#[derive(Clone, Copy)]
pub(crate) struct TestLine {
    pub(crate) base: usize,
    pub(crate) is_ancestor: bool,
    pub(crate) negated: bool,
    pub(crate) dir_only: bool,
    pub(crate) anchored: bool,
    pub(crate) tier: u8,
}

#[derive(Clone, Copy)]
pub(crate) struct RuleMeta {
    pub(crate) score: u64,
    base: u32,
    flags: u8,
    pub(crate) match_kind: MatchKind,
    hint: u8,
    bucket: Bucket,
    key_off: u16,
    key_len: u16,
    p_off: u16,
    p_len: u16,
    s_off: u16,
    s_len: u16,
}

/// The Bloom masks and highest scores before a base was added, so that `rewind` need not compute
/// them again.
#[derive(Clone, Copy, Default)]
pub(crate) struct Filters {
    exact_b0: u64,
    exact_b1: u64,
    ext_b0: u64,
    ext_b1: u64,
    max_ext_score: u64,
    max_gen_score: u64,
    max_tier: u8,
}

#[derive(Clone, Copy)]
struct FilterSnap {
    at_rule: usize,
    filters: Filters,
}

/// General rules with one byte that rules most names out, scanned with vector instructions.
#[derive(Clone, Default)]
pub(crate) struct HintBucket {
    hints: Vec<u8>,
    pub(crate) idxs: Vec<u32>,
}

impl HintBucket {
    fn push(&mut self, hint: u8, idx: u32) {
        self.hints.push(hint);
        self.idxs.push(idx);
    }

    fn rewind(&mut self, at_rule: usize) {
        self.hints
            .truncate(truncate_rule_idxs(&mut self.idxs, at_rule));
    }
}

/// General rules for a literal inside the name, with the set of its bytes as a 32-bit mask.
#[derive(Clone, Default)]
pub(crate) struct MaskBucket {
    masks: Vec<u32>,
    pub(crate) idxs: Vec<u32>,
}

impl MaskBucket {
    fn push(&mut self, mask: u32, idx: u32) {
        self.masks.push(mask);
        self.idxs.push(idx);
    }

    fn rewind(&mut self, at_rule: usize) {
        self.masks
            .truncate(truncate_rule_idxs(&mut self.idxs, at_rule));
    }
}

fn truncate_rule_idxs(idxs: &mut Vec<u32>, at_rule: usize) -> usize {
    let keep = idxs
        .iter()
        .rposition(|&idx| (idx as usize) < at_rule)
        .map_or(0, |last| last + 1);
    idxs.truncate(keep);
    keep
}

/// A rule from a line that is not UTF-8. Only these need the slower byte-by-byte evaluation.
#[derive(Clone)]
pub(crate) struct RawRule {
    base: u32,
    pattern: Vec<u8>,
    negated: bool,
    dir_only: bool,
    anchored: bool,
    score: u64,
    is_anc: bool,
    is_git: bool,
}

/// A stack of ignore files: the directories that brought rules, as raw path bytes, and the rules
/// in the order they were read.
#[derive(Clone, Default)]
pub struct Ignore {
    pub(crate) bases: Vec<Vec<u8>>,
    pub(crate) rules: Vec<Rule>,
    pub(crate) raw_rules: Vec<RawRule>,
    /// Rules of the git tiers up to this number do not apply: they belong to a repository outside
    /// the nested one that is being walked.
    pub(crate) git_floor: u64,
    pub(crate) exact: RuleMap,
    pub(crate) ext: RuleMap,
    /// For each rule, the 1-based number of the previous one with the same key.
    prev_rule: Vec<u32>,
    pub(crate) meta: Vec<RuleMeta>,
    /// With `--ignore-file-case-insensitive` the rules and paths compare with ASCII case folded.
    /// The patterns keep their bytes, so that classes and ranges mean what the file says; only the
    /// keys of `exact` and `ext` and the Bloom masks are folded.
    case_mode: CaseMode,
    pub(crate) exact_files: usize,
    pub(crate) ext_files: usize,
    pub(crate) general_files: usize,
    filters: Filters,
    pub(crate) gen_fb: HintBucket,
    pub(crate) gen_lb: HintBucket,
    pub(crate) gen_pf: HintBucket,
    pub(crate) gen_nc: MaskBucket,
    pub(crate) gen_pc: MaskBucket,
    pub(crate) gen_rest: Vec<u32>,
    snaps: Vec<FilterSnap>,
}

impl Ignore {
    pub fn empty() -> Ignore {
        Ignore::default()
    }

    /// The number of rules, UTF-8 or not.
    #[inline]
    fn total_rules(&self) -> usize {
        self.rules.len() + self.raw_rules.len()
    }

    /// Changes whenever a directory adds rules or enters a repository.
    pub(crate) fn state(&self) -> (usize, usize, u64) {
        (self.rules.len(), self.raw_rules.len(), self.git_floor)
    }

    #[inline]
    pub fn has_any_rules(&self) -> bool {
        self.total_rules() > 0
    }

    /// Sets whether this stack folds ASCII case. The index is built folded, so this has no effect
    /// once there are rules.
    pub fn set_fold(&mut self, case_mode: CaseMode) {
        if !self.has_any_rules() {
            self.case_mode = case_mode;
        }
    }

    #[inline]
    pub fn is_fold(&self) -> bool {
        self.case_mode.is_fold()
    }

    fn rebuild_filters(&mut self) {
        let mut filters = Filters::default();
        for (meta, rule) in self.meta.iter().zip(&self.rules) {
            let key = || bloom_bits(meta.key(&rule.pattern), self.case_mode);
            match meta.bucket {
                Bucket::Exact => {
                    let (b0, b1) = key();
                    filters.exact_b0 |= b0;
                    filters.exact_b1 |= b1;
                }
                Bucket::Ext => {
                    let (b0, b1) = key();
                    filters.ext_b0 |= b0;
                    filters.ext_b1 |= b1;
                    filters.max_ext_score = filters.max_ext_score.max(meta.score);
                }
                Bucket::General => {
                    filters.max_gen_score = filters.max_gen_score.max(meta.score);
                }
            }
        }
        let scores = self.meta.iter().map(|meta| meta.score);
        let raw_scores = self.raw_rules.iter().map(|rule| rule.score);
        filters.max_tier = scores.chain(raw_scores).max().map_or(0, score_tier);
        self.filters = filters;
    }

    /// The rank of the highest tier among the rules.
    #[inline]
    pub(crate) fn max_tier(&self) -> u8 {
        self.filters.max_tier
    }

    /// The size of the stack, for `rewind`.
    #[inline]
    pub fn mark(&self) -> (usize, usize) {
        (self.bases.len(), self.rules.len())
    }

    /// Cuts the stack back to `mark`, when the walk of a directory ends.
    pub fn rewind(&mut self, mark: (usize, usize)) {
        let (at_base, at_rule) = mark;
        if mark == self.mark() {
            return;
        }
        let snap = if mark == (0, 0) {
            Some(Filters::default())
        } else {
            self.snaps
                .get(at_base)
                .filter(|snap| snap.at_rule == at_rule)
                .map(|snap| snap.filters)
        };
        if at_rule == 0 && self.rules.len() > 64 {
            self.exact.clear();
            self.ext.clear();
            self.exact_files = 0;
            self.ext_files = 0;
            self.general_files = 0;
        } else {
            for i in (at_rule..self.rules.len()).rev() {
                let meta = self.meta[i];
                let key = meta.key(&self.rules[i].pattern);
                let prev = self.prev_rule[i];
                let (map, files) = match meta.bucket {
                    Bucket::Exact => (Some(&mut self.exact), &mut self.exact_files),
                    Bucket::Ext => (Some(&mut self.ext), &mut self.ext_files),
                    Bucket::General => (None, &mut self.general_files),
                };
                if let Some(map) = map {
                    bucket_pop_fold(map, key, self.case_mode, prev);
                }
                if meta.flags & FLAG_DIR_ONLY == 0 {
                    *files -= 1;
                }
            }
        }
        self.gen_fb.rewind(at_rule);
        self.gen_lb.rewind(at_rule);
        self.gen_pf.rewind(at_rule);
        self.gen_nc.rewind(at_rule);
        self.gen_pc.rewind(at_rule);
        truncate_rule_idxs(&mut self.gen_rest, at_rule);
        while self
            .raw_rules
            .pop_if(|rule| rule.base as usize >= at_base)
            .is_some()
        {}
        self.bases.truncate(at_base);
        self.snaps.truncate(at_base);
        self.rules.truncate(at_rule);
        self.prev_rule.truncate(at_rule);
        self.meta.truncate(at_rule);
        match snap {
            Some(filters) => self.filters = filters,
            None => self.rebuild_filters(),
        }
        self.git_floor = self.git_floor.min(self.total_rules() as u64);
    }

    /// Masks the git rules read so far, and returns the previous floor for `restore_repo`.
    pub fn enter_repo(&mut self) -> u64 {
        let floor = self.total_rules() as u64;
        std::mem::replace(&mut self.git_floor, floor)
    }

    #[inline]
    pub fn peek_repo(&self) -> u64 {
        self.git_floor
    }

    #[inline]
    pub fn restore_repo(&mut self, prev: u64) {
        self.git_floor = prev.min(self.total_rules() as u64);
    }
}
