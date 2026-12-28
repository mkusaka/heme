//! `apps/bdu/scan/entries.blood`.
use crate::*;

/// Returns `true` when `CACHEDIR.TAG`'s lstat describes a local regular file (skipping macOS
/// `SF_DATALESS` cloud placeholders so `--exclude-caches` never triggers iCloud downloads).
pub fn cachedir_tag_stat_ok(mode: u16, flags: u32, target_os: u8) -> bool {
if !matches!(mode_to_kind(mode), EntryKind::File) {
return false;
}
if target_os == 1 && (flags & DARWIN_SF_DATALESS) != 0 {
return false;
}
true
}

pub fn verify_cachedir_tag(dir: &DirFd) -> bool {
match 'try_1: {
let st: CStat = match dir.fstatat_bytes(b"CACHEDIR.TAG", STAT_FLAGS) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
let fl: u32 = if cfg!(target_os = "macos") {
rt::sys::stat_flags(st)
} else {
0
};
if !cachedir_tag_stat_ok(rt::sys::stat_mode(st), fl, target_os() as u8) {
return false;
}
let fd: Fd = match dir.open_at_bytes(b"CACHEDIR.TAG", rt::os::O_RDONLY | rt::os::o_nofollow(), 0) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
let end_2__: rt::Flow<_, _, _, std::convert::Infallible> = 'defer_2: {
rt::Flow::Value({
let mut sig: Bytes = vec![0; 43];
let mut got: u64 = 0;
while got < 43 {
let n: u64 = {
let s = &mut sig[got as usize..43];
match fd.pread(s, got) { Ok(v) => v, Err(e) => break 'defer_2 rt::Flow::Fail(e) }
};
if n == 0 {
break 'defer_2 rt::Flow::Return(false);
}
got += n;
}
for k in 0..43u64 {
if sig[k as usize] != CACHEDIR_SIG.as_bytes()[k as usize] {
break 'defer_2 rt::Flow::Return(false);
}
}
Ok(true)
})
};
rt::os::close_quiet(fd);
match end_2__ {
rt::Flow::Value(v) => v,
rt::Flow::Return(v) => return v,
rt::Flow::Fail(e) => Err(e),
}
} { Ok(v) => v, Err(Errno { .. }) => false, }
}

/// `--exclude-caches`: whether the directory entry `buf[off..off+len]` under `dir` carries a
/// `CACHEDIR.TAG` signature, decided in the parent so the cache directory and its tag are
/// excluded from totals and listing before either is counted or descended into.
pub(crate) fn child_is_cache_dir(dir: &DirFd, buf: &Bytes, off: u64, len: u64) -> bool {
let sub: DirFd = match dir.open_dir_at_nofollow_in(buf, off, len) { Ok(v) => v, Err(Errno { .. }) => return false, };
let is_c: bool = verify_cachedir_tag(&sub);
rt::DirFd::close_quiet(sub);
is_c
}

pub(crate) fn check_child_kernfs(dir: &DirFd, job: &heme_walk::DirJob, buf: &Bytes, off: u64, len: u64, cur_dev: u64, child_dev: u64, kern_dev: Option<u64>) -> bool {
if is_dev_child_of_root(job, &buf[off as usize..(off + len) as usize]) {
return true;
}
if kern_dev == Some(child_dev) {
return true;
}
if child_dev == cur_dev || !cfg!(target_os = "linux") {
return false;
}
let sub: DirFd = match dir.open_dir_at_nofollow_in(buf, off, len) { Ok(v) => v, Err(Errno { .. }) => return false, };
let is_k: bool = sub.is_linux_kernfs();
rt::DirFd::close_quiet(sub);
is_k
}

#[derive(Clone, Copy, Debug)]
pub struct DiscoveredSubdir {
pub entry_ord: u32,
pub sink_idx: u64,
pub dev: u64,
pub ino: u64,
pub pre_own_dsize: u64,
pub need_own_stat: bool,
pub name_off: u32,
pub name_len: u16,
pub follow_self: bool,
}

/// Open-addressed `(dev, ino)` set of directories already visited under `-L`. `len` is the
/// number of inserted keys; growth is driven by the load factor against the table capacity
/// (`used.len()`), never by the capacity against itself.
#[derive(Debug)]
pub struct DerefSeen {
pub devs: Vec<u64>,
pub inos: Vec<u64>,
pub used: Vec<bool>,
pub len: u64,
}

impl DerefSeen {
pub fn new() -> DerefSeen {
DerefSeen { devs: Vec::new(), inos: Vec::new(), used: Vec::new(), len: 0 }
}
}

pub(crate) fn deref_seen_grow(s: &mut DerefSeen) {
let new_cap: u64 = if s.used.is_empty() {
64
} else {
s.used.len() as u64 * 2
};
let mut nd: Vec<u64> = vec![0; new_cap as usize];
let mut ni: Vec<u64> = vec![0; new_cap as usize];
let mut nu: Vec<bool> = vec![false; new_cap as usize];
if !s.used.is_empty() {
let mask: u64 = new_cap - 1;
for k in 0..s.used.len() as u64 {
if !s.used[k as usize] {
continue;
}
let mut p: u64 = mix_dev_ino(s.devs[k as usize], s.inos[k as usize]) & mask;
while nu[p as usize] {
p = (p + 1) & mask;
}
nu[p as usize] = true;
nd[p as usize] = s.devs[k as usize];
ni[p as usize] = s.inos[k as usize];
}
}
s.devs = nd;
s.inos = ni;
s.used = nu;
}

