//! `apps/bfd/walk.blood`.
use crate::*;

pub(crate) const WANT_FILE: u16 = 1;

pub(crate) const WANT_DIR: u16 = 2;

pub(crate) const WANT_LINK: u16 = 4;

pub(crate) const WANT_EMPTY: u16 = 8;

pub(crate) const WANT_EXEC: u16 = 16;

/// `-t s`/`-t p`/`-t b`/`-t c`: the special files no dirent `d_type` distinguishes, so their bit
/// is only ever read from `st_mode` (and only for a `FileKind.Other` entry).
pub(crate) const WANT_SOCKET: u16 = 32;

pub(crate) const WANT_PIPE: u16 = 64;

pub(crate) const WANT_BLOCK: u16 = 128;

pub(crate) const WANT_CHAR: u16 = 256;

/// Every special-kind bit, the ones a `st_mode` answers.
pub(crate) const WANT_SPECIAL: u16 = WANT_SOCKET | WANT_PIPE | WANT_BLOCK | WANT_CHAR;

pub(crate) const EMPTY_DIR_CHUNK: u64 = 4096;

/// Windows' `PATHEXT` when the environment does not name one.
pub(crate) const DEFAULT_PATHEXT: &str = ".COM;.EXE;.BAT;.CMD";

pub(crate) fn build_want_mask(wants: &Vec<Want>) -> u16 {
let mut m: u16 = 0;
for i in 0..wants.len() as u64 {
m = m | (match wants[i as usize] {
Want::File => WANT_FILE,
Want::Dir => WANT_DIR,
Want::Link => WANT_LINK,
Want::Empty => WANT_EMPTY,
Want::Exec => WANT_EXEC,
Want::Socket => WANT_SOCKET,
Want::Pipe => WANT_PIPE,
Want::Block => WANT_BLOCK,
Want::Char => WANT_CHAR,
});
}
m
}

pub(crate) fn bytes_from_slice(s: &[u8]) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(s.len());
rt::push_bytes(&mut b, s);
b
}

/// The prefix records are printed in front of, with `-C`'s base stripped: a run under
/// `--base-directory` prints every record relative to the base it searched from, while `-a` keeps
/// the absolute path it built (the roots are already absolute, so nothing needs stripping there).
pub fn shown_prefix_for(opts: &Options, raw_root: &[u8], print_cwd: &str, keep_cwd_pfx: bool) -> (Bytes, Bytes) {
let (base_sep, shown): (Bytes, Bytes) = compute_shown_prefix(raw_root, print_cwd, keep_cwd_pfx);
if !print_cwd.is_empty() {
return (base_sep, shown);
}
match &opts.base {
None => (base_sep, shown),
Some(base) => {
let flavor: PathFlavor = rt::path::host_flavor();
let br: Bytes = ensure_trailing_slash_in(flavor, base.as_bytes());
let bv = &br[..];
let sv = &shown[..];
if sv.len() >= bv.len() && rt::bytes::eq(&sv[..bv.len()], bv) {
let rest = &sv[bv.len()..sv.len()];
// A root written `.` (or `./`) is the base itself once joined, and `fd -C d '' .`
// prints `./one.txt`: the walk keeps the `./` it wrote even though what remains
// after the base is nothing. An implicit root keeps nothing, as `fd -C d ''` does.
if rest.is_empty() && keep_cwd_pfx {
return (base_sep, bytes_from_slice(b"./"));
}
return (base_sep, bytes_from_slice(rest));
}
(base_sep, shown)
},
}
}

/// The git-ignore policy this run asks for: `.gitignore`, `.git/info/exclude` and the global git
/// ignore apply unless `--no-ignore-vcs` turned them off. `.ignore` and `.fdignore` are not VCS
/// files, so they keep working either way, exactly as `fd` reads the flag.
pub fn ignore_policy(opts: &Options) -> heme_walk::GitIgnorePolicy {
if opts.no_ignore || !opts.ignore_vcs {
heme_walk::GitIgnorePolicy::Never
} else if !opts.require_git {
// `--no-require-git`: every git ignore source applies even outside a repository.
heme_walk::GitIgnorePolicy::Always
} else {
heme_walk::GitIgnorePolicy::RepoOnly
}
}

/// The ignore sources this run reads, in the walk's own vocabulary: `-I`/`-u` turn every default
/// source off (a custom `--ignore-file` still applies), and `--no-ignore-parent` keeps a parent
/// directory's rules out.
pub fn ignore_opts(opts: &Options) -> heme_walk::IgnoreOptions {
heme_walk::IgnoreOptions { no_ignore_dot: opts.no_ignore, no_ignore_global: opts.no_ignore, no_ignore_exclude: opts.no_ignore, no_ignore_files: false, ignore_file_case_insensitive: false, no_ignore_parent: !opts.ignore_parent, report_non_utf8: false }
}

/// The `--ignore-file` anchor for one root: the root's own path relative to the directory the
/// search treats as its current one (`-C`'s base, else the process cwd), `'/'`-separated, with a
/// leading `./` run and trailing separator removed, and empty when the root is that directory.
/// `fd` anchors custom rule files at that directory, so `bfd --ignore-file ig sub` reads
/// `/sub/x.txt` against `sub/x.txt`.
pub fn custom_ignore_anchor(opts: &Options, raw_root: &[u8], cwd: &str) -> Str {
let anchor: Str = match &opts.base {
Some(b) => rt::owned(&b),
None => rt::owned(&cwd),
};
ignore_anchor_in(rt::path::host_flavor(), &anchor, raw_root)
}

/// [[custom_ignore_anchor]] over an explicit `anchor`, so both the relative and the absolute
/// root forms are pinned without a process-wide chdir.
pub fn ignore_anchor_in(flavor: PathFlavor, anchor: &str, raw_root: &[u8]) -> Str {
let root: Str = anchor_text_in(flavor, &rt::text::from_utf8_lossy(raw_root));
let rel_own__;
let rel: &str = if rt::path::is_abs_in(flavor, &root) {
if !rt::path::is_abs_in(flavor, anchor) {
return Str::new();
}
rel_own__ = rt::path::relative_in(flavor, anchor, &root);
&*rel_own__
} else {
&root
};
let norm: Str = anchor_slashes_in(flavor, rel);
if norm == "." || norm == ".." || norm.starts_with("../") {
return Str::new();
}
norm
}

/// Strips a leading `./` run and trailing separators from `p`, with `.` itself becoming empty.
pub(crate) fn anchor_text_in(flavor: PathFlavor, p: &str) -> Str {
let mut lo: u64 = 0;
while lo + 2 <= p.len() as u64 && p.as_bytes()[lo as usize] == b'.' && rt::path::is_sep_in(flavor, p.as_bytes()[(lo + 1) as usize]) {
lo += 2;
while lo < p.len() as u64 && rt::path::is_sep_in(flavor, p.as_bytes()[lo as usize]) {
lo += 1;
}
}
let mut hi: u64 = p.len() as u64;
while hi > 1 && hi > lo && rt::path::is_sep_in(flavor, p.as_bytes()[(hi - 1) as usize]) {
hi -= 1;
}
if hi <= lo || (hi - lo == 1 && p.as_bytes()[lo as usize] == b'.') {
return Str::new();
}
Str::from(&p[lo as usize..hi as usize])
}

/// Custom ignore rules read gitignore syntax, so every separator is `'/'` whatever the host.
pub(crate) fn anchor_slashes_in(flavor: PathFlavor, p: &str) -> Str {
if !matches!(flavor, PathFlavor::Windows) {
return rt::owned(&p);
}
rt::text::replace_ascii_byte(p, 92, 47)
}

