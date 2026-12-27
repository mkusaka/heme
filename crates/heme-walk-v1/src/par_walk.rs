//! The work-stealing parts of a parallel walk (`StealShared`, `StealWorker`, `DirJob`), the plan
//! of its descriptors (`FdPlan`), and the bank of ignore rules that queued directories inherit
//! (`DigBank`). The tool owns the loop over a directory's entries.

use crate::os::{DirFd, DirPin, DirPinPool, cpu_count, nofile_soft_limit};
use crate::raw_walk::{DirIgnore, RootIgnore, build_root_ignore};
use crate::walk::{DirMeta, GitIgnorePolicy, IgnoreOptions, ToolIgnore};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

/// The most workers of one walk.
pub const MAX_WORKERS: usize = 32;

/// How many workers run, and how many parent directories each may keep open.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FdPlan {
    pub workers: usize,
    pub pin_budget: u32,
}

/// Plans a walk within `nofile_soft` descriptors, of which `reserve` are not for it. `requested`
/// 0 means one worker per CPU.
pub fn compute_fd_plan_for_reserved(
    requested: usize,
    cpu_count: usize,
    nofile_soft: u64,
    reserve: u64,
) -> FdPlan {
    let wanted = if requested == 0 { cpu_count } else { requested };
    let wanted = wanted.clamp(1, MAX_WORKERS) as u64;
    let avail = if nofile_soft > reserve {
        nofile_soft - reserve
    } else {
        2
    };
    // Each worker needs one descriptor for its directory and one for that directory's parent.
    let workers = wanted.min((avail / 2).max(1));
    let spare = avail.saturating_sub(workers * 2 + 2);
    let pins = spare.min((workers * 4).max(40));
    FdPlan {
        workers: workers as usize,
        pin_budget: (pins / workers) as u32,
    }
}

/// [`compute_fd_plan_for_reserved`] with the four descriptors a command line tool needs.
pub fn compute_fd_plan_for(requested: usize, cpu_count: usize, nofile_soft: u64) -> FdPlan {
    compute_fd_plan_for_reserved(requested, cpu_count, nofile_soft, 4)
}

/// The plan for this process, with `reserve` descriptors left for other uses.
pub fn compute_fd_plan_reserved(requested: usize, reserve: u64) -> FdPlan {
    compute_fd_plan_for_reserved(requested, cpu_count(), nofile_soft_limit(), reserve)
}

/// The plan for this process.
pub fn compute_fd_plan(requested: usize) -> FdPlan {
    compute_fd_plan_reserved(requested, 4)
}

/// One directory to visit. All its paths are parts of one allocation.
#[derive(Clone, Debug)]
pub struct DirJob {
    pub ticket: u32,
    pub parent_ticket: u32,
    /// The position among the children of the parent.
    pub entry_ord: u32,
    pub depth: u32,
    /// The parent directory in the pool of the worker that queued the job.
    pub parent_pin: Option<DirPin>,
    /// Free for the tool: `hdu` keeps the device here, `hfd` the index of the root.
    pub known_dev: u64,
    /// Free for the tool: `hdu` keeps the directory's own size here, `hfd` its ignore rules.
    pub pre_own_dsize: u64,
    /// The full path and a NUL.
    pub path_cstr: Vec<u8>,
    /// Where the leaf name starts in `path_cstr`.
    pub leaf_off: u32,
    /// Where the path relative to the root starts in `path_cstr`.
    pub rel_off: u32,
    pub need_own_stat: bool,
    pub follow_self: bool,
    pub known_ino: u64,
    /// The device and inode of every directory from the root to the parent. A depth is small, so
    /// each job has its own copy, and any worker can reject a cycle.
    pub ancestors: Vec<(u64, u64)>,
}