impl DerefSeen {
/// Inserts `(dev, ino)`; returns `true` when it was already present.
pub fn take(&mut self, dev: u64, ino: u64) -> bool {
// Load factor: inserted keys against table capacity. Comparing capacity with itself was
// always true and doubled the table on every insert (~17 GiB after 25 directories).
if self.used.is_empty() || (self.len + 1) * 10 >= self.used.len() as u64 * 7 {
deref_seen_grow(self);
}
let mask: u64 = self.used.len() as u64 - 1;
let mut p: u64 = mix_dev_ino(dev, ino) & mask;
loop {
if !self.used[p as usize] {
self.used[p as usize] = true;
self.devs[p as usize] = dev;
self.inos[p as usize] = ino;
self.len += 1;
return false;
}
if self.devs[p as usize] == dev && self.inos[p as usize] == ino {
return true;
}
p = (p + 1) & mask;
}
}
}

#[inline(always)]
pub(crate) fn stx_dev(stx: StatxBuf) -> u64 {
let maj: u64 = stx.dev_major as u64;
let min: u64 = stx.dev_minor as u64;
(min & 0xFF) | ((maj & 0xFFF) << 8u64) | ((min & !0xFF) << 12u64) | ((maj & !0xFFF) << 32u64)
}

/// Pre-compiled simple basename exclude rule (`exact`, `*suffix`, `prefix*`) matching
/// `walk.excluded_bytes` for unanchored, case-sensitive, non-negated globs without metacharacters.
#[derive(Debug)]
pub(crate) struct FastExcl {
pub(crate) kind: u8,
pub(crate) dir_only: bool,
pub(crate) edge: u8,
pub(crate) mask: u64,
pub(crate) word: u64,
pub(crate) lit: Bytes,
}

pub(crate) fn is_glob_meta(b: u8) -> bool {
b == b'*' || b == b'?' || b == b'[' || b == b'{' || b == b'}' || b == b'\\' || b == b'/'
}

pub(crate) fn compile_fast_excludes(globs: &[heme_walk::Glob]) -> Option<Vec<FastExcl>> {
let mut out: Vec<FastExcl> = Vec::with_capacity(globs.len());
for i in 0..globs.len() as u64 {
let g = &globs[i as usize];
let pat = &g.pattern;
if g.anchored || g.case_insensitive || g.negated || pat.is_empty() {
return None;
}
let lead_star: bool = pat.as_bytes()[0] == b'*';
let trail_star: bool = pat.as_bytes()[pat.len() - 1] == b'*';
if lead_star && trail_star {
return None;
}
let lo: u64 = if lead_star {
1
} else {
0
};
let hi: u64 = if trail_star {
pat.len() as u64 - 1
} else {
pat.len() as u64
};
if lo >= hi {
return None;
}
for k in lo..hi {
if is_glob_meta(pat.as_bytes()[k as usize]) {
return None;
}
}
let kind: u8 = if lead_star {
1
} else if trail_star {
2
} else {
0
};
let m: u64 = hi - lo;
let mut lit: Bytes = Bytes::with_capacity(m as usize);
rt::push_bytes(&mut lit, (&pat[lo as usize..hi as usize]).as_bytes());
let edge: u8 = if kind == 1 {
pat.as_bytes()[(hi - 1) as usize]
} else {
pat.as_bytes()[lo as usize]
};
let mut mask: u64 = 0;
let mut word: u64 = 0;
if m <= 8 {
let base: u64 = if kind == 1 {
8 - m
} else {
0
};
for k in 0..m {
let sh: u64 = (base + k) * 8;
mask = mask | (0xFFu64 << sh);
word = word | ((pat.as_bytes()[(lo + k) as usize] as u64) << sh);
}
}
out.push(FastExcl { kind, dir_only: g.dir_only, edge, mask, word, lit });
}
Some(out)
}

pub(crate) fn clone_fast_excludes(rules: &[FastExcl]) -> Vec<FastExcl> {
let mut out: Vec<FastExcl> = Vec::with_capacity(rules.len());
for i in 0..rules.len() as u64 {
let r = &rules[i as usize];
out.push(FastExcl { kind: r.kind, dir_only: r.dir_only, edge: r.edge, mask: r.mask, word: r.word, lit: rt::clone_vec(&r.lit) });
}
out
}

#[cold]
pub(crate) fn clamp_leaf_len_slow(v: &[u8], noff: u64, raw_len: u64) -> u64 {
let rf = &v[noff as usize..(noff + raw_len) as usize];
if rt::bytes::is_valid_utf8(rf) {
clamp_utf8_prefix(rf, 65534)
} else {
65534
}
}

#[inline]
pub(crate) fn clamp_leaf_len(v: &[u8], noff: u64, raw_len: u64) -> u64 {
if raw_len <= 65534 {
raw_len
} else {
clamp_leaf_len_slow(v, noff, raw_len)
}
}

