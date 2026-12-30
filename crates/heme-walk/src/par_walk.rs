//! `pkg/walk/par_walk.blood`.
use crate::*;

/// Upper bound on concurrent filesystem traversal workers.
pub const MAX_WORKERS: u64 = 32;

/// Adaptive worker count and per-worker pinned parent `DirFd` budget derived from `RLIMIT_NOFILE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FdPlan {
pub workers: u64,
pub pin_budget: u32,
}
rt::shown_piece!(FdPlan);
impl std::fmt::Display for FdPlan {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "FdPlan {{ workers: {}, pin_budget: {} }}", self.workers, self.pin_budget)
}
}

/// Pure `RLIMIT_NOFILE` descriptor planner with explicit reserved FD budget (`requested == 0` uses
/// `cpu_count`). CLI passes `reserve = 4` (`nofile=17` -> `workers <= 6`, `3 + 6 * 2 = 15 <= 17`);
/// TUI passes `reserve = 7` to cover `terminal.Host`'s 2-FD `SIGWINCH` pipe + 1-FD `kqueue`/`epoll`
/// (`nofile=17` -> `workers <= 5`, `6 + 5 * 2 = 16 <= 17`).
pub fn compute_fd_plan_for_reserved(requested: u64, cpu_count: u64, nofile_soft: u64, reserve: u64) -> FdPlan {
let raw: u64 = if requested == 0 {
cpu_count
} else {
requested
};
let base_w: u64 = if raw < 1 {
1
} else if raw > MAX_WORKERS {
MAX_WORKERS
} else {
raw
};
let avail: u64 = if nofile_soft > reserve {
nofile_soft - reserve
} else {
2
};
let max_w: u64 = if avail >= 2 {
avail / 2
} else {
1
};
let workers: u64 = if base_w < max_w {
base_w
} else {
max_w
};
let active_need: u64 = workers * 2 + 2;
let raw_total: u64 = if avail > active_need {
avail - active_need
} else {
0
};
let cap_ceil: u64 = if workers * 4 > 40 {
workers * 4
} else {
40
};
let inline_cap: u64 = if raw_total > cap_ceil {
cap_ceil
} else {
raw_total
};
FdPlan { workers, pin_budget: (inline_cap / workers) as u32 }
}

/// Pure `RLIMIT_NOFILE` descriptor planner (`reserve = 4`, `requested == 0` uses `cpu_count`).
/// Under `prlimit --nofile=17`, yields `workers <= 6` and `pin_budget == 0` (`3 + 6 * 2 = 15 <= 17`).
pub fn compute_fd_plan_for(requested: u64, cpu_count: u64, nofile_soft: u64) -> FdPlan {
compute_fd_plan_for_reserved(requested, cpu_count, nofile_soft, 4)
}

/// Computes `FdPlan` with explicit `reserve` FDs from CPU affinity and `getrlimit(RLIMIT_NOFILE)`.
pub fn compute_fd_plan_reserved(requested: u64, reserve: u64) -> FdPlan {
compute_fd_plan_for_reserved(requested, rt::os::cpu_count(), rt::os::nofile_soft_limit(), reserve)
}

/// Computes `FdPlan` (`reserve = 4`) from the running process's CPU affinity and `getrlimit(RLIMIT_NOFILE)`.
pub fn compute_fd_plan(requested: u64) -> FdPlan {
compute_fd_plan_reserved(requested, 4)
}

/// Single-allocation directory traversal job: `path_cstr` holds `"<full_path>\0"`, with
/// `path_cstr[leaf_off..full_len]` (NUL-terminated at `full_len`) giving the zero-copy `openat`
/// leaf name and `path_cstr[rel_off..full_len]` giving the path relative to the scan root.
/// `ancestors` rides along with the job, so the worker that ends up running it — the one that
/// created it or one that stole it — sees the same root-to-parent identity chain.
#[derive(Clone, Debug)]
pub struct DirJob {
pub ticket: u32,
pub parent_ticket: u32,
pub entry_ord: u32,
pub depth: u32,
pub parent_pin: Option<DirPin>,
pub known_dev: u64,
pub pre_own_dsize: u64,
pub path_cstr: Bytes,
pub leaf_off: u32,
pub rel_off: u32,
pub need_own_stat: bool,
pub follow_self: bool,
/// Followed `(dev, ino)` identity when the pre-stat path skips `stat_open_dir` (deref guard).
pub known_ino: u64,
/// Root-to-parent `(dev, ino)` pairs, interleaved and cloned into every child job: a directory
/// depth is tiny (typically < 20), so carrying the chain costs a copy of a few words and lets
/// any worker reject an ancestor cycle even for a job it never walked.
pub ancestors: Vec<u64>,
}

