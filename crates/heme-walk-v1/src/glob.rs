//! The glob shared by ignore rules, `--glob` filters and `-E` excludes: `*` is any run inside one
//! path segment, `**` any number of whole segments, `?` one byte but not a slash, `[abc]`,
//! `[a-z]`, `[!abc]` and `[^abc]` classes with the POSIX `[[:alpha:]]` names, `\` escapes, and
//! bounded `{a,b,c}` expansion. [`glob_at_bytes_with`] also offers flat matching, where the
//! wildcards may match `/`. Matching only moves forward: a single star is remembered and retried
//! one byte further, so `a*a*a*a*b` costs the pattern times the text.

pub(crate) mod class;
#[path = "glob/match.rs"]
pub(crate) mod matching;

use crate::ignore::eval::has_seg_seq;
use crate::ignore::index::is_path_lit_range;
use crate::walk::{CaseMode, EntryKind};
use class::leaf_start_bytes;
use matching::{
    bytes_eq_ci, expand_braces, glob_at_flat, glob_at_impl, glob_at_impl_cached, glob_at_plain,
    glob_match_braces, has_byte, leaf_seg_fast, strip_globstar_prefix,
};

/// The most variants a brace pattern expands to, so that nested or repeated groups cannot use up
/// the CPU or the memory.
pub(crate) const MAX_BRACE_VARIANTS: usize = 256;

/// The most bytes one brace expansion holds. A long literal times `MAX_BRACE_VARIANTS` could
/// otherwise reach a gigabyte. A group that would pass it stays literal.
pub(crate) const MAX_BRACE_BYTES: usize = 65_536;

/// The most passes of brace expansion, for deeply nested groups such as `{{{{a}}}}`.
pub(crate) const MAX_BRACE_PASSES: usize = 32;

/// The result of testing a `[...]` class against one byte.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClassStep {
    /// No `]` closes it: the `[` is an ordinary byte.
    Literal,
    /// It matched; the pattern goes on at `next`.
    Matched { next: usize },
    /// It did not match, or it holds an inverted range such as `[z-a]`.
    NoMatch,
}

/// One glob. It matches the leaf name, or the whole relative path when it is anchored by a
/// leading or inner `/`. A trailing `/` restricts it to directories and a leading `!` negates it.
#[derive(Clone, Default)]
pub struct Glob {
    pub pattern: Vec<u8>,
    pub negated: bool,
    pub dir_only: bool,
    pub anchored: bool,
    pub case_insensitive: bool,
    /// The `pattern` that `brace_variants` belong to. They are used only while it is unchanged,
    /// and neither field is part of what the glob means.
    pub brace_pattern: Vec<u8>,
    pub brace_variants: Vec<Vec<u8>>,
}

impl PartialEq for Glob {
    fn eq(&self, other: &Self) -> bool {
        self.pattern == other.pattern
            && self.negated == other.negated
            && self.dir_only == other.dir_only
            && self.anchored == other.anchored
            && self.case_insensitive == other.case_insensitive
    }
}

impl Eq for Glob {}

impl std::fmt::Debug for Glob {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Glob")
            .field("pattern", &String::from_utf8_lossy(&self.pattern))
            .field("negated", &self.negated)
            .field("dir_only", &self.dir_only)
            .field("anchored", &self.anchored)
            .field("case_insensitive", &self.case_insensitive)
            .finish()
    }
}

impl Glob {
    pub fn parse(text: impl AsRef<[u8]>) -> Glob {
        Self::parse_with_case(text.as_ref(), false)
    }

    /// Parses a glob that ignores ASCII case (`--iglob`).
    pub fn parse_case_insensitive(text: impl AsRef<[u8]>) -> Glob {
        Self::parse_with_case(text.as_ref(), true)
    }

