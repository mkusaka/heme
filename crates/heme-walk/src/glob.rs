//! `pkg/walk/glob.blood`.
use crate::*;

/// Hard cap on expanded `{a,b,c}` variants so nested or repeated brace groups cannot exhaust CPU
/// or memory.
pub(crate) const MAX_BRACE_VARIANTS: u64 = 256;

/// Hard cap on the total bytes one brace expansion may hold, so a long literal multiplied by
/// `MAX_BRACE_VARIANTS` (a 4 MiB ignore line times 256 is a gigabyte) stays bounded; a group that
/// would overflow it stays literal, like one over `MAX_BRACE_VARIANTS`.
pub(crate) const MAX_BRACE_BYTES: u64 = 65_536;

/// Maximum brace-expansion passes (guards deeply nested single-branch `{{{{a}}}}` inputs).
pub(crate) const MAX_BRACE_PASSES: u64 = 32;

/// Outcome of testing one `[...]` character class against a single text byte.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ClassStep {
/// No closing `]` in the segment: treat the opening `[` as a literal byte.
Literal,
/// Valid class matched; resume pattern matching at `next` (just past `]`).
Matched(u64),
/// Valid class did not match (or contained an inverted range like `[z-a]`).
NoMatch,
}

/// One glob: matched against the leaf name, or the whole relative path when anchored (a leading
/// `/` or an interior `/`). A trailing `/` restricts matches to directories (`dir_only`), and a
/// leading `!` negates the rule. Brace patterns cache their variants at parse time;
/// `brace_pattern` and `brace_variants` are an internal parse cache, not part of the glob's
/// logical identity (ignored by `Eq` and `Show`), and are defaulted so field-wise literals keep
/// working. `brace_variants` applies only while `brace_pattern == pattern`, so an in-place
/// `pattern` mutation cannot serve stale variants.
#[derive(Clone, Debug)]
pub struct Glob {
pub pattern: Str,
pub negated: bool,
pub dir_only: bool,
pub anchored: bool,
pub case_insensitive: bool,
/// Internal parse cache key: the `pattern` text `brace_variants` was expanded from.
pub brace_pattern: Str,
/// Internal parse cache: brace variants expanded from `brace_pattern` at parse time.
pub brace_variants: Vec<Str>,
}

impl PartialEq for Glob {
#[inline]
fn eq(&self, other: &Self) -> bool {
self.pattern == other.pattern && self.negated == other.negated && self.dir_only == other.dir_only && self.anchored == other.anchored && self.case_insensitive == other.case_insensitive
}
}
impl Eq for Glob {}

rt::shown_piece!(Glob);
impl std::fmt::Display for Glob {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
let mut s = Str::new();
s.push_str("Glob { pattern: ");
s.push_str(&self.pattern);
s.push_str(", negated: ");
s.push_str(if self.negated {
"true"
} else {
"false"
});
s.push_str(", dir_only: ");
s.push_str(if self.dir_only {
"true"
} else {
"false"
});
s.push_str(", anchored: ");
s.push_str(if self.anchored {
"true"
} else {
"false"
});
s.push_str(", case_insensitive: ");
s.push_str(if self.case_insensitive {
"true"
} else {
"false"
});
s.push_str(" }");
f.write_str(&s)
}
}

pub(crate) fn parse_glob_with_case(text: &str, case_insensitive: bool) -> Glob {
let mut lo: u64 = 0;
let mut hi: u64 = text.len() as u64;
let negated: bool = hi > lo && text.as_bytes()[lo as usize] == b'!';
if negated {
lo = lo.wrapping_add(1);
}
let mut dir_only: bool = false;
if hi > lo && text.as_bytes()[hi.wrapping_sub(1) as usize] == b'/' {
dir_only = true;
hi = hi.wrapping_sub(1);
}
let lead: bool = hi > lo && text.as_bytes()[lo as usize] == b'/';
let has_brace: bool = has_byte_range(text.as_bytes(), lo, hi, 123);
if lead && !has_brace {
lo = lo.wrapping_add(1);
}
let anchored: bool = lead || has_byte_range(text.as_bytes(), lo, hi, 47);
let pattern: Str = Str::from(&text[lo as usize..hi as usize]);
let has_brace_cache: bool = has_brace;
let brace_pattern: Str = if has_brace_cache {
pattern.clone()
} else {
Str::new()
};
let brace_variants: Vec<Str> = if has_brace_cache {
expand_braces(&pattern)
} else {
Vec::new()
};
Glob { pattern, negated, dir_only, anchored, case_insensitive, brace_pattern, brace_variants }
}