#[inline(always)]
pub(crate) fn fast_excl_matches(rules: &[FastExcl], leaf: &[u8], is_dir: bool) -> bool {
let n: u64 = leaf.len() as u64;
if n == 0 {
return false;
}
let first_b: u8 = leaf[0];
let last_b: u8 = leaf[(n - 1) as usize];
for i in 0..rules.len() as u64 {
let r = &rules[i as usize];
let m: u64 = r.lit.len() as u64;
if (r.dir_only && !is_dir) || n < m || (r.kind == 0 && n != m) {
continue;
}
let is_suf: bool = r.kind == 1;
if (if is_suf {
last_b
} else {
first_b
}) != r.edge {
continue;
}
if m == 1 {
return true;
}
if r.mask != 0 && n >= 8 {
if (load_u64_le(leaf, if is_suf {
n - 8
} else {
0
}) & r.mask) == r.word {
return true;
}
} else {
let off: u64 = if is_suf {
n - m
} else {
0
};
if rt::bytes::eq(&leaf[off as usize..(off + m) as usize], &r.lit) {
return true;
}
}
}
false
}

/// Decoded `struct linux_dirent64` coordinates inside a `getdents64` chunk.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LinuxDirent {
pub(crate) next_at: u64,
pub(crate) name_off: u64,
pub(crate) name_len: u64,
pub(crate) dtype: u8,
}

#[inline(always)]
pub(crate) fn nul_mask_u64(w: u64) -> u64 {
w.wrapping_sub(0x0101_0101_0101_0101) & !w & 0x8080_8080_8080_8080
}

#[inline(always)]
pub(crate) fn decode_linux_dirent(v: &[u8], at: u64) -> Option<LinuxDirent> {
let rem: u64 = v.len() as u64 - at;
if rem < 20 {
return None;
}
let reclen: u64 = v[(at + 16) as usize] as u64 | ((v[(at + 17) as usize] as u64) << 8u64);
if reclen < 20 || reclen > rem {
return None;
}
let name_at: u64 = at + 19;
let rec_end: u64 = at + reclen;
let mut nend: u64 = rec_end;
let mut p: u64 = name_at;
if reclen >= 27 {
let lim: u64 = rec_end - 8;
while p <= lim {
let m: u64 = nul_mask_u64(load_u64_le(v, p));
if m != 0 {
nend = p + (m.trailing_zeros() as u64 >> 3u64);
break;
}
p += 8;
}
if nend == rec_end && p < rec_end {
let m: u64 = nul_mask_u64(load_u64_le(v, lim));
if m != 0 {
nend = lim + (m.trailing_zeros() as u64 >> 3u64);
}
}
} else {
while p < rec_end && v[p as usize] != 0 {
p += 1;
}
nend = p;
}
let nlen: u64 = nend - name_at;
if nlen == 0 || nend >= rec_end {
return None;
}
Some(LinuxDirent { next_at: rec_end, name_off: name_at, name_len: nlen, dtype: v[(at + 18) as usize] })
}

#[inline]
pub(crate) fn is_dot_name(v: &[u8], noff: u64, nlen: u64) -> bool {
nlen <= 2 && v[noff as usize] == b'.' && (nlen == 1 || v[(noff + 1) as usize] == b'.')
}

#[derive(Debug)]
pub struct WorkerScratch {
pub dent_buf: Bytes,
pub dent_buf2: Bytes,
pub excl_scratch: Bytes,
pub subdir_names: Bytes,
pub subdirs: Vec<DiscoveredSubdir>,
pub child_jobs: Vec<heme_walk::DirJob>,
pub stx: StatxBuf,
pub st: CStat,
/// `-L` only: identities the serial deref walk already opened, so a followed symlink cycle
/// terminates without a shared lock. The ancestor `(dev, ino)` chain itself rides in each
/// `DirJob` ([[walk.DirJob.push_ancestor]]), never in worker state: a stolen job must still
/// check the ancestors walked by the worker that created it.
pub deref_seen: DerefSeen,
pub fast_excl: Vec<FastExcl>,
pub fast_excl_state: u8,
}

impl WorkerScratch {
pub fn new() -> WorkerScratch {
WorkerScratch { dent_buf: Bytes::new(), dent_buf2: Bytes::new(), excl_scratch: Bytes::with_capacity(128), subdir_names: Bytes::new(), subdirs: Vec::new(), child_jobs: Vec::new(), stx: rt::os::zero_statx(), st: rt::sys::zero_stat(), deref_seen: DerefSeen::new(), fast_excl: Vec::new(), fast_excl_state: 0 }
}
}

