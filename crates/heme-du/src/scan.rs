//! Parallel directory scanner. Workers keep a private stack of directories and hand the
//! shallowest half to idle workers. Each directory's entries become one span, and the spans are
//! assembled into a [`Tree`] in ticket order once the walk is over.
use crate::glob::{self, Glob};
use crate::report::{Exts, Filter};
use crate::sys::{self, Kind, Stat};
use crate::tree::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::ffi::CStr;
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const MAX_WORKERS: usize = 32;
/// Directories scanned on the calling thread before other workers are started.
const INLINE_DIRS: usize = 16;

#[derive(Default)]
pub struct Opts {
    pub one_fs: bool,
    pub caches: bool,
    pub kernfs: bool,
    pub threads: u64,
    pub excludes: Vec<Glob>,
    pub count_links: bool,
    pub deref: bool,
    pub deref_args: bool,
    /// Keep every file's identity so that later operands can be deduplicated.
    pub track: bool,
    /// Keep only the files that can appear in the report, and count the others in place.
    pub lean: Option<Lean>,
}

/// What a report needs to know about individual files.
#[derive(Clone)]
pub struct Lean {
    pub top: usize,
    pub filter: Filter,
    /// Rows are ranked by size, so a file smaller than `top` others cannot appear.
    pub by_size: bool,
    pub by_ext: bool,
}

pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Live counters and the path each worker is on, read by the progress line and the TUI.
#[derive(Default)]
pub struct Progress {
    pub files: AtomicU64,
    pub dirs: AtomicU64,
    pub bytes: AtomicU64,
    pub cancel: AtomicBool,
    active: Mutex<Vec<Option<Busy>>>,
}

/// Since when a worker has been on which path.
type Busy = (Instant, Vec<u8>);

impl Progress {
    /// The path that a worker has been on for longest.
    pub fn oldest(&self) -> Option<Busy> {
        lock(&self.active)
            .iter()
            .flatten()
            .min_by_key(|a| a.0)
            .cloned()
    }

    fn set(&self, worker: usize, path: Option<&[u8]>) {
        let mut a = lock(&self.active);
        if a.len() <= worker {
            a.resize(worker + 1, None);
        }
        a[worker] = path.map(|p| (Instant::now(), p.to_vec()));
    }
}

struct Ancestor {
    id: (u64, u64),
    up: Option<Arc<Ancestor>>,
}

/// A directory waiting to be read.
struct Job {
    /// Open parent, unless too many descriptors are already held.
    parent: Option<Arc<Pinned>>,
    /// Full path with a trailing NUL.
    path: Vec<u8>,
    leaf: usize,
    ticket: u32,
    depth: u32,
    follow: bool,
    id: (u64, u64),
    up: Option<Arc<Ancestor>>,
}

/// An open directory counted against the descriptor budget.
struct Pinned(OwnedFd, Arc<AtomicUsize>);

impl Drop for Pinned {
    fn drop(&mut self) {
        self.1.fetch_sub(1, Relaxed);
    }
}

#[derive(Clone, Copy)]
struct Entry {
    dsize: u64,
    asize: u64,
    name_off: u32,
    name_len: u16,
    flags: u16,
    /// Index into `Out::extras`, or the clamped mtime when `extra` is false.
    aux: u32,
    extra: bool,
}

#[derive(Clone, Copy)]
struct Extra {
    id: (u64, u64),
    mtime: i64,
    nlink: u32,
    ticket: u32,
    errno: i32,
}

/// Totals of the entries that are counted without being kept.
#[derive(Clone, Copy, Default)]
struct Hidden {
    dsize: u64,
    asize: u64,
    items: u32,
}

struct Span {
    ticket: u32,
    errno: i32,
    entries: (usize, usize),
    hidden: Hidden,
}

/// What one worker found.
#[derive(Default)]
struct Out {
    spans: Vec<Span>,
    entries: Vec<Entry>,
    extras: Vec<Extra>,
    names: Vec<u8>,
    files: u64,
    symlinks: u64,
    rows: u64,
    exts: Exts,
    /// The `top` largest files so far, smallest on top; ties prefer smaller names.
    best: BinaryHeap<Reverse<Rank>>,
}

