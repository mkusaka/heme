//! Reading ignore files into rules: UTF-8 decoding, brace expansion, and insertion.

use super::eval::bloom_bits;
use super::index::{bucket_push_fold, classify_rule};
use super::{
    BaseKind, Bucket, FLAG_DIR_ONLY, FLAG_EFF_ANCHORED, FLAG_EMPTY_BASE, FLAG_HAS_FIRST_HINT,
    FLAG_IS_ANCESTOR, FLAG_IS_GIT_TIER, FLAG_NEGATED, FilterSnap, Ignore, MatchKind, RawRule, Rule,
    RuleMeta, Tier,
};
use crate::glob::class::trailing_bs_odd;
use crate::glob::matching::{expand_braces, has_byte};
use crate::glob::{MAX_BRACE_BYTES, MAX_BRACE_VARIANTS};
use crate::walk::MAX_IGNORE_FILE_BYTES;

/// The most variants that brace expansion adds for one ignore file.
pub(crate) const MAX_BRACE_FILE_VARIANTS: usize = 65_536;

/// What brace expansion may still add for one ignore file. A line that would pass it stays one
/// literal rule, as a group past `MAX_BRACE_VARIANTS` or `MAX_BRACE_BYTES` does. So a file of
/// `MAX_IGNORE_FILE_BYTES` adds at most `MAX_BRACE_FILE_VARIANTS` rules and its own size again.
struct BraceBudget {
    variants: usize,
    bytes: usize,
}

impl BraceBudget {
    fn file() -> BraceBudget {
        BraceBudget {
            variants: MAX_BRACE_FILE_VARIANTS,
            bytes: MAX_IGNORE_FILE_BYTES,
        }
    }

    /// Takes the amounts, or takes nothing and returns `false` when they do not fit.
    fn take(&mut self, variants: usize, bytes: usize) -> bool {
        if variants > self.variants || bytes > self.bytes {
            return false;
        }
        self.variants -= variants;
        self.bytes -= bytes;
        true
    }
}

/// Where the rules of one file belong.
#[derive(Clone, Copy)]
struct Source {
    base: u32,
    is_anc: bool,
    rank: u8,
}

/// The parts of a line besides its pattern.
#[derive(Clone, Copy)]
struct LineFlags {
    negated: bool,
    dir_only: bool,
    lead: bool,
}

/// Splits a line into its pattern and flags, or returns `None` for one without a rule: an empty
/// line, a comment, a lone `!` or `/`, or a pattern that ends with a dangling `\`.
fn split_line(line: &[u8]) -> Option<(&[u8], LineFlags)> {
    let mut pat = trim_ignore_end(line);
    if pat.first().is_none_or(|&b| b == b'#') {
        return None;
    }
    let negated = pat[0] == b'!';
    if negated {
        pat = &pat[1..];
    }
    let dir_only = pat.last() == Some(&b'/');
    if dir_only {
        pat = &pat[..pat.len() - 1];
    }
    let lead = pat.first() == Some(&b'/');
    if lead {
        pat = &pat[1..];
    }
    if pat.is_empty() || trailing_bs_odd(pat, 0, pat.len()) {
        return None;
    }
    let flags = LineFlags {
        negated,
        dir_only,
        lead,
    };
    Some((pat, flags))
}

/// Strips one trailing `\r` and every unescaped trailing space, as gitignore(5) says. A tab
/// stays.
pub(crate) fn trim_ignore_end(line: &[u8]) -> &[u8] {
    let mut line = line.strip_suffix(b"\r").unwrap_or(line);
    while let Some(rest) = line.strip_suffix(b" ") {
        if trailing_bs_odd(rest, 0, rest.len()) {
            break;
        }
        line = rest;
    }
    line
}

impl Ignore {
    fn push_base(&mut self, base: &[u8]) -> u32 {
        let id = self.bases.len() as u32;
        self.snaps.push(FilterSnap {
            at_rule: self.rules.len(),
            filters: self.filters,
        });
        self.bases.push(base.to_vec());
        id
    }

    /// Adds the rules of `text` as those of a `.gitignore` in `base`, which is empty for the root.
    pub fn add(&mut self, base: impl AsRef<[u8]>, text: impl AsRef<[u8]>) {
        self.add_tiered(base, BaseKind::UnderRoot, text, Tier::Gitignore);
    }

