//! The engine of several threads, over the work stealing of `heme_walk`, and of `-L` with any
//! number of them. A queued directory carries the id of its inherited ignore rules in a shared
//! bank, and each thread keeps copies of the two it used last. The records of a thread collect in
//! its own buffer, and one lock keeps the lines of two threads apart.

use crate::out::{Output, Sink};
use crate::paths;
use crate::pattern::Span;
use crate::scan::{Ancestors, DevIno, DirView, Loaded, LoopGuard, Printer, Rules, Scratch};
use crate::sys;
use crate::walk::{Diag, Outcome, Search, SearchRoot, consider_file_root, ignore_policy, text};
use heme_walk::os::{cpu_count, cstr_in};
use heme_walk::{
    ActiveDirJob, DigBank, DirFd, DirIgnore, DirJob, DirMeta, Errno, FdPlan, FileKind, MAX_WORKERS,
    RootIgnore, StealConfig, StealShared, StealWorker, ToolIgnore, compute_fd_plan, detach_job_pin,
    extend_dir_ignore_with_tool, publish_and_release_dig, raw_root_stat, release_dig, retain_dig,
};
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

/// The directories that the first thread scans before it wakes the others, unless it has already
/// found enough of them. A small tree never pays for a thread.
const INLINE_DIR_BUDGET: usize = 64;
const FANOUT_THRESHOLD: usize = 24;

/// APFS serializes much of the metadata work, so that more threads than this only wait on macOS.
pub(crate) const AUTO_WORKERS_CAP: usize = if cfg!(target_os = "macos") {
    8
} else {
    MAX_WORKERS
};

/// The threads that `-j` without a number uses.
pub(crate) fn auto_workers(cpus: usize) -> usize {
    cpus.clamp(1, AUTO_WORKERS_CAP)
}

/// The plan for `-j`. A given number is only bounded by the descriptors and `MAX_WORKERS`.
pub(crate) fn resolve_plan(requested: u64) -> FdPlan {
    match usize::try_from(requested).unwrap_or(usize::MAX) {
        0 => compute_fd_plan(auto_workers(cpu_count())),
        1 => FdPlan {
            workers: 1,
            pin_budget: 0,
        },
        workers => compute_fd_plan(workers),
    }
}

/// The writer that the threads share.
struct ParOut {
    capture: bool,
    captured: Vec<u8>,
    found: bool,
    count: u64,
    /// The results still allowed under `--max-results`, if it is set.
    remaining: Option<u64>,
    closed: bool,
    error: Option<io::Error>,
}

struct ParRoot {
    /// What the records start with.
    shown: Vec<u8>,
    /// The absolute path that `-p` matches, with a separator.
    abs: Vec<u8>,
    /// Read once the root is listed, before any of its entries is printed.
    rules: OnceLock<RootIgnore>,
    /// The root itself, for the loops of `-L`.
    chain: Vec<DevIno>,
}

/// What the threads share. The jobs hold the index of their root in `known_dev`, the id of their
/// rules in `pre_own_dsize`, and with `-L` that of their chain in `ticket`.
struct Shared<'a> {
    search: &'a Search<'a>,
    out: Mutex<ParOut>,
    bank: Mutex<DigBank>,
    chains: Ancestors,
    stop: AtomicBool,
}

impl Shared<'_> {
    #[inline]
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn halt(&self) {
        self.stop.store(true, Ordering::Release);
    }

    fn lock_out(&self) -> std::sync::MutexGuard<'_, ParOut> {
        self.out.lock().expect("no thread panics with the lock")
    }

    /// Gives back the rules of jobs that nobody will do.
    fn release_jobs(&self, jobs: &[DirJob]) {
        release_jobs(&self.bank, jobs);
    }
}

pub(crate) fn release_jobs(bank: &Mutex<DigBank>, jobs: &[DirJob]) {
    for job in jobs {
        release_dig(bank, job.pre_own_dsize);
    }
}

/// The output of one thread.
struct WorkerOut<'a>(&'a Shared<'a>);