impl DirJob {
    /// The job of the root `open_path`.
    pub fn root(open_path: &[u8], known_dev: u64, pre_own_dsize: u64, follow_self: bool) -> DirJob {
        let end = open_path.len() as u32;
        DirJob {
            ticket: 0,
            parent_ticket: 0,
            entry_ord: 0,
            depth: 0,
            parent_pin: None,
            known_dev,
            pre_own_dsize,
            path_cstr: crate::new_cstr(open_path),
            leaf_off: end,
            rel_off: end,
            need_own_stat: false,
            follow_self,
            known_ino: 0,
            ancestors: Vec::new(),
        }
    }

    /// The length of the path without its NUL.
    #[inline]
    pub fn full_len(&self) -> usize {
        self.path_cstr.len().saturating_sub(1)
    }

    /// The path without its NUL.
    #[inline]
    pub fn full_path(&self) -> &[u8] {
        &self.path_cstr[..self.full_len()]
    }

    /// The path below the root. Empty for the root.
    #[inline]
    pub fn rel_path(&self) -> &[u8] {
        &self.full_path()[self.rel_off as usize..]
    }

    /// The length of the leaf name.
    #[inline]
    pub fn leaf_len(&self) -> usize {
        self.full_len().saturating_sub(self.leaf_off as usize)
    }

    /// The job of the child `raw_leaf`.
    pub fn child(
        &self,
        ticket: u32,
        entry_ord: u32,
        raw_leaf: &[u8],
        known_dev: u64,
        pre_own_dsize: u64,
        need_own_stat: bool,
    ) -> DirJob {
        let path_cstr = crate::join_path_cstr(&self.path_cstr, raw_leaf);
        let leaf_off = (path_cstr.len() - 1 - raw_leaf.len()) as u32;
        DirJob {
            ticket,
            parent_ticket: self.ticket,
            entry_ord,
            depth: self.depth + 1,
            parent_pin: None,
            known_dev,
            pre_own_dsize,
            path_cstr,
            leaf_off,
            rel_off: if self.depth == 0 {
                leaf_off
            } else {
                self.rel_off
            },
            need_own_stat,
            follow_self: false,
            known_ino: 0,
            ancestors: self.ancestors.clone(),
        }
    }

    /// Adds the identity of the parent to the chain of a child.
    pub fn push_ancestor(&mut self, dev: u64, ino: u64) {
        self.ancestors.push((dev, ino));
    }

    /// Whether this directory is one of its own ancestors, through a bind mount or a link.
    pub fn ancestor_has(&self, dev: u64, ino: u64) -> bool {
        self.ancestors.contains(&(dev, ino))
    }

    /// Opens the directory: relative to the parent when that is still open, else to the root.
    pub fn open(
        &self,
        root_dir: &DirFd,
        parent_dir: Option<&DirFd>,
        pins: &DirPinPool,
        follow: bool,
    ) -> Result<DirFd, crate::Errno> {
        let pinned = self.parent_pin.and_then(|pin| pins.get(pin).ok());
        if let Some(parent) = parent_dir.or(pinned) {
            let leaf =
                crate::os::cstr_in(&self.path_cstr, self.leaf_off as usize, self.leaf_len())?;
            return parent.open_dir_at(leaf, follow);
        }
        crate::open_dir_under_opt(root_dir, &self.path_cstr, self.rel_off as usize, follow)
    }
}

/// A job, and its parent directory when that is still open for it alone.
pub struct ActiveDirJob {
    pub job: DirJob,
    pub parent_dir: Option<DirFd>,
}

impl From<DirJob> for ActiveDirJob {
    fn from(job: DirJob) -> Self {
        ActiveDirJob {
            job,
            parent_dir: None,
        }
    }
}

/// What stays the same during a walk.
#[derive(Clone, Copy, Debug)]
pub struct StealConfig {
    pub workers: usize,
    /// When the walk stops, if ever.
    pub deadline: Option<Instant>,
}

/// The queue between workers. After it is closed nothing can be sent, but what is in it is still
/// received.
struct Queue {
    jobs: VecDeque<DirJob>,
    closed: bool,
}

