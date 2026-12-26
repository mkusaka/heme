//! Fast Linux single-root streaming scanner for `bdu -s` (`OutputMode.Du && summarize`).
//! Stays separate from `scan/walk.blood` because `-s` only produces one scalar root total: it
//! skips `DirJob`, `SumDir`, entry ordinals, `dir_names`, `top_files`, LCA hardlink attribution,
//! `SlowProgress`, and (in `-j 1`) `Channel` and atomic counters; decodes directory chunks through
//! `std.os.DirCursor`, keeps bounded open parent `DirFd`s on an explicit iterative frame stack
//! (avoiding stack overflow and `EMFILE`), skips parent pre-stat on `DT_DIR` entries when
//! `one_file_system` is false in favor of `statx(AT_EMPTY_PATH | AT_STATX_DONT_SYNC)` on the
//! opened descriptor (with `fstatat` fallback on open failure for `-x`, cycle, and unreadable-dir
//! own size parity), and uses shallowest-first work donation when `workers > 1`. Reuses shared
//! `DerefSeen`, `should_dedupe_hardlink`, `is_other_fs`, `mode_to_kind`, `dtype_to_kind`, block
//! conversion, `lstat_via_parent_bytes`, and `add_sat` helpers (`fast_anc_has` stays local because
//! `walk.DirJob.ancestor_has` takes a `DirJob`).
use crate::*;

pub const FAST_OPEN_CAP_1T: u32 = 256;

pub const FAST_OPEN_CAP_MT: u32 = 64;

pub const FAST_FLAT_FALLBACK_BYTES: usize = 32000;

pub const FAST_PEEL_MAX_DEPTH: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FastSub {
    pub name_off: usize,
    pub name_len: u16,
    pub need_stat: bool,
    pub dev: usize,
    pub ino: usize,
    pub ticket: u32,
    pub entry_ord: u32,
    pub depth: u32,
    pub pre_dsize: usize,
}

