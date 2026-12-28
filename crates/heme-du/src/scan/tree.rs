//! `apps/bdu/scan/tree.blood`.
use crate::*;

#[derive(Clone, Copy, Debug)]
pub struct ScannedDirSpan {
pub ticket: u32,
pub own: RawDirMeta,
pub entry_start: u64,
pub entry_len: u64,
pub name_start: u64,
pub name_len: u64,
}

/// Set in a packed entry's flags when its `aux` indexes [[TreeSink.extras]] instead of holding
/// a clamped mtime. `pack_flags` keeps bits 5..15 for flags, so it sits beside them.
pub const PACK_HAS_EXTRA: u16 = 0x2000;

/// One entry as a worker holds it before it reaches the tree. Every entry has its size pair, a
/// name window and its kind/exclude/extra flags; only a directory, a hardlink candidate or a
/// read error spends an [[EntryExtra]]. A 200k-file scan therefore stages 32 B/entry instead of
/// the 72 B a full `RawEntry` costs, which is most of what `--tree` and unbounded
/// `--paths-only` used to hold at their peak.
#[derive(Clone, Copy, Debug)]
pub struct PackedEntry {
pub dsize: u64,
pub asize: u64,
pub aux: u32,
pub name_off: u32,
pub name_len: u16,
pub flags: u16,
}

/// The fields a [[PackedEntry]] cannot carry: a directory's identity and child ticket (the
/// ingest builds its `DirMeta` from them), a hardlink candidate's identity, the exact mtime a
/// directory export prints, and a read error's errno.
#[derive(Clone, Copy, Debug)]
pub struct EntryExtra {
pub dev: u64,
pub ino: u64,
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
pub names: Bytes,
pub cur_own: RawDirMeta,
pub cur_entry_start: u64,
pub cur_name_start: u64,
pub deref: bool,
pub track_inodes: bool,
}

impl TreeSink {
/// `-L` makes a file's identity `(dev, ino)` even at `nlink == 1`, and a multi-operand scan
/// tracks every inode, so both ask the sink to keep an [[EntryExtra]] per file.
pub fn new(opts: &ScanOpts) -> TreeSink {
TreeSink { spans: Vec::new(), entries: Vec::new(), extras: Vec::new(), names: Bytes::new(), cur_own: RawDirMeta { own_dsize: 0, own_asize: 0, dev: 0, mtime: 0, read_err: false, flags_extra: 0, has_own: false, errno_code: 0, ino: 0 }, cur_entry_start: 0, cur_name_start: 0, deref: opts.deref, track_inodes: opts.track_inodes }
}
}

/// Rebuilds the full record the ingest reads from a packed entry and, when it has one, its extra.
pub(crate) fn unpack_entry(p: PackedEntry, extras: &[EntryExtra]) -> RawEntry {
let f: ItemFlags = ItemFlags { bits: p.flags };
let (dev, ino, mtime, nlink, child_ticket, errno): (u64, u64, i64, u32, u32, i32) = if (p.flags & PACK_HAS_EXTRA) != 0 {
let x: EntryExtra = extras[p.aux as u64 as usize];
(x.dev, x.ino, x.mtime, x.nlink, x.child_ticket, x.errno_code)
} else {
(0, 0, p.aux as i64, 1, 0, 0)
};
RawEntry { name_off: p.name_off, name_len: p.name_len, kind: f.kind(), exclude: f.exclude(), dsize: p.dsize, asize: p.asize, dev, ino, nlink, mtime, read_err: f.has(FLAG_READ_ERR), flags_extra: p.flags & 0xDFE0, child_ticket, errno_code: errno }
}