impl DirJob {
/// Creates the root `DirJob` (`ticket == 0, depth == 0`) with a single NUL-terminated `path_cstr`.
pub fn root(open_path: &str, known_dev: u64, pre_own_dsize: u64, follow_self: bool) -> DirJob {
let mut pc: Bytes = Bytes::with_capacity(open_path.len() + 1);
rt::push_bytes(&mut pc, open_path.as_bytes());
rt::push_byte(&mut pc, 0);
let end: u32 = open_path.len() as u64 as u32;
DirJob { ticket: 0, parent_ticket: 0, entry_ord: 0, depth: 0, parent_pin: None, known_dev, pre_own_dsize, path_cstr: pc, leaf_off: end, rel_off: end, need_own_stat: false, follow_self, known_ino: 0, ancestors: Vec::new() }
}
}

impl DirJob {
/// Byte length of `j.path_cstr` excluding its trailing NUL terminator.
#[inline]
pub fn full_len(&self) -> u64 {
if !self.path_cstr.is_empty() {
self.path_cstr.len() as u64 - 1
} else {
0
}
}
}

impl DirJob {
/// Byte length of `j`'s leaf name (`path_cstr[leaf_off..full_len]`).
#[inline]
pub fn leaf_len(&self) -> u64 {
let end: u64 = self.full_len();
let lo: u64 = self.leaf_off as u64;
if end > lo {
end - lo
} else {
0
}
}
}

impl DirJob {
/// Creates a child `DirJob` under `parent` with ONE `Bytes` allocation for `"<parent><sep><raw_leaf>\0"`
/// under `flavor` (`'/'` on POSIX; `'\\'` on Windows, skipping the separator after bare drive-relative `C:`).
pub fn child_in(flavor: PathFlavor, parent: &DirJob, ticket: u32, entry_ord: u32, raw_leaf: &[u8], known_dev: u64, pre_own_dsize: u64, need_own_stat: bool) -> DirJob {
let plen: u64 = parent.full_len();
let need_sep: bool = if plen == 0 {
false
} else if matches!(flavor, PathFlavor::Windows) && plen == 2 && parent.path_cstr[1] == b':' {
false
} else {
!rt::path::is_sep_in(flavor, parent.path_cstr[(plen - 1) as usize])
};
let sep: u8 = match flavor {
PathFlavor::Windows => b'\\',
PathFlavor::Posix => b'/',
};
let cap: u64 = plen + (if need_sep {
1
} else {
0
}) + raw_leaf.len() as u64 + 1;
let mut pc: Bytes = Bytes::with_capacity(cap as usize);
if plen > 0 {
rt::push_bytes(&mut pc, &parent.path_cstr[..plen as usize]);
}
if need_sep {
rt::push_byte(&mut pc, sep);
}
let child_leaf_off: u32 = pc.len() as u64 as u32;
rt::push_bytes(&mut pc, raw_leaf);
rt::push_byte(&mut pc, 0);
let child_rel_off: u32 = if parent.depth == 0 {
child_leaf_off
} else {
parent.rel_off
};
DirJob { ticket, parent_ticket: parent.ticket, entry_ord, depth: parent.depth + 1, parent_pin: None, known_dev, pre_own_dsize, path_cstr: pc, leaf_off: child_leaf_off, rel_off: child_rel_off, need_own_stat, follow_self: false, ancestors: rt::clone_vec(&parent.ancestors), known_ino: 0 }
}
}

impl DirJob {
/// Creates a child `DirJob` under `parent` with ONE `Bytes` allocation using the host OS's path flavor.
pub fn child(&self, ticket: u32, entry_ord: u32, raw_leaf: &[u8], known_dev: u64, pre_own_dsize: u64, need_own_stat: bool) -> DirJob {
DirJob::child_in(rt::path::host_flavor(), self, ticket, entry_ord, raw_leaf, known_dev, pre_own_dsize, need_own_stat)
}
}