impl Output for WorkerOut<'_> {
    fn flush(&mut self, sink: &mut Sink<'_>) -> bool {
        let records = std::mem::take(&mut sink.count);
        if records == 0 && sink.pending().is_empty() {
            return true;
        }
        let mut out = self.0.lock_out();
        out.found |= records > 0;
        out.count += records;
        if out.capture {
            out.captured.extend_from_slice(sink.pending());
        } else if !out.closed && out.error.is_none() && !sink.pending().is_empty() {
            match sys::write_stdout(sink.pending()) {
                Ok(open) => out.closed = !open,
                Err(error) => out.error = Some(error),
            }
        }
        let open = !out.closed && out.error.is_none();
        drop(out);
        sink.clear();
        if !open {
            self.0.halt();
        }
        open
    }

    fn stopped(&self, _: &Sink<'_>) -> bool {
        self.0.stopped()
    }

    /// With a limit, each record takes one of the shared tickets first, so that the threads
    /// together print exactly that many.
    fn emit(&mut self, sink: &mut Sink<'_>, prefix: &[u8], body: &[u8], span: Span, dir: bool) {
        if sink.stop {
            return;
        }
        let mut last = false;
        if sink.shared {
            let mut out = self.0.lock_out();
            match &mut out.remaining {
                Some(0) => {
                    drop(out);
                    self.0.halt();
                    return;
                }
                Some(left) => {
                    *left -= 1;
                    last = *left == 0;
                }
                None => {}
            }
        }
        sink.record(prefix, body, span, dir);
        if last || sink.stop {
            self.0.halt();
            self.flush(sink);
        }
    }
}

/// One thread.
struct Worker<'a> {
    shared: &'a Shared<'a>,
    sink: Sink<'a>,
    out: WorkerOut<'a>,
    diags: Vec<Diag>,
    scratch: Scratch,
    children: Vec<DirJob>,
    disp: Vec<u8>,
    abs_dir: Vec<u8>,
    /// The rules used last, with their ids, and which one goes next.
    cached: [(u64, DirIgnore); 2],
    oldest: usize,
}