impl Glob {
pub fn parse(text: &str) -> Glob {
parse_glob_with_case(text, false)
}
}

impl Glob {
/// Parses a case-insensitive glob (`--iglob`) matching ASCII case-insensitively.
pub fn parse_case_insensitive(text: &str) -> Glob {
parse_glob_with_case(text, true)
}
}

impl Glob {
pub fn matches(&self, rel: &str, kind: EntryKind) -> bool {
match_glob_with_leaf(self, rel, leaf_start(rel, 0), kind)
}
}

/// Matches a single glob against `rel` using a precomputed `leaf` offset.
pub(crate) fn match_glob_with_leaf(g: &Glob, rel: &str, leaf: u64, kind: EntryKind) -> bool {
let pat = &g.pattern;
if pat.is_empty() || (g.dir_only && !matches!(kind, EntryKind::Dir)) {
return false;
}
let case_mode: CaseMode = if g.case_insensitive {
CaseMode::Insensitive
} else {
CaseMode::Sensitive
};
if g.anchored {
if has_byte_from(pat.as_bytes(), 0, 123) {
return glob_match_braces(g, pat, g.dir_only, rel.as_bytes(), leaf, kind, case_mode);
}
glob_at_impl(pat, 0, rel.as_bytes(), 0, case_mode, false)
} else {
glob_at_impl_cached(pat, 0, rel.as_bytes(), leaf, case_mode, true, &g.brace_pattern, &g.brace_variants)
}
}

/// Whether `globs` shuts `rel` out: rules run in order with the last match winning (`!G`
/// re-includes what an earlier plain glob excluded).
pub fn excluded(globs: &Vec<Glob>, rel: &str, kind: EntryKind) -> bool {
let n: u64 = globs.len() as u64;
if n == 0 {
return false;
}
let leaf: u64 = leaf_start(rel, 0);
let mut i: u64 = n;
while i > 0 {
i = i.wrapping_sub(1);
if match_glob_with_leaf(&globs[i as usize], rel, leaf, kind) {
return !globs[i as usize].negated;
}
}
false
}

/// Reusable raw-byte scratch buffers for joining `"$parent_rel/$name"` at most once per entry
/// across exclude, ignore, and allow checks and for joining `"$base/$rel"` for anchored ancestor
/// rules without allocating per rule match.
#[derive(Clone, Debug)]
pub struct EntryScratch {
pub(crate) buf: Bytes,
pub(crate) ready: bool,
/// Join buffer reused across anchored ancestor rule checks; defaulted so internal field-wise literals stay valid.
pub(crate) anc_buf: Bytes,
}

impl EntryScratch {
pub fn new() -> EntryScratch {
EntryScratch { buf: Bytes::new(), ready: false, anc_buf: Bytes::new() }
}
}

impl EntryScratch {
#[inline]
pub fn reset(&mut self) {
self.ready = false;
}
}