impl DirJob {
/// Appends `(dev, ino)` — the parent directory's own identity — to a child job's ancestor chain,
/// so the child's cycle guard covers the whole root-to-parent lineage.
pub fn push_ancestor(&mut self, dev: u64, ino: u64) {
self.ancestors.push(dev);
self.ancestors.push(ino);
}
}

impl DirJob {
/// Whether `(dev, ino)` appears on `j`'s root-to-parent chain: a bind mount of any ancestor
/// inside the tree repeats one of these pairs and is skipped instead of walked twice.
pub fn ancestor_has(&self, dev: u64, ino: u64) -> bool {
let n: u64 = self.ancestors.len() as u64;
let mut i: u64 = 0;
while i + 1 < n {
if self.ancestors[i as usize] == dev && self.ancestors[(i + 1) as usize] == ino {
return true;
}
i += 2;
}
false
}
}

/// A `DirJob` paired with an optional unpinned parent `DirFd` so relative `openat` runs strictly
/// after sibling publication and active-path recording.
#[derive(Debug)]
pub struct ActiveDirJob {
pub job: DirJob,
pub parent_dir: Option<DirFd>,
}

/// Immutable per-wave configuration carried inside the `StealShared` tuple handle.
#[derive(Clone, Copy, Debug)]
pub struct StealConfig {
pub workers: u64,
pub deadline_ns: u64,
}

/// Shared work-stealing coordinator operations over the `Shareable` tuple handle
/// `(Channel<DirJob>, Atomic<u64>, Atomic<u32>, Atomic<u32>, StealConfig)`.
#[derive(Clone, Copy, Debug)]
pub struct StealShared {
}

impl StealShared {
/// Initializes shared work-stealing state seeded with `seeds`.
pub fn new(seeds: &mut Vec<DirJob>, initial_next_ticket: u32, workers: u64, deadline_ns: u64) -> (Channel<DirJob>, Atomic<u64>, Atomic<u32>, Atomic<u32>, StealConfig) {
let seed_count: u64 = seeds.len() as u64;
let work_ch: Channel<DirJob> = rt::Channel::<DirJob>::unbounded();
while !seeds.is_empty() {
let j: DirJob = match seeds.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
let _ = work_ch.send(j);
}
(work_ch, rt::Atomic::<u64>::new(seed_count), rt::Atomic::<u32>::new(0), rt::Atomic::<u32>::new(initial_next_ticket), StealConfig { workers, deadline_ns })
}
}

impl StealShared {
/// Atomically reserves `count` contiguous directory ticket IDs, returning the base ticket ID.
#[inline]
pub fn alloc_tickets(sh: &(Channel<DirJob>, Atomic<u64>, Atomic<u32>, Atomic<u32>, StealConfig), count: u32) -> u32 {
sh.3.fetch_add(count, rt::sync::Ordering::Relaxed)
}
}

impl StealShared {
/// Consumes `sh` after workers join, returning `(final_next_ticket, unconsumed_channel_jobs)`.
pub fn finish(sh: (Channel<DirJob>, Atomic<u64>, Atomic<u32>, Atomic<u32>, StealConfig)) -> (u32, Vec<DirJob>) {
let (work_ch, outstanding, idle_workers, next_ticket, _cfg) = sh;
let final_tk: u32 = rt::Atomic::<u32>::into_inner(next_ticket);
let _ = rt::Atomic::<u64>::into_inner(outstanding);
let _ = rt::Atomic::<u32>::into_inner(idle_workers);
let rem: Vec<DirJob> = rt::Channel::<DirJob>::into_vec(work_ch);
(final_tk, rem)
}
}

/// Per-worker LIFO / shallow-half donor handle owning a linear `DirPinPool` and lock-free worker
/// queues (structurally linear via `pins`, zero mutex overhead on worker-private stack operations).
#[derive(Debug)]
pub struct StealWorker {
pub pins: DirPinPool,
pub(crate) pin_budget: u32,
pub(crate) local_stack: Vec<DirJob>,
pub(crate) leftover: Vec<DirJob>,
pub(crate) keep_scratch: Vec<DirJob>,
}

impl StealWorker {
/// Creates a `StealWorker` with `pin_budget` parent descriptor slots.
pub fn new(pin_budget: u32) -> StealWorker {
StealWorker { pins: rt::DirPinPool::new(pin_budget), pin_budget, local_stack: Vec::new(), leftover: Vec::new(), keep_scratch: Vec::new() }
}
}