impl<'a> Worker<'a> {
    fn new(shared: &'a Shared<'a>) -> Worker<'a> {
        let search = shared.search;
        let opts = search.opts;
        Worker {
            shared,
            sink: Sink::new_parallel(search.style, opts.quiet, opts.max_results),
            out: WorkerOut(shared),
            diags: Vec::new(),
            scratch: Scratch::default(),
            children: Vec::new(),
            disp: Vec::with_capacity(256),
            abs_dir: Vec::new(),
            cached: Default::default(),
            oldest: 0,
        }
    }

    fn read_error(&mut self, path: &[u8]) {
        self.diags.push(Diag::ReadErr(text(path)));
    }

    /// The index in `cached` of the rules `id`.
    fn cache_dig(&mut self, id: u64) -> usize {
        if let Some(at) = self.cached.iter().position(|cached| cached.0 == id) {
            return at;
        }
        let at = self.oldest;
        let mut bank = self
            .shared
            .bank
            .lock()
            .expect("no thread panics with the lock");
        self.cached[at] = (id, bank.snapshot(id));
        self.oldest = 1 - at;
        at
    }

    /// Scans the open directory of `job` and leaves its subdirectories in `children`.
    fn scan(&mut self, dir: &DirFd, job: &mut DirJob, root: &ParRoot, sorted: bool) {
        let shared = self.shared;
        let search = shared.search;
        let inherited = job.pre_own_dsize;
        self.children.clear();
        let mut guard = search.opts.follow.then_some(LoopGuard {
            chains: &shared.chains,
            root: &root.chain,
            id: job.ticket,
        });
        if let Some(guard) = &mut guard
            && job.depth > 0
        {
            match guard.verify_opened(job.parent_ticket, dir) {
                Some(id) => {
                    guard.id = id;
                    job.ticket = id;
                }
                None => {
                    release_dig(&shared.bank, inherited);
                    return;
                }
            }
        }
        let rel = job.rel_path();
        for (path, base) in [
            (&mut self.disp, &root.shown),
            (&mut self.abs_dir, &root.abs),
        ] {
            path.clear();
            path.extend_from_slice(base);
            if !rel.is_empty() {
                path.extend_from_slice(rel);
                path.push(b'/');
            }
        }
        let cached = if inherited == 0 {
            None
        } else {
            Some(self.cache_dig(inherited))
        };
        let children = &mut self.children;
        let child = |leaf: &[u8], chain| {
            children.push(job.child(chain, 0, leaf, job.known_dev, inherited, false));
        };
        let mut view = DirView {
            dir,
            depth: job.depth as usize,
            disp: &self.disp,
            rel,
            full: job.full_path(),
            abs_dir: &mut self.abs_dir,
            guard,
        };
        let mut printer = Printer {
            search,
            scratch: &mut self.scratch,
            sink: &mut self.sink,
            out: &mut self.out,
            diags: &mut self.diags,
        };
        let mut own = None;
        let result = if search.no_rules() && !sorted {
            printer.stream(&mut view, child)
        } else {
            (|| {
                let (loaded, dots) = printer.load(&view, sorted)?;
                let rules = root.rules.get_or_init(|| {
                    let mut errors = Vec::new();
                    let rules = search.root_ignore(view.full, dir, &dots, &mut errors);
                    printer.diags.extend(errors.into_iter().map(Diag::ReadErr));
                    rules
                });
                if matches!(loaded, Loaded::Empty) {
                    return Ok(());
                }
                let none = DirIgnore::root(rules.in_repo);
                let mut dig = cached.map_or(&none, |at| &self.cached[at].1);
                if job.depth > 0 && !search.opts.no_ignore && dots != DirMeta::default() {
                    let mut extended = dig.clone_state();
                    if extend(search, &mut extended, &view, &dots, printer.diags) {
                        dig = own.insert(extended);
                    }
                }
                let rules = Rules { root: rules, dig };
                printer.print(&mut view, loaded, rules, child)
            })()
        };
        if result.is_err() {
            self.children.clear();
            self.diags.push(Diag::ReadErr(text(job.full_path())));
        }
        self.scratch.shrink();
        self.hand_down(inherited, own);
    }

    /// Gives the children the rules `own`, or those that the directory itself had.
    fn hand_down(&mut self, inherited: u64, own: Option<DirIgnore>) {
        let bank = &self.shared.bank;
        let count = self.children.len() as u64;
        if let Some(own) = own {
            let id = publish_and_release_dig(bank, own, count, inherited);
            for child in &mut self.children {
                child.pre_own_dsize = id;
            }
        } else if count == 0 {
            release_dig(bank, inherited);
        } else {
            retain_dig(bank, inherited, count - 1);
        }
    }

    /// Opens and scans a job that no worker's pool holds.
    fn open_and_scan(&mut self, mut job: DirJob, roots: &[ParRoot], sorted: bool) {
        match open_by_path(&job, self.shared.search.opts.follow) {
            Ok(dir) => {
                let root = &roots[job.known_dev as usize];
                self.scan(&dir, &mut job, root, sorted);
            }
            Err(_) => self.give_up(&job),
        }
    }

    /// Reports a directory that could not be opened.
    fn give_up(&mut self, job: &DirJob) {
        self.children.clear();
        release_dig(&self.shared.bank, job.pre_own_dsize);
        self.read_error(job.full_path());
    }

    /// Opens a root, reads its rules, and scans it. Its subdirectories go to `seeds`.
    fn start_root(
        &mut self,
        root: SearchRoot,
        roots: &mut Vec<ParRoot>,
        seeds: &mut Vec<DirJob>,
        sorted: bool,
    ) {
        let search = self.shared.search;
        let raw_root = &root.path[..];
        let kind = if root.dir.is_some() {
            FileKind::Dir
        } else if let Ok(st) = raw_root_stat(raw_root) {
            st.kind()
        } else {
            self.read_error(raw_root);
            return;
        };
        match kind {
            FileKind::Dir if search.opts.max_depth == Some(0) => return,
            FileKind::Dir => {}
            FileKind::Other => return,
            kind => {
                let Worker {
                    sink, out, diags, ..
                } = self;
                consider_file_root(search, raw_root, kind, diags, |body, span, dir| {
                    out.emit(sink, b"", body, span, dir);
                });
                return;
            }
        }
        let opened = root
            .dir
            .map_or_else(|| DirFd::open_path_bytes(raw_root, true), Ok);
        let Ok(dir) = opened else {
            self.read_error(raw_root);
            return;
        };
        // `--ignore-contain` also leaves a root out.
        if search.contains_marker(&dir, b"") {
            return;
        }
        let mut root = ParRoot {
            shown: search.shown_prefix(raw_root),
            abs: if search.pat.on_path {
                paths::with_slash(&paths::absolute(&search.cwd, raw_root))
            } else {
                Vec::new()
            },
            rules: OnceLock::new(),
            chain: Vec::new(),
        };
        if search.opts.follow
            && let Ok(st) = dir.fstat()
        {
            root.chain.push((st.dev(), st.ino()));
        }
        let mut job = DirJob::root(raw_root, roots.len() as u64, 0, true);
        self.scan(&dir, &mut job, &root, sorted);
        roots.push(root);
        seeds.append(&mut self.children);
    }

    /// Works until nothing is left, and returns what it had to report.
    fn run(mut self, steal: &StealShared, plan: FdPlan, roots: &[ParRoot]) -> Vec<Diag> {
        let shared = self.shared;
        let follow = shared.search.opts.follow;
        // With `-L` a name does not lead to the same directory as its parent's descriptor would.
        let mut queue = StealWorker::new(if follow { 0 } else { plan.pin_budget });
        let mut current: Option<ActiveDirJob> = None;
        loop {
            if shared.stopped() {
                steal.close();
                break;
            }
            let Some(active) = queue.next_job(steal, current.take(), || ()) else {
                break;
            };
            if shared.stopped() {
                steal.close();
                current = Some(active);
                break;
            }
            let (mut job, opened) = open_active(active, &mut queue, follow);
            match opened {
                Err(_) => {
                    self.give_up(&job);
                    if steal.finish_dir() {
                        break;
                    }
                }
                Ok(dir) => {
                    let root = &roots[job.known_dev as usize];
                    self.scan(&dir, &mut job, root, false);
                    if shared.stopped() {
                        shared.release_jobs(&self.children);
                        steal.close();
                        break;
                    }
                    current = queue.dispatch_children(steal, job.depth, dir, &mut self.children);
                }
            }
        }
        self.out.flush(&mut self.sink);
        shared.release_jobs(&queue.close(current));
        self.diags
    }
}