/// Size, then name in reverse order.
type Rank = (u64, Reverse<Box<[u8]>>);

struct Shared<'a> {
    opts: &'a Opts,
    progress: Option<&'a Progress>,
    root_dev: u64,
    /// Device of /dev, for `--exclude-kernfs`.
    kern_dev: Option<u64>,
    /// Bytes of the job path before the part relative to the root.
    rel: usize,
    queue: Mutex<Vec<Job>>,
    wake: Condvar,
    idle: AtomicUsize,
    /// Directories found but not finished.
    pending: AtomicUsize,
    tickets: AtomicU32,
    pinned: Arc<AtomicUsize>,
    pin_limit: usize,
    /// Targets already visited under `-L`. That walk uses one worker.
    seen: Mutex<IdSet>,
}

/// Which optional descriptor-relative checks an entry still needs.
struct Found<'a> {
    name: &'a CStr,
    /// The type from the listing, if the filesystem gave one.
    kind: Option<Kind>,
    stat: Option<Stat>,
    /// Listing flags, which can carry the firmlink bit that a stat hides.
    flags: u32,
}

struct Worker<'a> {
    sh: &'a Shared<'a>,
    index: usize,
    local: Vec<Job>,
    out: Out,
    buf: Vec<u8>,
    scratch: Vec<u8>,
}

fn darwin_flags(flags: u32) -> u16 {
    (if flags & sys::DATALESS != 0 {
        DATALESS
    } else {
        0
    }) | (if flags & sys::COMPRESSED != 0 {
        COMPRESSED
    } else {
        0
    })
}

/// Whether `dir` carries a valid `CACHEDIR.TAG`.
fn is_cache_dir(dir: RawFd) -> bool {
    const SIG: &[u8] = b"Signature: 8a477f597d28d172789f06886806bc55";
    let tag = c"CACHEDIR.TAG";
    // Reading a dataless placeholder would make macOS download it.
    match sys::stat_at(dir, tag, false) {
        Ok(s) if s.kind == Kind::File && s.flags & sys::DATALESS == 0 => {}
        _ => return false,
    }
    let Ok(fd) = sys::open_at(dir, tag, libc::O_RDONLY | libc::O_NOFOLLOW) else {
        return false;
    };
    let mut got = [0u8; SIG.len()];
    std::io::Read::read_exact(&mut std::fs::File::from(fd), &mut got).is_ok() && got == SIG
}

#[cfg(target_os = "linux")]
fn is_kernfs(fd: RawFd) -> bool {
    const PROC: i64 = 0x9fa0;
    const SYSFS: i64 = 0x6265_6572;
    // SAFETY: `s` is plain data for which all-zero is valid, and fstatfs only fills it.
    unsafe {
        let mut s: libc::statfs = std::mem::zeroed();
        libc::fstatfs(fd, &mut s) == 0 && [PROC, SYSFS].contains(&(s.f_type as i64))
    }
}

#[cfg(not(target_os = "linux"))]
fn is_kernfs(_: RawFd) -> bool {
    false
}

/// The device of /dev, when it is a filesystem of its own.
fn kern_dev() -> Option<u64> {
    let dev = |p: &[u8]| sys::stat(p, false).ok().map(|s| s.dev);
    let d = dev(b"/dev")?;
    (Some(d) != dev(b"/")).then_some(d)
}

fn all_slashes(p: &[u8]) -> bool {
    !p.is_empty() && p.iter().all(|b| *b == b'/')
}