/// The immutable root ignore set for one root: the default sources the flags allow, then every
/// `--ignore-file` at the lowest precedence tier (`fd` reads custom ignore files last too).
pub fn root_ignore_for(opts: &Options, raw_root: &[u8], cwd: &str, root_dir: &DirFd, dm: heme_walk::DirMeta, global_ignore: &Option<Str>, errors: &mut Vec<Str>) -> heme_walk::RootIgnore {
let mut rig: heme_walk::RootIgnore = heme_walk::build_root_ignore_with_tool_options(raw_root, root_dir, dm, ignore_policy(opts), global_ignore, heme_walk::ToolIgnore::FdIgnore, ignore_opts(opts), errors);
let anchor: Str = custom_ignore_anchor(opts, raw_root, cwd);
for i in 0..opts.custom_ignores.len() as u64 {
rig.add_custom_ignore_bytes(&bytes_from_slice(anchor.as_bytes()), &opts.custom_ignores[i as usize]);
}
rig
}

/// Whether open directory `dir` holds an entry named any of `names` (the `--ignore-contain` test).
pub fn dir_contains(dir: &DirFd, names: &Vec<Str>) -> bool {
for i in 0..names.len() as u64 {
let name = names[i as usize].as_bytes();
if name.is_empty() {
continue;
}
// A missing name is the normal answer; any other errno (a permission a root cannot read
// through) answers the same way, so the flag never turns a probe into a search failure.
let found: bool = match 'try_7: {
let _ = match dir.fstatat_bytes(name, rt::os::AT_SYMLINK_NOFOLLOW) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if found {
return true;
}
}
false
}

/// Whether the directory at `leaf` under `dir` holds one of `names`: the child is named without
/// being opened, one `fstatat` per name, so the flag costs a directory nothing unless asked.
pub fn child_contains(dir: &DirFd, leaf: &[u8], names: &Vec<Str>) -> bool {
let flavor: PathFlavor = rt::path::host_flavor();
for i in 0..names.len() as u64 {
let name = names[i as usize].as_bytes();
if name.is_empty() {
continue;
}
let mut b: Bytes = Bytes::with_capacity(leaf.len() + name.len() + 1);
rt::push_bytes(&mut b, leaf);
rt::push_byte(&mut b, sep_byte_in(flavor));
rt::push_bytes(&mut b, name);
let found: bool = match 'try_9: {
let _ = match dir.fstatat_bytes(&b, rt::os::AT_SYMLINK_NOFOLLOW) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if found {
return true;
}
}
false
}

/// Whether the global git ignore is read at all: `-I`/`-u` skip every ignore source, and
/// `--no-ignore-vcs` skips the VCS ones.
pub fn reads_global_ignore(opts: &Options) -> bool {
!opts.no_ignore && opts.ignore_vcs
}

/// Whether a relative result keeps the `./` that `fd` prints when the root was named on the
/// command line or `-0`/`--print0` is in use (its default, `auto`).
pub(crate) fn keeps_cwd_prefix(opts: &Options) -> bool {
match opts.strip {
// `fd` hands `-x`/`-X` the unmodified walk path, so its own default keeps `./` there
// even when a printed search would drop it.
StripCwd::Auto => opts.roots_given || opts.print0 || !opts.exec.is_empty(),
StripCwd::Always => false,
StripCwd::Never => true,
}
}

#[inline]
pub(crate) fn root_depth_ok(opts: &Options) -> bool {
!opts.min_depth_explicit || opts.min_depth == 0
}

#[inline]
pub(crate) fn sep_byte_in(flavor: PathFlavor) -> u8 {
match flavor {
PathFlavor::Posix => b'/',
PathFlavor::Windows => b'\\',
}
}

#[inline]
pub(crate) fn is_bare_win_drive_in(flavor: PathFlavor, p: &[u8]) -> bool {
matches!(flavor, PathFlavor::Windows) && p.len() == 2 && p[0].is_ascii_alphabetic() && p[1] == b':'
}

#[inline]
pub(crate) fn has_dotslash_in(flavor: PathFlavor, b: &[u8]) -> bool {
b.len() >= 2 && b[0] == b'.' && rt::path::is_sep_in(flavor, b[1])
}

#[inline]
pub(crate) fn has_dotslash(b: &[u8]) -> bool {
has_dotslash_in(rt::path::host_flavor(), b)
}

/// The path `fd` prints once it strips a leading `./`: the stripped path, except when that would
/// begin with `-`, where `fd` keeps the `./` so the printed path never reads as a flag.
#[inline]
pub(crate) fn strip_cwd_display(b: &[u8]) -> &[u8] {
if b.len() > 2 && b[2] == b'-' {
b
} else {
&b[2..b.len()]
}
}

/// Whether `p` is already absolute/rooted under `flavor` (`/` on POSIX; drive-absolute, UNC,
/// verbatim, device, or rooted `\`/`/` on Windows). Drive-relative `C:` and `C:foo` are false.
#[inline]
pub(crate) fn is_abs_or_rooted_in(flavor: PathFlavor, p: &[u8]) -> bool {
match flavor {
PathFlavor::Posix => !p.is_empty() && p[0] == b'/',
PathFlavor::Windows => rt::path::parse_win_prefix(p).has_root,
}
}

/// Resolves `path` against `cwd` for `-a` under `flavor` without mixing separators or prepending
/// `cwd` onto rooted/foreign-drive paths. Same-drive `C:foo` / bare `C:` joins onto `cwd`.
pub(crate) fn resolve_abs_bytes_in(flavor: PathFlavor, cwd: &str, path: &[u8]) -> Bytes {
let mut out: Bytes = Bytes::new();
fill_abs_bytes_in(flavor, cwd, path, &mut out);
out
}

/// [[resolve_abs_bytes_in]] into a caller-owned buffer: the same join, without allocating, so `-p`
/// builds one subject per entry in place.
pub(crate) fn fill_abs_bytes_in(flavor: PathFlavor, cwd: &str, path: &[u8], out: &mut Bytes) {
out.clear();
if is_abs_or_rooted_in(flavor, path) {
rt::push_bytes(out, path);
return;
}
if matches!(flavor, PathFlavor::Windows) {
let wp: WinPrefix = rt::path::parse_win_prefix(path);
if matches!(wp.kind, WinPrefixKind::DriveRel) {
let cp: WinPrefix = rt::path::parse_win_prefix(cwd.as_bytes());
if cp.drive != 0 && cp.drive == wp.drive {
let rel = &path[wp.prefix_end as usize..path.len()];
rt::push_bytes(out, cwd.as_bytes());
if !rel.is_empty() {
if !out.is_empty() && !rt::path::is_sep_in(flavor, out[out.len() - 1]) {
rt::push_byte(out, sep_byte_in(flavor));
}
rt::push_bytes(out, rel);
}
return;
}
rt::push_bytes(out, path);
return;
}
}
let mut tail = if has_dotslash_in(flavor, path) {
&path[2..path.len()]
} else {
path
};
// `.` names the current directory itself: the absolute form is `cwd`, not `<cwd>/.`.
if tail.len() == 1 && tail[0] == b'.' {
tail = &path[..0];
}
rt::push_bytes(out, cwd.as_bytes());
if !tail.is_empty() {
if !out.is_empty() && !rt::path::is_sep_in(flavor, out[out.len() - 1]) {
rt::push_byte(out, sep_byte_in(flavor));
}
rt::push_bytes(out, tail);
}
}