impl WalkSink for TreeSink {
fn want_mtime(&self) -> bool {
true
}
fn on_open_err(&mut self, job: &heme_walk::DirJob, own_err: RawDirMeta) {
self.spans.push(ScannedDirSpan { ticket: job.ticket, own: own_err, entry_start: self.entries.len() as u64, entry_len: 0, name_start: self.names.len() as u64, name_len: 0 });
}
fn begin_dir(&mut self, job: &heme_walk::DirJob, own: RawDirMeta) {
let _ = job.ticket;
self.cur_own = own;
self.cur_entry_start = self.entries.len() as u64;
self.cur_name_start = self.names.len() as u64;
}
fn on_dirent_err(&mut self, job: &heme_walk::DirJob, code: i32) {
let _ = job.ticket;
self.cur_own.read_err = true;
if self.cur_own.errno_code == 0 {
self.cur_own.errno_code = code;
}
}
fn on_entry(&mut self, job: &heme_walk::DirJob, cur_ord: u32, raw_leaf: &[u8], valid_utf8: bool, e: RawEntry) -> u64 {
let _ = job.ticket;
let _ = cur_ord;
let _ = valid_utf8;
let noff: u32 = (self.names.len() as u64 - self.cur_name_start) as u32;
rt::push_bytes(&mut self.names, raw_leaf);
let need_extra: bool = matches!(e.kind, EntryKind::Dir) || e.read_err || (e.ino != 0 && (e.nlink > 1 || self.deref || self.track_inodes));
let mut flags: u16 = pack_flags(e.kind, e.exclude, e.flags_extra | (if e.read_err {
FLAG_READ_ERR
} else {
0
})).bits;
let aux: u32 = if need_extra {
flags |= PACK_HAS_EXTRA;
let xi: u32 = self.extras.len() as u64 as u32;
self.extras.push(EntryExtra { dev: e.dev, ino: e.ino, mtime: e.mtime, nlink: e.nlink, child_ticket: e.child_ticket, errno_code: e.errno_code });
xi
} else {
clamp_mtime_u32(e.mtime)
};
let idx: u64 = self.entries.len() as u64;
self.entries.push(PackedEntry { dsize: e.dsize, asize: e.asize, aux, name_off: noff, name_len: raw_leaf.len() as u64 as u16, flags });
idx
}
fn on_child_ticket(&mut self, sink_idx: u64, child_ticket: u32) {
let p: PackedEntry = self.entries[sink_idx as usize];
if (p.flags & PACK_HAS_EXTRA) != 0 {
self.extras[p.aux as u64 as usize].child_ticket = child_ticket;
}
}
fn end_dir(&mut self, job: &heme_walk::DirJob, sub_count: u32, first_child_ticket: u32) {
let _ = sub_count;
let _ = first_child_ticket;
self.spans.push(ScannedDirSpan { ticket: job.ticket, own: self.cur_own, entry_start: self.cur_entry_start, entry_len: self.entries.len() as u64 - self.cur_entry_start, name_start: self.cur_name_start, name_len: self.names.len() as u64 - self.cur_name_start });
}
}

#[derive(Debug)]
pub(crate) struct TreeWorkerRes {
pub(crate) sink: TreeSink,
pub(crate) leftover: Vec<heme_walk::DirJob>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SpanRef {
pub(crate) ticket: u32,
pub(crate) worker_idx: u32,
pub(crate) span_idx: u32,
}

#[derive(Debug)]
pub struct Scanner {
pub opts: ScanOpts,
pub pending: Vec<heme_walk::DirJob>,
pub ticket_nodes: Vec<NodeId>,
pub next_ticket: u32,
pub start_ns: u64,
pub elapsed_ms: u64,
pub root_dev: u64,
pub root_errno: i32,
pub root_open_only: bool,
pub done: bool,
}

pub(crate) fn mark_dir_read_err(tree: &mut Tree, node: NodeId) {
let ni: u64 = node.raw as u64;
tree.nodes[ni as usize].flags = tree.nodes[ni as usize].flags.with(FLAG_READ_ERR);
tree.dirs[tree.nodes[ni as usize].aux as u64 as usize].scan_state = SCAN_DONE;
tree.error_count += 1;
}

impl Scanner {
pub fn idle() -> Scanner {
Scanner { opts: ScanOpts::default(), pending: Vec::new(), ticket_nodes: Vec::new(), next_ticket: 1, start_ns: 0, elapsed_ms: 0, root_dev: 0, root_errno: 0, done: true, root_open_only: false }
}
}

pub(crate) fn scanner_start_with_hook<H: OpenHook>(raw_root: &[u8], opts_in: ScanOpts, start_ns: u64, hook: &H) -> (Tree, Scanner) {
let mut opts: ScanOpts = opts_in;
let p: RootProbe = probe_root_bytes_with_hook::<H>(raw_root, &opts, true, hook);
opts.kern_dev = p.kern_dev;
let mut tree: Tree = Tree::new(&p.clean, &p.clean, p.root_dev, p.own_d, p.own_a, p.mtime);
tree.set_root_raw(&p.clean_raw);
tree.follow_root = p.follow_root;
tree.count_links = opts.count_links;
tree.deref = opts.deref;
tree.track_inodes = opts.track_inodes;
// The followed inode, so `-L link real` shares one directory identity and a root cycle guard
// compares the right target rather than the symlink's own inode.
tree.root_ino = p.root_ino;
if matches!(p.root_kind, EntryKind::Dir) {
if tree.root_ino == 0 {
if let Ok(st) = lstat_via_parent_bytes(&p.clean_raw) {
tree.root_ino = rt::sys::stat_ino(st);
}
}
tree.dirs[0].ino = tree.root_ino;
}
let mut pending: Vec<heme_walk::DirJob> = Vec::new();
let mut root_open_only: bool = false;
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
tree.diag_errors.push(ScanErrDiag { path: p.clean, code: p.root_errno });
root_open_only = true;
}
} else {
tree.nodes[0].flags = pack_flags(p.root_kind, ExcludeKind::None, p.extra);
tree.nodes[0].aux = clamp_mtime_u32(p.mtime);
tree.dir_count = 0;
match p.root_kind {
EntryKind::File => {
tree.file_count = 1;
},
EntryKind::Symlink => {
tree.symlink_count = 1;
},
EntryKind::Dir | EntryKind::Other => {},
}
}
let done: bool = pending.is_empty();
(tree, Scanner { opts, pending, ticket_nodes: vec![ROOT_ID], next_ticket: 1, start_ns, elapsed_ms: 0, root_dev: p.root_dev, root_errno: p.root_errno, root_open_only, done })
}