pub trait WalkSink: Send + Sync {
fn want_mtime(&self) -> bool;
fn on_open_err(&mut self, job: &heme_walk::DirJob, own_err: RawDirMeta);
fn begin_dir(&mut self, job: &heme_walk::DirJob, own: RawDirMeta);
fn on_dirent_err(&mut self, job: &heme_walk::DirJob, code: i32);
fn on_entry(&mut self, job: &heme_walk::DirJob, cur_ord: u32, raw_leaf: &[u8], valid_utf8: bool, e: RawEntry) -> u64;
fn on_child_ticket(&mut self, sink_idx: u64, child_ticket: u32);
fn end_dir(&mut self, job: &heme_walk::DirJob, sub_count: u32, first_child_ticket: u32);
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ChunkSlot {
Primary,
Secondary,
}

pub(crate) fn stat_dirent_raw(dir: &DirFd, cbuf: &Bytes, noff: u64, raw_len: u64, init_kind: EntryKind, cur_dev: u64, want_mtime: bool, follow: bool, stx: &mut StatxBuf, st: &mut CStat) -> (RawEntry, u32) {
let st_flags: i32 = if follow {
follow_stat_flags()
} else {
STAT_FLAGS
};
let sx_flags: i32 = if follow {
rt::os::AT_STATX_DONT_SYNC
} else {
STATX_FLAGS
};
if cfg!(target_os = "linux") {
let mask: u32 = if want_mtime {
rt::os::STATX_LITE_MTIME
} else {
rt::os::STATX_LITE
};
let code: i32 = match 'try_15: {
match dir.statx_in(cbuf, noff, raw_len, sx_flags, mask, stx) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
Ok(0)
} { Ok(v) => v, Err(Errno { code }) => code, };
if code != 0 {
return (RawEntry { name_off: 0, name_len: 0, kind: init_kind, exclude: ExcludeKind::None, dsize: 0, asize: 0, dev: cur_dev, ino: 0, nlink: 1, mtime: 0, read_err: true, flags_extra: 0, errno_code: code, child_ticket: 0 }, 0);
}
let k: EntryKind = mode_to_kind(stx.mode);
return (RawEntry { name_off: 0, name_len: 0, kind: k, exclude: ExcludeKind::None, dsize: u64_blocks_to_disk_bytes(stx.blocks), asize: if matches!(k, EntryKind::Dir) {
0
} else {
stx.size
}, dev: stx.dev(), ino: stx.ino, nlink: if matches!(k, EntryKind::Dir) {
1
} else {
clamp_nlink_u32(stx.nlink as u64)
}, mtime: if want_mtime {
stx.mtime_sec
} else {
0
}, read_err: false, flags_extra: 0, child_ticket: 0, errno_code: 0 }, 0);
}
let code: i32 = match 'try_16: {
match dir.fstatat_in(cbuf, noff, raw_len, st, st_flags) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
Ok(0)
} { Ok(v) => v, Err(Errno { code }) => code, };
if code != 0 {
return (RawEntry { name_off: 0, name_len: 0, kind: init_kind, exclude: ExcludeKind::None, dsize: 0, asize: 0, dev: cur_dev, ino: 0, nlink: 1, mtime: 0, read_err: true, flags_extra: 0, errno_code: code, child_ticket: 0 }, 0);
}
let k: EntryKind = mode_to_kind(rt::sys::stat_mode(*st));
let fl: u32 = if cfg!(target_os = "macos") {
rt::sys::stat_flags(*st)
} else {
0
};
let extra: u16 = if cfg!(target_os = "macos") {
darwin_stat_extra_flags(fl)
} else {
0
};
(RawEntry { name_off: 0, name_len: 0, kind: k, exclude: ExcludeKind::None, dsize: stat_disk_bytes(*st), asize: if matches!(k, EntryKind::Dir) {
0
} else {
stat_apparent_bytes(*st)
}, dev: rt::sys::stat_dev(*st), ino: rt::sys::stat_ino(*st), nlink: if matches!(k, EntryKind::Dir) {
1
} else {
clamp_nlink_u32(rt::sys::stat_nlink(*st))
}, mtime: if want_mtime {
rt::sys::stat_mtime(*st).sec
} else {
0
}, read_err: false, flags_extra: extra, child_ticket: 0, errno_code: 0 }, fl)
}