/// Resolves `path` against `cwd` and collapses `.` / `..` segments under `PathFlavor.Windows`
/// so Win32 `std.sys.win_encode_wide_path_into` can prepend `\\?\` when a relative search root
/// crosses `MAX_PATH` (260 UTF-16 units). Verbatim (`\\?\`) and device (`\\.\`) paths pass through.
pub fn win_open_path_bytes(cwd: &str, path: &[u8]) -> Bytes {
let flavor: PathFlavor = PathFlavor::Windows;
let wp0: WinPrefix = rt::path::parse_win_prefix(path);
if rt::path::win_kind_is_verbatim(wp0.kind) {
return bytes_from_slice(path);
}
let abs: Bytes = if matches!(wp0.kind, WinPrefixKind::Rooted) {
let cwd_b = cwd.as_bytes();
let cp: WinPrefix = rt::path::parse_win_prefix(cwd_b);
if cp.prefix_end > 0 {
let mut b: Bytes = Bytes::with_capacity((cp.prefix_end + path.len() as u64) as usize);
rt::push_bytes(&mut b, &cwd_b[..cp.prefix_end as usize]);
rt::push_bytes(&mut b, path);
b
} else {
bytes_from_slice(path)
}
} else if wp0.has_root {
bytes_from_slice(path)
} else {
resolve_abs_bytes_in(flavor, cwd, path)
};
let av = &abs[..];
let wp: WinPrefix = rt::path::parse_win_prefix(av);
if !matches!(wp.kind, WinPrefixKind::DriveAbs) && !matches!(wp.kind, WinPrefixKind::Unc) {
return abs;
}
let mut segs: Vec<(u64, u64)> = Vec::new();
let mut i: u64 = wp.root_end;
while i < av.len() as u64 {
while i < av.len() as u64 && rt::path::is_sep_in(flavor, av[i as usize]) {
i += 1;
}
if i >= av.len() as u64 {
break;
}
let start: u64 = i;
while i < av.len() as u64 && !rt::path::is_sep_in(flavor, av[i as usize]) {
i += 1;
}
let seg = &av[start as usize..i as usize];
if seg.len() == 1 && seg[0] == b'.' {
continue;
}
if seg.len() == 2 && seg[0] == b'.' && seg[1] == b'.' {
if !segs.is_empty() {
segs.truncate(segs.len() - 1);
}
continue;
}
segs.push((start, i));
}
let mut out: Bytes = Bytes::with_capacity(av.len() + 1);
for k in 0u64..wp.root_end {
let b: u8 = av[k as usize];
rt::push_byte(&mut out, if b == b'/' {
b'\\'
} else {
b
});
}
if !segs.is_empty() && !out.is_empty() && out[out.len() - 1] != b'\\' {
rt::push_byte(&mut out, b'\\');
}
for s in 0u64..segs.len() as u64 {
if s > 0 {
rt::push_byte(&mut out, b'\\');
}
let (lo, hi) = segs[s as usize];
rt::push_bytes(&mut out, &av[lo as usize..hi as usize]);
}
out
}

/// Opens `path` as a directory for the walk; on Windows, resolves relative paths against `cwd`
/// so `std.sys.win_encode_wide_path_into` automatically applies `\\?\` beyond `MAX_PATH`.
pub fn open_walk_dir_bytes(path: &[u8], cwd: &str, follow: bool) -> Result<DirFd, Errno> {
rt::DirFd::open_path_bytes(path, follow)
}

/// Stats a walk root; on Windows, resolves relative paths against `cwd` so roots past `MAX_PATH`
/// get `\\?\` automatically.
pub fn stat_walk_root_bytes(path: &[u8], cwd: &str) -> Result<Stat, IoError> {
heme_walk::raw_root_stat(path)
}

/// The text `-p` matches for the walk `path`: the absolute path `fd 10.5.2` builds, which is this
/// entry's path resolved against the current directory once, with `..` and interior `.` kept as
/// written and only a leading `./` dropped. `buf` is the caller's, so no entry allocates.
pub(crate) fn fill_abs_subject_in(flavor: PathFlavor, cwd: &str, path: &[u8], buf: &mut Bytes) {
fill_abs_bytes_in(flavor, cwd, path, buf);
}

/// Maps the span a `-p` pattern found in the absolute subject onto the printed `body`: the two
/// share their relative tail, so the span shifts by the difference of the two prefixes
/// (`rel_in_subject == 0` when the caller prints the subject itself, as `-a` does). A match that
/// reached into a directory prefix the record does not print colours nothing.
#[inline]
pub(crate) fn span_in_body(sp: Span, rel_in_subject: u64, rel_in_body: u64, body_len: u64) -> Span {
if sp.lo < rel_in_subject {
return Span { lo: 0, hi: 0 };
}
let lo: u64 = sp.lo - rel_in_subject + rel_in_body;
let hi: u64 = sp.hi - rel_in_subject + rel_in_body;
Span { lo, hi: if hi > body_len {
body_len
} else {
hi
} }
}

/// [[span_in_body]] for a record whose `body` is the printed path itself: both it and
/// `subject` end in the same relative tail, measured past the `./` a dash guard keeps (which the
/// subject has already dropped), so neither length is ever subtracted from the other. A match
/// that reached into the current directory's own prefix, which the record does not print, colours
/// nothing.
#[inline]
pub(crate) fn span_in_printed(sp: Span, subject_len: u64, body: &[u8]) -> Span {
let skip: u64 = if body.len() >= 2 && body[0] == b'.' && rt::path::is_sep_in(rt::path::host_flavor(), body[1]) {
2
} else {
0
};
let tail: u64 = body.len() as u64 - skip;
if subject_len < tail {
return Span { lo: 0, hi: 0 };
}
span_in_body(sp, subject_len - tail, skip, body.len() as u64)
}

