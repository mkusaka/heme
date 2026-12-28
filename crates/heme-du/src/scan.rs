//! `apps/bdu/scan.blood`.
use crate::*;

pub const STAT_FLAGS: i32 = if cfg!(target_os = "macos") {
rt::os::AT_SYMLINK_NOFOLLOW | rt::os::AT_REALDEV
} else {
rt::os::AT_SYMLINK_NOFOLLOW
};

pub const STATX_FLAGS: i32 = rt::os::AT_SYMLINK_NOFOLLOW | rt::os::AT_STATX_DONT_SYNC;

pub const DENT_BUF_BYTES: u64 = 32768;

pub const DARWIN_UF_COMPRESSED: u32 = 0x0000_0020;

pub const DARWIN_SF_FIRMLINK: u32 = 0x0080_0000;

pub const DARWIN_SF_DATALESS: u32 = 0x4000_0000;

pub const CACHEDIR_SIG: &str = "Signature: 8a477f597d28d172789f06886806bc55";

pub const SLOW_SCAN_INTERVAL_NS: u64 = 2_000_000_000;

/// The Darwin bulk request and its record decoder are `walk`'s (one source of truth for Apple's
/// record layout); this scanner only maps their neutral result onto its own tree model.
#[derive(Clone, Copy, Debug)]
pub struct RawEntry {
pub name_off: u32,
pub name_len: u16,
pub kind: EntryKind,
pub exclude: ExcludeKind,
pub dsize: u64,
pub asize: u64,
pub dev: u64,
pub ino: u64,
pub nlink: u32,
pub mtime: i64,
pub read_err: bool,
pub flags_extra: u16,
pub child_ticket: u32,
pub errno_code: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct RawDirMeta {
pub own_dsize: u64,
pub own_asize: u64,
pub dev: u64,
pub mtime: i64,
pub read_err: bool,
pub flags_extra: u16,
pub has_own: bool,
pub errno_code: i32,
pub ino: u64,
}

#[derive(Debug)]
pub struct ScanOpts {
pub one_file_system: bool,
pub exclude_caches: bool,
pub exclude_kernfs: bool,
pub threads: u64,
pub excludes: Vec<heme_walk::Glob>,
pub force_dt_unknown: bool,
pub show_progress: bool,
pub kern_dev: Option<u64>,
pub count_links: bool,
pub deref: bool,
pub deref_args: bool,
/// Record every non-directory entry's `(dev, ino, node)` for cross-operand dedup.
pub track_inodes: bool,
/// Stat helpers one directory may fan out to while no sibling worker runs. The root-chain peel
/// sets it to the plan's worker count and every forked worker sets it back to `1`, so one huge
/// flat directory is statted on every core without oversubscribing a wide tree.
pub stat_workers: u64,
}

impl ScanOpts {
pub fn default() -> ScanOpts {
ScanOpts { one_file_system: false, exclude_caches: false, exclude_kernfs: false, threads: 0, excludes: Vec::new(), force_dt_unknown: false, show_progress: false, kern_dev: None, count_links: false, deref: false, deref_args: false, track_inodes: false, stat_workers: 1 }
}
}

/// Worker count for one scan. `-L` walks serially so the per-worker ancestor/visited guard sees
/// the whole walk; the CLI plan and the TUI plan both resolve through this one rule.
pub fn scan_threads(opts: &ScanOpts) -> u64 {
if opts.deref {
1
} else {
opts.threads
}
}

impl ScanOpts {
pub fn clone_opts(&self) -> ScanOpts {
ScanOpts { one_file_system: self.one_file_system, exclude_caches: self.exclude_caches, exclude_kernfs: self.exclude_kernfs, threads: self.threads, excludes: rt::clone_vec(&self.excludes), force_dt_unknown: self.force_dt_unknown, show_progress: self.show_progress, kern_dev: self.kern_dev, count_links: self.count_links, deref: self.deref, deref_args: self.deref_args, track_inodes: self.track_inodes, stat_workers: self.stat_workers }
}
}

#[derive(Clone, Copy, Debug)]
pub struct ScanStats {
pub files: u64,
pub symlinks: u64,
pub dirs: u64,
pub errors: u64,
pub excluded: u64,
pub elapsed_ms: u64,
pub done: bool,
}

#[inline]
pub fn mode_to_kind(mode: u16) -> EntryKind {
let ft: u16 = mode & 0xF000;
if ft == 0x8000 {
EntryKind::File
} else if ft == 0x4000 {
EntryKind::Dir
} else if ft == 0xA000 {
EntryKind::Symlink
} else {
EntryKind::Other
}
}

#[inline]
pub fn dtype_to_kind(dtype: u8) -> EntryKind {
if dtype == 8 {
EntryKind::File
} else if dtype == 4 {
EntryKind::Dir
} else if dtype == 10 {
EntryKind::Symlink
} else {
EntryKind::Other
}
}

#[inline]
pub(crate) fn entry_kind_of_file_kind(kind: FileKind) -> EntryKind {
match kind {
FileKind::File => EntryKind::File,
FileKind::Dir => EntryKind::Dir,
FileKind::Symlink => EntryKind::Symlink,
FileKind::Other => EntryKind::Other,
}
}

pub fn darwin_stat_extra_flags(flags: u32) -> u16 {
(if (flags & DARWIN_SF_DATALESS) != 0 {
FLAG_DATALESS
} else {
0
}) | (if (flags & DARWIN_UF_COMPRESSED) != 0 {
FLAG_COMPRESSED
} else {
0
})
}

pub(crate) fn is_darwin_firmlink(st_flags: u32, one_file_system: bool) -> bool {
one_file_system && (st_flags & DARWIN_SF_FIRMLINK) != 0
}

#[inline]
pub fn is_other_fs(one_file_system: bool, entry_dev: u64, root_dev: u64) -> bool {
one_file_system && entry_dev != root_dev
}

#[inline]
pub fn u64_blocks_to_disk_bytes(bu: u64) -> u64 {
if bu > u64::MAX / 512 {
u64::MAX
} else {
bu * 512
}
}

pub fn blocks_to_disk_bytes(b: i64) -> u64 {
if b <= 0 {
0
} else {
u64_blocks_to_disk_bytes(b as u64)
}
}

pub fn stat_disk_bytes(st: CStat) -> u64 {
blocks_to_disk_bytes(rt::sys::stat_blocks(st))
}

pub fn stat_apparent_bytes(st: CStat) -> u64 {
let sz: i64 = rt::sys::stat_size(st);
if sz > 0 {
sz as u64
} else {
0
}
}

pub fn clamp_nlink_u32(nl: u64) -> u32 {
if nl == 0 {
1
} else if nl > 0xFFFF_FFFF {
0xFFFF_FFFF
} else {
nl as u32
}
}

pub fn stat_extra_flags(st: CStat) -> u16 {
if cfg!(target_os = "macos") {
darwin_stat_extra_flags(rt::sys::stat_flags(st))
} else {
0
}
}

pub fn job_path_str(job: &heme_walk::DirJob) -> Str {
bytes_to_str_lossy(&job.path_cstr, 0, job.full_len())
}

pub fn job_child_path_str(job: &heme_walk::DirJob, raw_leaf: &[u8]) -> Str {
let plen: u64 = job.full_len();
if raw_leaf.is_empty() {
return bytes_to_str_lossy(&job.path_cstr, 0, plen);
}
let mut out: Bytes = Bytes::with_capacity((plen + raw_leaf.len() as u64 + 1) as usize);
if plen > 0 {
rt::push_bytes(&mut out, &job.path_cstr[..plen as usize]);
}
push_path_sep_if_needed(&mut out);
rt::push_bytes(&mut out, raw_leaf);
bytes_to_str_lossy(&out, 0, out.len() as u64)
}

pub(crate) fn is_win_sep_mode(verbatim: bool, b: u8) -> bool {
if verbatim {
b == b'\\'
} else {
b == b'/' || b == b'\\'
}
}

pub fn has_trailing_sep_bytes_in(flavor: PathFlavor, raw: &[u8]) -> bool {
match flavor {
PathFlavor::Posix => raw.len() > 1 && raw[raw.len() - 1] == b'/',
PathFlavor::Windows => {
if raw.len() <= 1 {
return false;
}
let wp: WinPrefix = rt::path::parse_win_prefix(raw);
let verb: bool = rt::path::win_kind_seps_literal(wp.kind);
let min_end: u64 = if wp.has_root {
wp.root_end
} else if wp.prefix_end > 0 {
wp.prefix_end
} else {
1
};
raw.len() as u64 > min_end && is_win_sep_mode(verb, raw[raw.len() - 1])
},
}
}

pub fn has_trailing_slash_bytes(raw: &[u8]) -> bool {
has_trailing_sep_bytes_in(rt::path::host_flavor(), raw)
}

pub fn clean_root_bytes_in(flavor: PathFlavor, raw: &[u8]) -> Bytes {
let mut end: u64 = raw.len() as u64;
match flavor {
PathFlavor::Posix => {
while end > 1 && raw[(end - 1) as usize] == b'/' {
end -= 1;
}
},
PathFlavor::Windows => {
let wp: WinPrefix = rt::path::parse_win_prefix(raw);
let verb: bool = rt::path::win_kind_seps_literal(wp.kind);
let min_end: u64 = if wp.has_root {
wp.root_end
} else if wp.prefix_end > 0 {
wp.prefix_end
} else {
1
};
while end > min_end && is_win_sep_mode(verb, raw[(end - 1) as usize]) {
end -= 1;
}
},
}
let mut out: Bytes = Bytes::with_capacity(end as usize);
if end > 0 {
rt::push_bytes(&mut out, &raw[..end as usize]);
}
out
}

pub fn clean_root_bytes(raw: &[u8]) -> Bytes {
clean_root_bytes_in(rt::path::host_flavor(), raw)
}

pub fn is_exact_dev_bytes(raw: &[u8]) -> bool {
let mut i: u64 = 0;
while i < raw.len() as u64 && raw[i as usize] == b'/' {
i += 1;
}
if i == 0 {
return false;
}
let mut end: u64 = raw.len() as u64;
while end > i && raw[(end - 1) as usize] == b'/' {
end -= 1;
}
end - i == 3 && raw[i as usize] == b'd' && raw[(i + 1) as usize] == b'e' && raw[(i + 2) as usize] == b'v'
}

pub(crate) fn is_dev_child_of_root(job: &heme_walk::DirJob, leaf: &[u8]) -> bool {
let plen: u64 = job.full_len();
if plen == 0 || leaf.len() != 3 || leaf[0] != b'd' || leaf[1] != b'e' || leaf[2] != b'v' {
return false;
}
for i in 0..plen {
if job.path_cstr[i as usize] != b'/' {
return false;
}
}
true
}

pub(crate) fn probe_dev_fs_dev() -> Option<u64> {
let mut stx: StatxBuf = rt::os::zero_statx();
match 'try_6: {
let rdir: DirFd = match rt::DirFd::open_dir_nofollow("/") { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
let mut rdir_scope = Scoped::new(rdir, rt::DirFd::close_quiet);
let rdir = &mut *rdir_scope;
let ddir: DirFd = match rt::DirFd::open_dir_nofollow("/dev") { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
let mut ddir_scope = Scoped::new(ddir, rt::DirFd::close_quiet);
let ddir = &mut *ddir_scope;
let rd: u64 = (match stat_open_dir(rdir, &mut stx, false) { Ok(v) => v, Err(e) => break 'try_6 Err(e) }).dev;
let dd: u64 = (match stat_open_dir(ddir, &mut stx, false) { Ok(v) => v, Err(e) => break 'try_6 Err(e) }).dev;
Ok(if dd != rd {
Some(dd)
} else {
None
})
} { Ok(v) => v, Err(Errno { .. }) => None, }
}

pub fn stat_open_dir(dir: &DirFd, stx: &mut StatxBuf, want_mtime: bool) -> Result<RawDirMeta, Errno> {
if cfg!(target_os = "linux") {
dir.statx_self(if want_mtime {
rt::os::STATX_BLOCKS | rt::os::STATX_MTIME
} else {
rt::os::STATX_BLOCKS
}, stx)?;
Ok(RawDirMeta { own_dsize: u64_blocks_to_disk_bytes(stx.blocks), own_asize: 0, dev: stx.dev(), mtime: if want_mtime {
stx.mtime_sec
} else {
0
}, read_err: false, has_own: true, ino: stx.ino, flags_extra: 0, errno_code: 0 })
} else if cfg!(target_os = "macos") {
let st: CStat = match dir.fstatat(".", STAT_FLAGS) { Ok(v) => v, Err(Errno { code }) => if code == libc::EACCES {
dir.borrow().fstat()?
} else {
return Err(Errno { code });
}, };
Ok(RawDirMeta { own_dsize: stat_disk_bytes(st), own_asize: 0, dev: rt::sys::stat_dev(st), mtime: rt::sys::stat_mtime(st).sec, read_err: false, flags_extra: darwin_stat_extra_flags(rt::sys::stat_flags(st)), has_own: true, ino: rt::sys::stat_ino(st), errno_code: 0 })
} else {
let st: CStat = match dir.fstatat(".", STAT_FLAGS) { Ok(v) => v, Err(Errno { code }) => if code == libc::EACCES {
dir.borrow().fstat()?
} else {
return Err(Errno { code });
}, };
Ok(RawDirMeta { own_dsize: stat_disk_bytes(st), own_asize: 0, dev: rt::sys::stat_dev(st), mtime: if want_mtime {
rt::sys::stat_mtime(st).sec
} else {
0
}, read_err: false, flags_extra: 0, has_own: true, ino: rt::sys::stat_ino(st), errno_code: 0 })
}
}

/// Same-parent lstat with optional follow, so -L resolves a symlink operand to its target.
pub(crate) fn follow_stat_flags() -> i32 {
if cfg!(target_os = "macos") {
rt::os::AT_REALDEV
} else {
0
}
}

pub(crate) fn lstat_via_parent_bytes_follow(raw_path: &[u8], follow: bool) -> Result<CStat, i32> {
let flags: i32 = if follow {
follow_stat_flags()
} else {
STAT_FLAGS
};
if raw_path.is_empty() {
return Err(libc::ENOENT);
}
let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
let direct: Result<CStat, i32> = match 'try_7: {
Ok(Ok(match cwd.fstatat_bytes(raw_path, flags) { Ok(v) => v, Err(e) => break 'try_7 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let _ = rt::DirFd::into_raw(cwd);
match direct {
Ok(st) => return Ok(st),
Err(code) => if code != libc::ENAMETOOLONG {
return Err(code);
},
}
if raw_path.len() == 1 && raw_path[0] == b'/' {
return match 'try_8: {
let pdir: DirFd = match rt::DirFd::open_dir_bytes(b"/") { Ok(v) => v, Err(e) => break 'try_8 Err(e) };
let mut pdir_scope = Scoped::new(pdir, rt::DirFd::close_quiet);
let pdir = &mut *pdir_scope;
Ok(Ok(match pdir.fstatat(".", flags) { Ok(v) => v, Err(e) => break 'try_8 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
}
let (p_slice, l_slice) = match rt::bytes::rfind_byte(raw_path, b'/') {
None => (&raw_path[..0], raw_path),
Some(last_sl) => if last_sl == 0 {
(&raw_path[..1], &raw_path[1..raw_path.len()])
} else {
(&raw_path[..last_sl as usize], &raw_path[(last_sl + 1) as usize..raw_path.len()])
},
};
match 'try_9: {
let pdir: DirFd = if p_slice.is_empty() {
match rt::DirFd::open_dir_bytes(b".") { Ok(v) => v, Err(e) => break 'try_9 Err(e) }
} else {
match rt::DirFd::open_path_bytes(p_slice, true) { Ok(v) => v, Err(e) => break 'try_9 Err(e) }
};
let mut pdir_scope = Scoped::new(pdir, rt::DirFd::close_quiet);
let pdir = &mut *pdir_scope;
Ok(Ok(match pdir.fstatat_bytes(l_slice, flags) { Ok(v) => v, Err(e) => break 'try_9 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), }
}

pub fn lstat_via_parent_bytes(raw_path: &[u8]) -> Result<CStat, i32> {
lstat_via_parent_bytes_follow(raw_path, false)
}

/// Cheap `(dev, ino, kind)` for an operand, used to skip a root already walked inside an
/// earlier operand without opening or scanning it twice. With `-L` or `-H` the stat follows a
/// symlink operand, so `bdu -H link real` sees the shared target directory inode.
pub fn probe_root_ident(raw: &[u8], follow: bool) -> (u64, u64, EntryKind) {
let clean: Bytes = clean_root_bytes(raw);
match lstat_via_parent_bytes_follow(&clean, follow) {
Ok(st) => (rt::sys::stat_dev(st), rt::sys::stat_ino(st), mode_to_kind(rt::sys::stat_mode(st))),
Err(_) => (0, 0, EntryKind::Other),
}
}

pub(crate) fn failed_dir_meta_from_cstat(opts: &ScanOpts, st: CStat, root_dev: u64, err_code: i32) -> RawDirMeta {
if matches!(mode_to_kind(rt::sys::stat_mode(st)), EntryKind::Dir) {
let dev: u64 = rt::sys::stat_dev(st);
let fl: u32 = if cfg!(target_os = "macos") {
rt::sys::stat_flags(st)
} else {
0
};
if !(cfg!(target_os = "macos") && is_darwin_firmlink(fl, opts.one_file_system)) && !is_other_fs(opts.one_file_system, dev, root_dev) {
return RawDirMeta { own_dsize: stat_disk_bytes(st), own_asize: 0, dev, mtime: rt::sys::stat_mtime(st).sec, read_err: true, flags_extra: stat_extra_flags(st), has_own: true, errno_code: err_code, ino: rt::sys::stat_ino(st) };
}
}
RawDirMeta { own_dsize: 0, own_asize: 0, dev: root_dev, mtime: 0, read_err: true, errno_code: err_code, flags_extra: 0, has_own: false, ino: 0 }
}

pub(crate) fn open_active_job(opts: &ScanOpts, active: heme_walk::ActiveDirJob, root_dev: u64, pins: &DirPinPool, st: &mut CStat) -> (heme_walk::DirJob, Result<DirFd, RawDirMeta>) {
let heme_walk::ActiveDirJob { mut job, parent_dir } = active;
match parent_dir {
Some(pdir) => {
let loff: u64 = job.leaf_off as u64;
let nlen: u64 = job.leaf_len();
let res: Result<DirFd, i32> = match 'try_10: {
Ok(Ok(if job.follow_self {
match pdir.open_dir_at_in(&job.path_cstr, loff, nlen) { Ok(v) => v, Err(e) => break 'try_10 Err(e) }
} else {
match pdir.open_dir_at_nofollow_in(&job.path_cstr, loff, nlen) { Ok(v) => v, Err(e) => break 'try_10 Err(e) }
}))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match res {
Ok(dir) => {
rt::DirFd::close_quiet(pdir);
return (job, Ok(dir));
},
Err(code) => if code == libc::EMFILE {
rt::DirFd::close_quiet(pdir);
} else {
let err_own: RawDirMeta = if job.need_own_stat {
if (match 'try_11: {
match pdir.fstatat_in(&job.path_cstr, loff, nlen, st, STAT_FLAGS) { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }) {
failed_dir_meta_from_cstat(opts, *st, root_dev, code)
} else {
RawDirMeta { own_dsize: 0, own_asize: 0, dev: root_dev, mtime: 0, read_err: true, errno_code: code, flags_extra: 0, has_own: false, ino: 0 }
}
} else {
RawDirMeta { own_dsize: job.pre_own_dsize, own_asize: 0, dev: job.known_dev, mtime: 0, read_err: true, has_own: false, errno_code: code, ino: job.known_ino, flags_extra: 0 }
};
rt::DirFd::close_quiet(pdir);
return (job, Err(err_own));
},
}
},
None => {},
}
if job.follow_self && let Some(pin) = job.parent_pin {
// A symlinked directory has to be opened through its link, so the pinned nofollow handle
// cannot be used; release it and take the following path open below.
pins.release(pin);
job.parent_pin = None;
}
if let Some(pin) = job.parent_pin {
job.parent_pin = None;
let loff: u64 = job.leaf_off as u64;
let nlen: u64 = job.leaf_len();
let res: Result<DirFd, i32> = match 'try_12: {
Ok(Ok(match pins.open_dir_at_nofollow_in(pin, &job.path_cstr, loff, nlen) { Ok(v) => v, Err(e) => break 'try_12 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match res {
Ok(dir) => {
pins.release(pin);
return (job, Ok(dir));
},
Err(code) => if code == libc::EMFILE {
pins.release(pin);
} else {
let err_own: RawDirMeta = if job.need_own_stat {
if (match 'try_13: {
match pins.fstatat_in(pin, &job.path_cstr, loff, nlen, st, STAT_FLAGS) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }) {
failed_dir_meta_from_cstat(opts, *st, root_dev, code)
} else {
RawDirMeta { own_dsize: 0, own_asize: 0, dev: root_dev, mtime: 0, read_err: true, errno_code: code, flags_extra: 0, has_own: false, ino: 0 }
}
} else {
RawDirMeta { own_dsize: job.pre_own_dsize, own_asize: 0, dev: job.known_dev, mtime: 0, read_err: true, has_own: false, errno_code: code, ino: job.known_ino, flags_extra: 0 }
};
pins.release(pin);
return (job, Err(err_own));
},
}
}
let flen: u64 = job.full_len();
let res: Result<DirFd, i32> = match 'try_14: {
Ok(Ok(match rt::DirFd::open_path_bytes(&job.path_cstr[..flen as usize], job.follow_self) { Ok(v) => v, Err(e) => break 'try_14 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match res {
Ok(dir) => (job, Ok(dir)),
Err(code) => {
let err_own: RawDirMeta = if job.need_own_stat {
match lstat_via_parent_bytes(&job.path_cstr[..flen as usize]) {
Ok(st_f) => failed_dir_meta_from_cstat(opts, st_f, root_dev, code),
Err(_) => RawDirMeta { own_dsize: 0, own_asize: 0, dev: root_dev, mtime: 0, read_err: true, errno_code: code, flags_extra: 0, has_own: false, ino: 0 },
}
} else {
RawDirMeta { own_dsize: job.pre_own_dsize, own_asize: 0, dev: job.known_dev, mtime: 0, read_err: true, has_own: false, errno_code: code, ino: job.known_ino, flags_extra: 0 }
};
(job, Err(err_own))
},
}
}

#[derive(Debug)]
pub struct RootProbe {
pub clean: Str,
pub clean_raw: Bytes,
pub kern_dev: Option<u64>,
pub follow_root: bool,
pub can_open_dir: bool,
pub root_is_kernfs: bool,
pub root_is_cache: bool,
pub root_err: bool,
pub root_errno: i32,
pub root_kind: EntryKind,
pub own_d: u64,
pub own_a: u64,
pub mtime: i64,
pub root_dev: u64,
pub extra: u16,
pub root_ino: u64,
}

/// Zero-cost hook invoked strictly after active-path recording and before each directory `openat`.
pub trait OpenHook: Send + Sync {
fn before_open(&self, path: &[u8]);
}

#[derive(Clone, Copy, Debug)]
pub struct NoOpenHook {
}

impl OpenHook for NoOpenHook {
fn before_open(&self, path: &[u8]) {
let _ = *self;
let _ = path;
}
}

/// Pure sink notified on each 0-FD timed progress heartbeat on the waiting thread.
pub trait ProgressSink: Send + Sync {
fn emit_line(&mut self, msg: &[u8], fired_ns: u64);
}

/// No-op pure progress sink used as the type argument when `ProgressOut` writes to stderr.
#[derive(Clone, Copy, Debug)]
pub struct NoProgressSink {
}

impl ProgressSink for NoProgressSink {
fn emit_line(&mut self, msg: &[u8], fired_ns: u64) {
let _ = *self;
let _ = msg;
let _ = fired_ns;
}
}

/// Closed dispatch between writing heartbeats to stderr and forwarding to a pure `ProgressSink`.
#[derive(Debug)]
pub enum ProgressOut<P> {
Stderr,
Sink(P),
}

impl<P> ProgressOut<P> {
pub fn emit(&mut self, msg: &[u8], fired_ns: u64)
where P: ProgressSink {
let cur = std::mem::replace(self, ProgressOut::Stderr);
match cur {
ProgressOut::Stderr => rt::os::write_stderr(msg),
ProgressOut::Sink(mut sink) => {
sink.emit_line(msg, fired_ns);
*self = ProgressOut::Sink(sink);
},
}
}
}

pub fn probe_root_bytes_with_hook<H: OpenHook>(raw_root: &[u8], opts: &ScanOpts, want_mtime: bool, hook: &H) -> RootProbe {
let has_trail: bool = has_trailing_slash_bytes(raw_root);
let follow_root: bool = has_trail || opts.deref || opts.deref_args;
let clean_raw: Bytes = clean_root_bytes(raw_root);
let clean: Str = bytes_to_str_lossy(&clean_raw, 0, clean_raw.len() as u64);
let kern_dev: Option<u64> = if opts.exclude_kernfs {
probe_dev_fs_dev()
} else {
None
};
let mut can_open_dir: bool = false;
let mut root_is_kernfs: bool = false;
let mut root_is_cache: bool = false;
let mut open_errno: i32 = 0;
let mut stat_errno: i32 = 0;
let mut stx: StatxBuf = rt::os::zero_statx();
let mut root_meta_opt: Option<RawDirMeta> = None;
let mut root_kind: EntryKind = EntryKind::Dir;
let mut root_ino: u64 = 0;
hook.before_open(if follow_root {
raw_root
} else {
&clean_raw[..]
});
match 'try_15: {
let rdir: DirFd = if follow_root {
match rt::DirFd::open_dir_bytes(raw_root) { Ok(v) => v, Err(e) => break 'try_15 Err(e) }
} else {
match rt::DirFd::open_dir_nofollow_bytes(&clean_raw) { Ok(v) => v, Err(e) => break 'try_15 Err(e) }
};
can_open_dir = true;
let r: Option<RawDirMeta> = match 'try_16: {
Ok(Some(match stat_open_dir(&rdir, &mut stx, want_mtime) { Ok(v) => v, Err(e) => break 'try_16 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => {
stat_errno = code;
None
}, };
if let Some(rm) = r {
root_ino = rm.ino;
root_kind = EntryKind::Dir;
}
if opts.exclude_kernfs && (rdir.is_linux_kernfs() || is_exact_dev_bytes(&clean_raw) || (match r {
Some(rm) => kern_dev == Some(rm.dev),
None => false,
})) {
root_is_kernfs = true;
}
// `--exclude-caches` excludes a cache directory itself, so the scan root has to be asked
// the same question the parent of every other directory asks.
if opts.exclude_caches && matches!(r, Some(_)) && verify_cachedir_tag(&rdir) {
root_is_cache = true;
}
rt::DirFd::close_quiet(rdir);
root_meta_opt = r;
Ok(())
} { Ok(()) => {}, Err(Errno { code }) => {
open_errno = code;
if has_trail && code != libc::EACCES && code != libc::EPERM {
stat_errno = code;
} else {
match lstat_via_parent_bytes_follow(&clean_raw, follow_root) {
Ok(st) => {
root_kind = mode_to_kind(rt::sys::stat_mode(st));
root_ino = rt::sys::stat_ino(st);
root_meta_opt = Some(RawDirMeta { own_dsize: stat_disk_bytes(st), own_asize: if matches!(root_kind, EntryKind::Dir) {
0
} else {
stat_apparent_bytes(st)
}, dev: rt::sys::stat_dev(st), mtime: rt::sys::stat_mtime(st).sec, read_err: false, flags_extra: stat_extra_flags(st), has_own: true, ino: root_ino, errno_code: 0 });
},
Err(p_code) => {
stat_errno = if p_code != 0 {
p_code
} else {
code
};
},
}
}
}, };
let skipped_root: bool = root_is_kernfs || root_is_cache;
let (own_d, own_a, mtime, root_dev, extra, root_err) = match root_meta_opt {
Some(rm) => (if skipped_root {
0u64
} else {
rm.own_dsize
}, if skipped_root {
0u64
} else {
rm.own_asize
}, rm.mtime, rm.dev, rm.flags_extra, false),
None => (0, 0, 0, 0, 0, true),
};
let root_errno: i32 = if root_err {
if stat_errno != 0 {
stat_errno
} else {
libc::ENOENT
}
} else if matches!(root_kind, EntryKind::Dir) && !skipped_root && !can_open_dir {
if open_errno != 0 {
open_errno
} else {
libc::EACCES
}
} else {
0
};
RootProbe { clean, clean_raw, kern_dev, follow_root, can_open_dir, root_is_kernfs, root_is_cache, root_err, root_errno, root_kind, own_d, own_a, mtime, root_dev, extra, root_ino }
}

pub fn make_root_job_bytes(raw_root: &[u8], p: &RootProbe) -> heme_walk::DirJob {
let mut pc: Bytes = Bytes::with_capacity(raw_root.len() + 1);
if p.follow_root {
rt::push_bytes(&mut pc, raw_root);
} else {
rt::push_bytes(&mut pc, &p.clean_raw);
}
let end: u32 = pc.len() as u64 as u32;
rt::push_byte(&mut pc, 0);
heme_walk::DirJob { ticket: 0, parent_ticket: 0, entry_ord: 0, depth: 0, parent_pin: None, known_dev: p.root_dev, pre_own_dsize: p.own_d, path_cstr: pc, leaf_off: end, rel_off: end, need_own_stat: false, follow_self: p.follow_root, known_ino: p.root_ino, ancestors: Vec::new() }
}

pub fn format_slow_scan_line(active_path: &[u8], elapsed_secs: u64, files: u64, out: &mut Bytes) {
rt::push_bytes(out, "hdu: still scanning ".as_bytes());
if active_path.is_empty() {
rt::push_byte(out, b'.');
} else {
push_human_sanitized(active_path, 1024, out);
}
rt::push_bytes(out, " (".as_bytes());
rt::bytes::bytes_::push_u64(out, elapsed_secs);
rt::push_bytes(out, "s, ".as_bytes());
rt::bytes::bytes_::push_u64(out, files);
rt::push_bytes(out, " files)...\n".as_bytes());
}

pub const SLOW_SLOT_CAP: u64 = 512;

pub const CLI_FD_RESERVE: u64 = 4;

pub const TUI_FD_RESERVE: u64 = 7;

#[derive(Debug)]
#[repr(align(64))]
pub struct WorkerActiveSlot {
pub path: Bytes,
pub entered_ns: u64,
pub active: bool,
}

pub(crate) fn mk_worker_slot(prealloc: bool) -> Mutex<WorkerActiveSlot> {
let p: Bytes = if prealloc {
Bytes::with_capacity(SLOW_SLOT_CAP as usize)
} else {
Bytes::new()
};
rt::Mutex::<WorkerActiveSlot>::new(WorkerActiveSlot { path: p, entered_ns: 0, active: false })
}

#[derive(Debug)]
pub struct SlowQuad {
pub s0: Mutex<WorkerActiveSlot>,
pub s1: Mutex<WorkerActiveSlot>,
pub s2: Mutex<WorkerActiveSlot>,
pub s3: Mutex<WorkerActiveSlot>,
}

pub(crate) fn mk_slow_quad(enabled: bool, base: u64, w: u64) -> SlowQuad {
SlowQuad { s0: mk_worker_slot(enabled && w > base), s1: mk_worker_slot(enabled && w > base + 1), s2: mk_worker_slot(enabled && w > base + 2), s3: mk_worker_slot(enabled && w > base + 3) }
}

pub(crate) fn close_slow_quad(q: SlowQuad) {
let SlowQuad { s0, s1, s2, s3 } = q;
let _ = rt::Mutex::<WorkerActiveSlot>::into_inner(s0);
let _ = rt::Mutex::<WorkerActiveSlot>::into_inner(s1);
let _ = rt::Mutex::<WorkerActiveSlot>::into_inner(s2);
let _ = rt::Mutex::<WorkerActiveSlot>::into_inner(s3);
}

pub(crate) fn quad_slot(q: &SlowQuad, sub: u64) -> &Mutex<WorkerActiveSlot> {
match sub {
0 => &q.s0,
1 => &q.s1,
2 => &q.s2,
_ => &q.s3,
}
}

#[derive(Clone, Copy, Debug)]
pub struct SlowCfg {
pub enabled: bool,
pub workers: u64,
pub start_ns: u64,
pub interval_ns: u64,
}

/// Cache-line-isolated per-worker active-path tracker (`walk.MAX_WORKERS = 32` inline slots;
/// zero heap allocation when `enabled == false`, 512 B pre-sized per active worker when enabled).
/// Structurally linear via its atomic/mutex fields and `Portable + Shareable` across `fork`.
#[derive(Debug)]
pub struct SlowProgress {
pub cfg: SlowCfg,
pub next_report_ns: Atomic<u64>,
pub scanned_files: Atomic<u64>,
pub scanned_dirs: Atomic<u64>,
pub scanned_bytes: Atomic<u64>,
/// Set by a TUI quit or rescan: every worker stops before its next directory.
pub cancelled: Atomic<u32>,
/// `1` while no scan runs: a TUI scan clears it at its start and its thread sets it at the end.
pub finished: Atomic<u32>,
pub q0: SlowQuad,
pub q1: SlowQuad,
pub q2: SlowQuad,
pub q3: SlowQuad,
pub q4: SlowQuad,
pub q5: SlowQuad,
pub q6: SlowQuad,
pub q7: SlowQuad,
}

pub(crate) fn slow_slot(prog: &SlowProgress, idx: u64) -> &Mutex<WorkerActiveSlot> {
let sub: u64 = idx & 3;
match idx >> 2u64 {
0 => quad_slot(&prog.q0, sub),
1 => quad_slot(&prog.q1, sub),
2 => quad_slot(&prog.q2, sub),
3 => quad_slot(&prog.q3, sub),
4 => quad_slot(&prog.q4, sub),
5 => quad_slot(&prog.q5, sub),
6 => quad_slot(&prog.q6, sub),
_ => quad_slot(&prog.q7, sub),
}
}

impl SlowProgress {
pub fn new(workers: u64, start_ns: u64, interval_ns: u64, enabled: bool) -> SlowProgress {
let w: u64 = if workers > heme_walk::MAX_WORKERS {
heme_walk::MAX_WORKERS
} else {
workers
};
SlowProgress { cfg: SlowCfg { enabled, workers: w, start_ns, interval_ns }, next_report_ns: rt::Atomic::<u64>::new(start_ns + interval_ns), scanned_files: rt::Atomic::<u64>::new(0), scanned_dirs: rt::Atomic::<u64>::new(0), scanned_bytes: rt::Atomic::<u64>::new(0), cancelled: rt::Atomic::<u32>::new(0), finished: rt::Atomic::<u32>::new(1), q0: mk_slow_quad(enabled, 0, w), q1: mk_slow_quad(enabled, 4, w), q2: mk_slow_quad(enabled, 8, w), q3: mk_slow_quad(enabled, 12, w), q4: mk_slow_quad(enabled, 16, w), q5: mk_slow_quad(enabled, 20, w), q6: mk_slow_quad(enabled, 24, w), q7: mk_slow_quad(enabled, 28, w) }
}
}

impl SlowProgress {
pub fn close(self) {
let SlowProgress { cfg: _, next_report_ns, scanned_files, scanned_dirs, scanned_bytes, cancelled, finished, q0, q1, q2, q3, q4, q5, q6, q7 } = self;
let _ = rt::Atomic::<u64>::into_inner(next_report_ns);
let _ = rt::Atomic::<u64>::into_inner(scanned_files);
let _ = rt::Atomic::<u64>::into_inner(scanned_dirs);
let _ = rt::Atomic::<u64>::into_inner(scanned_bytes);
let _ = rt::Atomic::<u32>::into_inner(cancelled);
let _ = rt::Atomic::<u32>::into_inner(finished);
close_slow_quad(q0);
close_slow_quad(q1);
close_slow_quad(q2);
close_slow_quad(q3);
close_slow_quad(q4);
close_slow_quad(q5);
close_slow_quad(q6);
close_slow_quad(q7);
}
}

impl SlowProgress {
/// Counts one finished directory holding `files` regular files and `bytes` disk bytes.
pub fn add_dir(&self, files: u64, bytes: u64) {
if self.cfg.enabled {
if files > 0 {
let _ = self.scanned_files.fetch_add(files, rt::sync::Ordering::Relaxed);
}
if bytes > 0 {
let _ = self.scanned_bytes.fetch_add(bytes, rt::sync::Ordering::Relaxed);
}
let _ = self.scanned_dirs.fetch_add(1, rt::sync::Ordering::Relaxed);
}
}
}

impl SlowProgress {
/// Live `(files, dirs, disk bytes)` counted so far by the running scan.
pub fn live(&self) -> (u64, u64, u64) {
(self.scanned_files.load(rt::sync::Ordering::Relaxed), self.scanned_dirs.load(rt::sync::Ordering::Relaxed), self.scanned_bytes.load(rt::sync::Ordering::Relaxed))
}
}

impl SlowProgress {
/// Readies `prog` for a new scan starting at `start_ns`: counters, slots and both flags reset.
pub fn restart(&mut self, start_ns: u64) {
self.cfg.start_ns = start_ns;
self.next_report_ns.store(start_ns + self.cfg.interval_ns, rt::sync::Ordering::Relaxed);
self.scanned_files.store(0, rt::sync::Ordering::Relaxed);
self.scanned_dirs.store(0, rt::sync::Ordering::Relaxed);
self.scanned_bytes.store(0, rt::sync::Ordering::Relaxed);
for i in 0..self.cfg.workers {
SlowProgress::clear_active(self, i);
}
self.cancelled.store(0, rt::sync::Ordering::Release);
self.finished.store(0, rt::sync::Ordering::Release);
}
}

impl SlowProgress {
pub fn cancel(&self) {
self.cancelled.store(1, rt::sync::Ordering::Release);
}
}

impl SlowProgress {
pub fn is_cancelled(&self) -> bool {
self.cancelled.load(rt::sync::Ordering::Relaxed) != 0
}
}

impl SlowProgress {
pub fn finish(&self) {
self.finished.store(1, rt::sync::Ordering::Release);
}
}

impl SlowProgress {
pub fn is_finished(&self) -> bool {
self.finished.load(rt::sync::Ordering::Acquire) != 0
}
}

impl SlowProgress {
pub fn set_active(&self, worker_idx: u64, raw_path: &[u8], now_ns: u64) {
if !self.cfg.enabled || worker_idx >= self.cfg.workers {
return;
}
rt::sure(slow_slot(self, worker_idx).with(|sl: &mut WorkerActiveSlot| -> Result<_, std::convert::Infallible> {
sl.path.clear();
rt::push_bytes(&mut sl.path, raw_path);
sl.entered_ns = now_ns;
sl.active = true;
Ok(())
}));
}
}

impl SlowProgress {
pub fn clear_active(&self, worker_idx: u64) {
if !self.cfg.enabled || worker_idx >= self.cfg.workers {
return;
}
rt::sure(slow_slot(self, worker_idx).with(|sl: &mut WorkerActiveSlot| -> Result<_, std::convert::Infallible> {
sl.active = false;
sl.entered_ns = 0;
sl.path.clear();
Ok(())
}));
}
}

impl SlowProgress {
/// Copies the path of the oldest currently active worker (`min(entered_ns)`) into `chosen` using
/// non-blocking `Mutex.try_with` (falling back to `.with` only if every active slot was briefly
/// mid-update). Returns `Some(entered_ns)` or `None`.
pub fn oldest_active(&self, chosen: &mut Bytes) -> Option<u64> {
chosen.clear();
if !self.cfg.enabled {
return None;
}
let mut has_best: bool = false;
let mut best_ns: u64 = 0;
let mut skipped: bool = false;
let n_slots: u64 = self.cfg.workers;
for i in 0..n_slots {
let got: Option<()> = slow_slot(self, i).try_with(|sl: &mut WorkerActiveSlot| if sl.active && !sl.path.is_empty() && (!has_best || sl.entered_ns < best_ns) {
best_ns = sl.entered_ns;
has_best = true;
chosen.clear();
rt::push_bytes(chosen, &sl.path);
});
if matches!(got, None) {
skipped = true;
}
}
if !has_best && skipped {
for i in 0..n_slots {
rt::sure(slow_slot(self, i).with(|sl: &mut WorkerActiveSlot| -> Result<_, std::convert::Infallible> { { if sl.active && !sl.path.is_empty() && (!has_best || sl.entered_ns < best_ns) {
best_ns = sl.entered_ns;
has_best = true;
chosen.clear();
rt::push_bytes(chosen, &sl.path);
}; Ok(()) } }));
}
}
if has_best {
Some(best_ns)
} else {
None
}
}
}

impl SlowProgress {
pub fn maybe_take_line(&self, now_ns: u64, out: &mut Bytes) -> bool {
if !self.cfg.enabled {
return false;
}
let due: u64 = self.next_report_ns.load(rt::sync::Ordering::Relaxed);
if now_ns < due {
return false;
}
let (_prev, won) = self.next_report_ns.compare_exchange(due, now_ns + self.cfg.interval_ns, rt::sync::Ordering::AcqRel, rt::sync::Ordering::Relaxed);
if !won {
return false;
}
let mut chosen: Bytes = Bytes::with_capacity(SLOW_SLOT_CAP as usize);
let _ = SlowProgress::oldest_active(self, &mut chosen);
let elapsed_s: u64 = if now_ns > self.cfg.start_ns {
(now_ns - self.cfg.start_ns) / 1_000_000_000
} else {
0
};
format_slow_scan_line(&chosen, elapsed_s, self.scanned_files.load(rt::sync::Ordering::Relaxed), out);
true
}
}

/// Parks the caller in 0-FD `WaitFlag.wait_timeout` until either `done` is set (`None`) or the
/// next heartbeat line is due and written into `line` (`Some(fired_ns)`).
pub fn wait_progress_next(done: &WaitFlag, prog: &SlowProgress, line: &mut Bytes) -> Option<u64> {
loop {
if done.is_set() {
return None;
}
let now: u64 = now_ns();
let due: u64 = prog.next_report_ns.load(rt::sync::Ordering::Relaxed);
let wait_ns: u64 = if due > now {
due - now
} else {
0
};
if wait_ns > 0 && done.wait_timeout(wait_ns) {
return None;
}
if done.is_set() {
return None;
}
let fired_ns: u64 = now_ns();
line.clear();
if SlowProgress::maybe_take_line(prog, fired_ns, line) {
return Some(fired_ns);
}
}
}

pub fn wait_progress_stderr(done: &WaitFlag, prog: &SlowProgress) {
let mut line: Bytes = Bytes::new();
while matches!(wait_progress_next(done, prog, &mut line), Some(_)) {
rt::os::write_stderr(&line);
}
}
