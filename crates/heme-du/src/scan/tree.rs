//! Packed directory entries, `TreeSink`, and `Scanner` stepping and background drivers.
use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScannedDirSpan {
    pub ticket: u32,
    pub own: RawDirMeta,
    pub entry_start: usize,
    pub entry_len: usize,
    pub name_start: usize,
    pub name_len: usize,
}

/// Set in a packed entry's flags when its `aux` indexes `TreeSink.extras` instead of holding
/// a clamped mtime. `pack_flags` keeps bits 5..15 for flags, so it sits beside them.
pub const PACK_HAS_EXTRA: u16 = 0x2000;

/// One entry as a worker holds it before it reaches the tree. Every entry has its size pair, a
/// name window and its kind/exclude/extra flags; only a directory, a hardlink candidate or a
/// read error spends an `EntryExtra`. A 200k-file scan therefore stages 32 B/entry instead of
/// the 72 B a full `RawEntry` costs, which is most of what `--tree` and unbounded
/// `--paths-only` used to hold at their peak.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackedEntry {
    pub dsize: usize,
    pub asize: usize,
    pub aux: u32,
    pub name_off: u32,
    pub name_len: u16,
    pub flags: u16,
}

/// The fields a `PackedEntry` cannot carry: a directory's identity and child ticket (the
/// ingest builds its `DirMeta` from them), a hardlink candidate's identity, the exact mtime a
/// directory export prints, and a read error's errno.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntryExtra {
    pub dev: usize,
    pub ino: usize,
    pub mtime: i64,
    pub nlink: u32,
    pub child_ticket: u32,
    pub errno_code: i32,
}

#[derive(Debug)]
pub struct TreeSink {
    pub spans: Vec<ScannedDirSpan>,
    pub entries: Vec<PackedEntry>,
    pub extras: Vec<EntryExtra>,
    pub names: Vec<u8>,
    pub cur_own: RawDirMeta,
    pub cur_entry_start: usize,
    pub cur_name_start: usize,
    pub deref: bool,
    pub track_inodes: bool,
}

impl TreeSink {
    /// `-L` makes a file's identity `(dev, ino)` even at `nlink == 1`, and a multi-operand scan
    /// tracks every inode, so both ask the sink to keep an `EntryExtra` per file.
    pub fn new(opts: &ScanOpts) -> TreeSink {
        TreeSink {
            spans: Vec::new(),
            entries: Vec::new(),
            extras: Vec::new(),
            names: Vec::new(),
            cur_own: RawDirMeta {
                own_dsize: 0,
                own_asize: 0,
                dev: 0,
                mtime: 0,
                read_err: false,
                flags_extra: 0,
                has_own: false,
                errno_code: 0,
                ino: 0,
            },
            cur_entry_start: 0,
            cur_name_start: 0,
            deref: opts.deref,
            track_inodes: opts.track_inodes,
        }
    }
}

/// Rebuilds the full record the ingest reads from a packed entry and, when it has one, its extra.
#[cfg(test)]
pub fn unpack_entry(p: PackedEntry, extras: &[EntryExtra]) -> RawEntry {
    let f = ItemFlags { bits: p.flags };
    let (dev, ino, mtime, nlink, child_ticket, errno) = if (p.flags & PACK_HAS_EXTRA) != 0 {
        let x = extras[p.aux as usize];
        (x.dev, x.ino, x.mtime, x.nlink, x.child_ticket, x.errno_code)
    } else {
        (0, 0, p.aux as i64, 1, 0, 0)
    };
    RawEntry {
        name_off: p.name_off,
        name_len: p.name_len,
        kind: f.kind(),
        exclude: f.exclude(),
        dsize: p.dsize,
        asize: p.asize,
        dev,
        ino,
        nlink,
        mtime,
        read_err: f.has(FLAG_READ_ERR),
        flags_extra: p.flags & 0xDFE0,
        child_ticket,
        errno_code: errno,
    }
}