impl Worker<'_> {
    fn run(&mut self) {
        while let Some(job) = self.next() {
            self.dir(job);
            self.share();
            self.finish_one();
        }
        if let Some(p) = self.sh.progress {
            p.set(self.index, None);
        }
    }

    fn cancelled(&self) -> bool {
        self.sh.progress.is_some_and(|p| p.cancel.load(Relaxed))
    }

    fn next(&mut self) -> Option<Job> {
        if self.cancelled() {
            let _q = lock(&self.sh.queue);
            self.sh.wake.notify_all();
            return None;
        }
        if let Some(j) = self.local.pop() {
            return Some(j);
        }
        if let Some(p) = self.sh.progress {
            p.set(self.index, None);
        }
        let mut q = lock(&self.sh.queue);
        loop {
            if self.cancelled() || self.sh.pending.load(Relaxed) == 0 {
                return None;
            }
            if let Some(j) = q.pop() {
                // Take a fair part of the queue to avoid coming back for every directory.
                let extra = q.len() / (self.sh.idle.load(Relaxed) + 2);
                let at = q.len() - extra;
                self.local.extend(q.drain(at..));
                return Some(j);
            }
            self.sh.idle.fetch_add(1, Relaxed);
            q = self.sh.wake.wait(q).unwrap_or_else(PoisonError::into_inner);
            self.sh.idle.fetch_sub(1, Relaxed);
        }
    }

    fn finish_one(&self) {
        if self.sh.pending.fetch_sub(1, Relaxed) == 1 {
            let _q = lock(&self.sh.queue);
            self.sh.wake.notify_all();
        }
    }

    /// Gives the shallowest half of the local stack to idle workers.
    fn share(&mut self) {
        let idle = self.sh.idle.load(Relaxed);
        if idle == 0 || self.local.len() < 2 {
            return;
        }
        let half = self.local.len() / 2;
        let mut q = lock(&self.sh.queue);
        if q.is_empty() {
            q.extend(self.local.drain(..half));
            for _ in 0..idle.min(half) {
                self.sh.wake.notify_one();
            }
        }
    }

    fn open(&self, job: &Job) -> Result<OwnedFd, i32> {
        let full = &job.path[..job.path.len() - 1];
        let leaf = CStr::from_bytes_with_nul(&job.path[job.leaf..]).map_err(|_| libc::ENOENT)?;
        match &job.parent {
            Some(p) => match sys::open_dir_at(p.0.as_raw_fd(), leaf, job.follow) {
                Err(libc::EMFILE | libc::ENFILE) => sys::open_dir(full, job.follow),
                r => r,
            },
            None => sys::open_dir(full, job.follow),
        }
    }

    fn dir(&mut self, mut job: Job) {
        let sh = self.sh;
        if let Some(p) = sh.progress {
            p.set(self.index, Some(&job.path[..job.path.len() - 1]));
        }
        let start = self.out.entries.len();
        let mut span = Span {
            ticket: job.ticket,
            errno: 0,
            entries: (start, start),
            hidden: Hidden::default(),
        };
        let fd = match self.open(&job) {
            Ok(fd) => fd,
            Err(e) => {
                span.errno = e;
                self.out.spans.push(span);
                return;
            }
        };
        job.parent = None;
        if sh.opts.deref && !sh.opts.count_links && job.ticket == 0 {
            lock(&sh.seen).insert(job.id);
        }
        let up = Some(Arc::new(Ancestor {
            id: job.id,
            up: job.up.take(),
        }));
        let first_child = self.local.len();
        let files = self.out.files;
        let mut bytes = 0;
        let mut buf = std::mem::take(&mut self.buf);
        let mut visit = |f: Found| {
            bytes += self.entry(&job, fd.as_raw_fd(), &up, f, &mut span.hidden);
        };
        let res = list(&fd, &mut buf, sh.opts.deref, &mut visit);
        self.buf = buf;
        if let Err(e) = res {
            span.errno = e;
        }
        span.entries.1 = self.out.entries.len();
        if let Some(p) = sh.progress {
            // Kept files are counted here, dropped ones already were.
            let kept = &self.out.entries[start..];
            let kept = kept
                .iter()
                .filter(|e| Flags(e.flags).live() && Flags(e.flags).kind() == Kind::File);
            p.files
                .fetch_add(kept.count() as u64 + self.out.files - files, Relaxed);
            p.dirs.fetch_add(1, Relaxed);
            p.bytes.fetch_add(bytes, Relaxed);
        }
        self.out.spans.push(span);

        let kids = &mut self.local[first_child..];
        if kids.is_empty() {
            return;
        }
        sh.pending.fetch_add(kids.len(), Relaxed);
        if sh.pinned.fetch_add(1, Relaxed) < sh.pin_limit {
            let pin = Arc::new(Pinned(fd, sh.pinned.clone()));
            for k in kids.iter_mut() {
                k.parent = Some(pin.clone());
            }
        } else {
            sh.pinned.fetch_sub(1, Relaxed);
        }
        // The stack is popped from the end, so this visits children in listing order.
        kids.reverse();
    }

    /// Classifies one entry and stores it or counts it. Returns its counted disk bytes.
    fn entry(
        &mut self,
        job: &Job,
        dir: RawFd,
        up: &Option<Arc<Ancestor>>,
        f: Found,
        hidden: &mut Hidden,
    ) -> u64 {
        let sh = self.sh;
        let opts = sh.opts;
        let name = f.name.to_bytes();
        let path = &job.path[..job.path.len() - 1];
        let rel = &path[sh.rel.min(path.len())..];
        let banned = |scratch: &mut Vec<u8>, is_dir| {
            !opts.excludes.is_empty() && glob::excluded(&opts.excludes, rel, name, is_dir, scratch)
        };
        let mut kind = f.kind.unwrap_or(Kind::Other);
        if f.kind.is_some() && banned(&mut self.scratch, kind == Kind::Dir) {
            self.keep(name, kind, Excl::Pattern, None, 0);
            return 0;
        }
        let st = match f.stat {
            Some(s) => s,
            None => match sys::stat_at(dir, f.name, opts.deref) {
                Ok(s) => s,
                Err(e) => {
                    self.keep(name, kind, Excl::None, None, e);
                    return 0;
                }
            },
        };
        kind = st.kind;
        let is_dir = kind == Kind::Dir;
        let id = (st.dev, st.ino);
        let is_ancestor = || {
            let mut a = up.as_ref();
            while let Some(x) = a {
                if x.id == id {
                    return true;
                }
                a = x.up.as_ref();
            }
            false
        };
        let child = |check: &dyn Fn(RawFd) -> bool| {
            sys::open_dir_at(dir, f.name, false).is_ok_and(|d| check(d.as_raw_fd()))
        };
        let excl = if f.kind.is_none() && banned(&mut self.scratch, is_dir) {
            Excl::Pattern
        } else if opts.one_fs && (st.flags | f.flags) & sys::FIRMLINK != 0 {
            Excl::Firmlink
        } else if opts.one_fs && st.dev != sh.root_dev {
            Excl::OtherFs
        } else if opts.kernfs
            && is_dir
            && ((all_slashes(path) && name == b"dev")
                || sh.kern_dev == Some(st.dev)
                || (st.dev != job.id.0 && child(&is_kernfs)))
        {
            Excl::KernFs
        } else if opts.caches && is_dir && child(&is_cache_dir) {
            Excl::Cache
        } else if is_dir && st.ino != 0 && is_ancestor() {
            Excl::Cycle
        } else if opts.deref && is_dir && !opts.count_links && !lock(&sh.seen).insert(id) {
            Excl::Pattern
        } else {
            Excl::None
        };
        if excl != Excl::None {
            self.keep(name, kind, excl, None, 0);
            return 0;
        }
        if is_dir {
            let ticket = sh.tickets.fetch_add(1, Relaxed);
            let mut p = Vec::with_capacity(path.len() + name.len() + 2);
            p.extend_from_slice(path);
            if p.last() != Some(&b'/') {
                p.push(b'/');
            }
            let leaf = p.len();
            p.extend_from_slice(f.name.to_bytes_with_nul());
            self.local.push(Job {
                parent: None,
                path: p,
                leaf,
                ticket,
                depth: job.depth + 1,
                // A symlink's target must be opened through the link.
                follow: opts.deref && f.kind != Some(Kind::Dir),
                id,
                up: up.clone(),
            });
            self.keep(name, kind, Excl::None, Some((&st, ticket)), 0);
        } else {
            let shared = st.ino != 0 && !opts.count_links && (st.nlink > 1 || opts.deref);
            if shared || !self.hide(name, &st, job.depth as u64 + 1, hidden) {
                self.keep(name, kind, Excl::None, Some((&st, 0)), 0);
            }
        }
        st.disk
    }

    /// Counts a file in place when the report cannot show it.
    fn hide(&mut self, name: &[u8], st: &Stat, depth: u64, hidden: &mut Hidden) -> bool {
        let Some(lean) = &self.sh.opts.lean else {
            return false;
        };
        let size = if lean.filter.apparent {
            st.size
        } else {
            st.disk
        };
        let row = lean.filter.accepts(size, depth);
        if row && lean.top > 0 {
            if !lean.by_size {
                return false;
            }
            let full = self.out.best.len() == lean.top;
            let loses = full
                && self
                    .out
                    .best
                    .peek()
                    .is_some_and(|Reverse((s, Reverse(n)))| {
                        size < *s || (size == *s && name > &n[..])
                    });
            if !loses {
                if full {
                    self.out.best.pop();
                }
                self.out.best.push(Reverse((size, Reverse(name.into()))));
                return false;
            }
        }
        let out = &mut self.out;
        out.rows += row as u64;
        out.files += (st.kind == Kind::File) as u64;
        out.symlinks += (st.kind == Kind::Symlink) as u64;
        if lean.by_ext {
            out.exts.add(name, size);
        }
        hidden.items += 1;
        hidden.dsize = hidden.dsize.saturating_add(st.disk);
        hidden.asize = hidden.asize.saturating_add(st.size);
        true
    }

    fn keep(&mut self, name: &[u8], kind: Kind, excl: Excl, st: Option<(&Stat, u32)>, errno: i32) {
        let opts = self.sh.opts;
        let out = &mut self.out;
        if excl != Excl::None && opts.lean.is_some() {
            return;
        }
        let mut flags = Flags::new(kind, excl, 0).0;
        let mut e = Entry {
            dsize: 0,
            asize: 0,
            name_off: out.names.len() as u32,
            name_len: name.len() as u16,
            flags,
            aux: 0,
            extra: false,
        };
        let mut x = Extra {
            id: (0, 0),
            mtime: 0,
            nlink: 1,
            ticket: u32::MAX,
            errno,
        };
        if let Some((s, ticket)) = st {
            flags |= darwin_flags(s.flags);
            e.dsize = s.disk;
            e.asize = if kind == Kind::Dir { 0 } else { s.size };
            e.aux = clamp_mtime(s.mtime);
            x = Extra {
                id: (s.dev, s.ino),
                mtime: s.mtime,
                nlink: s.nlink,
                ticket,
                errno: 0,
            };
            let linked = !opts.count_links && (s.nlink > 1 || opts.deref);
            e.extra = kind == Kind::Dir || (s.ino != 0 && (linked || opts.track));
        } else {
            e.extra = kind == Kind::Dir || errno != 0;
        }
        if errno != 0 {
            flags |= READ_ERR | STAT_ERR;
        }
        e.flags = flags;
        if e.extra {
            e.aux = out.extras.len() as u32;
            out.extras.push(x);
        }
        out.names.extend_from_slice(name);
        out.entries.push(e);
    }
}

