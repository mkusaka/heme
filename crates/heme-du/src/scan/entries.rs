//! Cache-dir/kernfs checks, `DerefSeen`, `WorkerScratch`, `WalkSink`, and chunk decoding.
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

pub fn verify_cachedir_tag(dir: &os::DirFd) -> bool {
    let read = || -> Result<bool, os::Errno> {
        let st = dir.fstatat_bytes(b"CACHEDIR.TAG", STAT_FLAGS)?;
        if !cachedir_tag_stat_ok(sys::stat_mode(&st), sys::stat_flags(&st), os::target_os()) {
            return Ok(false);
        }
        let fd = dir.open_at_bytes(b"CACHEDIR.TAG", os::O_RDONLY | os::o_nofollow(), 0)?;
        let mut sig = [0; CACHEDIR_SIG.len()];
        let mut got = 0;
        while got < sig.len() {
            let n = fd.pread(&mut sig[got..], got)?;
            if n == 0 {
                return Ok(false);
            }
            got += n;
        }
        Ok(sig == CACHEDIR_SIG.as_bytes())
    };
    read().unwrap_or(false)
}

/// `--exclude-caches`: whether the directory entry `buf[off..off+len]` under `dir` carries a
/// `CACHEDIR.TAG` signature, decided in the parent so the cache directory and its tag are
/// excluded from totals and listing before either is counted or descended into.
pub fn child_is_cache_dir(dir: &os::DirFd, buf: &[u8], off: usize, len: usize) -> bool {
    let sub = match dir.open_dir_at_nofollow_in(buf, off, len) {
        Ok(v) => v,
        Err(os::Errno { .. }) => {
            return false;
        }
    };

    verify_cachedir_tag(&sub)
}

