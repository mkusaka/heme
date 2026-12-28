//! `pkg/walk/raw_walk.blood`.
use crate::*;

pub(crate) const RAW_DIRENT_CHUNK: u64 = 131_072;

/// The buffer one Darwin `getattrlistbulk` read fills: whole records, as many as the kernel fits.
pub(crate) const RAW_BULK_CHUNK: u64 = 32_768;

/// Settings for `RawWalk`.
#[derive(Clone, Debug)]
pub struct RawOptions {
pub roots: Vec<Bytes>,
pub hidden: bool,
pub no_ignore: bool,
pub gitignore: GitIgnorePolicy,
pub max_depth: Option<u64>,
pub excludes: Vec<Glob>,
pub enter_git: bool,
pub sorted: bool,
pub global_ignore: Option<Str>,
/// Which tool's private ignore file this walk reads: `.rgignore` for `bgrep`, `.fdignore`
/// for `bfd`. Neither tool reads the other's file, matching `ripgrep` and `fd 10.5.2`.
pub tool: ToolIgnore,
/// Which ignore sources this walk reads (`--no-ignore-dot`, `--no-ignore-global`, ...).
pub ignore: IgnoreOptions,
/// `rg --one-file-system`: do not descend into a directory whose `st_dev` differs from the
/// walk root's. The raw backend reads `st_dev` from the opened descriptor, so every root is
/// checked on its own exactly as `rg` documents.
pub one_file_system: bool,
}

impl RawOptions {
pub fn new(roots: &Vec<Bytes>) -> RawOptions {
RawOptions { roots: rt::clone_vec(roots), hidden: false, no_ignore: false, gitignore: GitIgnorePolicy::RepoOnly, max_depth: None, excludes: Vec::new(), enter_git: false, sorted: true, global_ignore: None, tool: ToolIgnore::Rgignore, ignore: IgnoreOptions::default(), one_file_system: false }
}
}

impl RawOptions {
pub fn from_strs(roots: &Vec<Str>) -> RawOptions {
let mut raw: Vec<Bytes> = Vec::with_capacity(roots.len());
for i in 0..roots.len() as u64 {
raw.push(raw_bytes_from_str(&roots[i as usize]));
}
RawOptions { roots: raw, hidden: false, no_ignore: false, gitignore: GitIgnorePolicy::RepoOnly, max_depth: None, excludes: Vec::new(), enter_git: false, sorted: true, global_ignore: None, tool: ToolIgnore::Rgignore, ignore: IgnoreOptions::default(), one_file_system: false }
}
}

/// One entry yielded by `RawWalk`, preserving raw OS path bytes without lossy UTF-8 conversion.
#[derive(Clone, Debug)]
pub struct RawEntry {
pub path: Bytes,
pub rel: Bytes,
pub name: Bytes,
pub kind: FileKind,
pub depth: u64,
}

#[derive(Clone, Debug)]
pub struct RawWalk {
pub opts: RawOptions,
pub ig: Ignore,
pub(crate) core: WalkCore,
pub root_at: u64,
pub bad: Option<Str>,
pub errors: Vec<Str>,
pub repo: bool,
}

impl RawWalk {
pub fn new(opts: &RawOptions) -> RawWalk {
RawWalk { opts: opts.clone(), ig: Ignore::empty(), core: new_walk_core(), root_at: 0, bad: None, errors: Vec::new(), repo: false }
}
}

impl RawWalk {
/// Every path the raw walk could not read (or truncated at `MAX_DEPTH`), in encounter order.
pub fn all_errors(&self) -> &[Str] {
&self.errors
}
}

/// The `st_dev` of the directory open as `fd`, or `None` when `fstat` fails.
pub fn dir_dev(fd: &DirFd) -> Option<u64> {
match 'try_2: {
let st: CStat = match fd.borrow().fstat() { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
Ok(Some(rt::sys::stat_dev(st)))
} { Ok(v) => v, Err(Errno { .. }) => None, }
}