fn list(
    fd: &OwnedFd,
    buf: &mut Vec<u8>,
    follow: bool,
    f: &mut dyn FnMut(Found),
) -> Result<(), i32> {
    // Following links needs a stat per entry anyway.
    #[cfg(target_os = "macos")]
    if !follow {
        let mut bad = 0;
        let end = sys::read_bulk(fd, buf, |r| match r {
            Ok(b) => f(Found {
                name: b.name,
                kind: b.kind,
                stat: b.stat,
                flags: b.flags,
            }),
            Err(e) => bad = e,
        })?;
        if matches!(end, sys::BulkEnd::Done) {
            return if bad == 0 { Ok(()) } else { Err(bad) };
        }
    }
    let _ = follow;
    sys::read_names(fd, buf, |name, kind| {
        f(Found {
            name,
            kind,
            stat: None,
            flags: 0,
        })
    })
}

/// Why a scan has no usable root.
#[derive(Clone, Copy)]
pub enum RootError {
    /// The root could not be found or statted.
    Missing(i32),
    /// The root is a directory that could not be opened. It is still listed.
    Unreadable(i32),
}

pub struct Scan {
    pub tree: Tree,
    pub error: Option<RootError>,
    pub ms: u64,
}

fn clean_root(raw: &[u8]) -> &[u8] {
    let n = raw.iter().rev().take_while(|b| **b == b'/').count();
    &raw[..(raw.len() - n).max(raw.len().min(1))]
}