pub(crate) fn empty_entry_raw(path: &[u8], kind: FileKind, follow: bool) -> Result<bool, Errno> {
if matches!(kind, FileKind::Dir) {
let d: DirFd = rt::DirFd::open_path_bytes(path, follow)?;
let mut d_scope = Scoped::new(d, rt::DirFd::close_quiet);
let d = &mut *d_scope;
let mut buf: Bytes = vec![0; EMPTY_DIR_CHUNK as usize];
let mut cur: DirCursor = rt::DirCursor::new();
Ok(matches!(cur.next(d, &mut buf, EMPTY_DIR_CHUNK)?, None))
} else if matches!(kind, FileKind::File) {
let flags: i32 = if follow {
0
} else {
rt::os::AT_SYMLINK_NOFOLLOW
};
let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
let end_15__ = 'defer_15: {
Ok(rt::sys::stat_meta(match cwd.fstatat_bytes(path, flags) { Ok(v) => v, Err(e) => break 'defer_15 Err(e) }).len == 0)
};
let _ = rt::DirFd::into_raw(cwd);
end_15__
} else {
Ok(false)
}
}

/// What the filters still need from the entry's own metadata before it can be a result: `-t e`'s
/// emptiness, `-t x`'s execute bit, `-S`'s size, `--changed-*`'s modification time and the
/// `st_mode` that names `-t s`/`-t p`/`-t b`/`-t c`. None of them is read unless a flag asks, so
/// an ordinary search stays one listing per directory.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EntryProbe {
pub empty: bool,
pub exec: bool,
pub size: bool,
pub time: bool,
/// `-o`/`--owner`: the entry's own uid and gid must satisfy the filter.
pub owner: bool,
/// The special-kind bit `st_mode` must name (`0` when the dirent's own kind decided).
pub special: u16,
}

/// Whether any filter reads the entry's own metadata, which is what makes one Darwin
/// `getattrlistbulk` pass pay for itself: `-S`, `--changed-*`, `-t e`, `-t x` and the
/// `-t s`/`p`/`b`/`c` bits that only `st_mode` names. Nothing else asks for a `fstatat`,
/// so an ordinary search stays one listing per directory.
pub fn wants_bulk_meta(want_mask: u16, opts: &Options) -> bool {
(want_mask & (WANT_EMPTY | WANT_EXEC | WANT_SPECIAL)) != 0 || !opts.sizes.is_empty() || matches!(opts.changed_within, Some(_)) || matches!(opts.changed_before, Some(_)) || matches!(opts.owner, Some(_))
}

/// Whether an entry can be a result: the `-t` kind mask first (cheapest), then the probes the
/// caller owns, then `-e`.
#[derive(Clone, Copy, Debug)]
pub(crate) enum EntryGate {
Drop,
Probe(EntryProbe),
Emit,
}

/// The one entry filter the serial walker and the parallel workers share, holding `fd`'s model:
/// the kind bits are a union (`-t f -t l` is files and links), while `-t x` and `-t e` are probes
/// that gate every entry the kinds admit. `fd`'s `-t x` is executable *files*, so it adds files to
/// the kind set and then asks the execute probe of every result: `-t f -t x` is executable files
/// only, `-t x -t l` is executable files and executable-target symlinks (a link is judged by its
/// target, and a broken link never is), and `-t d -t x` is executable directories beside them.
/// `-t e` alone widens to empty files and directories; beside an explicit file or directory bit
/// it only gates those kinds.
#[inline]
pub(crate) fn filter_entry(want_mask: u16, kind: FileKind, leaf: &[u8], opts: &Options) -> EntryGate {
let mut kinds: u16 = want_mask & !(WANT_EMPTY | WANT_EXEC);
let wants_empty: bool = (want_mask & WANT_EMPTY) != 0;
let wants_exec: bool = (want_mask & WANT_EXEC) != 0;
if wants_exec {
kinds |= WANT_FILE;
}
if wants_empty && (kinds & (WANT_FILE | WANT_DIR)) == 0 {
kinds |= WANT_FILE | WANT_DIR;
}
let is_file: bool = matches!(kind, FileKind::File);
let wants_size: bool = !opts.sizes.is_empty();
let wants_time: bool = matches!(opts.changed_within, Some(_)) || matches!(opts.changed_before, Some(_));
let wants_owner: bool = matches!(opts.owner, Some(_));
// `fd`'s size filter counts regular files only, so `-S` beside `-t d` answers nothing. It
// asks `path.is_file()` first, though, and that follows a symlink, so a link to a file is
// judged by the link's own size (the probe below confirms the target).
let size_kind_ok: bool = is_file || (matches!(kind, FileKind::Symlink) && !opts.follow);
if wants_size && !size_kind_ok {
return EntryGate::Drop;
}
// Cheap facts first, always: a name `-e` rejects can never be a result, so it never reaches a
// `fstatat`/`opendir`. `fd` reads the extension right after the kind, before any metadata.
if !ext_ok_bytes(&opts.exts, &opts.raw_exts, leaf) {
return EntryGate::Drop;
}
// No type filter at all admits everything; every other mask is the union its bits name.
let kind_ok: bool = kinds == 0 || (kinds & kind_bit(kind)) != 0;
// `-t s`/`p`/`b`/`c` are the one kind test no dirent answers: an `Other` entry is refused only
// after its `st_mode` is read, and only for the special bits the mask actually asks for.
let special: u16 = if matches!(kind, FileKind::Other) {
kinds & WANT_SPECIAL
} else {
0
};
if !kind_ok && special == 0 {
return EntryGate::Drop;
}
if wants_empty || wants_exec || wants_size || wants_time || wants_owner || special != 0 {
return EntryGate::Probe(EntryProbe { empty: wants_empty, exec: wants_exec, size: wants_size, time: wants_time, owner: wants_owner, special });
}
EntryGate::Emit
}

/// Result of evaluating an [[EntryProbe]] on one entry. Returning `ReadErr` lets each caller
/// format and push a `ParDiag.ReadErr` only when a failed emptiness probe actually happened.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ProbeOutcome {
Pass,
Reject,
ReadErr,
}

