//! Parallel directory scanner. Workers share directories through `heme_walk`'s work stealing.
//! Each directory's entries become one span, and the spans are assembled into a [`Tree`] in
//! ticket order once the walk is over.
mod farm;
mod worker;

use crate::report::{Exts, Filter};
use crate::sys::{self, Kind, Stat};
use crate::tree::*;
use heme_walk::{DirFd, DirJob, FdPlan, Glob, MAX_WORKERS, StealConfig, StealShared};
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::os::fd::AsRawFd;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use worker::{Worker, is_cache_dir, is_kernfs};

/// Descriptors that the walk must leave to the rest of the process.
pub const CLI_RESERVE: u64 = 4;
pub const TUI_RESERVE: u64 = 7;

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
    /// Descriptors that the walk leaves alone.
    pub reserve: u64,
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

/// Live counters and the path each worker is on, read by the progress line and the browser.
pub struct Progress {
    pub files: AtomicU64,
    pub dirs: AtomicU64,
    pub bytes: AtomicU64,
    pub cancel: AtomicBool,
    /// One slot for each worker, so that workers do not wait for each other.
    active: Vec<Mutex<Slot>>,
}

#[derive(Default)]
#[repr(align(64))]
struct Slot {
    since: Option<Instant>,
    path: Vec<u8>,
}

impl Default for Progress {
    fn default() -> Progress {
        Progress {
            files: AtomicU64::new(0),
            dirs: AtomicU64::new(0),
            bytes: AtomicU64::new(0),
            cancel: AtomicBool::new(false),
            active: (0..MAX_WORKERS).map(|_| Mutex::default()).collect(),
        }
    }
}

impl Progress {
    /// The path that a worker has been on for longest, and since when.
    pub fn oldest(&self) -> Option<(Instant, Vec<u8>)> {
        let slots = self.active.iter().map(lock);
        slots
            .filter_map(|s| Some((s.since?, s.path.clone())))
            .min_by_key(|s| s.0)
    }

    fn enter(&self, worker: usize, path: &[u8]) {
        let mut slot = lock(&self.active[worker]);
        slot.path.clear();
        slot.path.extend_from_slice(path);
        slot.since = Some(Instant::now());
    }

    fn leave(&self, worker: usize) {
        lock(&self.active[worker]).since = None;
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

/// What all workers need to know.
struct Shared<'a> {
    opts: &'a Opts,
    progress: Option<&'a Progress>,
    root_dev: u64,
    /// Device of /dev, for `--exclude-kernfs`.
    kern_dev: Option<u64>,
    fast: Option<Vec<worker::FastExclude>>,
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

/// The device of /dev, when it is a filesystem of its own.
fn kern_dev() -> Option<u64> {
    let dev = |p: &[u8]| sys::stat(p, false).ok().map(|s| s.dev);
    let d = dev(b"/dev")?;
    (Some(d) != dev(b"/")).then_some(d)
}

fn all_slashes(p: &[u8]) -> bool {
    !p.is_empty() && p.iter().all(|b| *b == b'/')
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

pub fn scan(raw: &[u8], opts: &Opts, progress: Option<&Progress>) -> Scan {
    let start = Instant::now();
    if let Some(p) = progress {
        p.enter(0, raw);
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
    let mut root = DirJob::root(path, st.dev, st.disk, follow);
    root.known_ino = st.ino;
    let threads = if opts.deref { 1 } else { opts.threads };
    let plan = heme_walk::compute_fd_plan_reserved(threads as usize, opts.reserve);
    let sh = Shared {
        opts,
        progress,
        root_dev: st.dev,
        kern_dev,
        fast: worker::FastExclude::compile(&opts.excludes),
    };
    let (outs, tickets) = run(&sh, root, plan);
    if progress.is_none_or(|p| !p.cancel.load(Relaxed)) {
        assemble(&mut t, outs, tickets as usize, opts);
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

/// Reads the tree below `root` and returns what each worker found and the number of tickets.
fn run(sh: &Shared, root: DirJob, plan: FdPlan) -> (Vec<Out>, u32) {
    let mut first = Worker::new(sh, 0);
    let mut tickets = 1;
    // A chain of single directories gives the other workers nothing to do, so they start when
    // it ends.
    let seeds = first.peel(root, &mut tickets, plan.workers);
    if seeds.is_empty() {
        return (vec![first.out], tickets);
    }
    let config = StealConfig {
        workers: plan.workers,
        deadline: None,
    };
    let shared = StealShared::new(seeds, tickets, config);
    let outs = std::thread::scope(|s| {
        let spawn = |i| {
            let shared = &shared;
            s.spawn(move || Worker::new(sh, i).run(shared, plan.pin_budget))
        };
        let others: Vec<_> = (1..plan.workers).map(spawn).collect();
        let mut outs = vec![first.run(&shared, plan.pin_budget)];
        outs.extend(others.into_iter().filter_map(|h| h.join().ok()));
        outs
    });
    (outs, shared.finish().0)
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