impl Scanner {
pub fn start_bytes(raw_root: &[u8], opts_in: ScanOpts) -> (Tree, Scanner) {
scanner_start_with_hook::<NoOpenHook>(raw_root, opts_in, now_ns(), &NoOpenHook {  })
}
}

impl Scanner {
pub fn is_active(&self) -> bool {
!self.done
}
}

impl Scanner {
pub fn stats(&self, tree: &Tree) -> ScanStats {
let ms: u64 = if self.done {
self.elapsed_ms
} else {
(now_ns() - self.start_ns) / 1_000_000
};
ScanStats { files: tree.file_count, symlinks: tree.symlink_count, dirs: tree.dir_count, errors: tree.error_count, excluded: tree.excluded_count, elapsed_ms: ms, done: self.done }
}
}

pub(crate) fn apply_tree_outputs(sc: &mut Scanner, tree: &mut Tree, outs: &Vec<TreeWorkerRes>, total_tickets: u32) -> bool {
let mut total_spans: u64 = 0;
let mut total_entries: u64 = 0;
let mut total_names: u64 = 0;
for w in 0..outs.len() as u64 {
total_spans += outs[w as usize].sink.spans.len() as u64;
total_entries += outs[w as usize].sink.entries.len() as u64;
total_names += outs[w as usize].sink.names.len() as u64;
}
if total_spans == 0 {
return false;
}
let tk_cap: u64 = total_tickets as u64;
if tk_cap > sc.ticket_nodes.len() as u64 {
{ let spare__ = tk_cap - sc.ticket_nodes.len() as u64; buf_reserve(&mut sc.ticket_nodes, spare__) };
while (sc.ticket_nodes.len() as u64) < tk_cap {
sc.ticket_nodes.push(ROOT_ID);
}
}
buf_reserve(&mut tree.nodes, total_entries);
buf_reserve(&mut tree.children, total_entries);
bytes_reserve(&mut tree.names.bytes, total_names);
buf_reserve(&mut tree.dirs, total_spans);
let mut refs: Vec<SpanRef> = Vec::with_capacity(total_spans as usize);
for w in 0..outs.len() as u64 {
for s in 0..outs[w as usize].sink.spans.len() as u64 {
refs.push(SpanRef { ticket: outs[w as usize].sink.spans[s as usize].ticket, worker_idx: w as u32, span_idx: s as u32 });
}
}
if total_spans >= 64 {
rt::sure(rt::vec_::sort_by_key(&mut refs, |&a| -> Result<_, std::convert::Infallible> { Ok(a.ticket) }));
} else {
rt::sure(rt::vec_::sort_unstable_by(&mut refs, |&a, &b| -> Result<_, std::convert::Infallible> { Ok(a.ticket.cmp(&b.ticket)) }));
}
// SAFETY: `DirAccum` has only numbers and `bool`s, and all of them are zero.
let mut accum: Vec<DirAccum> = unsafe { rt::zeroed(DirAccum { dsize: 0, asize: 0, items: 0 }, (tree.dirs.len() as u64 + total_spans) as usize) };
for i in 0..refs.len() as u64 {
let sr: SpanRef = refs[i as usize];
let w_sink = &outs[sr.worker_idx as u64 as usize].sink;
let sp: ScannedDirSpan = w_sink.spans[sr.span_idx as u64 as usize];
{ let entries = &(&w_sink.entries)[sp.entry_start as usize..(sp.entry_start + sp.entry_len) as usize]; let name_bytes = &w_sink.names[sp.name_start as usize..(sp.name_start + sp.name_len) as usize]; let parent_node = sc.ticket_nodes[sp.ticket as u64 as usize]; tree.apply_packed_span(sp.own, entries, &w_sink.extras, name_bytes, parent_node, &mut sc.ticket_nodes, &mut accum) };
}
accum.truncate(tree.dirs.len());
tree.rollup_bottom_up(&mut accum);
true
}