/// Releases any `parent_pin` attached to `job` against `pins`.
pub fn detach_job_pin(job: &mut DirJob, pins: &DirPinPool) {
if let Some(pin) = job.parent_pin {
pins.release(pin);
job.parent_pin = None;
}
}

pub(crate) fn unwrap_job_send_err(e: SendError<DirJob>) -> DirJob {
match e {
SendError::Closed(item) => item,
SendError::Full(item) => item,
}
}

pub(crate) fn send_job_or_leftover(sh: &(Channel<DirJob>, Atomic<u64>, Atomic<u32>, Atomic<u32>, StealConfig), pins: &DirPinPool, job_in: DirJob, leftover: &mut Vec<DirJob>) {
let mut dj: DirJob = job_in;
detach_job_pin(&mut dj, pins);
if let Err(e) = sh.0.send(dj) {
dj = unwrap_job_send_err(e);
detach_job_pin(&mut dj, pins);
leftover.push(dj);
let _ = sh.1.fetch_sub(1, rt::sync::Ordering::AcqRel);
}
}

pub(crate) fn donate_half_from_worker(sh: &(Channel<DirJob>, Atomic<u64>, Atomic<u32>, Atomic<u32>, StealConfig), w: &mut StealWorker) {
let n: u64 = w.local_stack.len() as u64;
if sh.4.workers <= 1 || n == 0 {
return;
}
if sh.2.load(rt::sync::Ordering::Relaxed) == 0 {
return;
}
let give: u64 = (n + 1) / 2;
let keep_n: u64 = n - give;
buf_reserve(&mut w.keep_scratch, keep_n);
for _i in 0..keep_n {
let kj: DirJob = match w.local_stack.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
w.keep_scratch.push(kj);
}
while !w.local_stack.is_empty() {
let dj: DirJob = match w.local_stack.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
send_job_or_leftover(sh, &w.pins, dj, &mut w.leftover);
}
while !w.keep_scratch.is_empty() {
let kj: DirJob = match w.keep_scratch.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
w.local_stack.push(kj);
}
}

impl StealWorker {
/// Fetches the next `ActiveDirJob`, honoring `sh.4.deadline_ns`, donating the shallow bottom half
/// of `w.local_stack` when sibling workers are idle, and calling `before_wait` once before blocking
/// on `sh.0.recv()`.
pub fn next_job(&mut self, sh: &(Channel<DirJob>, Atomic<u64>, Atomic<u32>, Atomic<u32>, StealConfig), cur_active: Option<ActiveDirJob>, before_wait: impl FnOnce()) -> Option<ActiveDirJob> {
if sh.4.deadline_ns != 0 && now_ns() >= sh.4.deadline_ns {
match cur_active {
Some(aj) => {
let ActiveDirJob { mut job, parent_dir } = aj;
match parent_dir {
Some(d) => rt::DirFd::close_quiet(d),
None => {},
}
detach_job_pin(&mut job, &self.pins);
self.leftover.push(job);
let _ = sh.1.fetch_sub(1, rt::sync::Ordering::AcqRel);
},
None => {},
}
while !self.local_stack.is_empty() {
let mut lj: DirJob = match self.local_stack.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
detach_job_pin(&mut lj, &self.pins);
self.leftover.push(lj);
let _ = sh.1.fetch_sub(1, rt::sync::Ordering::AcqRel);
}
sh.0.close();
return None;
}
donate_half_from_worker(sh, self);
match cur_active {
Some(aj) => return Some(aj),
None => {},
}
if !self.local_stack.is_empty() {
let local_pop: Option<DirJob> = self.local_stack.pop().ok_or(NotFound {}).ok();
if let Some(lj) = &local_pop {
return Some(ActiveDirJob { job: lj.clone(), parent_dir: None });
}
}
before_wait();
if sh.4.workers > 1 {
let _ = sh.2.fetch_add(1, rt::sync::Ordering::AcqRel);
}
let recv_res: Option<DirJob> = sh.0.recv().ok();
if sh.4.workers > 1 {
let _ = sh.2.fetch_sub(1, rt::sync::Ordering::AcqRel);
}
match &recv_res {
Some(j) => Some(ActiveDirJob { job: j.clone(), parent_dir: None }),
None => None,
}
}
}