#[inline]
pub(crate) fn finish_scanned_entry<S: WalkSink>(opts: &ScanOpts, dir: &DirFd, job: &heme_walk::DirJob, root_dev: u64, cur_dev: u64, has_excludes: bool, rel_off: u64, full_len: u64, slot: ChunkSlot, noff: u64, raw_len: u64, take_len: u64, cur_ord: u32, known_type: bool, st_fl: u32, via_symlink: bool, we: &mut RawEntry, dir_reg_files: &mut u64, dir_bytes: &mut u64, ws: &mut WorkerScratch, sink: &mut S) {
// The exclusions that need either the entry's stat or its directory: a cache directory and a
// cycle are decided here, from the stat every entry already gets, so both are skipped before
// they are counted or descended into.
if matches!(we.exclude, ExcludeKind::None) && !we.read_err {
let post_ex: ExcludeKind = if !known_type && has_excludes && {
let cbuf = &(match slot {
ChunkSlot::Primary => &ws.dent_buf,
ChunkSlot::Secondary => &ws.dent_buf2,
});
heme_walk::excluded_bytes(&opts.excludes, &job.path_cstr[rel_off as usize..full_len as usize], &cbuf[noff as usize..(noff + take_len) as usize], if matches!(we.kind, EntryKind::Dir) {
heme_walk::EntryKind::Dir
} else {
heme_walk::EntryKind::File
}, &mut ws.excl_scratch)
} {
ExcludeKind::Pattern
} else if cfg!(target_os = "macos") && is_darwin_firmlink(st_fl, opts.one_file_system) {
ExcludeKind::Firmlink
} else if is_other_fs(opts.one_file_system, we.dev, root_dev) {
ExcludeKind::OtherFs
} else if opts.exclude_kernfs && matches!(we.kind, EntryKind::Dir) && {
let cbuf = &(match slot {
ChunkSlot::Primary => &ws.dent_buf,
ChunkSlot::Secondary => &ws.dent_buf2,
});
check_child_kernfs(dir, job, cbuf, noff, raw_len, cur_dev, we.dev, opts.kern_dev)
} {
ExcludeKind::KernFs
} else {
ExcludeKind::None
};
if !matches!(post_ex, ExcludeKind::None) {
we.exclude = post_ex;
we.dsize = 0;
we.asize = 0;
we.ino = 0;
we.nlink = 1;
we.mtime = 0;
we.flags_extra = 0;
}
if opts.exclude_caches && matches!(we.exclude, ExcludeKind::None) && matches!(we.kind, EntryKind::Dir) && {
let cbuf = &(match slot {
ChunkSlot::Primary => &ws.dent_buf,
ChunkSlot::Secondary => &ws.dent_buf2,
});
child_is_cache_dir(dir, cbuf, noff, raw_len)
} {
we.exclude = ExcludeKind::CacheTag;
we.dsize = 0;
we.asize = 0;
we.ino = 0;
we.nlink = 1;
we.mtime = 0;
we.flags_extra = 0;
}
}
// A directory whose `(dev, ino)` is one of its own ancestors is a cycle — a bind mount of the
// scan root inside itself, or (under `-L`) a link back up. It is skipped, never descended, so
// its subtree is not counted twice. The job carries the whole chain, so this holds for a job
// this worker stole as much as for one it walked itself.
if matches!(we.exclude, ExcludeKind::None) && matches!(we.kind, EntryKind::Dir) && !we.read_err && we.ino != 0 && job.ancestor_has(we.dev, we.ino) {
we.exclude = ExcludeKind::Cycle;
we.dsize = 0;
we.asize = 0;
we.ino = 0;
we.nlink = 1;
we.mtime = 0;
we.flags_extra = 0;
}
// `-L` descends inner symlinked directories. Duplicate or cyclic targets are hidden (zero
// bytes, no children): without `-l` every visited `(dev, ino)` is counted once, while `-l`
// only breaks cycles by testing the ancestor stack. The deref walk is serial, so the guard
// needs no shared lock and `DT_UNKNOWN` entries get the same follow-open without `ELOOP`.
let mut follow_child: bool = false;
if opts.deref && matches!(we.exclude, ExcludeKind::None) && matches!(we.kind, EntryKind::Dir) && !we.read_err {
follow_child = via_symlink || !known_type;
let dup: bool = if opts.count_links {
job.ancestor_has(we.dev, we.ino)
} else if we.ino != 0 {
ws.deref_seen.take(we.dev, we.ino)
} else {
job.ancestor_has(we.dev, we.ino)
};
if dup {
we.exclude = ExcludeKind::Pattern;
we.dsize = 0;
we.asize = 0;
we.ino = 0;
we.nlink = 1;
follow_child = false;
}
}
if matches!(we.exclude, ExcludeKind::None) && matches!(we.kind, EntryKind::File) {
*dir_reg_files += 1;
}
if matches!(we.exclude, ExcludeKind::None) {
*dir_bytes = add_sat(*dir_bytes, we.dsize);
}
let sink_idx: u64 = {
let cbuf = &(match slot {
ChunkSlot::Primary => &ws.dent_buf,
ChunkSlot::Secondary => &ws.dent_buf2,
});
sink.on_entry(job, cur_ord, &cbuf[noff as usize..(noff + take_len) as usize], true, *we)
};
if matches!(we.kind, EntryKind::Dir) && matches!(we.exclude, ExcludeKind::None) && !we.read_err {
let soff: u32 = ws.subdir_names.len() as u64 as u32;
{
let cbuf = &(match slot {
ChunkSlot::Primary => &ws.dent_buf,
ChunkSlot::Secondary => &ws.dent_buf2,
});
rt::push_bytes(&mut ws.subdir_names, &cbuf[noff as usize..(noff + take_len) as usize]);
}
ws.subdirs.push(DiscoveredSubdir { entry_ord: cur_ord, sink_idx, dev: we.dev, pre_own_dsize: we.dsize, need_own_stat: false, name_off: soff, name_len: take_len as u16, follow_self: follow_child, ino: we.ino });
}
}

pub(crate) fn ensure_fast_excl(opts: &ScanOpts, ws: &mut WorkerScratch) -> bool {
if ws.fast_excl_state == 0 {
match compile_fast_excludes(&opts.excludes) {
Some(rules) => {
ws.fast_excl = rules;
ws.fast_excl_state = 1;
},
None => {
ws.fast_excl_state = 2;
},
}
}
ws.fast_excl_state == 1
}

#[inline]
pub(crate) fn stub_raw_entry(kind: EntryKind, exclude: ExcludeKind, dev: u64, read_err: bool, errno_code: i32) -> RawEntry {
RawEntry { name_off: 0, name_len: 0, kind, exclude, dsize: 0, asize: 0, dev, ino: 0, nlink: 1, mtime: 0, read_err, flags_extra: 0, errno_code, child_ticket: 0 }
}