/// Matches a single `Glob` against split raw byte slices `(parent_rel, name)` under `flavor`,
/// materializing `"$parent_rel/$name"` into `scratch` at most once per entry when an anchored
/// multi-segment pattern runs (normalizing `'\\'` in `parent_rel` to `'/'` under Windows).
#[inline]
pub(crate) fn match_glob_entry_in(flavor: PathFlavor, g: &Glob, parent_rel: &[u8], name: &[u8], kind: EntryKind, scratch: &mut EntryScratch) -> bool {
if g.dir_only && !matches!(kind, EntryKind::Dir) {
return false;
}
let pat = &g.pattern;
if pat.is_empty() {
return false;
}
let case_mode: CaseMode = if g.case_insensitive {
CaseMode::Insensitive
} else {
CaseMode::Sensitive
};
if g.anchored && has_byte_from(pat.as_bytes(), 0, 123) {
if parent_rel.is_empty() {
return glob_match_braces(g, pat, g.dir_only, name, 0, kind, case_mode);
}
if !scratch.ready {
fill_joined_rel_in(flavor, &mut scratch.buf, parent_rel, name);
scratch.ready = true;
}
return glob_match_braces(g, pat, g.dir_only, &scratch.buf, (parent_rel.len() as u64).wrapping_add(1), kind, case_mode);
}
let pn: u64 = pat.len() as u64;
if !g.anchored || parent_rel.is_empty() {
return glob_at_impl_cached(pat, 0, name, 0, case_mode, true, &g.brace_pattern, &g.brace_variants);
}
let gs: u64 = strip_globstar_prefix(pat);
let trail_gs: bool = pn >= 4 && pat.as_bytes()[pn.wrapping_sub(3) as usize] == b'/' && pat.as_bytes()[pn.wrapping_sub(2) as usize] == 42 && pat.as_bytes()[pn.wrapping_sub(1) as usize] == 42;
if gs > 0 && !has_byte_range(pat.as_bytes(), gs, pn, 47) {
return leaf_seg_fast(pat.as_bytes(), gs, pn, name, 0, name.len() as u64, case_mode);
}
if trail_gs && gs > 0 && pn >= gs.wrapping_add(4) && pat.as_bytes()[gs as usize] != b'/' && pat.as_bytes()[pn.wrapping_sub(4) as usize] != b'/' && is_path_lit_range(pat.as_bytes(), gs, pn.wrapping_sub(3)) {
return has_seg_seq_in(flavor, parent_rel, 0, parent_rel.len() as u64, pat.as_bytes(), gs, pn.wrapping_sub(3).wrapping_sub(gs), pat.as_bytes()[pn.wrapping_sub(4) as usize], case_mode);
}
if trail_gs && gs == 0 && is_path_lit_range(pat.as_bytes(), 0, pn.wrapping_sub(3)) {
let plen: u64 = pn.wrapping_sub(3);
return (plen == parent_rel.len() as u64 || (plen < parent_rel.len() as u64 && rt::path::is_sep_in(flavor, parent_rel[plen as usize]))) && path_bytes_eq_in(flavor, pat.as_bytes(), 0, parent_rel, 0, plen, case_mode);
}
if !scratch.ready {
fill_joined_rel_in(flavor, &mut scratch.buf, parent_rel, name);
scratch.ready = true;
}
glob_at_plain(pat.as_bytes(), 0, &scratch.buf, 0, case_mode, GlobstarMode::Double)
}

/// Zero-allocation raw-byte exclusion check over split `(parent_rel, leaf)` byte slices under
/// `flavor` (supporting arbitrary non-UTF-8 filenames and normalizing Windows `'\\'` in
/// `parent_rel` to `'/'`).
pub(crate) fn excluded_bytes_in(flavor: PathFlavor, globs: &Vec<Glob>, parent_rel: &[u8], leaf: &[u8], kind: EntryKind, scratch: &mut Bytes) -> bool {
let mut es: EntryScratch = EntryScratch { buf: std::mem::take(scratch), ready: false, anc_buf: Bytes::new() };
let hit: bool = match exclude_verdict_entry_in(flavor, globs, parent_rel, leaf, kind, &mut es) {
Some(value) => value,
None => false,
};
*scratch = es.buf;
hit
}

/// Zero-allocation raw-byte exclusion check over split `(parent_rel, leaf)` byte slices using the
/// host OS's path flavor.
pub fn excluded_bytes(globs: &Vec<Glob>, parent_rel: &[u8], leaf: &[u8], kind: EntryKind, scratch: &mut Bytes) -> bool {
excluded_bytes_in(rt::path::host_flavor(), globs, parent_rel, leaf, kind, scratch)
}