    fn parse_with_case(mut text: &[u8], case_insensitive: bool) -> Glob {
        let negated = text.first() == Some(&b'!');
        if negated {
            text = &text[1..];
        }
        let dir_only = text.last() == Some(&b'/');
        if dir_only {
            text = &text[..text.len() - 1];
        }
        let lead = text.first() == Some(&b'/');
        let has_brace = has_byte(text, b'{');
        if lead && !has_brace {
            text = &text[1..];
        }
        Glob {
            pattern: text.to_vec(),
            negated,
            dir_only,
            anchored: lead || has_byte(text, b'/'),
            case_insensitive,
            brace_pattern: if has_brace { text.to_vec() } else { Vec::new() },
            brace_variants: if has_brace {
                expand_braces(text)
            } else {
                Vec::new()
            },
        }
    }

    pub fn matches(&self, rel: impl AsRef<[u8]>, kind: EntryKind) -> bool {
        let rel = rel.as_ref();
        self.matches_with_leaf(rel, leaf_start_bytes(rel, 0), kind)
    }

    #[inline]
    fn case_mode(&self) -> CaseMode {
        if self.case_insensitive {
            CaseMode::Insensitive
        } else {
            CaseMode::Sensitive
        }
    }

    /// Matches `rel`, whose leaf starts at `leaf`.
    fn matches_with_leaf(&self, rel: &[u8], leaf: usize, kind: EntryKind) -> bool {
        let pat = self.pattern.as_slice();
        if pat.is_empty() || (self.dir_only && kind != EntryKind::Dir) {
            return false;
        }
        let case_mode = self.case_mode();
        if self.anchored {
            if has_byte(pat, b'{') {
                return glob_match_braces(self, rel, leaf, kind, case_mode);
            }
            glob_at_impl(pat, 0, rel, 0, case_mode, false)
        } else {
            glob_at_impl_cached(
                pat,
                0,
                rel,
                leaf,
                case_mode,
                true,
                &self.brace_pattern,
                &self.brace_variants,
            )
        }
    }

    /// Matches the split path `parent_rel` and `name`. The two are joined in `scratch`, at most
    /// once per entry, only when an anchored pattern of several segments needs it.
    #[inline]
    fn matches_entry(
        &self,
        parent_rel: &[u8],
        name: &[u8],
        kind: EntryKind,
        scratch: &mut EntryScratch,
    ) -> bool {
        let pat = self.pattern.as_slice();
        if pat.is_empty() || (self.dir_only && kind != EntryKind::Dir) {
            return false;
        }
        let case_mode = self.case_mode();
        if self.anchored && has_byte(pat, b'{') {
            if parent_rel.is_empty() {
                return glob_match_braces(self, name, 0, kind, case_mode);
            }
            let full = scratch.joined(parent_rel, name);
            return glob_match_braces(self, full, parent_rel.len() + 1, kind, case_mode);
        }
        if !self.anchored || parent_rel.is_empty() {
            return glob_at_impl_cached(
                pat,
                0,
                name,
                0,
                case_mode,
                true,
                &self.brace_pattern,
                &self.brace_variants,
            );
        }
        let pn = pat.len();
        let gs = strip_globstar_prefix(pat);
        if gs > 0 && !has_byte(&pat[gs..], b'/') {
            return leaf_seg_fast(pat, gs, pn, name, 0, name.len(), case_mode);
        }
        if pn >= 4 && pat.ends_with(b"/**") {
            let lit = pn - 3;
            if gs > 0
                && pn >= gs + 4
                && pat[gs] != b'/'
                && pat[lit - 1] != b'/'
                && is_path_lit_range(pat, gs, lit)
            {
                let (seq, last) = (&pat[gs..lit], pat[lit - 1]);
                return has_seg_seq(parent_rel, 0, parent_rel.len(), seq, last, case_mode);
            }
            if gs == 0 && is_path_lit_range(pat, 0, lit) {
                return (lit == parent_rel.len()
                    || (lit < parent_rel.len() && parent_rel[lit] == b'/'))
                    && path_bytes_eq(&pat[..lit], &parent_rel[..lit], case_mode);
            }
        }
        glob_at_plain(pat, 0, scratch.joined(parent_rel, name), 0, case_mode)
    }

