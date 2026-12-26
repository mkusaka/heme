//! Unified parallel descriptor-relative (`DirFd` + `DirCursor` / Darwin `getattrlistbulk` + `DirPinPool` + `walk.StealWorker`)
//! filesystem scanner with `trait WalkSink`, `WorkerScratch`, and slow-scan stderr progress.
use crate::*;

mod entries;
mod tree;
mod walk;

pub use entries::*;
pub use tree::*;
pub use walk::*;

pub const STAT_FLAGS: i32 = if os::target_os() == 1 {
    os::AT_SYMLINK_NOFOLLOW | os::AT_REALDEV
} else {
    os::AT_SYMLINK_NOFOLLOW
};

pub const STATX_FLAGS: i32 = os::AT_SYMLINK_NOFOLLOW | os::AT_STATX_DONT_SYNC;

pub const DENT_BUF_BYTES: usize = 32768;

pub const DARWIN_UF_COMPRESSED: u32 = 0x0000_0020;

pub const DARWIN_SF_FIRMLINK: u32 = 0x0080_0000;

pub const DARWIN_SF_DATALESS: u32 = 0x4000_0000;

pub const CACHEDIR_SIG: &str = "Signature: 8a477f597d28d172789f06886806bc55";

pub const SLOW_SCAN_INTERVAL_NS: usize = 2_000_000_000;

/// The Darwin bulk request and its record decoder are `walk`'s (one source of truth for Apple's
/// record layout); this scanner only maps their neutral result onto its own tree model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawEntry {
    pub name_off: u32,
    pub name_len: u16,
    pub kind: EntryKind,
    pub exclude: ExcludeKind,
    pub dsize: usize,
    pub asize: usize,
    pub dev: usize,
    pub ino: usize,
    pub nlink: u32,
    pub mtime: i64,
    pub read_err: bool,
    pub flags_extra: u16,
    pub child_ticket: u32,
    pub errno_code: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawDirMeta {
    pub own_dsize: usize,
    pub own_asize: usize,
    pub dev: usize,
    pub mtime: i64,
    pub read_err: bool,
    pub flags_extra: u16,
    pub has_own: bool,
    pub errno_code: i32,
    pub ino: usize,
}

#[derive(Clone, Debug)]
pub struct ScanOpts {
    pub one_file_system: bool,
    pub exclude_caches: bool,
    pub exclude_kernfs: bool,
    pub threads: usize,
    pub excludes: Vec<heme_walk::Glob>,
    pub force_dt_unknown: bool,
    pub show_progress: bool,
    pub kern_dev: Option<usize>,
    pub count_links: bool,
    pub deref: bool,
    pub deref_args: bool,
    /// Record every non-directory entry's `(dev, ino, node)` for cross-operand dedup.
    pub track_inodes: bool,
    /// Stat helpers one directory may fan out to while no sibling worker runs. The root-chain peel
    /// sets it to the plan's worker count and every forked worker sets it back to `1`, so one huge
    /// flat directory is statted on every core without oversubscribing a wide tree.
    pub stat_workers: usize,
}

impl Default for ScanOpts {
    fn default() -> ScanOpts {
        ScanOpts {
            one_file_system: false,
            exclude_caches: false,
            exclude_kernfs: false,
            threads: 0,
            excludes: Vec::new(),
            force_dt_unknown: false,
            show_progress: false,
            kern_dev: None,
            count_links: false,
            deref: false,
            deref_args: false,
            track_inodes: false,
            stat_workers: 1,
        }
    }
}

/// Worker count for one scan. `-L` walks serially so the per-worker ancestor/visited guard sees
/// the whole walk; the CLI plan and the TUI plan both resolve through this one rule.
pub fn scan_threads(opts: &ScanOpts) -> usize {
    if opts.deref { 1 } else { opts.threads }
}

/// The plan of one scan, from the processor count this process keeps.
pub fn fd_plan(threads: usize, reserve: u64) -> heme_walk::FdPlan {
    let nofile = heme_walk::os::nofile_soft_limit();
    heme_walk::compute_fd_plan_for_reserved(threads, os::cpu_count(), nofile, reserve)
}