#[inline]
pub(crate) fn glob_entry_quick_reject(g: &Glob, parent_rel: &[u8], name: &[u8], is_dir: bool) -> bool {
if g.dir_only && !is_dir {
return true;
}
let pat = &g.pattern;
let pn: u64 = pat.len() as u64;
if pn == 0 {
return true;
}
if g.case_insensitive {
return false;
}
let lb: u8 = pat.as_bytes()[pn.wrapping_sub(1) as usize];
if lb != 42 && lb != 63 && lb != 93 && lb != 92 && lb != 47 && lb != 125 {
if name.is_empty() || name[(name.len() as u64).wrapping_sub(1) as usize] != lb {
return true;
}
}
let fb: u8 = pat.as_bytes()[0];
if fb != 42 && fb != 63 && fb != 91 && fb != 92 && fb != 47 && fb != 123 {
if g.anchored && !parent_rel.is_empty() {
return parent_rel[0] != fb && !(!name.is_empty() && name[0] == fb && has_byte_from(pat.as_bytes(), 1, 123));
}
return name.is_empty() || name[0] != fb;
}
false
}

/// Zero-alloc three-way exclude verdict over split raw byte slices `(parent_rel, name)` under
/// `flavor`: `Some(true)` excludes (`G`), `Some(false)` re-includes (`!G`), `None` = no match.
pub(crate) fn exclude_verdict_entry_in(flavor: PathFlavor, globs: &[Glob], parent_rel: &[u8], name: &[u8], kind: EntryKind, scratch: &mut EntryScratch) -> Option<bool> {
let is_dir: bool = matches!(kind, EntryKind::Dir);
let mut i: u64 = globs.len() as u64;
while i > 0 {
i = i.wrapping_sub(1);
let g = &globs[i as usize];
if !glob_entry_quick_reject(g, parent_rel, name, is_dir) && match_glob_entry_in(flavor, g, parent_rel, name, kind, scratch) {
return Some(!g.negated);
}
}
None
}

/// Zero-alloc three-way exclude verdict over split raw byte slices `(parent_rel, name)` using the
/// host OS's path flavor.
pub fn exclude_verdict_entry(globs: &[Glob], parent_rel: &[u8], name: &[u8], kind: EntryKind, scratch: &mut EntryScratch) -> Option<bool> {
exclude_verdict_entry_in(rt::path::host_flavor(), globs, parent_rel, name, kind, scratch)
}

/// Whether `globs` contains at least one positive (non-negated, non-empty) include rule.
pub fn has_positive_glob(globs: &[Glob]) -> bool {
for i in 0..globs.len() as u64 {
if !globs[i as usize].pattern.is_empty() && !globs[i as usize].negated {
return true;
}
}
false
}

/// Zero-alloc raw-byte variant of `allowed` over split `(parent_rel, name)` slices under `flavor`.
pub(crate) fn allowed_entry_in(flavor: PathFlavor, globs: &[Glob], parent_rel: &[u8], name: &[u8], kind: EntryKind, scratch: &mut EntryScratch) -> bool {
let is_dir: bool = matches!(kind, EntryKind::Dir);
let mut has_pos: bool = false;
let mut i: u64 = globs.len() as u64;
while i > 0 {
i = i.wrapping_sub(1);
let g = &globs[i as usize];
if g.pattern.is_empty() {
continue;
}
let neg: bool = g.negated;
if !neg {
has_pos = true;
}
if !glob_entry_quick_reject(g, parent_rel, name, is_dir) && match_glob_entry_in(flavor, g, parent_rel, name, kind, scratch) {
return !neg;
}
}
!has_pos
}

/// Zero-alloc raw-byte variant of `allowed` over split `(parent_rel, name)` slices: last matching
/// rule wins (`!G` rejects, plain `G` allows), defaulting to `!has_positive`.
pub fn allowed_entry(globs: &[Glob], parent_rel: &[u8], name: &[u8], kind: EntryKind, scratch: &mut EntryScratch) -> bool {
allowed_entry_in(rt::path::host_flavor(), globs, parent_rel, name, kind, scratch)
}

