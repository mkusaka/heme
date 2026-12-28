//! `apps/bgrep/walk/ignore.blood`.
use crate::*;

/// Whether walked paths strip a leading `./` emitted by an implicit `.` root.
#[derive(Clone, Copy, Debug)]
pub enum RootPrefix {
Keep,
StripDot,
}

#[derive(Clone, Copy, Debug)]
pub struct ListCfg {
pub has_excludes: bool,
pub sort_entries: bool,
}

/// Device + inode pair for `-L` / `--follow` ancestor symlink-loop detection.
#[derive(Clone, Copy, Debug)]
pub struct DevIno {
pub dev: u64,
pub ino: u64,
}

#[inline]
pub fn dir_dev_ino(dir: &DirFd) -> Option<DevIno> {
match 'try_1: {
let st: CStat = match dir.borrow().fstat() { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(Some(DevIno { dev: rt::sys::stat_dev(st), ino: rt::sys::stat_ino(st) }))
} { Ok(v) => v, Err(Errno { .. }) => None, }
}

/// Whether `--one-file-system` (`rg -x`) makes `names[off..off + len]` a mount boundary: a
/// child directory whose `st_dev` differs from its parent's is never descended into.
/// Comparing a child with its own parent is the same skip `rg` makes against the walk root,
/// because a walk that never enters a crossing subdirectory can never reach anything below it.
/// `-L` stats the link's target (the directory the walk would enter); every other entry is
/// already a real directory. An unreadable child is not skipped here: opening it reports the error.
pub fn one_fs_crosses(opts: &Options, dir: &DirFd, names: &Bytes, off: u64, len: u64) -> bool {
if !opts.one_file_system {
return false;
}
let mut parent_dev: u64 = 0;
if let Some(id) = dir_dev_ino(dir) {
parent_dev = id.dev;
} else {
return false;
}
let flags: i32 = if opts.follow {
0
} else {
rt::os::AT_SYMLINK_NOFOLLOW
};
let mut st: CStat = rt::sys::zero_stat();
match dir.fstatat_in(names, off, len, &mut st, flags) { Ok(()) => {}, Err(Errno { .. }) => return false, };
rt::sys::stat_dev(st) != parent_dev
}

#[inline]
pub fn clone_dev_inos(anc: &[DevIno]) -> Vec<DevIno> {
if anc.is_empty() {
return Vec::new();
}
let mut out: Vec<DevIno> = Vec::with_capacity(anc.len());
for &a in anc.iter() {
out.push(a);
}
out
}

#[inline]
pub fn ancestors_contain(anc: &[DevIno], id: DevIno) -> bool {
for &a in anc.iter() {
if a.dev == id.dev && a.ino == id.ino {
return true;
}
}
false
}

#[inline]
pub fn can_descend_depth(opts: &Options, cur_depth: u64) -> bool {
match opts.max_depth {
Some(md) => cur_depth + 1 < md,
None => true,
}
}

#[inline]
pub fn gitignore_policy(opts: &Options) -> heme_walk::GitIgnorePolicy {
if opts.no_ignore_vcs {
heme_walk::GitIgnorePolicy::Never
} else if opts.no_require_git {
heme_walk::GitIgnorePolicy::Always
} else {
heme_walk::GitIgnorePolicy::RepoOnly
}
}

/// Whether the walk treats the root as inside a git repository (`--no-require-git` forces it,
/// so `.gitignore` rules apply outside a repo just like `rg --no-require-git`).
/// Translates `bgrep`'s per-source ignore switches into `pkg/walk`'s [[walk.IgnoreOptions]], so
/// every walker (`seq_walk`, `par_walk`, `unsorted_walk`, `--files`, `--sort modified`) reads
/// .ignore/.rgignore, .git/info/exclude, the global gitignore, and --ignore-file rules the way
/// `rg` does. One conversion states each flag once for all walk paths.
pub fn ignore_opts(opts: &Options) -> heme_walk::IgnoreOptions {
heme_walk::IgnoreOptions { no_ignore_dot: opts.no_ignore_dot, no_ignore_global: opts.no_ignore_global, no_ignore_exclude: opts.no_ignore_exclude, no_ignore_files: opts.no_ignore_files, ignore_file_case_insensitive: opts.ignore_file_case_insensitive, no_ignore_parent: false, report_non_utf8: false }
}

#[inline]
pub fn ignore_in_repo(opts: &Options, root_in_repo: bool) -> bool {
root_in_repo || (opts.no_require_git && !opts.no_ignore_vcs)
}

/// An empty root ignore state that still carries the `--ignore-file` switches: rules named by
/// `--ignore-file` outlive `--no-ignore` and `--no-ignore-parent` (only `--no-ignore-files`
/// drops them), and they keep `--ignore-file-case-insensitive`.
pub fn empty_root_ignore(opts: &Options) -> heme_walk::RootIgnore {
heme_walk::RootIgnore { root: heme_walk::Ignore::empty(), global: heme_walk::Ignore::empty(), custom: heme_walk::Ignore::empty(), in_repo: false, custom_on: !opts.no_ignore_files, custom_fold: opts.ignore_file_case_insensitive }
}

/// Builds a root's ignore state, honouring `--no-ignore-parent` by keeping only the root
/// directory's own rules (the ancestor half lives in the discarded `RootIgnore.root`).
pub fn build_root_ignore_scoped(root_path: &[u8], root_dir: &DirFd, dots: heme_walk::DirMeta, global_ignore: &Option<Str>, opts: &Options, errors: &mut Vec<Str>) -> heme_walk::RootIgnore {
if opts.no_ignore {
return empty_root_ignore(opts);
}
let full: heme_walk::RootIgnore = heme_walk::build_root_ignore_options(root_path, root_dir, dots, gitignore_policy(opts), global_ignore, ignore_opts(opts), errors);
if !opts.no_ignore_parent {
return full;
}
heme_walk::RootIgnore { root: heme_walk::Ignore::empty(), global: full.global, custom: full.custom, in_repo: full.in_repo, custom_on: full.custom_on, custom_fold: full.custom_fold }
}