/// Evaluates `needs` on `target` (either a leaf inside `dir` when `by_path` is false, or a raw
/// path when `by_path` is true, reusing `meta` whenever Darwin's bulk record already holds the
/// requested fields). Inlined so callers constant-fold `by_path` and `follow` with zero extra
/// allocation on the walk hot paths.
#[inline]
pub(crate) fn probe_entry(dir: &DirFd, target: &[u8], by_path: bool, needs: EntryProbe, kind: FileKind, follow: bool, meta: heme_walk::BulkMeta, opts: &Options, empty_buf: &mut Bytes) -> ProbeOutcome {
let mut empty_ok: bool = true;
let mut exec_ok: bool = true;
// A regular file's emptiness is its size, and Darwin's bulk record already holds it; a
// directory still has to be read, and a link is never empty.
if needs.empty {
if meta.present && matches!(kind, FileKind::File) {
empty_ok = meta.size == 0;
} else {
empty_ok = match 'try_16: {
Ok(if by_path {
match empty_entry_raw(target, kind, follow) { Ok(v) => v, Err(e) => break 'try_16 Err(e) }
} else {
match empty_entry_in_dir(dir, target, kind, follow, empty_buf) { Ok(v) => v, Err(e) => break 'try_16 Err(e) }
})
} { Ok(v) => v, Err(Errno { .. }) => return ProbeOutcome::ReadErr, };
}
}
// `fd` asks `path.executable()`: the OS's effective-access probe, which follows a link and
// answers whether this user may run the target (a broken link never is).
if needs.exec {
exec_ok = if by_path {
entry_exec_raw(target, &opts.pathext)
} else {
entry_exec_in_dir(dir, target, &opts.pathext)
};
}
let mut size_ok_v: bool = true;
let mut time_ok_v: bool = true;
let mut owner_ok_v: bool = true;
let mut mode: u16 = 0;
if needs.size || needs.time || needs.owner || needs.special != 0 {
// `-S` asks `path.is_file()` (which follows a symlink) and then compares the link's own
// size, so a symlink still needs the one following stat; the owner is never in the bulk
// record, so `-o` always takes the `fstatat` branch.
let check_link_target: bool = needs.size && matches!(kind, FileKind::Symlink) && !follow;
if meta.present && !needs.owner && !check_link_target {
if needs.size {
size_ok_v = size_ok(&opts.sizes, meta.size);
}
if needs.time {
time_ok_v = changed_ok(meta.mtime_ns, window_of(opts));
}
if needs.special != 0 {
mode = meta.mode;
}
} else {
let st_opt: Option<CStat> = if by_path {
stat_path_raw(target, follow)
} else {
stat_leaf_in_dir(dir, target, follow)
};
match st_opt {
Some(st) => {
if needs.size {
size_ok_v = size_ok(&opts.sizes, stat_len(st));
if size_ok_v && check_link_target {
let tgt: Option<CStat> = if by_path {
stat_path_raw(target, true)
} else {
stat_leaf_in_dir(dir, target, true)
};
size_ok_v = match tgt {
Some(t) => stat_is_file(t),
None => false,
};
}
}
if needs.time {
time_ok_v = changed_ok(stat_mtime_ns(st), window_of(opts));
}
if needs.owner {
if let Some(of) = opts.owner {
owner_ok_v = OwnerFilter::matches(of, st);
}
}
if needs.special != 0 {
mode = rt::sys::stat_mode(st);
}
},
None => return ProbeOutcome::Reject,
}
}
}
if entry_accepted(empty_ok, exec_ok, size_ok_v, time_ok_v, owner_ok_v, needs.special, mode) {
ProbeOutcome::Pass
} else {
ProbeOutcome::Reject
}
}

/// Evaluates `needs` for one directory entry reached through `dir`.
#[inline]
pub(crate) fn probe_entry_in_dir(dir: &DirFd, leaf: &[u8], needs: EntryProbe, kind: FileKind, follow: bool, meta: heme_walk::BulkMeta, opts: &Options, empty_buf: &mut Bytes) -> ProbeOutcome {
probe_entry(dir, leaf, false, needs, kind, follow, meta, opts, empty_buf)
}

/// Evaluates `needs` for one entry reached by path (a file/link root or a `--tracked` entry).
#[inline]
pub(crate) fn probe_entry_path(path: &[u8], needs: EntryProbe, kind: FileKind, follow: bool, opts: &Options) -> ProbeOutcome {
let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
let end_17__ = {
let mut empty_buf: Bytes = Bytes::new();
probe_entry(&cwd, path, true, needs, kind, follow, heme_walk::BulkMeta::none(), opts, &mut empty_buf)
};
let _ = rt::DirFd::into_raw(cwd);
end_17__
}

/// Whether the probes [[EntryProbe]] asked for accepted the entry: each `*_ok` is true when that
/// probe was not asked for, and `st_mode` must name the `special` bit when one was (an entry whose
/// dirent kind already decided passes `0`).
#[inline]
pub(crate) fn entry_accepted(empty_ok: bool, exec_ok: bool, size_ok: bool, time_ok: bool, owner_ok: bool, special: u16, mode: u16) -> bool {
empty_ok && exec_ok && size_ok && time_ok && owner_ok && (special == 0 || (special & special_bit(mode)) != 0)
}

/// The `-t s`/`-t p`/`-t b`/`-t c` bit one `st_mode` names: `S_IFSOCK`, `S_IFIFO`, `S_IFBLK`,
/// `S_IFCHR` (`S_IFMT`'s high nibble). Windows has no such nodes, so every mode answers `0` there.
pub(crate) fn special_bit(mode: u16) -> u16 {
let format: u16 = mode & 61440;
if format == 49152 {
WANT_SOCKET
} else if format == 4096 {
WANT_PIPE
} else if format == 24576 {
WANT_BLOCK
} else if format == 8192 {
WANT_CHAR
} else {
0
}
}

#[inline]
pub(crate) fn ends_with_ignore_ascii_case(leaf: &[u8], suffix: &[u8]) -> bool {
if suffix.is_empty() || leaf.len() < suffix.len() {
return false;
}
let off: u64 = leaf.len() as u64 - suffix.len() as u64;
for i in 0..suffix.len() as u64 {
if leaf[(off + i) as usize].to_ascii_lowercase() != suffix[i as usize].to_ascii_lowercase() {
return false;
}
}
true
}

/// Whether `leaf` names an executable under Windows `PATHEXT` (`;`-separated, matched
/// case-insensitively, defaulting to `.COM;.EXE;.BAT;.CMD` when the table is empty). Windows has
/// no POSIX execute bits, so the extension table is the whole answer there.
pub(crate) fn pathext_exec(leaf: &[u8], pathext: &str) -> bool {
let table: &str = if !pathext.is_empty() {
pathext
} else {
DEFAULT_PATHEXT
};
let n: u64 = table.len() as u64;
let mut start: u64 = 0;
while start <= n {
let end: u64 = rt::bytes::find_byte(table.as_bytes(), start, n, b';');
if end > start && ends_with_ignore_ascii_case(leaf, (&table[start as usize..end as usize]).as_bytes()) {
return true;
}
if end >= n {
break;
}
start = end + 1;
}
false
}

/// `-t x` for one entry reached through an open directory: whether the effective user/group may
/// execute it (`faccessat(AT_EACCESS, X_OK)`, the probe `fd`'s `path.executable()` makes), or the
/// Windows `PATHEXT` answer. A symlink is always judged by its target, as `fd` follows it there;
/// a broken link or any failed probe is not executable.
pub(crate) fn entry_exec_in_dir(dir: &DirFd, leaf: &[u8], pathext: &str) -> bool {
dir.access_bytes(leaf, rt::os::X_OK)
}

/// `-t x` for one entry reached by path (a root file, `--tracked`, or the serial walker's entry).
pub(crate) fn entry_exec_raw(path: &[u8], pathext: &str) -> bool {
let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
let end_20__ = {
cwd.access_bytes(path, rt::os::X_OK)
};
let _ = rt::DirFd::into_raw(cwd);
end_20__
}

/// `st`'s size as `fd` reads it: a negative `st_size` (a pseudo-file) counts as zero.
pub(crate) fn stat_len(st: CStat) -> u64 {
let n: i64 = rt::sys::stat_size(st);
if n > 0 {
n as u64
} else {
0
}
}

/// `st`'s modification time in nanoseconds, clamped at the `i64` bounds the way
/// `std.sys.stat_meta` clamps it.
pub(crate) fn stat_mtime_ns(st: CStat) -> i64 {
let ts: Timespec = rt::sys::stat_mtime(st);
let base: i64 = match ts.sec.checked_mul(1_000_000_000).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => return if ts.sec > 0 {
i64::MAX
} else {
i64::MIN
}, };
match base.checked_add(ts.nsec).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => if ts.nsec > 0 {
i64::MAX
} else {
i64::MIN
}, }
}

/// Whether a stat names a regular file (what `fd`'s size filter asks `path.is_file()`).
pub(crate) fn stat_is_file(st: CStat) -> bool {
matches!(rt::sys::stat_meta(st).kind, FileKind::File)
}

/// Stats one entry reached through an open directory (`-S`, `--changed-*`); `.None` is a failed
/// stat, which drops the entry as `fd`'s filter does.
pub(crate) fn stat_leaf_in_dir(dir: &DirFd, leaf: &[u8], follow: bool) -> Option<CStat> {
let flags: i32 = if follow {
0
} else {
rt::os::AT_SYMLINK_NOFOLLOW
};
dir.fstatat_bytes(leaf, flags).ok()
}

/// Stats one entry by path (a root file, or the serial walker's entry).
pub(crate) fn stat_path_raw(path: &[u8], follow: bool) -> Option<CStat> {
let flags: i32 = if follow {
0
} else {
rt::os::AT_SYMLINK_NOFOLLOW
};
let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
let end_21__ = {
cwd.fstatat_bytes(path, flags).ok()
};
let _ = rt::DirFd::into_raw(cwd);
end_21__
}

#[inline]
pub(crate) fn kind_bit(kind: FileKind) -> u16 {
match kind {
FileKind::File => WANT_FILE,
FileKind::Dir => WANT_DIR,
FileKind::Symlink => WANT_LINK,
FileKind::Other => 0,
}
}

#[inline]
pub(crate) fn depth_le(depth: u64, max_depth: Option<u64>) -> bool {
match max_depth {
None => true,
Some(md) => depth <= md,
}
}

#[inline]
pub(crate) fn depth_lt(depth: u64, max_depth: Option<u64>) -> bool {
match max_depth {
None => true,
Some(md) => depth < md,
}
}

