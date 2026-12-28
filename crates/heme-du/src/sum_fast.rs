//! `apps/bdu/sum_fast.blood`.
use crate::*;

pub(crate) const FAST_OPEN_CAP_1T: u32 = 256;

pub(crate) const FAST_OPEN_CAP_MT: u32 = 64;

pub(crate) const FAST_FLAT_FALLBACK_BYTES: u64 = 32000;

pub(crate) const FAST_PEEL_MAX_DEPTH: u64 = 64;

#[derive(Clone, Copy, Debug)]
pub(crate) struct FastSub {
pub(crate) name_off: u64,
pub(crate) name_len: u16,
pub(crate) need_stat: bool,
pub(crate) dev: u64,
pub(crate) ino: u64,
pub(crate) ticket: u32,
pub(crate) entry_ord: u32,
pub(crate) depth: u32,
pub(crate) pre_dsize: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct FastFrame {
pub(crate) sub_base: u32,
pub(crate) sub_idx: u32,
pub(crate) sub_end: u32,
pub(crate) name_base: u64,
pub(crate) path_len: u32,
pub(crate) parent_path_len: u32,
pub(crate) anc_len: u32,
pub(crate) has_anc: bool,
pub(crate) raw_fd: i32,
pub(crate) ticket: u32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct FastHl {
pub(crate) dev: u64,
pub(crate) ino: u64,
pub(crate) size: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct FastSumOpts {
pub threads: u64,
pub apparent: bool,
pub count_links: bool,
pub one_file_system: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct FastSumCfg {
pub apparent: bool,
pub count_links: bool,
pub one_file_system: bool,
pub root_dev: u64,
pub open_cap: u32,
pub defer_hl: bool,
pub has_excl: bool,
}

#[derive(Debug)]
pub(crate) struct FastJob {
pub(crate) path: Bytes,
pub(crate) anc: Vec<u64>,
pub(crate) need_stat: bool,
pub(crate) dev: u64,
pub(crate) ino: u64,
pub(crate) ticket: u32,
pub(crate) parent_ticket: u32,
pub(crate) entry_ord: u32,
pub(crate) depth: u32,
pub(crate) pre_dsize: u64,
pub(crate) leaf_len: u16,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct FastInoSlot {
pub(crate) ino: u64,
pub(crate) dev: u64,
}

/// Single-array open-addressed `(dev, ino)` set for non-zero inodes (`ino == 0` marks empty).
#[derive(Debug)]
pub struct FastInoSet {
pub slots: Vec<FastInoSlot>,
pub len: u64,
}

impl FastInoSet {
pub fn new() -> FastInoSet {
FastInoSet { slots: Vec::new(), len: 0 }
}
}

impl FastInoSet {
pub(crate) fn with_capacity(n: u64) -> FastInoSet {
if n == 0 {
return FastInoSet::new();
}
let mut cap: u64 = 64;
while cap * 7 <= n * 10 {
cap *= 2;
}
// SAFETY: `FastInoSlot` has only numbers and `bool`s, and all of them are zero.
FastInoSet { slots: unsafe { rt::zeroed(FastInoSlot { ino: 0, dev: 0 }, cap as usize) }, len: 0 }
}
}

impl FastInoSet {
#[cold]
pub(crate) fn grow(&mut self) {
let new_cap: u64 = if self.slots.is_empty() {
64
} else {
self.slots.len() as u64 * 2
};
// SAFETY: `FastInoSlot` has only numbers and `bool`s, and all of them are zero.
let mut ns: Vec<FastInoSlot> = unsafe { rt::zeroed(FastInoSlot { ino: 0, dev: 0 }, new_cap as usize) };
if !self.slots.is_empty() {
let mask: u64 = new_cap - 1;
for k in 0..self.slots.len() as u64 {
let sl: FastInoSlot = self.slots[k as usize];
if sl.ino == 0 {
continue;
}
let mut p: u64 = mix_dev_ino(sl.dev, sl.ino) & mask;
while ns[p as usize].ino != 0 {
p = (p + 1) & mask;
}
ns[p as usize] = sl;
}
}
self.slots = ns;
}
}

impl FastInoSet {
#[inline]
pub(crate) fn take(&mut self, dev: u64, ino: u64) -> bool {
if ino == 0 {
return false;
}
if self.slots.is_empty() || (self.len + 1) * 10 >= self.slots.len() as u64 * 7 {
self.grow();
}
let mask: u64 = self.slots.len() as u64 - 1;
let mut p: u64 = mix_dev_ino(dev, ino) & mask;
loop {
let sl: FastInoSlot = self.slots[p as usize];
if sl.ino == 0 {
self.slots[p as usize] = FastInoSlot { ino, dev };
self.len += 1;
return false;
}
if sl.ino == ino && sl.dev == dev {
return true;
}
p = (p + 1) & mask;
}
}
}

#[derive(Debug)]
pub(crate) struct FastScratch {
pub(crate) buf: Bytes,
pub(crate) stx: StatxBuf,
pub(crate) st: CStat,
pub(crate) path_buf: Bytes,
pub(crate) sub_names: Bytes,
pub(crate) subs: Vec<FastSub>,
pub(crate) anc: Vec<u64>,
pub(crate) hl_seen: FastInoSet,
pub(crate) hl_hits: Vec<FastHl>,
pub(crate) deferred_jobs: Vec<FastJob>,
pub(crate) diags: Vec<ScanErrDiag>,
pub(crate) total: u64,
pub(crate) errors: u64,
pub(crate) overflow: bool,
pub(crate) fast_excl: Vec<FastExcl>,
pub(crate) sum_mode: u8,
pub(crate) cur_tk: u32,
pub(crate) cur_ptk: u32,
pub(crate) cur_depth: u32,
pub(crate) cur_ord: u32,
pub(crate) cur_leaf_ord: u32,
pub(crate) cur_leaf_len: u16,
pub(crate) root_rel_off: u32,
pub(crate) next_tk: u32,
pub(crate) cur_own_d: u64,
pub(crate) sink: SummarySink,
}

#[derive(Debug)]
pub struct FastSumResult {
pub clean_raw: Bytes,
pub total: u64,
pub errors: u64,
pub diags: Vec<ScanErrDiag>,
}

impl FastScratch {
pub(crate) fn new() -> FastScratch {
FastScratch { buf: Bytes::new(), stx: rt::os::zero_statx(), st: rt::sys::zero_stat(), path_buf: Bytes::with_capacity(256), sub_names: Bytes::new(), subs: Vec::new(), anc: Vec::new(), hl_seen: FastInoSet::new(), hl_hits: Vec::new(), deferred_jobs: Vec::new(), diags: Vec::new(), total: 0, errors: 0, overflow: false, fast_excl: Vec::new(), sum_mode: 0, cur_tk: 0, cur_ptk: 0, cur_depth: 0, cur_ord: 0, cur_leaf_ord: 0, cur_leaf_len: 0, root_rel_off: 0, next_tk: 1, cur_own_d: 0, sink: new_summary_sink(ReportOpts::default(), false, false) }
}
}

#[inline]
pub(crate) fn fast_anc_has(anc: &[u64], dev: u64, ino: u64) -> bool {
let mut i: u64 = 0;
let n: u64 = anc.len() as u64;
while i + 1 < n {
if anc[i as usize] == dev && anc[(i + 1) as usize] == ino {
return true;
}
i += 2;
}
false
}

pub(crate) fn fast_close_raw_if_open(fd: &mut i32) {
if *fd >= 0 {
let raw: i32 = *fd;
*fd = -1;
rt::DirFd::close_quiet(rt::DirFd::from_raw(raw));
}
}

pub(crate) fn fast_take_frame_fd(frames: &mut Vec<FastFrame>, idx: u64, open_fds: &mut u32) -> i32 {
let fd: i32 = frames[idx as usize].raw_fd;
if fd >= 0 {
frames[idx as usize].raw_fd = -1;
if *open_fds > 0 {
*open_fds -= 1;
}
}
fd
}

pub(crate) fn fast_close_all_frames(frames: &mut Vec<FastFrame>, open_fds: &mut u32) {
for i in 0..frames.len() as u64 {
let mut fd: i32 = fast_take_frame_fd(frames, i, open_fds);
fast_close_raw_if_open(&mut fd);
}
}

pub(crate) fn fast_evict_oldest_fd(frames: &mut Vec<FastFrame>, skip_idx: u64, open_fds: &mut u32) -> bool {
for i in 0..frames.len() as u64 {
if i == skip_idx {
continue;
}
let mut fd: i32 = fast_take_frame_fd(frames, i, open_fds);
if fd >= 0 {
fast_close_raw_if_open(&mut fd);
return true;
}
}
false
}

#[cold]
pub(crate) fn fast_diag_dir(sc: &mut FastScratch, code: i32) {
sc.errors += 1;
if code != 0 {
sc.diags.push(ScanErrDiag { path: bytes_to_str_lossy(&sc.path_buf, 0, sc.path_buf.len() as u64), code });
}
}

#[cold]
pub(crate) fn fast_diag_child(sc: &mut FastScratch, leaf: &[u8], code: i32) {
sc.errors += 1;
if code != 0 {
let saved: u64 = sc.path_buf.len() as u64;
if !leaf.is_empty() {
push_path_sep_if_needed(&mut sc.path_buf);
rt::push_bytes(&mut sc.path_buf, leaf);
}
sc.diags.push(ScanErrDiag { path: bytes_to_str_lossy(&sc.path_buf, 0, sc.path_buf.len() as u64), code });
sc.path_buf.truncate(saved as usize);
}
}

pub(crate) fn fast_push_sum_dir_rec(sc: &mut FastScratch, only_child: u32, dsize: u64, asize: u64, items: u64) {
let plen: u64 = sc.path_buf.len() as u64;
let ll: u64 = sc.cur_leaf_len as u64;
let (no, nl) = if sc.cur_tk == 0 || ll == 0 || ll > plen {
(NameOff { raw: 0 }, 0u16)
} else {
sc.sink.dir_names.push_bytes(&sc.path_buf[(plen - ll) as usize..plen as usize])
};
sc.sink.dirs.push(SumWorkerDir { ticket: sc.cur_tk, parent_ticket: sc.cur_ptk, entry_ord: sc.cur_leaf_ord, depth: sc.cur_depth, only_child_ticket: only_child, dsize, asize, items, name_off: no, name_len: nl });
}

#[cold]
pub(crate) fn fast_handle_open_err(cfg: FastSumCfg, parent_raw: i32, sub: FastSub, code: i32, sc: &mut FastScratch) {
let sm: u8 = sc.sum_mode;
if !sub.need_stat {
if sm > 0 {
fast_push_sum_dir_rec(sc, 0, sub.pre_dsize, 0, 0);
}
fast_diag_dir(sc, code);
return;
}
let st_ok: Option<CStat> = if parent_raw >= 0 {
let pdir: DirFd = rt::DirFd::from_raw(parent_raw);
let ok: bool = match 'try_8: {
match pdir.fstatat_in(&sc.sub_names, sub.name_off, sub.name_len as u64, &mut sc.st, rt::os::AT_SYMLINK_NOFOLLOW) { Ok(v) => v, Err(e) => break 'try_8 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
let _ = rt::DirFd::into_raw(pdir);
if ok {
Some(sc.st)
} else {
None
}
} else {
match lstat_via_parent_bytes(&sc.path_buf) {
Ok(s) => Some(s),
Err(_) => None,
}
};
match st_ok {
Some(st) => {
let d: u64 = rt::sys::stat_dev(st);
let ino: u64 = rt::sys::stat_ino(st);
let other_fs: bool = is_other_fs(cfg.one_file_system, d, cfg.root_dev);
if matches!(mode_to_kind(rt::sys::stat_mode(st)), EntryKind::Dir) {
let is_cyc: bool = ino != 0 && fast_anc_has(&sc.anc, d, ino);
if other_fs || is_cyc {
if sm == 2 {
sc.overflow = true;
}
return;
}
let od: u64 = stat_disk_bytes(st);
if sm > 0 {
fast_push_sum_dir_rec(sc, 0, od, 0, 0);
} else if !cfg.apparent {
sc.total = add_sat(sc.total, od);
}
fast_diag_dir(sc, code);
} else if code == libc::ENOTDIR || code == libc::ELOOP {
if sm > 0 {
sc.overflow = true;
return;
}
if other_fs {
return;
}
let sz: u64 = if cfg.apparent {
stat_apparent_bytes(st)
} else {
stat_disk_bytes(st)
};
fast_account_nondir(cfg, d, ino, clamp_nlink_u32(rt::sys::stat_nlink(st)), sz, sc);
} else {
if sm > 0 {
fast_push_sum_dir_rec(sc, 0, 0, 0, 0);
}
fast_diag_dir(sc, code);
}
},
None => {
if sm > 0 {
fast_push_sum_dir_rec(sc, 0, 0, 0, 0);
}
fast_diag_dir(sc, code);
},
}
}

#[inline]
pub(crate) fn fast_record_hardlink(cfg: FastSumCfg, dev: u64, ino: u64, sz: u64, sc: &mut FastScratch) {
if !sc.hl_seen.take(dev, ino) {
if cfg.defer_hl {
sc.hl_hits.push(FastHl { dev, ino, size: sz });
} else {
sc.total = add_sat(sc.total, sz);
}
}
}

#[inline]
pub(crate) fn fast_account_nondir(cfg: FastSumCfg, dev: u64, ino: u64, nlink: u32, sz: u64, sc: &mut FastScratch) {
if should_dedupe_hardlink(cfg.count_links, false, nlink, ino) {
fast_record_hardlink(cfg, dev, ino, sz, sc);
} else {
sc.total = add_sat(sc.total, sz);
}
}

#[inline]
pub(crate) fn fast_push_sub(sc: &mut FastScratch, leaf: &[u8], need_stat: bool, dev: u64, ino: u64) {
let off: u64 = sc.sub_names.len() as u64;
rt::push_bytes(&mut sc.sub_names, leaf);
rt::push_byte(&mut sc.sub_names, 0);
sc.subs.push(FastSub { name_off: off, name_len: leaf.len() as u64 as u16, need_stat, dev, ino, ticket: 0, entry_ord: 0, depth: 0, pre_dsize: 0 });
}

/// Decodes one filled dirent chunk in `sc.buf[0..filled]` via `std.os.DirCursor`, statting
/// non-directories (and `DT_DIR` entries when `one_file_system` is true) and deferring other
/// `DT_DIR` entries until opened. Returns `false` if a record is malformed (`EINVAL`).
pub(crate) fn fast_process_chunk(cfg: FastSumCfg, dir: &DirFd, filled: u64, sc: &mut FastScratch) -> bool {
let buf = std::mem::take(&mut sc.buf);
let excl = std::mem::take(&mut sc.fast_excl);
let ok = fast_process_chunk_lent(cfg, dir, filled, &buf, &excl, sc);
sc.buf = buf;
sc.fast_excl = excl;
ok
}

/// `fast_process_chunk`. the names of a chunk are read while the rest of `sc` changes; Blood shares the buffer, here it is taken out of `sc` and put back.
fn fast_process_chunk_lent(cfg: FastSumCfg, dir: &DirFd, filled: u64, buf: &Bytes, excl: &[FastExcl], sc: &mut FastScratch) -> bool {
if filled > buf.len() as u64 {
fast_diag_dir(sc, libc::EINVAL);
return false;
}
let v = &buf[..filled as usize];
let fx = excl;
let one_fs: bool = cfg.one_file_system;
let apparent: bool = cfg.apparent;
let count_links: bool = cfg.count_links;
let has_excl: bool = cfg.has_excl;
let bdir: BorrowedDirFd = dir.borrow_dir();
let mut acc: u64 = 0;
let mut at: u64 = 0;
while at < filled {
let de: LinuxDirent = match decode_linux_dirent(v, at) {
Some(d) => d,
None => {
sc.total = add_sat(sc.total, acc);
fast_diag_dir(sc, libc::EINVAL);
return false;
},
};
at = de.next_at;
let noff: u64 = de.name_off;
let nlen: u64 = de.name_len;
if is_dot_name(v, noff, nlen) {
continue;
}
let nend: u64 = noff + nlen;
let dt: u8 = de.dtype;
if has_excl && dt != 0 && fast_excl_matches(fx, &v[noff as usize..(noff + clamp_leaf_len(v, noff, nlen)) as usize], dt == 4) {
continue;
}
if !one_fs && dt == 4 {
fast_push_sub(sc, &v[noff as usize..nend as usize], true, 0, 0);
continue;
}
let code: i32 = match 'try_10: {
match bdir.statx_in(buf, noff, nlen, STATX_FLAGS, rt::os::STATX_LITE, &mut sc.stx) { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
Ok(0)
} { Ok(v) => v, Err(Errno { code }) => code, };
if code != 0 {
fast_diag_child(sc, &v[noff as usize..nend as usize], code);
continue;
}
let is_dir: bool = (sc.stx.mode & 0xF000) == 0x4000;
if has_excl && dt == 0 && fast_excl_matches(fx, &v[noff as usize..(noff + clamp_leaf_len(v, noff, nlen)) as usize], is_dir) {
continue;
}
if one_fs && stx_dev(sc.stx) != cfg.root_dev {
continue;
}
if is_dir {
let d: u64 = stx_dev(sc.stx);
let ino: u64 = sc.stx.ino;
if ino != 0 && fast_anc_has(&sc.anc, d, ino) {
continue;
}
if !apparent {
acc = add_sat(acc, u64_blocks_to_disk_bytes(sc.stx.blocks));
}
fast_push_sub(sc, &v[noff as usize..nend as usize], false, d, ino);
continue;
}
let sz: u64 = if apparent {
sc.stx.size
} else {
u64_blocks_to_disk_bytes(sc.stx.blocks)
};
if should_dedupe_hardlink(count_links, false, sc.stx.nlink, sc.stx.ino) {
{ let dev = stx_dev(sc.stx); let ino = sc.stx.ino; fast_record_hardlink(cfg, dev, ino, sz, sc) };
} else {
acc = add_sat(acc, sz);
}
}
sc.total = add_sat(sc.total, acc);
true
}

#[inline]
pub(crate) fn fast_top_cutoff(s: &SummarySink, lim: u64, app: bool) -> (u64, u64) {
if lim == 0 || (s.top_files.len() as u64) < lim {
return (0, u64::MAX);
}
let tf: SumTopFile = s.top_files[(lim - 1) as usize];
let fo: u64 = tf.name_off.raw as u64;
(sum_file_sz(tf, app), prefix8_be(&s.file_names.bytes[fo as usize..(fo + tf.name_len as u64) as usize]))
}

pub(crate) fn fast_process_sum_chunk(cfg: FastSumCfg, dir: &DirFd, filled: u64, sc: &mut FastScratch) -> bool {
let buf = std::mem::take(&mut sc.buf);
let excl = std::mem::take(&mut sc.fast_excl);
let ok = fast_process_sum_chunk_lent(cfg, dir, filled, &buf, &excl, sc);
sc.buf = buf;
sc.fast_excl = excl;
ok
}

/// `fast_process_sum_chunk`. the names of a chunk are read while the rest of `sc` changes; Blood shares the buffer, here it is taken out of `sc` and put back.
fn fast_process_sum_chunk_lent(cfg: FastSumCfg, dir: &DirFd, filled: u64, buf: &Bytes, excl: &[FastExcl], sc: &mut FastScratch) -> bool {
if filled > buf.len() as u64 {
fast_diag_dir(sc, libc::EINVAL);
return false;
}
let v = &buf[..filled as usize];
let fx = excl;
let one_fs: bool = cfg.one_file_system;
let apparent: bool = cfg.apparent;
let count_links: bool = cfg.count_links;
let has_excl: bool = cfg.has_excl;
let is_full: bool = sc.sum_mode == 2;
let ptk: u32 = sc.cur_tk;
let cdepth: u32 = sc.cur_depth + 1;
let mut ord: u32 = sc.cur_ord;
let rep_opts: ReportOpts = sc.sink.rep_opts;
let top_lim: u64 = if is_full {
sc.sink.top_limit
} else {
0
};
let by_ext: bool = is_full && rep_opts.by_ext;
let cd_ok: bool = is_full && depth_ok(cdepth as u64, rep_opts.max_depth);
let mut top_len: u64 = sc.sink.top_files.len() as u64;
let (mut cut_sz, mut cut_pfx) = fast_top_cutoff(&sc.sink, top_lim, apparent);
let roff: u64 = sc.root_rel_off as u64;
let plen: u64 = sc.path_buf.len() as u64;
let bdir: BorrowedDirFd = dir.borrow_dir();
let mut acc_d: u64 = sc.sink.cur_acc_d;
let mut acc_a: u64 = sc.sink.cur_acc_a;
let mut acc_items: u64 = sc.sink.cur_acc_items;
let mut ndirs: u32 = sc.sink.cur_direct_non_dirs;
let mut ok: bool = true;
let mut at: u64 = 0;
while at < filled {
let de: LinuxDirent = match decode_linux_dirent(v, at) {
Some(d) => d,
None => {
fast_diag_dir(sc, libc::EINVAL);
ok = false;
break;
},
};
at = de.next_at;
let noff: u64 = de.name_off;
let nlen: u64 = de.name_len;
if is_dot_name(v, noff, nlen) {
continue;
}
let cur_ord: u32 = ord;
ord += 1;
let dt: u8 = de.dtype;
let tlen: u64 = clamp_leaf_len(v, noff, nlen);
let leaf = &v[noff as usize..(noff + tlen) as usize];
if has_excl && dt != 0 && fast_excl_matches(fx, leaf, dt == 4) {
if is_full {
sc.sink.excluded += 1;
}
continue;
}
if !one_fs && dt == 4 {
if is_full {
acc_items += 1;
sc.sink.dirs_count += 1;
}
fast_push_sub(sc, &v[noff as usize..(noff + nlen) as usize], true, 0, 0);
let si: u64 = sc.subs.len() as u64 - 1;
sc.subs[si as usize].entry_ord = cur_ord;
sc.subs[si as usize].depth = cdepth;
continue;
}
let code: i32 = match 'try_12: {
match bdir.statx_in(buf, noff, nlen, STATX_FLAGS, rt::os::STATX_LITE, &mut sc.stx) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
Ok(0)
} { Ok(v) => v, Err(Errno { code }) => code, };
if code != 0 {
if is_full {
acc_items += 1;
ndirs += 1;
if dt == 4 {
sc.sink.dirs_count += 1;
} else if dt == 8 {
sc.sink.files += 1;
} else if dt == 10 {
sc.sink.symlinks += 1;
}
}
fast_diag_child(sc, leaf, code);
continue;
}
let ft: u16 = sc.stx.mode & 0xF000;
let is_dir: bool = ft == 0x4000;
if has_excl && dt == 0 && fast_excl_matches(fx, leaf, is_dir) {
if is_full {
sc.sink.excluded += 1;
}
continue;
}
if one_fs && stx_dev(sc.stx) != cfg.root_dev {
if is_full {
sc.sink.excluded += 1;
}
continue;
}
if is_dir {
let d: u64 = stx_dev(sc.stx);
let ino: u64 = sc.stx.ino;
if ino != 0 && fast_anc_has(&sc.anc, d, ino) {
if is_full {
sc.sink.excluded += 1;
}
continue;
}
if is_full {
acc_items += 1;
sc.sink.dirs_count += 1;
}
fast_push_sub(sc, &v[noff as usize..(noff + nlen) as usize], false, d, ino);
let si: u64 = sc.subs.len() as u64 - 1;
sc.subs[si as usize].entry_ord = cur_ord;
sc.subs[si as usize].depth = cdepth;
sc.subs[si as usize].pre_dsize = u64_blocks_to_disk_bytes(sc.stx.blocks);
continue;
}
let kind: EntryKind = if ft == 0x8000 {
EntryKind::File
} else if ft == 0xA000 {
EntryKind::Symlink
} else {
EntryKind::Other
};
if is_full {
acc_items += 1;
ndirs += 1;
if ft == 0x8000 {
sc.sink.files += 1;
} else if ft == 0xA000 {
sc.sink.symlinks += 1;
}
}
let dsz: u64 = if is_full || !apparent {
u64_blocks_to_disk_bytes(sc.stx.blocks)
} else {
0
};
let asz: u64 = if is_full || apparent {
sc.stx.size
} else {
0
};
if should_dedupe_hardlink(count_links, false, sc.stx.nlink, sc.stx.ino) {
let (hoff, hlen) = if top_lim > 0 || by_ext {
sc.sink.hl_names.push_bytes(leaf)
} else {
(NameOff { raw: 0 }, 0)
};
sc.sink.hl_hits.push(SumHlHit { parent_ticket: ptk, entry_ord: cur_ord, depth: cdepth, kind, dev: stx_dev(sc.stx), ino: sc.stx.ino, dsize: dsz, asize: asz, name_off: hoff, name_len: hlen });
continue;
}
if is_full {
acc_d = add_sat(acc_d, dsz);
acc_a = add_sat(acc_a, asz);
} else if apparent {
acc_a = add_sat(acc_a, asz);
} else {
acc_d = add_sat(acc_d, dsz);
}
if is_full {
let sz: u64 = if apparent {
asz
} else {
dsz
};
if cd_ok && size_ok(sz, rep_opts) {
sc.sink.file_rows += 1;
if top_lim > 0 && (top_len < top_lim || sz > cut_sz || (sz == cut_sz && prefix8_be(leaf) <= cut_pfx)) {
let prel = if roff <= plen {
&sc.path_buf[roff as usize..plen as usize]
} else {
&sc.path_buf[..0]
};
consider_worker_top_file(&mut sc.sink.top_files, &mut sc.sink.file_names, &mut sc.sink.top_rels, top_lim, apparent, ptk, cur_ord, cdepth, kind, dsz, asz, prel, leaf);
top_len = sc.sink.top_files.len() as u64;
if top_len == top_lim {
let (cs, cp) = fast_top_cutoff(&sc.sink, top_lim, apparent);
cut_sz = cs;
cut_pfx = cp;
}
}
}
if by_ext {
record_ext_bytes(&mut sc.sink.ext_tab, leaf, sz);
}
}
}
sc.cur_ord = ord;
sc.sink.cur_acc_d = acc_d;
sc.sink.cur_acc_a = acc_a;
sc.sink.cur_acc_items = acc_items;
sc.sink.cur_direct_non_dirs = ndirs;
ok
}

pub(crate) fn fast_reset_sum_dir(sc: &mut FastScratch) {
sc.cur_ord = 0;
sc.sink.cur_acc_d = sc.cur_own_d;
sc.sink.cur_acc_a = 0;
sc.sink.cur_acc_items = 0;
sc.sink.cur_direct_non_dirs = 0;
}

pub(crate) fn fast_finish_sum_dir(sc: &mut FastScratch, sub_base: u64, sub_end: u64, base_tk: u32) {
let nsub: u64 = sub_end - sub_base;
for k in 0..nsub {
sc.subs[(sub_base + k) as usize].ticket = base_tk + k as u32;
}
let ad: u64 = sc.sink.cur_acc_d;
let aa: u64 = sc.sink.cur_acc_a;
let ai: u64 = sc.sink.cur_acc_items;
{ let only_child = if nsub == 1 && sc.sink.cur_direct_non_dirs == 0 {
base_tk
} else {
0
}; fast_push_sum_dir_rec(sc, only_child, ad, aa, ai) }
}

/// Reads all dirent chunks of `dir`. When `bail_on_flat` is true (MT root peel), returns `false`
/// immediately if the first chunk is nearly full and contains fewer than 2 subdirectories so the
/// caller can fall back to the 4-worker flat-directory stat farm in `scan/walk.blood`.
/// Returns `true` when a valid first dirent chunk holds fewer than 2 non-dot `DT_DIR` / `DT_UNKNOWN`
/// entries, letting MT root peel bail to the stat farm without statting the chunk twice.
pub(crate) fn fast_chunk_is_flat(v: &[u8]) -> bool {
let filled: u64 = v.len() as u64;
let mut at: u64 = 0;
let mut dirs: u64 = 0;
while at < filled {
let de: LinuxDirent = match decode_linux_dirent(v, at) {
Some(d) => d,
None => return false,
};
at = de.next_at;
if is_dot_name(v, de.name_off, de.name_len) {
continue;
}
if de.dtype == 4 || de.dtype == 0 {
dirs += 1;
if dirs >= 2 {
return false;
}
}
}
true
}

pub(crate) fn fast_read_dir_all(cfg: FastSumCfg, dir: &DirFd, sub_base: u64, bail_on_flat: bool, sc: &mut FastScratch) -> bool {
let mut cur: DirCursor = rt::DirCursor::new();
let mut first: bool = true;
let mut req_cap: u64 = DENT_BUF_BYTES;
loop {
let more: Result<bool, i32> = match 'try_16: {
Ok(Ok(match cur.read_chunk(dir, &mut sc.buf, req_cap) { Ok(v) => v, Err(e) => break 'try_16 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match more {
Err(code) => {
fast_diag_dir(sc, code);
return true;
},
Ok(false) => return true,
Ok(true) => {
let filled: u64 = cur.chunk_bytes();
if first && bail_on_flat && !cfg.has_excl && filled >= FAST_FLAT_FALLBACK_BYTES && filled <= sc.buf.len() as u64 {
if fast_chunk_is_flat(&sc.buf[..filled as usize]) {
return false;
}
}
let ok: bool = if sc.sum_mode > 0 {
fast_process_sum_chunk(cfg, dir, filled, sc)
} else {
fast_process_chunk(cfg, dir, filled, sc)
};
if !ok {
return true;
}
if first && bail_on_flat && !cfg.has_excl && filled >= FAST_FLAT_FALLBACK_BYTES && (sc.subs.len() as u64 - sub_base) < 2 {
return false;
}
if filled + 1024 >= req_cap && req_cap < FARM_BYTES {
req_cap *= 2;
}
first = false;
},
}
}
}

/// Validates and opens an initial directory `(dir, need_stat, dev, ino)`. Returns `Some((dev, ino))`
/// to descend into `dir`, or `None` if skipped (`-x` / cycle / `statx_self` error); caller always
/// retains responsibility for closing `dir`.
pub(crate) fn fast_enter_dir(cfg: FastSumCfg, dir: &DirFd, need_stat: bool, known_dev: u64, known_ino: u64, sc: &mut FastScratch) -> Option<(u64, u64)> {
let sm: u8 = sc.sum_mode;
if !need_stat {
if known_ino != 0 && fast_anc_has(&sc.anc, known_dev, known_ino) {
if sm == 2 {
sc.overflow = true;
}
return None;
}
return Some((known_dev, known_ino));
}
let code: i32 = match 'try_17: {
match dir.statx_self(rt::os::STATX_BLOCKS | rt::os::STATX_INO, &mut sc.stx) { Ok(v) => v, Err(e) => break 'try_17 Err(e) };
Ok(0)
} { Ok(v) => v, Err(Errno { code }) => code, };
if code != 0 {
if sm > 0 {
sc.overflow = true;
return None;
}
fast_diag_dir(sc, code);
return None;
}
let d: u64 = stx_dev(sc.stx);
let ino: u64 = sc.stx.ino;
if is_other_fs(cfg.one_file_system, d, cfg.root_dev) || (ino != 0 && fast_anc_has(&sc.anc, d, ino)) {
if sm == 2 {
sc.overflow = true;
}
return None;
}
let od: u64 = u64_blocks_to_disk_bytes(sc.stx.blocks);
if sm > 0 {
sc.cur_own_d = od;
} else if !cfg.apparent {
sc.total = add_sat(sc.total, od);
}
Some((d, ino))
}

pub(crate) fn fast_make_job(sc: &FastScratch, f_path_len: u64, f_anc_len: u64, sub: FastSub, parent_ticket: u32) -> FastJob {
let nlen: u64 = sub.name_len as u64;
let noff: u64 = sub.name_off;
let mut p: Bytes = Bytes::with_capacity((f_path_len + nlen + 1) as usize);
if f_path_len > 0 {
rt::push_bytes(&mut p, &sc.path_buf[..f_path_len as usize]);
}
push_path_sep_if_needed(&mut p);
rt::push_bytes(&mut p, &sc.sub_names[noff as usize..(noff + nlen) as usize]);
let mut anc: Vec<u64> = Vec::with_capacity(f_anc_len as usize);
for k in 0..f_anc_len {
anc.push(sc.anc[k as usize]);
}
FastJob { path: p, anc, need_stat: sub.need_stat, dev: sub.dev, ino: sub.ino, ticket: sub.ticket, parent_ticket, entry_ord: sub.entry_ord, depth: sub.depth, pre_dsize: sub.pre_dsize, leaf_len: sub.name_len }
}

/// Donates the back half of the shallowest frame with pending siblings to idle sibling workers.
pub(crate) fn fast_donate_shallow(frames: &mut Vec<FastFrame>, sc: &FastScratch, ch: &Channel<FastJob>, out_cnt: &Atomic<u64>) {
let nf: u64 = frames.len() as u64;
if nf == 0 {
return;
}
let top: u64 = nf - 1;
for fi in 0..nf {
let idx: u32 = frames[fi as usize].sub_idx;
let end: u32 = frames[fi as usize].sub_end;
if end <= idx {
continue;
}
let rem: u64 = (end - idx) as u64;
let min_rem: u64 = if fi == top {
2
} else {
1
};
if rem < min_rem {
continue;
}
let give: u64 = (rem + 1) / 2;
if fi == top && give >= rem {
continue;
}
let _ = out_cnt.fetch_add(give, rt::sync::Ordering::AcqRel);
let f_plen: u64 = frames[fi as usize].path_len as u64;
let f_alen: u64 = frames[fi as usize].anc_len as u64;
let mut new_end: u32 = end;
let mut sent: u64 = 0;
for _g in 0..give {
let slot: u32 = new_end - 1;
let job: FastJob = fast_make_job(sc, f_plen, f_alen, sc.subs[slot as u64 as usize], frames[fi as usize].ticket);
match ch.send(job) {
Ok(_) => {
new_end = slot;
sent += 1;
},
Err(_) => break,
}
}
if sent < give {
let _ = out_cnt.fetch_sub(give - sent, rt::sync::Ordering::AcqRel);
}
frames[fi as usize].sub_end = new_end;
return;
}
}

pub(crate) fn fast_open_via_parent(parent_raw: i32, sub: FastSub, sc: &FastScratch) -> Result<DirFd, i32> {
let pdir: DirFd = rt::DirFd::from_raw(parent_raw);
let res: Result<DirFd, i32> = match 'try_21: {
Ok(Ok(match pdir.open_dir_at_nofollow_in(&sc.sub_names, sub.name_off, sub.name_len as u64) { Ok(v) => v, Err(e) => break 'try_21 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let _ = rt::DirFd::into_raw(pdir);
res
}

pub(crate) fn fast_open_child(frames: &mut Vec<FastFrame>, fi: u64, parent_raw: i32, sub: FastSub, open_fds: &mut u32, sc: &FastScratch) -> Result<DirFd, i32> {
if parent_raw >= 0 {
match fast_open_via_parent(parent_raw, sub, sc) {
Ok(d) => return Ok(d),
Err(code) => if code != libc::EMFILE {
return Err(code);
},
}
while fast_evict_oldest_fd(frames, fi, open_fds) {
match fast_open_via_parent(parent_raw, sub, sc) {
Ok(d) => return Ok(d),
Err(code) => if code != libc::EMFILE {
return Err(code);
},
}
}
return Err(libc::EMFILE);
}
while fast_evict_oldest_fd(frames, fi, open_fds) {
let res: Result<DirFd, i32> = match 'try_24: {
Ok(Ok(match rt::DirFd::open_path_bytes(&sc.path_buf, false) { Ok(v) => v, Err(e) => break 'try_24 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match res {
Ok(d) => return Ok(d),
Err(code) => if code != libc::EMFILE {
return Err(code);
},
}
}
match 'try_25: {
Ok(Ok(match rt::DirFd::open_path_bytes(&sc.path_buf, false) { Ok(v) => v, Err(e) => break 'try_25 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), }
}

pub(crate) fn fast_frame_fits_u32(sub_base: u64, sub_end: u64, path_len: u64, anc_len: u64) -> bool {
sub_base <= u32::MAX as u64 && sub_end <= u32::MAX as u64 && path_len <= u32::MAX as u64 && anc_len <= u32::MAX as u64
}

pub(crate) fn fast_alloc_tk_1t(sc: &mut FastScratch, nsub: u64) -> u32 {
if nsub == 0 {
return 0;
}
if nsub > u32::MAX as u64 || sc.next_tk as u64 + nsub > u32::MAX as u64 {
sc.overflow = true;
return 0;
}
let base: u32 = sc.next_tk;
sc.next_tk += nsub as u32;
base
}

pub(crate) fn fast_push_frame_inner(cfg: FastSumCfg, dir: DirFd, parent_path_len: u32, dev: u64, ino: u64, frames: &mut Vec<FastFrame>, open_fds: &mut u32, sc: &mut FastScratch, alloc_tk: impl FnOnce(u64, &mut FastScratch) -> u32) {
let has_anc: bool = ino != 0;
if has_anc {
sc.anc.push(dev);
sc.anc.push(ino);
}
let sub_base: u64 = sc.subs.len() as u64;
let name_base: u64 = sc.sub_names.len() as u64;
if sc.sum_mode > 0 {
fast_reset_sum_dir(sc);
}
let _ = fast_read_dir_all(cfg, &dir, sub_base, false, sc);
let sub_end: u64 = sc.subs.len() as u64;
let nsub: u64 = sub_end - sub_base;
if sc.sum_mode > 0 {
let base_tk: u32 = if nsub > 0 {
alloc_tk(nsub, sc)
} else {
0
};
if !sc.overflow {
fast_finish_sum_dir(sc, sub_base, sub_end, base_tk);
}
}
if sub_end == sub_base || sc.overflow {
rt::DirFd::close_quiet(dir);
sc.subs.truncate(sub_base as usize);
sc.sub_names.truncate(name_base as usize);
sc.path_buf.truncate(parent_path_len as u64 as usize);
if has_anc {
let _ = sc.anc.pop().ok_or(NotFound {});
let _ = sc.anc.pop().ok_or(NotFound {});
}
return;
}
let path_len: u64 = sc.path_buf.len() as u64;
let anc_len: u64 = sc.anc.len() as u64;
if !fast_frame_fits_u32(sub_base, sub_end, path_len, anc_len) {
rt::DirFd::close_quiet(dir);
sc.subs.truncate(sub_base as usize);
sc.sub_names.truncate(name_base as usize);
sc.path_buf.truncate(parent_path_len as u64 as usize);
if has_anc {
let _ = sc.anc.pop().ok_or(NotFound {});
let _ = sc.anc.pop().ok_or(NotFound {});
}
sc.overflow = true;
return;
}
let keep_fd: i32 = if *open_fds < cfg.open_cap || (cfg.open_cap > 0 && { let skip_idx = frames.len() as u64; fast_evict_oldest_fd(frames, skip_idx, open_fds) }) || (!cfg.defer_hl && *open_fds == 0 && sub_end == sub_base + 1) {
*open_fds += 1;
rt::DirFd::into_raw(dir)
} else {
rt::DirFd::close_quiet(dir);
-1
};
frames.push(FastFrame { sub_base: sub_base as u32, sub_idx: sub_base as u32, sub_end: sub_end as u32, name_base, path_len: path_len as u32, parent_path_len, anc_len: anc_len as u32, has_anc, raw_fd: keep_fd, ticket: sc.cur_tk });
}

pub(crate) fn fast_push_frame_for_dir(cfg: FastSumCfg, dir: DirFd, parent_path_len: u32, dev: u64, ino: u64, frames: &mut Vec<FastFrame>, open_fds: &mut u32, sc: &mut FastScratch) {
fast_push_frame_inner(cfg, dir, parent_path_len, dev, ino, frames, open_fds, sc, |n, s: &mut FastScratch| fast_alloc_tk_1t(s, n));
}

pub(crate) fn fast_set_cur_sub(sc: &mut FastScratch, sub: FastSub, parent_tk: u32) {
if sc.sum_mode > 0 {
sc.cur_tk = sub.ticket;
sc.cur_ptk = parent_tk;
sc.cur_depth = sub.depth;
sc.cur_leaf_ord = sub.entry_ord;
sc.cur_own_d = sub.pre_dsize;
sc.cur_leaf_len = sub.name_len;
}
}

pub(crate) fn fast_step_frame(cfg: FastSumCfg, frames: &mut Vec<FastFrame>, open_fds: &mut u32, defer_emfile: bool, sc: &mut FastScratch, mut alloc_tk: impl FnMut(u64, &mut FastScratch) -> u32) -> bool {
let fi: u64 = frames.len() as u64 - 1;
let idx: u32 = frames[fi as usize].sub_idx;
if idx >= frames[fi as usize].sub_end {
let mut raw: i32 = fast_take_frame_fd(frames, fi, open_fds);
fast_close_raw_if_open(&mut raw);
let f: FastFrame = match frames.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => return false, };
sc.subs.truncate(f.sub_base as u64 as usize);
sc.sub_names.truncate(f.name_base as usize);
sc.path_buf.truncate(f.parent_path_len as u64 as usize);
if f.has_anc {
let _ = sc.anc.pop().ok_or(NotFound {});
let _ = sc.anc.pop().ok_or(NotFound {});
}
return false;
}
let next_idx: u32 = idx + 1;
frames[fi as usize].sub_idx = next_idx;
let is_last: bool = next_idx >= frames[fi as usize].sub_end;
let parent_plen: u32 = frames[fi as usize].path_len;
let mut parent_raw: i32 = frames[fi as usize].raw_fd;
let mut owned_parent: i32 = if is_last {
fast_take_frame_fd(frames, fi, open_fds)
} else {
-1
};
let end_26__ = {
let sub: FastSub = sc.subs[idx as u64 as usize];
sc.path_buf.truncate(parent_plen as u64 as usize);
push_path_sep_if_needed(&mut sc.path_buf);
let noff: u64 = sub.name_off;
rt::push_bytes(&mut sc.path_buf, &sc.sub_names[noff as usize..(noff + sub.name_len as u64) as usize]);
let opened: Result<DirFd, i32> = fast_open_child(frames, fi, parent_raw, sub, open_fds, sc);
let resolved: Result<DirFd, i32> = match opened {
Ok(sub_dir) => Ok(sub_dir),
Err(code) => if code == libc::EMFILE && parent_raw >= 0 {
if owned_parent < 0 {
owned_parent = fast_take_frame_fd(frames, fi, open_fds);
}
fast_close_raw_if_open(&mut owned_parent);
parent_raw = -1;
match 'try_27: {
Ok(Ok(match rt::DirFd::open_path_bytes(&sc.path_buf, false) { Ok(v) => v, Err(e) => break 'try_27 Err(e) }))
} { Ok(v) => v, Err(Errno { code: rc }) => Err(rc), }
} else {
Err(code)
},
};
fast_set_cur_sub(sc, sub, frames[fi as usize].ticket);
match resolved {
Ok(sub_dir) => {
fast_close_raw_if_open(&mut owned_parent);
match fast_enter_dir(cfg, &sub_dir, sub.need_stat, sub.dev, sub.ino, sc) {
Some((d, ino)) => fast_push_frame_inner(cfg, sub_dir, parent_plen, d, ino, frames, open_fds, sc, &mut alloc_tk),
None => {
rt::DirFd::close_quiet(sub_dir);
sc.path_buf.truncate(parent_plen as u64 as usize);
},
}
false
},
Err(code) => {
let hit_emfile: bool = code == libc::EMFILE;
if defer_emfile && hit_emfile {
sc.deferred_jobs.push({ let f_path_len = parent_plen as u64; let f_anc_len = sc.anc.len() as u64; fast_make_job(sc, f_path_len, f_anc_len, sub, frames[fi as usize].ticket) });
} else {
fast_handle_open_err(cfg, parent_raw, sub, code, sc);
}
sc.path_buf.truncate(parent_plen as u64 as usize);
hit_emfile
},
}
};
fast_close_raw_if_open(&mut owned_parent);
end_26__
}

pub(crate) fn fast_drain_1t(cfg: FastSumCfg, frames: &mut Vec<FastFrame>, open_fds: &mut u32, sc: &mut FastScratch) {
{
while !frames.is_empty() && !sc.overflow {
let _ = fast_step_frame(cfg, frames, open_fds, false, sc, |n, s: &mut FastScratch| fast_alloc_tk_1t(s, n));
}
}
fast_close_all_frames(frames, open_fds);
}

pub(crate) fn fast_alloc_tk_mt(next_tk: &Atomic<u32>, nsub: u64, sc: &mut FastScratch) -> u32 {
if nsub > u32::MAX as u64 {
sc.overflow = true;
return 0;
}
let base: u32 = next_tk.fetch_add(nsub as u32, rt::sync::Ordering::Relaxed);
if base as u64 + nsub > u32::MAX as u64 {
sc.overflow = true;
return 0;
}
base
}

pub(crate) fn fast_drain_mt(cfg: &mut FastSumCfg, frames: &mut Vec<FastFrame>, open_fds: &mut u32, sc: &mut FastScratch, ch: &Channel<FastJob>, out_cnt: &Atomic<u64>, idle: &Atomic<u32>, fd_pressure: &Atomic<u32>, next_tk: &Atomic<u32>) {
{
while !frames.is_empty() && !sc.overflow {
if (*open_fds > 0 || cfg.open_cap > 0) && fd_pressure.load(rt::sync::Ordering::Acquire) != 0 {
if *open_fds > 0 {
fast_close_all_frames(frames, open_fds);
}
cfg.open_cap = 0;
}
if idle.load(rt::sync::Ordering::Relaxed) > 0 {
fast_donate_shallow(frames, sc, ch, out_cnt);
}
if fast_step_frame(*cfg, frames, open_fds, true, sc, |n, s: &mut FastScratch| fast_alloc_tk_mt(next_tk, n, s)) {
fd_pressure.store(1, rt::sync::Ordering::Release);
cfg.open_cap = 0;
if *open_fds > 0 {
fast_close_all_frames(frames, open_fds);
}
}
}
}
fast_close_all_frames(frames, open_fds);
}

pub(crate) fn fast_mt_worker(cfg: FastSumCfg, ch: &Channel<FastJob>, out_cnt: &Atomic<u64>, idle: &Atomic<u32>, fd_pressure: &Atomic<u32>, next_tk: &Atomic<u32>, sc_in: FastScratch) -> FastScratch {
let mut wcfg: FastSumCfg = cfg;
let mut sc: FastScratch = sc_in;
let mut frames: Vec<FastFrame> = Vec::new();
let mut job_box: Vec<FastJob> = Vec::with_capacity(1);
loop {
let mut is_closed: bool = false;
job_box.clear();
match ch.try_recv() {
Ok(value) => job_box.push(value),
Err(error) => if error == TryRecvError::Closed {
is_closed = true;
},
}
if is_closed {
break;
}
if job_box.is_empty() {
let _ = idle.fetch_add(1, rt::sync::Ordering::AcqRel);
let got: Option<FastJob> = ch.recv().ok();
let _ = idle.fetch_sub(1, rt::sync::Ordering::AcqRel);
match got {
Some(j) => job_box.push(j),
None => break,
}
}
let job: FastJob = match job_box.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
let FastJob { path, anc, need_stat, dev, ino, ticket, parent_ticket, entry_ord, depth, pre_dsize, leaf_len } = job;
let opened: Result<DirFd, i32> = match 'try_33: {
Ok(Ok(match rt::DirFd::open_path_bytes(&path, false) { Ok(v) => v, Err(e) => break 'try_33 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let resolved: Result<DirFd, i32> = match opened {
Ok(d) => Ok(d),
Err(code) => if code == libc::EMFILE {
fd_pressure.store(1, rt::sync::Ordering::Release);
wcfg.open_cap = 0;
match 'try_34: {
Ok(Ok(match rt::DirFd::open_path_bytes(&path, false) { Ok(v) => v, Err(e) => break 'try_34 Err(e) }))
} { Ok(v) => v, Err(Errno { code: rc }) => Err(rc), }
} else {
Err(code)
},
};
let dummy: FastSub = FastSub { name_off: 0, name_len: leaf_len, need_stat, dev, ino, ticket, entry_ord, depth, pre_dsize };
match resolved {
Err(code) => if code == libc::EMFILE {
sc.deferred_jobs.push(FastJob { path, anc, need_stat, dev, ino, ticket, parent_ticket, entry_ord, depth, pre_dsize, leaf_len });
} else {
sc.path_buf = path;
sc.anc = anc;
fast_set_cur_sub(&mut sc, dummy, parent_ticket);
fast_handle_open_err(wcfg, -1, dummy, code, &mut sc);
},
Ok(dir) => {
sc.path_buf = path;
sc.anc = anc;
sc.subs.clear();
sc.sub_names.clear();
fast_set_cur_sub(&mut sc, dummy, parent_ticket);
let mut open_fds: u32 = 0;
if wcfg.open_cap > 0 && fd_pressure.load(rt::sync::Ordering::Acquire) != 0 {
wcfg.open_cap = 0;
}
match fast_enter_dir(wcfg, &dir, need_stat, dev, ino, &mut sc) {
Some((d, ii)) => {
fast_push_frame_inner(wcfg, dir, 0, d, ii, &mut frames, &mut open_fds, &mut sc, |n, s: &mut FastScratch| fast_alloc_tk_mt(next_tk, n, s));
fast_drain_mt(&mut wcfg, &mut frames, &mut open_fds, &mut sc, ch, out_cnt, idle, fd_pressure, next_tk);
},
None => rt::DirFd::close_quiet(dir),
}
},
}
if sc.overflow || out_cnt.fetch_sub(1, rt::sync::Ordering::AcqRel) == 1 {
ch.close();
break;
}
}
sc
}

pub(crate) fn fast_fork_workers_inner(wi: u64, cfg: FastSumCfg, sum_mode: u8, root_rel_off: u32, rep_opts: ReportOpts, ch: &Channel<FastJob>, out_cnt: &Atomic<u64>, idle: &Atomic<u32>, fd_pressure: &Atomic<u32>, next_tk: &Atomic<u32>, sc0: FastScratch, outs: &mut Vec<FastScratch>) {
if wi == 0 {
outs.push(fast_mt_worker(cfg, ch, out_cnt, idle, fd_pressure, next_tk, sc0));
return;
}
let w_excl: Vec<FastExcl> = if cfg.has_excl {
clone_fast_excludes(&sc0.fast_excl)
} else {
Vec::new()
};
rt::tasks::scope(|scope_35__| {
let rest_t: rt::tasks::Task<'_, Result<Vec<FastScratch>, std::convert::Infallible>> = {
let w_excl = &w_excl;
scope_35__.fork(move || -> Result<_, std::convert::Infallible> { Ok(rt::tasks::run_workers::<FastScratch>(wi, |_k| {
let mut wsc: FastScratch = FastScratch::new();
wsc.sum_mode = sum_mode;
wsc.root_rel_off = root_rel_off;
if sum_mode > 0 {
wsc.sink = new_summary_sink(rep_opts, cfg.count_links, false);
}
if cfg.has_excl {
wsc.fast_excl = clone_fast_excludes(w_excl);
}
fast_mt_worker(cfg, ch, out_cnt, idle, fd_pressure, next_tk, wsc)
})) })
};
outs.push(fast_mt_worker(cfg, ch, out_cnt, idle, fd_pressure, next_tk, sc0));
for value in rt::sure(rest_t.join()) {
outs.push(value);
}
});
}

pub(crate) fn fast_fork_workers(wi: u64, cfg: FastSumCfg, ch: &Channel<FastJob>, out_cnt: &Atomic<u64>, idle: &Atomic<u32>, fd_pressure: &Atomic<u32>, sc0: FastScratch, outs: &mut Vec<FastScratch>) {
let dummy_tk: Atomic<u32> = rt::Atomic::<u32>::new(1);
fast_fork_workers_inner(wi, cfg, 0, 0, ReportOpts::default(), ch, out_cnt, idle, fd_pressure, &dummy_tk, sc0, outs);
let _ = rt::Atomic::<u32>::into_inner(dummy_tk);
}

pub(crate) fn fast_merge_and_replay_mt(cfg: FastSumCfg, outs: Vec<FastScratch>) -> Option<(u64, u64, Vec<ScanErrDiag>)> {
let mut total: u64 = 0;
let mut errors: u64 = 0;
let mut total_hl: u64 = 0;
let mut total_def: u64 = 0;
for w in 0..outs.len() as u64 {
if outs[w as usize].overflow {
return None;
}
total = add_sat(total, outs[w as usize].total);
errors += outs[w as usize].errors;
total_hl += outs[w as usize].hl_hits.len() as u64;
total_def += outs[w as usize].deferred_jobs.len() as u64;
}
let mut seen: FastInoSet = FastInoSet::with_capacity(total_hl);
if total_hl > 0 {
for w in 0..outs.len() as u64 {
for k in 0..outs[w as usize].hl_hits.len() as u64 {
let h: FastHl = outs[w as usize].hl_hits[k as usize];
if !seen.take(h.dev, h.ino) {
total = add_sat(total, h.size);
}
}
}
}
let mut diags: Vec<ScanErrDiag> = Vec::new();
let mut deferred: Vec<FastJob> = Vec::with_capacity(total_def as usize);
let mut saved_excl: Vec<FastExcl> = Vec::new();
for ws in outs {
let FastScratch { diags: wd, deferred_jobs: wdef, fast_excl: wfx, .. } = ws;
if saved_excl.is_empty() && !wfx.is_empty() {
saved_excl = wfx;
}
for dg in wd {
diags.push(dg);
}
for dj in wdef {
deferred.push(dj);
}
}
if !deferred.is_empty() {
let rcfg: FastSumCfg = FastSumCfg { apparent: cfg.apparent, count_links: cfg.count_links, one_file_system: cfg.one_file_system, root_dev: cfg.root_dev, open_cap: 0, defer_hl: false, has_excl: cfg.has_excl };
let mut rsc: FastScratch = FastScratch::new();
rsc.fast_excl = saved_excl;
rsc.total = total;
rsc.errors = errors;
rsc.hl_seen = seen;
rsc.diags = diags;
let mut frames: Vec<FastFrame> = Vec::new();
for job in deferred {
let FastJob { path, anc, need_stat, dev, ino, .. } = job;
rsc.path_buf = path;
rsc.anc = anc;
rsc.subs.clear();
rsc.sub_names.clear();
let mut open_fds: u32 = 0;
let opened: Result<DirFd, i32> = match 'try_44: {
Ok(Ok(match rt::DirFd::open_path_bytes(&rsc.path_buf, false) { Ok(v) => v, Err(e) => break 'try_44 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match opened {
Err(code) => {
let dummy: FastSub = FastSub { name_off: 0, name_len: 0, need_stat, dev, ino, ticket: 0, entry_ord: 0, depth: 0, pre_dsize: 0 };
fast_handle_open_err(rcfg, -1, dummy, code, &mut rsc);
},
Ok(dir) => {
match fast_enter_dir(rcfg, &dir, need_stat, dev, ino, &mut rsc) {
Some((d, ii)) => {
fast_push_frame_for_dir(rcfg, dir, 0, d, ii, &mut frames, &mut open_fds, &mut rsc);
fast_drain_1t(rcfg, &mut frames, &mut open_fds, &mut rsc);
if rsc.overflow {
return None;
}
},
None => rt::DirFd::close_quiet(dir),
}
},
}
}
return Some((rsc.total, rsc.errors, rsc.diags));
}
Some((total, errors, diags))
}

#[derive(Debug)]
pub(crate) struct FlatDiag {
pub(crate) seq: u64,
pub(crate) ord: u32,
pub(crate) diag: ScanErrDiag,
}

pub(crate) fn fast_flat_worker(raw_fd: i32, cfg: FastSumCfg, state: &Mutex<FarmPullState>, sc_in: FastScratch) -> (FastScratch, Vec<FlatDiag>) {
let mut sc: FastScratch = sc_in;
let mut fdiags: Vec<FlatDiag> = Vec::new();
let dir: DirFd = rt::DirFd::from_raw(raw_fd);
let end_45__ = {
loop {
let req: FarmReq = match farm_pull_next(state, &dir) {
Some(r) => r,
None => break,
};
let FarmReq { seq, seg } = req;
let filled: u64 = seg.len() as u64;
sc.buf = seg;
if sc.sum_mode > 0 {
let _ = fast_process_sum_chunk(cfg, &dir, filled, &mut sc);
} else {
let _ = fast_process_chunk(cfg, &dir, filled, &mut sc);
}
if !sc.diags.is_empty() {
let tmp: Vec<ScanErrDiag> = std::mem::replace(&mut sc.diags, Vec::new());
let mut ord: u32 = 0;
for dg in tmp {
fdiags.push(FlatDiag { seq, ord, diag: dg });
ord += 1;
}
}
}
(sc, fdiags)
};
let _ = rt::DirFd::into_raw(dir);
end_45__
}

pub(crate) fn fast_fork_flat(wi: u64, producer_tid: u64, raw_fd: i32, cfg: FastSumCfg, state: &Mutex<FarmPullState>, sc0: FastScratch, outs: &mut Vec<(FastScratch, Vec<FlatDiag>)>) {
if wi == 0 {
outs.push(fast_flat_worker(raw_fd, cfg, state, sc0));
return;
}
let wp: Bytes = rt::clone_vec(&sc0.path_buf);
let wa: Vec<u64> = rt::clone_vec(&sc0.anc);
let wfx: Vec<FastExcl> = if cfg.has_excl {
clone_fast_excludes(&sc0.fast_excl)
} else {
Vec::new()
};
let wsm: u8 = sc0.sum_mode;
let wtk: u32 = sc0.cur_tk;
let wdp: u32 = sc0.cur_depth;
let wrep: ReportOpts = sc0.sink.rep_opts;
rt::tasks::scope(|scope_48__| {
let rest_t: rt::tasks::Task<'_, Result<Vec<(FastScratch, Vec<FlatDiag>)>, std::convert::Infallible>> = {
let wa = &wa;
let wfx = &wfx;
let wp = &wp;
scope_48__.fork(move || -> Result<_, std::convert::Infallible> { Ok(rt::tasks::run_workers::<(FastScratch, Vec<FlatDiag>)>(wi, |_k| if rt::perf::thread_id() == producer_tid {
let empty_d: Vec<FlatDiag> = Vec::new();
(FastScratch::new(), empty_d)
} else {
let mut wsc: FastScratch = FastScratch::new();
wsc.path_buf = rt::clone_vec(wp);
wsc.anc = rt::clone_vec(wa);
wsc.sum_mode = wsm;
wsc.cur_tk = wtk;
wsc.cur_depth = wdp;
if wsm > 0 {
wsc.sink = new_summary_sink(wrep, cfg.count_links, false);
}
if cfg.has_excl {
wsc.fast_excl = clone_fast_excludes(wfx);
}
fast_flat_worker(raw_fd, cfg, state, wsc)
})) })
};
outs.push(fast_flat_worker(raw_fd, cfg, state, sc0));
for value in rt::sure(rest_t.join()) {
outs.push(value);
}
});
}

pub(crate) fn fast_scan_flat_dir_mt(cfg: FastSumCfg, dir: &DirFd, workers: u64, cur: &mut DirCursor, first_filled: u64, sc: &mut FastScratch) {
let fw: u64 = if workers < 1 {
1
} else {
workers
};
let rbuf: Bytes = std::mem::take(&mut sc.buf);
sc.buf = Bytes::new();
let mut bounds: Vec<u64> = Vec::new();
if !farm_slices(&rbuf, first_filled, fw, &mut bounds) {
sc.buf = rbuf;
fast_diag_dir(sc, libc::EINVAL);
return;
}
let state: Mutex<FarmPullState> = rt::Mutex::new(FarmPullState { cur: *cur, rbuf, bounds, bidx: 0, issue_seq: 0, want: fw, req_cap: FARM_BYTES, done: false, err_code: 0 });
let mut sc_base: FastScratch = FastScratch::new();
sc_base.path_buf = rt::clone_vec(&sc.path_buf);
sc_base.anc = rt::clone_vec(&sc.anc);
sc_base.sum_mode = sc.sum_mode;
sc_base.cur_tk = sc.cur_tk;
sc_base.cur_depth = sc.cur_depth;
if sc.sum_mode > 0 {
sc_base.sink = new_summary_sink(sc.sink.rep_opts, cfg.count_links, false);
}
if cfg.has_excl {
sc_base.fast_excl = clone_fast_excludes(&sc.fast_excl);
}
let mut outs: Vec<(FastScratch, Vec<FlatDiag>)> = Vec::with_capacity(fw as usize);
fast_fork_flat(fw - 1, rt::perf::thread_id(), dir.raw_fd(), cfg, &state, sc_base, &mut outs);
let st: FarmPullState = rt::Mutex::<FarmPullState>::into_inner(state);
let FarmPullState { cur: end_cur, rbuf: end_buf, err_code, .. } = st;
*cur = end_cur;
sc.buf = end_buf;
let mut all_diags: Vec<FlatDiag> = Vec::new();
for pair in outs {
let (ws, wd) = pair;
let FastScratch { total, errors, overflow, subs, sub_names, hl_hits, sink: wsink, .. } = ws;
sc.total = add_sat(sc.total, total);
sc.errors += errors;
if overflow {
sc.overflow = true;
}
for fd in wd {
all_diags.push(fd);
}
if !subs.is_empty() {
let nbase: u64 = sc.sub_names.len() as u64;
if !sub_names.is_empty() {
rt::push_bytes(&mut sc.sub_names, &sub_names);
}
for k in 0..subs.len() as u64 {
let s: FastSub = subs[k as usize];
sc.subs.push(FastSub { name_off: nbase + s.name_off, name_len: s.name_len, need_stat: s.need_stat, dev: s.dev, ino: s.ino, ticket: s.ticket, entry_ord: s.entry_ord, depth: s.depth, pre_dsize: s.pre_dsize });
}
}
if sc.sum_mode == 1 {
sc.sink.cur_acc_d = add_sat(sc.sink.cur_acc_d, wsink.cur_acc_d);
sc.sink.cur_acc_a = add_sat(sc.sink.cur_acc_a, wsink.cur_acc_a);
for h in wsink.hl_hits {
sc.sink.hl_hits.push(h);
}
}
for k in 0..hl_hits.len() as u64 {
let h: FastHl = hl_hits[k as usize];
if !sc.hl_seen.take(h.dev, h.ino) {
sc.hl_hits.push(h);
}
}
}
if sc.sum_mode == 1 && (sc.subs.len() > 1 || (!sc.subs.is_empty() && !sc.sink.hl_hits.is_empty())) {
sc.overflow = true;
}
if all_diags.len() > 1 {
rt::sure(rt::vec_::sort_by(&mut all_diags, |a: &FlatDiag, b: &FlatDiag| -> Result<_, std::convert::Infallible> { Ok(a.seq.cmp(&b.seq).then(a.ord.cmp(&b.ord))) }));
}
for fd in all_diags {
sc.diags.push(fd.diag);
}
if err_code != 0 {
fast_diag_dir(sc, err_code);
}
}

pub(crate) fn fast_open_cap_for(workers: u64, nofile: u64) -> u32 {
let avail: u64 = if nofile > CLI_FD_RESERVE {
nofile - CLI_FD_RESERVE
} else {
2
};
let active_need: u64 = workers * 2 + 2;
if avail <= active_need {
return 0;
}
let per_w: u64 = (avail - active_need) / workers;
let ceil: u64 = if workers == 1 {
FAST_OPEN_CAP_1T as u64
} else {
FAST_OPEN_CAP_MT as u64
};
(if per_w > ceil {
ceil
} else {
per_w
}) as u32
}

pub fn can_fast_du_summarize(scan: &ScanOpts) -> bool {
cfg!(target_os = "linux") && !scan.show_progress && !scan.deref && !scan.exclude_caches && !scan.exclude_kernfs && !scan.force_dt_unknown && (scan.excludes.is_empty() || matches!(compile_fast_excludes(&scan.excludes), Some(_)))
}

#[derive(Debug)]
pub(crate) struct FastWalkOut {
pub(crate) clean_raw: Bytes,
pub(crate) cfg: FastSumCfg,
pub(crate) own_d: u64,
pub(crate) final_tk: u32,
pub(crate) single: bool,
pub(crate) outs: Vec<FastScratch>,
}

pub(crate) fn fast_run_chunk(cfg: FastSumCfg, dir: &DirFd, filled: u64, sc: &mut FastScratch) -> bool {
if sc.sum_mode > 0 {
fast_process_sum_chunk(cfg, dir, filled, sc)
} else {
fast_process_chunk(cfg, dir, filled, sc)
}
}

pub(crate) fn fast_run_walk_linux(raw_root: &[u8], fopts: FastSumOpts, excludes: &[heme_walk::Glob], sum_mode: u8, rep_opts: ReportOpts) -> Option<FastWalkOut> {
if !cfg!(target_os = "linux") || raw_root.is_empty() {
return None;
}
let fast_excl: Vec<FastExcl> = if excludes.is_empty() {
Vec::new()
} else {
match compile_fast_excludes(excludes) {
Some(r) => r,
None => return None,
}
};
let follow_root: bool = has_trailing_slash_bytes(raw_root);
let clean_raw: Bytes = clean_root_bytes(raw_root);
let root_dir: DirFd = match 'try_56: {
Ok(if follow_root {
match rt::DirFd::open_dir_bytes(raw_root) { Ok(v) => v, Err(e) => break 'try_56 Err(e) }
} else {
match rt::DirFd::open_dir_nofollow_bytes(&clean_raw) { Ok(v) => v, Err(e) => break 'try_56 Err(e) }
})
} { Ok(v) => v, Err(Errno { .. }) => return None, };
let mut sc: FastScratch = FastScratch::new();
let st_code: i32 = match 'try_57: {
match root_dir.statx_self(rt::os::STATX_BLOCKS | rt::os::STATX_INO, &mut sc.stx) { Ok(v) => v, Err(e) => break 'try_57 Err(e) };
Ok(0)
} { Ok(v) => v, Err(Errno { code }) => code, };
if st_code != 0 {
rt::DirFd::close_quiet(root_dir);
return None;
}
let root_dev: u64 = stx_dev(sc.stx);
let root_ino: u64 = sc.stx.ino;
let own_d: u64 = u64_blocks_to_disk_bytes(sc.stx.blocks);
sc.sum_mode = sum_mode;
sc.cur_own_d = own_d;
if sum_mode == 0 && !fopts.apparent {
sc.total = own_d;
}
if sum_mode > 0 {
sc.sink = new_summary_sink(rep_opts, fopts.count_links, false);
}
let nofile: u64 = rt::os::nofile_soft_limit();
let workers: u64 = if fopts.threads == 1 {
1
} else {
heme_walk::compute_fd_plan_for_reserved(fopts.threads, rt::os::cpu_count(), nofile, CLI_FD_RESERVE).workers
};
let has_excl: bool = !fast_excl.is_empty();
sc.fast_excl = fast_excl;
let cfg: FastSumCfg = FastSumCfg { apparent: fopts.apparent, count_links: fopts.count_links, one_file_system: fopts.one_file_system, root_dev, open_cap: fast_open_cap_for(workers, nofile), defer_hl: workers > 1, has_excl };
if follow_root {
rt::push_bytes(&mut sc.path_buf, raw_root);
} else {
rt::push_bytes(&mut sc.path_buf, &clean_raw);
}
let rlen: u64 = sc.path_buf.len() as u64;
let root_rel_off: u32 = (if rlen > 0 && sc.path_buf[(rlen - 1) as usize] == b'/' {
rlen
} else {
rlen + 1
}) as u32;
sc.root_rel_off = root_rel_off;
if workers == 1 {
let mut frames: Vec<FastFrame> = Vec::new();
let mut open_fds: u32 = 0;
fast_push_frame_for_dir(cfg, root_dir, 0, root_dev, root_ino, &mut frames, &mut open_fds, &mut sc);
fast_drain_1t(cfg, &mut frames, &mut open_fds, &mut sc);
if sc.overflow {
return None;
}
let ftk: u32 = sc.next_tk;
return Some(FastWalkOut { clean_raw, cfg, own_d, final_tk: ftk, single: true, outs: vec![sc] });
}
let mut peeled_done: bool = false;
let mut depth: u64 = 0;
{
let (mut cur_dir, mut cur_dev, mut cur_ino): (DirFd, u64, u64) = (root_dir, root_dev, root_ino);
loop {
if cur_ino != 0 {
sc.anc.push(cur_dev);
sc.anc.push(cur_ino);
}
sc.subs.clear();
sc.sub_names.clear();
if sum_mode > 0 {
fast_reset_sum_dir(&mut sc);
}
let mut cur: DirCursor = rt::DirCursor::new();
let mut req_cap: u64 = DENT_BUF_BYTES;
let more_r: Result<bool, i32> = match 'try_59: {
Ok(Ok(match cur.read_chunk(&cur_dir, &mut sc.buf, req_cap) { Ok(v) => v, Err(e) => break 'try_59 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match more_r {
Err(code) => fast_diag_dir(&mut sc, code),
Ok(false) => {},
Ok(true) => {
let filled: u64 = cur.chunk_bytes();
let tw: u64 = if filled >= FAST_FLAT_FALLBACK_BYTES && filled <= sc.buf.len() as u64 {
rt::tasks::width()
} else {
1
};
if tw > 1 && fast_chunk_is_flat(&sc.buf[..filled as usize]) {
if sum_mode == 2 {
sc.overflow = true;
} else {
fast_scan_flat_dir_mt(cfg, &cur_dir, if workers > tw {
tw
} else {
workers
}, &mut cur, filled, &mut sc);
}
} else if fast_run_chunk(cfg, &cur_dir, filled, &mut sc) {
if filled + 1024 >= req_cap && req_cap < FARM_BYTES {
req_cap *= 2;
}
loop {
let mr: Result<bool, i32> = match 'try_61: {
Ok(Ok(match cur.read_chunk(&cur_dir, &mut sc.buf, req_cap) { Ok(v) => v, Err(e) => break 'try_61 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match mr {
Err(code) => {
fast_diag_dir(&mut sc, code);
break;
},
Ok(false) => break,
Ok(true) => {
let fl: u64 = cur.chunk_bytes();
if !fast_run_chunk(cfg, &cur_dir, fl, &mut sc) {
break;
}
if fl + 1024 >= req_cap && req_cap < FARM_BYTES {
req_cap *= 2;
}
},
}
}
}
},
}
let nsub: u64 = sc.subs.len() as u64;
if sum_mode > 0 && !sc.overflow {
let base_tk: u32 = fast_alloc_tk_1t(&mut sc, nsub);
if !sc.overflow {
fast_finish_sum_dir(&mut sc, 0, nsub, base_tk);
}
}
if sc.overflow {
rt::DirFd::close_quiet(cur_dir);
return None;
}
if nsub == 0 {
rt::DirFd::close_quiet(cur_dir);
peeled_done = true;
break;
}
if nsub == 1 && depth < FAST_PEEL_MAX_DEPTH {
let sub: FastSub = sc.subs[0];
let ptk: u32 = sc.cur_tk;
push_path_sep_if_needed(&mut sc.path_buf);
let noff: u64 = sub.name_off;
rt::push_bytes(&mut sc.path_buf, &sc.sub_names[noff as usize..(noff + sub.name_len as u64) as usize]);
fast_set_cur_sub(&mut sc, sub, ptk);
let opened: Result<DirFd, i32> = match 'try_62: {
Ok(Ok(match cur_dir.open_dir_at_nofollow_in(&sc.sub_names, noff, sub.name_len as u64) { Ok(v) => v, Err(e) => break 'try_62 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let resolved: Result<DirFd, i32> = match opened {
Ok(d) => {
rt::DirFd::close_quiet(cur_dir);
Ok(d)
},
Err(code) => if code == libc::EMFILE {
rt::DirFd::close_quiet(cur_dir);
match 'try_63: {
Ok(Ok(match rt::DirFd::open_path_bytes(&sc.path_buf, false) { Ok(v) => v, Err(e) => break 'try_63 Err(e) }))
} { Ok(v) => v, Err(Errno { code: rc }) => Err(rc), }
} else {
let praw: i32 = rt::DirFd::into_raw(cur_dir);
fast_handle_open_err(cfg, praw, sub, code, &mut sc);
rt::DirFd::close_quiet(rt::DirFd::from_raw(praw));
peeled_done = true;
break;
},
};
match resolved {
Err(rc) => {
fast_handle_open_err(cfg, -1, sub, rc, &mut sc);
peeled_done = true;
break;
},
Ok(next_dir) => match fast_enter_dir(cfg, &next_dir, sub.need_stat, sub.dev, sub.ino, &mut sc) {
Some((nd, ni)) => {
depth += 1;
{
(cur_dir, cur_dev, cur_ino) = (next_dir, nd, ni);
continue;
};
},
None => {
rt::DirFd::close_quiet(next_dir);
peeled_done = true;
break;
},
},
}
}
rt::DirFd::close_quiet(cur_dir);
break;
}
}
if sc.overflow {
return None;
}
if peeled_done {
for i in 0..sc.hl_hits.len() as u64 {
sc.total = add_sat(sc.total, sc.hl_hits[i as usize].size);
}
let ftk: u32 = sc.next_tk;
return Some(FastWalkOut { clean_raw, cfg, own_d, final_tk: ftk, single: true, outs: vec![sc] });
}
let ch: Channel<FastJob> = rt::Channel::<FastJob>::unbounded();
let nseed: u64 = sc.subs.len() as u64;
let f_plen: u64 = sc.path_buf.len() as u64;
let f_alen: u64 = sc.anc.len() as u64;
let ptk: u32 = sc.cur_tk;
let mut i: u64 = nseed;
while i > 0 {
i -= 1;
let _ = ch.send(fast_make_job(&sc, f_plen, f_alen, sc.subs[i as usize], ptk));
}
let out_cnt: Atomic<u64> = rt::Atomic::<u64>::new(nseed);
let idle: Atomic<u32> = rt::Atomic::<u32>::new(0);
let fd_pressure: Atomic<u32> = rt::Atomic::<u32>::new(0);
let next_tk: Atomic<u32> = rt::Atomic::<u32>::new(sc.next_tk);
let mut outs: Vec<FastScratch> = Vec::with_capacity(workers as usize);
fast_fork_workers_inner(workers - 1, cfg, sum_mode, root_rel_off, rep_opts, &ch, &out_cnt, &idle, &fd_pressure, &next_tk, sc, &mut outs);
let _ = rt::Channel::<FastJob>::into_vec(ch);
let _ = rt::Atomic::<u64>::into_inner(out_cnt);
let _ = rt::Atomic::<u32>::into_inner(idle);
let _ = rt::Atomic::<u32>::into_inner(fd_pressure);
let final_tk: u32 = rt::Atomic::<u32>::into_inner(next_tk);
Some(FastWalkOut { clean_raw, cfg, own_d, final_tk, single: false, outs })
}

/// Attempts the fast Linux single-root `-s` summarize scan. Returns `None` on non-Linux, if the
/// root cannot be opened as a directory (so `scan_summary_bytes` produces the exact file/symlink/
/// error report), or if a multi-threaded root peel encounters a huge flat directory.
pub fn try_scan_du_summarize_linux(raw_root: &[u8], fopts: FastSumOpts, excludes: &[heme_walk::Glob]) -> Option<FastSumResult> {
let FastWalkOut { clean_raw, cfg, single, mut outs, .. } = match fast_run_walk_linux(raw_root, fopts, excludes, 0, ReportOpts::default()) {
Some(w) => w,
None => return None,
};
if single {
let sc: FastScratch = match outs.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => return None, };
return Some(FastSumResult { clean_raw, total: sc.total, errors: sc.errors, diags: sc.diags });
}
match fast_merge_and_replay_mt(cfg, outs) {
Some((total, errors, diags)) => Some(FastSumResult { clean_raw, total, errors, diags }),
None => None,
}
}

pub(crate) fn try_scan_summary_linux(raw_root: &[u8], scan: &ScanOpts, rep_opts: ReportOpts, du_only: bool) -> Option<SummaryReport> {
let start_ns: u64 = if du_only {
0
} else {
now_ns()
};
let fopts: FastSumOpts = FastSumOpts { threads: scan.threads, apparent: rep_opts.apparent, count_links: scan.count_links, one_file_system: scan.one_file_system };
let FastWalkOut { clean_raw, own_d, final_tk, outs, .. } = match fast_run_walk_linux(raw_root, fopts, &scan.excludes, if du_only {
1
} else {
2
}, rep_opts) {
Some(w) => w,
None => return None,
};
let mut sinks: Vec<SummarySink> = Vec::with_capacity(outs.len());
for ws in outs {
if ws.overflow || !ws.deferred_jobs.is_empty() {
return None;
}
let FastScratch { errors, diags, mut sink, .. } = ws;
sink.errors += errors;
for dg in diags {
sink.diags.push(dg);
}
sinks.push(sink);
}
let root_path: Str = bytes_to_str_lossy(&clean_raw, 0, clean_raw.len() as u64);
Some(finalize_summary_report(root_path, clean_raw, own_d, 0, rep_opts, start_ns, final_tk, sinks))
}