/// The root `DirIgnore`: under `--no-ignore-parent` it carries the root directory's own ignore
/// rules (loaded here instead of from the discarded ancestor chain), else it starts empty.
pub fn root_dir_ignore(root_dir: &DirFd, root_path: &[u8], dots: heme_walk::DirMeta, opts: &Options, in_repo: bool, errors: &mut Vec<Str>) -> heme_walk::DirIgnore {
let mut dig: heme_walk::DirIgnore = heme_walk::DirIgnore::root(in_repo);
if opts.no_ignore || !opts.no_ignore_parent {
return dig;
}
let _ = dig.extend_in_dir_options(root_dir, root_path, b"", dots, gitignore_policy(opts), ignore_opts(opts), errors);
dig
}

/// Returns `true` if the walked entry `names[off..off+len]` strictly exceeds `--max-filesize`.
#[inline]
pub fn file_exceeds_max_size(dir: &DirFd, names: &Bytes, off: u64, len: u64, opts: &Options) -> bool {
let max_sz: u64 = match opts.max_filesize {
Some(v) => v,
None => return false,
};
let mut st: CStat = rt::sys::zero_stat();
let flags: i32 = if opts.follow {
0
} else {
rt::os::AT_SYMLINK_NOFOLLOW
};
let ok: bool = match 'try_4: {
match dir.fstatat_in(names, off, len, &mut st, flags) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if !ok {
return false;
}
let sz: i64 = rt::sys::stat_size(st);
sz > 0 && sz as u64 > max_sz
}

/// Returns the `errno` for a broken symlink encountered under `-L` / `--follow`.
pub fn broken_symlink_errno(dir: &DirFd, names: &Bytes, off: u64, len: u64) -> i32 {
let mut st: CStat = rt::sys::zero_stat();
match 'try_5: {
match dir.fstatat_in(names, off, len, &mut st, 0) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
Ok(libc::ENOENT)
} { Ok(v) => v, Err(Errno { code }) => code, }
}

/// Formats a symlink loop warning message matching `rg -L`.
pub fn fmt_loop_msg(path: &[u8]) -> Str {
let p: Str = path_lossy(path);
rt::text(&[&"hgrep: File system loop found: ", &p, &" points to an ancestor"])
}

/// Formats a walk error (preserving pre-formatted `bgrep: ...` diagnostics).
pub fn fmt_walk_err(bad: &str) -> Str {
if bad.starts_with("hgrep: ") {
rt::owned(&bad)
} else {
rt::text(&[&"hgrep: ", &bad, &": could not be read"])
}
}

/// Resolves raw unreadable ignore-file paths reported by `pkg/walk` into OS `errno` messages.
pub fn resolve_walk_errors(errs: &mut Vec<Str>) {
for err in errs.iter_mut() {
let bad = &*err;
if !bad.starts_with("hgrep: ") {
match rt::os::open(bad, rt::os::O_RDONLY, 0) {
Ok(fd) => rt::os::close_quiet(fd),
Err(Errno { code }) => {
*err = fmt_errno_msg(bad.as_bytes(), code);
},
}
}
}
}