/// How many seeds one step dispatches. The step assembles its directories into the tree before
/// the next one starts, so a worker's staging buffer holds this much of the scan (plus whatever
/// one directory holds) instead of every entry — the tree is then the only structure whose size
/// follows the entry count.
pub const SCAN_STEP_SEEDS: u64 = 128;

/// Moves at most [[SCAN_STEP_SEEDS]] jobs off the pending stack, in the same LIFO order a worker
/// would take them, so batching never changes which directory is walked first. The batch is
/// exactly `pending[len - n .. len]` in stack order (the pops are reversed back): pushing the
/// tail straight into a batch and popping it again would reverse the step's LIFO order, which
/// reorders nested tickets and therefore hardlink crediting.
pub fn take_seed_batch(pending: &mut Vec<heme_walk::DirJob>) -> Vec<heme_walk::DirJob> {
let mut batch: Vec<heme_walk::DirJob> = Vec::with_capacity(SCAN_STEP_SEEDS as usize);
while (batch.len() as u64) < SCAN_STEP_SEEDS && !pending.is_empty() {
let j: heme_walk::DirJob = match pending.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
batch.push(j);
}
batch.reverse();
batch
}

pub(crate) fn step_scanner_with_prog<H: OpenHook>(sc: &mut Scanner, tree: &mut Tree, deadline_ns: u64, plan: heme_walk::FdPlan, prog: &SlowProgress, hook: &H) -> bool {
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
let root_dev: u64 = sc.root_dev;
let pin_budget: u32 = plan.pin_budget;
let mut w_opts: ScanOpts = sc.opts.clone_opts();
let mut peel_opts: ScanOpts = sc.opts.clone_opts();
// The peel is the only scan running, so a huge flat root stats on every core; the forked
// workers below set it back to one.
peel_opts.stat_workers = plan.workers;
w_opts.stat_workers = 1;
let mut sink0: TreeSink = TreeSink::new(&sc.opts.clone_opts());
let mut ws0: WorkerScratch = WorkerScratch::new();
peel_root_chain_into::<TreeSink, H>(&peel_opts, root_dev, deadline_ns, prog, hook, &mut sc.pending, &mut sc.next_ticket, &mut ws0, &mut sink0);
let mut outs: Vec<TreeWorkerRes> = Vec::with_capacity(plan.workers as usize);
let mut batch: Vec<heme_walk::DirJob> = take_seed_batch(&mut sc.pending);
if batch.is_empty() {
outs.push(TreeWorkerRes { sink: sink0, leftover: Vec::new() });
} else {
let sh = heme_walk::StealShared::new(&mut batch, sc.next_ticket, plan.workers, deadline_ns);
if plan.workers <= 1 {
let (sink, leftover) = run_walk_worker_with_scratch::<TreeSink, H>(0, &w_opts, root_dev, pin_budget, &sh, prog, hook, sink0, ws0);
outs.push(TreeWorkerRes { sink, leftover });
} else {
rt::tasks::scope(|scope_7__| {
let rest_t: rt::tasks::Task<'_, Result<Vec<TreeWorkerRes>, std::convert::Infallible>> = {
let sh = &sh;
let w_opts = &w_opts;
scope_7__.fork(move || -> Result<_, std::convert::Infallible> { Ok(rt::tasks::run_workers::<TreeWorkerRes>(plan.workers - 1, |k| {
let (sink, leftover) = run_walk_worker_with_hook::<TreeSink, H>(k + 1, w_opts, root_dev, pin_budget, sh, prog, hook, TreeSink::new(&w_opts.clone_opts()));
TreeWorkerRes { sink, leftover }
})) })
};
let (sink, leftover) = run_walk_worker_with_scratch::<TreeSink, H>(0, &w_opts, root_dev, pin_budget, &sh, prog, hook, sink0, ws0);
outs.push(TreeWorkerRes { sink, leftover });
for r in rt::sure(rest_t.join()) {
outs.push(r);
}
});
}
let (final_tk, chan_rem) = heme_walk::StealShared::finish(sh);
sc.next_ticket = final_tk;
for j in chan_rem {
sc.pending.push(j);
}
}
let progressed: bool = if SlowProgress::is_cancelled(prog) {
false
} else {
{ let total_tickets = sc.next_ticket; apply_tree_outputs(sc, tree, &outs, total_tickets) }
};
for w_res in outs {
let TreeWorkerRes { leftover, .. } = w_res;
for j in leftover {
sc.pending.push(j);
}
}
if sc.pending.is_empty() {
sc.done = true;
sc.ticket_nodes.clear();
sc.elapsed_ms = (now_ns() - sc.start_ns) / 1_000_000;
tree.finalize_hardlinks();
}
progressed
}