pub(crate) fn process_linux_dirent_chunk_fast<S: WalkSink>(one_fs: bool, has_fast_excl: bool, dir: &DirFd, job: &heme_walk::DirJob, root_dev: u64, cur_dev: u64, want_mtime: bool, start_at: u64, filled: u64, entry_ord: &mut u32, dir_reg_files: &mut u64, dir_bytes: &mut u64, ws: &mut WorkerScratch, sink: &mut S) -> Result<(), Errno> {
if filled > ws.dent_buf.len() as u64 {
return Err(Errno { code: libc::EINVAL });
}
let v = &ws.dent_buf[..filled as usize];
let fx = &ws.fast_excl[..];
let mask: u32 = if want_mtime {
rt::os::STATX_LITE_MTIME
} else {
rt::os::STATX_LITE
};
let bdir: BorrowedDirFd = dir.borrow_dir();
let mut at: u64 = start_at;
while at < filled {
let de: LinuxDirent = match decode_linux_dirent(v, at) {
Some(d) => d,
None => return Err(Errno { code: libc::EINVAL }),
};
at = de.next_at;
let noff: u64 = de.name_off;
let raw_len: u64 = de.name_len;
if is_dot_name(v, noff, raw_len) {
continue;
}
let cur_ord: u32 = *entry_ord;
*entry_ord += 1;
let dt: u8 = de.dtype;
let take_len: u64 = clamp_leaf_len(v, noff, raw_len);
let leaf = &v[noff as usize..(noff + take_len) as usize];
if has_fast_excl && dt != 0 && fast_excl_matches(fx, leaf, dt == 4) {
let _ = sink.on_entry(job, cur_ord, leaf, true, stub_raw_entry(dtype_to_kind(dt), ExcludeKind::Pattern, cur_dev, false, 0));
continue;
}
let code: i32 = match 'try_18: {
match bdir.statx_in(&ws.dent_buf, noff, raw_len, STATX_FLAGS, mask, &mut ws.stx) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
Ok(0)
} { Ok(v) => v, Err(Errno { code }) => code, };
if code != 0 {
let _ = sink.on_entry(job, cur_ord, leaf, true, stub_raw_entry(dtype_to_kind(dt), ExcludeKind::None, cur_dev, true, code));
continue;
}
let k: EntryKind = mode_to_kind(ws.stx.mode);
let is_dir: bool = matches!(k, EntryKind::Dir);
let dev: u64 = stx_dev(ws.stx);
let ino: u64 = ws.stx.ino;
let excl: ExcludeKind = if has_fast_excl && dt == 0 && fast_excl_matches(fx, leaf, is_dir) {
ExcludeKind::Pattern
} else if one_fs && dev != root_dev {
ExcludeKind::OtherFs
} else if is_dir && ino != 0 && job.ancestor_has(dev, ino) {
ExcludeKind::Cycle
} else {
ExcludeKind::None
};
if !matches!(excl, ExcludeKind::None) {
let _ = sink.on_entry(job, cur_ord, leaf, true, stub_raw_entry(k, excl, dev, false, 0));
continue;
}
let dsize: u64 = u64_blocks_to_disk_bytes(ws.stx.blocks);
let asize: u64 = if is_dir {
0
} else {
ws.stx.size
};
if matches!(k, EntryKind::File) {
*dir_reg_files += 1;
}
*dir_bytes = add_sat(*dir_bytes, dsize);
let we: RawEntry = RawEntry { name_off: 0, name_len: 0, kind: k, exclude: ExcludeKind::None, dsize, asize, dev, ino, nlink: if is_dir || ws.stx.nlink == 0 {
1
} else {
ws.stx.nlink
}, mtime: if want_mtime {
ws.stx.mtime_sec
} else {
0
}, read_err: false, flags_extra: 0, child_ticket: 0, errno_code: 0 };
let sink_idx: u64 = sink.on_entry(job, cur_ord, leaf, true, we);
if is_dir {
let soff: u32 = ws.subdir_names.len() as u64 as u32;
rt::push_bytes(&mut ws.subdir_names, leaf);
ws.subdirs.push(DiscoveredSubdir { entry_ord: cur_ord, sink_idx, dev, pre_own_dsize: dsize, need_own_stat: false, name_off: soff, name_len: take_len as u16, follow_self: false, ino });
}
}
Ok(())
}