    /// Whether the first or last byte already rules the entry out.
    #[inline]
    fn quick_reject(&self, parent_rel: &[u8], name: &[u8], is_dir: bool) -> bool {
        if self.dir_only && !is_dir {
            return true;
        }
        let pat = self.pattern.as_slice();
        let (Some(&first), Some(&last)) = (pat.first(), pat.last()) else {
            return true;
        };
        if self.case_insensitive {
            return false;
        }
        if !matches!(last, b'*' | b'?' | b']' | b'\\' | b'/' | b'}') && name.last() != Some(&last) {
            return true;
        }
        if matches!(first, b'*' | b'?' | b'[' | b'\\' | b'/' | b'{') {
            return false;
        }
        if self.anchored && !parent_rel.is_empty() {
            return parent_rel[0] != first
                && !(name.first() == Some(&first) && has_byte(&pat[1..], b'{'));
        }
        name.first() != Some(&first)
    }
}

/// Whether two slices of one length are the same path.
#[inline]
pub(crate) fn path_bytes_eq(a: &[u8], b: &[u8], case_mode: CaseMode) -> bool {
    if case_mode.is_fold() {
        bytes_eq_ci(a, b)
    } else {
        a == b
    }
}

/// Whether `globs` exclude `rel`: the last match decides, and `!G` includes again what an earlier
/// glob excluded.
pub fn excluded(globs: &[Glob], rel: impl AsRef<[u8]>, kind: EntryKind) -> bool {
    if globs.is_empty() {
        return false;
    }
    let rel = rel.as_ref();
    let leaf = leaf_start_bytes(rel, 0);
    globs
        .iter()
        .rev()
        .find(|glob| glob.matches_with_leaf(rel, leaf, kind))
        .is_some_and(|glob| !glob.negated)
}

/// Reusable buffers that join a parent and a name at most once per entry, for the exclude, ignore
/// and include checks, and a base and a path for the anchored rules of ancestors.
#[derive(Default)]
pub struct EntryScratch {
    pub(crate) buf: Vec<u8>,
    pub(crate) ready: bool,
    pub(crate) anc_buf: Vec<u8>,
}

impl EntryScratch {
    pub fn new() -> EntryScratch {
        EntryScratch::default()
    }

    /// Must be called before the next entry.
    #[inline]
    pub fn reset(&mut self) {
        self.ready = false;
    }

    #[inline]
    fn joined(&mut self, parent_rel: &[u8], name: &[u8]) -> &[u8] {
        self.fill(parent_rel, name);
        &self.buf
    }

    #[inline]
    pub(crate) fn fill(&mut self, parent_rel: &[u8], name: &[u8]) {
        if !self.ready {
            fill_joined_rel(&mut self.buf, parent_rel, name);
            self.ready = true;
        }
    }
}

/// Whether `globs` exclude the split path `parent_rel` and `leaf`.
pub fn excluded_bytes(
    globs: &[Glob],
    parent_rel: &[u8],
    leaf: &[u8],
    kind: EntryKind,
    scratch: &mut Vec<u8>,
) -> bool {
    let mut entry = EntryScratch {
        buf: std::mem::take(scratch),
        ..EntryScratch::default()
    };
    let hit = exclude_verdict_entry(globs, parent_rel, leaf, kind, &mut entry);
    *scratch = entry.buf;
    hit == Some(true)
}

/// What `globs` say about the split path `parent_rel` and `name`: `Some(true)` excludes it (`G`),
/// `Some(false)` includes it again (`!G`), and `None` is no match.
pub fn exclude_verdict_entry(
    globs: &[Glob],
    parent_rel: &[u8],
    name: &[u8],
    kind: EntryKind,
    scratch: &mut EntryScratch,
) -> Option<bool> {
    let is_dir = kind == EntryKind::Dir;
    for glob in globs.iter().rev() {
        if !glob.quick_reject(parent_rel, name, is_dir)
            && glob.matches_entry(parent_rel, name, kind, scratch)
        {
            return Some(!glob.negated);
        }
    }
    None
}