/// Identity of an operand, for skipping one that an earlier operand already covered.
pub fn root_identity(raw: &[u8], follow: bool) -> Option<Stat> {
    sys::stat(clean_root(raw), follow).ok()
}

fn workers(opts: &Opts) -> (usize, usize) {
    if opts.deref {
        return (1, 16);
    }
    let limit = sys::raise_nofile(4096) as usize;
    let n = match opts.threads {
        0 => std::thread::available_parallelism().map_or(1, |n| n.get()),
        n => n as usize,
    };
    // Each worker needs one descriptor to read and one to probe a child.
    let n = n.min(MAX_WORKERS).min(limit.saturating_sub(8) / 2).max(1);
    (n, limit.saturating_sub(16 + n * 2).min(1024))
}

pub fn scan(raw: &[u8], opts: &Opts, progress: Option<&Progress>) -> Scan {
    let start = Instant::now();
    if let Some(p) = progress {
        p.set(0, Some(raw));
    }
    let (tree, error) = scan_root(raw, opts, progress);
    Scan {
        tree,
        error,
        ms: start.elapsed().as_millis() as u64,
    }
}

fn scan_root(raw: &[u8], opts: &Opts, progress: Option<&Progress>) -> (Tree, Option<RootError>) {
    let clean = clean_root(raw);
    // A trailing slash asks for the directory behind a symlink.
    let slash = raw.len() > 1 && raw.ends_with(b"/");
    let follow = slash || opts.deref || opts.deref_args;
    let path = if follow { raw } else { clean };
    let opened = sys::open_dir(path, follow);
    let statted = match &opened {
        Ok(fd) => sys::stat_at(fd.as_raw_fd(), c".", false).or_else(|_| sys::stat(clean, follow)),
        // `file/` must fail like `ls file/` does.
        Err(e) if slash && !matches!(*e, libc::EACCES | libc::EPERM) => Err(*e),
        Err(_) => sys::stat(clean, follow),
    };
    let st = match statted {
        Ok(s) => s,
        Err(e) => {
            let mut t = Tree::new(clean, 0, 0, 0, 0, 0);
            t.nodes[0].flags.0 |= READ_ERR;
            t.count.errors = 1;
            return (t, Some(RootError::Missing(e)));
        }
    };
    let is_dir = st.kind == Kind::Dir;
    let kern_dev = if opts.kernfs { kern_dev() } else { None };
    let skip = match &opened {
        Ok(fd) if opts.kernfs => {
            let dev = clean.strip_suffix(b"dev").is_some_and(all_slashes);
            (dev || kern_dev == Some(st.dev) || is_kernfs(fd.as_raw_fd())).then_some(Excl::KernFs)
        }
        _ => None,
    };
    let skip = match &opened {
        Ok(fd) if opts.caches && is_cache_dir(fd.as_raw_fd()) => Some(Excl::Cache),
        _ => skip,
    };
    let (d, a) = match (skip, is_dir) {
        (Some(_), _) => (0, 0),
        (None, true) => (st.disk, 0),
        (None, false) => (st.disk, st.size),
    };
    let mut t = Tree::new(clean, d, a, st.mtime, st.dev, st.ino);
    t.follow_root = follow;
    t.nodes[0].flags = Flags::new(st.kind, skip.unwrap_or(Excl::None), darwin_flags(st.flags));
    if skip.is_some() {
        return (t, None);
    }
    if !is_dir {
        t.nodes[0].aux = clamp_mtime(st.mtime);
        t.count.dirs = 0;
        t.count.files = (st.kind == Kind::File) as u64;
        t.count.symlinks = (st.kind == Kind::Symlink) as u64;
        return (t, None);
    }
    let Ok(fd) = opened else {
        let e = opened.err().unwrap_or(libc::EACCES);
        t.nodes[0].flags.0 |= READ_ERR;
        t.count.errors = 1;
        t.errors.push((clean.to_vec(), e));
        return (t, Some(RootError::Unreadable(e)));
    };
    drop(fd);
    let mut p = path.to_vec();
    if p.last() != Some(&b'/') {
        p.push(b'/');
    }
    let rel = p.len();
    p.truncate(path.len());
    p.push(0);
    let root = Job {
        parent: None,
        leaf: 0,
        path: p,
        ticket: 0,
        depth: 0,
        follow,
        id: (st.dev, st.ino),
        up: None,
    };
    let (threads, pin_limit) = workers(opts);
    let sh = Shared {
        opts,
        progress,
        root_dev: st.dev,
        kern_dev,
        rel,
        queue: Mutex::new(vec![]),
        wake: Condvar::new(),
        idle: AtomicUsize::new(0),
        pending: AtomicUsize::new(1),
        tickets: AtomicU32::new(1),
        pinned: Arc::new(AtomicUsize::new(0)),
        pin_limit,
        seen: Mutex::new(IdSet::default()),
    };
    let outs = run(&sh, root, threads);
    if progress.is_none_or(|p| !p.cancel.load(Relaxed)) {
        assemble(&mut t, outs, sh.tickets.into_inner() as usize, opts);
        if opts.lean.is_some() {
            // Blood's summary names unreadable entries below the operand as it was typed.
            for (p, _) in &mut t.errors {
                let below = p[clean.len()..].iter().position(|b| *b != b'/');
                let below = below.map_or(p.len(), |i| clean.len() + i);
                let sep = !path.ends_with(b"/") && below < p.len();
                *p = [path, if sep { b"/" } else { b"" }, &p[below..]].concat();
            }
        }
    }
    (t, None)
}

