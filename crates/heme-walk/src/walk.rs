//! `pkg/walk/walk.blood`.
use crate::*;

/// Hard depth cap, far past any tree a person or a build makes: a raw walk descends through open
/// descriptors (`openat`), so its depth costs no path length, and this only stops a runaway. A
/// `std.sys.Fs` walk builds a path string, so its own host `PATH_MAX` bounds it sooner. Directories
/// truncated here without an explicit `max_depth` are noted in `bad`.
pub const MAX_DEPTH: u64 = 4096;

/// How `.gitignore`, `.git/info/exclude`, and global gitignore rules apply during a walk.
/// (`.ignore` and `.rgignore` are always loaded unless `no_ignore` is set.) `ForceRepo` enables
/// `.gitignore` (including ancestor `.gitignore` files when no `.git` exists) while still isolating
/// at real `.git` boundaries; `Always` also keeps outer git rules across nested `.git` boundaries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitIgnorePolicy {
RepoOnly,
Always,
ForceRepo,
Never,
}
rt::shown_piece!(GitIgnorePolicy);
impl std::fmt::Display for GitIgnorePolicy {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
GitIgnorePolicy::RepoOnly => f.write_str("GitIgnorePolicy.RepoOnly"),
GitIgnorePolicy::Always => f.write_str("GitIgnorePolicy.Always"),
GitIgnorePolicy::ForceRepo => f.write_str("GitIgnorePolicy.ForceRepo"),
GitIgnorePolicy::Never => f.write_str("GitIgnorePolicy.Never"),
}
}
}

/// Whether a `.git` boundary masks outer `Tier.Gitignore` and `Tier.Exclude` rules, both when
/// planning ancestor ignores and when descending into a nested repository. `Always`
/// (`--no-require-git`) keeps outer git ignore rules active across nested repositories.
pub(crate) fn isolates_nested_git(policy: GitIgnorePolicy) -> bool {
match policy {
GitIgnorePolicy::RepoOnly | GitIgnorePolicy::ForceRepo => true,
GitIgnorePolicy::Always | GitIgnorePolicy::Never => false,
}
}

/// Whether root-ignore discovery needs to probe ancestor directories for `.git`. Isolating policies
/// only probe when the root has no local `.git` (stopping at the innermost hit, even under
/// `no_ignore_parent`, to preserve repository detection). `Always` is unconditionally in-repo and
/// probes every ancestor only when ancestor `.git/info/exclude` files will be read.
pub(crate) fn should_probe_ancestor_git(local_git: Option<FileKind>, policy: GitIgnorePolicy, iopts: IgnoreOptions) -> bool {
if matches!(policy, GitIgnorePolicy::Never) {
return false;
}
if isolates_nested_git(policy) {
return matches!(local_git, None);
}
!iopts.no_ignore_parent && !iopts.no_ignore_exclude
}

pub(crate) fn ancestor_git_kind(anc_gits: &[(u64, FileKind)], idx: u64) -> Option<FileKind> {
for &(i, kind) in anc_gits.iter() {
if i == idx {
return Some(kind);
}
}
None
}

/// Which tool's private ignore file a walk reads: ripgrep's `.rgignore` (`bgrep`, default for
/// `Walk`) or `fd`'s `.fdignore` (`bfd`). Each tool reads only its own: `fd 10.5.2` never reads
/// `.rgignore`, and ripgrep never reads `.fdignore`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolIgnore {
Rgignore,
FdIgnore,
}
rt::shown_piece!(ToolIgnore);
impl std::fmt::Display for ToolIgnore {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
ToolIgnore::Rgignore => f.write_str("ToolIgnore.Rgignore"),
ToolIgnore::FdIgnore => f.write_str("ToolIgnore.FdIgnore"),
}
}
}

pub(crate) fn tool_file_spec(tool: ToolIgnore) -> (&'static [u8], Tier) {
match tool {
ToolIgnore::Rgignore => (&b".rgignore"[..], Tier::Rgignore),
ToolIgnore::FdIgnore => (&b".fdignore"[..], Tier::FdIgnore),
}
}

pub(crate) fn tool_present_in(tool: ToolIgnore, dots: DirMeta) -> Option<(&'static [u8], Tier)> {
let has: bool = match tool {
ToolIgnore::Rgignore => dots.has_rgignore,
ToolIgnore::FdIgnore => dots.has_fdignore,
};
if has {
Some(tool_file_spec(tool))
} else {
None
}
}

pub(crate) fn tool_reports_non_utf8(tool: ToolIgnore, iopts: IgnoreOptions) -> bool {
iopts.report_non_utf8 || matches!(tool, ToolIgnore::FdIgnore)
}

pub(crate) fn tool_quiet_dir(tool: ToolIgnore) -> bool {
matches!(tool, ToolIgnore::Rgignore)
}

/// Whether a matched path is a directory or a non-directory entry (regular file, symlink, FIFO,
/// etc.), governing trailing-`/` directory-only glob and ignore rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
File,
Dir,
}
rt::shown_piece!(EntryKind);
impl std::fmt::Display for EntryKind {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
EntryKind::File => f.write_str("EntryKind.File"),
EntryKind::Dir => f.write_str("EntryKind.Dir"),
}
}
}

/// ASCII case-comparison mode for glob matching and ignore-file evaluation (`A`–`Z` folds to
/// `a`–`z`; non-ASCII bytes compare verbatim).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseMode {
Sensitive,
Insensitive,
}
rt::shown_piece!(CaseMode);
impl std::fmt::Display for CaseMode {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
CaseMode::Sensitive => f.write_str("CaseMode.Sensitive"),
CaseMode::Insensitive => f.write_str("CaseMode.Insensitive"),
}
}
}

/// Which ignore sources a walk reads and how their rules compare, one setting per
/// `ripgrep` switch. Every field defaults to today's behavior, so a caller that names none of
/// them walks exactly as before.
///
/// `require_git` is not a field here: [[GitIgnorePolicy]] already says it once, with
/// `RepoOnly` as `rg --require-git` (the default) and `Always` as `rg --no-require-git`, so a
/// later `--require-git` is passing `RepoOnly` again rather than setting a second flag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IgnoreOptions {
/// `rg --no-ignore-dot`: skip `.ignore`, `.rgignore` and `.fdignore`; `.gitignore` still
/// applies.
pub no_ignore_dot: bool,
/// `rg --no-ignore-global`: skip the global git ignore (`core.excludesFile`, default
/// `$HOME/.config/git/ignore`).
pub no_ignore_global: bool,
/// `rg --no-ignore-exclude`: skip repository-configured excludes (`.git/info/exclude`).
pub no_ignore_exclude: bool,
/// `rg --no-ignore-files`: skip every caller-supplied `--ignore-file` rule.
pub no_ignore_files: bool,
/// `rg --ignore-file-case-insensitive`: fold ASCII case in every ignore rule.
pub ignore_file_case_insensitive: bool,
/// `fd --no-ignore-parent`: skip every `.gitignore`/`.ignore`/`.fdignore` and
/// `.git/info/exclude` in a directory above the search root. Repository detection still
/// walks the ancestors (`--require-git` keeps its answer), only their rules are not read.
pub no_ignore_parent: bool,
/// Report invalid UTF-8 in `.gitignore`/`.ignore`/`.rgignore`/`.fdignore`/`.git/info/exclude`
/// as walk errors (always enabled when `tool` is `ToolIgnore.FdIgnore`).
pub report_non_utf8: bool,
}
rt::shown_piece!(IgnoreOptions);
impl std::fmt::Display for IgnoreOptions {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "IgnoreOptions {{ no_ignore_dot: {}, no_ignore_global: {}, no_ignore_exclude: {}, no_ignore_files: {}, ignore_file_case_insensitive: {}, no_ignore_parent: {}, report_non_utf8: {} }}", self.no_ignore_dot, self.no_ignore_global, self.no_ignore_exclude, self.no_ignore_files, self.ignore_file_case_insensitive, self.no_ignore_parent, self.report_non_utf8)
}
}