/// What the workers of one walk share.
pub struct StealShared {
    queue: Mutex<Queue>,
    ready: Condvar,
    /// Directories that are queued or in work. The walk ends at 0.
    pub(crate) outstanding: AtomicU64,
    /// Workers that wait for a job.
    pub(crate) idle: AtomicU32,
    next_ticket: AtomicU32,
    config: StealConfig,
}

/// A worker that panics takes the whole walk down, so a poisoned lock holds nothing half done.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl StealShared {
    /// A walk that starts with `seeds`, the last one first.
    pub fn new(seeds: Vec<DirJob>, initial_next_ticket: u32, config: StealConfig) -> StealShared {
        StealShared {
            outstanding: AtomicU64::new(seeds.len() as u64),
            queue: Mutex::new(Queue {
                jobs: seeds.into_iter().rev().collect(),
                closed: false,
            }),
            ready: Condvar::new(),
            idle: AtomicU32::new(0),
            next_ticket: AtomicU32::new(initial_next_ticket),
            config,
        }
    }

    pub fn config(&self) -> StealConfig {
        self.config
    }

    /// Reserves `count` tickets in a row and returns the first.
    #[inline]
    pub fn alloc_tickets(&self, count: u32) -> u32 {
        self.next_ticket.fetch_add(count, Ordering::Relaxed)
    }

    /// The next ticket and the jobs nobody took, once every worker has ended.
    pub fn finish(self) -> (u32, Vec<DirJob>) {
        let queue = self.queue.into_inner();
        let queue = queue.unwrap_or_else(PoisonError::into_inner);
        (self.next_ticket.into_inner(), queue.jobs.into())
    }

    /// Ends the walk: every waiting worker returns once the queue is empty.
    pub fn close(&self) {
        lock(&self.queue).closed = true;
        self.ready.notify_all();
    }

    #[cfg(test)]
    pub(crate) fn queue_state(&self) -> (usize, bool) {
        let queue = lock(&self.queue);
        (queue.jobs.len(), queue.closed)
    }

    /// Queues `job`, or gives it back when the walk has ended.
    #[expect(clippy::result_large_err, reason = "the error is the job itself")]
    fn send(&self, job: DirJob) -> Result<(), DirJob> {
        let mut queue = lock(&self.queue);
        if queue.closed {
            return Err(job);
        }
        queue.jobs.push_back(job);
        drop(queue);
        self.ready.notify_one();
        Ok(())
    }

    fn recv(&self) -> Option<DirJob> {
        let mut queue = lock(&self.queue);
        loop {
            if let Some(job) = queue.jobs.pop_front() {
                return Some(job);
            }
            if queue.closed {
                return None;
            }
            queue = self
                .ready
                .wait(queue)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Counts `count` directories as done without a visit.
    fn forget(&self, count: usize) {
        self.outstanding.fetch_sub(count as u64, Ordering::AcqRel);
    }

    /// Counts one directory as done. Returns `true` when it was the last, which ends the walk.
    pub fn finish_dir(&self) -> bool {
        let last = self.outstanding.fetch_sub(1, Ordering::AcqRel) == 1;
        if last {
            self.close();
        }
        last
    }

    #[inline]
    fn has_idle(&self) -> bool {
        self.idle.load(Ordering::Relaxed) > 0
    }
}

/// One worker. Its own stack needs no lock: it takes the newest job from it, and gives the oldest
/// half away when another worker waits.
pub struct StealWorker {
    pub pins: DirPinPool,
    pin_budget: u32,
    local_stack: VecDeque<DirJob>,
    /// Jobs that nobody will do, because the walk has ended.
    leftover: Vec<DirJob>,
}

/// Gives the pin of `job` back.
pub fn detach_job_pin(job: &mut DirJob, pins: &mut DirPinPool) {
    if let Some(pin) = job.parent_pin.take() {
        pins.release(pin);
    }
}

impl StealWorker {
    /// A worker that keeps at most `pin_budget` parent directories open.
    pub fn new(pin_budget: u32) -> StealWorker {
        StealWorker {
            pins: DirPinPool::new(pin_budget),
            pin_budget,
            local_stack: VecDeque::new(),
            leftover: Vec::new(),
        }
    }

    fn send_or_keep(&mut self, shared: &StealShared, mut job: DirJob) {
        // Another worker cannot use a directory pinned here.
        detach_job_pin(&mut job, &mut self.pins);
        if let Err(job) = shared.send(job) {
            self.leftover.push(job);
            shared.forget(1);
        }
    }

    /// Gives the shallower half of the stack away when another worker waits.
    fn donate_half(&mut self, shared: &StealShared) {
        if shared.config.workers <= 1 || self.local_stack.is_empty() || !shared.has_idle() {
            return;
        }
        let keep = self.local_stack.len() / 2;
        let give = self.local_stack.len() - keep;
        // The newest of the jobs to give goes first.
        let mut donated: Vec<DirJob> = self.local_stack.drain(..give).collect();
        while let Some(job) = donated.pop() {
            self.send_or_keep(shared, job);
        }
    }

    /// The next job: `cur_active`, else the newest of this worker, else one from the queue.
    /// `before_wait` runs once before the worker may block, so that it can flush its output.
    /// `None` when the walk has ended.
    pub fn next_job(
        &mut self,
        shared: &StealShared,
        cur_active: Option<ActiveDirJob>,
        before_wait: impl FnOnce(),
    ) -> Option<ActiveDirJob> {
        if shared
            .config
            .deadline
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            let before = self.leftover.len();
            self.abandon(cur_active);
            shared.forget(self.leftover.len() - before);
            shared.close();
            return None;
        }
        self.donate_half(shared);
        if cur_active.is_some() {
            return cur_active;
        }
        if let Some(job) = self.local_stack.pop_back() {
            return Some(job.into());
        }
        before_wait();
        let counts = shared.config.workers > 1;
        if counts {
            shared.idle.fetch_add(1, Ordering::AcqRel);
        }
        let job = shared.recv();
        if counts {
            shared.idle.fetch_sub(1, Ordering::AcqRel);
        }
        job.map(ActiveDirJob::from)
    }

    /// Moves every job of this worker to `leftover`, without its open directories.
    fn abandon(&mut self, cur_active: Option<ActiveDirJob>) {
        let newest_first = std::iter::from_fn(|| self.local_stack.pop_back());
        for mut job in cur_active
            .map(|active| active.job)
            .into_iter()
            .chain(newest_first)
        {
            detach_job_pin(&mut job, &mut self.pins);
            self.leftover.push(job);
        }
    }

    /// Queues the children found in the open directory `dir`, whose job is thereby done, and
    /// returns the one this worker goes on with: the last. `child_jobs` is empty afterwards. The
    /// others are queued before that one is opened, so a slow open does not hold them back.
    ///
    /// Near the root every child is shared at once. Deeper, some are shared when another worker
    /// waits and this one has nothing else to give. The rest stay here, and `dir` stays open for
    /// them while the budget lasts.
    pub fn dispatch_children(
        &mut self,
        shared: &StealShared,
        parent_depth: u32,
        dir: DirFd,
        child_jobs: &mut Vec<DirJob>,
    ) -> Option<ActiveDirJob> {
        let Some(mut next) = child_jobs.pop() else {
            drop(dir);
            shared.finish_dir();
            return None;
        };
        let with_dir = |job, dir| {
            Some(ActiveDirJob {
                job,
                parent_dir: Some(dir),
            })
        };
        if child_jobs.is_empty() {
            return with_dir(next, dir);
        }
        // The directory itself is done and one child takes its place.
        shared
            .outstanding
            .fetch_add(child_jobs.len() as u64, Ordering::AcqRel);
        if shared.config.workers > 1 {
            let spare_stack = self.local_stack.is_empty();
            let give = if parent_depth == 0 || (parent_depth == 1 && spare_stack) {
                child_jobs.len()
            } else if spare_stack && shared.has_idle() {
                child_jobs.len().div_ceil(2)
            } else {
                0
            };
            for _ in 0..give {
                if let Some(job) = child_jobs.pop() {
                    self.send_or_keep(shared, job);
                }
            }
            if child_jobs.is_empty() {
                return with_dir(next, dir);
            }
        }
        let mut parent_dir = Some(dir);
        if self.pins.pinned_count() < self.pin_budget
            && let Some(dir) = parent_dir.take()
        {
            let pin = self.pins.pin_or_close(dir, child_jobs.len() as u32 + 1);
            for job in child_jobs.iter_mut() {
                job.parent_pin = pin;
            }
            next.parent_pin = pin;
        }
        self.local_stack.extend(child_jobs.drain(..).rev());
        Some(ActiveDirJob {
            job: next,
            parent_dir,
        })
    }

    /// Closes every directory of this worker and returns the jobs that nobody did.
    pub fn close(mut self, cur_active: Option<ActiveDirJob>) -> Vec<DirJob> {
        self.abandon(cur_active);
        self.leftover
    }
}