#[inline]
pub(crate) fn eq_ignore_ascii_case_bytes(a: &[u8], b: &[u8]) -> bool {
if a.len() != b.len() {
return false;
}
for i in 0..a.len() as u64 {
if a[i as usize].to_ascii_lowercase() != b[i as usize].to_ascii_lowercase() {
return false;
}
}
true
}

#[inline(always)]
pub(crate) fn ext_dot_offset(leaf: &[u8], elen: u64) -> Option<u64> {
if elen >= (leaf.len() as u64).wrapping_sub(1) {
return None;
}
let dot: u64 = (leaf.len() as u64).wrapping_sub(elen).wrapping_sub(1);
if leaf[dot as usize] == b'.' {
Some(dot)
} else {
None
}
}

#[inline]
pub(crate) fn has_ext(leaf: &[u8], ext: &[u8]) -> bool {
let Some(dot) = ext_dot_offset(leaf, ext.len() as u64) else {
return false;
};
eq_ignore_ascii_case_bytes(&leaf[(dot + 1) as usize..leaf.len()], ext)
}

/// Whether raw entry name `leaf` ends with `.ext` (ASCII case-insensitive, matching `fd`),
/// requiring at least one byte before the separator dot and excluding `.` / `..`. Handles
/// compound extensions (`tar.gz`), dotfiles (`.hidden.rs`), and non-UTF-8 names without allocating.
#[inline]
pub(crate) fn ext_ok_bytes(exts: &Vec<Str>, raw_exts: &Vec<Bytes>, leaf: &[u8]) -> bool {
let n: u64 = exts.len() as u64;
let rn: u64 = raw_exts.len() as u64;
if n == 0 && rn == 0 {
return true;
}
let len: u64 = leaf.len() as u64;
if len <= 1 || (len == 2 && leaf[0] == b'.' && leaf[1] == b'.') {
return false;
}
for k in 0..n {
if has_ext(leaf, exts[k as usize].as_bytes()) {
return true;
}
}
for k in 0..rn {
if has_ext(leaf, &raw_exts[k as usize]) {
return true;
}
}
false
}

/// Pre-lowercased extension matcher built once per walk, keeping the single-extension case inline
/// without re-lowering extension bytes or touching `Options.exts` / `Options.raw_exts` per entry.
#[derive(Debug)]
pub(crate) struct ExtFilter {
pub active: bool,
pub single_only: bool,
pub single_lo: Bytes,
pub single_len: u64,
pub single_last: u8,
pub single_last_mask: u8,
pub single_w0: u32,
pub single_mw0: u32,
pub many_min_len: u64,
pub many_lo0: u64,
pub many_lo1: u64,
pub many_any_hi: bool,
pub many_lo: Vec<Bytes>,
}

pub(crate) fn ext_filter_empty() -> ExtFilter {
ExtFilter { active: false, single_only: false, single_lo: Bytes::new(), single_len: 0, single_last: 0, single_last_mask: 0, single_w0: 0, single_mw0: 0, many_min_len: 0, many_lo0: 0, many_lo1: 0, many_any_hi: false, many_lo: Vec::new() }
}

impl ExtFilter {
pub fn new(exts: &Vec<Str>, raw_exts: &Vec<Bytes>) -> ExtFilter {
let n: u64 = exts.len() as u64;
let rn: u64 = raw_exts.len() as u64;
let total: u64 = n + rn;
if total == 0 {
return ext_filter_empty();
}
if total == 1 {
let lo: Bytes = if n == 1 {
lower_bytes_of(exts[0].as_bytes())
} else {
lower_bytes_of(&raw_exts[0])
};
let lv = &lo[..];
let slen: u64 = lv.len() as u64;
let last: u8 = if slen > 0 {
lv[(slen - 1) as usize]
} else {
0
};
let last_mask: u8 = if slen > 0 {
alpha_mask(last)
} else {
0
};
let w0: u32 = if slen >= 4 {
load_u32_le(lv, 0)
} else if slen == 3 {
46 | ((lv[0] as u32) << 8u32) | ((lv[1] as u32) << 16u32) | ((lv[2] as u32) << 24u32)
} else if slen == 2 {
lv[0] as u32
} else {
0
};
let mw0: u32 = if slen >= 4 {
fold_word_mask(lv, 0)
} else if slen == 3 {
((alpha_mask(lv[0]) as u32) << 8u32) | ((alpha_mask(lv[1]) as u32) << 16u32) | ((alpha_mask(lv[2]) as u32) << 24u32)
} else if slen == 2 {
alpha_mask(lv[0]) as u32
} else {
0
};
return ExtFilter { active: true, single_only: true, single_lo: lo, single_len: slen, single_last: last, single_last_mask: last_mask, single_w0: w0, single_mw0: mw0, many_min_len: 0, many_lo0: 0, many_lo1: 0, many_any_hi: false, many_lo: Vec::new() };
}
let mut many_lo: Vec<Bytes> = Vec::with_capacity(total as usize);
for k in 0u64..n {
many_lo.push(lower_bytes_of(exts[k as usize].as_bytes()));
}
for k in 0u64..rn {
many_lo.push(lower_bytes_of(&raw_exts[k as usize]));
}
let mut min_len: u64 = u64::MAX;
let mut lo0: u64 = 0;
let mut lo1: u64 = 0;
let mut any_hi: bool = false;
for k in 0u64..many_lo.len() as u64 {
let ev = &many_lo[k as usize];
let need: u64 = ev.len() as u64 + 2;
if need < min_len {
min_len = need;
}
let b: u8 = if ev.is_empty() {
b'.'
} else {
ev[ev.len() - 1]
};
if b < 64 {
lo0 |= 1u64 << b as u64;
} else if b < 128 {
lo1 |= 1u64 << (b - 64) as u64;
} else {
any_hi = true;
}
}
ExtFilter { active: true, single_only: false, single_lo: Bytes::new(), single_len: 0, single_last: 0, single_last_mask: 0, single_w0: 0, single_mw0: 0, many_min_len: min_len, many_lo0: lo0, many_lo1: lo1, many_any_hi: any_hi, many_lo }
}
}

#[inline(always)]
pub(crate) fn match_ext_lower(leaf: &[u8], ext_lo: &[u8]) -> bool {
let elen: u64 = ext_lo.len() as u64;
let Some(dot) = ext_dot_offset(leaf, elen) else {
return false;
};
if elen == 0 {
return true;
}
eq_folded_lower(&leaf[dot.wrapping_add(1) as usize..leaf.len()], ext_lo)
}

impl ExtFilter {
#[inline(always)]
pub fn matches(&self, leaf: &[u8]) -> bool {
if !self.active {
return true;
}
let len: u64 = leaf.len() as u64;
if self.single_only {
let elen: u64 = self.single_len;
if elen == 0 {
return len >= 2 && leaf[len.wrapping_sub(1) as usize] == b'.' && !(len == 2 && leaf[0] == b'.');
}
if len < elen.wrapping_add(2) {
return false;
}
if (leaf[len.wrapping_sub(1) as usize] | self.single_last_mask) != self.single_last {
return false;
}
let dot: u64 = len.wrapping_sub(elen).wrapping_sub(1);
if elen == 3 {
return (load_u32_le(leaf, dot) | self.single_mw0) == self.single_w0;
}
if leaf[dot as usize] != b'.' {
return false;
}
if elen == 1 {
return true;
}
if elen == 2 {
return (leaf[dot.wrapping_add(1) as usize] as u32 | self.single_mw0) == self.single_w0;
}
if (load_u32_le(leaf, dot.wrapping_add(1)) | self.single_mw0) != self.single_w0 {
return false;
}
if elen <= 5 {
return true;
}
let sv = &self.single_lo[..];
return eq_folded_lower(&leaf[dot.wrapping_add(5) as usize..len.wrapping_sub(1) as usize], &sv[4..elen.wrapping_sub(1) as usize]);
}
if len < self.many_min_len {
return false;
}
if !self.many_any_hi {
let last: u8 = leaf[len.wrapping_sub(1) as usize].to_ascii_lowercase();
if last >= 128 {
return false;
}
let hit: bool = if last < 64 {
(self.many_lo0.wrapping_shr(last as u64 as u32) & 1) != 0
} else {
(self.many_lo1.wrapping_shr(last.wrapping_sub(64) as u64 as u32) & 1) != 0
};
if !hit {
return false;
}
}
if len == 2 && leaf[0] == b'.' && leaf[1] == b'.' {
return false;
}
for k in 0u64..self.many_lo.len() as u64 {
if match_ext_lower(leaf, &self.many_lo[k as usize]) {
return true;
}
}
false
}
}