fn run(sh: &Shared, root: Job, threads: usize) -> Vec<Out> {
    let worker = |index| Worker {
        sh,
        index,
        local: vec![],
        out: Out::default(),
        buf: vec![],
        scratch: vec![],
    };
    let mut first = worker(0);
    first.local.push(root);
    // Small trees finish before another thread would have started.
    let mut done = 0;
    while threads > 1 && done < INLINE_DIRS && !first.cancelled() {
        let Some(job) = first.local.pop() else { break };
        first.dir(job);
        first.finish_one();
        done += 1;
    }
    let extra = threads.min(first.local.len().max(1)) - 1;
    std::thread::scope(|s| {
        let half = first.local.len() / 2;
        if extra > 0 {
            lock(&sh.queue).extend(first.local.drain(..half));
        }
        let hs: Vec<_> = (1..=extra)
            .map(|i| {
                s.spawn(move || {
                    let mut w = worker(i);
                    w.run();
                    w.out
                })
            })
            .collect();
        first.run();
        let mut outs = vec![first.out];
        outs.extend(hs.into_iter().filter_map(|h| h.join().ok()));
        outs
    })
}

/// Joins the workers' spans into one tree. A parent's ticket is always below its children's.
fn assemble(t: &mut Tree, outs: Vec<Out>, tickets: usize, opts: &Opts) {
    let mut order = vec![(u32::MAX, 0u32); tickets];
    for (w, o) in outs.iter().enumerate() {
        for (s, span) in o.spans.iter().enumerate() {
            order[span.ticket as usize] = (w as u32, s as u32);
        }
    }
    let total: usize = outs.iter().map(|o| o.entries.len()).sum();
    t.nodes.reserve(total);
    t.children.reserve(total);
    t.names.reserve(outs.iter().map(|o| o.names.len()).sum());
    t.dirs.reserve(tickets);
    let mut node_of = vec![ROOT; tickets];
    for (ticket, (w, s)) in order.into_iter().enumerate() {
        if w == u32::MAX {
            continue;
        }
        let o = &outs[w as usize];
        ingest(
            t,
            o,
            &o.spans[s as usize],
            node_of[ticket],
            &mut node_of,
            opts,
        );
    }
    for o in &outs {
        t.count.files += o.files;
        t.count.symlinks += o.symlinks;
        t.hidden_rows += o.rows;
        t.hidden_exts.merge(&o.exts);
    }
    t.roll_up();
    t.finalize();
}