impl WalkSink for TreeSink {
    fn want_mtime(&self) -> bool {
        true
    }
    fn on_open_err(&mut self, job: &heme_walk::DirJob, own_err: RawDirMeta) {
        self.spans.push(ScannedDirSpan {
            ticket: job.ticket,
            own: own_err,
            entry_start: self.entries.len(),
            entry_len: 0,
            name_start: self.names.len(),
            name_len: 0,
        });
    }
    fn begin_dir(&mut self, job: &heme_walk::DirJob, own: RawDirMeta) {
        let _ = job.ticket;
        self.cur_own = own;
        self.cur_entry_start = self.entries.len();
        self.cur_name_start = self.names.len();
    }
    fn on_dirent_err(&mut self, job: &heme_walk::DirJob, code: i32) {
        let _ = job.ticket;
        self.cur_own.read_err = true;
        if self.cur_own.errno_code == 0 {
            self.cur_own.errno_code = code;
        }
    }
    fn on_entry(
        &mut self,
        job: &heme_walk::DirJob,
        cur_ord: u32,
        raw_leaf: &[u8],
        valid_utf8: bool,
        e: RawEntry,
    ) -> usize {
        let _ = job.ticket;
        let _ = cur_ord;
        let _ = valid_utf8;
        let noff = (self.names.len() - self.cur_name_start) as u32;
        self.names.extend_from_slice(raw_leaf);
        let need_extra = matches!(e.kind, EntryKind::Dir)
            || e.read_err
            || (e.ino != 0 && (e.nlink > 1 || self.deref || self.track_inodes));
        let mut flags = pack_flags(
            e.kind,
            e.exclude,
            e.flags_extra | (if e.read_err { FLAG_READ_ERR } else { 0 }),
        )
        .bits;
        let aux: u32 = if need_extra {
            flags |= PACK_HAS_EXTRA;
            let xi = self.extras.len() as u32;
            self.extras.push(EntryExtra {
                dev: e.dev,
                ino: e.ino,
                mtime: e.mtime,
                nlink: e.nlink,
                child_ticket: e.child_ticket,
                errno_code: e.errno_code,
            });
            xi
        } else {
            clamp_mtime_u32(e.mtime)
        };
        let idx = self.entries.len();
        self.entries.push(PackedEntry {
            dsize: e.dsize,
            asize: e.asize,
            aux,
            name_off: noff,
            name_len: raw_leaf.len() as u16,
            flags,
        });
        idx
    }
    fn on_child_ticket(&mut self, sink_idx: usize, child_ticket: u32) {
        let p: PackedEntry = self.entries[sink_idx];
        if (p.flags & PACK_HAS_EXTRA) != 0 {
            self.extras[p.aux as usize].child_ticket = child_ticket;
        }
    }
    fn end_dir(&mut self, job: &heme_walk::DirJob, sub_count: u32, first_child_ticket: u32) {
        let _ = sub_count;
        let _ = first_child_ticket;
        self.spans.push(ScannedDirSpan {
            ticket: job.ticket,
            own: self.cur_own,
            entry_start: self.cur_entry_start,
            entry_len: self.entries.len() - self.cur_entry_start,
            name_start: self.cur_name_start,
            name_len: self.names.len() - self.cur_name_start,
        });
    }
}