/// Pre-compiled simple positive leaf `-E` rule (`tag`: 0=suffix, 1=prefix, 2=exact, 3=any).
#[derive(Debug)]
pub(crate) struct SimpleExcl {
pub tag: u8,
pub dir_only: bool,
pub sentinel: u8,
pub lit: Bytes,
}

/// Compiled `-E` exclude matcher (`mode`: 0=none, 1=single, 2=multi, 3=general fallback).
#[derive(Debug)]
pub(crate) struct ExcludeFilter {
pub mode: u8,
pub s_tag: u8,
pub s_dir_only: bool,
pub s_sentinel: u8,
pub s_lit: Bytes,
pub rules: Vec<SimpleExcl>,
}

pub(crate) fn excl_empty(mode: u8) -> ExcludeFilter {
ExcludeFilter { mode, s_tag: 0, s_dir_only: false, s_sentinel: 0, s_lit: Bytes::new(), rules: Vec::new() }
}

pub(crate) fn parse_simple_excl(g: &heme_walk::Glob) -> Option<SimpleExcl> {
if g.negated || g.anchored || g.case_insensitive || !g.brace_variants.is_empty() {
return None;
}
let pat = g.pattern.as_bytes();
let n: u64 = pat.len() as u64;
let lead: bool = pat[0] == b'*';
let trail: bool = pat[(n - 1) as usize] == b'*';
let mut s0: u64 = 0;
let mut e0: u64 = 0;
let mut lits: u64 = 0;
let mut i: u64 = 0;
while i < n {
while i < n && pat[i as usize] == b'*' {
i += 1;
}
if i >= n {
break;
}
let st: u64 = i;
while i < n && pat[i as usize] != b'*' {
let c: u8 = pat[i as usize];
if c == b'?' || c == b'[' || c == b']' || c == b'{' || c == b'}' || c == b'\\' || c == b'/' {
return None;
}
i += 1;
}
if lits != 0 {
return None;
}
s0 = st;
e0 = i;
lits = 1;
}
if lits == 0 {
return Some(SimpleExcl { tag: 3, dir_only: g.dir_only, sentinel: 0, lit: Bytes::new() });
}
if lead && trail {
return None;
}
let sub = &pat[s0 as usize..e0 as usize];
let tag: u8 = if lead {
0
} else if trail {
1
} else {
2
};
Some(SimpleExcl { tag, dir_only: g.dir_only, sentinel: if tag == 1 {
sub[0]
} else {
sub[sub.len() - 1]
}, lit: bytes_from_slice(sub) })
}

pub(crate) fn excl_filter_new(globs: &Vec<heme_walk::Glob>) -> ExcludeFilter {
if globs.is_empty() {
return excl_empty(0);
}
let mut rules: Vec<SimpleExcl> = Vec::new();
for k in 0u64..globs.len() as u64 {
if globs[k as usize].pattern.is_empty() {
continue;
}
match parse_simple_excl(&globs[k as usize]) {
Some(r) => rules.push(r),
None => return excl_empty(3),
}
}
if rules.is_empty() {
return excl_empty(0);
}
if rules.len() == 1 && let Ok(r) = rules.pop().ok_or(NotFound {}) {
return ExcludeFilter { mode: 1, s_tag: r.tag, s_dir_only: r.dir_only, s_sentinel: r.sentinel, s_lit: r.lit, rules: Vec::new() };
}
ExcludeFilter { mode: 2, s_tag: 0, s_dir_only: false, s_sentinel: 0, s_lit: Bytes::new(), rules }
}

#[inline(always)]
pub(crate) fn match_simple_excl(tag: u8, dir_only: bool, sentinel: u8, lit: &[u8], leaf: &[u8], is_dir: bool) -> bool {
if dir_only && !is_dir {
return false;
}
if tag == 0 {
return match_glob_suffix(leaf, lit, sentinel, 0, false);
}
if tag == 1 {
return match_glob_prefix(leaf, lit, sentinel, 0, false);
}
tag == 3 || (leaf.len() == lit.len() && leaf[leaf.len() - 1] == sentinel && rt::bytes::eq(leaf, lit))
}

#[inline(always)]
pub(crate) fn excl_matches(f: &ExcludeFilter, leaf: &[u8], is_dir: bool) -> bool {
if f.mode == 0 {
return false;
}
if f.mode == 1 {
return match_simple_excl(f.s_tag, f.s_dir_only, f.s_sentinel, &f.s_lit, leaf, is_dir);
}
for k in 0u64..f.rules.len() as u64 {
let r = &f.rules[k as usize];
if match_simple_excl(r.tag, r.dir_only, r.sentinel, &r.lit, leaf, is_dir) {
return true;
}
}
false
}

#[inline(always)]
pub(crate) fn dent_excl_matches(excl: &ExcludeFilter, excludes: &[heme_walk::Glob], dir_rel: &[u8], leaf: &[u8], is_dir: bool, scratch: &mut heme_walk::EntryScratch) -> bool {
if excl.mode <= 2 {
return excl_matches(excl, leaf, is_dir);
}
scratch.reset();
matches!(heme_walk::exclude_verdict_entry(excludes, dir_rel, leaf, if is_dir {
heme_walk::EntryKind::Dir
} else {
heme_walk::EntryKind::File
}, scratch), Some(true))
}

/// Validates and returns `d_reclen` at `dent[at..filled]`, or `0` if malformed.
#[inline(always)]
pub(crate) fn linux_reclen(dent: &[u8], at: u64, filled: u64) -> u64 {
if filled.wrapping_sub(at) < 20 {
return 0;
}
let r: u64 = dent[at.wrapping_add(16) as usize] as u64 | ((dent[at.wrapping_add(17) as usize] as u64) << 8u64);
if r >= 20 && r <= filled.wrapping_sub(at) {
r
} else {
0
}
}

/// Byte index of the first NUL byte in `dent[start..end]` using 32/16-byte SIMD, or `end`.
#[inline(always)]
pub(crate) fn linux_cstr_end(dent: &[u8], start: u64, end: u64) -> u64 {
let mut p: u64 = start;
let n: u64 = dent.len() as u64;
if p.wrapping_add(32) <= n {
let z32: U8x32 = U8x32::splat(0);
while p < end && p.wrapping_add(32) <= n {
let m: u32 = U8x32::load(dent, p as usize).eq(z32).bitmask();
if m != 0 {
let hit: u64 = p.wrapping_add(m.trailing_zeros() as u32 as u64);
return if hit < end {
hit
} else {
end
};
}
p = p.wrapping_add(32);
}
}
if p < end && p.wrapping_add(16) <= n {
let z16: U8x16 = U8x16::splat(0);
let m: u32 = U8x16::load(dent, p as usize).eq(z16).bitmask();
if m != 0 {
let hit: u64 = p.wrapping_add(m.trailing_zeros() as u32 as u64);
return if hit < end {
hit
} else {
end
};
}
p = p.wrapping_add(16);
}
while p < end && p < n {
if dent[p as usize] == 0 {
return p;
}
p = p.wrapping_add(1);
}
end
}