/// The `st_dev` of the entry at `path` (`0` when it cannot be read), the boundary
/// `one_file_system` measures every child directory against.
pub(crate) fn root_dev_of(path: &[u8]) -> u64 {
if path.is_empty() {
return 0;
}
let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
let res: Result<CStat, i32> = match 'try_3: {
Ok(Ok(match cwd.fstatat_bytes(path, 0) { Ok(v) => v, Err(e) => break 'try_3 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let _ = rt::DirFd::into_raw(cwd);
match res {
Ok(st) => rt::sys::stat_dev(st),
Err(_) => 0,
}
}

/// Packs `s` into a NUL-terminated raw-byte buffer for zero-copy `openat` calls.
pub fn new_cstr(s: &str) -> Bytes {
let mut out: Bytes = Bytes::with_capacity(s.len() + 1);
rt::push_bytes(&mut out, s.as_bytes());
rt::push_byte(&mut out, 0);
out
}

/// Appends raw `leaf` onto a NUL-terminated directory path `parent_cstr` under `flavor`,
/// returning a NUL-terminated buffer (`'/'` on POSIX; `'\\'` on Windows, skipping the separator
/// after empty string, bare Windows drive `X:`, or an existing separator).
pub(crate) fn join_path_cstr_in(flavor: PathFlavor, parent_cstr: &Bytes, leaf: &[u8]) -> Bytes {
let plen: u64 = if !parent_cstr.is_empty() {
parent_cstr.len() as u64 - 1
} else {
0
};
let pview = &parent_cstr[..plen as usize];
let bare_drive: bool = matches!(flavor, PathFlavor::Windows) && plen == 2 && pview[0].is_ascii_alphabetic() && pview[1] == 58;
let need_sep: bool = plen > 0 && !bare_drive && !rt::path::is_sep_in(flavor, pview[(plen - 1) as usize]);
let sep: u8 = match flavor {
PathFlavor::Posix => 47,
PathFlavor::Windows => 92,
};
let mut out: Bytes = Bytes::with_capacity((plen + leaf.len() as u64 + (if need_sep {
2
} else {
1
})) as usize);
if plen > 0 {
rt::push_bytes(&mut out, pview);
}
if need_sep {
rt::push_byte(&mut out, sep);
}
rt::push_bytes(&mut out, leaf);
rt::push_byte(&mut out, 0);
out
}

/// Appends raw `leaf` onto a NUL-terminated directory path `parent_cstr`, returning a NUL-terminated buffer.
pub fn join_path_cstr(parent_cstr: &Bytes, leaf: &[u8]) -> Bytes {
join_path_cstr_in(rt::path::host_flavor(), parent_cstr, leaf)
}

/// Fast `root_dir`-relative open below `PATH_MAX`, falling back to `std.os.DirFd.open_path_bytes`,
/// following symlinks when `follow` is `true`.
pub fn open_dir_under_opt(root_dir: &DirFd, path_cstr: &Bytes, rel_off: u32, follow: bool) -> Result<DirFd, Errno> {
let flen: u64 = if !path_cstr.is_empty() {
path_cstr.len() as u64 - 1
} else {
0
};
let ro: u64 = rel_off as u64;
if ro >= flen {
return root_dir.open_dir_at(".");
}
let fast_lim: u64 = if cfg!(target_os = "linux") {
3500
} else {
900
};
if flen - ro < fast_lim {
return Ok(if follow {
root_dir.open_dir_at_in(path_cstr, ro, flen - ro)?
} else {
root_dir.open_dir_at_nofollow_in(path_cstr, ro, flen - ro)?
});
}
rt::DirFd::open_path_bytes(&path_cstr[..flen as usize], follow)
}

/// Fast `root_dir`-relative open below `PATH_MAX`, falling back to `std.os.DirFd.open_path_bytes`.
pub fn open_dir_under(root_dir: &DirFd, path_cstr: &Bytes, rel_off: u32) -> Result<DirFd, Errno> {
open_dir_under_opt(root_dir, path_cstr, rel_off, false)
}

pub(crate) fn raw_stat_at(path: &[u8], follow: bool) -> Result<Stat, IoError> {
if path.is_empty() {
return Err(rt::sys::io_of(libc::ENOENT, ""));
}
if rt::bytes::find_byte(path, 0, path.len() as u64, 0) < path.len() as u64 {
return Err(rt::sys::io_of(libc::EINVAL, &lossy_path_bytes(path)));
}
let flags: i32 = if follow {
0
} else {
rt::os::AT_SYMLINK_NOFOLLOW
};
let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
let res: Result<CStat, i32> = match 'try_4: {
Ok(Ok(match cwd.fstatat_bytes(path, flags) { Ok(v) => v, Err(e) => break 'try_4 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let _ = rt::DirFd::into_raw(cwd);
match res {
Ok(st) => Ok(rt::sys::stat_meta(st)),
Err(code) => Err(rt::sys::io_of(code, &lossy_path_bytes(path))),
}
}

/// Stats an explicit raw-byte root following symlinks (`stat(2)`), matching `walk.root_stat`.
pub fn raw_root_stat(root: &[u8]) -> Result<Stat, IoError> {
raw_stat_at(root, true)
}

/// Resolves a kernel `RawDirent`'s `FileKind` without `fstatat` when `d_type` is populated,
/// falling back to `fstatat(AT_SYMLINK_NOFOLLOW)` with caller-reused `st` on `DT_UNKNOWN`.
#[inline]
pub fn resolve_dirent_kind(dir: &DirFd, dent_buf: &Bytes, ent: RawDirent, st: &mut CStat) -> FileKind {
if ent.dtype == 8 {
return FileKind::File;
}
if ent.dtype == 4 {
return FileKind::Dir;
}
if ent.dtype == 10 {
return FileKind::Symlink;
}
if ent.dtype != 0 {
return FileKind::Other;
}
let ok: bool = match 'try_5: {
match dir.fstatat_in(dent_buf, ent.name_off, ent.name_len, st, rt::os::AT_SYMLINK_NOFOLLOW) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if ok {
rt::sys::stat_meta(*st).kind
} else {
FileKind::Other
}
}

/// Options controlling `list_dir_raw`'s single-pass scan.
#[derive(Clone, Copy, Debug)]
pub struct RawListConfig {
pub scan_ignore_dots: bool,
pub sort_entries: bool,
pub files_and_dirs_only: bool,
pub drop_hidden: bool,
pub drop_hidden_dirs: bool,
pub nul_terminate: bool,
pub filter_files: bool,
pub follow: bool,
/// Fill each item's `meta` from the kernel's own record. Darwin answers that with
/// `getattrlistbulk(2)`, which returns an entry's size, mtime and mode in the same syscall
/// that lists its directory, so a walk that filters on metadata never stats an entry.
/// Everywhere else, and under `follow`, the field stays empty and the caller stats.
pub want_meta: bool,
}

/// Whether the list's own filters keep one entry, in the one order the cursor loop and the Darwin
/// bulk loop both ask them: the cheap kind and byte tests, then the caller's file-name filter.
#[inline]
pub(crate) fn list_entry_kept(cfg: RawListConfig, keep_file: impl FnOnce(&[u8]) -> bool, leaf: &[u8], kind: FileKind, is_hidden: bool) -> bool {
if cfg.files_and_dirs_only && !matches!(kind, FileKind::File) && !matches!(kind, FileKind::Dir) && !(cfg.follow && matches!(kind, FileKind::Symlink)) {
return false;
}
if is_hidden && cfg.drop_hidden_dirs && matches!(kind, FileKind::Dir) {
return false;
}
if cfg.filter_files && matches!(kind, FileKind::File) && !keep_file(leaf) {
return false;
}
true
}

/// Appends one kept entry's name to the raw slab and its descriptor to `items`, the one push both
/// listing backends share.
#[inline]
pub(crate) fn list_push(names: &mut Bytes, items: &mut Vec<RawDirItem>, leaf: &[u8], kind: FileKind, hidden: bool, ino: u64, meta: BulkMeta, nul_terminate: bool) -> Result<(), Errno> {
let off: u64 = names.len() as u64;
if off > 0xffff_fffe || leaf.len() > 0xffff_fffe {
return Err(Errno { code: libc::ENOMEM });
}
rt::push_bytes(names, leaf);
if nul_terminate {
rt::push_byte(names, 0);
}
items.push(RawDirItem { off: off as u32, len: leaf.len() as u64 as u32, kind, hidden, ino, meta });
Ok(())
}

/// Direct Linux `linux_dirent64` chunk decoder (19-byte header + NUL-terminated `d_name`),
/// skipping `DirCursor.next_in_chunk` layout dispatch and pre-reserving `names` and `items`.
pub(crate) fn list_dir_linux_chunk(dir: &DirFd, cfg: RawListConfig, mut keep_file: impl FnMut(&[u8]) -> bool, dent_buf: &Bytes, filled: u64, st: &mut CStat, dm: &mut DirMeta, names: &mut Bytes, items: &mut Vec<RawDirItem>) -> Result<(), Errno> {
if filled > dent_buf.len() as u64 {
return Err(Errno { code: libc::EINVAL });
}
let dv = &dent_buf[..filled as usize];
bytes_reserve(names, filled);
buf_reserve(items, (filled / 24).wrapping_add(1));
let mut at: u64 = 0;
while at < filled {
if filled.wrapping_sub(at) < 21 {
return Err(Errno { code: libc::EINVAL });
}
let rl: u64 = load_u16_le(dv, at.wrapping_add(16)) as u64;
if rl < 21 || rl > filled.wrapping_sub(at) {
return Err(Errno { code: libc::EINVAL });
}
let na: u64 = at.wrapping_add(19);
let re: u64 = at.wrapping_add(rl);
let is_dot: bool = dv[na as usize] == 46;
if is_dot && (dv[na.wrapping_add(1) as usize] == 0 || (dv[na.wrapping_add(1) as usize] == 46 && na.wrapping_add(2) < re && dv[na.wrapping_add(2) as usize] == 0)) {
at = re;
continue;
}
let ne: u64 = rt::bytes::find_byte(dv, na, re, 0);
if ne <= na || ne >= re {
return Err(Errno { code: libc::EINVAL });
}
let nl: u64 = ne.wrapping_sub(na);
let dt: u8 = dv[at.wrapping_add(18) as usize];
let leaf = &dv[na as usize..ne as usize];
let mut kind_known: bool = false;
let mut kind: FileKind = FileKind::Other;
if is_dot && cfg.scan_ignore_dots {
if nl == 4 && rt::bytes::eq(leaf, b".git") {
kind = resolve_dirent_kind(dir, dent_buf, RawDirent { name_off: na, name_len: nl, dtype: dt, hidden: false, ino: 0 }, st);
kind_known = true;
if !matches!(kind, FileKind::Other) {
dm.local_git = Some(kind);
}
} else {
record_dot_entry(leaf, FileKind::Other, dm);
}
}
if is_dot && cfg.drop_hidden {
at = re;
continue;
}
if !kind_known {
kind = if dt == 8 {
FileKind::File
} else if dt == 4 {
FileKind::Dir
} else if dt == 10 {
FileKind::Symlink
} else if dt != 0 {
FileKind::Other
} else {
resolve_dirent_kind(dir, dent_buf, RawDirent { name_off: na, name_len: nl, dtype: 0, hidden: false, ino: 0 }, st)
};
}
if list_entry_kept(cfg, &mut keep_file, leaf, kind, is_dot) {
list_push(names, items, leaf, kind, false, load_u64_le(dv, at), BulkMeta::none(), cfg.nul_terminate)?;
}
at = re;
}
Ok(())
}

/// The `getdirentries64` pass: one `DirCursor` chunk at a time, resolving each entry's kind from
/// `d_type` (or one `fstatat` on `DT_UNKNOWN`) and recording the ignore files it names.
pub(crate) fn list_dir_cursor(dir: &DirFd, cfg: RawListConfig, mut keep_file: impl FnMut(&[u8]) -> bool, dent_buf: &mut Bytes, names: &mut Bytes, items: &mut Vec<RawDirItem>) -> Result<DirMeta, Errno> {
let mut dm: DirMeta = DirMeta { local_git: None, has_gitignore: false, has_ignore: false, has_rgignore: false, has_fdignore: false };
let mut st: CStat = rt::sys::zero_stat();
let mut cur: DirCursor = rt::DirCursor::new();
while cur.read_chunk(dir, dent_buf, RAW_DIRENT_CHUNK)? {
if cfg!(target_os = "linux") && !cfg.follow {
list_dir_linux_chunk(dir, cfg, &mut keep_file, dent_buf, cur.chunk_bytes(), &mut st, &mut dm, names, items)?;
continue;
}
let dv = &*dent_buf;
while let Some(ent) = cur.next_in_chunk(dent_buf)? {
let nend: u64 = ent.name_off + ent.name_len;
let is_dot: bool = dv[ent.name_off as usize] == 46;
let is_hidden: bool = is_dot || ent.hidden;
let mut kind_known: bool = false;
let mut kind: FileKind = FileKind::Other;
if is_dot && cfg.scan_ignore_dots {
let leaf = &dv[ent.name_off as usize..nend as usize];
if ent.name_len == 4 && rt::bytes::eq(leaf, b".git") {
kind = resolve_dirent_kind(dir, dent_buf, ent, &mut st);
kind_known = true;
if !matches!(kind, FileKind::Other) {
dm.local_git = Some(kind);
}
} else {
record_dot_entry(leaf, FileKind::Other, &mut dm);
}
}
// Under `follow`, `stat` decides what a hidden entry is, so a hidden entry is never
// dropped before its type is known: `rg -L` reports a dangling hidden link's error
// (`d/.x: No such file or directory`) even with `--hidden` off, and only the caller
// may drop the resolved entry. Without `follow` the shortcut stays free.
if is_hidden && cfg.drop_hidden && !cfg.follow {
continue;
}
if !kind_known {
kind = resolve_dirent_kind(dir, dent_buf, ent, &mut st);
}
if cfg.follow && matches!(kind, FileKind::Symlink) {
let ok_f: bool = match 'try_9: {
match dir.fstatat_in(dent_buf, ent.name_off, ent.name_len, &mut st, 0) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if ok_f {
kind = rt::sys::stat_meta(st).kind;
}
}
let leaf = &dv[ent.name_off as usize..nend as usize];
if !list_entry_kept(cfg, &mut keep_file, leaf, kind, is_hidden) {
continue;
}
list_push(names, items, leaf, kind, ent.hidden, ent.ino, BulkMeta::none(), cfg.nul_terminate)?;
}
}
Ok(dm)
}

/// The Darwin `getattrlistbulk(2)` pass: one kernel trip per chunk returns names, kinds and (here,
/// always) size, mtime and mode, so a metadata-filtering walk never calls `fstatat`. `first` is the
/// count the caller's opening read already returned.
pub(crate) fn list_dir_bulk(dir: &DirFd, cfg: RawListConfig, mut keep_file: impl FnMut(&[u8]) -> bool, first: i32, dent_buf: &mut Bytes, names: &mut Bytes, items: &mut Vec<RawDirItem>) -> Result<DirMeta, Errno> {
let mut dm: DirMeta = DirMeta { local_git: None, has_gitignore: false, has_ignore: false, has_rgignore: false, has_fdignore: false };
let mut st: CStat = rt::sys::zero_stat();
let mut count: i32 = first;
loop {
if count <= 0 {
break;
}
let raw = &*dent_buf;
let mut rec_at: u64 = 0;
for _idx in 0..count as u64 {
let parsed: BulkRec = bulk_decode_rec(raw, rec_at, 0);
match parsed {
BulkRec::Truncated => return Err(Errno { code: libc::EINVAL }),
BulkRec::DotSkip(rec_end) => { rec_at = rec_end; },
// One record the kernel could not describe (its `ATTR_CMN_ERROR` bit is set)
// costs its own entry, never the chunk.
BulkRec::Malformed(rec_end) => { rec_at = rec_end; },
BulkRec::Entry { rec_end, noff, raw_len, entry_err, ret_cmn, has_objtype, objtype, has_mode, mode, ret_file, ino, dsize, asize, mtime_ns, .. } => {
rec_at = rec_end;
let leaf = &raw[noff as usize..(noff + raw_len) as usize];
// `VNON` (0) names no file type at all, so it is no more a kind than a
// missing attribute is.
let has_kind: bool = has_objtype && objtype != 0;
let mut kind: FileKind = if has_kind {
darwin_objtype_kind(objtype)
} else if has_mode {
darwin_mode_kind(mode)
} else {
FileKind::Other
};
// A complete record must carry every attribute this pass asked for: an entry
// the kernel could not describe (`ATTR_CMN_ERROR`), one with no kind, one
// whose kind is `VNON` (`objtype == 0`, no file type at all), one whose mode
// or mtime was left out, or a file/link missing any `DARWIN_FILE_ATTRS_REQUIRED`
// bit (link count, allocation size, or data length) is a record this listing
// cannot answer for. It is one `fstatat` away from the cursor path's answer,
// never a silently unnamed `Other` entry or zeroed `disk`/`size`.
let file_attrs_ok: bool = !matches!(kind, FileKind::File) && !matches!(kind, FileKind::Symlink) || (ret_file & DARWIN_FILE_ATTRS_REQUIRED) == DARWIN_FILE_ATTRS_REQUIRED;
let complete: bool = entry_err == 0 && has_kind && has_mode && (ret_cmn & DARWIN_ATTR_CMN_MODTIME) != 0 && file_attrs_ok;
let mut meta: BulkMeta = BulkMeta { present: complete, size: asize, disk: dsize, mtime_ns, mode: if complete {
darwin_mode_with_ifmt(mode, objtype)
} else {
0
} };
if !complete {
let stat_ok: bool = match 'try_12: {
match dir.fstatat_in(dent_buf, noff, raw_len, &mut st, rt::os::AT_SYMLINK_NOFOLLOW) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if stat_ok {
let sm: Stat = rt::sys::stat_meta(st);
let blocks: i64 = rt::sys::stat_blocks(st);
let disk: u64 = if blocks > 0 {
let bu: u64 = blocks as u64;
if bu > u64::MAX / 512 {
u64::MAX
} else {
bu * 512
}
} else {
0
};
kind = sm.kind;
meta = BulkMeta { present: true, size: if matches!(kind, FileKind::Dir) {
0
} else {
sm.len
}, disk, mtime_ns: sm.modified.ns, mode: sm.mode };
}
}
let is_dot: bool = !leaf.is_empty() && leaf[0] == 46;
if is_dot && cfg.scan_ignore_dots {
if leaf.len() == 4 && rt::bytes::eq(leaf, b".git") {
if !matches!(kind, FileKind::Other) {
dm.local_git = Some(kind);
}
} else {
record_dot_entry(leaf, FileKind::Other, &mut dm);
}
}
if is_dot && cfg.drop_hidden && !cfg.follow {
continue;
}
if !list_entry_kept(cfg, &mut keep_file, leaf, kind, is_dot) {
continue;
}
list_push(names, items, leaf, kind, is_dot, ino, meta, cfg.nul_terminate)?;
},
}
}
count = bulk_read_dir_chunk(dir, BulkWant::Metadata, dent_buf, RAW_BULK_CHUNK)?;
}
Ok(dm)
}

/// Single-pass directory listing into a contiguous raw-byte `names` slab + `items`, recording
/// `.git`/`.gitignore`/`.ignore`/`.rgignore`, optionally pre-filtering hidden and file entries on
/// raw `[u8]` bytes, and optionally sorting lexicographically. On Darwin a listing that wants
/// metadata takes the `getattrlistbulk(2)` pass; every other case, and every volume that cannot
/// answer bulk, takes the `getdirentries64` cursor exactly as before.
pub fn list_dir_raw(dir: &DirFd, cfg: RawListConfig, mut keep_file: impl FnMut(&[u8]) -> bool, dent_buf: &mut Bytes, names: &mut Bytes, items: &mut Vec<RawDirItem>) -> Result<DirMeta, Errno> {
names.clear();
items.clear();
let mut dm: DirMeta = DirMeta { local_git: None, has_gitignore: false, has_ignore: false, has_rgignore: false, has_fdignore: false };
let mut took_bulk: bool = false;
if cfg.want_meta && !cfg.follow && cfg!(target_os = "macos") {
// The first read happens before any entry is consumed, so an unsupported volume can still
// be listed by the cursor path.
match bulk_try_first_chunk(dir, BulkWant::Metadata, dent_buf, RAW_BULK_CHUNK)? {
BulkFirst::Unsupported => {},
BulkFirst::Count(n) => {
dm = list_dir_bulk(dir, cfg, &mut keep_file, n, dent_buf, names, items)?;
took_bulk = true;
},
}
}
if !took_bulk {
dm = list_dir_cursor(dir, cfg, &mut keep_file, dent_buf, names, items)?;
}
if cfg.sort_entries && items.len() > 1 {
sort_raw_items(names, items);
}
Ok(dm)
}

/// Reads an already-open ignore or git-metadata file descriptor safely: rejects directories with
/// `EISDIR`, skips (`None`) non-regular files (FIFOs, `/dev/zero`, sockets, block devices) and
/// files larger than `MAX_IGNORE_FILE_BYTES`.
pub(crate) fn read_fd_bounded_ignore(fd: Fd) -> Result<Option<Bytes>, Errno> {
let st: Stat = rt::sys::stat_meta(fd.fstat()?);
if matches!(st.kind, FileKind::Dir) {
return Err(Errno { code: libc::EISDIR });
}
if !matches!(st.kind, FileKind::File) {
return Ok(None);
}
if st.len > MAX_IGNORE_FILE_BYTES {
return Ok(None);
}
let cap: u64 = if st.len > 0 && st.len < MAX_IGNORE_FILE_BYTES {
st.len + 1
} else {
1024
};
let mut data: Bytes = Bytes::with_capacity(cap as usize);
loop {
let rem: u64 = MAX_IGNORE_FILE_BYTES - data.len() as u64;
let chunk: u64 = if rem < 65_536 {
rem + 1
} else {
65_536
};
let got: u64 = rt::bytes::bytes_::read_from_fd(&mut data, fd, chunk)?;
if got == 0 {
break;
}
if data.len() as u64 > MAX_IGNORE_FILE_BYTES {
return Ok(None);
}
}
Ok(Some(data))
}

/// `EISDIR` means a *directory* wears an ignore file's name. `ripgrep` (`quiet_dir`) walks it
/// like any other directory without a word; `fd` reports it, so `quiet_dir` is the tool's call.
pub(crate) fn errno_to_read_res(code: i32, optional: bool, quiet_dir: bool) -> ReadFileRes {
if quiet_dir && code == libc::EISDIR {
return ReadFileRes::Skip;
}
if optional && (code == libc::ENOENT || code == libc::ENOTDIR || code == libc::EACCES) {
ReadFileRes::Skip
} else {
ReadFileRes::Err
}
}

pub(crate) fn read_at_res(dir: &DirFd, name: &[u8], optional: bool, quiet_dir: bool) -> ReadFileRes {
match 'try_14: {
// O_NONBLOCK is a no-op on regular files and prevents a FIFO named .gitignore from blocking openat.
let fd: Fd = match dir.open_at_bytes(name, rt::os::O_RDONLY | rt::os::O_NONBLOCK, 0) { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
Ok(match match read_fd_bounded_ignore(fd) { Ok(v) => v, Err(e) => break 'try_14 Err(e) } {
Some(data) => ReadFileRes::Ok(data),
None => ReadFileRes::Skip,
})
} { Ok(v) => v, Err(Errno { code }) => errno_to_read_res(code, optional, quiet_dir), }
}

/// Safely reads a raw-byte ignore-file path with `O_RDONLY | O_NONBLOCK` + `fstat` regular-file
/// check + `MAX_IGNORE_FILE_BYTES` cap. Answers `None` for non-regular files (FIFOs, `/dev/zero`,
/// sockets) or oversized files, `EISDIR` for directories, and `Errno` for OS failures.
pub fn read_ignore_path_bytes(path: &[u8]) -> Result<Option<Bytes>, Errno> {
if path.is_empty() {
return Err(Errno { code: libc::ENOENT });
}
if rt::bytes::find_byte(path, 0, path.len() as u64, 0) < path.len() as u64 {
return Err(Errno { code: libc::EINVAL });
}
let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
let opened: Result<Fd, i32> = match 'try_15: {
Ok(Ok(match cwd.open_at_bytes(path, rt::os::O_RDONLY | rt::os::O_NONBLOCK, 0) { Ok(v) => v, Err(e) => break 'try_15 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let _ = rt::DirFd::into_raw(cwd);
match opened {
Ok(fd) => {
let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
read_fd_bounded_ignore(fd)
},
Err(code) => Err(Errno { code }),
}
}

pub(crate) fn raw_read_file_res(path: &[u8], optional: bool, quiet_dir: bool) -> ReadFileRes {
match 'try_16: {
Ok(match match read_ignore_path_bytes(path) { Ok(v) => v, Err(e) => break 'try_16 Err(e) } {
Some(data) => ReadFileRes::Ok(data),
None => ReadFileRes::Skip,
})
} { Ok(v) => v, Err(Errno { code }) => errno_to_read_res(code, optional, quiet_dir), }
}

pub(crate) fn raw_read_text_quiet(path: &[u8]) -> Option<Str> {
match raw_read_file_res(path, true, true) {
ReadFileRes::Ok(data) => match 'try_17: {
Ok(Some(match bytes_to_str(&data) { Ok(v) => v, Err(e) => break 'try_17 Err(e) }))
} { Ok(v) => v, Err(Malformed { .. }) => None, },
_ => None,
}
}

pub(crate) fn raw_load_gitdir_text_exclude(ig: &mut Ignore, repo_dir: &[u8], ptr_text: &str, base: &[u8], bkind: BaseKind, report_non_utf8: bool, quiet_dir: bool, bad: &mut Option<Str>, errors: &mut Vec<Str>) {
let (gitdir, common_path) = match gitfile_paths(repo_dir, ptr_text) {
Some(value) => value,
None => return,
};
let excl: Bytes = gitfile_exclude_path(&gitdir, &raw_read_text_quiet(&common_path));
apply_read_res_opt(ig, base, bkind, &raw_read_file_res(&excl, true, quiet_dir), Tier::Exclude, &excl, report_non_utf8, bad, errors);
}

pub(crate) fn raw_load_git_exclude(ig: &mut Ignore, dir: &[u8], base: &[u8], bkind: BaseKind, git_kind: FileKind, report_non_utf8: bool, quiet_dir: bool, bad: &mut Option<Str>, errors: &mut Vec<Str>) {
let git_path: Bytes = join_path_bytes(dir, b".git");
let eff: FileKind = match git_kind {
FileKind::Symlink => match 'try_18: {
Ok((match raw_stat_at(&git_path, true) { Ok(v) => v, Err(e) => break 'try_18 Err(e) }).kind)
} { Ok(v) => v, Err(IoError { .. }) => FileKind::Other, },
_ => git_kind,
};
if matches!(eff, FileKind::Dir) {
let excl: Bytes = join_path_bytes(&git_path, b"info/exclude");
apply_read_res_opt(ig, base, bkind, &raw_read_file_res(&excl, true, quiet_dir), Tier::Exclude, &excl, report_non_utf8, bad, errors);
} else if matches!(eff, FileKind::File) {
if let Some(ptr) = raw_read_text_quiet(&git_path) {
raw_load_gitdir_text_exclude(ig, dir, &ptr, base, bkind, report_non_utf8, quiet_dir, bad, errors);
}
}
}

pub(crate) fn resolve_raw_dir(dir: &[u8]) -> Bytes {
let mut utf8_end: u64 = 0;
let mut i: u64 = 0;
while i < dir.len() as u64 {
let mut j: u64 = i;
while j < dir.len() as u64 && dir[j as usize] != 47 {
j = j + 1;
}
let ok: bool = match 'try_21: {
match rt::bytes::validate_utf8(&dir[i as usize..j as usize]) { Ok(v) => v, Err(e) => break 'try_21 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Malformed { .. }) => false, };
if !ok {
break;
}
utf8_end = j;
while j < dir.len() as u64 && dir[j as usize] == 47 {
j = j + 1;
}
i = j;
}
if utf8_end > 0 && let Some(pfx) = decode_utf8_line(&dir[..utf8_end as usize]) {
let resolved: Option<Str> = match 'try_23: {
Ok(Some(match rt::sys::fs::resolve(&pfx) { Ok(v) => v, Err(e) => break 'try_23 Err(e) }))
} { Ok(v) => v, Err(IoError { .. }) => None, };
if let Some(r) = &resolved {
if utf8_end == dir.len() as u64 {
return raw_bytes_from_str(r);
}
let mut joined: Bytes = Bytes::with_capacity((r.len() as u64 + (dir.len() as u64 - utf8_end) + 1) as usize);
rt::push_bytes(&mut joined, r.as_bytes());
if dir[utf8_end as usize] != 47 && (r.is_empty() || r.as_bytes()[r.len() - 1] != b'/') {
rt::push_byte(&mut joined, 47);
}
rt::push_bytes(&mut joined, &dir[utf8_end as usize..dir.len()]);
return normalize_raw_path(&joined);
}
}
if !dir.is_empty() && dir[0] == 47 {
return normalize_raw_path(dir);
}
let cwd_opt: Option<Str> = match 'try_24: {
Ok(Some(match rt::sys::fs::resolve(".") { Ok(v) => v, Err(e) => break 'try_24 Err(e) }))
} { Ok(v) => v, Err(IoError { .. }) => None, };
if let Some(cwd) = &cwd_opt && !cwd.is_empty() {
let joined: Bytes = join_path_bytes(cwd.as_bytes(), dir);
return normalize_raw_path(&joined);
}
normalize_raw_path(dir)
}

pub(crate) fn raw_ensure_global_ignore(global_ig: &mut Ignore, global_loaded: &mut bool, global_ignore: &Option<Str>) {
if *global_loaded {
return;
}
*global_loaded = true;
if let Some(p) = global_ignore && !p.is_empty() {
let raw_opt: Option<Bytes> = match read_ignore_path_bytes(p.as_bytes()) { Ok(v) => v, Err(Errno { .. }) => read_bytes_quiet(p), };
if let Some(raw) = &raw_opt {
global_ig.add_bytes_tiered_raw(b"", BaseKind::UnderRoot, raw, Tier::Global);
}
}
}

/// Shared root-ignore loader for both `RawWalk` and `build_root_ignore_options` (`bgrep`).
pub(crate) fn raw_load_root_ignores_into(ig: &mut Ignore, global_ig: &mut Ignore, global_loaded: &mut bool, repo: &mut bool, dir: &[u8], local_git: Option<FileKind>, policy: GitIgnorePolicy, global_ignore: &Option<Str>, eager_global: bool, report_non_utf8: bool, tool: ToolIgnore, iopts: IgnoreOptions, bad: &mut Option<Str>, errors: &mut Vec<Str>) {
let case_mode: CaseMode = if iopts.ignore_file_case_insensitive {
CaseMode::Insensitive
} else {
CaseMode::Sensitive
};
ig.set_fold(case_mode);
global_ig.set_fold(case_mode);
let canon: Bytes = resolve_raw_dir(dir);
let ancestors: Vec<RawAncestor> = collect_ancestors_bytes(&canon);
let mut anc_git: Option<(u64, FileKind)> = None;
if matches!(local_git, None) && !matches!(policy, GitIgnorePolicy::Never) {
for i in 0..ancestors.len() as u64 {
let probe: Bytes = join_path_bytes(&ancestors[i as usize].dir, b".git");
let res: Option<FileKind> = match 'try_26: {
Ok(Some((match raw_stat_at(&probe, false) { Ok(v) => v, Err(e) => break 'try_26 Err(e) }).kind))
} { Ok(v) => v, Err(IoError { .. }) => None, };
if let Some(kind) = res {
anc_git = Some((i, kind));
break;
}
}
}
let (is_repo, jobs) = plan_root_ignores(dir, &ancestors, local_git, anc_git, policy, tool, iopts);
let quiet_dir: bool = matches!(tool, ToolIgnore::Rgignore);
*repo = is_repo;
if (*repo || (eager_global && !matches!(policy, GitIgnorePolicy::Never))) && !iopts.no_ignore_global {
raw_ensure_global_ignore(global_ig, global_loaded, global_ignore);
}
for job in jobs.iter() {
match job {
RootIgnoreJob::GitExclude { dir: gd, base, bkind, kind } => raw_load_git_exclude(ig, gd, base, *bkind, *kind, report_non_utf8, quiet_dir, bad, errors),
RootIgnoreJob::File { path, base, bkind, tier } => apply_read_res_opt(ig, base, *bkind, &raw_read_file_res(path, true, quiet_dir), *tier, path, report_non_utf8, bad, errors),
}
}
}

pub(crate) fn load_at_tier(ig: &mut Ignore, dir: &DirFd, display_dir: &[u8], dir_rel: &[u8], leaf: &[u8], tier: Tier, optional: bool, report_non_utf8: bool, quiet_dir: bool, bad: &mut Option<Str>, errors: &mut Vec<Str>) {
match read_at_res(dir, leaf, optional, quiet_dir) {
ReadFileRes::Skip => {},
res => {
let full: Bytes = join_path_bytes(display_dir, leaf);
apply_read_res_opt(ig, dir_rel, BaseKind::UnderRoot, &res, tier, &full, report_non_utf8, bad, errors);
},
}
}

/// Loads a directory's own ignore files (`.git/info/exclude`, `.gitignore`, `.ignore`, and the
/// tool's private file: `.rgignore` or `.fdignore`) directly via open `dir` (`openat`, safe past
/// `PATH_MAX`). Every one is optional: an unreadable ignore file is skipped silently and the walk
/// carries on, matching `ripgrep` (only a missing directory or a malformed entry is an error).
pub(crate) fn load_open_dir_ignores_into(ig: &mut Ignore, dir: &DirFd, display_dir: &[u8], dir_rel: &[u8], dots: DirMeta, policy: GitIgnorePolicy, in_repo: bool, load_git_excl: bool, report_non_utf8: bool, tool: ToolIgnore, iopts: IgnoreOptions, bad: &mut Option<Str>, errors: &mut Vec<Str>) {
ig.set_fold(if iopts.ignore_file_case_insensitive {
CaseMode::Insensitive
} else {
CaseMode::Sensitive
});
let quiet_dir: bool = matches!(tool, ToolIgnore::Rgignore);
if load_git_excl && !iopts.no_ignore_exclude && let Some(gk) = dots.local_git && !matches!(policy, GitIgnorePolicy::Never) {
match gk {
FileKind::Dir => load_at_tier(ig, dir, display_dir, dir_rel, b".git/info/exclude", Tier::Exclude, true, report_non_utf8, quiet_dir, bad, errors),
FileKind::File => {
if let ReadFileRes::Ok(data) = read_at_res(dir, b".git", true, false) {
if let Some(ptr) = decode_utf8_line(&data) {
raw_load_gitdir_text_exclude(ig, display_dir, &ptr, dir_rel, BaseKind::UnderRoot, report_non_utf8, quiet_dir, bad, errors);
}
}
},
FileKind::Symlink => raw_load_git_exclude(ig, display_dir, dir_rel, BaseKind::UnderRoot, gk, report_non_utf8, quiet_dir, bad, errors),
FileKind::Other => {},
}
}
if dots.has_gitignore && !matches!(policy, GitIgnorePolicy::Never) && (in_repo || matches!(policy, GitIgnorePolicy::Always)) {
load_at_tier(ig, dir, display_dir, dir_rel, b".gitignore", Tier::Gitignore, true, report_non_utf8, quiet_dir, bad, errors);
}
if !iopts.no_ignore_dot {
if dots.has_ignore {
load_at_tier(ig, dir, display_dir, dir_rel, b".ignore", Tier::Ignore, true, report_non_utf8, quiet_dir, bad, errors);
}
if matches!(tool, ToolIgnore::Rgignore) && dots.has_rgignore {
load_at_tier(ig, dir, display_dir, dir_rel, b".rgignore", Tier::Rgignore, true, report_non_utf8, quiet_dir, bad, errors);
}
if matches!(tool, ToolIgnore::FdIgnore) && dots.has_fdignore {
load_at_tier(ig, dir, display_dir, dir_rel, b".fdignore", Tier::FdIgnore, true, report_non_utf8, quiet_dir, bad, errors);
}
}
}

pub(crate) fn raw_walk_push(w: &mut RawWalk, dir: Bytes, rel: Bytes, depth: u64) {
let fd: DirFd = match rt::DirFd::open_path_bytes(&dir, depth == 0) { Ok(v) => v, Err(Errno { .. }) => {
note_walk_err(&mut w.bad, &mut w.errors, lossy_path_bytes(&dir));
return;
}, };
let mut fd_scope = Scoped::new(fd, rt::DirFd::close_quiet);
let fd = &mut *fd_scope;
if depth > 0 && w.opts.one_file_system && w.core.one_fs {
if let Some(d) = dir_dev(fd) && d != w.core.root_dev {
return;
}
}
let scan_ig: bool = !w.opts.no_ignore;
let drop_hid: bool = !w.opts.hidden && !scan_ig && w.opts.excludes.is_empty();
let lcfg: RawListConfig = RawListConfig { scan_ignore_dots: scan_ig, sort_entries: w.opts.sorted, drop_hidden: drop_hid, files_and_dirs_only: false, drop_hidden_dirs: false, nul_terminate: false, filter_files: false, follow: false, want_meta: false };
let (mut slab, mut entries) = take_frame_bufs(&mut w.core, 256);
let dm: DirMeta = match list_dir_raw(fd, lcfg, |_leaf| true, &mut w.core.dent_buf, &mut slab, &mut entries) { Ok(v) => v, Err(Errno { .. }) => {
note_walk_err(&mut w.bad, &mut w.errors, lossy_path_bytes(&dir));
return;
}, };
let mark: (u64, u64) = w.ig.mark();
let prev_repo: bool = w.repo;
let mut prev_git_floor: u64 = w.ig.peek_repo();
if scan_ig {
let dv = &dir[..];
let rv = &rel[..];
let report_non_utf8: bool = w.opts.ignore.report_non_utf8 || matches!(w.opts.tool, ToolIgnore::FdIgnore);
let mut load_nested_git: bool = false;
if rv.is_empty() {
{ let policy = w.opts.gitignore; let tool = w.opts.tool; let iopts = w.opts.ignore; raw_load_root_ignores_into(&mut w.ig, &mut w.core.global_ig, &mut w.core.global_loaded, &mut w.repo, dv, dm.local_git, policy, &w.opts.global_ignore, false, report_non_utf8, tool, iopts, &mut w.bad, &mut w.errors) };
} else if matches!(dm.local_git, Some(_)) && !matches!(w.opts.gitignore, GitIgnorePolicy::Never) {
w.repo = true;
prev_git_floor = w.ig.enter_repo();
if !w.opts.ignore.no_ignore_global {
raw_ensure_global_ignore(&mut w.core.global_ig, &mut w.core.global_loaded, &w.opts.global_ignore);
}
load_nested_git = true;
}
if rv.is_empty() || !matches!(dm.local_git, None) || dm.has_gitignore || dm.has_ignore || dm.has_rgignore || dm.has_fdignore {
{ let policy = w.opts.gitignore; let in_repo = w.repo; let tool = w.opts.tool; let iopts = w.opts.ignore; load_open_dir_ignores_into(&mut w.ig, fd, dv, rv, dm, policy, in_repo, load_nested_git, report_non_utf8, tool, iopts, &mut w.bad, &mut w.errors) };
}
}
push_walk_frame(&mut w.core, dir, rel, slab, entries, mark, depth, prev_repo, prev_git_floor);
}

impl RawWalk {
/// The next entry in depth-first order with lossless raw OS path bytes, or `None` when done.
pub fn next(&mut self) -> Option<RawEntry> {
let cfg: WalkCfg = WalkCfg { hidden: self.opts.hidden, no_ignore: self.opts.no_ignore, max_depth: self.opts.max_depth, enter_git: self.opts.enter_git, tool: self.opts.tool };
if !self.core.pending.is_empty() {
let p: PendingRawDir = self.core.pending.pop().expect("pop of an empty buffer");
raw_walk_push(self, p.dir, p.rel, p.depth);
}
loop {
match walk_step_pure(cfg, &self.opts.excludes, &mut self.core, &mut self.ig, &mut self.repo, &mut self.bad, &mut self.errors) {
NextStep::Yield(entry) => return Some(entry),
NextStep::NeedRoot => {
if self.root_at >= self.opts.roots.len() as u64 {
return None;
}
let root: Bytes = rt::clone_vec(&self.opts.roots[self.root_at as usize]);
self.root_at = self.root_at.wrapping_add(1);
let st: Stat = match raw_root_stat(&root) { Ok(v) => v, Err(IoError { .. }) => {
note_walk_err(&mut self.bad, &mut self.errors, lossy_path_bytes(&root));
continue;
}, };
self.core.one_fs = self.opts.one_file_system;
self.core.root_dev = if self.core.one_fs {
root_dev_of(&root)
} else {
0
};
match classify_root_stat(root, st, cfg.max_depth) {
RootAction::PushDir(dir) => raw_walk_push(self, dir, Bytes::new(), 0),
RootAction::Yield(entry) => return Some(entry),
RootAction::Skip => {},
}
},
}
}
}
}

/// Immutable root ignore state built once per walked root, safely shared read-only across workers.
/// `custom_on` is `--ignore-files` (true) versus `--no-ignore-files`, which drops every
/// `--ignore-file` rule even one named after it; `custom_fold` is
/// `--ignore-file-case-insensitive` for those rules.
#[derive(Clone, Debug)]
pub struct RootIgnore {
pub root: Ignore,
pub global: Ignore,
pub custom: Ignore,
pub in_repo: bool,
pub custom_on: bool,
pub custom_fold: bool,
}

impl RootIgnore {
pub fn empty() -> RootIgnore {
RootIgnore { root: Ignore::empty(), global: Ignore::empty(), custom: Ignore::empty(), in_repo: false, custom_on: true, custom_fold: false }
}
}

impl RootIgnore {
/// Appends custom ignore-file bytes (`--ignore-file`) into `r.custom` (evaluated after local
/// `.gitignore`/`.ignore`/`.rgignore` rules and active even under `--no-ignore`). `base` is the
/// walked root's path relative to the cwd (empty for `.` or the cwd itself), so a leading `/`
/// anchors where `ripgrep` anchors it: for `--ignore-file ig sub`, `/sub/x.txt` matches.
pub fn add_custom_ignore_bytes(&mut self, base: &[u8], data: &[u8]) {
if !self.custom_on {
return;
}
{ let case_mode = if self.custom_fold {
CaseMode::Insensitive
} else {
CaseMode::Sensitive
}; self.custom.set_fold(case_mode) };
let kind: BaseKind = if base.is_empty() {
BaseKind::UnderRoot
} else {
BaseKind::Ancestor
};
self.custom.add_bytes_tiered_raw(base, kind, data, Tier::Gitignore);
}
}

impl RootIgnore {
/// Whether `r` carries any root, custom, or global ignore rules.
#[inline]
pub fn has_any_rules(&self) -> bool {
self.root.has_any_rules() || self.custom.has_any_rules() || self.global.has_any_rules()
}
}

/// Per-directory inherited nested ignore state below a walked root (`ig_slot` stays empty with
/// zero heap allocations until a subdirectory introduces its own ignore rules or nested `.git`).
#[derive(Clone, Debug)]
pub struct DirIgnore {
pub in_repo: bool,
pub hide_root_git: bool,
pub(crate) ig_slot: Vec<Ignore>,
}

impl DirIgnore {
pub fn root(in_repo: bool) -> DirIgnore {
DirIgnore { in_repo, hide_root_git: false, ig_slot: Vec::new() }
}
}

impl DirIgnore {
pub fn has_rules(&self) -> bool {
!self.ig_slot.is_empty()
}
}

impl DirIgnore {
pub fn clone_state(&self) -> DirIgnore {
let mut slot: Vec<Ignore> = Vec::new();
if !self.ig_slot.is_empty() {
slot.push(self.ig_slot[0].clone());
}
DirIgnore { in_repo: self.in_repo, hide_root_git: self.hide_root_git, ig_slot: slot }
}
}

/// A serial walk's cut-back point on a `DirIgnore`: the rule and base marks of its first slot,
/// that slot's repository floor, and the repository flags, all read before a directory's own
/// ignore files extend the state for its subtree.
#[derive(Clone, Copy, Debug)]
pub struct DirIgnoreMark {
pub has_slot: bool,
pub rule: u64,
pub base: u64,
pub git_floor: u64,
pub in_repo: bool,
pub hide_root_git: bool,
}

impl DirIgnore {
/// Records where [[DirIgnore.rollback]] cuts `dig` back once a directory's subtree is done, so a
/// depth-first walk extends one stack in place instead of cloning it per queued parallel job.
pub fn checkpoint(&self) -> DirIgnoreMark {
let mut rule: u64 = 0;
let mut base: u64 = 0;
let mut floor: u64 = 0;
let has: bool = !self.ig_slot.is_empty();
if has {
let (b, r) = self.ig_slot[0].mark();
base = b;
rule = r;
floor = self.ig_slot[0].peek_repo();
}
DirIgnoreMark { has_slot: has, rule, base, git_floor: floor, in_repo: self.in_repo, hide_root_git: self.hide_root_git }
}
}

impl DirIgnore {
/// Cuts `dig` back to `mark`: a first slot the directory introduced is dropped, rules its own
/// ignore files appended are rewound, and the repository flags and floor resume as they were.
pub fn rollback(&mut self, mark: DirIgnoreMark) {
if mark.has_slot {
if !self.ig_slot.is_empty() {
self.ig_slot[0].rewind((mark.base, mark.rule));
self.ig_slot[0].restore_repo(mark.git_floor);
}
} else if !self.ig_slot.is_empty() {
self.ig_slot.truncate(0);
}
self.in_repo = mark.in_repo;
self.hide_root_git = mark.hide_root_git;
}
}

/// Builds the immutable `RootIgnore` for `root_path` honoring `iopts`, with `.rgignore` as the
/// tool file.
pub fn build_root_ignore_options(root_path: &[u8], root_dir: &DirFd, dots: DirMeta, policy: GitIgnorePolicy, global_ignore: &Option<Str>, iopts: IgnoreOptions, errors: &mut Vec<Str>) -> RootIgnore {
build_root_ignore_with_tool_options(root_path, root_dir, dots, policy, global_ignore, ToolIgnore::Rgignore, iopts, errors)
}

impl DirIgnore {
/// Extends `dig` from open subdirectory `dir` honoring `iopts`, with `.rgignore` as the tool
/// file: `extend_dir_ignore_with_tool_options` says how, once.
pub fn extend_in_dir_options(&mut self, dir: &DirFd, display_dir: &[u8], dir_rel: &[u8], dots: DirMeta, policy: GitIgnorePolicy, iopts: IgnoreOptions, errors: &mut Vec<Str>) -> bool {
extend_dir_ignore_with_tool_options(self, dir, display_dir, dir_rel, dots, policy, ToolIgnore::Rgignore, iopts, errors)
}
}

impl RootIgnore {
/// Zero-alloc check of whether raw dirent `(parent_rel, name)` is ignored under `(root_ig, dig)`.
#[inline]
pub fn is_ignored_entry(&self, dig: &DirIgnore, parent_rel: &[u8], name: &[u8], kind: EntryKind, scratch: &mut EntryScratch) -> bool {
match self.entry_verdict(dig, parent_rel, name, kind, scratch) {
Some(value) => value,
None => false,
}
}
}

impl RootIgnore {
/// Three-way ignore verdict for raw dirent `(parent_rel, name)` under `(root_ig, dig)`:
/// `Some(true)` when ignored, `Some(false)` when a `!` rule re-includes it, `None` when no rule
/// matched. The whitelist half also un-hides dot-entries, exactly like `ripgrep`.
pub fn entry_verdict(&self, dig: &DirIgnore, parent_rel: &[u8], name: &[u8], kind: EntryKind, scratch: &mut EntryScratch) -> Option<bool> {
let has_sub: bool = !dig.ig_slot.is_empty();
let has_custom: bool = self.custom.has_any_rules();
if !self.root.has_any_rules() && !has_sub && !has_custom && (!dig.in_repo || !self.global.has_any_rules()) {
return None;
}
let d_ver: Option<(u8, bool)> = if has_sub {
ignore_verdict_ranked_entry(&dig.ig_slot[0], parent_rel, name, kind, false, scratch)
} else {
None
};
if let Some(dv) = d_ver && dv.0 >= self.root.max_tier {
return Some(dv.1);
}
let r_ver: Option<(u8, bool)> = if self.root.has_any_rules() {
ignore_verdict_ranked_entry(&self.root, parent_rel, name, kind, dig.hide_root_git || !dig.in_repo, scratch)
} else {
None
};
match d_ver {
Some(dv) => match r_ver {
Some(rv) => return Some((if dv.0 >= rv.0 {
dv.1
} else {
rv.1
})),
None => return Some(dv.1),
},
None => if let Some(rv) = r_ver {
return Some(rv.1);
},
}
if has_custom {
if let Some(value) = ignore_verdict_entry(&self.custom, parent_rel, name, kind, scratch) {
return Some(value);
}
}
if !dig.in_repo || !self.global.has_any_rules() {
return None;
}
ignore_verdict_entry(&self.global, parent_rel, name, kind, scratch)
}
}