#[derive(Debug)]
pub struct FastFrame {
    pub sub_base: u32,
    pub sub_idx: u32,
    pub sub_end: u32,
    pub name_base: usize,
    pub path_len: u32,
    pub parent_path_len: u32,
    pub anc_len: u32,
    pub has_anc: bool,
    pub dir: Option<os::DirFd>,
    pub ticket: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FastHl {
    pub dev: usize,
    pub ino: usize,
    pub size: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FastSumOpts {
    pub threads: usize,
    pub apparent: bool,
    pub count_links: bool,
    pub one_file_system: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FastSumCfg {
    pub apparent: bool,
    pub count_links: bool,
    pub one_file_system: bool,
    pub root_dev: usize,
    pub open_cap: u32,
    pub defer_hl: bool,
    pub has_excl: bool,
}

#[derive(Debug)]
pub struct FastJob {
    pub path: Vec<u8>,
    pub anc: Vec<usize>,
    pub need_stat: bool,
    pub dev: usize,
    pub ino: usize,
    pub ticket: u32,
    pub parent_ticket: u32,
    pub entry_ord: u32,
    pub depth: u32,
    pub pre_dsize: usize,
    pub leaf_len: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FastInoSlot {
    pub ino: usize,
    pub dev: usize,
}

/// Single-array open-addressed `(dev, ino)` set for non-zero inodes (`ino == 0` marks empty).
#[derive(Debug)]
pub struct FastInoSet {
    pub slots: Vec<FastInoSlot>,
    pub len: usize,
}

impl FastInoSet {
    pub fn new() -> FastInoSet {
        FastInoSet {
            slots: Vec::new(),
            len: 0,
        }
    }
}

impl FastInoSet {
    pub fn with_capacity(n: usize) -> FastInoSet {
        if n == 0 {
            return FastInoSet::new();
        }
        let mut cap: usize = 64;
        while cap * 7 <= n * 10 {
            cap *= 2;
        }
        FastInoSet {
            slots: vec![FastInoSlot { ino: 0, dev: 0 }; cap],
            len: 0,
        }
    }
}

impl FastInoSet {
    #[cold]
    pub fn grow(&mut self) {
        let new_cap: usize = if self.slots.is_empty() {
            64
        } else {
            self.slots.len() * 2
        };
        let mut ns = vec![FastInoSlot { ino: 0, dev: 0 }; new_cap];
        if !self.slots.is_empty() {
            let mask = new_cap - 1;
            for k in 0..self.slots.len() {
                let sl = self.slots[k];
                if sl.ino == 0 {
                    continue;
                }
                let mut p = mix_dev_ino(sl.dev, sl.ino) & mask;
                while ns[p].ino != 0 {
                    p = (p + 1) & mask;
                }
                ns[p] = sl;
            }
        }
        self.slots = ns;
    }
}

impl FastInoSet {
    #[inline]
    pub fn take(&mut self, dev: usize, ino: usize) -> bool {
        if ino == 0 {
            return false;
        }
        if self.slots.is_empty() || (self.len + 1) * 10 >= self.slots.len() * 7 {
            self.grow();
        }
        let mask = self.slots.len() - 1;
        let mut p = mix_dev_ino(dev, ino) & mask;
        loop {
            let sl = self.slots[p];
            if sl.ino == 0 {
                self.slots[p] = FastInoSlot { ino, dev };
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
pub struct FastScratch {
    pub buf: Vec<u8>,
    pub stx: os::StatxBuf,
    pub st: sys::CStat,
    pub path_buf: Vec<u8>,
    pub sub_names: Vec<u8>,
    pub subs: Vec<FastSub>,
    pub anc: Vec<usize>,
    pub hl_seen: FastInoSet,
    pub hl_hits: Vec<FastHl>,
    pub deferred_jobs: Vec<FastJob>,
    pub diags: Vec<ScanErrDiag>,
    pub total: usize,
    pub errors: usize,
    pub overflow: bool,
    pub fast_excl: Vec<FastExcl>,
    pub sum_mode: u8,
    pub cur_tk: u32,
    pub cur_ptk: u32,
    pub cur_depth: u32,
    pub cur_ord: u32,
    pub cur_leaf_ord: u32,
    pub cur_leaf_len: u16,
    pub root_rel_off: u32,
    pub next_tk: u32,
    pub cur_own_d: usize,
    pub sink: SummarySink,
}

#[derive(Debug)]
pub struct FastSumResult {
    pub clean_raw: Vec<u8>,
    pub total: usize,
    pub errors: usize,
    pub diags: Vec<ScanErrDiag>,
}

impl FastScratch {
    pub fn new() -> FastScratch {
        FastScratch {
            buf: Vec::new(),
            stx: os::zero_statx(),
            st: sys::zero_stat(),
            path_buf: Vec::with_capacity(256),
            sub_names: Vec::new(),
            subs: Vec::new(),
            anc: Vec::new(),
            hl_seen: FastInoSet::new(),
            hl_hits: Vec::new(),
            deferred_jobs: Vec::new(),
            diags: Vec::new(),
            total: 0,
            errors: 0,
            overflow: false,
            fast_excl: Vec::new(),
            sum_mode: 0,
            cur_tk: 0,
            cur_ptk: 0,
            cur_depth: 0,
            cur_ord: 0,
            cur_leaf_ord: 0,
            cur_leaf_len: 0,
            root_rel_off: 0,
            next_tk: 1,
            cur_own_d: 0,
            sink: new_summary_sink(ReportOpts::default(), false, false),
        }
    }
}

#[inline]
pub fn fast_anc_has(anc: &[usize], dev: usize, ino: usize) -> bool {
    let mut i: usize = 0;
    let n = anc.len();
    while i + 1 < n {
        if anc[i] == dev && anc[i + 1] == ino {
            return true;
        }
        i += 2;
    }
    false
}

/// Takes the open directory of a frame.
pub fn fast_take_frame_dir(frame: &mut FastFrame, open_fds: &mut u32) -> Option<os::DirFd> {
    let dir = frame.dir.take();
    if dir.is_some() {
        *open_fds = open_fds.saturating_sub(1);
    }
    dir
}

pub fn fast_close_all_frames(frames: &mut [FastFrame], open_fds: &mut u32) {
    for frame in frames {
        fast_take_frame_dir(frame, open_fds);
    }
}

/// Closes the shallowest open directory, but not that of `skip_idx`.
pub fn fast_evict_oldest_fd(frames: &mut [FastFrame], skip_idx: usize, open_fds: &mut u32) -> bool {
    let mut others = frames
        .iter_mut()
        .enumerate()
        .filter(|(i, _)| *i != skip_idx);
    others.any(|(_, frame)| fast_take_frame_dir(frame, open_fds).is_some())
}

#[cold]
pub fn fast_diag_dir(sc: &mut FastScratch, code: i32) {
    sc.errors += 1;
    if code != 0 {
        sc.diags.push(ScanErrDiag {
            path: bytes_to_str_lossy(&sc.path_buf, 0, sc.path_buf.len()),
            code,
        });
    }
}

#[cold]
pub fn fast_diag_child(sc: &mut FastScratch, leaf: &[u8], code: i32) {
    sc.errors += 1;
    if code != 0 {
        let saved = sc.path_buf.len();
        if !leaf.is_empty() {
            push_path_sep_if_needed(&mut sc.path_buf);
            sc.path_buf.extend_from_slice(leaf);
        }
        sc.diags.push(ScanErrDiag {
            path: bytes_to_str_lossy(&sc.path_buf, 0, sc.path_buf.len()),
            code,
        });
        sc.path_buf.truncate(saved);
    }
}

pub fn fast_push_sum_dir_rec(
    sc: &mut FastScratch,
    only_child: u32,
    dsize: usize,
    asize: usize,
    items: usize,
) {
    let plen = sc.path_buf.len();
    let ll = sc.cur_leaf_len as usize;
    let (no, nl) = if sc.cur_tk == 0 || ll == 0 || ll > plen {
        (NameOff { raw: 0 }, 0)
    } else {
        sc.sink.dir_names.push_bytes(&sc.path_buf[plen - ll..plen])
    };
    sc.sink.dirs.push(SumWorkerDir {
        ticket: sc.cur_tk,
        parent_ticket: sc.cur_ptk,
        entry_ord: sc.cur_leaf_ord,
        depth: sc.cur_depth,
        only_child_ticket: only_child,
        dsize,
        asize,
        items,
        name_off: no,
        name_len: nl,
    });
}

#[cold]
pub fn fast_handle_open_err(
    cfg: FastSumCfg,
    parent: Option<&os::DirFd>,
    sub: FastSub,
    code: i32,
    sc: &mut FastScratch,
) {
    let sm = sc.sum_mode;
    if !sub.need_stat {
        if sm > 0 {
            fast_push_sum_dir_rec(sc, 0, sub.pre_dsize, 0, 0);
        }
        fast_diag_dir(sc, code);
        return;
    }
    let st_ok: Option<sys::CStat> = match parent {
        Some(parent) => {
            let (off, len) = (sub.name_off, sub.name_len as usize);
            let got =
                parent.fstatat_in(&sc.sub_names, off, len, &mut sc.st, os::AT_SYMLINK_NOFOLLOW);
            got.is_ok().then_some(sc.st)
        }
        None => lstat_via_parent_bytes(&sc.path_buf).ok(),
    };
    match st_ok {
        Some(st) => {
            let d = sys::stat_dev(&st);
            let ino = sys::stat_ino(&st);
            let other_fs = is_other_fs(cfg.one_file_system, d, cfg.root_dev);
            if matches!(mode_to_kind(sys::stat_mode(&st)), EntryKind::Dir) {
                let is_cyc = ino != 0 && fast_anc_has(&sc.anc[..], d, ino);
                if other_fs || is_cyc {
                    if sm == 2 {
                        sc.overflow = true;
                    }
                    return;
                }
                let od = stat_disk_bytes(&st);
                if sm > 0 {
                    fast_push_sum_dir_rec(sc, 0, od, 0, 0);
                } else if !cfg.apparent {
                    sc.total = add_sat(sc.total, od);
                }
                fast_diag_dir(sc, code);
            } else if code == os::ENOTDIR || code == os::ELOOP {
                if sm > 0 {
                    sc.overflow = true;
                    return;
                }
                if other_fs {
                    return;
                }
                let sz: usize = if cfg.apparent {
                    stat_apparent_bytes(&st)
                } else {
                    stat_disk_bytes(&st)
                };
                fast_account_nondir(cfg, d, ino, clamp_nlink_u32(sys::stat_nlink(&st)), sz, sc);
            } else {
                if sm > 0 {
                    fast_push_sum_dir_rec(sc, 0, 0, 0, 0);
                }
                fast_diag_dir(sc, code);
            }
        }
        None => {
            if sm > 0 {
                fast_push_sum_dir_rec(sc, 0, 0, 0, 0);
            }
            fast_diag_dir(sc, code);
        }
    }
}

#[inline]
pub fn fast_record_hardlink(
    cfg: FastSumCfg,
    dev: usize,
    ino: usize,
    sz: usize,
    sc: &mut FastScratch,
) {
    if !sc.hl_seen.take(dev, ino) {
        if cfg.defer_hl {
            sc.hl_hits.push(FastHl { dev, ino, size: sz });
        } else {
            sc.total = add_sat(sc.total, sz);
        }
    }
}

#[inline]
pub fn fast_account_nondir(
    cfg: FastSumCfg,
    dev: usize,
    ino: usize,
    nlink: u32,
    sz: usize,
    sc: &mut FastScratch,
) {
    if should_dedupe_hardlink(cfg.count_links, false, nlink, ino) {
        fast_record_hardlink(cfg, dev, ino, sz, sc);
    } else {
        sc.total = add_sat(sc.total, sz);
    }
}

#[inline]
pub fn fast_push_sub(sc: &mut FastScratch, leaf: &[u8], need_stat: bool, dev: usize, ino: usize) {
    let off = sc.sub_names.len();
    sc.sub_names.extend_from_slice(leaf);
    sc.sub_names.push(0);
    sc.subs.push(FastSub {
        name_off: off,
        name_len: leaf.len() as u16,
        need_stat,
        dev,
        ino,
        ticket: 0,
        entry_ord: 0,
        depth: 0,
        pre_dsize: 0,
    });
}

/// Decodes one filled dirent chunk in `sc.buf[0..filled]` via `std.os.DirCursor`, statting
/// non-directories (and `DT_DIR` entries when `one_file_system` is true) and deferring other
/// `DT_DIR` entries until opened. Returns `false` if a record is malformed (`EINVAL`).
pub fn fast_process_chunk(
    cfg: FastSumCfg,
    dir: &os::DirFd,
    filled: usize,
    sc: &mut FastScratch,
) -> bool {
    // The chunk and the rules leave the scratch while the rest of it changes.
    let buf = std::mem::take(&mut sc.buf);
    let fx = std::mem::take(&mut sc.fast_excl);
    let ok = fast_process_chunk_of(cfg, dir, &buf, filled, &fx, sc);
    sc.buf = buf;
    sc.fast_excl = fx;
    ok
}

fn fast_process_chunk_of(
    cfg: FastSumCfg,
    dir: &os::DirFd,
    buf: &[u8],
    filled: usize,
    fx: &[FastExcl],
    sc: &mut FastScratch,
) -> bool {
    let Some(v) = buf.get(..filled) else {
        fast_diag_dir(sc, os::EINVAL);
        return false;
    };
    let one_fs = cfg.one_file_system;
    let apparent = cfg.apparent;
    let count_links = cfg.count_links;
    let has_excl = cfg.has_excl;
    let bdir = dir.borrow_dir();
    let mut acc: usize = 0;
    let mut at: usize = 0;
    while at < filled {
        let de = match decode_linux_dirent(v, at) {
            Some(d) => d,
            None => {
                sc.total = add_sat(sc.total, acc);
                fast_diag_dir(sc, os::EINVAL);
                return false;
            }
        };
        at = de.next_at;
        let noff = de.name_off;
        let nlen = de.name_len;
        if is_dot_name(v, noff, nlen) {
            continue;
        }
        let nend = noff + nlen;
        let dt = de.dtype;
        if has_excl
            && dt != 0
            && fast_excl_matches(
                fx,
                &v[noff..(noff + clamp_leaf_len(v, noff, nlen))],
                dt == 4,
            )
        {
            continue;
        }
        if !one_fs && dt == 4 {
            fast_push_sub(sc, &v[noff..nend], true, 0, 0);
            continue;
        }
        let code = match bdir.statx_in(buf, noff, nlen, STATX_FLAGS, os::STATX_LITE, &mut sc.stx) {
            Ok(()) => 0,
            Err(os::Errno { code }) => code,
        };
        if code != 0 {
            fast_diag_child(sc, &v[noff..nend], code);
            continue;
        }
        let is_dir = (sc.stx.mode & 0xF000) == 0x4000;
        if has_excl
            && dt == 0
            && fast_excl_matches(fx, &v[noff..(noff + clamp_leaf_len(v, noff, nlen))], is_dir)
        {
            continue;
        }
        if one_fs && stx_dev(sc.stx) != cfg.root_dev {
            continue;
        }
        if is_dir {
            let d = stx_dev(sc.stx);
            let ino = sc.stx.ino;
            if ino != 0 && fast_anc_has(&sc.anc[..], d, ino) {
                continue;
            }
            if !apparent {
                acc = add_sat(acc, u64_blocks_to_disk_bytes(sc.stx.blocks));
            }
            fast_push_sub(sc, &v[noff..nend], false, d, ino);
            continue;
        }
        let sz: usize = if apparent {
            sc.stx.size
        } else {
            u64_blocks_to_disk_bytes(sc.stx.blocks)
        };
        if should_dedupe_hardlink(count_links, false, sc.stx.nlink, sc.stx.ino) {
            fast_record_hardlink(cfg, stx_dev(sc.stx), sc.stx.ino, sz, sc);
        } else {
            acc = add_sat(acc, sz);
        }
    }
    sc.total = add_sat(sc.total, acc);
    true
}

#[inline]
pub fn fast_top_cutoff(s: &SummarySink, lim: usize, app: bool) -> (usize, usize) {
    if lim == 0 || s.top_files.len() < lim {
        return (0, usize::MAX);
    }
    let tf = s.top_files[lim - 1];
    let fo = tf.name_off.raw as usize;
    (
        sum_file_sz(tf, app),
        prefix8_be(&s.file_names.bytes[fo..fo + tf.name_len as usize]),
    )
}

pub fn fast_process_sum_chunk(
    cfg: FastSumCfg,
    dir: &os::DirFd,
    filled: usize,
    sc: &mut FastScratch,
) -> bool {
    // The chunk and the rules leave the scratch while the rest of it changes.
    let buf = std::mem::take(&mut sc.buf);
    let fx = std::mem::take(&mut sc.fast_excl);
    let ok = fast_process_sum_chunk_of(cfg, dir, &buf, filled, &fx, sc);
    sc.buf = buf;
    sc.fast_excl = fx;
    ok
}

fn fast_process_sum_chunk_of(
    cfg: FastSumCfg,
    dir: &os::DirFd,
    buf: &[u8],
    filled: usize,
    fx: &[FastExcl],
    sc: &mut FastScratch,
) -> bool {
    let Some(v) = buf.get(..filled) else {
        fast_diag_dir(sc, os::EINVAL);
        return false;
    };
    let one_fs = cfg.one_file_system;
    let apparent = cfg.apparent;
    let count_links = cfg.count_links;
    let has_excl = cfg.has_excl;
    let is_full = sc.sum_mode == 2;
    let ptk = sc.cur_tk;
    let cdepth = sc.cur_depth + 1;
    let mut ord = sc.cur_ord;
    let rep_opts = sc.sink.rep_opts;
    let top_lim: usize = if is_full { sc.sink.top_limit } else { 0 };
    let by_ext = is_full && rep_opts.by_ext;
    let cd_ok = is_full && depth_ok(cdepth as usize, rep_opts.max_depth);
    let mut top_len = sc.sink.top_files.len();
    let (mut cut_sz, mut cut_pfx) = fast_top_cutoff(&sc.sink, top_lim, apparent);
    let roff = sc.root_rel_off as usize;
    let plen = sc.path_buf.len();
    let bdir = dir.borrow_dir();
    let mut acc_d = sc.sink.cur_acc_d;
    let mut acc_a = sc.sink.cur_acc_a;
    let mut acc_items = sc.sink.cur_acc_items;
    let mut ndirs = sc.sink.cur_direct_non_dirs;
    let mut ok = true;
    let mut at: usize = 0;
    while at < filled {
        let de = match decode_linux_dirent(v, at) {
            Some(d) => d,
            None => {
                fast_diag_dir(sc, os::EINVAL);
                ok = false;
                break;
            }
        };
        at = de.next_at;
        let noff = de.name_off;
        let nlen = de.name_len;
        if is_dot_name(v, noff, nlen) {
            continue;
        }
        let cur_ord = ord;
        ord += 1;
        let dt = de.dtype;
        let tlen = clamp_leaf_len(v, noff, nlen);
        let leaf = &v[noff..(noff + tlen)];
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
            fast_push_sub(sc, &v[noff..(noff + nlen)], true, 0, 0);
            let si = sc.subs.len() - 1;
            sc.subs[si].entry_ord = cur_ord;
            sc.subs[si].depth = cdepth;
            continue;
        }
        let code = match bdir.statx_in(buf, noff, nlen, STATX_FLAGS, os::STATX_LITE, &mut sc.stx) {
            Ok(()) => 0,
            Err(os::Errno { code }) => code,
        };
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
        let ft = sc.stx.mode & 0xF000;
        let is_dir = ft == 0x4000;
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
            let d = stx_dev(sc.stx);
            let ino = sc.stx.ino;
            if ino != 0 && fast_anc_has(&sc.anc[..], d, ino) {
                if is_full {
                    sc.sink.excluded += 1;
                }
                continue;
            }
            if is_full {
                acc_items += 1;
                sc.sink.dirs_count += 1;
            }
            fast_push_sub(sc, &v[noff..(noff + nlen)], false, d, ino);
            let si = sc.subs.len() - 1;
            sc.subs[si].entry_ord = cur_ord;
            sc.subs[si].depth = cdepth;
            sc.subs[si].pre_dsize = u64_blocks_to_disk_bytes(sc.stx.blocks);
            continue;
        }
        let kind = if ft == 0x8000 {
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
        let dsz: usize = if is_full || !apparent {
            u64_blocks_to_disk_bytes(sc.stx.blocks)
        } else {
            0
        };
        let asz: usize = if is_full || apparent { sc.stx.size } else { 0 };
        if should_dedupe_hardlink(count_links, false, sc.stx.nlink, sc.stx.ino) {
            let (hoff, hlen) = if top_lim > 0 || by_ext {
                sc.sink.hl_names.push_bytes(leaf)
            } else {
                (NameOff { raw: 0 }, 0)
            };
            sc.sink.hl_hits.push(SumHlHit {
                parent_ticket: ptk,
                entry_ord: cur_ord,
                depth: cdepth,
                kind,
                dev: stx_dev(sc.stx),
                ino: sc.stx.ino,
                dsize: dsz,
                asize: asz,
                name_off: hoff,
                name_len: hlen,
            });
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
            let sz: usize = if apparent { asz } else { dsz };
            if cd_ok && size_ok(sz, rep_opts) {
                sc.sink.file_rows += 1;
                if top_lim > 0
                    && (top_len < top_lim
                        || sz > cut_sz
                        || (sz == cut_sz && prefix8_be(leaf) <= cut_pfx))
                {
                    let prel = if roff <= plen {
                        &sc.path_buf[roff..plen]
                    } else {
                        &sc.path_buf[0..0]
                    };
                    consider_worker_top_file(
                        &mut sc.sink.top_files,
                        &mut sc.sink.file_names,
                        &mut sc.sink.top_rels,
                        top_lim,
                        apparent,
                        ptk,
                        cur_ord,
                        cdepth,
                        kind,
                        dsz,
                        asz,
                        prel,
                        leaf,
                    );
                    top_len = sc.sink.top_files.len();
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

pub fn fast_reset_sum_dir(sc: &mut FastScratch) {
    sc.cur_ord = 0;
    sc.sink.cur_acc_d = sc.cur_own_d;
    sc.sink.cur_acc_a = 0;
    sc.sink.cur_acc_items = 0;
    sc.sink.cur_direct_non_dirs = 0;
}

pub fn fast_finish_sum_dir(sc: &mut FastScratch, sub_base: usize, sub_end: usize, base_tk: u32) {
    let nsub = sub_end - sub_base;
    for k in 0..nsub {
        sc.subs[sub_base + k].ticket = base_tk + k as u32;
    }
    let ad = sc.sink.cur_acc_d;
    let aa = sc.sink.cur_acc_a;
    let ai = sc.sink.cur_acc_items;
    fast_push_sum_dir_rec(
        sc,
        if nsub == 1 && sc.sink.cur_direct_non_dirs == 0 {
            base_tk
        } else {
            0
        },
        ad,
        aa,
        ai,
    );
}

/// Reads all dirent chunks of `dir`. When `bail_on_flat` is true (MT root peel), returns `false`
/// immediately if the first chunk is nearly full and contains fewer than 2 subdirectories so the
/// caller can fall back to the 4-worker flat-directory stat farm in `scan/walk.blood`.
/// Returns `true` when a valid first dirent chunk holds fewer than 2 non-dot `DT_DIR` / `DT_UNKNOWN`
/// entries, letting MT root peel bail to the stat farm without statting the chunk twice.
pub fn fast_chunk_is_flat(v: &[u8]) -> bool {
    let filled = v.len();
    let mut at: usize = 0;
    let mut dirs: usize = 0;
    while at < filled {
        let de = match decode_linux_dirent(v, at) {
            Some(d) => d,
            None => {
                return false;
            }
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

pub fn fast_read_dir_all(
    cfg: FastSumCfg,
    dir: &os::DirFd,
    sub_base: usize,
    bail_on_flat: bool,
    sc: &mut FastScratch,
) -> bool {
    let mut cur = os::DirCursor::new();
    let mut first = true;
    let mut req_cap = DENT_BUF_BYTES;
    loop {
        let more = cur.read_chunk(dir, &mut sc.buf, req_cap).map_err(|e| e.0);
        match more {
            Err(code) => {
                fast_diag_dir(sc, code);
                return true;
            }
            Ok(false) => {
                return true;
            }
            Ok(true) => {
                let filled = cur.chunk_bytes();
                if first
                    && bail_on_flat
                    && !cfg.has_excl
                    && filled >= FAST_FLAT_FALLBACK_BYTES
                    && filled <= sc.buf.len()
                    && fast_chunk_is_flat(&sc.buf[0..filled])
                {
                    return false;
                }
                let ok = if sc.sum_mode > 0 {
                    fast_process_sum_chunk(cfg, dir, filled, sc)
                } else {
                    fast_process_chunk(cfg, dir, filled, sc)
                };
                if !ok {
                    return true;
                }
                if first
                    && bail_on_flat
                    && !cfg.has_excl
                    && filled >= FAST_FLAT_FALLBACK_BYTES
                    && (sc.subs.len() - sub_base) < 2
                {
                    return false;
                }
                if filled + 1024 >= req_cap && req_cap < FARM_BYTES {
                    req_cap *= 2;
                }
                first = false;
            }
        }
    }
}

/// Validates and opens an initial directory `(dir, need_stat, dev, ino)`. Returns `Some((dev, ino))`
/// to descend into `dir`, or `None` if skipped (`-x` / cycle / `statx_self` error); caller always
/// retains responsibility for closing `dir`.
pub fn fast_enter_dir(
    cfg: FastSumCfg,
    dir: &os::DirFd,
    need_stat: bool,
    known_dev: usize,
    known_ino: usize,
    sc: &mut FastScratch,
) -> Option<(usize, usize)> {
    let sm = sc.sum_mode;
    if !need_stat {
        if known_ino != 0 && fast_anc_has(&sc.anc[..], known_dev, known_ino) {
            if sm == 2 {
                sc.overflow = true;
            }
            return None;
        }
        return Some((known_dev, known_ino));
    }
    let code = match dir.statx_self(os::STATX_BLOCKS | os::STATX_INO, &mut sc.stx) {
        Ok(()) => 0,
        Err(os::Errno { code }) => code,
    };
    if code != 0 {
        if sm > 0 {
            sc.overflow = true;
            return None;
        }
        fast_diag_dir(sc, code);
        return None;
    }
    let d = stx_dev(sc.stx);
    let ino = sc.stx.ino;
    if is_other_fs(cfg.one_file_system, d, cfg.root_dev)
        || (ino != 0 && fast_anc_has(&sc.anc[..], d, ino))
    {
        if sm == 2 {
            sc.overflow = true;
        }
        return None;
    }
    let od = u64_blocks_to_disk_bytes(sc.stx.blocks);
    if sm > 0 {
        sc.cur_own_d = od;
    } else if !cfg.apparent {
        sc.total = add_sat(sc.total, od);
    }
    Some((d, ino))
}

pub fn fast_make_job(
    sc: &FastScratch,
    f_path_len: usize,
    f_anc_len: usize,
    sub: FastSub,
    parent_ticket: u32,
) -> FastJob {
    let nlen = sub.name_len as usize;
    let noff = sub.name_off;
    let mut p = Vec::with_capacity(f_path_len + nlen + 1);
    if f_path_len > 0 {
        p.extend_from_slice(&sc.path_buf[0..f_path_len]);
    }
    push_path_sep_if_needed(&mut p);
    p.extend_from_slice(&sc.sub_names[noff..noff + nlen]);
    let mut anc = Vec::with_capacity(f_anc_len);
    for k in 0..f_anc_len {
        anc.push(sc.anc[k]);
    }
    FastJob {
        path: p,
        anc,
        need_stat: sub.need_stat,
        dev: sub.dev,
        ino: sub.ino,
        ticket: sub.ticket,
        parent_ticket,
        entry_ord: sub.entry_ord,
        depth: sub.depth,
        pre_dsize: sub.pre_dsize,
        leaf_len: sub.name_len,
    }
}

/// Donates the back half of the shallowest frame with pending siblings to idle sibling workers.
pub fn fast_donate_shallow(
    frames: &mut [FastFrame],
    sc: &FastScratch,
    ch: &sync::Channel<FastJob>,
    out_cnt: &AtomicUsize,
) {
    let nf = frames.len();
    if nf == 0 {
        return;
    }
    let top = nf - 1;
    for fi in 0..nf {
        let idx = frames[fi].sub_idx;
        let end = frames[fi].sub_end;
        if end <= idx {
            continue;
        }
        let rem = (end - idx) as usize;
        let min_rem: usize = if fi == top { 2 } else { 1 };
        if rem < min_rem {
            continue;
        }
        let give = rem.div_ceil(2);
        if fi == top && give >= rem {
            continue;
        }
        let _ = out_cnt.fetch_add(give, AtomicOrdering::AcqRel);
        let f_plen = frames[fi].path_len as usize;
        let f_alen = frames[fi].anc_len as usize;
        let mut new_end = end;
        let mut sent: usize = 0;
        for _g in 0..give {
            let slot = new_end - 1;
            let job = fast_make_job(
                sc,
                f_plen,
                f_alen,
                sc.subs[slot as usize],
                frames[fi].ticket,
            );
            if !ch.send(job) {
                break;
            }
            new_end = slot;
            sent += 1;
        }
        if sent < give {
            let _ = out_cnt.fetch_sub(give - sent, AtomicOrdering::AcqRel);
        }
        frames[fi].sub_end = new_end;
        return;
    }
}

pub fn fast_open_via_parent(
    parent: &os::DirFd,
    sub: FastSub,
    sc: &FastScratch,
) -> Result<os::DirFd, i32> {
    let (off, len) = (sub.name_off, sub.name_len as usize);
    let opened = parent.open_dir_at_nofollow_in(&sc.sub_names, off, len);
    opened.map_err(|e| e.code)
}

/// Opens the directory `path` without following a link at its end.
fn fast_open_path(path: &[u8]) -> Result<os::DirFd, i32> {
    os::DirFd::open_dir_nofollow_bytes(path).map_err(|e| e.code)
}

/// Opens the directory `sub` through its parent, or by its path when that is closed. Closes other
/// directories of the walk while the process has no descriptor left.
pub fn fast_open_child(
    frames: &mut [FastFrame],
    fi: usize,
    parent: Option<&os::DirFd>,
    sub: FastSub,
    open_fds: &mut u32,
    sc: &FastScratch,
) -> Result<os::DirFd, i32> {
    if let Some(parent) = parent {
        loop {
            match fast_open_via_parent(parent, sub, sc) {
                Err(os::EMFILE) if fast_evict_oldest_fd(frames, fi, open_fds) => {}
                done => return done,
            }
        }
    }
    while fast_evict_oldest_fd(frames, fi, open_fds) {
        match fast_open_path(&sc.path_buf) {
            Err(os::EMFILE) => {}
            done => return done,
        }
    }
    fast_open_path(&sc.path_buf)
}

pub fn fast_frame_fits_u32(
    sub_base: usize,
    sub_end: usize,
    path_len: usize,
    anc_len: usize,
) -> bool {
    sub_base <= u32::MAX as usize
        && sub_end <= u32::MAX as usize
        && path_len <= u32::MAX as usize
        && anc_len <= u32::MAX as usize
}

pub fn fast_alloc_tk_1t(sc: &mut FastScratch, nsub: usize) -> u32 {
    if nsub == 0 {
        return 0;
    }
    if nsub > u32::MAX as usize || sc.next_tk as usize + nsub > u32::MAX as usize {
        sc.overflow = true;
        return 0;
    }
    let base = sc.next_tk;
    sc.next_tk += nsub as u32;
    base
}

pub fn fast_push_frame_inner(
    cfg: FastSumCfg,
    dir: os::DirFd,
    parent_path_len: u32,
    dev: usize,
    ino: usize,
    frames: &mut Vec<FastFrame>,
    open_fds: &mut u32,
    sc: &mut FastScratch,
    alloc_tk: &impl Fn(usize, &mut FastScratch) -> u32,
) {
    let has_anc = ino != 0;
    if has_anc {
        sc.anc.push(dev);
        sc.anc.push(ino);
    }
    let sub_base = sc.subs.len();
    let name_base = sc.sub_names.len();
    if sc.sum_mode > 0 {
        fast_reset_sum_dir(sc);
    }
    fast_read_dir_all(cfg, &dir, sub_base, false, sc);
    let sub_end = sc.subs.len();
    let nsub = sub_end - sub_base;
    if sc.sum_mode > 0 {
        let base_tk = if nsub > 0 { alloc_tk(nsub, sc) } else { 0 };
        if !sc.overflow {
            fast_finish_sum_dir(sc, sub_base, sub_end, base_tk);
        }
    }
    let (path_len, anc_len) = (sc.path_buf.len(), sc.anc.len());
    let fits = fast_frame_fits_u32(sub_base, sub_end, path_len, anc_len);
    if nsub == 0 || sc.overflow || !fits {
        sc.subs.truncate(sub_base);
        sc.sub_names.truncate(name_base);
        sc.path_buf.truncate(parent_path_len as usize);
        if has_anc {
            sc.anc.truncate(anc_len - 2);
        }
        sc.overflow |= nsub > 0 && !fits;
        return;
    }
    let nf = frames.len();
    let keep = *open_fds < cfg.open_cap
        || (cfg.open_cap > 0 && fast_evict_oldest_fd(frames, nf, open_fds))
        || (!cfg.defer_hl && *open_fds == 0 && nsub == 1);
    if keep {
        *open_fds += 1;
    }
    frames.push(FastFrame {
        sub_base: sub_base as u32,
        sub_idx: sub_base as u32,
        sub_end: sub_end as u32,
        name_base,
        path_len: path_len as u32,
        parent_path_len,
        anc_len: anc_len as u32,
        has_anc,
        dir: keep.then_some(dir),
        ticket: sc.cur_tk,
    });
}

pub fn fast_push_frame_for_dir(
    cfg: FastSumCfg,
    dir: os::DirFd,
    parent_path_len: u32,
    dev: usize,
    ino: usize,
    frames: &mut Vec<FastFrame>,
    open_fds: &mut u32,
    sc: &mut FastScratch,
) {
    let alloc_tk = |n: usize, s: &mut FastScratch| fast_alloc_tk_1t(s, n);
    fast_push_frame_inner(
        cfg,
        dir,
        parent_path_len,
        dev,
        ino,
        frames,
        open_fds,
        sc,
        &alloc_tk,
    );
}

pub fn fast_set_cur_sub(sc: &mut FastScratch, sub: FastSub, parent_tk: u32) {
    if sc.sum_mode > 0 {
        sc.cur_tk = sub.ticket;
        sc.cur_ptk = parent_tk;
        sc.cur_depth = sub.depth;
        sc.cur_leaf_ord = sub.entry_ord;
        sc.cur_own_d = sub.pre_dsize;
        sc.cur_leaf_len = sub.name_len;
    }
}

/// Visits the next directory of the deepest frame, or drops the frame when it has none left.
/// Returns whether no descriptor was left for it.
pub fn fast_step_frame(
    cfg: FastSumCfg,
    frames: &mut Vec<FastFrame>,
    open_fds: &mut u32,
    defer_emfile: bool,
    sc: &mut FastScratch,
    alloc_tk: &impl Fn(usize, &mut FastScratch) -> u32,
) -> bool {
    let fi = frames.len() - 1;
    let frame = &mut frames[fi];
    let idx = frame.sub_idx;
    if idx >= frame.sub_end {
        fast_take_frame_dir(frame, open_fds);
        sc.subs.truncate(frame.sub_base as usize);
        sc.sub_names.truncate(frame.name_base);
        sc.path_buf.truncate(frame.parent_path_len as usize);
        if frame.has_anc {
            sc.anc.truncate(sc.anc.len() - 2);
        }
        frames.pop();
        return false;
    }
    frame.sub_idx = idx + 1;
    let is_last = frame.sub_idx >= frame.sub_end;
    let (parent_plen, parent_tk) = (frame.path_len, frame.ticket);
    // The frame has its directory back below, unless this was its last use.
    let mut parent = frame.dir.take();
    if is_last && parent.is_some() {
        *open_fds = open_fds.saturating_sub(1);
    }
    let sub = sc.subs[idx as usize];
    sc.path_buf.truncate(parent_plen as usize);
    push_path_sep_if_needed(&mut sc.path_buf);
    let noff = sub.name_off;
    sc.path_buf
        .extend_from_slice(&sc.sub_names[noff..noff + sub.name_len as usize]);
    let mut opened = fast_open_child(frames, fi, parent.as_ref(), sub, open_fds, sc);
    if matches!(opened, Err(os::EMFILE)) && parent.take().is_some() {
        if !is_last {
            *open_fds = open_fds.saturating_sub(1);
        }
        opened = fast_open_path(&sc.path_buf);
    }
    fast_set_cur_sub(sc, sub, parent_tk);
    match opened {
        Ok(sub_dir) => {
            frames[fi].dir = parent.filter(|_| !is_last);
            match fast_enter_dir(cfg, &sub_dir, sub.need_stat, sub.dev, sub.ino, sc) {
                Some((d, ino)) => fast_push_frame_inner(
                    cfg,
                    sub_dir,
                    parent_plen,
                    d,
                    ino,
                    frames,
                    open_fds,
                    sc,
                    alloc_tk,
                ),
                None => sc.path_buf.truncate(parent_plen as usize),
            }
            false
        }
        Err(code) => {
            let hit_emfile = code == os::EMFILE;
            if defer_emfile && hit_emfile {
                let job = fast_make_job(sc, parent_plen as usize, sc.anc.len(), sub, parent_tk);
                sc.deferred_jobs.push(job);
            } else {
                fast_handle_open_err(cfg, parent.as_ref(), sub, code, sc);
            }
            frames[fi].dir = parent.filter(|_| !is_last);
            sc.path_buf.truncate(parent_plen as usize);
            hit_emfile
        }
    }
}

pub fn fast_drain_1t(
    cfg: FastSumCfg,
    frames: &mut Vec<FastFrame>,
    open_fds: &mut u32,
    sc: &mut FastScratch,
) {
    let alloc_tk = |n: usize, s: &mut FastScratch| fast_alloc_tk_1t(s, n);
    while !frames.is_empty() && !sc.overflow {
        fast_step_frame(cfg, frames, open_fds, false, sc, &alloc_tk);
    }
    fast_close_all_frames(frames, open_fds);
}

pub fn fast_alloc_tk_mt(next_tk: &AtomicU32, nsub: usize, sc: &mut FastScratch) -> u32 {
    if nsub > u32::MAX as usize {
        sc.overflow = true;
        return 0;
    }
    let base = next_tk.fetch_add(nsub as u32, AtomicOrdering::Relaxed);
    if base as usize + nsub > u32::MAX as usize {
        sc.overflow = true;
        return 0;
    }
    base
}

/// What the workers of a fast walk share.
pub struct FastShared {
    pub ch: sync::Channel<FastJob>,
    /// Directories that are queued or in work. The walk ends at 0.
    pub out_cnt: AtomicUsize,
    pub idle: AtomicU32,
    /// Set once the process has run out of descriptors: nobody keeps a parent open any more.
    pub fd_pressure: AtomicBool,
    pub next_tk: AtomicU32,
}

impl FastShared {
    pub fn new(outstanding: usize, next_tk: u32) -> FastShared {
        FastShared {
            ch: sync::Channel::unbounded(),
            out_cnt: AtomicUsize::new(outstanding),
            idle: AtomicU32::new(0),
            fd_pressure: AtomicBool::new(false),
            next_tk: AtomicU32::new(next_tk),
        }
    }
}

pub fn fast_drain_mt(
    cfg: &mut FastSumCfg,
    frames: &mut Vec<FastFrame>,
    open_fds: &mut u32,
    sc: &mut FastScratch,
    sh: &FastShared,
) {
    let alloc_tk = |n: usize, s: &mut FastScratch| fast_alloc_tk_mt(&sh.next_tk, n, s);
    while !frames.is_empty() && !sc.overflow {
        if (*open_fds > 0 || cfg.open_cap > 0) && sh.fd_pressure.load(AtomicOrdering::Acquire) {
            fast_close_all_frames(frames, open_fds);
            cfg.open_cap = 0;
        }
        if sh.idle.load(AtomicOrdering::Relaxed) > 0 {
            fast_donate_shallow(frames, sc, &sh.ch, &sh.out_cnt);
        }
        if fast_step_frame(*cfg, frames, open_fds, true, sc, &alloc_tk) {
            sh.fd_pressure.store(true, AtomicOrdering::Release);
            cfg.open_cap = 0;
            fast_close_all_frames(frames, open_fds);
        }
    }
    fast_close_all_frames(frames, open_fds);
}

pub fn fast_mt_worker(cfg: FastSumCfg, sh: &FastShared, sc_in: FastScratch) -> FastScratch {
    let mut wcfg = cfg;
    let mut sc = sc_in;
    let mut frames: Vec<FastFrame> = vec![];
    loop {
        let job = match sh.ch.try_recv() {
            Ok(job) => job,
            Err(sync::TryRecvError::Closed) => break,
            Err(sync::TryRecvError::Empty) => {
                sh.idle.fetch_add(1, AtomicOrdering::AcqRel);
                let got = sh.ch.recv();
                sh.idle.fetch_sub(1, AtomicOrdering::AcqRel);
                match got {
                    Ok(job) => job,
                    Err(sync::ChannelClosed) => break,
                }
            }
        };
        let mut opened = fast_open_path(&job.path);
        if matches!(opened, Err(os::EMFILE)) {
            sh.fd_pressure.store(true, AtomicOrdering::Release);
            wcfg.open_cap = 0;
            opened = fast_open_path(&job.path);
        }
        let this = FastSub {
            name_off: 0,
            name_len: job.leaf_len,
            need_stat: job.need_stat,
            dev: job.dev,
            ino: job.ino,
            ticket: job.ticket,
            entry_ord: job.entry_ord,
            depth: job.depth,
            pre_dsize: job.pre_dsize,
        };
        match opened {
            Err(os::EMFILE) => sc.deferred_jobs.push(job),
            Err(code) => {
                sc.path_buf = job.path;
                sc.anc = job.anc;
                fast_set_cur_sub(&mut sc, this, job.parent_ticket);
                fast_handle_open_err(wcfg, None, this, code, &mut sc);
            }
            Ok(dir) => {
                sc.path_buf = job.path;
                sc.anc = job.anc;
                sc.subs.clear();
                sc.sub_names.clear();
                fast_set_cur_sub(&mut sc, this, job.parent_ticket);
                let mut open_fds = 0;
                if wcfg.open_cap > 0 && sh.fd_pressure.load(AtomicOrdering::Acquire) {
                    wcfg.open_cap = 0;
                }
                let entered =
                    fast_enter_dir(wcfg, &dir, this.need_stat, this.dev, this.ino, &mut sc);
                if let Some((d, ino)) = entered {
                    let alloc_tk =
                        |n: usize, s: &mut FastScratch| fast_alloc_tk_mt(&sh.next_tk, n, s);
                    fast_push_frame_inner(
                        wcfg,
                        dir,
                        0,
                        d,
                        ino,
                        &mut frames,
                        &mut open_fds,
                        &mut sc,
                        &alloc_tk,
                    );
                    fast_drain_mt(&mut wcfg, &mut frames, &mut open_fds, &mut sc, sh);
                }
            }
        }
        if sc.overflow || sh.out_cnt.fetch_sub(1, AtomicOrdering::AcqRel) == 1 {
            sh.ch.close();
            break;
        }
    }
    sc
}

/// Runs `wi` workers on their own threads and one here. Each adds its scratch to `outs`.
pub fn fast_fork_workers_inner(
    wi: usize,
    cfg: FastSumCfg,
    sum_mode: u8,
    root_rel_off: u32,
    rep_opts: ReportOpts,
    sh: &FastShared,
    sc0: FastScratch,
    outs: &mut Vec<FastScratch>,
) {
    if wi == 0 {
        outs.push(fast_mt_worker(cfg, sh, sc0));
        return;
    }
    let w_excl = if cfg.has_excl {
        clone_fast_excludes(&sc0.fast_excl)
    } else {
        vec![]
    };
    thread::scope(|scope| {
        let rest_t = scope.spawn(|| {
            run_workers(wi, |_k| {
                let mut wsc = FastScratch::new();
                wsc.sum_mode = sum_mode;
                wsc.root_rel_off = root_rel_off;
                if sum_mode > 0 {
                    wsc.sink = new_summary_sink(rep_opts, cfg.count_links, false);
                }
                wsc.fast_excl = clone_fast_excludes(&w_excl);
                fast_mt_worker(cfg, sh, wsc)
            })
        });
        outs.push(fast_mt_worker(cfg, sh, sc0));
        outs.extend(joined(rest_t));
    });
}

#[cfg(test)]
pub fn fast_fork_workers(
    wi: usize,
    cfg: FastSumCfg,
    sh: &FastShared,
    sc0: FastScratch,
    outs: &mut Vec<FastScratch>,
) {
    fast_fork_workers_inner(wi, cfg, 0, 0, ReportOpts::default(), sh, sc0, outs);
}

pub fn fast_merge_and_replay_mt(
    cfg: FastSumCfg,
    outs: Vec<FastScratch>,
) -> Option<(usize, usize, Vec<ScanErrDiag>)> {
    let mut total: usize = 0;
    let mut errors: usize = 0;
    let mut total_hl: usize = 0;
    let mut total_def: usize = 0;
    for w in 0..outs.len() {
        if outs[w].overflow {
            return None;
        }
        total = add_sat(total, outs[w].total);
        errors += outs[w].errors;
        total_hl += outs[w].hl_hits.len();
        total_def += outs[w].deferred_jobs.len();
    }
    let mut seen = FastInoSet::with_capacity(total_hl);
    if total_hl > 0 {
        for w in 0..outs.len() {
            for k in 0..outs[w].hl_hits.len() {
                let h = outs[w].hl_hits[k];
                if !seen.take(h.dev, h.ino) {
                    total = add_sat(total, h.size);
                }
            }
        }
    }
    let mut diags: Vec<ScanErrDiag> = Vec::new();
    let mut deferred = Vec::with_capacity(total_def);
    let mut saved_excl: Vec<FastExcl> = Vec::new();
    for ws in outs {
        let FastScratch {
            diags: wd,
            deferred_jobs: wdef,
            fast_excl: wfx,
            ..
        } = ws;
        if saved_excl.is_empty() && !wfx.is_empty() {
            saved_excl = wfx;
        }
        diags.extend(wd);
        deferred.extend(wdef);
    }
    if !deferred.is_empty() {
        let rcfg = FastSumCfg {
            apparent: cfg.apparent,
            count_links: cfg.count_links,
            one_file_system: cfg.one_file_system,
            root_dev: cfg.root_dev,
            open_cap: 0,
            defer_hl: false,
            has_excl: cfg.has_excl,
        };
        let mut rsc = FastScratch::new();
        rsc.fast_excl = saved_excl;
        rsc.total = total;
        rsc.errors = errors;
        rsc.hl_seen = seen;
        rsc.diags = diags;
        let mut frames: Vec<FastFrame> = Vec::new();
        for job in deferred {
            let FastJob {
                path,
                anc,
                need_stat,
                dev,
                ino,
                ..
            } = job;
            rsc.path_buf = path;
            rsc.anc = anc;
            rsc.subs.clear();
            rsc.sub_names.clear();
            let mut open_fds: u32 = 0;
            let opened = fast_open_path(&rsc.path_buf);
            match opened {
                Err(code) => {
                    let dummy = FastSub {
                        name_off: 0,
                        name_len: 0,
                        need_stat,
                        dev,
                        ino,
                        ticket: 0,
                        entry_ord: 0,
                        depth: 0,
                        pre_dsize: 0,
                    };
                    fast_handle_open_err(rcfg, None, dummy, code, &mut rsc);
                }
                Ok(dir) => {
                    if let Some((d, ii)) = fast_enter_dir(rcfg, &dir, need_stat, dev, ino, &mut rsc)
                    {
                        fast_push_frame_for_dir(
                            rcfg,
                            dir,
                            0,
                            d,
                            ii,
                            &mut frames,
                            &mut open_fds,
                            &mut rsc,
                        );
                        fast_drain_1t(rcfg, &mut frames, &mut open_fds, &mut rsc);
                        if rsc.overflow {
                            return None;
                        }
                    }
                }
            }
        }
        return Some((rsc.total, rsc.errors, rsc.diags));
    }
    Some((total, errors, diags))
}

#[derive(Debug)]
pub struct FlatDiag {
    pub seq: usize,
    pub ord: u32,
    pub diag: ScanErrDiag,
}

/// Takes segments of one flat directory until there are none left.
pub fn fast_flat_worker(
    dir: &os::DirFd,
    cfg: FastSumCfg,
    state: &sync::Mutex<FarmPullState>,
    sc_in: FastScratch,
) -> (FastScratch, Vec<FlatDiag>) {
    let mut sc = sc_in;
    let mut fdiags: Vec<FlatDiag> = vec![];
    while let Some(FarmReq { seq, seg }) = farm_pull_next(state, dir) {
        let filled = seg.len();
        sc.buf = seg;
        fast_run_chunk(cfg, dir, filled, &mut sc);
        let found = std::mem::take(&mut sc.diags).into_iter().zip(0..);
        fdiags.extend(found.map(|(diag, ord)| FlatDiag { seq, ord, diag }));
    }
    (sc, fdiags)
}

/// Runs `wi` flat workers on their own threads and one here, each from the state of `sc0`.
pub fn fast_fork_flat(
    wi: usize,
    dir: &os::DirFd,
    cfg: FastSumCfg,
    state: &sync::Mutex<FarmPullState>,
    sc0: FastScratch,
    outs: &mut Vec<(FastScratch, Vec<FlatDiag>)>,
) {
    let others: Vec<FastScratch> = (0..wi).map(|_| fast_flat_scratch(cfg, &sc0)).collect();
    thread::scope(|scope| {
        let rest: Vec<_> = others
            .into_iter()
            .map(|wsc| scope.spawn(move || fast_flat_worker(dir, cfg, state, wsc)))
            .collect();
        outs.push(fast_flat_worker(dir, cfg, state, sc0));
        outs.extend(rest.into_iter().map(joined));
    });
}

/// An empty scratch that stands in the same directory as `sc`.
fn fast_flat_scratch(cfg: FastSumCfg, sc: &FastScratch) -> FastScratch {
    let mut wsc = FastScratch::new();
    wsc.path_buf = sc.path_buf.clone();
    wsc.anc = sc.anc.clone();
    wsc.sum_mode = sc.sum_mode;
    wsc.cur_tk = sc.cur_tk;
    wsc.cur_depth = sc.cur_depth;
    if sc.sum_mode > 0 {
        wsc.sink = new_summary_sink(sc.sink.rep_opts, cfg.count_links, false);
    }
    wsc.fast_excl = clone_fast_excludes(&sc.fast_excl);
    wsc
}

pub fn fast_scan_flat_dir_mt(
    cfg: FastSumCfg,
    dir: &os::DirFd,
    workers: usize,
    cur: &mut os::DirCursor,
    first_filled: usize,
    sc: &mut FastScratch,
) {
    let fw: usize = if workers < 1 { 1 } else { workers };
    let rbuf = std::mem::take(&mut sc.buf);
    sc.buf = Vec::new();
    let mut bounds: Vec<usize> = Vec::new();
    if !farm_slices(&rbuf, first_filled, fw, &mut bounds) {
        sc.buf = rbuf;
        fast_diag_dir(sc, os::EINVAL);
        return;
    }
    let state = sync::Mutex::new(FarmPullState {
        cur: cur.clone(),
        rbuf,
        bounds,
        bidx: 0,
        issue_seq: 0,
        want: fw,
        req_cap: FARM_BYTES,
        done: false,
        err_code: 0,
    });
    let sc_base = fast_flat_scratch(cfg, sc);
    let mut outs = Vec::with_capacity(fw);
    fast_fork_flat(fw - 1, dir, cfg, &state, sc_base, &mut outs);
    let st = state.into_inner();
    let FarmPullState {
        cur: end_cur,
        rbuf: end_buf,
        err_code,
        ..
    } = st;
    *cur = end_cur;
    sc.buf = end_buf;
    let mut all_diags: Vec<FlatDiag> = Vec::new();
    for (ws, wd) in outs {
        let FastScratch {
            total,
            errors,
            overflow,
            subs,
            sub_names,
            hl_hits,
            sink: wsink,
            ..
        } = ws;
        sc.total = add_sat(sc.total, total);
        sc.errors += errors;
        if overflow {
            sc.overflow = true;
        }
        all_diags.extend(wd);
        if !subs.is_empty() {
            let nbase = sc.sub_names.len();
            if !sub_names.is_empty() {
                sc.sub_names.extend_from_slice(&sub_names[..]);
            }
            for k in 0..subs.len() {
                let s = subs[k];
                sc.subs.push(FastSub {
                    name_off: nbase + s.name_off,
                    name_len: s.name_len,
                    need_stat: s.need_stat,
                    dev: s.dev,
                    ino: s.ino,
                    ticket: s.ticket,
                    entry_ord: s.entry_ord,
                    depth: s.depth,
                    pre_dsize: s.pre_dsize,
                });
            }
        }
        if sc.sum_mode == 1 {
            sc.sink.cur_acc_d = add_sat(sc.sink.cur_acc_d, wsink.cur_acc_d);
            sc.sink.cur_acc_a = add_sat(sc.sink.cur_acc_a, wsink.cur_acc_a);
            sc.sink.hl_hits.extend(wsink.hl_hits);
        }
        for k in 0..hl_hits.len() {
            let h = hl_hits[k];
            if !sc.hl_seen.take(h.dev, h.ino) {
                sc.hl_hits.push(h);
            }
        }
    }
    if sc.sum_mode == 1
        && (sc.subs.len() > 1 || (!sc.subs.is_empty() && !sc.sink.hl_hits.is_empty()))
    {
        sc.overflow = true;
    }
    if all_diags.len() > 1 {
        all_diags.sort_by(|a, b| a.seq.cmp(&b.seq).then(a.ord.cmp(&b.ord)));
    }
    sc.diags.extend(all_diags.into_iter().map(|fd| fd.diag));
    if err_code != 0 {
        fast_diag_dir(sc, err_code);
    }
}

pub fn fast_open_cap_for(workers: usize, nofile: usize) -> u32 {
    let avail: usize = if nofile > CLI_FD_RESERVE as usize {
        nofile - CLI_FD_RESERVE as usize
    } else {
        2
    };
    let active_need = workers * 2 + 2;
    if avail <= active_need {
        return 0;
    }
    let per_w = (avail - active_need) / workers;
    let ceil: usize = if workers == 1 {
        FAST_OPEN_CAP_1T as usize
    } else {
        FAST_OPEN_CAP_MT as usize
    };
    (if per_w > ceil { ceil } else { per_w }) as u32
}

pub fn can_fast_du_summarize(scan: &ScanOpts) -> bool {
    os::target_os() == 0
        && !scan.show_progress
        && !scan.deref
        && !scan.exclude_caches
        && !scan.exclude_kernfs
        && !scan.force_dt_unknown
        && (scan.excludes.is_empty() || compile_fast_excludes(&scan.excludes[..]).is_some())
}

pub struct FastWalkOut {
    pub clean_raw: Vec<u8>,
    pub cfg: FastSumCfg,
    pub own_d: usize,
    pub final_tk: u32,
    pub single: bool,
    pub outs: Vec<FastScratch>,
}

pub fn fast_run_chunk(
    cfg: FastSumCfg,
    dir: &os::DirFd,
    filled: usize,
    sc: &mut FastScratch,
) -> bool {
    if sc.sum_mode > 0 {
        fast_process_sum_chunk(cfg, dir, filled, sc)
    } else {
        fast_process_chunk(cfg, dir, filled, sc)
    }
}

pub fn fast_run_walk_linux(
    raw_root: &[u8],
    fopts: FastSumOpts,
    excludes: &[heme_walk::Glob],
    sum_mode: u8,
    rep_opts: ReportOpts,
) -> Option<FastWalkOut> {
    if os::target_os() != 0 || raw_root.is_empty() {
        return None;
    }
    let fast_excl = if excludes.is_empty() {
        Vec::new()
    } else {
        match compile_fast_excludes(excludes) {
            Some(r) => r,
            None => {
                return None;
            }
        }
    };
    let follow_root = has_trailing_slash_bytes(raw_root);
    let clean_raw = clean_root_bytes(raw_root);
    let root_dir = match if follow_root {
        os::DirFd::open_dir_bytes(raw_root)
    } else {
        os::DirFd::open_dir_nofollow_bytes(&clean_raw[..])
    } {
        Ok(v) => v,
        Err(os::Errno { .. }) => {
            return None;
        }
    };
    let mut sc = FastScratch::new();
    let st_code = match root_dir.statx_self(os::STATX_BLOCKS | os::STATX_INO, &mut sc.stx) {
        Ok(()) => 0,
        Err(os::Errno { code }) => code,
    };
    if st_code != 0 {
        return None;
    }
    let root_dev = stx_dev(sc.stx);
    let root_ino = sc.stx.ino;
    let own_d = u64_blocks_to_disk_bytes(sc.stx.blocks);
    sc.sum_mode = sum_mode;
    sc.cur_own_d = own_d;
    if sum_mode == 0 && !fopts.apparent {
        sc.total = own_d;
    }
    if sum_mode > 0 {
        sc.sink = new_summary_sink(rep_opts, fopts.count_links, false);
    }
    let nofile = heme_walk::os::nofile_soft_limit() as usize;
    let workers: usize = if fopts.threads == 1 {
        1
    } else {
        heme_walk::compute_fd_plan_for_reserved(
            fopts.threads,
            os::cpu_count(),
            nofile as u64,
            CLI_FD_RESERVE,
        )
        .workers
    };
    let has_excl = !fast_excl.is_empty();
    sc.fast_excl = fast_excl;
    let cfg = FastSumCfg {
        apparent: fopts.apparent,
        count_links: fopts.count_links,
        one_file_system: fopts.one_file_system,
        root_dev,
        open_cap: fast_open_cap_for(workers, nofile),
        defer_hl: workers > 1,
        has_excl,
    };
    if follow_root {
        sc.path_buf.extend_from_slice(raw_root);
    } else {
        sc.path_buf.extend_from_slice(&clean_raw[..]);
    }
    let rlen = sc.path_buf.len();
    let root_rel_off = (if rlen > 0 && sc.path_buf[rlen - 1] == b'/' {
        rlen
    } else {
        rlen + 1
    }) as u32;
    sc.root_rel_off = root_rel_off;
    if workers == 1 {
        let mut frames: Vec<FastFrame> = Vec::new();
        let mut open_fds: u32 = 0;
        fast_push_frame_for_dir(
            cfg,
            root_dir,
            0,
            root_dev,
            root_ino,
            &mut frames,
            &mut open_fds,
            &mut sc,
        );
        fast_drain_1t(cfg, &mut frames, &mut open_fds, &mut sc);
        if sc.overflow {
            return None;
        }
        let ftk = sc.next_tk;
        return Some(FastWalkOut {
            clean_raw,
            cfg,
            own_d,
            final_tk: ftk,
            single: true,
            outs: vec![sc],
        });
    }
    let mut peeled_done = false;
    let mut depth: usize = 0;
    {
        let mut cur_dir = root_dir;
        let mut cur_dev = root_dev;
        let mut cur_ino = root_ino;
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
            let mut cur = os::DirCursor::new();
            let mut req_cap = DENT_BUF_BYTES;
            let more_r = cur
                .read_chunk(&cur_dir, &mut sc.buf, req_cap)
                .map_err(|e| e.0);
            match more_r {
                Err(code) => {
                    fast_diag_dir(&mut sc, code);
                }
                Ok(false) => {}
                Ok(true) => {
                    let filled = cur.chunk_bytes();
                    let tw: usize = if filled >= FAST_FLAT_FALLBACK_BYTES && filled <= sc.buf.len()
                    {
                        task_width()
                    } else {
                        1
                    };
                    if tw > 1 && fast_chunk_is_flat(&sc.buf[0..filled]) {
                        if sum_mode == 2 {
                            sc.overflow = true;
                        } else {
                            fast_scan_flat_dir_mt(
                                cfg,
                                &cur_dir,
                                if workers > tw { tw } else { workers },
                                &mut cur,
                                filled,
                                &mut sc,
                            );
                        }
                    } else if fast_run_chunk(cfg, &cur_dir, filled, &mut sc) {
                        if filled + 1024 >= req_cap && req_cap < FARM_BYTES {
                            req_cap *= 2;
                        }
                        loop {
                            let mr = cur
                                .read_chunk(&cur_dir, &mut sc.buf, req_cap)
                                .map_err(|e| e.0);
                            match mr {
                                Err(code) => {
                                    fast_diag_dir(&mut sc, code);
                                    break;
                                }
                                Ok(false) => {
                                    break;
                                }
                                Ok(true) => {
                                    let fl = cur.chunk_bytes();
                                    if !fast_run_chunk(cfg, &cur_dir, fl, &mut sc) {
                                        break;
                                    }
                                    if fl + 1024 >= req_cap && req_cap < FARM_BYTES {
                                        req_cap *= 2;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            let nsub = sc.subs.len();
            if sum_mode > 0 && !sc.overflow {
                let base_tk = fast_alloc_tk_1t(&mut sc, nsub);
                if !sc.overflow {
                    fast_finish_sum_dir(&mut sc, 0, nsub, base_tk);
                }
            }
            if sc.overflow {
                return None;
            }
            if nsub == 0 {
                peeled_done = true;
                break;
            }
            if nsub == 1 && depth < FAST_PEEL_MAX_DEPTH {
                let sub = sc.subs[0];
                let ptk = sc.cur_tk;
                push_path_sep_if_needed(&mut sc.path_buf);
                let noff = sub.name_off;
                sc.path_buf
                    .extend_from_slice(&sc.sub_names[noff..noff + sub.name_len as usize]);
                fast_set_cur_sub(&mut sc, sub, ptk);
                let resolved = match fast_open_via_parent(&cur_dir, sub, &sc) {
                    Err(os::EMFILE) => {
                        drop(cur_dir);
                        fast_open_path(&sc.path_buf).map_err(|code| (None, code))
                    }
                    Err(code) => Err((Some(cur_dir), code)),
                    Ok(next_dir) => Ok(next_dir),
                };
                match resolved {
                    Err((parent, code)) => {
                        fast_handle_open_err(cfg, parent.as_ref(), sub, code, &mut sc);
                        peeled_done = true;
                        break;
                    }
                    Ok(next_dir) => {
                        match fast_enter_dir(
                            cfg,
                            &next_dir,
                            sub.need_stat,
                            sub.dev,
                            sub.ino,
                            &mut sc,
                        ) {
                            Some((nd, ni)) => {
                                depth += 1;
                                (cur_dir, cur_dev, cur_ino) = (next_dir, nd, ni);
                                continue;
                            }
                            None => {
                                peeled_done = true;
                                break;
                            }
                        }
                    }
                }
            }
            break;
        }
    }
    if sc.overflow {
        return None;
    }
    if peeled_done {
        for i in 0..sc.hl_hits.len() {
            sc.total = add_sat(sc.total, sc.hl_hits[i].size);
        }
        let ftk = sc.next_tk;
        return Some(FastWalkOut {
            clean_raw,
            cfg,
            own_d,
            final_tk: ftk,
            single: true,
            outs: vec![sc],
        });
    }
    let nseed = sc.subs.len();
    let sh = FastShared::new(nseed, sc.next_tk);
    for sub in sc.subs.iter().rev() {
        let job = fast_make_job(&sc, sc.path_buf.len(), sc.anc.len(), *sub, sc.cur_tk);
        sh.ch.send(job);
    }
    let mut outs = Vec::with_capacity(workers);
    fast_fork_workers_inner(
        workers - 1,
        cfg,
        sum_mode,
        root_rel_off,
        rep_opts,
        &sh,
        sc,
        &mut outs,
    );
    let final_tk = sh.next_tk.into_inner();
    Some(FastWalkOut {
        clean_raw,
        cfg,
        own_d,
        final_tk,
        single: false,
        outs,
    })
}

/// Attempts the fast Linux single-root `-s` summarize scan. Returns `None` on non-Linux, if the
/// root cannot be opened as a directory (so `scan_summary_bytes` produces the exact file/symlink/
/// error report), or if a multi-threaded root peel encounters a huge flat directory.
pub fn try_scan_du_summarize_linux(
    raw_root: &[u8],
    fopts: FastSumOpts,
    excludes: &[heme_walk::Glob],
) -> Option<FastSumResult> {
    let FastWalkOut {
        clean_raw,
        cfg,
        single,
        mut outs,
        ..
    } = match fast_run_walk_linux(raw_root, fopts, excludes, 0, ReportOpts::default()) {
        Some(w) => w,
        None => {
            return None;
        }
    };
    if single {
        let sc = match outs.pop() {
            Some(v) => v,
            None => {
                return None;
            }
        };
        return Some(FastSumResult {
            clean_raw,
            total: sc.total,
            errors: sc.errors,
            diags: sc.diags,
        });
    }
    fast_merge_and_replay_mt(cfg, outs).map(|(total, errors, diags)| FastSumResult {
        clean_raw,
        total,
        errors,
        diags,
    })
}

pub fn try_scan_summary_linux(
    raw_root: &[u8],
    scan: &ScanOpts,
    rep_opts: ReportOpts,
    du_only: bool,
) -> Option<SummaryReport> {
    let start_ns: usize = if du_only { 0 } else { now_ns() };
    let fopts = FastSumOpts {
        threads: scan.threads,
        apparent: rep_opts.apparent,
        count_links: scan.count_links,
        one_file_system: scan.one_file_system,
    };
    let FastWalkOut {
        clean_raw,
        own_d,
        final_tk,
        outs,
        ..
    } = match fast_run_walk_linux(
        raw_root,
        fopts,
        &scan.excludes[..],
        if du_only { 1 } else { 2 },
        rep_opts,
    ) {
        Some(w) => w,
        None => {
            return None;
        }
    };
    let mut sinks = Vec::with_capacity(outs.len());
    for ws in outs {
        if ws.overflow || !ws.deferred_jobs.is_empty() {
            return None;
        }
        let FastScratch {
            errors,
            diags,
            mut sink,
            ..
        } = ws;
        sink.errors += errors;
        sink.diags.extend(diags);
        sinks.push(sink);
    }
    let root_path = bytes_to_str_lossy(&clean_raw, 0, clean_raw.len());
    Some(finalize_summary_report(
        root_path, clean_raw, own_d, 0, rep_opts, start_ns, final_tk, sinks,
    ))
}