    /// Adds the rules of an ignore file in `base`. A leading byte order mark is skipped. Braces
    /// are expanded here, up to `MAX_BRACE_VARIANTS` per line and one `BraceBudget` per file. A
    /// line that is not UTF-8 becomes a rule on its raw bytes.
    pub fn add_tiered(
        &mut self,
        base: impl AsRef<[u8]>,
        kind: BaseKind,
        data: impl AsRef<[u8]>,
        tier: Tier,
    ) {
        let data = data.as_ref();
        let source = Source {
            base: self.push_base(base.as_ref()),
            is_anc: kind == BaseKind::Ancestor,
            rank: tier.rank(),
        };
        let mut budget = BraceBudget::file();
        let whole_utf8 = std::str::from_utf8(data).is_ok();
        let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data);
        let mut lo = 0;
        while lo < data.len() {
            let hi = memchr::memchr(b'\n', &data[lo..]).map_or(data.len(), |at| lo + at);
            let line = &data[lo..hi];
            if whole_utf8 || std::str::from_utf8(line).is_ok() {
                self.add_line(source, line, &mut budget);
            } else {
                self.add_raw_line(source, line);
            }
            lo = hi + 1;
        }
    }

    /// The score of the next rule.
    fn next_score(&self, rank: u8) -> u64 {
        u64::from(rank) << 56 | (self.total_rules() as u64 + 1)
    }

    fn add_raw_line(&mut self, source: Source, line: &[u8]) {
        let Some((pat, flags)) = split_line(line) else {
            return;
        };
        let rank = source.rank;
        self.filters.max_tier = self.filters.max_tier.max(rank);
        self.raw_rules.push(RawRule {
            base: source.base,
            pattern: pat.to_vec(),
            negated: flags.negated,
            dir_only: flags.dir_only,
            anchored: flags.lead || has_byte(pat, b'/'),
            score: self.next_score(rank),
            is_anc: source.is_anc,
            is_git: is_git_tier(rank),
        });
    }

    /// Adds one variant of a brace pattern. A trailing `/` of the variant restricts it to
    /// directories and a leading one anchors it, unless the line as a whole already did so.
    fn push_brace_variant(&mut self, source: Source, raw: &[u8], mut flags: LineFlags) {
        let mut pat = raw;
        if !flags.dir_only
            && let Some(rest) = pat.strip_suffix(b"/")
        {
            flags.dir_only = true;
            pat = rest;
        }
        if !flags.lead
            && let Some(rest) = pat.strip_prefix(b"/")
        {
            flags.lead = true;
            pat = rest;
        }
        if pat.is_empty() || trailing_bs_odd(pat, 0, pat.len()) {
            return;
        }
        let anchored = flags.lead || has_byte(pat, b'/');
        self.push_rule(source, pat.to_vec(), flags, anchored);
    }

    /// Expands a single flat group (`*.{c,h}`, `{a,b}`) without the general expansion. Returns
    /// `false` for any other pattern, or when the result would pass `MAX_BRACE_BYTES` or the
    /// budget.
    fn try_push_flat_brace(
        &mut self,
        source: Source,
        pat: &[u8],
        flags: LineFlags,
        budget: &mut BraceBudget,
    ) -> bool {
        let mut open = None;
        let mut close = None;
        for (i, b) in pat.iter().enumerate() {
            match b {
                b'\\' | b'[' => return false,
                b'{' if open.is_some() => return false,
                b'{' => open = Some(i),
                b'}' if open.is_none() || close.is_some() => return false,
                b'}' => close = Some(i),
                _ => {}
            }
        }
        let (Some(open), Some(close)) = (open, close) else {
            return false;
        };
        let (prefix, suffix) = (&pat[..open], &pat[close + 1..]);
        let body = &pat[open + 1..close];
        let alts = || body.split(|&b| b == b',').filter(|alt| !alt.is_empty());
        let count = alts().count();
        if count == 0 || count > MAX_BRACE_VARIANTS {
            return false;
        }
        // Each variant repeats the prefix and suffix; the alternatives and commas appear once.
        let grow = count * (prefix.len() + suffix.len()) + body.len();
        if grow > MAX_BRACE_BYTES || !budget.take(count, grow) {
            return false;
        }
        let mut built = Vec::new();
        for alt in alts() {
            built.clear();
            built.extend_from_slice(prefix);
            built.extend_from_slice(alt);
            built.extend_from_slice(suffix);
            self.push_brace_variant(source, &built, flags);
        }
        true
    }

    fn add_line(&mut self, source: Source, line: &[u8], budget: &mut BraceBudget) {
        let Some((pat, flags)) = split_line(line) else {
            return;
        };
        if !has_byte(pat, b'{') {
            let anchored = flags.lead || has_byte(pat, b'/');
            self.push_rule(source, pat.to_vec(), flags, anchored);
            return;
        }
        if self.try_push_flat_brace(source, pat, flags, budget) {
            return;
        }
        let variants = expand_braces(pat);
        let bytes = variants.iter().map(Vec::len).sum();
        if variants.len() > 1 && !budget.take(variants.len(), bytes) {
            // The line stays one literal rule, like a group past the limits.
            self.push_brace_variant(source, pat, flags);
            return;
        }
        for variant in variants {
            self.push_brace_variant(source, &variant, flags);
        }
    }

    fn push_rule(&mut self, source: Source, pattern: Vec<u8>, line: LineFlags, anchored: bool) {
        let Source { base, is_anc, rank } = source;
        let idx = self.rules.len();
        let number = idx as u32 + 1;
        let plan = classify_rule(&pattern, anchored);
        let score = self.next_score(rank);
        self.filters.max_tier = self.filters.max_tier.max(rank);
        let empty_base = !is_anc && self.bases[base as usize].is_empty();
        let mut flags = 0;
        for (set, flag) in [
            (line.negated, FLAG_NEGATED),
            (line.dir_only, FLAG_DIR_ONLY),
            (plan.eff_anchored, FLAG_EFF_ANCHORED),
            (is_anc, FLAG_IS_ANCESTOR),
            (is_git_tier(rank), FLAG_IS_GIT_TIER),
            (plan.has_first_hint, FLAG_HAS_FIRST_HINT),
            (empty_base, FLAG_EMPTY_BASE),
        ] {
            if set {
                flags |= flag;
            }
        }
        let hint = self.case_mode.fold(plan.hint);
        let general = plan.bucket == Bucket::General;
        let key_off = if general && plan.match_kind == MatchKind::LeafAffix {
            u16::from(self.case_mode.fold(plan.key_off as u8))
        } else {
            plan.key_off
        };
        let meta = RuleMeta {
            score,
            base,
            flags,
            match_kind: plan.match_kind,
            hint,
            bucket: plan.bucket,
            key_off,
            key_len: plan.key_len,
            p_off: plan.p_off,
            p_len: plan.p_len,
            s_off: plan.s_off,
            s_len: plan.s_len,
        };
        let file_rule = usize::from(!line.dir_only);
        let filters = &mut self.filters;
        let prev = match plan.bucket {
            Bucket::Exact => {
                let key = meta.key(&pattern);
                self.exact_files += file_rule;
                let (b0, b1) = bloom_bits(key, self.case_mode);
                filters.exact_b0 |= b0;
                filters.exact_b1 |= b1;
                bucket_push_fold(&mut self.exact, key, self.case_mode, number)
            }
            Bucket::Ext => {
                let key = meta.key(&pattern);
                self.ext_files += file_rule;
                let (b0, b1) = bloom_bits(key, self.case_mode);
                filters.ext_b0 |= b0;
                filters.ext_b1 |= b1;
                filters.max_ext_score = filters.max_ext_score.max(score);
                bucket_push_fold(&mut self.ext, key, self.case_mode, number)
            }
            Bucket::General => {
                self.general_files += file_rule;
                filters.max_gen_score = filters.max_gen_score.max(score);
                let idx = idx as u32;
                let mask = u32::from(key_off) | u32::from(plan.key_len) << 16;
                match plan.match_kind {
                    MatchKind::LeafPrefix | MatchKind::LeafAffix => self.gen_fb.push(hint, idx),
                    MatchKind::LeafSuffix => self.gen_lb.push(hint, idx),
                    MatchKind::PathPrefix if empty_base => self.gen_pf.push(hint, idx),
                    MatchKind::LeafContains => self.gen_nc.push(mask, idx),
                    MatchKind::PathContains if !is_anc => self.gen_pc.push(mask, idx),
                    _ => self.gen_rest.push(idx),
                }
                0
            }
        };
        self.rules.push(Rule {
            pattern,
            #[cfg(test)]
            line: super::TestLine {
                base: base as usize,
                is_ancestor: is_anc,
                negated: line.negated,
                dir_only: line.dir_only,
                anchored,
                tier: rank,
            },
        });
        self.prev_rule.push(prev);
        self.meta.push(meta);
    }
}

fn is_git_tier(rank: u8) -> bool {
    rank == Tier::Exclude.rank() || rank == Tier::Gitignore.rank()
}