pub(crate) fn run_tree_step_bg(workers: u64, w_opts: &ScanOpts, root_dev: u64, pin_budget: u32, sh: &(Channel<heme_walk::DirJob>, Atomic<u64>, Atomic<u32>, Atomic<u32>, heme_walk::StealConfig), prog: &SlowProgress, done: &WaitFlag) -> Vec<TreeWorkerRes> {
let end_12__ = {
let n: u64 = if workers > 1 {
workers
} else {
1
};
rt::tasks::run_workers::<TreeWorkerRes>(n, |wi| {
let (sink, leftover) = run_walk_worker::<TreeSink>(wi, w_opts, root_dev, pin_budget, sh, prog, TreeSink::new(&w_opts.clone_opts()));
TreeWorkerRes { sink, leftover }
})
};
done.notify_all();
end_12__
}

/// Probes `raw_root` and scans it on the calling (background) thread, so a root stalled in the
/// kernel never blocks the thread showing progress; marks `prog` finished, then notifies `done`.
pub fn run_tree_scan_bg<H: OpenHook>(raw_root: &[u8], w_opts: &ScanOpts, start_ns: u64, plan: heme_walk::FdPlan, prog: &SlowProgress, hook: &H, done: &WaitFlag) -> (Tree, Scanner) {
let end_13__ = {
let (mut tree, mut sc) = scanner_start_with_hook::<H>(raw_root, w_opts.clone_opts(), start_ns, hook);
SlowProgress::clear_active(prog, 0);
while sc.is_active() && !SlowProgress::is_cancelled(prog) && step_scanner_with_prog::<H>(&mut sc, &mut tree, 0, plan, prog, hook) {}
SlowProgress::finish(prog);
(tree, sc)
};
done.notify_all();
end_13__
}