#[inline(always)]
pub(crate) fn linux_is_dot(dent: &[u8], name_at: u64, rec_end: u64) -> bool {
(name_at.wrapping_add(1) < rec_end && dent[name_at.wrapping_add(1) as usize] == 0) || (name_at.wrapping_add(2) < rec_end && dent[name_at.wrapping_add(1) as usize] == b'.' && dent[name_at.wrapping_add(2) as usize] == 0)
}

#[inline(always)]
pub(crate) fn linux_dtype_kind(dir: &DirFd, dent_buf: &Bytes, name_at: u64, nlen: u64, dt: u8, st: &mut CStat) -> FileKind {
if dt == 8 {
FileKind::File
} else if dt == 4 {
FileKind::Dir
} else if dt == 10 {
FileKind::Symlink
} else if dt != 0 {
FileKind::Other
} else {
heme_walk::resolve_dirent_kind(dir, dent_buf, RawDirent { name_off: name_at, name_len: nlen, dtype: 0, hidden: false, ino: 0 }, st)
}
}

#[inline(always)]
pub(crate) fn record_linux_dot(dir: &DirFd, dent_buf: &Bytes, leaf: &[u8], name_at: u64, dt: u8, dm: &mut heme_walk::DirMeta, st: &mut CStat) {
if leaf.len() == 4 && rt::bytes::eq(leaf, b".git") {
let k: FileKind = linux_dtype_kind(dir, dent_buf, name_at, 4, dt, st);
if !matches!(k, FileKind::Other) {
dm.local_git = Some(k);
}
} else if leaf.len() == 10 && rt::bytes::eq(leaf, b".gitignore") {
dm.has_gitignore = true;
} else if leaf.len() == 7 && rt::bytes::eq(leaf, b".ignore") {
dm.has_ignore = true;
} else if leaf.len() == 9 && rt::bytes::eq(leaf, b".fdignore") {
dm.has_fdignore = true;
} else if leaf.len() == 9 && rt::bytes::eq(leaf, b".rgignore") {
dm.has_rgignore = true;
}
}

pub(crate) fn linux_chunk_to_slab(dir: &DirFd, dent_buf: &Bytes, filled: u64, scan_dots: bool, drop_files: bool, ext: &ExtFilter, can_pre_pat: bool, pat: &Pattern, dm: &mut heme_walk::DirMeta, st: &mut CStat, names: &mut Bytes, items: &mut Vec<heme_walk::RawDirItem>) -> bool {
let dv = &dent_buf[..filled as usize];
let mut at: u64 = 0;
while at < filled {
let rl: u64 = linux_reclen(dv, at, filled);
if rl == 0 {
return false;
}
let na: u64 = at.wrapping_add(19);
let re: u64 = at.wrapping_add(rl);
if dv[na as usize] == b'.' && linux_is_dot(dv, na, re) {
at = re;
continue;
}
let ne: u64 = linux_cstr_end(dv, na, re);
if ne <= na || ne >= re {
return false;
}
let nl: u64 = ne.wrapping_sub(na);
let leaf = &dv[na as usize..ne as usize];
let dt: u8 = dv[at.wrapping_add(18) as usize];
if scan_dots && dv[na as usize] == b'.' {
record_linux_dot(dir, dent_buf, leaf, na, dt, dm, st);
}
let kind: FileKind = linux_dtype_kind(dir, dent_buf, na, nl, dt, st);
if matches!(kind, FileKind::File) && (drop_files || (ext.active && !ExtFilter::matches(ext, leaf)) || (can_pre_pat && !pat.matches_leaf(leaf))) {
at = re;
continue;
}
let off: u64 = names.len() as u64;
if off > 0xffff_fffe || nl > 0xffff_fffe {
return false;
}
rt::push_bytes(names, leaf);
items.push(heme_walk::RawDirItem { off: off as u32, len: nl as u32, kind, hidden: false, ino: 0, meta: heme_walk::BulkMeta { present: false, size: 0, disk: 0, mtime_ns: 0, mode: 0 } });
at = re;
}
true
}

/// Reads the first `linux_dirent64` chunk and probes EOF; returns `(ok, status, filled1)` where
/// `status` is 0=empty, 1=single chunk (no subdir/unknown), 2=single chunk (has subdir/unknown),
/// 3=multi-chunk drained into `names`/`items`.
pub(crate) fn linux_read_dir_or_slab(dir: &DirFd, first_chunk: u64, scan_dots: bool, drop_files: bool, ext: &ExtFilter, can_pre_pat: bool, pat: &Pattern, dent: &mut Bytes, dent_eof: &mut Bytes, dm: &mut heme_walk::DirMeta, st: &mut CStat, names: &mut Bytes, items: &mut Vec<heme_walk::RawDirItem>) -> (bool, u8, u64) {
let mut cur: DirCursor = rt::DirCursor::new();
let has1: bool = match cur.read_chunk(dir, dent, first_chunk) { Ok(v) => v, Err(Errno { .. }) => return (false, 0, 0), };
if !has1 {
return (true, 0, 0);
}
let f1: u64 = cur.chunk_bytes();
let dv = &dent[..f1 as usize];
let mut at: u64 = 0;
let mut saw_dir: bool = false;
let mut saw_any: bool = false;
while at < f1 {
let rl: u64 = linux_reclen(dv, at, f1);
if rl == 0 {
return (false, 0, 0);
}
let na: u64 = at + 19;
let re: u64 = at + rl;
let dt: u8 = dv[(at + 18) as usize];
if dv[na as usize] == b'.' && linux_is_dot(dv, na, re) {
at = re;
continue;
}
saw_any = true;
if dt == 4 || dt == 0 {
saw_dir = true;
}
if scan_dots && dv[na as usize] == b'.' {
let ne: u64 = linux_cstr_end(dv, na, re);
if ne <= na || ne >= re {
return (false, 0, 0);
}
record_linux_dot(dir, dent, &dv[na as usize..ne as usize], na, dt, dm, st);
}
at = re;
}
let has2: bool = match cur.read_chunk(dir, dent_eof, 4096) { Ok(v) => v, Err(Errno { .. }) => return (false, 0, 0), };
if !has2 {
return (true, if !saw_any {
0
} else if saw_dir {
2
} else {
1
}, f1);
}
names.clear();
items.clear();
if !linux_chunk_to_slab(dir, dent, f1, false, drop_files, ext, can_pre_pat, pat, dm, st, names, items) {
return (false, 0, 0);
}
if !linux_chunk_to_slab(dir, dent_eof, cur.chunk_bytes(), scan_dots, drop_files, ext, can_pre_pat, pat, dm, st, names, items) {
return (false, 0, 0);
}
loop {
let more: bool = match cur.read_chunk(dir, dent_eof, PAR_DENT_CHUNK) { Ok(v) => v, Err(Errno { .. }) => return (false, 0, 0), };
if !more {
break;
}
if !linux_chunk_to_slab(dir, dent_eof, cur.chunk_bytes(), scan_dots, drop_files, ext, can_pre_pat, pat, dm, st, names, items) {
return (false, 0, 0);
}
}
(true, 3, 0)
}