impl IgnoreOptions {
pub fn default() -> IgnoreOptions {
IgnoreOptions { no_ignore_dot: false, no_ignore_global: false, no_ignore_exclude: false, no_ignore_files: false, ignore_file_case_insensitive: false, no_ignore_parent: false, report_non_utf8: false }
}
}

/// The ASCII-lowercase of `s`: every `A`..`Z` byte folded to `a`..`z`, every other byte
/// unchanged. Used only to index folded `exact`/`ext` bucket keys and Bloom masks; matching folds
/// at match time (see `byte_eq`), and walked paths are never rewritten.
pub(crate) fn lower_ascii_str(s: &str) -> Str {
rt::text::ascii_lower_str(s)
}

/// `s` written into reuseable `out` as ASCII lowercase (only `A`..`Z` fold; all other bytes stay
/// verbatim). Bulk-copies `s` once, then lowercases in place via SIMD for `>= 16` bytes.
pub(crate) fn lower_ascii_into(out: &mut Bytes, s: &[u8]) {
out.clear();
let n: u64 = s.len() as u64;
if n == 0 {
return;
}
rt::push_bytes(out, s);
let dst = &mut out[..n as usize];
let mut i: u64 = 0;
if n >= 32 {
let lim: u64 = n.wrapping_sub(32);
while i <= lim {
U8x32::load(s, i as usize).to_ascii_lower().store(dst, i as usize);
i = i.wrapping_add(32);
}
if i < n {
U8x32::load(s, lim as usize).to_ascii_lower().store(dst, lim as usize);
}
return;
}
if n >= 16 {
U8x16::load(s, 0).to_ascii_lower().store(dst, 0);
if n > 16 {
let lim: u64 = n.wrapping_sub(16);
U8x16::load(s, lim as usize).to_ascii_lower().store(dst, lim as usize);
}
return;
}
while i < n {
let c: u8 = s[i as usize];
if c >= 65 && c <= 90 {
dst[i as usize] = c.wrapping_add(32);
}
i = i.wrapping_add(1);
}
}

/// Compact directory-entry descriptor indexing into a raw-byte `names` slab (shared by `Walk`,
/// `Walk.next_raw`, and `bgrep`). `meta` carries what a Darwin bulk listing already knows
/// (size, mtime, mode); it is empty on every other backend.
#[derive(Clone, Copy, Debug)]
pub struct RawDirItem {
pub off: u32,
pub len: u32,
pub kind: FileKind,
pub hidden: bool,
pub ino: u64,
pub meta: BulkMeta,
}

/// Dot-entries discovered in a single pass over one directory listing (shared by `Walk`,
/// `Walk.next_raw`, and `bgrep`).
#[derive(Clone, Copy, Debug)]
pub struct DirMeta {
pub local_git: Option<FileKind>,
pub has_gitignore: bool,
pub has_ignore: bool,
pub has_rgignore: bool,
pub has_fdignore: bool,
}

/// One entry yielded by `Walk`. `Walk.next_raw` preserves raw OS path bytes without lossy UTF-8
/// conversion; `Walk.next` yields only the UTF-8 names returned by `std.sys.Fs.list`.
/// `rel` always uses `/` separators (so on Windows it may differ from `path`'s `\`), and `name`
/// strips trailing separators on explicit root operands.
#[derive(Clone, Debug)]
pub struct Entry {
pub path: OsPath,
pub rel: OsPath,
pub name: OsPath,
pub kind: FileKind,
pub depth: u64,
}

/// Settings shared by `Walk.next` and `Walk.next_raw`.
#[derive(Clone, Debug)]
pub struct Options {
pub roots: Vec<OsPath>,
pub hidden: bool,
pub no_ignore: bool,
pub gitignore: GitIgnorePolicy,
/// How deep below a root to descend; `None` is every level up to `MAX_DEPTH`, `Some(0)` skips
/// descending into directory roots.
pub max_depth: Option<u64>,
pub excludes: Vec<Glob>,
/// Enter `.git` like any other directory (`bfd -H`); when false it is skipped unless an ignore
/// `!` rule explicitly re-includes it (ripgrep parity).
pub enter_git: bool,
pub sorted: bool,
pub global_ignore: Option<Str>,
/// Which tool's private ignore file this walk reads: `.rgignore` for `bgrep`, `.fdignore`
/// for `bfd`. Neither tool reads the other's file, matching `ripgrep` and `fd 10.5.2`.
pub tool: ToolIgnore,
/// Which ignore sources this walk reads (`--no-ignore-dot`, `--no-ignore-global`, ...).
pub ignore: IgnoreOptions,
/// Do not descend into a directory whose device ID differs from the walk root's.
/// `Walk.next_raw` reads `st_dev` from the opened descriptor; `Walk.next` reads
/// `std.sys.Stat.dev` and records an error (skipping descent) when `dev == 0` or `stat` fails.
pub one_file_system: bool,
}

impl Options {
/// Builds default `Options` taking ownership of `roots`.
pub fn new(roots: Vec<OsPath>) -> Options {
Options { roots, hidden: false, no_ignore: false, gitignore: GitIgnorePolicy::RepoOnly, max_depth: None, excludes: Vec::new(), enter_git: false, sorted: true, global_ignore: None, tool: ToolIgnore::Rgignore, ignore: IgnoreOptions::default(), one_file_system: false }
}
}

impl Options {
/// Builds default `Options` from UTF-8 root strings.
pub fn from_strs(roots: &[Str]) -> Options {
let mut out: Vec<OsPath> = Vec::with_capacity(roots.len());
for i in 0..roots.len() as u64 {
out.push(rt::OsPath::from_str(&roots[i as usize]));
}
Options { roots: out, hidden: false, no_ignore: false, gitignore: GitIgnorePolicy::RepoOnly, max_depth: None, excludes: Vec::new(), enter_git: false, sorted: true, global_ignore: None, tool: ToolIgnore::Rgignore, ignore: IgnoreOptions::default(), one_file_system: false }
}
}

pub(crate) fn walk_cfg(opts: &Options) -> WalkCfg {
WalkCfg { hidden: opts.hidden, no_ignore: opts.no_ignore, max_depth: opts.max_depth, enter_git: opts.enter_git, tool: opts.tool }
}