pub(crate) fn step_scanner_inner(sc: &mut Scanner, tree: &mut Tree, show_progress: bool) -> bool {
if sc.done {
return false;
}
if sc.pending.is_empty() {
sc.done = true;
sc.ticket_nodes.clear();
sc.elapsed_ms = (now_ns() - sc.start_ns) / 1_000_000;
return false;
}
let deadline_ns: u64 = 0;
let plan: heme_walk::FdPlan = heme_walk::compute_fd_plan_reserved(scan_threads(&sc.opts), CLI_FD_RESERVE);
let prog: SlowProgress = SlowProgress::new(plan.workers, sc.start_ns, SLOW_SCAN_INTERVAL_NS, show_progress);
if !show_progress {
let progressed: bool = step_scanner_with_prog::<NoOpenHook>(sc, tree, deadline_ns, plan, &prog, &NoOpenHook {  });
SlowProgress::close(prog);
return progressed;
}
let mut batch: Vec<heme_walk::DirJob> = take_seed_batch(&mut sc.pending);
let sh = heme_walk::StealShared::new(&mut batch, sc.next_ticket, plan.workers, deadline_ns);
let root_dev: u64 = sc.root_dev;
let pin_budget: u32 = plan.pin_budget;
let w_opts: ScanOpts = sc.opts.clone_opts();
let done: WaitFlag = rt::WaitFlag::new();
let outs: Vec<TreeWorkerRes> = rt::tasks::scope(|scope_15__| {
let t = {
let done = &done;
let prog = &prog;
let sh = &sh;
let w_opts = &w_opts;
scope_15__.fork(move || -> Result<_, std::convert::Infallible> { Ok(run_tree_step_bg(plan.workers, w_opts, root_dev, pin_budget, sh, prog, done)) })
};
wait_progress_stderr(&done, &prog);
match t.join() {
Ok(value) => value,
Err(..) => Vec::new(),
}
});
rt::WaitFlag::close(done);
SlowProgress::close(prog);
let (final_tk, chan_rem) = heme_walk::StealShared::finish(sh);
sc.next_ticket = final_tk;
for j in chan_rem {
sc.pending.push(j);
}
let progressed: bool = { let total_tickets = sc.next_ticket; apply_tree_outputs(sc, tree, &outs, total_tickets) };
for w_res in outs {
let TreeWorkerRes { leftover, .. } = w_res;
for j in leftover {
sc.pending.push(j);
}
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
pub fn scan_tree_bytes_with_hooks<H: OpenHook, P: ProgressSink>(raw_root: &[u8], opts_in: ScanOpts, interval_ns: u64, hook: &H, ps: &mut ProgressOut<P>) -> (Tree, Scanner) {
let start_ns: u64 = now_ns();
let plan: heme_walk::FdPlan = heme_walk::compute_fd_plan_reserved(scan_threads(&opts_in), CLI_FD_RESERVE);
if !opts_in.show_progress {
let prog: SlowProgress = SlowProgress::new(plan.workers, start_ns, interval_ns, false);
let (mut tree, mut sc) = scanner_start_with_hook::<H>(raw_root, opts_in, start_ns, hook);
// One step assembles one bounded batch of seeds, so the scan runs as many as it takes.
while sc.is_active() && step_scanner_with_prog::<H>(&mut sc, &mut tree, 0, plan, &prog, hook) {}
SlowProgress::close(prog);
return (tree, sc);
}
let prog: SlowProgress = SlowProgress::new(plan.workers, start_ns, interval_ns, true);
SlowProgress::set_active(&prog, 0, raw_root, start_ns);
let done: WaitFlag = rt::WaitFlag::new();
let res_pair: (Tree, Scanner) = rt::tasks::scope(|scope_20__| {
let t = {
let done = &done;
let opts_in = &opts_in;
let prog = &prog;
scope_20__.fork(move || -> Result<_, std::convert::Infallible> { Ok(run_tree_scan_bg::<H>(raw_root, opts_in, start_ns, plan, prog, hook, done)) })
};
let mut line: Bytes = Bytes::new();
while let Some(ts) = wait_progress_next(&done, &prog, &mut line) {
ProgressOut::<P>::emit(ps, &line, ts);
}
match t.join() {
Ok(value) => value,
Err(..) => (Tree::new(".", ".", 0, 0, 0, 0), Scanner::idle()),
}
});
rt::WaitFlag::close(done);
SlowProgress::close(prog);
res_pair
}

pub fn scan_tree_bytes_with_progress(raw_root: &[u8], opts_in: ScanOpts) -> (Tree, Scanner) {
let mut ps: ProgressOut<NoProgressSink> = ProgressOut::Stderr;
scan_tree_bytes_with_hooks::<NoOpenHook, NoProgressSink>(raw_root, opts_in, SLOW_SCAN_INTERVAL_NS, &NoOpenHook {  }, &mut ps)
}

impl Scanner {
pub fn scan_all(&mut self, tree: &mut Tree) {
let show: bool = self.opts.show_progress;
// Each step drains one bounded batch; a cancelled or stalled step (no progress) stops here.
while self.is_active() {
if !step_scanner_inner(self, tree, show) && self.is_active() {
break;
}
}
}
}