/// Loads extra `--ignore-file` paths into `root_ig.custom` in CLI order. `root_prefix` is the
/// walked root's path relative to the cwd (empty for `.` or the cwd itself, via
/// [[glob_prefix_for]]), so a leading `/` pattern anchors where `ripgrep` anchors it: for
/// `--ignore-file ig sub`, `/sub/x.txt` matches and `/x.txt` does not.
pub fn load_custom_ignore_files(root_ig: &mut heme_walk::RootIgnore, opts: &Options, root_prefix: &str) {
if opts.no_ignore_files || (opts.ignore_files.is_empty() && opts.raw_ignore_files.is_empty()) {
return;
}
let use_raw: bool = opts.raw_ignore_files.len() == opts.ignore_files.len();
let count: u64 = if use_raw {
opts.raw_ignore_files.len() as u64
} else {
opts.ignore_files.len() as u64
};
for idx in 0..count {
let os_p: OsPath = if use_raw {
opts.raw_ignore_files[idx as usize].clone()
} else {
rt::OsPath::from_str(&opts.ignore_files[idx as usize])
};
let res: Result<Option<Bytes>, i32> = match 'try_8: {
Ok(Ok(match heme_walk::read_ignore_path_bytes(os_p.view_of()) { Ok(v) => v, Err(e) => break 'try_8 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match &res {
Ok(Some(data)) => root_ig.add_custom_ignore_bytes(root_prefix.as_bytes(), data),
Ok(None) => {},
Err(code) => if !opts.no_messages {
rt::sys::stdio::eprintln(&fmt_errno_msg(os_p.display_safe().as_bytes(), *code));
},
}
}
}

/// Canonical path separator byte under `flavor` (`'/'` on POSIX, `'\\'` on Windows).
#[inline]
pub fn path_sep_for(flavor: PathFlavor) -> u8 {
match flavor {
PathFlavor::Posix => b'/',
PathFlavor::Windows => b'\\',
}
}

/// Whether appending a child segment onto `prefix` requires inserting a separator under `flavor`:
/// skips empty strings, bare Windows drive prefixes (`C:`), and existing trailing separators.
#[inline]
pub fn needs_path_sep_in(flavor: PathFlavor, prefix: &[u8]) -> bool {
let n: u64 = prefix.len() as u64;
if n == 0 {
return false;
}
if matches!(flavor, PathFlavor::Windows) && n == 2 && prefix[0].is_ascii_alphabetic() && prefix[1] == b':' {
return false;
}
!rt::path::is_sep_in(flavor, prefix[(n - 1) as usize])
}

/// NUL-terminated copy of raw path bytes, for the descriptor-relative walkers.
pub fn make_cstr_bytes(s: &[u8]) -> Bytes {
let mut out: Bytes = Bytes::with_capacity(s.len() + 1);
rt::push_bytes(&mut out, s);
rt::push_byte(&mut out, 0);
out
}

/// Owned copy of raw path bytes (`std.bytes.Bytes` from a borrowed slice).
pub fn path_bytes(b: &[u8]) -> Bytes {
let mut out: Bytes = Bytes::with_capacity(b.len());
rt::push_bytes(&mut out, b);
out
}

/// \`p\` as diagnostic text: paths themselves stay bytes end to end, so only messages decode.
pub fn path_lossy(p: &[u8]) -> Str {
rt::text::from_utf8_lossy(p)
}

/// Lexicographic byte order, the order \`rg --sort path\` and path tie-breaks use.
pub fn path_cmp(a: &[u8], b: &[u8]) -> Ordering {
let n: u64 = if a.len() < b.len() {
a.len() as u64
} else {
b.len() as u64
};
let mut i: u64 = 0;
while i < n {
let x: u8 = a[i as usize];
let y: u8 = b[i as usize];
if x != y {
return if x < y {
Ordering::Less
} else {
Ordering::Greater
};
}
i += 1;
}
(a.len() as u64).cmp(&(b.len() as u64))
}

/// Appends \`source\` to \`out\`, rewriting every \`from\` byte to \`to\`: a byte splice that never
/// decodes UTF-8, so a name like \`a\xffb\` crosses over with its raw 0xFF intact.
pub(crate) fn push_replaced(out: &mut Bytes, source: &[u8], from: u8, to: u8) {
let mut run_start: u64 = 0;
for i in 0..source.len() as u64 {
if source[i as usize] == from {
if i > run_start {
rt::push_bytes(out, &source[run_start as usize..i as usize]);
}
rt::push_byte(out, to);
run_start = i + 1;
}
}
if run_start < source.len() as u64 {
rt::push_bytes(out, &source[run_start as usize..source.len()]);
}
}

pub fn join_rel_bytes_in(flavor: PathFlavor, parent: &[u8], leaf: &[u8]) -> Bytes {
if parent.is_empty() {
return path_bytes(leaf);
}
if leaf.is_empty() {
return path_bytes(parent);
}
let need_sep: bool = needs_path_sep_in(flavor, parent);
let mut out: Bytes = Bytes::with_capacity((parent.len() as u64 + leaf.len() as u64 + (if need_sep {
1
} else {
0
})) as usize);
rt::push_bytes(&mut out, parent);
if need_sep {
rt::push_byte(&mut out, path_sep_for(flavor));
}
rt::push_bytes(&mut out, leaf);
out
}

pub fn join_rel_bytes(parent: &[u8], leaf: &[u8]) -> Bytes {
join_rel_bytes_in(rt::path::host_flavor(), parent, leaf)
}

pub(crate) fn join_rel_paths_in(flavor: PathFlavor, parent: &[u8], leaf: &[u8]) -> Str {
let b: Bytes = join_rel_bytes_in(flavor, parent, leaf);
path_lossy(&b)
}

pub fn join_root_rel_bytes_in(flavor: PathFlavor, root: &[u8], rel: &[u8]) -> Bytes {
if rel.is_empty() {
return path_bytes(root);
}
if root.is_empty() {
return path_bytes(rel);
}
let need_sep: bool = needs_path_sep_in(flavor, root);
let mut out: Bytes = Bytes::with_capacity((root.len() as u64 + rel.len() as u64 + (if need_sep {
1
} else {
0
})) as usize);
rt::push_bytes(&mut out, root);
if need_sep {
rt::push_byte(&mut out, path_sep_for(flavor));
}
rt::push_bytes(&mut out, rel);
out
}

pub fn join_root_rel_bytes(root: &[u8], rel: &[u8]) -> Bytes {
join_root_rel_bytes_in(rt::path::host_flavor(), root, rel)
}

pub fn join_root_rel_in(flavor: PathFlavor, root: &[u8], rel: &[u8]) -> Str {
let b: Bytes = join_root_rel_bytes_in(flavor, root, rel);
path_lossy(&b)
}

pub fn join_root_rel(root: &[u8], rel: &[u8]) -> Str {
join_root_rel_in(rt::path::host_flavor(), root, rel)
}

pub fn make_shown_prefix_bytes_in(root: &[u8], prefix_mode: RootPrefix, flavor: PathFlavor) -> Bytes {
if matches!(prefix_mode, RootPrefix::StripDot) && rt::bytes::eq(root, b".") {
return Bytes::new();
}
if !needs_path_sep_in(flavor, root) {
return path_bytes(root);
}
let mut out: Bytes = Bytes::with_capacity(root.len() + 1);
rt::push_bytes(&mut out, root);
rt::push_byte(&mut out, path_sep_for(flavor));
out
}

#[inline]
pub fn make_shown_prefix_bytes(root: &[u8], prefix_mode: RootPrefix) -> Bytes {
make_shown_prefix_bytes_in(root, prefix_mode, rt::path::host_flavor())
}

pub fn format_shown_leaf_bytes_in(shown_prefix: &[u8], parent_rel: &[u8], leaf: &[u8], need_path: bool, flavor: PathFlavor) -> Bytes {
if !need_path {
return Bytes::new();
}
let sep: u8 = path_sep_for(flavor);
let mut out: Bytes = Bytes::with_capacity(shown_prefix.len() + parent_rel.len() + leaf.len() + 1);
rt::push_bytes(&mut out, shown_prefix);
if !parent_rel.is_empty() {
if matches!(flavor, PathFlavor::Windows) {
push_replaced(&mut out, parent_rel, b'/', sep);
} else {
rt::push_bytes(&mut out, parent_rel);
}
if needs_path_sep_in(flavor, parent_rel) {
rt::push_byte(&mut out, sep);
}
}
rt::push_bytes(&mut out, leaf);
out
}

#[inline]
pub fn format_shown_leaf(shown_prefix: &[u8], parent_rel: &[u8], leaf: &[u8], need_path: bool) -> Bytes {
format_shown_leaf_bytes_in(shown_prefix, parent_rel, leaf, need_path, rt::path::host_flavor())
}

/// Formats the directory prefix of a shown path (`shown_prefix + parent_rel + sep`) into reusable
/// `out` so each leaf in the same directory only truncates and appends its own filename.
pub fn format_shown_dir_into(out: &mut Bytes, shown_prefix: &[u8], parent_rel: &[u8]) {
let flavor: PathFlavor = rt::path::host_flavor();
let sep: u8 = path_sep_for(flavor);
out.clear();
rt::push_bytes(out, shown_prefix);
if !parent_rel.is_empty() {
if matches!(flavor, PathFlavor::Windows) {
push_replaced(out, parent_rel, b'/', sep);
} else {
rt::push_bytes(out, parent_rel);
}
if needs_path_sep_in(flavor, parent_rel) {
rt::push_byte(out, sep);
}
}
}

pub(crate) fn current_cwd() -> Option<Str> {
match rt::sys::cwd() {
Ok(dir) => Some(dir),
Err(_) => None,
}
}

#[inline]
pub(crate) fn is_win_tail_sep(verbatim: bool, b: u8) -> bool {
if verbatim {
b == b'\\'
} else {
rt::path::is_sep_in(PathFlavor::Windows, b)
}
}

#[inline]
pub(crate) fn win_trim_floor(p: WinPrefix) -> u64 {
match p.kind {
WinPrefixKind::DriveAbs | WinPrefixKind::VerbatimDrive | WinPrefixKind::Rooted => p.root_end,
WinPrefixKind::Unc | WinPrefixKind::VerbatimUnc | WinPrefixKind::Verbatim | WinPrefixKind::Device | WinPrefixKind::DriveRel => p.prefix_end,
WinPrefixKind::Relative => 0,
}
}

pub(crate) fn win_ci_eq_range(a: &str, alo: u64, ahi: u64, b: &str, blo: u64, bhi: u64, fold_seps: bool) -> bool {
let n: u64 = ahi - alo;
if n != bhi - blo {
return false;
}
for i in 0..n {
let ca: u8 = a.as_bytes()[(alo + i) as usize];
let cb: u8 = b.as_bytes()[(blo + i) as usize];
if fold_seps && rt::path::is_sep_in(PathFlavor::Windows, ca) && rt::path::is_sep_in(PathFlavor::Windows, cb) {
continue;
}
if ca.to_ascii_uppercase() != cb.to_ascii_uppercase() {
return false;
}
}
true
}

pub(crate) fn win_same_volume(s: &str, sp: WinPrefix, c: &str, cp: WinPrefix) -> bool {
match sp.kind {
WinPrefixKind::DriveAbs | WinPrefixKind::VerbatimDrive => match cp.kind {
WinPrefixKind::DriveAbs | WinPrefixKind::VerbatimDrive => sp.drive == cp.drive,
_ => false,
},
WinPrefixKind::Unc => match cp.kind {
WinPrefixKind::Unc => win_ci_eq_range(s, 2, sp.prefix_end, c, 2, cp.prefix_end, true),
WinPrefixKind::VerbatimUnc => win_ci_eq_range(s, 2, sp.prefix_end, c, 8, cp.prefix_end, true),
_ => false,
},
WinPrefixKind::VerbatimUnc => match cp.kind {
WinPrefixKind::VerbatimUnc => win_ci_eq_range(s, 8, sp.prefix_end, c, 8, cp.prefix_end, false),
WinPrefixKind::Unc => win_ci_eq_range(s, 8, sp.prefix_end, c, 2, cp.prefix_end, true),
_ => false,
},
WinPrefixKind::Rooted => matches!(cp.kind, WinPrefixKind::Rooted),
WinPrefixKind::Verbatim => matches!(cp.kind, WinPrefixKind::Verbatim) && win_ci_eq_range(s, 4, sp.prefix_end, c, 4, cp.prefix_end, false),
WinPrefixKind::Device => matches!(cp.kind, WinPrefixKind::Device) && win_ci_eq_range(s, 2, sp.prefix_end, c, 2, cp.prefix_end, true),
WinPrefixKind::Relative | WinPrefixKind::DriveRel => false,
}
}

pub(crate) fn win_strip_tail_prefix(s: &str, s_lo: u64, s_hi: u64, s_verb: bool, c: &str, c_lo: u64, c_hi: u64, c_verb: bool) -> Option<u64> {
if c_lo >= c_hi {
return Some(s_lo);
}
let mut si: u64 = s_lo;
let mut ci: u64 = c_lo;
while ci < c_hi {
if si >= s_hi {
return None;
}
let c_start: u64 = ci;
while ci < c_hi && !is_win_tail_sep(c_verb, c.as_bytes()[ci as usize]) {
ci += 1;
}
let s_start: u64 = si;
while si < s_hi && !is_win_tail_sep(s_verb, s.as_bytes()[si as usize]) {
si += 1;
}
let clen: u64 = ci - c_start;
let slen: u64 = si - s_start;
if clen != slen {
return None;
}
for k in 0..clen {
if s.as_bytes()[(s_start + k) as usize].to_ascii_uppercase() != c.as_bytes()[(c_start + k) as usize].to_ascii_uppercase() {
return None;
}
}
while ci < c_hi && is_win_tail_sep(c_verb, c.as_bytes()[ci as usize]) {
ci += 1;
}
while si < s_hi && is_win_tail_sep(s_verb, s.as_bytes()[si as usize]) {
si += 1;
}
}
Some(si)
}

/// Converts a Windows relative slice `s[lo..hi]` into `'/'`-separated form for `BaseKind.Ancestor`
/// and glob matching, collapsing any repeated separator runs.
pub(crate) fn win_rel_to_posix(s: &str, lo: u64, hi: u64) -> Str {
if hi <= lo {
return Str::new();
}
let mut out: Str = Str::with_capacity((hi - lo) as usize);
let mut run_start: u64 = lo;
let mut i: u64 = lo;
while i < hi {
if !rt::path::is_sep_in(PathFlavor::Windows, s.as_bytes()[i as usize]) {
i += 1;
continue;
}
if i > run_start {
out.push_str(&s[run_start as usize..i as usize]);
}
while i < hi && rt::path::is_sep_in(PathFlavor::Windows, s.as_bytes()[i as usize]) {
i += 1;
}
rt::text::push_byte(&mut out, b'/');
run_start = i;
}
if run_start < hi {
out.push_str(&s[run_start as usize..hi as usize]);
}
out
}

/// Rewrites `'\\'` to `'/'` across `s[0..hi]` without collapsing leading UNC `//`.
pub(crate) fn win_slashed_prefix(s: &str, hi: u64) -> Str {
let mut out: Str = Str::with_capacity(hi as usize);
let mut run_start: u64 = 0;
for i in 0..hi {
if s.as_bytes()[i as usize] == b'\\' {
if i > run_start {
out.push_str(&s[run_start as usize..i as usize]);
}
rt::text::push_byte(&mut out, b'/');
run_start = i + 1;
}
}
if run_start < hi {
out.push_str(&s[run_start as usize..hi as usize]);
}
out
}

/// Computes the cwd-relative glob / `--ignore-file` anchor prefix for `shown_prefix` under `flavor`.
/// Under `PathFlavor.Windows`, drive letters and UNC volume names compare ASCII case-insensitively,
/// `'/'` and `'\\'` match interchangeably, `./` and `.\` runs are stripped, and output is
/// `'/'`-separated so `BaseKind.Ancestor` rules match exact gitignore syntax. Under
/// `PathFlavor.Posix`, literal `'\\'` bytes in filenames are preserved untouched.
pub fn glob_prefix_with_cwd_in(shown_prefix: &str, cwd: &str, flavor: PathFlavor) -> Str {
match flavor {
PathFlavor::Posix => {
if rt::path::is_abs_in(PathFlavor::Posix, shown_prefix) {
let mut shi: u64 = shown_prefix.len() as u64;
while shi > 1 && shown_prefix.as_bytes()[(shi - 1) as usize] == b'/' {
shi -= 1;
}
let s = &shown_prefix[..shi as usize];
if rt::path::is_abs_in(PathFlavor::Posix, cwd) {
let mut chi: u64 = cwd.len() as u64;
while chi > 1 && cwd.as_bytes()[(chi - 1) as usize] == b'/' {
chi -= 1;
}
let c = &cwd[..chi as usize];
if s == c {
return Str::new();
}
if c == "/" {
let mut rlo: u64 = 1;
while rlo < s.len() as u64 && s.as_bytes()[rlo as usize] == b'/' {
rlo += 1;
}
return if rlo < s.len() as u64 {
Str::from(&s[rlo as usize..s.len()])
} else {
Str::new()
};
}
if s.len() > c.len() && s.starts_with(c) && s.as_bytes()[c.len()] == b'/' {
let mut rlo: u64 = c.len() as u64 + 1;
while rlo < s.len() as u64 && s.as_bytes()[rlo as usize] == b'/' {
rlo += 1;
}
return if rlo < s.len() as u64 {
Str::from(&s[rlo as usize..s.len()])
} else {
Str::new()
};
}
}
return rt::owned(&s);
}
let mut lo: u64 = 0;
while lo + 2 <= shown_prefix.len() as u64 && shown_prefix.as_bytes()[lo as usize] == b'.' && shown_prefix.as_bytes()[(lo + 1) as usize] == b'/' {
lo += 2;
while lo < shown_prefix.len() as u64 && shown_prefix.as_bytes()[lo as usize] == b'/' {
lo += 1;
}
}
let mut hi: u64 = shown_prefix.len() as u64;
while hi > lo && shown_prefix.as_bytes()[(hi - 1) as usize] == b'/' {
hi -= 1;
}
if hi <= lo || (hi - lo == 1 && shown_prefix.as_bytes()[lo as usize] == b'.') {
Str::new()
} else {
Str::from(&shown_prefix[lo as usize..hi as usize])
}
},
PathFlavor::Windows => {
let sp: WinPrefix = rt::path::parse_win_prefix(shown_prefix.as_bytes());
if rt::path::is_abs_in(PathFlavor::Windows, shown_prefix) {
let s_verb: bool = rt::path::win_kind_seps_literal(sp.kind);
let s_floor: u64 = win_trim_floor(sp);
let mut shi: u64 = shown_prefix.len() as u64;
while shi > s_floor && is_win_tail_sep(s_verb, shown_prefix.as_bytes()[(shi - 1) as usize]) {
shi -= 1;
}
if rt::path::is_abs_in(PathFlavor::Windows, cwd) {
let cp: WinPrefix = rt::path::parse_win_prefix(cwd.as_bytes());
if win_same_volume(shown_prefix, sp, cwd, cp) {
let c_verb: bool = rt::path::win_kind_seps_literal(cp.kind);
let c_floor: u64 = win_trim_floor(cp);
let mut chi: u64 = cwd.len() as u64;
while chi > c_floor && is_win_tail_sep(c_verb, cwd.as_bytes()[(chi - 1) as usize]) {
chi -= 1;
}
let mut s_lo: u64 = sp.root_end;
while s_lo < shi && is_win_tail_sep(s_verb, shown_prefix.as_bytes()[s_lo as usize]) {
s_lo += 1;
}
let mut c_lo: u64 = cp.root_end;
while c_lo < chi && is_win_tail_sep(c_verb, cwd.as_bytes()[c_lo as usize]) {
c_lo += 1;
}
if let Some(rem_lo) = win_strip_tail_prefix(shown_prefix, s_lo, shi, s_verb, cwd, c_lo, chi, c_verb) {
return win_rel_to_posix(shown_prefix, rem_lo, shi);
}
}
}
return win_slashed_prefix(shown_prefix, shi);
}
if matches!(sp.kind, WinPrefixKind::DriveRel) {
let mut hi: u64 = shown_prefix.len() as u64;
while hi > 2 && rt::path::is_sep_in(PathFlavor::Windows, shown_prefix.as_bytes()[(hi - 1) as usize]) {
hi -= 1;
}
if hi <= 2 {
return Str::from(&shown_prefix[..hi as usize]);
}
let mut out: Str = Str::with_capacity(hi as usize);
out.push_str(&shown_prefix[..2]);
out.push_str(&win_rel_to_posix(shown_prefix, 2, hi));
return out;
}
let mut lo: u64 = 0;
while lo + 2 <= shown_prefix.len() as u64 && shown_prefix.as_bytes()[lo as usize] == b'.' && rt::path::is_sep_in(PathFlavor::Windows, shown_prefix.as_bytes()[(lo + 1) as usize]) {
lo += 2;
while lo < shown_prefix.len() as u64 && rt::path::is_sep_in(PathFlavor::Windows, shown_prefix.as_bytes()[lo as usize]) {
lo += 1;
}
}
let mut hi: u64 = shown_prefix.len() as u64;
while hi > lo && rt::path::is_sep_in(PathFlavor::Windows, shown_prefix.as_bytes()[(hi - 1) as usize]) {
hi -= 1;
}
if hi <= lo || (hi - lo == 1 && shown_prefix.as_bytes()[lo as usize] == b'.') {
Str::new()
} else {
win_rel_to_posix(shown_prefix, lo, hi)
}
},
}
}

pub fn glob_prefix_with_cwd(shown_prefix: &str, cwd: &str) -> Str {
glob_prefix_with_cwd_in(shown_prefix, cwd, rt::path::host_flavor())
}

pub fn glob_prefix_for(shown_prefix: &str) -> Str {
let flavor: PathFlavor = rt::path::host_flavor();
let cwd_own__;
let cwd: &str = if rt::path::is_abs_in(flavor, shown_prefix) {
cwd_own__ = current_cwd().unwrap_or_default();
&*cwd_own__
} else {
""
};
glob_prefix_with_cwd_in(shown_prefix, cwd, flavor)
}

/// Byte-exact twin of [[glob_prefix_with_cwd_in]]: preserves arbitrary POSIX directory bytes
/// without `U+FFFD` replacement so `-g` globs never alias non-UTF-8 directories to `U+FFFD` siblings.
pub fn glob_prefix_bytes_with_cwd_in(shown_prefix: &[u8], cwd: &[u8], flavor: PathFlavor) -> Bytes {
match flavor {
PathFlavor::Posix => {
if !shown_prefix.is_empty() && shown_prefix[0] == b'/' {
let mut shi: u64 = shown_prefix.len() as u64;
while shi > 1 && shown_prefix[(shi - 1) as usize] == b'/' {
shi -= 1;
}
let s = &shown_prefix[..shi as usize];
if !cwd.is_empty() && cwd[0] == b'/' {
let mut chi: u64 = cwd.len() as u64;
while chi > 1 && cwd[(chi - 1) as usize] == b'/' {
chi -= 1;
}
let c = &cwd[..chi as usize];
if rt::bytes::eq(s, c) {
return Bytes::new();
}
if rt::bytes::eq(c, b"/") {
let mut rlo: u64 = 1;
while rlo < s.len() as u64 && s[rlo as usize] == b'/' {
rlo += 1;
}
return if rlo < s.len() as u64 {
path_bytes(&s[rlo as usize..s.len()])
} else {
Bytes::new()
};
}
if s.len() > c.len() && rt::bytes::eq(&s[..c.len()], c) && s[c.len()] == b'/' {
let mut rlo: u64 = c.len() as u64 + 1;
while rlo < s.len() as u64 && s[rlo as usize] == b'/' {
rlo += 1;
}
return if rlo < s.len() as u64 {
path_bytes(&s[rlo as usize..s.len()])
} else {
Bytes::new()
};
}
}
return path_bytes(s);
}
let mut lo: u64 = 0;
while lo + 2 <= shown_prefix.len() as u64 && shown_prefix[lo as usize] == b'.' && shown_prefix[(lo + 1) as usize] == b'/' {
lo += 2;
while lo < shown_prefix.len() as u64 && shown_prefix[lo as usize] == b'/' {
lo += 1;
}
}
let mut hi: u64 = shown_prefix.len() as u64;
while hi > lo && shown_prefix[(hi - 1) as usize] == b'/' {
hi -= 1;
}
if hi <= lo || (hi - lo == 1 && shown_prefix[lo as usize] == b'.') {
Bytes::new()
} else {
path_bytes(&shown_prefix[lo as usize..hi as usize])
}
},
PathFlavor::Windows => {
let win_s: Str = glob_prefix_with_cwd_in(&path_lossy(shown_prefix), &path_lossy(cwd), PathFlavor::Windows);
path_bytes(&win_s.as_bytes().to_vec())
},
}
}

pub fn glob_prefix_bytes_with_cwd(shown_prefix: &[u8], cwd: &[u8]) -> Bytes {
glob_prefix_bytes_with_cwd_in(shown_prefix, cwd, rt::path::host_flavor())
}

pub fn glob_prefix_bytes_for(shown_prefix: &[u8]) -> Bytes {
let flavor: PathFlavor = rt::path::host_flavor();
let is_abs: bool = match flavor {
PathFlavor::Posix => !shown_prefix.is_empty() && shown_prefix[0] == b'/',
PathFlavor::Windows => rt::path::is_abs_in(PathFlavor::Windows, &path_lossy(shown_prefix)),
};
let cwd_own__;
let cwd: &str = if is_abs {
cwd_own__ = current_cwd().unwrap_or_default();
&*cwd_own__
} else {
""
};
glob_prefix_bytes_with_cwd_in(shown_prefix, &cwd.as_bytes().to_vec(), flavor)
}

pub(crate) fn make_glob_parent(glob_prefix: &str, parent_rel: &[u8]) -> Str {
if glob_prefix.is_empty() {
path_lossy(parent_rel)
} else if parent_rel.is_empty() {
rt::owned(&glob_prefix)
} else {
join_rel_paths_in(PathFlavor::Posix, glob_prefix.as_bytes(), parent_rel)
}
}

/// Byte-exact glob parent joiner: operates in `[u8]` space without lossy `U+FFFD` conversion.
pub fn make_glob_parent_bytes(glob_prefix: &[u8], parent_rel: &[u8]) -> Bytes {
if glob_prefix.is_empty() {
path_bytes(parent_rel)
} else if parent_rel.is_empty() {
path_bytes(glob_prefix)
} else {
join_rel_bytes_in(PathFlavor::Posix, glob_prefix, parent_rel)
}
}

/// Whether `bgrep_list_dir_raw` discards hidden entries directly during `list_dir_raw`.
/// Ignore files can re-include a dot-entry with a `!` rule, so raw listing drops hidden entries
/// only when no ignore source can whitelist them.
#[inline]
pub fn raw_list_drops_hidden(opts: &Options, has_excludes: bool) -> bool {
!opts.hidden && !has_excludes && opts.no_ignore && opts.ignore_files.is_empty()
}

/// Lists `dir` via `pkg/walk.list_dir_raw` with `bgrep`'s hidden/`-t`/`-T` pre-filters.
pub fn bgrep_list_dir_raw(dir: &DirFd, opts: &Options, lcfg: ListCfg, dent_buf: &mut Bytes, names: &mut Bytes, spans: &mut Vec<heme_walk::RawDirItem>) -> Result<heme_walk::DirMeta, Errno> {
let has_pos_glob: bool = heme_walk::has_positive_glob(&opts.globs);
let pos_type: bool = opts.types.has_inc && !has_pos_glob;
let has_type: bool = (opts.types.has_inc || opts.types.has_exc) && !has_pos_glob;
let drop_hidden: bool = raw_list_drops_hidden(opts, lcfg.has_excludes);
let cfg: heme_walk::RawListConfig = heme_walk::RawListConfig { scan_ignore_dots: !opts.no_ignore, sort_entries: lcfg.sort_entries, files_and_dirs_only: true, drop_hidden: drop_hidden && !pos_type, drop_hidden_dirs: drop_hidden, nul_terminate: true, filter_files: has_type, follow: opts.follow, want_meta: false };
let meta: heme_walk::DirMeta = heme_walk::list_dir_raw(dir, cfg, |leaf| type_filter_allows_bytes(&opts.types, leaf), dent_buf, names, spans)?;
if lcfg.sort_entries && matches!(opts.sort_mode, SortMode::PathRev) && spans.len() > 1 {
let n: u64 = spans.len() as u64;
let half: u64 = n / 2;
for i in 0..half {
let tmp: heme_walk::RawDirItem = spans[i as usize];
spans[i as usize] = spans[(n - 1 - i) as usize];
spans[(n - 1 - i) as usize] = tmp;
}
}
Ok(meta)
}

/// Returns `true` if raw dirent `leaf` under `parent_rel` should be kept (handling hidden, `-g`,
/// `-t`/`-T`, and `pkg/walk` hierarchical ignore) with zero per-entry string allocations.
pub fn keep_dir_entry(opts: &Options, excludes: &[heme_walk::Glob], root_ig: &heme_walk::RootIgnore, dig: &heme_walk::DirIgnore, glob_parent: &[u8], parent_rel: &[u8], leaf: &[u8], item: heme_walk::RawDirItem, ig_scratch: &mut heme_walk::EntryScratch, glob_scratch: &mut heme_walk::EntryScratch) -> bool {
let has_pos_glob: bool = !opts.globs.is_empty() && heme_walk::has_positive_glob(&opts.globs);
keep_dir_entry_with(opts, excludes, root_ig, dig, glob_parent, parent_rel, leaf, item, has_pos_glob, ig_scratch, glob_scratch)
}

/// [[keep_dir_entry]] with `has_pos_glob` precomputed once per walk/directory.
pub fn keep_dir_entry_with(opts: &Options, excludes: &[heme_walk::Glob], root_ig: &heme_walk::RootIgnore, dig: &heme_walk::DirIgnore, glob_parent: &[u8], parent_rel: &[u8], leaf: &[u8], item: heme_walk::RawDirItem, has_pos_glob: bool, ig_scratch: &mut heme_walk::EntryScratch, glob_scratch: &mut heme_walk::EntryScratch) -> bool {
let is_dir: bool = matches!(item.kind, FileKind::Dir);
let is_hidden: bool = item.hidden || (!leaf.is_empty() && leaf[0] == b'.');
let no_globs: bool = is_dir || opts.globs.is_empty();
let has_type: bool = !is_dir && (opts.types.has_inc || opts.types.has_exc) && !has_pos_glob;
if has_type && !type_filter_allows_bytes(&opts.types, leaf) {
return false;
}
let pos_type: bool = !is_dir && opts.types.has_inc && !has_pos_glob;
let check_ig: bool = !opts.no_ignore || root_ig.custom.has_any_rules();
if excludes.is_empty() && no_globs && !pos_type && (!check_ig || (!root_ig.root.has_any_rules() && !root_ig.custom.has_any_rules() && !dig.has_rules() && (!dig.in_repo || !root_ig.global.has_any_rules()))) {
return !is_hidden || opts.hidden;
}
glob_scratch.reset();
let mut whitelisted: bool = false;
if !excludes.is_empty() {
match heme_walk::exclude_verdict_entry(excludes, glob_parent, leaf, if is_dir {
heme_walk::EntryKind::Dir
} else {
heme_walk::EntryKind::File
}, glob_scratch) {
Some(true) => return false,
Some(false) => {
whitelisted = true;
},
None => {},
}
}
let mut verdict: Option<bool> = None;
if !whitelisted && check_ig {
ig_scratch.reset();
verdict = root_ig.entry_verdict(dig, parent_rel, leaf, if is_dir {
heme_walk::EntryKind::Dir
} else {
heme_walk::EntryKind::File
}, ig_scratch);
}
if is_hidden && !opts.hidden && !pos_type && !heme_walk::hidden_allowed(whitelisted, verdict) {
return false;
}
if !whitelisted && matches!(verdict, Some(true)) {
return false;
}
no_globs || heme_walk::allowed_entry(&opts.globs, glob_parent, leaf, heme_walk::EntryKind::File, glob_scratch)
}

/// Opens `path` by raw bytes with `flags | O_CLOEXEC`, the lossless twin of `std.os.open`.
pub fn open_bytes(path: &[u8], flags: i32) -> Result<Fd, Errno> {
let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
let res: Result<Fd, i32> = match 'try_44: {
Ok(Ok(match cwd.open_at_bytes(path, flags | rt::os::O_CLOEXEC, 0) { Ok(v) => v, Err(e) => break 'try_44 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let _ = rt::DirFd::into_raw(cwd);
match res {
Ok(fd) => Ok(fd),
Err(code) => Err(Errno { code }),
}
}

/// Opens `path` read-only by raw bytes (`O_RDONLY | O_CLOEXEC`).
pub fn open_read_bytes(path: &[u8]) -> Result<Fd, Errno> {
open_bytes(path, rt::os::O_RDONLY)
}

/// `fstatat(AT_FDCWD, path)` over raw bytes; `flags` is `0` (follow) or
/// `AT_SYMLINK_NOFOLLOW`. Windows keeps its UTF-16 path API through a lossy decode.
pub fn stat_at_bytes(path: &[u8], flags: i32) -> Result<CStat, Errno> {
let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
let res: Result<CStat, i32> = match 'try_45: {
Ok(Ok(match cwd.fstatat_bytes(path, flags) { Ok(v) => v, Err(e) => break 'try_45 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let _ = rt::DirFd::into_raw(cwd);
match res {
Ok(s) => Ok(s),
Err(code) => Err(Errno { code }),
}
}

/// `st_mode` of `path`, following symlinks exactly as `stat(2)` does.
pub fn stat_root_mode_bytes(path: &[u8]) -> Result<u16, Errno> {
let st: CStat = stat_at_bytes(path, 0)?;
Ok(rt::sys::stat_mode(st))
}

/// `(dev, ino)` of `path` without following a final symlink, or `None` when it cannot be read.
pub fn path_dev_ino_bytes(path: &[u8]) -> Option<DevIno> {
match 'try_46: {
let st: CStat = match stat_at_bytes(path, rt::os::AT_SYMLINK_NOFOLLOW) { Ok(v) => v, Err(e) => break 'try_46 Err(e) };
Ok(Some(DevIno { dev: rt::sys::stat_dev(st), ino: rt::sys::stat_ino(st) }))
} { Ok(v) => v, Err(Errno { .. }) => None, }
}

/// Parent directory of raw path `p`, or `None` at a root or a lone relative component.
/// POSIX decides the boundary on the exact bytes (so non-UTF-8 ancestor names stay intact);
/// Windows keeps its UTF-16 path API through the same lossy decode [[stat_at_bytes]] uses.
pub fn parent_path_bytes(p: &[u8]) -> Option<Bytes> {
{
let mut end: u64 = p.len() as u64;
while end > 0 && p[(end - 1) as usize] == 47 {
end -= 1;
}
if end == 0 {
return None;
}
let mut i: u64 = end;
while i > 0 && p[(i - 1) as usize] != 47 {
i -= 1;
}
if i == 0 {
return None;
}
let mut hi: u64 = i;
while hi > 1 && p[(hi - 1) as usize] == 47 {
hi -= 1;
}
Some(path_bytes(&p[..hi as usize]))
}
}

/// Whether raw path `p` is absolute/rooted, decided on the exact bytes on POSIX.
pub fn path_is_abs_bytes(p: &[u8]) -> bool {
{
!p.is_empty() && p[0] == 47
}
}

/// The working directory as canonical raw bytes, or `None` when it cannot be resolved
/// (a non-UTF-8 cwd fails [[std.sys.Fs.resolve]]'s decode).
pub fn cwd_path_bytes() -> Option<Bytes> {
match 'try_50: {
Ok(Some(path_bytes(match rt::sys::fs::resolve(".") { Ok(v) => v, Err(e) => break 'try_50 Err(e) }.as_bytes())))
} { Ok(v) => v, Err(IoError { .. }) => None, }
}