impl ScanOpts {
    pub fn clone_opts(&self) -> ScanOpts {
        ScanOpts {
            one_file_system: self.one_file_system,
            exclude_caches: self.exclude_caches,
            exclude_kernfs: self.exclude_kernfs,
            threads: self.threads,
            excludes: self.excludes.clone(),
            force_dt_unknown: self.force_dt_unknown,
            show_progress: self.show_progress,
            kern_dev: self.kern_dev,
            count_links: self.count_links,
            deref: self.deref,
            deref_args: self.deref_args,
            track_inodes: self.track_inodes,
            stat_workers: self.stat_workers,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScanStats {
    pub files: usize,
    pub symlinks: usize,
    pub dirs: usize,
    pub errors: usize,
    pub excluded: usize,
    pub elapsed_ms: usize,
    pub done: bool,
}

#[inline]
pub fn mode_to_kind(mode: u16) -> EntryKind {
    let ft = mode & 0xF000;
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
pub fn entry_kind_of_file_kind(kind: sys::FileKind) -> EntryKind {
    match kind {
        sys::FileKind::File => EntryKind::File,
        sys::FileKind::Dir => EntryKind::Dir,
        sys::FileKind::Symlink => EntryKind::Symlink,
        sys::FileKind::Other => EntryKind::Other,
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

pub fn is_darwin_firmlink(st_flags: u32, one_file_system: bool) -> bool {
    one_file_system && (st_flags & DARWIN_SF_FIRMLINK) != 0
}

#[inline]
pub fn is_other_fs(one_file_system: bool, entry_dev: usize, root_dev: usize) -> bool {
    one_file_system && entry_dev != root_dev
}

#[inline]
pub fn u64_blocks_to_disk_bytes(bu: usize) -> usize {
    if bu > usize::MAX / 512 {
        usize::MAX
    } else {
        bu * 512
    }
}

pub fn blocks_to_disk_bytes(b: i64) -> usize {
    if b <= 0 {
        0
    } else {
        u64_blocks_to_disk_bytes(b as usize)
    }
}

pub fn stat_disk_bytes(st: &sys::CStat) -> usize {
    blocks_to_disk_bytes(sys::stat_blocks(st))
}

pub fn stat_apparent_bytes(st: &sys::CStat) -> usize {
    let sz = sys::stat_size(st);
    if sz > 0 { sz as usize } else { 0 }
}

pub fn clamp_nlink_u32(nl: usize) -> u32 {
    if nl == 0 {
        1
    } else if nl > 0xFFFF_FFFF {
        0xFFFF_FFFF
    } else {
        nl as u32
    }
}

pub fn stat_extra_flags(st: &sys::CStat) -> u16 {
    if os::target_os() == 1 {
        darwin_stat_extra_flags(sys::stat_flags(st))
    } else {
        0
    }
}

pub fn job_path_str(job: &heme_walk::DirJob) -> String {
    bytes_to_str_lossy(&job.path_cstr, 0, job.full_len())
}

pub fn job_child_path_str(job: &heme_walk::DirJob, raw_leaf: &[u8]) -> String {
    let plen = job.full_len();
    if raw_leaf.is_empty() {
        return bytes_to_str_lossy(&job.path_cstr, 0, plen);
    }
    let mut out = Vec::with_capacity(plen + raw_leaf.len() + 1);
    if plen > 0 {
        out.extend_from_slice(&job.path_cstr[0..plen]);
    }
    push_path_sep_if_needed(&mut out);
    out.extend_from_slice(raw_leaf);
    bytes_to_str_lossy(&out, 0, out.len())
}

pub fn has_trailing_slash_bytes(raw: &[u8]) -> bool {
    raw.len() > 1 && raw.ends_with(b"/")
}

/// `raw` without the separators at its end. A root keeps one.
pub fn clean_root_bytes(raw: &[u8]) -> Vec<u8> {
    let mut end = raw.len();
    while end > 1 && raw[end - 1] == b'/' {
        end -= 1;
    }
    raw[..end].to_vec()
}

pub fn is_exact_dev_bytes(raw: &[u8]) -> bool {
    let mut i: usize = 0;
    while i < raw.len() && raw[i] == b'/' {
        i += 1;
    }
    if i == 0 {
        return false;
    }
    let mut end = raw.len();
    while end > i && raw[end - 1] == b'/' {
        end -= 1;
    }
    end - i == 3 && raw[i] == b'd' && raw[i + 1] == b'e' && raw[i + 2] == b'v'
}

pub fn is_dev_child_of_root(job: &heme_walk::DirJob, leaf: &[u8]) -> bool {
    let plen = job.full_len();
    if plen == 0 || leaf.len() != 3 || leaf[0] != b'd' || leaf[1] != b'e' || leaf[2] != b'v' {
        return false;
    }
    for i in 0..plen {
        if job.path_cstr[i] != b'/' {
            return false;
        }
    }
    true
}

pub fn probe_dev_fs_dev() -> Option<usize> {
    let mut stx = os::zero_statx();
    let mut dev_of = |path: &[u8]| -> Result<usize, os::Errno> {
        let dir = os::DirFd::open_dir_nofollow_bytes(path)?;
        Ok(stat_open_dir(&dir, &mut stx, false)?.dev)
    };
    let (root, dev) = (dev_of(b"/").ok()?, dev_of(b"/dev").ok()?);
    (dev != root).then_some(dev)
}

pub fn stat_open_dir(
    dir: &os::DirFd,
    stx: &mut os::StatxBuf,
    want_mtime: bool,
) -> Result<RawDirMeta, os::Errno> {
    if os::target_os() == 0 {
        let mtime = if want_mtime { os::STATX_MTIME } else { 0 };
        dir.statx_self(os::STATX_BLOCKS | mtime, stx)?;
        return Ok(RawDirMeta {
            own_dsize: u64_blocks_to_disk_bytes(stx.blocks),
            own_asize: 0,
            dev: stx.dev(),
            mtime: if want_mtime { stx.mtime_sec } else { 0 },
            read_err: false,
            has_own: true,
            ino: stx.ino,
            flags_extra: 0,
            errno_code: 0,
        });
    }
    // Only by name does macOS give the real device behind a firmlink. That needs search permission,
    // which the directory itself may not give.
    let st = match dir.fstatat_bytes(b".", STAT_FLAGS) {
        Err(os::Errno { code: os::EACCES }) => dir.cstat()?,
        done => done?,
    };
    Ok(RawDirMeta {
        own_dsize: stat_disk_bytes(&st),
        own_asize: 0,
        dev: sys::stat_dev(&st),
        mtime: sys::stat_mtime_sec(&st),
        read_err: false,
        flags_extra: darwin_stat_extra_flags(sys::stat_flags(&st)),
        has_own: true,
        ino: sys::stat_ino(&st),
        errno_code: 0,
    })
}

/// Same-parent lstat with optional follow, so -L resolves a symlink operand to its target.
pub fn follow_stat_flags() -> i32 {
    if os::target_os() == 1 {
        os::AT_REALDEV
    } else {
        0
    }
}

/// Stats a path of any length. One that is too long for the kernel is taken from its parent.
pub fn lstat_via_parent_bytes_follow(raw_path: &[u8], follow: bool) -> Result<sys::CStat, i32> {
    let flags = if follow {
        follow_stat_flags()
    } else {
        STAT_FLAGS
    };
    if raw_path.is_empty() {
        return Err(os::ENOENT);
    }
    let via_parent = || {
        let (parent, leaf) = match memchr::memrchr(b'/', raw_path) {
            None => (&b"."[..], raw_path),
            Some(at) => (&raw_path[..at.max(1)], &raw_path[at + 1..]),
        };
        os::DirFd::open_dir_bytes(parent)?.fstatat_bytes(leaf, flags)
    };
    let done = match os::stat_path(raw_path, flags) {
        Err(os::Errno {
            code: os::ENAMETOOLONG,
        }) => via_parent(),
        done => done,
    };
    done.map_err(|e| e.code)
}

pub fn lstat_via_parent_bytes(raw_path: &[u8]) -> Result<sys::CStat, i32> {
    lstat_via_parent_bytes_follow(raw_path, false)
}

/// Cheap `(dev, ino, kind)` for an operand, used to skip a root already walked inside an
/// earlier operand without opening or scanning it twice. With `-L` or `-H` the stat follows a
/// symlink operand, so `bdu -H link real` sees the shared target directory inode.
pub fn probe_root_ident(raw: &[u8], follow: bool) -> (usize, usize, EntryKind) {
    let clean = clean_root_bytes(raw);
    match lstat_via_parent_bytes_follow(&clean[..], follow) {
        Ok(st) => (
            sys::stat_dev(&st),
            sys::stat_ino(&st),
            mode_to_kind(sys::stat_mode(&st)),
        ),
        Err(_) => (0, 0, EntryKind::Other),
    }
}

pub fn failed_dir_meta_from_cstat(
    opts: &ScanOpts,
    st: &sys::CStat,
    root_dev: usize,
    err_code: i32,
) -> RawDirMeta {
    let one_fs = opts.one_file_system;
    let dev = sys::stat_dev(st);
    if mode_to_kind(sys::stat_mode(st)) != EntryKind::Dir
        || is_darwin_firmlink(sys::stat_flags(st), one_fs)
        || is_other_fs(one_fs, dev, root_dev)
    {
        return unknown_dir(root_dev, err_code);
    }
    RawDirMeta {
        own_dsize: stat_disk_bytes(st),
        dev,
        mtime: sys::stat_mtime_sec(st),
        flags_extra: stat_extra_flags(st),
        has_own: true,
        ino: sys::stat_ino(st),
        ..unknown_dir(root_dev, err_code)
    }
}

/// Opens the directory of `active`: in its parent while that is open, else by its path. On an error
/// the metadata says what is known about the directory without opening it.
pub fn open_active_job(
    opts: &ScanOpts,
    active: heme_walk::ActiveDirJob,
    root_dev: usize,
    pins: &mut os::DirPinPool,
    st: &mut sys::CStat,
) -> (heme_walk::DirJob, Result<os::DirFd, RawDirMeta>) {
    let heme_walk::ActiveDirJob {
        mut job,
        parent_dir,
    } = active;
    let (loff, nlen) = (job.leaf_off as usize, job.leaf_len());
    // The name in the parent, unless the process has no descriptor left with the parent open.
    let mut open_in = |parent: &os::DirFd, job: &heme_walk::DirJob, follow| {
        let opened = if follow {
            parent.open_dir_at_in(&job.path_cstr, loff, nlen)
        } else {
            parent.open_dir_at_nofollow_in(&job.path_cstr, loff, nlen)
        };
        match opened {
            Ok(dir) => Some(Ok(dir)),
            Err(os::Errno { code: os::EMFILE }) => None,
            Err(os::Errno { code }) => {
                let known = job.need_own_stat
                    && parent
                        .fstatat_in(&job.path_cstr, loff, nlen, st, STAT_FLAGS)
                        .is_ok();
                let known = known.then_some(&*st);
                Some(Err(failed_job_meta(opts, job, known, root_dev, code)))
            }
        }
    };
    if let Some(parent) = parent_dir
        && let Some(done) = open_in(&parent, &job, job.follow_self)
    {
        return (job, done);
    }
    if let Some(pin) = job.parent_pin.take() {
        // A symlinked directory has to be opened through its link, so its pinned parent is only
        // released.
        let done = match pins.get(pin) {
            Ok(parent) if !job.follow_self => open_in(parent, &job, false),
            Err(e) if !job.follow_self => {
                Some(Err(failed_job_meta(opts, &job, None, root_dev, e.0)))
            }
            _ => None,
        };
        pins.release(pin);
        if let Some(done) = done {
            return (job, done);
        }
    }
    let path = job.full_path();
    let opened = os::DirFd::open_path_bytes(path, job.follow_self);
    let done = opened.map_err(|e| {
        let known = if job.need_own_stat {
            lstat_via_parent_bytes(path).ok()
        } else {
            None
        };
        failed_job_meta(opts, &job, known.as_ref(), root_dev, e.0)
    });
    (job, done)
}

/// What is known about the directory of `job`, which did not open. `st` is its own metadata.
fn failed_job_meta(
    opts: &ScanOpts,
    job: &heme_walk::DirJob,
    st: Option<&sys::CStat>,
    root_dev: usize,
    code: i32,
) -> RawDirMeta {
    match st {
        _ if !job.need_own_stat => RawDirMeta {
            own_dsize: job.pre_own_dsize as usize,
            dev: job.known_dev as usize,
            ino: job.known_ino as usize,
            ..unknown_dir(root_dev, code)
        },
        Some(st) => failed_dir_meta_from_cstat(opts, st, root_dev, code),
        None => unknown_dir(root_dev, code),
    }
}

/// The metadata of a directory about which nothing is known but the error.
fn unknown_dir(root_dev: usize, code: i32) -> RawDirMeta {
    RawDirMeta {
        own_dsize: 0,
        own_asize: 0,
        dev: root_dev,
        mtime: 0,
        read_err: true,
        errno_code: code,
        flags_extra: 0,
        has_own: false,
        ino: 0,
    }
}

#[derive(Debug)]
pub struct RootProbe {
    pub clean: String,
    pub clean_raw: Vec<u8>,
    pub kern_dev: Option<usize>,
    pub follow_root: bool,
    pub can_open_dir: bool,
    pub root_is_kernfs: bool,
    pub root_is_cache: bool,
    pub root_err: bool,
    pub root_errno: i32,
    pub root_kind: EntryKind,
    pub own_d: usize,
    pub own_a: usize,
    pub mtime: i64,
    pub root_dev: usize,
    pub extra: u16,
    pub root_ino: usize,
}

/// Zero-cost hook invoked strictly after active-path recording and before each directory `openat`.
pub trait OpenHook: Sync {
    fn before_open(&self, path: &[u8]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoOpenHook {}

impl OpenHook for NoOpenHook {
    fn before_open(&self, path: &[u8]) {
        let _ = self;
        let _ = path;
    }
}

/// Pure sink notified on each 0-FD timed progress heartbeat on the waiting thread.
pub trait ProgressSink {
    fn emit_line(&mut self, msg: &[u8], fired_ns: usize);
}

/// No-op pure progress sink used as the type argument when `ProgressOut` writes to stderr.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoProgressSink {}

impl ProgressSink for NoProgressSink {
    fn emit_line(&mut self, msg: &[u8], fired_ns: usize) {
        let _ = self;
        let _ = msg;
        let _ = fired_ns;
    }
}

/// Where heartbeats go: to standard error, or to a sink.
pub enum ProgressOut<P> {
    Stderr,
    #[cfg_attr(not(test), expect(dead_code, reason = "only tests use it"))]
    Sink {
        sink: P,
    },
}

impl<P: ProgressSink> ProgressOut<P> {
    pub fn emit(&mut self, msg: &[u8], fired_ns: usize) {
        match self {
            ProgressOut::Stderr => os::write_stderr(msg),
            ProgressOut::Sink { sink } => sink.emit_line(msg, fired_ns),
        }
    }
}

pub fn probe_root_bytes_with_hook<H: OpenHook>(
    raw_root: &[u8],
    opts: &ScanOpts,
    want_mtime: bool,
    hook: &H,
) -> RootProbe {
    let has_trail = has_trailing_slash_bytes(raw_root);
    let follow_root = has_trail || opts.deref || opts.deref_args;
    let clean_raw = clean_root_bytes(raw_root);
    let clean = bytes_to_str_lossy(&clean_raw, 0, clean_raw.len());
    let kern_dev: Option<usize> = if opts.exclude_kernfs {
        probe_dev_fs_dev()
    } else {
        None
    };
    let mut can_open_dir = false;
    let mut root_is_kernfs = false;
    let mut root_is_cache = false;
    let mut open_errno: i32 = 0;
    let mut stat_errno: i32 = 0;
    let mut stx = os::zero_statx();
    let mut root_meta_opt: Option<RawDirMeta> = None;
    let mut root_kind = EntryKind::Dir;
    let mut root_ino: usize = 0;
    hook.before_open(if follow_root {
        raw_root
    } else {
        &clean_raw[..]
    });
    let opened = if follow_root {
        os::DirFd::open_dir_bytes(raw_root)
    } else {
        os::DirFd::open_dir_nofollow_bytes(&clean_raw)
    };
    match opened {
        Ok(rdir) => {
            can_open_dir = true;
            match stat_open_dir(&rdir, &mut stx, want_mtime) {
                Ok(rm) => {
                    root_ino = rm.ino;
                    root_meta_opt = Some(rm);
                }
                Err(e) => stat_errno = e.code,
            }
            root_is_kernfs = opts.exclude_kernfs
                && (rdir.is_linux_kernfs()
                    || is_exact_dev_bytes(&clean_raw)
                    || root_meta_opt.is_some_and(|rm| kern_dev == Some(rm.dev)));
            // `--exclude-caches` excludes a cache directory itself, so the scan root has to be
            // asked the same question the parent of every other directory asks.
            root_is_cache =
                opts.exclude_caches && root_meta_opt.is_some() && verify_cachedir_tag(&rdir);
        }
        Err(os::Errno { code }) => {
            open_errno = code;
            if has_trail && code != os::EACCES && code != os::EPERM {
                stat_errno = code;
            } else {
                match lstat_via_parent_bytes_follow(&clean_raw, follow_root) {
                    Ok(st) => {
                        root_kind = mode_to_kind(sys::stat_mode(&st));
                        root_ino = sys::stat_ino(&st);
                        root_meta_opt = Some(RawDirMeta {
                            own_dsize: stat_disk_bytes(&st),
                            own_asize: if root_kind == EntryKind::Dir {
                                0
                            } else {
                                stat_apparent_bytes(&st)
                            },
                            dev: sys::stat_dev(&st),
                            mtime: sys::stat_mtime_sec(&st),
                            read_err: false,
                            flags_extra: stat_extra_flags(&st),
                            has_own: true,
                            ino: root_ino,
                            errno_code: 0,
                        });
                    }
                    Err(p_code) => stat_errno = if p_code != 0 { p_code } else { code },
                }
            }
        }
    }
    let skipped_root = root_is_kernfs || root_is_cache;
    let (own_d, own_a, mtime, root_dev, extra, root_err) = match root_meta_opt {
        Some(rm) => (
            if skipped_root { 0 } else { rm.own_dsize },
            if skipped_root { 0 } else { rm.own_asize },
            rm.mtime,
            rm.dev,
            rm.flags_extra,
            false,
        ),
        None => (0, 0, 0, 0, 0, true),
    };
    let root_errno: i32 = if root_err {
        if stat_errno != 0 {
            stat_errno
        } else {
            os::ENOENT
        }
    } else if matches!(root_kind, EntryKind::Dir) && !skipped_root && !can_open_dir {
        if open_errno != 0 {
            open_errno
        } else {
            os::EACCES
        }
    } else {
        0
    };
    RootProbe {
        clean,
        clean_raw,
        kern_dev,
        follow_root,
        can_open_dir,
        root_is_kernfs,
        root_is_cache,
        root_err,
        root_errno,
        root_kind,
        own_d,
        own_a,
        mtime,
        root_dev,
        extra,
        root_ino,
    }
}

pub fn make_root_job_bytes(raw_root: &[u8], p: &RootProbe) -> heme_walk::DirJob {
    let mut pc = Vec::with_capacity(raw_root.len() + 1);
    if p.follow_root {
        pc.extend_from_slice(raw_root);
    } else {
        pc.extend_from_slice(&p.clean_raw[..]);
    }
    let end = pc.len() as u32;
    pc.push(0);
    heme_walk::DirJob {
        ticket: 0,
        parent_ticket: 0,
        entry_ord: 0,
        depth: 0,
        parent_pin: None,
        known_dev: p.root_dev as u64,
        pre_own_dsize: p.own_d as u64,
        path_cstr: pc,
        leaf_off: end,
        rel_off: end,
        need_own_stat: false,
        follow_self: p.follow_root,
        known_ino: p.root_ino as u64,
        ancestors: Vec::new(),
    }
}

pub fn format_slow_scan_line(
    active_path: &[u8],
    elapsed_secs: usize,
    files: usize,
    out: &mut Vec<u8>,
) {
    out.extend_from_slice(b"hdu: still scanning ");
    if active_path.is_empty() {
        out.push(b'.');
    } else {
        push_human_sanitized(active_path, 1024, out);
    }
    out.extend_from_slice(b" (");
    push_u64(out, elapsed_secs);
    out.extend_from_slice(b"s, ");
    push_u64(out, files);
    out.extend_from_slice(b" files)...\n");
}

pub const SLOW_SLOT_CAP: usize = 512;

pub const CLI_FD_RESERVE: u64 = 4;

pub const TUI_FD_RESERVE: u64 = 7;

#[derive(Debug)]
pub struct WorkerActiveSlot {
    pub path: Vec<u8>,
    pub entered_ns: usize,
    pub active: bool,
}

pub fn mk_worker_slot(prealloc: bool) -> sync::Mutex<WorkerActiveSlot> {
    sync::Mutex::new(WorkerActiveSlot {
        path: Vec::with_capacity(if prealloc { SLOW_SLOT_CAP } else { 0 }),
        entered_ns: 0,
        active: false,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlowCfg {
    pub enabled: bool,
    pub workers: usize,
    pub start_ns: usize,
    pub interval_ns: usize,
}

/// What the workers of a scan report about it: counters, and the path each one is on. Nothing is
/// allocated when `enabled` is false.
#[derive(Debug)]
pub struct SlowProgress {
    pub cfg: SlowCfg,
    pub next_report_ns: AtomicUsize,
    pub scanned_files: AtomicUsize,
    pub scanned_dirs: AtomicUsize,
    pub scanned_bytes: AtomicUsize,
    /// Set by a TUI quit or rescan: every worker stops before its next directory.
    pub cancelled: AtomicBool,
    /// Set while no scan runs: a TUI scan clears it at its start and its thread sets it at the end.
    pub finished: AtomicBool,
    pub slots: [sync::Mutex<WorkerActiveSlot>; heme_walk::MAX_WORKERS],
}

pub fn slow_slot(prog: &SlowProgress, idx: usize) -> &sync::Mutex<WorkerActiveSlot> {
    &prog.slots[idx]
}

impl SlowProgress {
    pub fn new(workers: usize, start_ns: usize, interval_ns: usize, enabled: bool) -> SlowProgress {
        let w = workers.min(heme_walk::MAX_WORKERS);
        SlowProgress {
            cfg: SlowCfg {
                enabled,
                workers: w,
                start_ns,
                interval_ns,
            },
            next_report_ns: AtomicUsize::new(start_ns + interval_ns),
            scanned_files: AtomicUsize::new(0),
            scanned_dirs: AtomicUsize::new(0),
            scanned_bytes: AtomicUsize::new(0),
            cancelled: AtomicBool::new(false),
            finished: AtomicBool::new(true),
            slots: std::array::from_fn(|i| mk_worker_slot(enabled && w > i)),
        }
    }
}

impl SlowProgress {
    /// Counts one finished directory holding `files` regular files and `bytes` disk bytes.
    pub fn add_dir(&self, files: usize, bytes: usize) {
        if self.cfg.enabled {
            if files > 0 {
                let _ = self.scanned_files.fetch_add(files, AtomicOrdering::Relaxed);
            }
            if bytes > 0 {
                let _ = self.scanned_bytes.fetch_add(bytes, AtomicOrdering::Relaxed);
            }
            let _ = self.scanned_dirs.fetch_add(1, AtomicOrdering::Relaxed);
        }
    }
}

impl SlowProgress {
    /// Live `(files, dirs, disk bytes)` counted so far by the running scan.
    pub fn live(&self) -> (usize, usize, usize) {
        (
            self.scanned_files.load(AtomicOrdering::Relaxed),
            self.scanned_dirs.load(AtomicOrdering::Relaxed),
            self.scanned_bytes.load(AtomicOrdering::Relaxed),
        )
    }
}

impl SlowProgress {
    /// Readies `prog` for a new scan starting at `start_ns`: counters, slots and both flags reset.
    pub fn restart(&mut self, start_ns: usize) {
        self.cfg.start_ns = start_ns;
        self.next_report_ns
            .store(start_ns + self.cfg.interval_ns, AtomicOrdering::Relaxed);
        self.scanned_files.store(0, AtomicOrdering::Relaxed);
        self.scanned_dirs.store(0, AtomicOrdering::Relaxed);
        self.scanned_bytes.store(0, AtomicOrdering::Relaxed);
        for i in 0..self.cfg.workers {
            self.clear_active(i);
        }
        self.cancelled.store(false, AtomicOrdering::Release);
        self.finished.store(false, AtomicOrdering::Release);
    }
}

impl SlowProgress {
    pub fn cancel(&self) {
        self.cancelled.store(true, AtomicOrdering::Release);
    }
}

impl SlowProgress {
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(AtomicOrdering::Relaxed)
    }
}

impl SlowProgress {
    pub fn finish(&self) {
        self.finished.store(true, AtomicOrdering::Release);
    }
}

impl SlowProgress {
    pub fn is_finished(&self) -> bool {
        self.finished.load(AtomicOrdering::Acquire)
    }
}

impl SlowProgress {
    pub fn set_active(&self, worker_idx: usize, raw_path: &[u8], now_ns: usize) {
        if !self.cfg.enabled || worker_idx >= self.cfg.workers {
            return;
        }
        slow_slot(self, worker_idx).with(|sl: &mut WorkerActiveSlot| {
            sl.path.clear();
            sl.path.extend_from_slice(raw_path);
            sl.entered_ns = now_ns;
            sl.active = true;
        });
    }
}

impl SlowProgress {
    pub fn clear_active(&self, worker_idx: usize) {
        if !self.cfg.enabled || worker_idx >= self.cfg.workers {
            return;
        }
        slow_slot(self, worker_idx).with(|sl: &mut WorkerActiveSlot| {
            sl.active = false;
            sl.entered_ns = 0;
            sl.path.clear();
        });
    }
}

impl SlowProgress {
    /// Copies the path of the oldest currently active worker (`min(entered_ns)`) into `chosen` using
    /// non-blocking `Mutex.try_with` (falling back to `.with` only if every active slot was briefly
    /// mid-update). Returns `Some(entered_ns)` or `None`.
    pub fn oldest_active(&self, chosen: &mut Vec<u8>) -> Option<usize> {
        chosen.clear();
        if !self.cfg.enabled {
            return None;
        }
        let mut has_best = false;
        let mut best_ns: usize = 0;
        let mut skipped = false;
        let n_slots = self.cfg.workers;
        for i in 0..n_slots {
            let got: Option<()> = slow_slot(self, i).try_with(|sl: &mut WorkerActiveSlot| {
                if sl.active && !sl.path.is_empty() && (!has_best || sl.entered_ns < best_ns) {
                    best_ns = sl.entered_ns;
                    has_best = true;
                    chosen.clear();
                    chosen.extend_from_slice(&sl.path[..]);
                }
            });
            if got.is_none() {
                skipped = true;
            }
        }
        if !has_best && skipped {
            for i in 0..n_slots {
                slow_slot(self, i).with(|sl: &mut WorkerActiveSlot| {
                    if sl.active && !sl.path.is_empty() && (!has_best || sl.entered_ns < best_ns) {
                        best_ns = sl.entered_ns;
                        has_best = true;
                        chosen.clear();
                        chosen.extend_from_slice(&sl.path[..]);
                    }
                });
            }
        }
        if has_best { Some(best_ns) } else { None }
    }
}

impl SlowProgress {
    pub fn maybe_take_line(&self, now_ns: usize, out: &mut Vec<u8>) -> bool {
        if !self.cfg.enabled {
            return false;
        }
        let due = self.next_report_ns.load(AtomicOrdering::Relaxed);
        if now_ns < due {
            return false;
        }
        let won = self.next_report_ns.compare_exchange(
            due,
            now_ns + self.cfg.interval_ns,
            AtomicOrdering::AcqRel,
            AtomicOrdering::Relaxed,
        );
        if won.is_err() {
            return false;
        }
        let mut chosen = Vec::with_capacity(SLOW_SLOT_CAP);
        let _ = self.oldest_active(&mut chosen);
        let elapsed_s: usize = if now_ns > self.cfg.start_ns {
            (now_ns - self.cfg.start_ns) / 1_000_000_000
        } else {
            0
        };
        format_slow_scan_line(
            &chosen[..],
            elapsed_s,
            self.scanned_files.load(AtomicOrdering::Relaxed),
            out,
        );
        true
    }
}

/// Parks the caller in 0-FD `WaitFlag.wait_timeout` until either `done` is set (`None`) or the
/// next heartbeat line is due and written into `line` (`Some(fired_ns)`).
pub fn wait_progress_next(
    done: &sync::WaitFlag,
    prog: &SlowProgress,
    line: &mut Vec<u8>,
) -> Option<usize> {
    loop {
        if done.is_set() {
            return None;
        }
        let now = now_ns();
        let due = prog.next_report_ns.load(AtomicOrdering::Relaxed);
        let wait_ns: usize = due.saturating_sub(now);
        if wait_ns > 0 && done.wait_timeout(wait_ns) {
            return None;
        }
        if done.is_set() {
            return None;
        }
        let fired_ns = now_ns();
        line.clear();
        if prog.maybe_take_line(fired_ns, line) {
            return Some(fired_ns);
        }
    }
}

pub fn wait_progress_stderr(done: &sync::WaitFlag, prog: &SlowProgress) {
    let mut line = Vec::new();
    while wait_progress_next(done, prog, &mut line).is_some() {
        os::write_stderr(&line[..]);
    }
}