pub fn check_child_kernfs(
    dir: &os::DirFd,
    job: &heme_walk::DirJob,
    buf: &[u8],
    off: usize,
    len: usize,
    cur_dev: usize,
    child_dev: usize,
    kern_dev: Option<usize>,
) -> bool {
    if os::target_os() >= 2 {
        return false;
    }
    if is_dev_child_of_root(job, &buf[off..off + len]) {
        return true;
    }
    if kern_dev == Some(child_dev) {
        return true;
    }
    if child_dev == cur_dev || os::target_os() != 0 {
        return false;
    }
    let sub = match dir.open_dir_at_nofollow_in(buf, off, len) {
        Ok(v) => v,
        Err(os::Errno { .. }) => {
            return false;
        }
    };

    sub.is_linux_kernfs()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiscoveredSubdir {
    pub entry_ord: u32,
    pub sink_idx: usize,
    pub dev: usize,
    pub ino: usize,
    pub pre_own_dsize: usize,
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
    pub devs: Vec<usize>,
    pub inos: Vec<usize>,
    pub used: Vec<bool>,
    pub len: usize,
}

impl DerefSeen {
    pub fn new() -> DerefSeen {
        DerefSeen {
            devs: Vec::new(),
            inos: Vec::new(),
            used: Vec::new(),
            len: 0,
        }
    }
}

pub fn deref_seen_grow(s: &mut DerefSeen) {
    let new_cap: usize = if s.used.is_empty() {
        64
    } else {
        s.used.len() * 2
    };
    let mut nd = vec![0; new_cap];
    let mut ni = vec![0; new_cap];
    let mut nu = vec![false; new_cap];
    if !s.used.is_empty() {
        let mask = new_cap - 1;
        for k in 0..s.used.len() {
            if !s.used[k] {
                continue;
            }
            let mut p = mix_dev_ino(s.devs[k], s.inos[k]) & mask;
            while nu[p] {
                p = (p + 1) & mask;
            }
            nu[p] = true;
            nd[p] = s.devs[k];
            ni[p] = s.inos[k];
        }
    }
    s.devs = nd;
    s.inos = ni;
    s.used = nu;
}

impl DerefSeen {
    /// Inserts `(dev, ino)`; returns `true` when it was already present.
    pub fn take(&mut self, dev: usize, ino: usize) -> bool {
        // Load factor: inserted keys against table capacity. Comparing capacity with itself was
        // always true and doubled the table on every insert (~17 GiB after 25 directories).
        if self.used.is_empty() || (self.len + 1) * 10 >= self.used.len() * 7 {
            deref_seen_grow(self);
        }
        let mask = self.used.len() - 1;
        let mut p = mix_dev_ino(dev, ino) & mask;
        loop {
            if !self.used[p] {
                self.used[p] = true;
                self.devs[p] = dev;
                self.inos[p] = ino;
                self.len += 1;
                return false;
            }
            if self.devs[p] == dev && self.inos[p] == ino {
                return true;
            }
            p = (p + 1) & mask;
        }
    }
}

#[inline(always)]
pub fn stx_dev(stx: os::StatxBuf) -> usize {
    let maj = stx.dev_major as usize;
    let min = stx.dev_minor as usize;
    (min & 0xFF) | ((maj & 0xFFF) << 8) | ((min & !0xFF) << 12) | ((maj & !0xFFF) << 32)
}

/// Pre-compiled simple basename exclude rule (`exact`, `*suffix`, `prefix*`) matching
/// `walk.excluded_bytes` for unanchored, case-sensitive, non-negated globs without metacharacters.
#[derive(Debug)]
pub struct FastExcl {
    pub kind: u8,
    pub dir_only: bool,
    pub edge: u8,
    pub mask: usize,
    pub word: usize,
    pub lit: Vec<u8>,
}

pub fn is_glob_meta(b: u8) -> bool {
    b == b'*' || b == b'?' || b == b'[' || b == b'{' || b == b'}' || b == b'\\' || b == b'/'
}

pub fn compile_fast_excludes(globs: &[heme_walk::Glob]) -> Option<Vec<FastExcl>> {
    let mut out = Vec::with_capacity(globs.len());
    for i in 0..globs.len() {
        let g = &globs[i];
        let pat = &g.pattern;
        if g.anchored || g.case_insensitive || g.negated || pat.is_empty() {
            return None;
        }
        let lead_star = pat[0] == b'*';
        let trail_star = pat[pat.len() - 1] == b'*';
        if lead_star && trail_star {
            return None;
        }
        let lo: usize = if lead_star { 1 } else { 0 };
        let hi: usize = if trail_star { pat.len() - 1 } else { pat.len() };
        if lo >= hi {
            return None;
        }
        for k in lo..hi {
            if is_glob_meta(pat[k]) {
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
        let m = hi - lo;
        let mut lit = Vec::with_capacity(m);
        lit.extend_from_slice(&pat[lo..hi]);
        let edge: u8 = if kind == 1 { pat[hi - 1] } else { pat[lo] };
        let mut mask: usize = 0;
        let mut word: usize = 0;
        if m <= 8 {
            let base: usize = if kind == 1 { 8 - m } else { 0 };
            for k in 0..m {
                let sh = (base + k) * 8;
                mask |= 0xFF << sh;
                word |= (pat[lo + k] as usize) << sh;
            }
        }
        out.push(FastExcl {
            kind,
            dir_only: g.dir_only,
            edge,
            mask,
            word,
            lit,
        });
    }
    Some(out)
}

pub fn clone_fast_excludes(rules: &[FastExcl]) -> Vec<FastExcl> {
    let mut out = Vec::with_capacity(rules.len());
    for i in 0..rules.len() {
        let r = &rules[i];
        out.push(FastExcl {
            kind: r.kind,
            dir_only: r.dir_only,
            edge: r.edge,
            mask: r.mask,
            word: r.word,
            lit: r.lit.clone(),
        });
    }
    out
}

#[cold]
pub fn clamp_leaf_len_slow(v: &[u8], noff: usize, raw_len: usize) -> usize {
    let rf = &v[noff..(noff + raw_len)];
    if std::str::from_utf8(rf).is_ok() {
        clamp_utf8_prefix(rf, 65534)
    } else {
        65534
    }
}

#[inline]
pub fn clamp_leaf_len(v: &[u8], noff: usize, raw_len: usize) -> usize {
    if raw_len <= 65534 {
        raw_len
    } else {
        clamp_leaf_len_slow(v, noff, raw_len)
    }
}

#[inline(always)]
pub fn fast_excl_matches(rules: &[FastExcl], leaf: &[u8], is_dir: bool) -> bool {
    let n = leaf.len();
    if n == 0 {
        return false;
    }
    let first_b = leaf[0];
    let last_b = leaf[n - 1];
    for i in 0..rules.len() {
        let r = &rules[i];
        let m = r.lit.len();
        if (r.dir_only && !is_dir) || n < m || (r.kind == 0 && n != m) {
            continue;
        }
        let is_suf = r.kind == 1;
        if (if is_suf { last_b } else { first_b }) != r.edge {
            continue;
        }
        if m == 1 {
            return true;
        }
        if r.mask != 0 && n >= 8 {
            if (load_u64_le(leaf, if is_suf { n - 8 } else { 0 }) & r.mask) == r.word {
                return true;
            }
        } else {
            let off: usize = if is_suf { n - m } else { 0 };
            if leaf[off..(off + m)] == r.lit[..] {
                return true;
            }
        }
    }
    false
}

/// Decoded `struct linux_dirent64` coordinates inside a `getdents64` chunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinuxDirent {
    pub next_at: usize,
    pub name_off: usize,
    pub name_len: usize,
    pub dtype: u8,
}

#[inline(always)]
pub fn nul_mask_u64(w: usize) -> usize {
    w.wrapping_sub(0x0101_0101_0101_0101) & !w & 0x8080_8080_8080_8080
}

#[inline(always)]
pub fn decode_linux_dirent(v: &[u8], at: usize) -> Option<LinuxDirent> {
    let rem = v.len() - at;
    if rem < 20 {
        return None;
    }
    let reclen = v[at + 16] as usize | ((v[at + 17] as usize) << 8);
    if reclen < 20 || reclen > rem {
        return None;
    }
    let name_at = at + 19;
    let rec_end = at + reclen;
    let mut nend = rec_end;
    let mut p = name_at;
    if reclen >= 27 {
        let lim = rec_end - 8;
        while p <= lim {
            let m = nul_mask_u64(load_u64_le(v, p));
            if m != 0 {
                nend = p + (m.trailing_zeros() as usize >> 3);
                break;
            }
            p += 8;
        }
        if nend == rec_end && p < rec_end {
            let m = nul_mask_u64(load_u64_le(v, lim));
            if m != 0 {
                nend = lim + (m.trailing_zeros() as usize >> 3);
            }
        }
    } else {
        while p < rec_end && v[p] != 0 {
            p += 1;
        }
        nend = p;
    }
    let nlen = nend - name_at;
    if nlen == 0 || nend >= rec_end {
        return None;
    }
    Some(LinuxDirent {
        next_at: rec_end,
        name_off: name_at,
        name_len: nlen,
        dtype: v[at + 18],
    })
}

#[inline]
pub fn is_dot_name(v: &[u8], noff: usize, nlen: usize) -> bool {
    nlen <= 2 && v[noff] == b'.' && (nlen == 1 || v[noff + 1] == b'.')
}

#[derive(Debug)]
pub struct WorkerScratch {
    pub dent_buf: Vec<u8>,
    pub excl_scratch: Vec<u8>,
    pub subdir_names: Vec<u8>,
    pub subdirs: Vec<DiscoveredSubdir>,
    pub child_jobs: Vec<heme_walk::DirJob>,
    pub stx: os::StatxBuf,
    pub st: sys::CStat,
    /// `-L` only: identities the serial deref walk already opened, so a followed symlink cycle
    /// terminates without a shared lock. The ancestor `(dev, ino)` chain itself rides in each
    /// `DirJob` (`walk.DirJob.push_ancestor`), never in worker state: a stolen job must still
    /// check the ancestors walked by the worker that created it.
    pub deref_seen: DerefSeen,
    pub fast_excl: Vec<FastExcl>,
    pub fast_excl_state: u8,
}

impl WorkerScratch {
    pub fn new() -> WorkerScratch {
        WorkerScratch {
            dent_buf: Vec::new(),
            excl_scratch: Vec::with_capacity(128),
            subdir_names: Vec::new(),
            subdirs: Vec::new(),
            child_jobs: Vec::new(),
            stx: os::zero_statx(),
            st: sys::zero_stat(),
            deref_seen: DerefSeen::new(),
            fast_excl: Vec::new(),
            fast_excl_state: 0,
        }
    }
}

pub trait WalkSink {
    fn want_mtime(&self) -> bool;
    fn on_open_err(&mut self, job: &heme_walk::DirJob, own_err: RawDirMeta);
    fn begin_dir(&mut self, job: &heme_walk::DirJob, own: RawDirMeta);
    fn on_dirent_err(&mut self, job: &heme_walk::DirJob, code: i32);
    fn on_entry(
        &mut self,
        job: &heme_walk::DirJob,
        cur_ord: u32,
        raw_leaf: &[u8],
        valid_utf8: bool,
        e: RawEntry,
    ) -> usize;
    fn on_child_ticket(&mut self, sink_idx: usize, child_ticket: u32);
    fn end_dir(&mut self, job: &heme_walk::DirJob, sub_count: u32, first_child_ticket: u32);
}

pub fn stat_dirent_raw(
    dir: &os::DirFd,
    cbuf: &[u8],
    noff: usize,
    raw_len: usize,
    init_kind: EntryKind,
    cur_dev: usize,
    want_mtime: bool,
    follow: bool,
    stx: &mut os::StatxBuf,
    st: &mut sys::CStat,
) -> (RawEntry, u32) {
    let st_flags: i32 = if follow {
        follow_stat_flags()
    } else {
        STAT_FLAGS
    };
    let sx_flags: i32 = if follow {
        os::AT_STATX_DONT_SYNC
    } else {
        STATX_FLAGS
    };
    if os::target_os() == 0 {
        let mask: u32 = if want_mtime {
            os::STATX_LITE_MTIME
        } else {
            os::STATX_LITE
        };
        let code = match dir.statx_in(cbuf, noff, raw_len, sx_flags, mask, stx) {
            Ok(()) => 0,
            Err(os::Errno { code }) => code,
        };
        if code != 0 {
            return (
                RawEntry {
                    name_off: 0,
                    name_len: 0,
                    kind: init_kind,
                    exclude: ExcludeKind::None,
                    dsize: 0,
                    asize: 0,
                    dev: cur_dev,
                    ino: 0,
                    nlink: 1,
                    mtime: 0,
                    read_err: true,
                    flags_extra: 0,
                    errno_code: code,
                    child_ticket: 0,
                },
                0,
            );
        }
        let k = mode_to_kind(stx.mode);
        return (
            RawEntry {
                name_off: 0,
                name_len: 0,
                kind: k,
                exclude: ExcludeKind::None,
                dsize: u64_blocks_to_disk_bytes(stx.blocks),
                asize: if matches!(k, EntryKind::Dir) {
                    0
                } else {
                    stx.size
                },
                dev: stx.dev(),
                ino: stx.ino,
                nlink: if matches!(k, EntryKind::Dir) {
                    1
                } else {
                    clamp_nlink_u32(stx.nlink as usize)
                },
                mtime: if want_mtime { stx.mtime_sec } else { 0 },
                read_err: false,
                flags_extra: 0,
                child_ticket: 0,
                errno_code: 0,
            },
            0,
        );
    }
    let code = match dir.fstatat_in(cbuf, noff, raw_len, st, st_flags) {
        Ok(()) => 0,
        Err(os::Errno { code }) => code,
    };
    if code != 0 {
        return (
            RawEntry {
                name_off: 0,
                name_len: 0,
                kind: init_kind,
                exclude: ExcludeKind::None,
                dsize: 0,
                asize: 0,
                dev: cur_dev,
                ino: 0,
                nlink: 1,
                mtime: 0,
                read_err: true,
                flags_extra: 0,
                errno_code: code,
                child_ticket: 0,
            },
            0,
        );
    }
    let k = mode_to_kind(sys::stat_mode(st));
    let fl: u32 = if os::target_os() == 1 {
        sys::stat_flags(st)
    } else {
        0
    };
    let extra: u16 = if os::target_os() == 1 {
        darwin_stat_extra_flags(fl)
    } else {
        0
    };
    (
        RawEntry {
            name_off: 0,
            name_len: 0,
            kind: k,
            exclude: ExcludeKind::None,
            dsize: stat_disk_bytes(st),
            asize: if matches!(k, EntryKind::Dir) {
                0
            } else {
                stat_apparent_bytes(st)
            },
            dev: sys::stat_dev(st),
            ino: sys::stat_ino(st),
            nlink: if matches!(k, EntryKind::Dir) {
                1
            } else {
                clamp_nlink_u32(sys::stat_nlink(st))
            },
            mtime: if want_mtime {
                sys::stat_mtime_sec(st)
            } else {
                0
            },
            read_err: false,
            flags_extra: extra,
            child_ticket: 0,
            errno_code: 0,
        },
        fl,
    )
}

#[inline]
pub fn finish_scanned_entry<S: WalkSink>(
    opts: &ScanOpts,
    dir: &os::DirFd,
    job: &heme_walk::DirJob,
    root_dev: usize,
    cur_dev: usize,
    has_excludes: bool,
    rel_off: usize,
    full_len: usize,
    noff: usize,
    raw_len: usize,
    take_len: usize,
    cur_ord: u32,
    known_type: bool,
    st_fl: u32,
    via_symlink: bool,
    we: &mut RawEntry,
    dir_reg_files: &mut usize,
    dir_bytes: &mut usize,
    ws: &mut WorkerScratch,
    sink: &mut S,
) {
    // The exclusions that need either the entry's stat or its directory: a cache directory and a
    // cycle are decided here, from the stat every entry already gets, so both are skipped before
    // they are counted or descended into.
    if matches!(we.exclude, ExcludeKind::None) && !we.read_err {
        let post_ex = if !known_type && has_excludes && {
            let cbuf = &ws.dent_buf;
            heme_walk::excluded_bytes(
                &opts.excludes,
                &job.path_cstr[rel_off..full_len],
                &cbuf[noff..noff + take_len],
                if matches!(we.kind, EntryKind::Dir) {
                    heme_walk::EntryKind::Dir
                } else {
                    heme_walk::EntryKind::File
                },
                &mut ws.excl_scratch,
            )
        } {
            ExcludeKind::Pattern
        } else if os::target_os() == 1 && is_darwin_firmlink(st_fl, opts.one_file_system) {
            ExcludeKind::Firmlink
        } else if is_other_fs(opts.one_file_system, we.dev, root_dev) {
            ExcludeKind::OtherFs
        } else if opts.exclude_kernfs && matches!(we.kind, EntryKind::Dir) && {
            let cbuf = &ws.dent_buf;
            check_child_kernfs(
                dir,
                job,
                cbuf,
                noff,
                raw_len,
                cur_dev,
                we.dev,
                opts.kern_dev,
            )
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
        if opts.exclude_caches
            && matches!(we.exclude, ExcludeKind::None)
            && matches!(we.kind, EntryKind::Dir)
            && {
                let cbuf = &ws.dent_buf;
                child_is_cache_dir(dir, cbuf, noff, raw_len)
            }
        {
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
    if matches!(we.exclude, ExcludeKind::None)
        && matches!(we.kind, EntryKind::Dir)
        && !we.read_err
        && we.ino != 0
        && job.ancestor_has(we.dev as u64, we.ino as u64)
    {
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
    let mut follow_child = false;
    if opts.deref
        && matches!(we.exclude, ExcludeKind::None)
        && matches!(we.kind, EntryKind::Dir)
        && !we.read_err
    {
        follow_child = via_symlink || !known_type;
        let dup = if opts.count_links {
            job.ancestor_has(we.dev as u64, we.ino as u64)
        } else if we.ino != 0 {
            ws.deref_seen.take(we.dev, we.ino)
        } else {
            job.ancestor_has(we.dev as u64, we.ino as u64)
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
    let sink_idx = {
        let cbuf = &ws.dent_buf;
        sink.on_entry(job, cur_ord, &cbuf[noff..noff + take_len], true, *we)
    };
    if matches!(we.kind, EntryKind::Dir) && matches!(we.exclude, ExcludeKind::None) && !we.read_err
    {
        let soff = ws.subdir_names.len() as u32;
        {
            let cbuf = &ws.dent_buf;
            ws.subdir_names
                .extend_from_slice(&cbuf[noff..noff + take_len]);
        }
        ws.subdirs.push(DiscoveredSubdir {
            entry_ord: cur_ord,
            sink_idx,
            dev: we.dev,
            pre_own_dsize: we.dsize,
            need_own_stat: false,
            name_off: soff,
            name_len: take_len as u16,
            follow_self: follow_child,
            ino: we.ino,
        });
    }
}

pub fn ensure_fast_excl(opts: &ScanOpts, ws: &mut WorkerScratch) -> bool {
    if ws.fast_excl_state == 0 {
        match compile_fast_excludes(&opts.excludes[..]) {
            Some(rules) => {
                ws.fast_excl = rules;
                ws.fast_excl_state = 1;
            }
            None => {
                ws.fast_excl_state = 2;
            }
        }
    }
    ws.fast_excl_state == 1
}

#[inline]
pub fn stub_raw_entry(
    kind: EntryKind,
    exclude: ExcludeKind,
    dev: usize,
    read_err: bool,
    errno_code: i32,
) -> RawEntry {
    RawEntry {
        name_off: 0,
        name_len: 0,
        kind,
        exclude,
        dsize: 0,
        asize: 0,
        dev,
        ino: 0,
        nlink: 1,
        mtime: 0,
        read_err,
        flags_extra: 0,
        errno_code,
        child_ticket: 0,
    }
}

pub fn process_linux_dirent_chunk_fast<S: WalkSink>(
    one_fs: bool,
    has_fast_excl: bool,
    dir: &os::DirFd,
    job: &heme_walk::DirJob,
    root_dev: usize,
    cur_dev: usize,
    want_mtime: bool,
    start_at: usize,
    filled: usize,
    entry_ord: &mut u32,
    dir_reg_files: &mut usize,
    dir_bytes: &mut usize,
    ws: &mut WorkerScratch,
    sink: &mut S,
) -> Result<(), os::Errno> {
    if filled > ws.dent_buf.len() {
        return Err(os::Errno { code: os::EINVAL });
    }
    let v = &ws.dent_buf[0..filled];
    let fx = &ws.fast_excl[..];
    let mask: u32 = if want_mtime {
        os::STATX_LITE_MTIME
    } else {
        os::STATX_LITE
    };
    let bdir = dir.borrow_dir();
    let mut at = start_at;
    while at < filled {
        let de = match decode_linux_dirent(v, at) {
            Some(d) => d,
            None => {
                return Err(os::Errno { code: os::EINVAL });
            }
        };
        at = de.next_at;
        let noff = de.name_off;
        let raw_len = de.name_len;
        if is_dot_name(v, noff, raw_len) {
            continue;
        }
        let cur_ord = *entry_ord;
        *entry_ord += 1;
        let dt = de.dtype;
        let take_len = clamp_leaf_len(v, noff, raw_len);
        let leaf = &v[noff..(noff + take_len)];
        if has_fast_excl && dt != 0 && fast_excl_matches(fx, leaf, dt == 4) {
            let _ = sink.on_entry(
                job,
                cur_ord,
                leaf,
                true,
                stub_raw_entry(dtype_to_kind(dt), ExcludeKind::Pattern, cur_dev, false, 0),
            );
            continue;
        }
        let code = match bdir.statx_in(&ws.dent_buf, noff, raw_len, STATX_FLAGS, mask, &mut ws.stx)
        {
            Ok(()) => 0,
            Err(os::Errno { code }) => code,
        };
        if code != 0 {
            let _ = sink.on_entry(
                job,
                cur_ord,
                leaf,
                true,
                stub_raw_entry(dtype_to_kind(dt), ExcludeKind::None, cur_dev, true, code),
            );
            continue;
        }
        let k = mode_to_kind(ws.stx.mode);
        let is_dir = matches!(k, EntryKind::Dir);
        let dev = stx_dev(ws.stx);
        let ino = ws.stx.ino;
        let excl = if has_fast_excl && dt == 0 && fast_excl_matches(fx, leaf, is_dir) {
            ExcludeKind::Pattern
        } else if one_fs && dev != root_dev {
            ExcludeKind::OtherFs
        } else if is_dir && ino != 0 && job.ancestor_has(dev as u64, ino as u64) {
            ExcludeKind::Cycle
        } else {
            ExcludeKind::None
        };
        if !matches!(excl, ExcludeKind::None) {
            let _ = sink.on_entry(
                job,
                cur_ord,
                leaf,
                true,
                stub_raw_entry(k, excl, dev, false, 0),
            );
            continue;
        }
        let dsize = u64_blocks_to_disk_bytes(ws.stx.blocks);
        let asize: usize = if is_dir { 0 } else { ws.stx.size };
        if matches!(k, EntryKind::File) {
            *dir_reg_files += 1;
        }
        *dir_bytes = add_sat(*dir_bytes, dsize);
        let we = RawEntry {
            name_off: 0,
            name_len: 0,
            kind: k,
            exclude: ExcludeKind::None,
            dsize,
            asize,
            dev,
            ino,
            nlink: if is_dir || ws.stx.nlink == 0 {
                1
            } else {
                ws.stx.nlink
            },
            mtime: if want_mtime { ws.stx.mtime_sec } else { 0 },
            read_err: false,
            flags_extra: 0,
            child_ticket: 0,
            errno_code: 0,
        };
        let sink_idx = sink.on_entry(job, cur_ord, leaf, true, we);
        if is_dir {
            let soff = ws.subdir_names.len() as u32;
            ws.subdir_names.extend_from_slice(leaf);
            ws.subdirs.push(DiscoveredSubdir {
                entry_ord: cur_ord,
                sink_idx,
                dev,
                pre_own_dsize: dsize,
                need_own_stat: false,
                name_off: soff,
                name_len: take_len as u16,
                follow_self: false,
                ino,
            });
        }
    }
    Ok(())
}

pub fn process_dirent_chunk<S: WalkSink>(
    opts: &ScanOpts,
    dir: &os::DirFd,
    job: &heme_walk::DirJob,
    root_dev: usize,
    cur_dev: usize,
    want_mtime: bool,
    cur: &mut os::DirCursor,
    entry_ord: &mut u32,
    dir_reg_files: &mut usize,
    dir_bytes: &mut usize,
    ws: &mut WorkerScratch,
    sink: &mut S,
) -> Result<(), os::Errno> {
    let has_excludes = !opts.excludes.is_empty();
    let use_fast_excl = has_excludes && ensure_fast_excl(opts, ws);
    if os::target_os() == 0
        && !opts.deref
        && !opts.exclude_caches
        && !opts.exclude_kernfs
        && !opts.force_dt_unknown
        && (!has_excludes || use_fast_excl)
    {
        let filled = cur.chunk_bytes();
        process_linux_dirent_chunk_fast(
            opts.one_file_system,
            use_fast_excl,
            dir,
            job,
            root_dev,
            cur_dev,
            want_mtime,
            0,
            filled,
            entry_ord,
            dir_reg_files,
            dir_bytes,
            ws,
            sink,
        )?;
        return Ok(());
    }
    let rel_off = job.rel_off as usize;
    let full_len = job.full_len();
    let is_lin_pri = os::target_os() == 0;
    let lin_filled: usize = if is_lin_pri { cur.chunk_bytes() } else { 0 };
    if is_lin_pri && lin_filled > ws.dent_buf.len() {
        return Err(os::Errno { code: os::EINVAL });
    }
    let mut lin_at = 0;
    loop {
        let (noff, raw_len, raw_dt) = if is_lin_pri {
            if lin_at >= lin_filled {
                break;
            }
            let lv = &ws.dent_buf[0..lin_filled];
            let de = match decode_linux_dirent(lv, lin_at) {
                Some(d) => d,
                None => {
                    return Err(os::Errno { code: os::EINVAL });
                }
            };
            lin_at = de.next_at;
            if is_dot_name(lv, de.name_off, de.name_len) {
                continue;
            }
            (de.name_off, de.name_len, de.dtype)
        } else {
            let Some(d) = cur.next_in_chunk(&ws.dent_buf)? else {
                break;
            };
            (d.name_off, d.name_len, d.dtype)
        };
        let cur_ord = *entry_ord;
        *entry_ord += 1;
        let dt: u8 = if opts.force_dt_unknown { 0 } else { raw_dt };
        let known_type = dt != 0;
        let init_kind = dtype_to_kind(dt);
        let take_len = {
            let cbuf = &ws.dent_buf;
            let raw_full = &cbuf[noff..noff + raw_len];
            if raw_len <= 65534 {
                raw_len
            } else if std::str::from_utf8(raw_full).is_ok() {
                clamp_utf8_prefix(raw_full, 65534)
            } else {
                65534
            }
        };
        let pre_excl = {
            let cbuf = &ws.dent_buf;
            let leaf_view = &cbuf[noff..noff + take_len];
            if has_excludes
                && known_type
                && (if use_fast_excl {
                    fast_excl_matches(
                        &ws.fast_excl[..],
                        leaf_view,
                        matches!(init_kind, EntryKind::Dir),
                    )
                } else {
                    heme_walk::excluded_bytes(
                        &opts.excludes,
                        &job.path_cstr[rel_off..full_len],
                        leaf_view,
                        if matches!(init_kind, EntryKind::Dir) {
                            heme_walk::EntryKind::Dir
                        } else {
                            heme_walk::EntryKind::File
                        },
                        &mut ws.excl_scratch,
                    )
                })
            {
                ExcludeKind::Pattern
            } else {
                ExcludeKind::None
            }
        };
        let mut st_fl: u32 = 0;
        let mut we = RawEntry {
            name_off: 0,
            name_len: 0,
            kind: init_kind,
            exclude: pre_excl,
            dsize: 0,
            asize: 0,
            dev: cur_dev,
            ino: 0,
            nlink: 1,
            mtime: 0,
            read_err: false,
            flags_extra: 0,
            child_ticket: 0,
            errno_code: 0,
        };
        if matches!(pre_excl, ExcludeKind::None) {
            // Every entry is statted here, directories included: the stat of a mount point names
            // the mounted root, which is the identity the ancestor guard needs to skip a bind
            // mount of the scan root inside itself before it is counted.
            let (st_we, fl) = stat_dirent_raw(
                dir,
                &ws.dent_buf,
                noff,
                raw_len,
                init_kind,
                cur_dev,
                want_mtime,
                opts.deref,
                &mut ws.stx,
                &mut ws.st,
            );
            we = st_we;
            st_fl = fl;
        }
        finish_scanned_entry(
            opts,
            dir,
            job,
            root_dev,
            cur_dev,
            has_excludes,
            rel_off,
            full_len,
            noff,
            raw_len,
            take_len,
            cur_ord,
            known_type,
            st_fl,
            known_type && dt == 10,
            &mut we,
            dir_reg_files,
            dir_bytes,
            ws,
            sink,
        );
    }
    Ok(())
}

pub fn process_darwin_bulk_chunk<S: WalkSink>(
    opts: &ScanOpts,
    dir: &os::DirFd,
    job: &heme_walk::DirJob,
    root_dev: usize,
    cur_dev: usize,
    want_mtime: bool,
    count: usize,
    entry_ord: &mut u32,
    dir_reg_files: &mut usize,
    dir_bytes: &mut usize,
    ws: &mut WorkerScratch,
    sink: &mut S,
) -> Result<(), os::Errno> {
    let has_excludes = !opts.excludes.is_empty();
    let rel_off = job.rel_off as usize;
    let full_len = job.full_len();
    let req_file = heme_walk::DARWIN_FILE_ATTRS_REQUIRED;
    let mut rec_at: usize = 0;
    for _ in 0..count {
        let parsed = {
            let cbuf = &ws.dent_buf;
            heme_walk::bulk_decode_rec(&cbuf[..], rec_at, cur_dev as u64)
        };
        match parsed {
            heme_walk::BulkRec::Truncated => {
                return Err(os::Errno { code: os::EINVAL });
            }
            heme_walk::BulkRec::DotSkip { rec_end } => {
                rec_at = rec_end;
            }
            heme_walk::BulkRec::Malformed { rec_end } => {
                sink.on_dirent_err(job, os::EINVAL);
                rec_at = rec_end;
            }
            heme_walk::BulkRec::Entry { rec_end, entry } => {
                let (noff, raw_len) = (entry.noff, entry.raw_len);
                let (entry_err, ret_cmn, ret_file) =
                    (entry.entry_err, entry.ret_cmn, entry.ret_file);
                let (st_fl, mnt_status) = (entry.st_flags, entry.mnt_status);
                let (nlink, mtime_sec) = (entry.nlink, entry.mtime_sec);
                let (dsize, asize, dev) = (
                    entry.dsize as usize,
                    entry.asize as usize,
                    entry.dev as usize,
                );
                let ino = entry.ino.map(|ino| ino as usize);
                let objtype = entry.objtype.unwrap_or(0);
                rec_at = rec_end;
                let cur_ord = *entry_ord;
                *entry_ord += 1;
                let take_len = {
                    let cbuf = &ws.dent_buf;
                    let raw_full = &cbuf[noff..noff + raw_len];
                    if raw_len <= 65534 {
                        raw_len
                    } else if std::str::from_utf8(raw_full).is_ok() {
                        clamp_utf8_prefix(raw_full, 65534)
                    } else {
                        65534
                    }
                };
                let known_type = objtype != 0;
                let init_kind = entry_kind_of_file_kind(heme_walk::darwin_objtype_kind(objtype));
                // A file's and a symlink's sizes are the record's `ATTR_FILE_DATALENGTH`; a
                // record that leaves it out would report 0 B, so it is a stat instead.
                let size_kind =
                    matches!(init_kind, EntryKind::File) || matches!(init_kind, EntryKind::Symlink);
                let has_req_attrs =
                    ino.is_some() && (!size_kind || (ret_file & req_file) == req_file);
                let has_mtime = (ret_cmn & heme_walk::DARWIN_ATTR_CMN_MODTIME) != 0;
                let pre_excl = {
                    let cbuf = &ws.dent_buf;
                    let leaf_view = &cbuf[noff..noff + take_len];
                    if has_excludes
                        && known_type
                        && heme_walk::excluded_bytes(
                            &opts.excludes,
                            &job.path_cstr[rel_off..full_len],
                            leaf_view,
                            if matches!(init_kind, EntryKind::Dir) {
                                heme_walk::EntryKind::Dir
                            } else {
                                heme_walk::EntryKind::File
                            },
                            &mut ws.excl_scratch,
                        )
                    {
                        ExcludeKind::Pattern
                    } else {
                        ExcludeKind::None
                    }
                };
                let mut final_fl = st_fl;
                let mut we = if !matches!(pre_excl, ExcludeKind::None) {
                    RawEntry {
                        name_off: 0,
                        name_len: 0,
                        kind: init_kind,
                        exclude: pre_excl,
                        dsize: 0,
                        asize: 0,
                        dev: cur_dev,
                        ino: 0,
                        nlink: 1,
                        mtime: 0,
                        read_err: false,
                        flags_extra: 0,
                        child_ticket: 0,
                        errno_code: 0,
                    }
                } else if entry_err != 0
                    || !known_type
                    || !has_req_attrs
                    || (want_mtime && !has_mtime)
                    || (matches!(init_kind, EntryKind::Dir)
                        && (mnt_status != 0 || (st_fl & DARWIN_SF_FIRMLINK) != 0))
                {
                    // The kernel could not describe this entry, or left out an attribute the
                    // scanner reads: one `fstatat` answers exactly what the cursor path answers,
                    // so the entry is never reported as 0 B or dropped as `Other`.
                    let (st_we, fl) = stat_dirent_raw(
                        dir,
                        &ws.dent_buf,
                        noff,
                        raw_len,
                        init_kind,
                        cur_dev,
                        want_mtime,
                        opts.deref,
                        &mut ws.stx,
                        &mut ws.st,
                    );
                    final_fl = fl | (st_fl & DARWIN_SF_FIRMLINK);
                    st_we
                } else if is_darwin_firmlink(st_fl, opts.one_file_system) {
                    RawEntry {
                        name_off: 0,
                        name_len: 0,
                        kind: init_kind,
                        exclude: ExcludeKind::Firmlink,
                        dsize: 0,
                        asize: 0,
                        dev: cur_dev,
                        ino: 0,
                        nlink: 1,
                        mtime: 0,
                        read_err: false,
                        flags_extra: 0,
                        child_ticket: 0,
                        errno_code: 0,
                    }
                } else {
                    RawEntry {
                        name_off: 0,
                        name_len: 0,
                        kind: init_kind,
                        exclude: ExcludeKind::None,
                        dsize,
                        asize: if matches!(init_kind, EntryKind::Dir) {
                            0
                        } else {
                            asize
                        },
                        dev,
                        ino: ino.unwrap_or(0),
                        nlink: if matches!(init_kind, EntryKind::Dir) {
                            1
                        } else {
                            nlink
                        },
                        mtime: if want_mtime { mtime_sec } else { 0 },
                        read_err: false,
                        flags_extra: darwin_stat_extra_flags(st_fl),
                        child_ticket: 0,
                        errno_code: 0,
                    }
                };
                finish_scanned_entry(
                    opts,
                    dir,
                    job,
                    root_dev,
                    cur_dev,
                    has_excludes,
                    rel_off,
                    full_len,
                    noff,
                    raw_len,
                    take_len,
                    cur_ord,
                    known_type,
                    final_fl,
                    matches!(init_kind, EntryKind::Symlink),
                    &mut we,
                    dir_reg_files,
                    dir_bytes,
                    ws,
                    sink,
                );
            }
        }
    }
    Ok(())
}