impl StealWorker {
/// Marks one failed-open directory job completed; returns `true` when all outstanding work is done.
pub fn finish_failed_dir(sh: &(Channel<DirJob>, Atomic<u64>, Atomic<u32>, Atomic<u32>, StealConfig)) -> bool {
if sh.1.fetch_sub(1, rt::sync::Ordering::AcqRel) == 1 {
sh.0.close();
true
} else {
false
}
}
}

impl StealWorker {
/// Dispatches `child_jobs` discovered under open `dir` WITHOUT calling `openat` on the
/// continuation child: sibling `DirJob`s are published or queued first, and `dir` is handed
/// forward via `ActiveDirJob.parent_dir` (or pinned in `w.pins` when spare budget exists) so
/// `self_job` always opens via `openat` and a worker stalling in `openat` never strands siblings.
pub fn dispatch_children(&mut self, sh: &(Channel<DirJob>, Atomic<u64>, Atomic<u32>, Atomic<u32>, StealConfig), parent_depth: u32, dir: DirFd, child_jobs: &mut Vec<DirJob>) -> (bool, Option<ActiveDirJob>) {
let m: u64 = child_jobs.len() as u64;
if m == 0 {
rt::DirFd::close_quiet(dir);
return (StealWorker::finish_failed_dir(sh), None);
}
if m == 1 {
let only: DirJob = match child_jobs.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => {
rt::DirFd::close_quiet(dir);
return (StealWorker::finish_failed_dir(sh), None);
}, };
return (false, Some(ActiveDirJob { job: only, parent_dir: Some(dir) }));
}
let _ = sh.1.fetch_add(m - 1, rt::sync::Ordering::AcqRel);
let mut self_job: DirJob = match child_jobs.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => {
rt::DirFd::close_quiet(dir);
return (false, None);
}, };
if sh.4.workers > 1 {
if parent_depth == 0 || (parent_depth == 1 && self.local_stack.is_empty()) {
while !child_jobs.is_empty() {
let cj: DirJob = match child_jobs.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
send_job_or_leftover(sh, &self.pins, cj, &mut self.leftover);
}
return (false, Some(ActiveDirJob { job: self_job, parent_dir: Some(dir) }));
}
if self.local_stack.is_empty() && sh.2.load(rt::sync::Ordering::Relaxed) > 0 {
let give: u64 = (child_jobs.len() as u64 + 1) / 2;
for _i in 0..give {
let cj: DirJob = match child_jobs.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
send_job_or_leftover(sh, &self.pins, cj, &mut self.leftover);
}
if child_jobs.is_empty() {
return (false, Some(ActiveDirJob { job: self_job, parent_dir: Some(dir) }));
}
}
}
if self.pin_budget > 0 && self.pins.pinned_count() < self.pin_budget {
let need_refs: u32 = child_jobs.len() as u64 as u32 + 1;
let pin_opt: Option<DirPin> = self.pins.pin_or_close(dir, need_refs);
if let Some(pin) = pin_opt {
for i in 0..child_jobs.len() as u64 {
child_jobs[i as usize].parent_pin = Some(pin);
}
self_job.parent_pin = Some(pin);
}
buf_reserve(&mut self.local_stack, child_jobs.len() as u64);
while !child_jobs.is_empty() {
let cj: DirJob = match child_jobs.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
self.local_stack.push(cj);
}
return (false, Some(ActiveDirJob { job: self_job, parent_dir: None }));
}
buf_reserve(&mut self.local_stack, child_jobs.len() as u64);
while !child_jobs.is_empty() {
let cj: DirJob = match child_jobs.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
self.local_stack.push(cj);
}
(false, Some(ActiveDirJob { job: self_job, parent_dir: Some(dir) }))
}
}

impl StealWorker {
/// Closes any leftover `cur_active` and `w.pins`, returning unscheduled `leftover` jobs.
pub fn close(self, cur_active: Option<ActiveDirJob>) -> Vec<DirJob> {
let StealWorker { pins, pin_budget: _, local_stack: ls0, leftover: lo0, keep_scratch } = self;
let _ = keep_scratch;
let mut local_stack: Vec<DirJob> = ls0;
let mut leftover: Vec<DirJob> = lo0;
match cur_active {
Some(oa) => {
let ActiveDirJob { job: mut oj, parent_dir: op } = oa;
match op {
Some(od) => rt::DirFd::close_quiet(od),
None => {},
}
detach_job_pin(&mut oj, &pins);
leftover.push(oj);
},
None => {},
}
while !local_stack.is_empty() {
let mut lj: DirJob = match local_stack.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
detach_job_pin(&mut lj, &pins);
leftover.push(lj);
}
for i in 0..leftover.len() as u64 {
if let Some(pin) = leftover[i as usize].parent_pin {
pins.release(pin);
leftover[i as usize].parent_pin = None;
}
}
rt::DirPinPool::close(pins);
leftover
}
}