fn extend(
    search: &Search<'_>,
    dig: &mut DirIgnore,
    view: &DirView<'_>,
    dots: &DirMeta,
    diags: &mut Vec<Diag>,
) -> bool {
    let mut errors = Vec::new();
    let changed = extend_dir_ignore_with_tool(
        dig,
        view.dir,
        view.full,
        view.rel,
        dots,
        ignore_policy(search.opts),
        ToolIgnore::FdIgnore,
        &mut errors,
    );
    diags.extend(errors.into_iter().map(Diag::ReadErr));
    changed
}

fn open_by_path(job: &DirJob, follow: bool) -> Result<DirFd, Errno> {
    DirFd::open_path_bytes(job.full_path(), follow || job.follow_self)
}

/// Opens the directory of `active` from its parent while that is open, else by its path.
fn open_active(
    active: ActiveDirJob,
    queue: &mut StealWorker,
    follow: bool,
) -> (DirJob, Result<DirFd, Errno>) {
    let ActiveDirJob {
        mut job,
        parent_dir,
    } = active;
    let leaf = cstr_in(&job.path_cstr, job.leaf_off as usize, job.leaf_len());
    let pinned = job.parent_pin.and_then(|pin| queue.pins.get(pin).ok());
    let opened = match (parent_dir.as_ref().or(pinned), leaf) {
        (Some(parent), Ok(leaf)) => Some(parent.open_dir_at(leaf, follow)),
        _ => None,
    };
    drop(parent_dir);
    detach_job_pin(&mut job, &mut queue.pins);
    let opened = match opened {
        // The parent held the descriptor that was missing.
        None | Some(Err(Errno(libc::EMFILE))) => open_by_path(&job, follow),
        Some(opened) => opened,
    };
    (job, opened)
}