/// Whether `globs` hold a rule that includes.
pub fn has_positive_glob(globs: &[Glob]) -> bool {
    globs
        .iter()
        .any(|glob| !glob.pattern.is_empty() && !glob.negated)
}

/// As [`allowed`], for the split path `parent_rel` and `name`.
pub fn allowed_entry(
    globs: &[Glob],
    parent_rel: &[u8],
    name: &[u8],
    kind: EntryKind,
    scratch: &mut EntryScratch,
) -> bool {
    let is_dir = kind == EntryKind::Dir;
    let mut has_positive = false;
    for glob in globs.iter().rev() {
        if glob.pattern.is_empty() {
            continue;
        }
        has_positive |= !glob.negated;
        if !glob.quick_reject(parent_rel, name, is_dir)
            && glob.matches_entry(parent_rel, name, kind, scratch)
        {
            return !glob.negated;
        }
    }
    !has_positive
}

/// Makes room for a path of `len` bytes in an empty buffer, and for most others at once.
#[inline]
pub(crate) fn reserve_path(buf: &mut Vec<u8>, len: usize) {
    if buf.capacity() < len {
        buf.reserve(len.max(256));
    }
}

/// Writes `parent_rel/name` to `scratch`.
fn fill_joined_rel(scratch: &mut Vec<u8>, parent_rel: &[u8], name: &[u8]) {
    scratch.clear();
    reserve_path(scratch, parent_rel.len() + 1 + name.len());
    scratch.extend_from_slice(parent_rel);
    scratch.push(b'/');
    scratch.extend_from_slice(name);
}

/// Whether `globs` allow `rel`: the last match decides, `G` allows and `!G` rejects. Without a
/// match, `rel` is allowed only when no rule includes.
pub fn allowed(globs: &[Glob], rel: impl AsRef<[u8]>, kind: EntryKind) -> bool {
    let rel = rel.as_ref();
    let leaf = leaf_start_bytes(rel, 0);
    let mut has_positive = false;
    for glob in globs.iter().rev() {
        if glob.pattern.is_empty() {
            continue;
        }
        has_positive |= !glob.negated;
        if glob.matches_with_leaf(rel, leaf, kind) {
            return !glob.negated;
        }
    }
    !has_positive
}

/// Whether `text[ti..]` matches `pat[pi..]`.
pub fn glob_at(
    pat: impl AsRef<[u8]>,
    pi: usize,
    text: impl AsRef<[u8]>,
    ti: usize,
    case_mode: CaseMode,
) -> bool {
    let (pat, text) = (pat.as_ref(), text.as_ref());
    pi <= pat.len() && ti <= text.len() && glob_at_impl(pat, pi, text, ti, case_mode, false)
}

/// The options of [`glob_at_bytes_with`]. The defaults are those of [`glob_at_bytes`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GlobOptions {
    /// Folds ASCII case in literals, ranges and POSIX classes.
    pub case_insensitive: bool,
    /// Lets `*`, `?` and `[...]` match `/`, as `fnmatch` does without `FNM_PATHNAME`. `/` is then
    /// an ordinary byte and `**` the same as `*`, so `a/**/b` does not match `a/b`.
    pub cross_separator: bool,
}

/// Whether the bytes `text` match all of `pat`. The wildcards stay inside one path segment and
/// only `**` spans several.
pub fn glob_at_bytes(pat: impl AsRef<[u8]>, text: &[u8], case_mode: CaseMode) -> bool {
    glob_at_impl(pat.as_ref(), 0, text, 0, case_mode, false)
}

/// As [`glob_at_bytes`], with `options`. Nothing is allocated unless braces need a general
/// expansion; a literal `*.{ext,...}` does not.
pub fn glob_at_bytes_with(pat: impl AsRef<[u8]>, text: &[u8], options: GlobOptions) -> bool {
    let case_mode = if options.case_insensitive {
        CaseMode::Insensitive
    } else {
        CaseMode::Sensitive
    };
    if options.cross_separator {
        return glob_at_flat(pat.as_ref(), 0, text, 0, case_mode);
    }
    glob_at_impl(pat.as_ref(), 0, text, 0, case_mode, false)
}