fn ingest(t: &mut Tree, o: &Out, span: &Span, dir: Id, node_of: &mut [Id], opts: &Opts) {
    let di = t.nodes[dir as usize].aux as usize;
    if span.errno != 0 {
        t.nodes[dir as usize].flags.0 |= READ_ERR;
        t.count.errors += 1;
        t.errors.push((t.path(dir), span.errno));
    }
    let entries = &o.entries[span.entries.0..span.entries.1];
    let h = span.hidden;
    let (mut d, mut a, mut items) = (h.dsize, h.asize, h.items as u64);
    let child_start = t.children.len() as u32;
    let names_from = entries.first().map_or(0, |e| e.name_off as usize);
    let names_to = entries
        .last()
        .map_or(0, |e| e.name_off as usize + e.name_len as usize);
    let base = t.names.len();
    t.names.extend_from_slice(&o.names[names_from..names_to]);
    for e in entries {
        let id = t.nodes.len() as Id;
        let flags = Flags(e.flags);
        let live = flags.live();
        let is_dir = flags.kind() == Kind::Dir;
        t.nodes.push(Node {
            dsize: e.dsize,
            asize: e.asize,
            parent: dir,
            aux: if is_dir { t.dirs.len() as u32 } else { e.aux },
            name_off: (base + e.name_off as usize - names_from) as u32,
            name_len: e.name_len,
            flags,
        });
        t.children.push(id);
        items += live as u64;
        let x = e.extra.then(|| o.extras[e.aux as usize]);
        if let Some(x) = x.filter(|x| x.errno != 0) {
            t.count.errors += 1;
            t.errors.push((t.path(id), x.errno));
        }
        match flags.kind() {
            Kind::Dir => {
                let x = x.unwrap_or(Extra {
                    id: (0, 0),
                    mtime: 0,
                    nlink: 1,
                    ticket: u32::MAX,
                    errno: 0,
                });
                t.dirs.push(Dir {
                    node: id,
                    child_start: 0,
                    child_len: 0,
                    hidden: 0,
                    items: 0,
                    mtime: x.mtime,
                    own_dsize: e.dsize,
                    own_asize: 0,
                    dev: if x.id.1 == 0 { t.dirs[di].dev } else { x.id.0 },
                    ino: x.id.1,
                });
                if let Some(n) = node_of.get_mut(x.ticket as usize) {
                    *n = id;
                }
                t.count.dirs += live as u64;
                // The directory's own block reaches its parent through `roll_up`.
                continue;
            }
            Kind::File => t.count.files += live as u64,
            Kind::Symlink => t.count.symlinks += live as u64,
            Kind::Other => {}
        }
        if let Some(x) = x {
            t.nodes[id as usize].aux = clamp_mtime(x.mtime);
            if live && x.id.1 != 0 {
                if opts.track {
                    t.inodes.push((x.id.0, x.id.1, id));
                }
                if !opts.count_links && (x.nlink > 1 || opts.deref) {
                    t.add_link(id, x.id, x.nlink, (e.dsize, e.asize), x.mtime);
                    continue;
                }
            }
        }
        if live {
            d = d.saturating_add(e.dsize);
            a = a.saturating_add(e.asize);
        }
    }
    let n = &mut t.nodes[dir as usize];
    n.dsize = n.dsize.saturating_add(d);
    n.asize = n.asize.saturating_add(a);
    let rec = &mut t.dirs[di];
    rec.child_start = child_start;
    rec.child_len = entries.len() as u32;
    rec.hidden = h.items;
    rec.items += items;
}

/// Runs `work` while printing a heartbeat to stderr every two seconds.
pub fn with_heartbeat<T: Send>(work: impl FnOnce(&Progress) -> T + Send) -> T {
    const EVERY: Duration = Duration::from_secs(2);
    let progress = Progress::default();
    let start = Instant::now();
    let done = (Mutex::new(false), Condvar::new());
    std::thread::scope(|s| {
        let h = s.spawn(|| {
            let r = work(&progress);
            *lock(&done.0) = true;
            done.1.notify_all();
            r
        });
        let mut g = lock(&done.0);
        while !*g {
            let (next, late) = done
                .1
                .wait_timeout(g, EVERY)
                .unwrap_or_else(PoisonError::into_inner);
            g = next;
            if late.timed_out() && !*g {
                let mut path = crate::fmt::human(&progress.oldest().unwrap_or((start, vec![])).1);
                if path.is_empty() {
                    path.push('.');
                }
                eprintln!(
                    "hdu: still scanning {path} ({}s, {} files)...",
                    start.elapsed().as_secs(),
                    progress.files.load(Relaxed)
                );
            }
        }
        drop(g);
        h.join().unwrap_or_else(|e| std::panic::resume_unwind(e))
    })
}