/// Writes `"$parent_rel/$name"` into reusable byte buffer `scratch`, normalizing `'\\'` in
/// `parent_rel` to `'/'` under `PathFlavor.Windows` while preserving literal `'\\'` on POSIX.
pub(crate) fn fill_joined_rel_in(flavor: PathFlavor, scratch: &mut Bytes, parent_rel: &[u8], name: &[u8]) {
let need: u64 = (parent_rel.len() as u64).wrapping_add(1).wrapping_add(name.len() as u64);
scratch.clear();
if (scratch.capacity() as u64) < need {
let cap: u64 = if need > 256 {
need
} else {
256
};
bytes_reserve(scratch, cap);
}
if matches!(flavor, PathFlavor::Windows) && has_byte_from(parent_rel, 0, 92) {
for i in 0..parent_rel.len() as u64 {
let b: u8 = parent_rel[i as usize];
rt::push_byte(scratch, if b == b'\\' {
47
} else {
b
});
}
} else {
rt::push_bytes(scratch, parent_rel);
}
rt::push_byte(scratch, 47);
rt::push_bytes(scratch, name);
}

/// Whether `globs` allows `rel`: rules run in order with the last match winning (`!G` rejects,
/// plain `G` allows). When no rule matches, `rel` is allowed only if no positive glob is present.
pub fn allowed(globs: &Vec<Glob>, rel: &str, kind: EntryKind) -> bool {
let n: u64 = globs.len() as u64;
if n == 0 {
return true;
}
let leaf: u64 = leaf_start(rel, 0);
let mut has_pos: bool = false;
let mut i: u64 = n;
while i > 0 {
i = i.wrapping_sub(1);
let pat = &globs[i as usize].pattern;
if pat.is_empty() {
continue;
}
let neg: bool = globs[i as usize].negated;
if !neg {
has_pos = true;
}
if match_glob_with_leaf(&globs[i as usize], rel, leaf, kind) {
return !neg;
}
}
!has_pos
}

/// Whether `text[ti..]` matches `pat[pi..]` under `case_mode`. Supports `*`, `**`,
/// `?`, `[...]` classes, `\` escapes, and bounded `{a,b,c}` brace expansion.
pub fn glob_at(pat: &str, pi: u64, text: &str, ti: u64, case_mode: CaseMode) -> bool {
if pi > pat.len() as u64 || ti > text.len() as u64 {
return false;
}
glob_at_impl(pat, pi, text.as_bytes(), ti, case_mode, false)
}

/// Options for [[glob_at_bytes_with]]. Defaults match [[glob_at_bytes]] (`case_insensitive: false`,
/// `cross_separator: false`): ASCII case-sensitive, with `*`, `?`, and `[...]` restricted to one
/// `'/'`-separated segment and only `**` spanning zero or more whole segments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlobOptions {
/// Fold ASCII case (`A`–`Z` matches `a`–`z`) in literals, ranges, and POSIX classes.
pub case_insensitive: bool,
/// Allow `*`, `?`, and `[...]` classes (including negated `[!...]`/`[^...]` and POSIX
/// `[:name:]` classes) to match `'/'`, like POSIX `fnmatch` without `FNM_PATHNAME`. When `true`,
/// `'/'` is an ordinary literal byte and `**` collapses to `*` (so `a/**/b` requires two `'/'`
/// bytes and does not match `a/b`, and `**/b` requires a `'/'` before `b`); when `false`, `**`
/// spans zero or more whole segments.
pub cross_separator: bool,
}
rt::shown_piece!(GlobOptions);
impl std::fmt::Display for GlobOptions {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "GlobOptions {{ case_insensitive: {}, cross_separator: {} }}", self.case_insensitive, self.cross_separator)
}
}

impl GlobOptions {
/// Default options for [[glob_at_bytes_with]] (case-sensitive, single-segment `*`, `?`, `[...]`).
pub fn default() -> GlobOptions {
GlobOptions { case_insensitive: false, cross_separator: false }
}
}