/// Builds the rules of the root `root_path`, which is open as `root_dir`.
#[expect(clippy::too_many_arguments)]
pub fn build_root_ignore_with_tool_options(
    root_path: &[u8],
    root_dir: &DirFd,
    dots: &DirMeta,
    policy: GitIgnorePolicy,
    global_ignore: Option<&[u8]>,
    tool: ToolIgnore,
    options: &IgnoreOptions,
    errors: &mut Vec<String>,
) -> RootIgnore {
    build_root_ignore(
        root_path,
        root_dir,
        dots,
        policy,
        global_ignore,
        tool,
        options,
        errors,
    )
}

/// [`extend_dir_ignore_with_tool_options`] with every ignore source.
#[expect(clippy::too_many_arguments)]
pub fn extend_dir_ignore_with_tool(
    dig: &mut DirIgnore,
    dir: &DirFd,
    display_dir: &[u8],
    dir_rel: &[u8],
    dots: &DirMeta,
    policy: GitIgnorePolicy,
    tool: ToolIgnore,
    errors: &mut Vec<String>,
) -> bool {
    let options = IgnoreOptions::default();
    dig.extend(
        dir,
        display_dir,
        dir_rel,
        dots,
        policy,
        tool,
        &options,
        errors,
    )
}

/// Adds the rules of the open directory `dir` to `dig`, and returns whether anything changed.
#[expect(clippy::too_many_arguments)]
pub fn extend_dir_ignore_with_tool_options(
    dig: &mut DirIgnore,
    dir: &DirFd,
    display_dir: &[u8],
    dir_rel: &[u8],
    dots: &DirMeta,
    policy: GitIgnorePolicy,
    tool: ToolIgnore,
    options: &IgnoreOptions,
    errors: &mut Vec<String>,
) -> bool {
    dig.extend(
        dir,
        display_dir,
        dir_rel,
        dots,
        policy,
        tool,
        options,
        errors,
    )
}