pub(crate) fn process_dirent_chunk<S: WalkSink>(opts: &ScanOpts, dir: &DirFd, job: &heme_walk::DirJob, root_dev: u64, cur_dev: u64, want_mtime: bool, slot: ChunkSlot, cur: &mut DirCursor, entry_ord: &mut u32, dir_reg_files: &mut u64, dir_bytes: &mut u64, ws: &mut WorkerScratch, sink: &mut S) -> Result<(), Errno> {
let has_excludes: bool = !opts.excludes.is_empty();
let use_fast_excl: bool = has_excludes && ensure_fast_excl(opts, ws);
if cfg!(target_os = "linux") && matches!(slot, ChunkSlot::Primary) && !opts.deref && !opts.exclude_caches && !opts.exclude_kernfs && !opts.force_dt_unknown && (!has_excludes || use_fast_excl) {
let filled: u64 = cur.chunk_bytes();
process_linux_dirent_chunk_fast::<S>(opts.one_file_system, use_fast_excl, dir, job, root_dev, cur_dev, want_mtime, rt::DirCursor::at(*cur), filled, entry_ord, dir_reg_files, dir_bytes, ws, sink)?;
return Ok(());
}
let rel_off: u64 = job.rel_off as u64;
let full_len: u64 = job.full_len();
let is_lin_pri: bool = cfg!(target_os = "linux") && matches!(slot, ChunkSlot::Primary);
let lin_filled: u64 = if is_lin_pri {
cur.chunk_bytes()
} else {
0
};
if is_lin_pri && lin_filled > ws.dent_buf.len() as u64 {
return Err(Errno { code: libc::EINVAL });
}
let mut lin_at: u64 = if is_lin_pri {
rt::DirCursor::at(*cur)
} else {
0
};
loop {
let mut noff: u64 = 0;
let mut raw_len: u64 = 0;
let mut raw_dt: u8 = 0;
if is_lin_pri {
if lin_at >= lin_filled {
break;
}
let lv = &ws.dent_buf[..lin_filled as usize];
let de: LinuxDirent = match decode_linux_dirent(lv, lin_at) {
Some(d) => d,
None => return Err(Errno { code: libc::EINVAL }),
};
lin_at = de.next_at;
if is_dot_name(lv, de.name_off, de.name_len) {
continue;
}
noff = de.name_off;
raw_len = de.name_len;
raw_dt = de.dtype;
} else {
let next_d: Option<RawDirent> = match slot {
ChunkSlot::Primary => cur.next_in_chunk(&ws.dent_buf)?,
ChunkSlot::Secondary => cur.next_in_chunk(&ws.dent_buf2)?,
};
let d: RawDirent = match next_d {
Some(v) => v,
None => break,
};
noff = d.name_off;
raw_len = d.name_len;
raw_dt = d.dtype;
}
let cur_ord: u32 = *entry_ord;
*entry_ord += 1;
let dt: u8 = if opts.force_dt_unknown {
0
} else {
raw_dt
};
let known_type: bool = dt != 0;
let init_kind: EntryKind = dtype_to_kind(dt);
let take_len: u64 = {
let cbuf = &(match slot {
ChunkSlot::Primary => &ws.dent_buf,
ChunkSlot::Secondary => &ws.dent_buf2,
});
let raw_full = &cbuf[noff as usize..(noff + raw_len) as usize];
if raw_len <= 65534 {
raw_len
} else if rt::bytes::is_valid_utf8(raw_full) {
clamp_utf8_prefix(raw_full, 65534)
} else {
65534
}
};
let pre_excl: ExcludeKind = {
let cbuf = &(match slot {
ChunkSlot::Primary => &ws.dent_buf,
ChunkSlot::Secondary => &ws.dent_buf2,
});
let leaf_view = &cbuf[noff as usize..(noff + take_len) as usize];
if has_excludes && known_type && (if use_fast_excl {
fast_excl_matches(&ws.fast_excl, leaf_view, matches!(init_kind, EntryKind::Dir))
} else {
heme_walk::excluded_bytes(&opts.excludes, &job.path_cstr[rel_off as usize..full_len as usize], leaf_view, if matches!(init_kind, EntryKind::Dir) {
heme_walk::EntryKind::Dir
} else {
heme_walk::EntryKind::File
}, &mut ws.excl_scratch)
}) {
ExcludeKind::Pattern
} else {
ExcludeKind::None
}
};
let mut st_fl: u32 = 0;
let mut we: RawEntry = RawEntry { name_off: 0, name_len: 0, kind: init_kind, exclude: pre_excl, dsize: 0, asize: 0, dev: cur_dev, ino: 0, nlink: 1, mtime: 0, read_err: false, flags_extra: 0, child_ticket: 0, errno_code: 0 };
if matches!(pre_excl, ExcludeKind::None) {
// Every entry is statted here, directories included: the stat of a mount point names
// the mounted root, which is the identity the ancestor guard needs to skip a bind
// mount of the scan root inside itself before it is counted.
let (st_we, fl) = match slot {
ChunkSlot::Primary => stat_dirent_raw(dir, &ws.dent_buf, noff, raw_len, init_kind, cur_dev, want_mtime, opts.deref, &mut ws.stx, &mut ws.st),
ChunkSlot::Secondary => stat_dirent_raw(dir, &ws.dent_buf2, noff, raw_len, init_kind, cur_dev, want_mtime, opts.deref, &mut ws.stx, &mut ws.st),
};
we = st_we;
st_fl = fl;
}
finish_scanned_entry::<S>(opts, dir, job, root_dev, cur_dev, has_excludes, rel_off, full_len, slot, noff, raw_len, take_len, cur_ord, known_type, st_fl, known_type && dt == 10, &mut we, dir_reg_files, dir_bytes, ws, sink);
};
Ok(())
}