/// Builds the immutable `RootIgnore` for `root_path` honoring `tool` and `iopts`.
pub fn build_root_ignore_with_tool_options(root_path: &[u8], root_dir: &DirFd, dots: DirMeta, policy: GitIgnorePolicy, global_ignore: &Option<Str>, tool: ToolIgnore, iopts: IgnoreOptions, errors: &mut Vec<Str>) -> RootIgnore {
let report_non_utf8: bool = tool_reports_non_utf8(tool, iopts);
let mut root: Ignore = Ignore::empty();
let mut global: Ignore = Ignore::empty();
let mut global_loaded: bool = false;
let mut in_repo: bool = false;
let mut bad: Option<Str> = None;
let mut cache = new_ancestor_cache();
raw_load_root_ignores_into(&mut root, &mut global, &mut global_loaded, &mut in_repo, &mut cache, CacheMode::Bypass, root_path, dots.local_git, policy, global_ignore, true, tool, iopts, &mut bad, errors);
load_open_dir_ignores_into(&mut root, root_dir, root_path, b"", dots, policy, in_repo, false, report_non_utf8, tool, iopts, &mut bad, errors);
RootIgnore { root, global, custom: Ignore::empty(), in_repo, custom_on: !iopts.no_ignore_files, custom_fold: iopts.ignore_file_case_insensitive }
}

/// Extends per-directory nested ignore state `dig` from open subdirectory `dir` honoring `tool`
/// (`.rgignore` vs `.fdignore`) and `rg`'s default ignore sources; returns `true` iff `dig` changed.
pub fn extend_dir_ignore_with_tool(dig: &mut DirIgnore, dir: &DirFd, display_dir: &[u8], dir_rel: &[u8], dots: DirMeta, policy: GitIgnorePolicy, tool: ToolIgnore, errors: &mut Vec<Str>) -> bool {
extend_dir_ignore_with_tool_options(dig, dir, display_dir, dir_rel, dots, policy, tool, IgnoreOptions::default(), errors)
}

/// Extends `dig` from open subdirectory `dir` honoring `tool` and `iopts`; returns `true` iff
/// `dig` changed.
pub fn extend_dir_ignore_with_tool_options(dig: &mut DirIgnore, dir: &DirFd, display_dir: &[u8], dir_rel: &[u8], dots: DirMeta, policy: GitIgnorePolicy, tool: ToolIgnore, iopts: IgnoreOptions, errors: &mut Vec<Str>) -> bool {
let dot_on: bool = !iopts.no_ignore_dot;
let has_tool: bool = dot_on && matches!(tool_present_in(tool, dots), Some(_));
if matches!(dots.local_git, None) && !dots.has_gitignore && !(dot_on && dots.has_ignore) && !has_tool {
return false;
}
let prev_repo: bool = dig.in_repo;
let prev_hide: bool = dig.hide_root_git;
let enter_nested_git: bool = matches!(dots.local_git, Some(_)) && !matches!(policy, GitIgnorePolicy::Never);
let isolate_nested_git: bool = enter_nested_git && isolates_nested_git(policy);
if enter_nested_git {
dig.in_repo = true;
if isolate_nested_git {
dig.hide_root_git = true;
}
}
let want_gi: bool = dots.has_gitignore && !matches!(policy, GitIgnorePolicy::Never) && (dig.in_repo || matches!(policy, GitIgnorePolicy::Always));
if !enter_nested_git && !want_gi && !(dot_on && dots.has_ignore) && !has_tool {
return dig.in_repo != prev_repo || dig.hide_root_git != prev_hide;
}
let report_non_utf8: bool = tool_reports_non_utf8(tool, iopts);
let mut bad: Option<Str> = None;
if !dig.ig_slot.is_empty() {
let prev_rules: u64 = dig.ig_slot[0].rules.len() as u64;
let prev_raw: u64 = dig.ig_slot[0].raw_rules.len() as u64;
let prev_floor: u64 = dig.ig_slot[0].peek_repo();
if isolate_nested_git {
let _ = dig.ig_slot[0].enter_repo();
}
{ let in_repo = dig.in_repo; load_open_dir_ignores_into(&mut dig.ig_slot[0], dir, display_dir, dir_rel, dots, policy, in_repo, enter_nested_git, report_non_utf8, tool, iopts, &mut bad, errors) };
return dig.ig_slot[0].rules.len() as u64 != prev_rules || dig.ig_slot[0].raw_rules.len() as u64 != prev_raw || dig.ig_slot[0].peek_repo() != prev_floor || dig.in_repo != prev_repo || dig.hide_root_git != prev_hide;
}
let mut sub: Ignore = Ignore::empty();
sub.set_fold(if iopts.ignore_file_case_insensitive {
CaseMode::Insensitive
} else {
CaseMode::Sensitive
});
if isolate_nested_git {
let _ = sub.enter_repo();
}
load_open_dir_ignores_into(&mut sub, dir, display_dir, dir_rel, dots, policy, dig.in_repo, enter_nested_git, report_non_utf8, tool, iopts, &mut bad, errors);
let has_new: bool = sub.has_any_rules();
if has_new {
dig.ig_slot.push(sub);
}
has_new || dig.in_repo != prev_repo || dig.hide_root_git != prev_hide
}