/// The ignore rules that queued jobs inherit, each state stored once however many jobs hold it.
///
/// A job carries an 8-byte id. 0 means no rules. An id holds the generation of its slot, so one
/// that was freed never reaches the state that took the slot later.
#[derive(Default)]
pub struct DigBank {
    slots: Vec<DigSlot>,
    free: Vec<u32>,
}

struct DigSlot {
    /// Odd while the slot is in use.
    generation: u32,
    dig: DirIgnore,
    refs: u64,
}

impl DigBank {
    pub fn new() -> DigBank {
        DigBank::default()
    }

    #[inline]
    fn find(&mut self, dig_id: u64) -> Option<&mut DigSlot> {
        let generation = (dig_id >> 32) as u32;
        self.slots
            .get_mut(dig_id as u32 as usize)
            .filter(|slot| slot.generation == generation && generation & 1 == 1)
    }

    /// Removes the state of `dig_id`.
    fn remove(&mut self, dig_id: u64) -> Option<DirIgnore> {
        let slot = self.find(dig_id)?;
        slot.generation = slot.generation.wrapping_add(1);
        let dig = std::mem::take(&mut slot.dig);
        self.free.push(dig_id as u32);
        Some(dig)
    }

    /// A copy of the rules of `dig_id`, or no rules for 0 and for an id that is not in use.
    pub fn snapshot(&mut self, dig_id: u64) -> DirIgnore {
        self.find(dig_id)
            .map_or_else(DirIgnore::default, |slot| slot.dig.clone_state())
    }