pub(crate) fn process_darwin_bulk_chunk<S: WalkSink>(opts: &ScanOpts, dir: &DirFd, job: &heme_walk::DirJob, root_dev: u64, cur_dev: u64, want_mtime: bool, slot: ChunkSlot, count: i32, entry_ord: &mut u32, dir_reg_files: &mut u64, dir_bytes: &mut u64, ws: &mut WorkerScratch, sink: &mut S) -> Result<(), Errno> {
if count <= 0 {
return Ok(());
}
let has_excludes: bool = !opts.excludes.is_empty();
let rel_off: u64 = job.rel_off as u64;
let full_len: u64 = job.full_len();
let req_file: u32 = heme_walk::DARWIN_FILE_ATTRS_REQUIRED;
let mut rec_at: u64 = 0;
for _idx in 0..count as u64 {
let parsed: heme_walk::BulkRec = {
let cbuf = &(match slot {
ChunkSlot::Primary => &ws.dent_buf,
ChunkSlot::Secondary => &ws.dent_buf2,
});
heme_walk::bulk_decode_rec(cbuf, rec_at, cur_dev)
};
match parsed {
heme_walk::BulkRec::Truncated => return Err(Errno { code: libc::EINVAL }),
heme_walk::BulkRec::DotSkip(rec_end) => {
rec_at = rec_end;
},
heme_walk::BulkRec::Malformed(rec_end) => {
sink.on_dirent_err(job, libc::EINVAL);
rec_at = rec_end;
},
heme_walk::BulkRec::Entry { rec_end, noff, raw_len, entry_err, ret_cmn, has_objtype, objtype, has_fileid, ret_file, dev, ino, nlink, mtime_sec, st_fl, mnt_status, dsize, asize, .. } => {
rec_at = rec_end;
let cur_ord: u32 = *entry_ord;
*entry_ord += 1;
let take_len: u64 = {
let cbuf = &(match slot {
ChunkSlot::Primary => &ws.dent_buf,
ChunkSlot::Secondary => &ws.dent_buf2,
});
let raw_full = &cbuf[noff as usize..(noff + raw_len) as usize];
if raw_len <= 65534 {
raw_len
} else if rt::bytes::is_valid_utf8(raw_full) {
clamp_utf8_prefix(raw_full, 65534)
} else {
65534
}
};
let known_type: bool = has_objtype && objtype != 0;
let init_kind: EntryKind = entry_kind_of_file_kind(heme_walk::darwin_objtype_kind(objtype));
// A file's and a symlink's sizes are the record's `ATTR_FILE_DATALENGTH`; a
// record that leaves it out would report 0 B, so it is a stat instead.
let size_kind: bool = matches!(init_kind, EntryKind::File) || matches!(init_kind, EntryKind::Symlink);
let has_req_attrs: bool = has_fileid && (!size_kind || (ret_file & req_file) == req_file);
let has_mtime: bool = (ret_cmn & heme_walk::DARWIN_ATTR_CMN_MODTIME) != 0;
let pre_excl: ExcludeKind = {
let cbuf = &(match slot {
ChunkSlot::Primary => &ws.dent_buf,
ChunkSlot::Secondary => &ws.dent_buf2,
});
let leaf_view = &cbuf[noff as usize..(noff + take_len) as usize];
if has_excludes && known_type && heme_walk::excluded_bytes(&opts.excludes, &job.path_cstr[rel_off as usize..full_len as usize], leaf_view, if matches!(init_kind, EntryKind::Dir) {
heme_walk::EntryKind::Dir
} else {
heme_walk::EntryKind::File
}, &mut ws.excl_scratch) {
ExcludeKind::Pattern
} else {
ExcludeKind::None
}
};
let mut final_fl: u32 = st_fl;
let mut we: RawEntry = if !matches!(pre_excl, ExcludeKind::None) {
RawEntry { name_off: 0, name_len: 0, kind: init_kind, exclude: pre_excl, dsize: 0, asize: 0, dev: cur_dev, ino: 0, nlink: 1, mtime: 0, read_err: false, flags_extra: 0, child_ticket: 0, errno_code: 0 }
} else if entry_err != 0 || !known_type || !has_req_attrs || (want_mtime && !has_mtime) || (matches!(init_kind, EntryKind::Dir) && (mnt_status != 0 || (st_fl & DARWIN_SF_FIRMLINK) != 0)) {
// The kernel could not describe this entry, or left out an attribute the
// scanner reads: one `fstatat` answers exactly what the cursor path answers,
// so the entry is never reported as 0 B or dropped as `Other`.
let (st_we, fl) = match slot {
ChunkSlot::Primary => stat_dirent_raw(dir, &ws.dent_buf, noff, raw_len, init_kind, cur_dev, want_mtime, opts.deref, &mut ws.stx, &mut ws.st),
ChunkSlot::Secondary => stat_dirent_raw(dir, &ws.dent_buf2, noff, raw_len, init_kind, cur_dev, want_mtime, opts.deref, &mut ws.stx, &mut ws.st),
};
final_fl = fl | (st_fl & DARWIN_SF_FIRMLINK);
st_we
} else if is_darwin_firmlink(st_fl, opts.one_file_system) {
RawEntry { name_off: 0, name_len: 0, kind: init_kind, exclude: ExcludeKind::Firmlink, dsize: 0, asize: 0, dev: cur_dev, ino: 0, nlink: 1, mtime: 0, read_err: false, flags_extra: 0, child_ticket: 0, errno_code: 0 }
} else {
RawEntry { name_off: 0, name_len: 0, kind: init_kind, exclude: ExcludeKind::None, dsize, asize: if matches!(init_kind, EntryKind::Dir) {
0
} else {
asize
}, dev, ino, nlink: if matches!(init_kind, EntryKind::Dir) {
1
} else {
nlink
}, mtime: if want_mtime {
mtime_sec
} else {
0
}, read_err: false, flags_extra: darwin_stat_extra_flags(st_fl), child_ticket: 0, errno_code: 0 }
};
finish_scanned_entry::<S>(opts, dir, job, root_dev, cur_dev, has_excludes, rel_off, full_len, slot, noff, raw_len, take_len, cur_ord, known_type, final_fl, matches!(init_kind, EntryKind::Symlink), &mut we, dir_reg_files, dir_bytes, ws, sink);
},
}
}
Ok(())
}