/// Refcounted per-directory ignore snapshots shared by queued parallel walk jobs: one `DirIgnore`
/// per unique inherited state instead of a deep clone per pending child. A kernel-scale tree stacks
/// gitignore rules down thousands of directories, so an accumulated copy in every queued job cost
/// several MiB of duplicated rule bytes; a job carries an 8-byte snapshot id and a worker clones the
/// state only when it opens that directory.
///
/// An id is the raw word of a [[std.SlotMap.Key]], which is never `0`, so `0` can mean "no rules".
/// Freeing a snapshot ends its id for good: a stale handle from a finished job can never decrement
/// or read the unrelated snapshot that later reused its slot.
#[derive(Debug)]
pub struct DigBank {
pub(crate) snaps: SlotMap<DigSnapshot>,
}

/// One ignore state and how many queued jobs hold it, at least one while it is stored.
#[derive(Clone, Debug)]
pub(crate) struct DigSnapshot {
pub(crate) dig: DirIgnore,
pub(crate) refs: u64,
}

impl DigBank {
pub fn new() -> DigBank {
DigBank { snaps: rt::SlotMap::new() }
}
}

impl DigBank {
/// The key and current position of the snapshot `dig_id` names, or `None` for the zero handle, a
/// malformed one, and one whose snapshot was already freed.
#[inline]
pub(crate) fn find(&self, dig_id: u64) -> Option<(Key<DigSnapshot>, u64)> {
let key = rt::Key::<DigSnapshot>::from_raw(dig_id)?;
Some((key, self.snaps.index_of(key)?))
}
}

impl DigBank {
/// A copy of `dig_id`'s rules for a worker about to open that directory, or a rule-less state when
/// the handle is zero, malformed or already freed.
pub fn snapshot(&self, dig_id: u64) -> DirIgnore {
let Some((_, at)) = self.find(dig_id) else {
return DirIgnore::root(false);
};
self.snaps.values_view()[at as usize].dig.clone_state()
}
}

impl DigBank {
/// Snapshots still owned by a live job (`0` means every snapshot was released).
pub fn live_slots(&self) -> u64 {
self.snaps.len()
}
}

/// One fewer holder of `dig_id`; the last holder frees the rules. A zero, malformed or stale handle
/// and a second release of the last reference are all ignored, so no handle can double-free or
/// decrement the snapshot that reused its slot.
pub fn bank_dec_one(bank: &mut DigBank, dig_id: u64) {
let Some((key, at)) = bank.find(dig_id) else {
return;
};
let snaps = bank.snaps.values_mut();
if snaps[at as usize].refs > 1 {
snaps[at as usize].refs -= 1;
} else {
let _ = bank.snaps.remove(key);
}
}

/// One fewer queued job holds `dig_id`, under the bank's own lock.
pub fn release_dig(dig_mx: &Mutex<DigBank>, dig_id: u64) {
if dig_id == 0 {
return;
}
rt::sure(dig_mx.with(|bank: &mut DigBank| -> Result<_, std::convert::Infallible> { { bank_dec_one(bank, dig_id); Ok(()) } }));
}