    /// The states that a job still holds.
    pub fn live_slots(&self) -> usize {
        self.slots.len() - self.free.len()
    }

    /// Takes one reference away. The last one frees the rules. An id that is not in use is
    /// ignored.
    pub fn release(&mut self, dig_id: u64) {
        if let Some(slot) = self.find(dig_id) {
            if slot.refs > 1 {
                slot.refs -= 1;
            } else {
                self.remove(dig_id);
            }
        }
    }

    /// Adds `extra_refs` references to an id in use.
    pub fn retain(&mut self, dig_id: u64, extra_refs: u64) {
        if let Some(slot) = self.find(dig_id) {
            slot.refs += extra_refs;
        }
    }

    /// The rules of `dig_id` for the worker that opens its directory, taking the reference of the
    /// job away.
    pub fn take(&mut self, dig_id: u64) -> DirIgnore {
        match self.find(dig_id) {
            Some(slot) if slot.refs > 1 => {
                slot.refs -= 1;
                slot.dig.clone_state()
            }
            _ => self.remove(dig_id).unwrap_or_default(),
        }
    }

    /// Stores `dig` for `init_refs` jobs and returns its id. With no job, which nobody could ever
    /// release, it stores nothing and returns 0.
    pub fn publish(&mut self, dig: DirIgnore, init_refs: u64) -> u64 {
        if init_refs == 0 {
            return 0;
        }
        let at = self.free.pop().unwrap_or_else(|| {
            self.slots.push(DigSlot {
                generation: 0,
                dig: DirIgnore::default(),
                refs: 0,
            });
            self.slots.len() as u32 - 1
        });
        let slot = &mut self.slots[at as usize];
        slot.generation = slot.generation.wrapping_add(1);
        slot.dig = dig;
        slot.refs = init_refs;
        u64::from(slot.generation) << 32 | u64::from(at)
    }

    /// Releases `old_dig_id` and stores `dig`, which may take the slot this freed.
    pub fn publish_and_release(&mut self, dig: DirIgnore, init_refs: u64, old_dig_id: u64) -> u64 {
        self.release(old_dig_id);
        self.publish(dig, init_refs)
    }
}

/// [`DigBank::release`] on a shared bank.
pub fn release_dig(bank: &Mutex<DigBank>, dig_id: u64) {
    if dig_id != 0 {
        lock(bank).release(dig_id);
    }
}

/// [`DigBank::retain`] on a shared bank.
pub fn retain_dig(bank: &Mutex<DigBank>, dig_id: u64, extra_refs: u64) {
    if dig_id != 0 && extra_refs != 0 {
        lock(bank).retain(dig_id, extra_refs);
    }
}

/// [`DigBank::publish_and_release`] on a shared bank.
pub fn publish_and_release_dig(
    bank: &Mutex<DigBank>,
    dig: DirIgnore,
    init_refs: u64,
    old_dig_id: u64,
) -> u64 {
    if init_refs == 0 {
        release_dig(bank, old_dig_id);
        return 0;
    }
    lock(bank).publish_and_release(dig, init_refs, old_dig_id)
}

/// [`DigBank::publish`] on a shared bank.
pub fn publish_dig(bank: &Mutex<DigBank>, dig: DirIgnore, init_refs: u64) -> u64 {
    publish_and_release_dig(bank, dig, init_refs, 0)
}

/// [`DigBank::take`] on a shared bank.
pub fn resolve_dig(bank: &Mutex<DigBank>, dig_id: u64) -> DirIgnore {
    if dig_id == 0 {
        return DirIgnore::default();
    }
    lock(bank).take(dig_id)
}