#[derive(Debug)]
pub struct TreeWorkerRes {
    pub sink: TreeSink,
    pub leftover: Vec<heme_walk::DirJob>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpanRef {
    pub ticket: u32,
    pub worker_idx: u32,
    pub span_idx: u32,
}

#[derive(Debug)]
pub struct Scanner {
    pub opts: ScanOpts,
    pub pending: Vec<heme_walk::DirJob>,
    pub ticket_nodes: Vec<NodeId>,
    pub next_ticket: u32,
    pub start_ns: usize,
    pub elapsed_ms: usize,
    pub root_dev: usize,
    pub root_errno: i32,
    pub root_open_only: bool,
    pub done: bool,
}

pub fn mark_dir_read_err(tree: &mut Tree, node: NodeId) {
    let ni = node.raw as usize;
    tree.nodes[ni].flags = tree.nodes[ni].flags.with(FLAG_READ_ERR);
    tree.dirs[tree.nodes[ni].aux as usize].scan_state = SCAN_DONE;
    tree.error_count += 1;
}

impl Scanner {
    pub fn idle() -> Scanner {
        Scanner {
            opts: ScanOpts::default(),
            pending: Vec::new(),
            ticket_nodes: Vec::new(),
            next_ticket: 1,
            start_ns: 0,
            elapsed_ms: 0,
            root_dev: 0,
            root_errno: 0,
            done: true,
            root_open_only: false,
        }
    }
}

pub fn scanner_start_with_hook<H: OpenHook>(
    raw_root: &[u8],
    opts_in: ScanOpts,
    start_ns: usize,
    hook: &H,
) -> (Tree, Scanner) {
    let mut opts = opts_in;
    let p = probe_root_bytes_with_hook(raw_root, &opts, true, hook);
    opts.kern_dev = p.kern_dev;
    let mut tree = Tree::new(&p.clean, &p.clean, p.root_dev, p.own_d, p.own_a, p.mtime);
    tree.set_root_raw(&p.clean_raw[..]);
    tree.follow_root = p.follow_root;
    tree.count_links = opts.count_links;
    tree.deref = opts.deref;
    tree.track_inodes = opts.track_inodes;
    // The followed inode, so `-L link real` shares one directory identity and a root cycle guard
    // compares the right target rather than the symlink's own inode.
    tree.root_ino = p.root_ino;
    if matches!(p.root_kind, EntryKind::Dir) {
        if tree.root_ino == 0
            && let Ok(st) = lstat_via_parent_bytes(&p.clean_raw[..])
        {
            tree.root_ino = sys::stat_ino(&st);
        }
        tree.dirs[0].ino = tree.root_ino;
    }
    let mut pending: Vec<heme_walk::DirJob> = Vec::new();
    let mut root_open_only = false;
    if p.root_err {
        mark_dir_read_err(&mut tree, ROOT_ID);
    } else if p.root_is_cache {
        tree.nodes[0].flags = pack_flags(EntryKind::Dir, ExcludeKind::CacheTag, p.extra);
        tree.dirs[0].scan_state = SCAN_DONE;
        tree.excluded_count = 1;
    } else if p.root_is_kernfs {
        tree.nodes[0].flags = pack_flags(EntryKind::Dir, ExcludeKind::KernFs, p.extra);
        tree.dirs[0].scan_state = SCAN_DONE;
        tree.excluded_count = 1;
    } else if matches!(p.root_kind, EntryKind::Dir) {
        if p.extra != 0 {
            tree.nodes[0].flags = pack_flags(EntryKind::Dir, ExcludeKind::None, p.extra);
        }
        if p.can_open_dir {
            pending.push(make_root_job_bytes(raw_root, &p));
        } else {
            mark_dir_read_err(&mut tree, ROOT_ID);
            tree.diag_errors.push(ScanErrDiag {
                path: p.clean,
                code: p.root_errno,
            });
            root_open_only = true;
        }
    } else {
        tree.nodes[0].flags = pack_flags(p.root_kind, ExcludeKind::None, p.extra);
        tree.nodes[0].aux = clamp_mtime_u32(p.mtime);
        tree.dir_count = 0;
        match p.root_kind {
            EntryKind::File => {
                tree.file_count = 1;
            }
            EntryKind::Symlink => {
                tree.symlink_count = 1;
            }
            EntryKind::Dir | EntryKind::Other => {}
        }
    }
    let done = pending.is_empty();
    (
        tree,
        Scanner {
            opts,
            pending,
            ticket_nodes: vec![ROOT_ID],
            next_ticket: 1,
            start_ns,
            elapsed_ms: 0,
            root_dev: p.root_dev,
            root_errno: p.root_errno,
            root_open_only,
            done,
        },
    )
}

impl Scanner {
    pub fn start_bytes(raw_root: &[u8], opts_in: ScanOpts) -> (Tree, Scanner) {
        scanner_start_with_hook(raw_root, opts_in, now_ns(), &NoOpenHook {})
    }
}

impl Scanner {
    pub fn is_active(&self) -> bool {
        !self.done
    }
}

impl Scanner {
    pub fn stats(&self, tree: &Tree) -> ScanStats {
        let ms: usize = if self.done {
            self.elapsed_ms
        } else {
            (now_ns() - self.start_ns) / 1_000_000
        };
        ScanStats {
            files: tree.file_count,
            symlinks: tree.symlink_count,
            dirs: tree.dir_count,
            errors: tree.error_count,
            excluded: tree.excluded_count,
            elapsed_ms: ms,
            done: self.done,
        }
    }
}

pub fn apply_tree_outputs(
    sc: &mut Scanner,
    tree: &mut Tree,
    outs: &[TreeWorkerRes],
    total_tickets: u32,
) -> bool {
    let mut total_spans: usize = 0;
    let mut total_entries: usize = 0;
    let mut total_names: usize = 0;
    for w in 0..outs.len() {
        total_spans += outs[w].sink.spans.len();
        total_entries += outs[w].sink.entries.len();
        total_names += outs[w].sink.names.len();
    }
    if total_spans == 0 {
        return false;
    }
    let tk_cap = total_tickets as usize;
    if tk_cap > sc.ticket_nodes.len() {
        sc.ticket_nodes.reserve(tk_cap - sc.ticket_nodes.len());
        while sc.ticket_nodes.len() < tk_cap {
            sc.ticket_nodes.push(ROOT_ID);
        }
    }
    tree.nodes.reserve(total_entries);
    tree.children.reserve(total_entries);
    tree.names.bytes.reserve(total_names);
    tree.dirs.reserve(total_spans);
    let mut refs = Vec::with_capacity(total_spans);
    for w in 0..outs.len() {
        for s in 0..outs[w].sink.spans.len() {
            refs.push(SpanRef {
                ticket: outs[w].sink.spans[s].ticket,
                worker_idx: w as u32,
                span_idx: s as u32,
            });
        }
    }
    if total_spans >= 64 {
        refs.sort_by_key(|a| a.ticket);
    } else {
        refs.sort_unstable_by_key(|a| a.ticket);
    }
    let mut accum = vec![
        DirAccum {
            dsize: 0,
            asize: 0,
            items: 0
        };
        tree.dirs.len() + total_spans
    ];
    for i in 0..refs.len() {
        let sr = refs[i];
        let w_sink = &outs[sr.worker_idx as usize].sink;
        let sp = w_sink.spans[sr.span_idx as usize];
        tree.apply_packed_span(
            sp.own,
            &(&w_sink.entries[..])[sp.entry_start..(sp.entry_start + sp.entry_len)],
            &w_sink.extras[..],
            &w_sink.names[sp.name_start..sp.name_start + sp.name_len],
            sc.ticket_nodes[sp.ticket as usize],
            &mut sc.ticket_nodes,
            &mut accum,
        );
    }
    accum.truncate(tree.dirs.len());
    tree.rollup_bottom_up(&mut accum);
    true
}

/// How many seeds one step dispatches. The step assembles its directories into the tree before
/// the next one starts, so a worker's staging buffer holds this much of the scan (plus whatever
/// one directory holds) instead of every entry — the tree is then the only structure whose size
/// follows the entry count.
pub const SCAN_STEP_SEEDS: usize = 128;

/// Moves at most `SCAN_STEP_SEEDS` jobs off the pending stack, in the same LIFO order a worker
/// would take them, so batching never changes which directory is walked first. The batch is
/// exactly `pending[len - n .. len]` in stack order (the pops are reversed back): pushing the
/// tail straight into a batch and popping it again would reverse the step's LIFO order, which
/// reorders nested tickets and therefore hardlink crediting.
pub fn take_seed_batch(pending: &mut Vec<heme_walk::DirJob>) -> Vec<heme_walk::DirJob> {
    let mut batch = Vec::with_capacity(SCAN_STEP_SEEDS);
    while batch.len() < SCAN_STEP_SEEDS && !pending.is_empty() {
        let j = match pending.pop() {
            Some(v) => v,
            None => {
                break;
            }
        };
        batch.push(j);
    }
    batch.reverse();
    batch
}

pub fn step_scanner_with_prog<H: OpenHook>(
    sc: &mut Scanner,
    tree: &mut Tree,
    deadline_ns: usize,
    plan: heme_walk::FdPlan,
    prog: &SlowProgress,
    hook: &H,
) -> bool {
    if sc.done {
        return false;
    }
    if sc.pending.is_empty() {
        sc.done = true;
        sc.ticket_nodes.clear();
        sc.elapsed_ms = (now_ns() - sc.start_ns) / 1_000_000;
        tree.finalize_hardlinks();
        return false;
    }
    let root_dev = sc.root_dev;
    let pin_budget = plan.pin_budget;
    let mut w_opts = sc.opts.clone_opts();
    let mut peel_opts = sc.opts.clone_opts();
    // The peel is the only scan running, so a huge flat root stats on every core; the forked
    // workers below set it back to one.
    peel_opts.stat_workers = plan.workers;
    w_opts.stat_workers = 1;
    let mut sink0 = TreeSink::new(&sc.opts.clone_opts());
    let mut ws0 = WorkerScratch::new();
    peel_root_chain_into(
        &peel_opts,
        root_dev,
        deadline_ns,
        prog,
        hook,
        &mut sc.pending,
        &mut sc.next_ticket,
        &mut ws0,
        &mut sink0,
    );
    let mut outs = Vec::with_capacity(plan.workers);
    let batch = take_seed_batch(&mut sc.pending);
    if batch.is_empty() {
        outs.push(TreeWorkerRes {
            sink: sink0,
            leftover: Vec::new(),
        });
    } else {
        let sh = steal_shared(batch, sc.next_ticket, plan.workers, deadline_ns);
        if plan.workers <= 1 {
            let (sink, leftover) = run_walk_worker_with_scratch(
                0, &w_opts, root_dev, pin_budget, &sh, prog, hook, sink0, ws0,
            );
            outs.push(TreeWorkerRes { sink, leftover });
        } else {
            thread::scope(|scope| {
                let rest_t = scope.spawn(|| {
                    run_workers(plan.workers - 1, |k: usize| {
                        let (sink, leftover) = run_walk_worker_with_hook(
                            k + 1,
                            &w_opts,
                            root_dev,
                            pin_budget,
                            &sh,
                            prog,
                            hook,
                            TreeSink::new(&w_opts.clone_opts()),
                        );
                        TreeWorkerRes { sink, leftover }
                    })
                });
                let (sink, leftover) = run_walk_worker_with_scratch(
                    0, &w_opts, root_dev, pin_budget, &sh, prog, hook, sink0, ws0,
                );
                outs.push(TreeWorkerRes { sink, leftover });
                outs.extend(joined(rest_t));
            });
        }
        let (final_tk, chan_rem) = sh.finish();
        sc.next_ticket = final_tk;
        sc.pending.extend(chan_rem);
    }
    let progressed = if prog.is_cancelled() {
        false
    } else {
        apply_tree_outputs(sc, tree, &outs, sc.next_ticket)
    };
    for res in outs {
        sc.pending.extend(res.leftover);
    }
    if sc.pending.is_empty() {
        sc.done = true;
        sc.ticket_nodes.clear();
        sc.elapsed_ms = (now_ns() - sc.start_ns) / 1_000_000;
        tree.finalize_hardlinks();
    }
    progressed
}

pub fn run_tree_step_bg(
    workers: usize,
    w_opts: &ScanOpts,
    root_dev: usize,
    pin_budget: u32,
    sh: &heme_walk::StealShared,
    prog: &SlowProgress,
    done: &sync::WaitFlag,
) -> Vec<TreeWorkerRes> {
    let _notify = done.on_drop();
    let n: usize = if workers > 1 { workers } else { 1 };
    run_workers(n, |wi: usize| {
        let (sink, leftover) = run_walk_worker(
            wi,
            w_opts,
            root_dev,
            pin_budget,
            sh,
            prog,
            TreeSink::new(&w_opts.clone_opts()),
        );
        TreeWorkerRes { sink, leftover }
    })
}

/// Probes `raw_root` and scans it on the calling (background) thread, so a root stalled in the
/// kernel never blocks the thread showing progress; marks `prog` finished, then notifies `done`.
pub fn run_tree_scan_bg<H: OpenHook>(
    raw_root: &[u8],
    w_opts: &ScanOpts,
    start_ns: usize,
    plan: heme_walk::FdPlan,
    prog: &SlowProgress,
    hook: &H,
    done: &sync::WaitFlag,
) -> (Tree, Scanner) {
    let _notify = done.on_drop();
    let (mut tree, mut sc) = scanner_start_with_hook(raw_root, w_opts.clone_opts(), start_ns, hook);
    prog.clear_active(0);
    while sc.is_active()
        && !prog.is_cancelled()
        && step_scanner_with_prog(&mut sc, &mut tree, 0, plan, prog, hook)
    {}
    prog.finish();
    (tree, sc)
}

pub fn step_scanner_inner(sc: &mut Scanner, tree: &mut Tree, show_progress: bool) -> bool {
    if sc.done {
        return false;
    }
    if sc.pending.is_empty() {
        sc.done = true;
        sc.ticket_nodes.clear();
        sc.elapsed_ms = (now_ns() - sc.start_ns) / 1_000_000;
        return false;
    }
    let deadline_ns: usize = 0;
    let plan = heme_walk::compute_fd_plan_reserved(scan_threads(&sc.opts), CLI_FD_RESERVE);
    let prog = SlowProgress::new(
        plan.workers,
        sc.start_ns,
        SLOW_SCAN_INTERVAL_NS,
        show_progress,
    );
    if !show_progress {
        let progressed = step_scanner_with_prog(sc, tree, deadline_ns, plan, &prog, &NoOpenHook {});
        return progressed;
    }
    let batch = take_seed_batch(&mut sc.pending);
    let sh = steal_shared(batch, sc.next_ticket, plan.workers, deadline_ns);
    let root_dev = sc.root_dev;
    let pin_budget = plan.pin_budget;
    let w_opts = sc.opts.clone_opts();
    let done = sync::WaitFlag::new();
    let outs = thread::scope(|scope| {
        let t = scope.spawn(|| {
            run_tree_step_bg(
                plan.workers,
                &w_opts,
                root_dev,
                pin_budget,
                &sh,
                &prog,
                &done,
            )
        });
        wait_progress_stderr(&done, &prog);
        joined(t)
    });
    let (final_tk, chan_rem) = sh.finish();
    sc.next_ticket = final_tk;
    sc.pending.extend(chan_rem);
    let progressed = apply_tree_outputs(sc, tree, &outs, sc.next_ticket);
    for res in outs {
        sc.pending.extend(res.leftover);
    }
    if sc.pending.is_empty() {
        sc.done = true;
        sc.ticket_nodes.clear();
        sc.elapsed_ms = (now_ns() - sc.start_ns) / 1_000_000;
        tree.finalize_hardlinks();
    }
    progressed
}

/// Probes and scans an entire `Tree` inside a background `Tasks.fork` while the caller runs the
/// 0-FD `WaitFlag.wait_timeout` heartbeat loop, covering root-probe stalls as well as worker stalls.
pub fn scan_tree_bytes_with_hooks<H: OpenHook, P: ProgressSink>(
    raw_root: &[u8],
    opts_in: ScanOpts,
    interval_ns: usize,
    hook: &H,
    ps: &mut ProgressOut<P>,
) -> (Tree, Scanner) {
    let start_ns = now_ns();
    let plan = heme_walk::compute_fd_plan_reserved(scan_threads(&opts_in), CLI_FD_RESERVE);
    if !opts_in.show_progress {
        let prog = SlowProgress::new(plan.workers, start_ns, interval_ns, false);
        let (mut tree, mut sc) = scanner_start_with_hook(raw_root, opts_in, start_ns, hook);
        // One step assembles one bounded batch of seeds, so the scan runs as many as it takes.
        while sc.is_active() && step_scanner_with_prog(&mut sc, &mut tree, 0, plan, &prog, hook) {}
        return (tree, sc);
    }
    let prog = SlowProgress::new(plan.workers, start_ns, interval_ns, true);
    prog.set_active(0, raw_root, start_ns);
    let done = sync::WaitFlag::new();

    thread::scope(|scope| {
        let t = scope
            .spawn(|| run_tree_scan_bg(raw_root, &opts_in, start_ns, plan, &prog, hook, &done));
        let mut line = Vec::new();
        while let Some(ts) = wait_progress_next(&done, &prog, &mut line) {
            ps.emit(&line[..], ts);
        }
        match t.join() {
            Ok(value) => value,
            Err(_) => (Tree::new(".", ".", 0, 0, 0, 0), Scanner::idle()),
        }
    })
}

pub fn scan_tree_bytes_with_progress(raw_root: &[u8], opts_in: ScanOpts) -> (Tree, Scanner) {
    let mut ps = ProgressOut::<NoProgressSink>::Stderr;
    scan_tree_bytes_with_hooks(
        raw_root,
        opts_in,
        SLOW_SCAN_INTERVAL_NS,
        &NoOpenHook {},
        &mut ps,
    )
}

impl Scanner {
    pub fn scan_all(&mut self, tree: &mut Tree) {
        let show = self.opts.show_progress;
        // Each step drains one bounded batch; a cancelled or stalled step (no progress) stops here.
        while self.is_active() {
            if !step_scanner_inner(self, tree, show) && self.is_active() {
                break;
            }
        }
    }
}

/// The queue of a walk that starts with `seeds` and ends at `deadline_ns`, where 0 is never.
pub fn steal_shared(
    seeds: Vec<heme_walk::DirJob>,
    next_ticket: u32,
    workers: usize,
    deadline_ns: usize,
) -> heme_walk::StealShared {
    let left = std::time::Duration::from_nanos(deadline_ns.saturating_sub(now_ns()) as u64);
    let deadline = (deadline_ns != 0).then(|| std::time::Instant::now() + left);
    let config = heme_walk::StealConfig { workers, deadline };
    heme_walk::StealShared::new(seeds, next_ticket, config)
}