pub(crate) fn run(
    search: &Search<'_>,
    roots: Vec<SearchRoot>,
    plan: FdPlan,
) -> io::Result<Outcome> {
    let opts = search.opts;
    let workers = plan.workers.max(1);
    // One thread prints in order.
    let sorted = workers == 1;
    let shared = Shared {
        search,
        out: Mutex::new(ParOut {
            capture: search.capture,
            captured: Vec::new(),
            found: false,
            count: 0,
            remaining: (opts.max_results > 0).then_some(opts.max_results),
            closed: false,
            error: None,
        }),
        bank: Mutex::new(DigBank::new()),
        chains: Ancestors::default(),
        stop: AtomicBool::new(false),
    };
    let mut first = Worker::new(&shared);
    let mut par_roots = Vec::new();
    let mut seeds = Vec::new();
    for root in roots {
        if !shared.stopped() {
            first.start_root(root, &mut par_roots, &mut seeds, sorted);
        }
    }
    let mut diags = Vec::new();
    if sorted {
        let mut stack = seeds;
        stack.reverse();
        while !shared.stopped()
            && let Some(job) = stack.pop()
        {
            first.open_and_scan(job, &par_roots, true);
            stack.extend(first.children.drain(..).rev());
        }
        seeds = stack;
    } else if !opts.follow && !seeds.is_empty() && seeds.len() < FANOUT_THRESHOLD {
        seeds = probe_breadth_first(&mut first, seeds, &par_roots);
    }
    if sorted || seeds.is_empty() || shared.stopped() {
        shared.release_jobs(&seeds);
        first.out.flush(&mut first.sink);
        diags.append(&mut first.diags);
    } else {
        diags.append(&mut first.diags);
        let config = StealConfig {
            workers,
            deadline: None,
        };
        let steal = StealShared::new(seeds, 0, config);
        std::thread::scope(|scope| {
            let others: Vec<_> = (1..workers)
                .map(|_| scope.spawn(|| Worker::new(&shared).run(&steal, plan, &par_roots)))
                .collect();
            diags.append(&mut first.run(&steal, plan, &par_roots));
            for other in others {
                diags.append(&mut other.join().expect("a worker panicked"));
            }
        });
        shared.release_jobs(&steal.finish().1);
    }
    let dig_live = shared.bank.into_inner().map_or(0, |bank| bank.live_slots());
    let out = shared
        .out
        .into_inner()
        .expect("no thread panics with the lock");
    match out.error {
        Some(error) => Err(error),
        None => Ok(Outcome {
            found: out.found,
            count: out.count,
            closed: out.closed,
            captured: out.captured,
            diags,
            workers,
            dig_live,
        }),
    }
}

/// Scans breadth first while the tree looks small. A chain of single directories is always
/// followed to its end. Returns what is left, the shallowest directory last.
fn probe_breadth_first(
    worker: &mut Worker<'_>,
    seeds: Vec<DirJob>,
    roots: &[ParRoot],
) -> Vec<DirJob> {
    let (mut front, mut back) = (seeds, Vec::new());
    let mut probed = 0;
    while !worker.shared.stopped() {
        let left = front.len() + back.len();
        if left > 1 && (probed >= INLINE_DIR_BUDGET || left >= FANOUT_THRESHOLD) {
            break;
        }
        if front.is_empty() {
            std::mem::swap(&mut front, &mut back);
        }
        let Some(job) = front.pop() else {
            break;
        };
        worker.open_and_scan(job, roots, false);
        back.extend(worker.children.drain(..).rev());
        probed += usize::from(left > 1);
    }
    back.extend(front.into_iter().rev());
    back
}