/// Whether the raw bytes `text` match the whole of `pat` under `case_mode`: the
/// byte core [[glob_at]] runs on, for a name (or a whole path) that is not valid UTF-8. Every step
/// reads bytes, so an ill-formed scalar is scanned like any other run the pattern's atoms name.
///
/// `*`, `?`, and `[...]` stay inside one `'/'`-separated path segment and only `**` spans zero or
/// more whole segments. For flat matching where wildcards may match `'/'`, call
/// [[glob_at_bytes_with]] with `GlobOptions { cross_separator: true }`.
pub fn glob_at_bytes(pat: &str, text: &[u8], case_mode: CaseMode) -> bool {
glob_at_impl(pat, 0, text, 0, case_mode, false)
}

/// Whether the raw bytes `text` match the whole of `pat` under `options`: supports `*`, `**`,
/// `?`, `[...]` classes (including `[!...]`, `[^...]`, and POSIX `[:name:]`), `\` escapes, and
/// bounded `{a,b,c}` brace expansion over arbitrary (possibly non-UTF-8) byte slices.
///
/// When `options.cross_separator` is `false` (default), `*`, `?`, and `[...]` stay inside one
/// `'/'`-separated segment and `**` spans zero or more whole segments, matching [[glob_at_bytes]].
/// When `options.cross_separator` is `true`, `'/'` is treated as an ordinary literal byte, `*`, `?`,
/// and `[...]` may match `'/'`, and `**` collapses to `*` (matching POSIX `fnmatch` without
/// `FNM_PATHNAME`). Matching stays forward-only (single remembered star) and allocates nothing on
/// the heap unless general brace expansion runs (literal `*.{ext,...}` lists stay zero-alloc).
pub fn glob_at_bytes_with(pat: &str, text: &[u8], options: GlobOptions) -> bool {
let case_mode: CaseMode = if options.case_insensitive {
CaseMode::Insensitive
} else {
CaseMode::Sensitive
};
if options.cross_separator {
return glob_at_flat(pat, 0, text, 0, case_mode);
}
glob_at_impl(pat, 0, text, 0, case_mode, false)
}

/// How whole-segment runs of `'*'` act as recursive globstars in [[glob_at_plain_bytes]].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlobstarMode {
/// Only an exact `**` segment spans zero or more whole segments; `***` and longer runs stay
/// single-segment, matching [[glob_at]], [[glob_at_bytes]], and [[Ignore]].
Double,
/// Any whole-segment run of two or more unescaped `'*'` bytes (`**`, `***`, ...) spans zero
/// or more whole segments, or one or more segments when immediately followed by an escaped
/// `\/` (which still requires a `'/'` in `text`), matching Git's `wildmatch`.
MultiStar,
}
rt::shown_piece!(GlobstarMode);
impl std::fmt::Display for GlobstarMode {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
GlobstarMode::Double => f.write_str("GlobstarMode.Double"),
GlobstarMode::MultiStar => f.write_str("GlobstarMode.MultiStar"),
}
}
}

/// Whether the raw bytes `text` match the whole of the raw-byte pattern `pat` without `{a,b,c}`
/// brace expansion: `{`, `,`, and `}` are ordinary literal bytes, and both `pat` and `text` may
/// contain arbitrary non-UTF-8 bytes.
///
/// Supports `*`, `?`, `[...]` classes (including `[!...]`, `[^...]`, and POSIX `[:name:]`), `\`
/// escapes, and whole-segment globstars governed by `globstar` (`.Double` by default, or
/// `.MultiStar` for any whole-segment run of two or more `'*'` bytes such as `***`). `*`, `?`, and
/// `[...]` stay inside one `'/'`-separated path segment. Matching is forward-only and never
/// allocates on the heap.
pub fn glob_at_plain_bytes(pat: &[u8], text: &[u8], case_mode: CaseMode, globstar: GlobstarMode) -> bool {
glob_at_plain(pat, 0, text, 0, case_mode, globstar)
}