/// `extra_refs` more queued jobs hold `dig_id`; a stale or freed handle is left alone rather than
/// resurrected.
pub fn retain_dig(dig_mx: &Mutex<DigBank>, dig_id: u64, extra_refs: u64) {
if dig_id == 0 || extra_refs == 0 {
return;
}
rt::sure(dig_mx.with(|bank: &mut DigBank| -> Result<_, std::convert::Infallible> { { if let Some((_, at)) = bank.find(dig_id) {
let snaps = bank.snaps.values_mut();
snaps[at as usize].refs += extra_refs;
}; Ok(()) } }));
}

impl DigBank {
/// A copy of `dig_id`'s rules for the worker about to open that directory, releasing the job's
/// own reference in the same step, so one call both reads and gives back the handle.
pub fn take(&mut self, dig_id: u64) -> DirIgnore {
let Some((key, at)) = self.find(dig_id) else {
return DirIgnore::root(false);
};
let snaps = self.snaps.values_mut();
if snaps[at as usize].refs > 1 {
snaps[at as usize].refs -= 1;
return snaps[at as usize].dig.clone_state();
}
match self.snaps.remove(key) {
Some(last) => last.dig,
None => DirIgnore::root(false),
}
}
}

impl DigBank {
/// One fewer holder of `dig_id` under the caller's own bank handle.
pub fn release(&mut self, dig_id: u64) {
bank_dec_one(self, dig_id);
}
}

impl DigBank {
/// Stores `dig` as a snapshot owned by `init_refs` jobs (no handle to release first) and answers
/// its id.
pub fn publish(&mut self, dig: DirIgnore, init_refs: u64) -> u64 {
bank_publish(self, dig, init_refs, 0)
}
}

/// Publishes `dig` as a snapshot owned by `init_refs` jobs and releases `old_dig_id` in the same
/// locked step (its slot may be the one this publish recycles).
///
/// `init_refs == 0` means no queued job will hold the result: `dig` is dropped, `old_dig_id` is
/// still released, and the answer stays `0`. Without that guard a publish would park a slot whose
/// refcount nobody can ever drop, since every entry point requires a nonzero refcount to free it,
/// leaking that slot and its rules for the rest of the walk.
pub fn publish_and_release_dig(dig_mx: &Mutex<DigBank>, dig: DirIgnore, init_refs: u64, old_dig_id: u64) -> u64 {
if init_refs == 0 {
release_dig(dig_mx, old_dig_id);
return 0;
}
let mut slot: Option<DirIgnore> = Some(dig);
rt::sure(dig_mx.with(|bank: &mut DigBank| -> Result<_, std::convert::Infallible> {
let d: DirIgnore = match std::mem::replace(&mut slot, None) {
Some(v) => v,
None => DirIgnore::root(false),
};
Ok(bank_publish(bank, d, init_refs, old_dig_id))
}))
}

/// Publishes `dig` as a snapshot owned by `init_refs` jobs and releases `old_dig_id` in the same
/// bank step (its slot may be the one this publish recycles). `init_refs == 0` drops `dig`, still
/// releases `old_dig_id`, and answers `0`: a slot whose refcount nobody can drop would otherwise
/// leak its rules for the rest of the walk.
pub fn bank_publish(bank: &mut DigBank, dig: DirIgnore, init_refs: u64, old_dig_id: u64) -> u64 {
if old_dig_id != 0 {
bank_dec_one(bank, old_dig_id);
}
if init_refs == 0 {
return 0;
}
bank.snaps.insert(DigSnapshot { dig, refs: init_refs }).raw()
}

/// Publishes `dig` owned by `init_refs` queued unsorted jobs (`0` when nobody will hold it).
pub fn publish_dig(dig_mx: &Mutex<DigBank>, dig: DirIgnore, init_refs: u64) -> u64 {
publish_and_release_dig(dig_mx, dig, init_refs, 0)
}

/// A copy of `dig_id`'s rules for the worker now opening that directory, spending the queued
/// job's own reference in the same locked step (the job hands the handle over exactly once).
pub fn resolve_dig(dig_mx: &Mutex<DigBank>, dig_id: u64) -> DirIgnore {
if dig_id == 0 {
return DirIgnore::root(false);
}
rt::sure(dig_mx.with(|bank: &mut DigBank| -> Result<_, std::convert::Infallible> { Ok(bank.take(dig_id)) }))
}