#[derive(Clone, Debug)]
pub(crate) struct PendingRawDir {
pub(crate) dir: Bytes,
pub(crate) rel: Bytes,
pub(crate) depth: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct RawAncestor {
pub(crate) dir: Bytes,
pub(crate) prefix: Bytes,
}

#[derive(Clone, Debug)]
pub(crate) struct RawFrame {
pub(crate) dir_sep: Bytes,
pub(crate) rel_sep: Bytes,
pub(crate) rel_len: u64,
pub(crate) slab: Bytes,
pub(crate) entries: Vec<RawDirItem>,
pub(crate) at: u64,
pub(crate) mark: (u64, u64),
pub(crate) depth: u64,
pub(crate) prev_repo: bool,
pub(crate) prev_git_floor: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct WalkCore {
pub(crate) global_ig: Ignore,
pub(crate) global_loaded: bool,
pub(crate) anc: AncestorCache,
/// `st_dev` of the root currently being walked (`0` = unknown), for `one_file_system`.
pub(crate) root_dev: u64,
pub(crate) one_fs: bool,
pub(crate) stack: Vec<RawFrame>,
pub(crate) pending: Vec<PendingRawDir>,
pub(crate) scratch: EntryScratch,
pub(crate) dent_buf: Bytes,
pub(crate) free_slabs: Vec<Bytes>,
pub(crate) free_entries: Vec<Vec<RawDirItem>>,
}

pub(crate) fn new_walk_core() -> WalkCore {
WalkCore { global_ig: Ignore::empty(), global_loaded: false, anc: new_ancestor_cache(), root_dev: 0, one_fs: false, stack: Vec::new(), pending: Vec::new(), scratch: EntryScratch::new(), dent_buf: Bytes::new(), free_slabs: Vec::new(), free_entries: Vec::new() }
}

pub(crate) fn take_frame_bufs(core: &mut WalkCore, slab_cap: u64) -> (Bytes, Vec<RawDirItem>) {
let slab: Bytes = match 'try_5: {
let mut b: Bytes = match core.free_slabs.pop().ok_or(NotFound {}) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
b.clear();
Ok(b)
} { Ok(v) => v, Err(NotFound {  }) => Bytes::with_capacity(slab_cap as usize), };
let entries: Vec<RawDirItem> = match 'try_6: {
let mut v: Vec<RawDirItem> = match core.free_entries.pop().ok_or(NotFound {}) { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
v.clear();
Ok(v)
} { Ok(v) => v, Err(NotFound {  }) => Vec::new(), };
(slab, entries)
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct WalkCfg {
pub(crate) hidden: bool,
pub(crate) no_ignore: bool,
pub(crate) max_depth: Option<u64>,
pub(crate) enter_git: bool,
pub(crate) tool: ToolIgnore,
}

#[derive(Clone, Debug)]
pub(crate) enum ReadFileRes {
Ok(Bytes),
Skip,
Err,
}

#[derive(Clone, Debug)]
pub(crate) enum NextStep {
Yield(Entry),
NeedRoot,
}

#[derive(Clone, Debug)]
pub(crate) enum RootAction {
PushDir(Bytes),
Yield(Entry),
Skip,
}

#[derive(Clone, Debug)]
pub(crate) enum RootIgnoreJob {
GitExclude { dir: Bytes, base: Bytes, bkind: BaseKind, kind: FileKind },
File { path: Bytes, base: Bytes, bkind: BaseKind, tier: Tier },
}

#[derive(Clone, Debug)]
pub struct Walk {
pub opts: Options,
pub ig: Ignore,
pub(crate) core: WalkCore,
pub root_at: u64,
pub bad: Option<Str>,
pub errors: Vec<Str>,
pub repo: bool,
}

impl Walk {
pub fn new(opts: Options) -> Walk {
Walk { opts, ig: Ignore::empty(), core: new_walk_core(), root_at: 0, bad: None, errors: Vec::new(), repo: false }
}
}

impl Walk {
/// Every path the walk could not read (or truncated at `MAX_DEPTH`), in encounter order.
pub fn all_errors(&self) -> &[Str] {
&self.errors
}
}

pub(crate) fn note_walk_err(bad: &mut Option<Str>, errors: &mut Vec<Str>, path: Str) {
if matches!(bad, None) {
*bad = Some(path.clone());
}
errors.push(path);
}

pub(crate) fn resolve_rel_dir_bytes(base: &[u8], raw: &str, flavor: PathFlavor) -> Bytes {
let wr: WinRoot = win_root_prefix(raw.as_bytes(), flavor);
if !raw.is_empty() && (rt::path::is_sep_in(flavor, raw.as_bytes()[0]) || !matches!(wr.kind, WinRootKind::None)) {
normalize_raw_path(raw.as_bytes(), flavor)
} else {
let joined: Bytes = join_path_bytes_in(base, raw.as_bytes(), flavor);
normalize_raw_path(&joined, flavor)
}
}

pub(crate) fn first_line(text: &str) -> Str {
let mut i: u64 = 0;
while i < text.len() as u64 && text.as_bytes()[i as usize] != 10 {
i = i + 1;
}
if i > 0 && text.as_bytes()[(i - 1) as usize] == 13 {
i = i - 1;
}
Str::from(&text[..i as usize])
}

pub(crate) fn trim_ws(s: &str) -> Str {
let mut lo: u64 = 0;
while lo < s.len() as u64 && is_space_or_tab(s.as_bytes()[lo as usize]) {
lo = lo + 1;
}
let mut hi: u64 = s.len() as u64;
while hi > lo && (is_space_or_tab(s.as_bytes()[(hi - 1) as usize]) || s.as_bytes()[(hi - 1) as usize] == 13) {
hi = hi - 1;
}
Str::from(&s[lo as usize..hi as usize])
}

pub(crate) fn is_space_or_tab(b: u8) -> bool {
b == 32 || b == 9
}

/// Pure resolver for `.git` pointer files: parses `gitdir: <path>` and returns `(gitdir, commondir_path)`.
pub(crate) fn gitfile_paths(repo_dir: &[u8], ptr_text: &str) -> Option<(Bytes, Bytes)> {
let line: Str = trim_ws(&first_line(ptr_text));
if !line.starts_with("gitdir:") {
return None;
}
let target: Str = trim_ws(&line[7..line.len()]);
if target.is_empty() {
return None;
}
let gitdir: Bytes = resolve_rel_dir_bytes(repo_dir, &target, rt::path::host_flavor());
let common_path: Bytes = join_path_bytes(&gitdir, b"commondir");
Some((gitdir, common_path))
}

/// Pure resolver for `<gitdir>/commondir` -> `<excl_root>/info/exclude`.
pub(crate) fn gitfile_exclude_path(gitdir: &[u8], commondir_text: &Option<Str>) -> Bytes {
let excl_root: Bytes = match commondir_text {
Some(cd_text) => {
let cd: Str = trim_ws(&first_line(cd_text));
if !cd.is_empty() {
resolve_rel_dir_bytes(gitdir, &cd, rt::path::host_flavor())
} else {
raw_bytes_from_slice(gitdir)
}
},
None => raw_bytes_from_slice(gitdir),
};
join_path_bytes(&excl_root, b"info/exclude")
}

/// Pure planner for root & ancestor ignore discovery: resolves `repo` status and emits every
/// ancestor `.git/info/exclude`, `.gitignore`, `.ignore`, `.rgignore`, optional `.fdignore`, and
/// root `.git/info/exclude` in outer-to-inner precedence order (fd's `.fdignore` last, on top).
/// `anc_gits` lists discovered ancestor `.git` entries as `(index, kind)` in ascending
/// (innermost-to-outermost) order.
pub(crate) fn plan_root_ignores(dir: &[u8], ancestors: &Vec<RawAncestor>, local_git: Option<FileKind>, anc_gits: &[(u64, FileKind)], policy: GitIgnorePolicy, tool: ToolIgnore, iopts: IgnoreOptions) -> (bool, Vec<RootIgnoreJob>) {
let has_local: bool = matches!(local_git, Some(_));
let nearest_git: Option<(u64, FileKind)> = if !anc_gits.is_empty() {
Some(anc_gits[0])
} else {
None
};
let mut git_root: Option<(u64, FileKind)> = None;
let repo: bool = match policy {
GitIgnorePolicy::Never => false,
GitIgnorePolicy::ForceRepo => {
if !has_local {
git_root = nearest_git;
}
true
},
GitIgnorePolicy::RepoOnly => {
if has_local {
true
} else if matches!(nearest_git, Some(_)) {
git_root = nearest_git;
true
} else {
false
}
},
// `--no-require-git`: git ignore rules apply everywhere, and a local or ancestor `.git`
// does not mask outer `.gitignore` or `.git/info/exclude` rules (matching descent via
// `isolates_nested_git`). Every ancestor exclude and `.gitignore` is enqueued
// outer-to-inner.
GitIgnorePolicy::Always => true,
};
// `ForceRepo` isolates at any real `.git` boundary, but when neither the root nor any ancestor
// has `.git` it still loads ancestor `.gitignore` files outer-to-inner (like walking the parent).
let all_anc_git: bool = repo && (!isolates_nested_git(policy) || (!has_local && matches!(git_root, None)));
let mut jobs: Vec<RootIgnoreJob> = Vec::new();
let mut k: u64 = ancestors.len() as u64;
while k > 0 {
k = k - 1;
if iopts.no_ignore_parent {
continue;
}
let ad = &ancestors[k as usize].dir;
let ap = &ancestors[k as usize].prefix;
let excl_kind: Option<FileKind> = if all_anc_git {
ancestor_git_kind(anc_gits, k)
} else if let Some(gr) = git_root && k == gr.0 {
Some(gr.1)
} else {
None
};
if !iopts.no_ignore_exclude && let Some(gk) = excl_kind {
jobs.push(RootIgnoreJob::GitExclude { dir: raw_bytes_from_slice(ad), base: raw_bytes_from_slice(ap), bkind: BaseKind::Ancestor, kind: gk });
}
let want_gitignore: bool = all_anc_git || matches!(git_root, Some(gr) if k <= gr.0);
if want_gitignore {
jobs.push(RootIgnoreJob::File { path: join_path_bytes(ad, b".gitignore"), base: raw_bytes_from_slice(ap), bkind: BaseKind::Ancestor, tier: Tier::Gitignore });
}
if !iopts.no_ignore_dot {
jobs.push(RootIgnoreJob::File { path: join_path_bytes(ad, b".ignore"), base: raw_bytes_from_slice(ap), bkind: BaseKind::Ancestor, tier: Tier::Ignore });
let (tname, ttier) = tool_file_spec(tool);
jobs.push(RootIgnoreJob::File { path: join_path_bytes(ad, tname), base: raw_bytes_from_slice(ap), bkind: BaseKind::Ancestor, tier: ttier });
}
}
if repo && let Some(gk) = local_git && !iopts.no_ignore_exclude {
jobs.push(RootIgnoreJob::GitExclude { dir: raw_bytes_from_slice(dir), base: Bytes::new(), bkind: BaseKind::UnderRoot, kind: gk });
}
(repo, jobs)
}

pub(crate) fn apply_read_res_opt(ig: &mut Ignore, base: &[u8], bkind: BaseKind, res: &ReadFileRes, tier: Tier, diag_path: &[u8], report_non_utf8: bool, bad: &mut Option<Str>, errors: &mut Vec<Str>) {
match res {
ReadFileRes::Ok(data) => {
let v = data;
let valid: bool = match 'try_11: {
ig.add_tiered_bytes(base, bkind, &(match bytes_to_str(v) { Ok(v) => v, Err(e) => break 'try_11 Err(e) }), tier);
Ok(true)
} { Ok(v) => v, Err(Malformed { .. }) => false, };
if !valid {
if report_non_utf8 {
note_walk_err(bad, errors, lossy_path_bytes(diag_path));
}
ig.add_bytes_tiered_raw(base, bkind, v, tier);
}
},
ReadFileRes::Skip => {},
ReadFileRes::Err => note_walk_err(bad, errors, lossy_path_bytes(diag_path)),
}
}

pub(crate) fn push_walk_frame(core: &mut WalkCore, dir: Bytes, rel: Bytes, slab: Bytes, entries: Vec<RawDirItem>, mark: (u64, u64), depth: u64, prev_repo: bool, prev_git_floor: u64) {
let mut dir_sep: Bytes = dir;
append_trailing_slash_bytes(&mut dir_sep);
let rel_len: u64 = rel.len() as u64;
let mut rel_sep: Bytes = rel;
if rel_len > 0 && rel_sep[(rel_len - 1) as usize] != 47 {
rt::push_byte(&mut rel_sep, 47);
}
core.stack.push(RawFrame { dir_sep, rel_sep, rel_len, slab, entries, at: 0, mark, depth, prev_repo, prev_git_floor });
}

pub(crate) fn classify_root_stat(root: Bytes, st: Stat, max_depth: Option<u64>) -> RootAction {
if matches!(st.kind, FileKind::Dir) {
let descend: bool = match max_depth {
None => true,
Some(md) => md > 0,
};
return if descend {
RootAction::PushDir(root)
} else {
RootAction::Skip
};
}
// An explicit non-regular operand is a file to search or print, never a directory to skip:
// `rg --files /dev/null` answers `/dev/null`, and a FIFO operand is the caller's business.
let name: Bytes = raw_bytes_from_slice(leaf_of_bytes(&root));
RootAction::Yield(Entry { path: rt::OsPath::from_owned_bytes(root), rel: rt::OsPath::new(), name: rt::OsPath::from_owned_bytes(name), kind: st.kind, depth: 0 })
}

/// Whether a dot-entry the hidden filter would otherwise drop survives: a caller whitelist
/// (`-g`, `-t`) or an ignore rule's `!` re-inclusion (`verdict == Some(false)`) beats the hidden
/// filter. This is the single policy shared by `Walk` and `bgrep`'s raw walkers.
#[inline]
pub fn hidden_allowed(whitelisted: bool, verdict: Option<bool>) -> bool {
if whitelisted {
return true;
}
matches!(verdict, Some(false))
}

/// Three-way ignore verdict for `(parent_rel, name)`, falling back to the global gitignore inside
/// a repository. `Some(false)` means a `!` rule re-included the entry (which also un-hides it).
#[inline]
pub(crate) fn core_entry_verdict(ig: &Ignore, global_ig: &Ignore, repo: bool, parent_rel: &[u8], name: &[u8], kind: EntryKind, scratch: &mut EntryScratch) -> Option<bool> {
if ig.has_any_rules() {
if let Some(value) = ignore_verdict_entry(ig, parent_rel, name, kind, scratch, rt::path::host_flavor()) {
return Some(value);
}
}
if !repo || !global_ig.has_any_rules() {
return None;
}
ignore_verdict_entry(global_ig, parent_rel, name, kind, scratch, rt::path::host_flavor())
}

/// Pure byte-oriented DFS step shared by `Walk.next` and `Walk.next_raw`.
pub(crate) fn walk_step_pure(cfg: WalkCfg, excludes: &[Glob], core: &mut WalkCore, ig: &mut Ignore, repo: &mut bool, bad: &mut Option<Str>, errors: &mut Vec<Str>) -> NextStep {
loop {
if core.stack.is_empty() {
return NextStep::NeedRoot;
}
let top: u64 = (core.stack.len() as u64).wrapping_sub(1);
let at: u64 = core.stack[top as usize].at;
if at >= core.stack[top as usize].entries.len() as u64 {
match core.stack.pop().ok_or(NotFound {}) {
Ok(fr) => {
let RawFrame { slab, entries, mark, prev_repo, prev_git_floor, .. } = fr;
*repo = prev_repo;
ig.rewind(mark);
ig.restore_repo(prev_git_floor);
if core.free_slabs.len() < 16 && slab.capacity() <= 65_536 {
core.free_slabs.push(slab);
}
if core.free_entries.len() < 16 && entries.capacity() <= 1024 {
core.free_entries.push(entries);
}
},
Err(NotFound {  }) => {},
}
continue;
}
core.stack[top as usize].at = at.wrapping_add(1);
let item: RawDirItem = core.stack[top as usize].entries[at as usize];
let nst: u64 = item.off as u64;
let name_v = &(&core.stack[top as usize].slab)[nst as usize..nst.wrapping_add(item.len as u64) as usize];
let is_dot: bool = !name_v.is_empty() && name_v[0] == 46;
let is_hidden: bool = is_dot || item.hidden;
let has_excludes: bool = !excludes.is_empty();
let has_ig: bool = !cfg.no_ignore && (ig.has_any_rules() || (*repo && core.global_ig.has_any_rules()));
if is_hidden && !cfg.hidden && !has_excludes && !has_ig {
continue;
}
let is_git: bool = is_dot && name_v.len() == 4 && rt::bytes::eq(name_v, b".git");
let rel_v = &(&core.stack[top as usize].rel_sep)[..core.stack[top as usize].rel_len as usize];
let is_dir: bool = matches!(item.kind, FileKind::Dir);
let kind: EntryKind = if is_dir {
EntryKind::Dir
} else {
EntryKind::File
};
core.scratch.reset();
let mut whitelisted: bool = false;
if has_excludes {
match exclude_verdict_entry(excludes, rel_v, name_v, kind, &mut core.scratch) {
Some(true) => continue,
Some(false) => if !matches!(cfg.tool, ToolIgnore::FdIgnore) {
whitelisted = true;
},
None => {},
}
}
let mut verdict: Option<bool> = None;
if has_ig && (!whitelisted || (is_git && !cfg.enter_git)) {
verdict = core_entry_verdict(ig, &core.global_ig, *repo, rel_v, name_v, kind, &mut core.scratch);
}
if is_git && !cfg.enter_git && !matches!(verdict, Some(false)) {
continue;
}
if is_hidden && !cfg.hidden && !hidden_allowed(whitelisted, verdict) {
continue;
}
if !whitelisted && matches!(verdict, Some(true)) {
continue;
}
let depth: u64 = core.stack[top as usize].depth.wrapping_add(1);
let name: Bytes = raw_bytes_from_slice(name_v);
let child: Bytes = if core.scratch.ready {
rt::clone_vec(&core.scratch.buf)
} else {
join_prefixed_bytes(&core.stack[top as usize].rel_sep, name_v)
};
let path: Bytes = join_prefixed_bytes(&core.stack[top as usize].dir_sep, name_v);
let can_descend: bool = match cfg.max_depth {
None => true,
Some(md) => depth < md,
};
if is_dir && can_descend {
if depth < MAX_DEPTH {
core.pending.push(PendingRawDir { dir: raw_bytes_from_slice_p1(&path), rel: raw_bytes_from_slice_p1(&child), depth });
} else {
let capped: Str = lossy_path_bytes(&path);
note_walk_err(bad, errors, capped);
}
}
return NextStep::Yield(Entry { path: rt::OsPath::from_owned_bytes(path), rel: rt::OsPath::from_owned_bytes(child), name: rt::OsPath::from_owned_bytes(name), kind: item.kind, depth });
}
}

/// Hard ceiling on a single ignore or git-metadata file (4 MiB): prevents OOM on hostile
/// `/dev/zero` symlinks or multi-GiB sparse regular files named `.gitignore` / `.ignore`.
pub(crate) const MAX_IGNORE_FILE_BYTES: u64 = 4_194_304;

/// Outcome of reading an ignore or git-metadata file through `std.sys.Fs`.
#[derive(Clone, Debug)]
pub enum IgnoreRead {
Ok(Bytes),
/// Non-regular file (FIFO, char/block device like `/dev/zero`, socket) or exceeds `MAX_IGNORE_FILE_BYTES`.
Skipped,
Io(IoKind),
}

/// Safely reads an ignore/metadata file over `std.sys.Fs` with an atomic non-blocking open
/// (`OpenHow.ReadNonBlock`), `stat_fd` regular-file check, and `MAX_IGNORE_FILE_BYTES` cap so a
/// FIFO never blocks and `/dev/zero` or a multi-GiB sparse file never OOMs. Falls back to
/// `read_text` / `read_into` on descriptorless test layers (where `open` returns `Invalid`)
/// without adding any extra `stat` probes.
pub fn read_ignore_file_fs(path: &str) -> IgnoreRead {
let opened: Result<Fd, IoKind> = match 'try_13: {
Ok(Ok(match rt::sys::fs::open(path, OpenHow::ReadNonBlock) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }))
} { Ok(v) => v, Err(IoError { kind, .. }) => Err(kind), };
match opened {
Ok(fd) => {
let end_14__ = 'defer_14: {
let fst: Stat = match rt::sys::fs::stat_fd(fd) { Ok(v) => v, Err(IoError { kind, .. }) => break 'defer_14 IgnoreRead::Io(kind), };
if matches!(fst.kind, FileKind::Dir) {
break 'defer_14 IgnoreRead::Io(IoKind::IsDir);
}
if !matches!(fst.kind, FileKind::File) || fst.len > MAX_IGNORE_FILE_BYTES {
break 'defer_14 IgnoreRead::Skipped;
}
let cap: u64 = if fst.len > 0 && fst.len < MAX_IGNORE_FILE_BYTES {
fst.len
} else {
1024
};
let mut buf: Bytes = Bytes::with_capacity(cap as usize);
loop {
let got: u64 = match rt::sys::fs::read_some(fd, &mut buf) { Ok(v) => v, Err(IoError { kind, .. }) => break 'defer_14 IgnoreRead::Io(kind), };
if got == 0 {
break;
}
if buf.len() as u64 > MAX_IGNORE_FILE_BYTES {
break 'defer_14 IgnoreRead::Skipped;
}
}
IgnoreRead::Ok(buf)
};
let _ = rt::sys::fs::close(fd);
end_14__
},
Err(kind) => {
if !matches!(kind, IoKind::Invalid) {
return IgnoreRead::Io(kind);
}
let text_res: Result<Str, Option<IoKind>> = match 'try_16: {
Ok(Ok(match rt::sys::fs::read_text(path) { Ok(v) => v, Err(e) => break 'try_16 Err(e) }))
} { Ok(v) => v, Err(rt::OneOf2::A(IoError { kind: rk, .. })) => Err(Some(rk)), Err(rt::OneOf2::B(Malformed { .. })) => Err(None), };
match text_res {
Ok(s) => {
if s.len() as u64 > MAX_IGNORE_FILE_BYTES {
return IgnoreRead::Skipped;
}
IgnoreRead::Ok(raw_bytes_from_str(&s))
},
Err(Some(rk)) => IgnoreRead::Io(rk),
Err(None) => {
let mut buf: Bytes = Bytes::with_capacity(1024);
match rt::sys::fs::read_into(path, &mut buf) { Ok(()) => {}, Err(IoError { kind: rk, .. }) => return IgnoreRead::Io(rk), };
if buf.len() as u64 > MAX_IGNORE_FILE_BYTES {
return IgnoreRead::Skipped;
}
IgnoreRead::Ok(buf)
},
}
},
}
}

/// Whether an optional ignore file read failure should be skipped silently.
pub(crate) fn ignore_io_skippable(kind: IoKind) -> bool {
matches!(kind, IoKind::NotFound | IoKind::NotDir | IoKind::Denied | IoKind::NotPermitted) || matches!(kind, IoKind::Other(code) if code == libc::ELOOP)
}

/// Reads one optional ignore file according to `dir_policy` for `EISDIR`.
pub(crate) fn fs_read_file_res(path: &[u8], dir_policy: DirIgnorePolicy) -> ReadFileRes {
let Some(s) = decode_utf8_line(path) else {
return ReadFileRes::Skip;
};
match read_ignore_file_fs(&s) {
IgnoreRead::Ok(data) => ReadFileRes::Ok(data),
IgnoreRead::Skipped => ReadFileRes::Skip,
IgnoreRead::Io(kind) => {
if (matches!(dir_policy, DirIgnorePolicy::Quiet) && matches!(kind, IoKind::IsDir)) || ignore_io_skippable(kind) {
ReadFileRes::Skip
} else {
ReadFileRes::Err
}
},
}
}

/// Reads one ignore file at `tier`. `quiet_dir` is the tool's `EISDIR` policy: `ripgrep` walks a
/// *directory* named `.ignore`/`.gitignore`/`.rgignore` without a word, while `fd` reports it.
pub(crate) fn fs_load_file_tier(ig: &mut Ignore, base: &[u8], bkind: BaseKind, path: &[u8], tier: Tier, report_non_utf8: bool, quiet_dir: bool, bad: &mut Option<Str>, errors: &mut Vec<Str>) {
let dir_policy: DirIgnorePolicy = if quiet_dir {
DirIgnorePolicy::Quiet
} else {
DirIgnorePolicy::Report
};
let res = fs_read_file_res(path, dir_policy);
apply_read_res_opt(ig, base, bkind, &res, tier, path, report_non_utf8, bad, errors);
}

pub(crate) fn fs_read_text_quiet(path: &[u8]) -> Option<Str> {
let s: Str = match decode_utf8_line(path) {
Some(value) => value,
None => return None,
};
match read_ignore_file_fs(&s) {
IgnoreRead::Ok(data) => match 'try_17: {
Ok(Some(match bytes_to_str(&data) { Ok(v) => v, Err(e) => break 'try_17 Err(e) }))
} { Ok(v) => v, Err(Malformed { .. }) => None, },
_ => None,
}
}

/// The exclude file the walker reads for `<dir>/.git` of `kind`: `.git/info/exclude` for a
/// repository directory, or for a linked-worktree pointer file the `info/exclude` under the
/// `commondir` it names. The one answer [[fs_load_git_exclude]] and caches that stamp it share.
pub fn git_exclude_path(dir: &[u8], kind: FileKind) -> Option<Bytes> {
let git_path: Bytes = join_path_bytes(dir, b".git");
match kind {
FileKind::Dir => Some(join_path_bytes(&git_path, b"info/exclude")),
FileKind::File => gitfile_exclude_at(dir, &git_path),
FileKind::Symlink => {
let s: Str = match decode_utf8_line(&git_path) {
Some(value) => value,
None => return None,
};
let resolved: Option<(Str, FileKind)> = match 'try_18: {
let target: Str = match rt::sys::fs::resolve(&s) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
Ok(Some({ let item_19__ = (match rt::sys::fs::stat(&target) { Ok(v) => v, Err(e) => break 'try_18 Err(e) }).kind; (target, item_19__) }))
} { Ok(v) => v, Err(IoError { .. }) => None, };
match &resolved {
Some(pair) => {
if matches!(pair.1, FileKind::Dir) {
Some(join_path_bytes(pair.0.as_bytes(), b"info/exclude"))
} else if matches!(pair.1, FileKind::File) {
gitfile_exclude_at(dir, pair.0.as_bytes())
} else {
None
}
},
None => None,
}
},
FileKind::Other => None,
}
}

pub(crate) fn gitfile_exclude_at(repo_dir: &[u8], git_file: &[u8]) -> Option<Bytes> {
let ptr: Str = match fs_read_text_quiet(git_file) {
Some(value) => value,
None => return None,
};
let (gitdir, common_path) = match gitfile_paths(repo_dir, &ptr) {
Some(value) => value,
None => return None,
};
Some(gitfile_exclude_path(&gitdir, &fs_read_text_quiet(&common_path)))
}

pub(crate) fn fs_load_git_exclude(ig: &mut Ignore, dir: &[u8], base: &[u8], bkind: BaseKind, git_kind: FileKind, report_non_utf8: bool, quiet_dir: bool, bad: &mut Option<Str>, errors: &mut Vec<Str>) {
if let Some(excl) = git_exclude_path(dir, git_kind) {
fs_load_file_tier(ig, base, bkind, &excl, Tier::Exclude, report_non_utf8, quiet_dir, bad, errors);
}
}

pub(crate) fn fs_ensure_global_ignore(core: &mut WalkCore, global_ignore: &Option<Str>) {
if core.global_loaded {
return;
}
core.global_loaded = true;
if let Some(p) = global_ignore && !p.is_empty() {
if let Some(raw) = read_bytes_quiet(p) {
core.global_ig.add_bytes_tiered_raw(b"", BaseKind::UnderRoot, &raw, Tier::Global);
}
}
}

pub(crate) fn fs_push_root_ignores(w: &mut Walk, dir: &[u8], local_git: Option<FileKind>) {
let mode: CacheMode = if w.opts.roots.len() > 1 {
CacheMode::Reuse
} else {
CacheMode::Bypass
};
let dir_policy = dir_ignore_policy(w.opts.tool);
{ let tool = w.opts.tool; prepare_ancestor_cache(&mut w.core.anc, mode, tool) };
let canon: Bytes = match decode_utf8_line(dir) {
Some(s) => raw_bytes_from_str(&(match rt::sys::fs::resolve(&s) { Ok(v) => v, Err(IoError { .. }) => rt::path::normalize(&s), })),
None => normalize_raw_path(dir, rt::path::host_flavor()),
};
let ancestors: Vec<RawAncestor> = collect_ancestors_bytes(&canon, rt::path::host_flavor());
let anc_gits: Vec<(u64, FileKind)> = { let policy = w.opts.gitignore; let iopts = w.opts.ignore; find_ancestor_git(&mut w.core.anc, mode, &ancestors, local_git, policy, iopts, |ad| {
let probe = join_path_bytes(ad, b".git");
match decode_utf8_line(&probe) {
Some(ps) => match 'try_20: {
Ok(Some((match rt::sys::fs::stat(&ps) { Ok(v) => v, Err(e) => break 'try_20 Err(e) }).kind))
} { Ok(v) => v, Err(IoError { .. }) => None, },
None => None,
}
}) };
let (is_repo, jobs) = plan_root_ignores(dir, &ancestors, local_git, &anc_gits, w.opts.gitignore, w.opts.tool, w.opts.ignore);
w.repo = is_repo;
let case_mode: CaseMode = if w.opts.ignore.ignore_file_case_insensitive {
CaseMode::Insensitive
} else {
CaseMode::Sensitive
};
w.ig.set_fold(case_mode);
w.core.global_ig.set_fold(case_mode);
if w.repo && !w.opts.ignore.no_ignore_global {
fs_ensure_global_ignore(&mut w.core, &w.opts.global_ignore);
}
{ let tool = w.opts.tool; let iopts = w.opts.ignore; apply_root_ignore_jobs(&mut w.core.anc, mode, &mut w.ig, jobs, tool, iopts, &mut w.bad, &mut w.errors, |gd, kind| match git_exclude_path(gd, kind) {
Some(p) => Some(rt::OsPath::from_owned_bytes(p)),
None => None,
}, |path| fs_read_file_res(path, dir_policy)) }
}

pub(crate) fn fs_walk_push(w: &mut Walk, dir: Bytes, rel: Bytes, depth: u64) {
let Some(ds) = decode_utf8_line(&dir) else {
note_walk_err(&mut w.bad, &mut w.errors, lossy_path_bytes(&dir));
return;
};
if depth > 0 && w.opts.one_file_system && w.core.one_fs {
let cst: Stat = match rt::sys::fs::stat(&ds) { Ok(v) => v, Err(IoError { .. }) => {
note_walk_err(&mut w.bad, &mut w.errors, ds.clone());
return;
}, };
if !matches!(cst.kind, FileKind::Dir) || cst.dev == 0 {
note_walk_err(&mut w.bad, &mut w.errors, ds.clone());
return;
}
if cst.dev != w.core.root_dev {
return;
}
}
let list: Vec<DirEntry> = match rt::sys::fs::list(&ds) { Ok(v) => v, Err(IoError { .. }) => {
note_walk_err(&mut w.bad, &mut w.errors, ds.clone());
return;
}, };
let (mut slab, mut entries) = take_frame_bufs(&mut w.core, 256);
buf_reserve(&mut entries, list.len() as u64);
let mut dm: DirMeta = DirMeta { local_git: None, has_gitignore: false, has_ignore: false, has_rgignore: false, has_fdignore: false };
let scan_ig: bool = !w.opts.no_ignore;
let quiet_dir: bool = tool_quiet_dir(w.opts.tool);
for i in 0u64..list.len() as u64 {
let name = &list[i as usize].name;
let kind: FileKind = list[i as usize].kind;
let hidden: bool = list[i as usize].hidden;
if scan_ig && !name.is_empty() && name.as_bytes()[0] == 46 {
record_dot_entry(name.as_bytes(), kind, &mut dm);
}
let off: u64 = slab.len() as u64;
if off > 0xffff_fffe || name.len() > 0xffff_fffe {
note_walk_err(&mut w.bad, &mut w.errors, lossy_path_bytes(&dir));
return;
}
rt::push_bytes(&mut slab, name.as_bytes());
entries.push(RawDirItem { off: off as u32, len: name.len() as u64 as u32, kind, hidden, ino: 0, meta: BulkMeta { present: false, size: 0, disk: 0, mtime_ns: 0, mode: 0 } });
}
if w.opts.sorted && entries.len() > 1 {
sort_raw_items(&slab, &mut entries);
}
let mark: (u64, u64) = w.ig.mark();
let prev_repo: bool = w.repo;
let mut prev_git_floor: u64 = w.ig.peek_repo();
if scan_ig {
let dv = &dir[..];
let rv = &rel[..];
let report_non_utf8: bool = tool_reports_non_utf8(w.opts.tool, w.opts.ignore);
// Both stacks must know their case policy before their first rule lands: the root stack
// and the shared global gitignore are folded bucket-keyed, and a nested repo can load the
// global file (or `.git/info/exclude`) before `fs_push_root_ignores` ever runs.
let case_mode: CaseMode = if w.opts.ignore.ignore_file_case_insensitive {
CaseMode::Insensitive
} else {
CaseMode::Sensitive
};
w.ig.set_fold(case_mode);
w.core.global_ig.set_fold(case_mode);
if rv.is_empty() {
fs_push_root_ignores(w, dv, dm.local_git);
} else if let Some(gk) = dm.local_git && !matches!(w.opts.gitignore, GitIgnorePolicy::Never) {
w.repo = true;
if isolates_nested_git(w.opts.gitignore) {
prev_git_floor = w.ig.enter_repo();
}
if !w.opts.ignore.no_ignore_global {
fs_ensure_global_ignore(&mut w.core, &w.opts.global_ignore);
}
if !w.opts.ignore.no_ignore_exclude {
fs_load_git_exclude(&mut w.ig, dv, rv, BaseKind::UnderRoot, gk, report_non_utf8, quiet_dir, &mut w.bad, &mut w.errors);
}
}
if dm.has_gitignore && (w.repo || matches!(w.opts.gitignore, GitIgnorePolicy::Always)) {
let p: Bytes = join_path_bytes(dv, b".gitignore");
fs_load_file_tier(&mut w.ig, rv, BaseKind::UnderRoot, &p, Tier::Gitignore, report_non_utf8, quiet_dir, &mut w.bad, &mut w.errors);
}
if dm.has_ignore && !w.opts.ignore.no_ignore_dot {
let p: Bytes = join_path_bytes(dv, b".ignore");
fs_load_file_tier(&mut w.ig, rv, BaseKind::UnderRoot, &p, Tier::Ignore, report_non_utf8, quiet_dir, &mut w.bad, &mut w.errors);
}
if !w.opts.ignore.no_ignore_dot && let Some((tname, ttier)) = tool_present_in(w.opts.tool, dm) {
let p: Bytes = join_path_bytes(dv, tname);
fs_load_file_tier(&mut w.ig, rv, BaseKind::UnderRoot, &p, ttier, report_non_utf8, quiet_dir, &mut w.bad, &mut w.errors);
}
}
push_walk_frame(&mut w.core, dir, rel, slab, entries, mark, depth, prev_repo, prev_git_floor);
}

impl Walk {
/// The next entry in depth-first listing order over `std.sys.Fs`, or `None` when every root is
/// done. Non-UTF-8 roots are recorded in `errors` and skipped, while `std.sys.Fs.list` omits
/// non-UTF-8 child names without recording an error; use `Walk.next_raw` for raw POSIX bytes.
/// Under `one_file_system`, directories whose `stat` fails, reports `Stat.dev == 0`, or is no
/// longer a directory (for example, replaced by a symlink between calls) are recorded in `errors`
/// and not entered.
/// Do not interleave `next` and `next_raw` on the same `Walk`.
pub fn next(&mut self) -> Option<Entry> {
let cfg: WalkCfg = walk_cfg(&self.opts);
if !self.core.pending.is_empty() {
let p: PendingRawDir = self.core.pending.pop().expect("pop of an empty buffer");
fs_walk_push(self, p.dir, p.rel, p.depth);
}
loop {
match walk_step_pure(cfg, &self.opts.excludes, &mut self.core, &mut self.ig, &mut self.repo, &mut self.bad, &mut self.errors) {
NextStep::Yield(entry) => return Some(entry),
NextStep::NeedRoot => {
if self.root_at >= self.opts.roots.len() as u64 {
return None;
}
let root_os: OsPath = self.opts.roots[self.root_at as usize].clone();
self.root_at = self.root_at.wrapping_add(1);
let root: Str = match root_os.to_str() { Ok(v) => v, Err(Malformed { .. }) => {
note_walk_err(&mut self.bad, &mut self.errors, root_os.to_str_lossy());
continue;
}, };
let st: Stat = match root_stat(&root) { Ok(v) => v, Err(IoError { .. }) => {
note_walk_err(&mut self.bad, &mut self.errors, root.clone());
continue;
}, };
self.core.one_fs = self.opts.one_file_system;
self.core.root_dev = if self.core.one_fs {
st.dev
} else {
0
};
match classify_root_stat(root_os.into_bytes(), st, cfg.max_depth) {
RootAction::PushDir(dir) => {
if self.core.one_fs && st.dev == 0 {
note_walk_err(&mut self.bad, &mut self.errors, root.clone());
continue;
}
fs_walk_push(self, dir, Bytes::new(), 0);
},
RootAction::Yield(entry) => return Some(entry),
RootAction::Skip => {},
}
},
}
}
}
}

pub(crate) fn read_bytes_quiet(path: &str) -> Option<Bytes> {
match read_ignore_file_fs(path) {
IgnoreRead::Ok(data) => Some(data),
_ => None,
}
}

/// Resolves the global gitignore file given caller-supplied `HOME` and `XDG_CONFIG_HOME`
/// (`~/.gitconfig` `[core] excludesFile` -> XDG `git/config` `[core] excludesFile` -> XDG `git/ignore`,
/// where XDG is `$XDG_CONFIG_HOME` when non-empty, else `$HOME/.config`).
/// An explicit empty or unexpandable `excludesFile` (such as `~other/...`) returns `.None`
/// without falling back to lower-precedence XDG config or the default ignore path.
pub fn resolve_global_ignore(home: &str, xdg_config_home: &str) -> Option<Str> {
if !home.is_empty() {
if let ExcludesFile::Set(excl) = read_gitconfig_excludes(&rt::path::join(home, ".gitconfig"), home) {
return excl;
}
}
let xdg_dir = if !xdg_config_home.is_empty() {
rt::owned(&xdg_config_home)
} else if !home.is_empty() {
rt::path::join(home, ".config")
} else {
return None;
};
if let ExcludesFile::Set(excl) = read_gitconfig_excludes(&rt::path::join(&xdg_dir, "git/config"), home) {
return excl;
}
Some(rt::path::join(&xdg_dir, "git/ignore"))
}

pub(crate) fn read_gitconfig_excludes(path: &str, home: &str) -> ExcludesFile {
let Some(cfg_raw) = read_bytes_quiet(path) else {
return ExcludesFile::Unset;
};
parse_gitconfig_excludes(&cfg_raw, home)
}

/// Resolves the global gitignore file from the environment, falling back from `HOME` to
/// `USERPROFILE` (for native Windows) before applying `XDG_CONFIG_HOME` and `~/.gitconfig`.
pub fn resolve_global_ignore_env() -> Option<Str> {
let home: Str = match rt::sys::env::var("HOME") {
Some(h) => if !h.is_empty() {
h
} else {
rt::sys::env::var("USERPROFILE").unwrap_or_default()
},
None => rt::sys::env::var("USERPROFILE").unwrap_or_default(),
};
let xdg: Str = rt::sys::env::var("XDG_CONFIG_HOME").unwrap_or_default();
resolve_global_ignore(&home, &xdg)
}

/// Last `[core] excludesFile` assignment in a gitconfig: `.Unset` when absent, `.Set(.None)` when
/// explicitly empty or unexpandable, or `.Set(.Some(path))` when resolved.
#[derive(Clone, Debug)]
pub(crate) enum ExcludesFile {
Unset,
Set(Option<Str>),
}

/// Scans raw gitconfig bytes for the last `[core] excludesFile` assignment, stripping a leading
/// UTF-8 BOM before decoding so non-UTF-8 bytes in unrelated lines or comments do not drop it.
/// Stops and returns the last valid assignment on `std.Malformed`, ignores bare `excludesFile`
/// keys, and skips matched values that are not valid UTF-8.
pub(crate) fn parse_gitconfig_excludes(data: &[u8], home: &str) -> ExcludesFile {
let mut in_core = false;
let mut found: ExcludesFile = ExcludesFile::Unset;
let mut at: u64 = 0;
let mut val_buf: Vec<u8> = Vec::new();
match 'try_23: {
loop {
let Some(item) = (match heme_git::git::next_item(data, &mut at) { Ok(v) => v, Err(e) => break 'try_23 Err(e) }) else {
break;
};
match item {
heme_git::git::Item::Section(sec) => {
in_core = !sec.has_subsection && rt::bytes::eq_ignore_ascii_case(data, sec.from, sec.to, "core");
},
heme_git::git::Item::BareKey { .. } => {},
heme_git::git::Item::Key { from, to } => {
if in_core && rt::bytes::eq_ignore_ascii_case(data, from, to, "excludesfile") {
match heme_git::git::scan_value_into(data, &mut at, &mut val_buf) { Ok(v) => v, Err(e) => break 'try_23 Err(e) };
if let Some(val) = decode_utf8_line(&val_buf) {
found = ExcludesFile::Set(expand_tilde(&val, home, rt::path::host_flavor()));
}
} else {
match heme_git::git::skip_value(data, &mut at) { Ok(v) => v, Err(e) => break 'try_23 Err(e) };
}
},
}
}
Ok(())
} { Ok(()) => {}, Err(Malformed { .. }) => return found, };
found
}

pub(crate) fn expand_tilde(path: &str, home: &str, flavor: PathFlavor) -> Option<Str> {
if path.is_empty() {
return None;
}
if path.as_bytes()[0] != 126 {
return Some(rt::owned(&path));
}
if home.is_empty() {
return None;
}
if path.len() == 1 {
return Some(rt::owned(&home));
}
if !rt::path::is_sep_in(flavor, path.as_bytes()[1]) {
return None;
}
let mut k: u64 = 2;
while k < path.len() as u64 && rt::path::is_sep_in(flavor, path.as_bytes()[k as usize]) {
k += 1;
}
if k == path.len() as u64 {
return Some(rt::owned(&home));
}
Some(rt::path::join(home, &Str::from(&path[k as usize..path.len()])))
}

/// The metadata of an explicit root, following one symlink (macOS `/tmp` is a link).
pub fn root_stat(root: &str) -> Result<Stat, IoError> {
let st: Stat = rt::sys::fs::stat(root)?;
if !matches!(st.kind, FileKind::Symlink) {
return Ok(st);
}
rt::sys::fs::stat(&rt::sys::fs::resolve(root)?)
}
