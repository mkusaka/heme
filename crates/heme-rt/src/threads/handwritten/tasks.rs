//! Blood's `std.tasks`: scopes, forks, and the parallel loops on them.
//!
//! | Blood | Here |
//! | --- | --- |
//! | `scope { .. }` | `tasks::scope(\|s\| ..)` |
//! | `scope(max_concurrency = n) { .. }` | `tasks::scope_with(n, \|s\| ..)` |
//! | `fork { .. }` | `s.fork(\|\| ..)`; a body that fails returns a `Result` |
//! | `t.join()`, `t.join_ok()`, `t.cancel()` | the same |
//! | `scope_token()` | `tasks::scope_token()` |
//! | `provide { Tasks.Deterministic }` | `let _tasks = tasks::deterministic();` |
//!
//! A task runs with the layers of the thread that forked it, and in the scope that it belongs to.
//! Leaving a scope cancels it and waits for its tasks. A panic of a task goes on in the thread that
//! owns the scope, once all others have ended. In a program that aborts on a panic it ends the
//! process at once, as a trap does in Blood.
use crate::pool::{self, Live, Parker, Waiters, lock};
use crate::service::{Provided, Service, inherit};
use std::cell::RefCell;
use std::marker::PhantomData;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// What the test files of `std.tasks` declare.
#[cfg(test)]
pub(crate) use crate::made::tasks::*;

/// `PAR_MAX_RUNS`: into how many pieces a loop is split at most.
const MAX_RUNS: u64 = 64;

/// A replacement for the pool. The functions of this module ask it, when one is provided.
pub trait Tasks: Send + Sync {
    /// How many tasks run at the same time.
    fn width(&self) -> u64 {
        1
    }
    fn carrier_limit(&self) -> u64 {
        64
    }
}

static TASKS: Service<dyn Tasks> = Service::new();

/// `Tasks.Deterministic`: every task runs inside its fork, on the thread that forks.
pub struct Deterministic;
impl Tasks for Deterministic {}
impl Deterministic {
    #[must_use = "the layer goes away with this value"]
    pub fn provide() -> Provided {
        deterministic()
    }
}
/// The service, as its own module: `std.tasks.Tasks`.
#[allow(clippy::module_inception)]
pub mod tasks {
    pub use super::{Deterministic, carrier_limit, width, yield_now};
}

pub fn provide(layer: Arc<dyn Tasks>) -> Provided {
    TASKS.provide(layer)
}

pub fn deterministic() -> Provided {
    TASKS.provide_fixed(&(&Deterministic as &dyn Tasks))
}

/// `Tasks.width`: how many tasks can run at the same time.
pub fn width() -> u64 {
    TASKS.active().map_or_else(pool::width, |t| t.width())
}

/// `Tasks.carrier_limit`: how many threads can hold a task, the calling one included.
pub fn carrier_limit() -> u64 {
    (TASKS.active()).map_or_else(pool::carrier_limit, |t| t.carrier_limit())
}

pub fn yield_now() {
    if TASKS.active().is_none() {
        pool::yield_now();
    }
}

// ---- cancellation ---------------------------------------------------------------------------

struct Cancel {
    set: AtomicBool,
    /// Threads that wait in this scope or in one inside it.
    waiters: Waiters,
    outer: Option<Arc<Cancel>>,
}

impl Cancel {
    fn new(outer: Option<Arc<Cancel>>) -> Arc<Cancel> {
        Arc::new(Cancel {
            set: AtomicBool::new(false),
            waiters: Waiters::new(),
            outer,
        })
    }

    fn cancel(&self) {
        self.set.store(true, Ordering::SeqCst);
        self.waiters.wake_all();
    }

    /// This scope and those around it.
    fn chain(&self) -> impl Iterator<Item = &Cancel> {
        std::iter::successors(Some(self), |c| c.outer.as_deref())
    }

    fn is_set(&self) -> bool {
        self.chain().any(|c| c.set.load(Ordering::SeqCst))
    }
}

thread_local! {
    /// The scope that this thread runs in.
    static SCOPE: RefCell<Option<Arc<Cancel>>> = const { RefCell::new(None) };
}

/// Puts the previous scope back when dropped.
struct Entered(Option<Arc<Cancel>>);

fn enter(scope: Option<Arc<Cancel>>) -> Entered {
    Entered(SCOPE.replace(scope))
}

impl Drop for Entered {
    fn drop(&mut self) {
        SCOPE.replace(self.0.take());
    }
}

/// Tells whether a scope is cancelled, and cancels it.
#[derive(Clone)]
pub struct CancelToken(Option<Arc<Cancel>>);

/// The token of the innermost scope. Outside of all scopes, nothing is ever cancelled.
pub fn scope_token() -> CancelToken {
    CancelToken(SCOPE.with_borrow(Clone::clone))
}

/// `std.rt.cancel_scope_state`: 0 outside of all scopes, 1 in one, 2 in one that is cancelled.
pub(crate) fn scope_state() -> u8 {
    SCOPE.with_borrow(|s| s.as_ref().map_or(0, |c| 1 + u8::from(c.is_set())))
}

/// Whether the scope of this thread is cancelled.
pub fn scope_cancelled() -> bool {
    SCOPE.with_borrow(|s| s.as_ref().is_some_and(|c| c.is_set()))
}

impl CancelToken {
    pub fn cancel(&self) {
        if let Some(c) = &self.0 {
            c.cancel();
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.as_ref().is_some_and(|c| c.is_set())
    }

    /// Waits until the scope is cancelled.
    pub fn wait(&self) {
        while !self.is_cancelled() {
            self.wait_until(None);
        }
    }

    /// Waits at most `timeout_ns`. Returns whether the scope is cancelled.
    pub fn wait_timeout(&self, timeout_ns: u64) -> bool {
        let end = deadline(timeout_ns);
        while !self.is_cancelled() {
            if Instant::now() >= end {
                return false;
            }
            self.wait_until(Some(end));
        }
        true
    }

    fn wait_until(&self, end: Option<Instant>) {
        let own = Waiters::new();
        sleep_in(self.0.as_deref(), &own, end, || self.is_cancelled());
    }
}

/// The moment `ns` from now, or one that is far away.
pub(crate) fn deadline(ns: u64) -> Instant {
    let far = std::time::Duration::from_secs(1 << 32);
    let now = Instant::now();
    now.checked_add(std::time::Duration::from_nanos(ns))
        .unwrap_or(now + far)
}

/// Sleeps on `waiters`, and wakes also when the scope of this thread is cancelled. Does not sleep
/// when `ready` once everything that can change it would wake this thread.
pub(crate) fn sleep_on(waiters: &Waiters, end: Option<Instant>, ready: impl Fn() -> bool) {
    let scope = SCOPE.with_borrow(Clone::clone);
    let cancelled = || scope.as_ref().is_some_and(|c| c.is_set());
    sleep_in(scope.as_deref(), waiters, end, || ready() || cancelled());
}

fn sleep_in(
    scope: Option<&Cancel>,
    waiters: &Waiters,
    end: Option<Instant>,
    ready: impl Fn() -> bool,
) {
    let me = Parker::current();
    let chain = || scope.into_iter().flat_map(Cancel::chain);
    for c in chain() {
        c.waiters.add(&me);
    }
    pool::block_on(waiters, end, ready);
    for c in chain() {
        c.waiters.remove(&me);
    }
}

// ---- scopes ---------------------------------------------------------------------------------

/// A block that its tasks do not outlive. Made by [`scope`].
pub struct Scope<'scope, 'env: 'scope> {
    live: Arc<Live>,
    cancel: Arc<Cancel>,
    /// How many tasks may live at once, or 0.
    max: usize,
    scope: PhantomData<&'scope mut &'scope ()>,
    env: PhantomData<&'env mut &'env ()>,
}

/// The outcome of a task that has not been fetched.
struct Packet<T> {
    value: Mutex<Option<T>>,
    done: AtomicBool,
    waiters: Waiters,
}

/// Wakes the thread that joins, also when the task panics.
struct Done<'a, T>(&'a Packet<T>);

impl<T> Drop for Done<'_, T> {
    fn drop(&mut self) {
        self.0.done.store(true, Ordering::SeqCst);
        self.0.waiters.wake_all();
    }
}

/// A task of a scope. A dropped one goes on, and the scope still waits for it.
pub struct Task<'scope, T> {
    packet: Arc<Packet<T>>,
    live: Arc<Live>,
    cancel: Arc<Cancel>,
    /// Its name in the pool, or `None` if it ran inside the fork.
    id: Option<usize>,
    scope: PhantomData<&'scope mut &'scope ()>,
}

impl<T> Task<'_, T> {
    /// Waits for the task. Panics when it did.
    pub fn join(self) -> T {
        let done = || self.packet.done.load(Ordering::SeqCst);
        if let Some(id) = self.id
            && !done()
        {
            pool::join_one(&self.live, id, &self.packet.waiters, done);
        }
        let value = lock(&self.packet.value).take();
        value.unwrap_or_else(|| match self.live.take_panic() {
            Some(panic) => resume_unwind(panic),
            None => panic!("the task panicked"),
        })
    }

    /// `Task.join_ok`: the same, for a task that cannot fail.
    pub fn join_ok(self) -> T {
        self.join()
    }

    /// Cancels the scope of the task, and does not wait.
    pub fn cancel(self) {
        self.cancel.cancel();
    }
}

impl<'scope> Scope<'scope, '_> {
    /// Starts a task. With a limit on the tasks of the scope, waits for a place first.
    pub fn fork<T: Send + 'scope>(
        &'scope self,
        f: impl FnOnce() -> T + Send + 'scope,
    ) -> Task<'scope, T> {
        let packet = Arc::new(Packet {
            value: Mutex::new(None),
            done: AtomicBool::new(false),
            waiters: Waiters::new(),
        });
        let (out, cancel) = (Arc::clone(&packet), Arc::clone(&self.cancel));
        let live = Arc::clone(&self.live);
        let run = move || {
            let done = Done(&*out);
            let _scope = enter(Some(cancel));
            match catch_unwind(AssertUnwindSafe(f)) {
                Ok(value) => *lock(&done.0.value) = Some(value),
                // Before `done` tells the thread that joins, or it would find neither.
                Err(panic) => live.fail(panic),
            }
        };
        let id = if TASKS.active().is_some() {
            run();
            if let Some(panic) = self.live.take_panic() {
                resume_unwind(panic);
            }
            None
        } else {
            if self.max > 0 {
                pool::wait_place(&self.live, self.max);
            }
            let layers = inherit();
            let run = move || {
                let _layers = layers.enter();
                run();
            };
            // SAFETY: `scope_with` waits for all jobs of `live` before it returns or unwinds, and
            // `run` borrows nothing that does not outlive the scope.
            Some(unsafe { pool::fork(&self.live, Box::new(run)) })
        };
        Task {
            packet,
            live: Arc::clone(&self.live),
            cancel: Arc::clone(&self.cancel),
            id,
            scope: PhantomData,
        }
    }

    pub fn token(&self) -> CancelToken {
        CancelToken(Some(Arc::clone(&self.cancel)))
    }
}

/// An arm of `all`. A failure cancels the scope, and is marked when nothing had cancelled it before: only then it is
/// a failure of its own.
pub fn all_arm<T, E>(f: impl FnOnce() -> Result<T, E>) -> Result<T, (bool, E)> {
    f().map_err(|e| {
        let scope = scope_token();
        let own = !scope.is_cancelled();
        scope.cancel();
        (own, e)
    })
}
/// The failure that an `all` reports: marked ones first, `Cancelled` after the others, then the order of the source.
pub fn first_failure<E, const N: usize>(
    arms: [Option<(bool, E)>; N],
    cancelled: impl Fn(&E) -> bool,
) -> E {
    let first = arms
        .into_iter()
        .flatten()
        .min_by_key(|(own, e)| (!own, cancelled(e)));
    first.expect("an arm failed").1
}
/// Which arm of a `race` ended first.
pub struct Winner(AtomicU64);
impl Winner {
    #[allow(clippy::new_without_default)]
    pub const fn new() -> Self {
        Winner(AtomicU64::new(u64::MAX))
    }
    fn claim(&self, i: u64) {
        if self
            .0
            .compare_exchange(u64::MAX, i, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            scope_token().cancel();
        }
    }
    /// An arm of `race`: the first one that ends, also with a failure, wins and cancels the others.
    pub fn arm<T, E>(&self, i: u64, f: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
        let r = f();
        self.claim(i);
        r
    }
    /// An arm of `race_ok`: only a success wins.
    pub fn ok_arm<T, E>(&self, i: u64, f: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
        let r = f()?;
        self.claim(i);
        Ok(r)
    }
    /// What the winner answered, or the first arm when none won.
    pub fn pick<T, E, const N: usize>(&self, arms: [Result<T, E>; N]) -> Result<T, E> {
        let won = self.0.load(Ordering::SeqCst);
        let at = if won == u64::MAX { 0 } else { won as usize };
        arms.into_iter().nth(at).expect("one of the arms")
    }
}

/// Runs `f` with a scope for tasks. When `f` returns, cancels the scope and waits for its tasks.
pub fn scope<'env, R>(f: impl for<'scope> FnOnce(&'scope Scope<'scope, 'env>) -> R) -> R {
    scope_with(0, f)
}

/// [`scope`] with at most `max` tasks at a time, or any number for 0.
pub fn scope_with<'env, R>(
    max: u64,
    f: impl for<'scope> FnOnce(&'scope Scope<'scope, 'env>) -> R,
) -> R {
    let outer = SCOPE.with_borrow(Clone::clone);
    let s = Scope {
        live: Arc::default(),
        cancel: Cancel::new(outer),
        max: usize::try_from(max).unwrap_or(usize::MAX),
        scope: PhantomData,
        env: PhantomData,
    };
    let result = {
        let _scope = enter(Some(Arc::clone(&s.cancel)));
        catch_unwind(AssertUnwindSafe(|| f(&s)))
    };
    s.cancel.cancel();
    pool::join(&s.live);
    match (result, s.live.take_panic()) {
        (Err(panic), _) | (Ok(_), Some(panic)) => resume_unwind(panic),
        (Ok(r), None) => r,
    }
}

// ---- loops ----------------------------------------------------------------------------------

/// `par_split`: where piece `r` of `runs` begins.
fn split(n: u64, runs: u64, r: u64) -> u64 {
    let (each, more) = (n / runs, n % runs);
    each * r + r.min(more)
}

/// Runs `work(r)` for every `r` below `runs` as tasks, the one with number `here` on this thread.
/// Waits for all of them, also when the scope around is cancelled.
fn dispatch(runs: u64, here: Option<u64>, work: &(dyn Fn(u64) + Sync)) {
    if TASKS.active().is_some() {
        // Blood forks the others first, and a fork of such a layer runs at once: `here` is the last.
        (0..runs)
            .filter(|r| Some(*r) != here)
            .chain(here)
            .for_each(work);
        return;
    }
    /// Waits even while a panic unwinds.
    struct All(Arc<Live>);
    impl Drop for All {
        fn drop(&mut self) {
            pool::join(&self.0);
        }
    }
    let live: Arc<Live> = Arc::default();
    let all = All(Arc::clone(&live));
    let (layers, scope) = (inherit(), SCOPE.with_borrow(Clone::clone));
    for r in (0..runs).filter(|r| Some(*r) != here) {
        let (layers, scope) = (layers.clone(), scope.clone());
        let run = move || {
            let _layers = layers.enter();
            let _scope = enter(scope);
            work(r);
        };
        // SAFETY: `all` waits for the job before `work` goes away.
        unsafe { pool::fork(&live, Box::new(run)) };
    }
    if let Some(r) = here {
        work(r);
    }
    drop(all);
    if let Some(panic) = live.take_panic() {
        resume_unwind(panic);
    }
}

/// `parallel_for`: runs `f` for every number below `workers`, 0 on this thread and each other one
/// as a task, whatever the width. Beyond 64, neighbours share a task and run one after another.
pub fn parallel_for(workers: u64, f: impl Fn(u64) + Sync) {
    if workers == 0 {
        return;
    }
    let runs = workers.min(MAX_RUNS);
    let work = |r| (split(workers, runs, r)..split(workers, runs, r + 1)).for_each(&f);
    if runs == 1 {
        work(0);
    } else {
        dispatch(runs, Some(0), &work);
    }
}

/// `run_workers`: [`parallel_for`] with results, in the order of the numbers.
pub fn run_workers<T: Send>(workers: u64, run_one: impl Fn(u64) -> T + Sync) -> Vec<T> {
    let slots: Vec<Mutex<Option<T>>> = (0..workers).map(|_| Mutex::new(None)).collect();
    parallel_for(workers, |i| *lock(&slots[i as usize]) = Some(run_one(i)));
    finish(slots)
}

fn finish<T>(slots: Vec<Mutex<Option<T>>>) -> Vec<T> {
    let value = |s: Mutex<Option<T>>| s.into_inner().ok().flatten().expect("every piece ran");
    slots.into_iter().map(value).collect()
}

/// Into how many pieces `n` items go: one for each token at most.
fn pieces(n: usize) -> u64 {
    if n <= 1 {
        1
    } else {
        width().clamp(1, MAX_RUNS).min(n as u64)
    }
}

/// `par_for`: runs `f` on every item, in one contiguous piece for each token.
pub fn par_for<T: Sync>(items: &[T], f: impl Fn(&T) + Sync) {
    let (n, runs) = (items.len() as u64, pieces(items.len()));
    if runs == 1 {
        items.iter().for_each(f);
        return;
    }
    let part = |r| &items[split(n, runs, r) as usize..split(n, runs, r + 1) as usize];
    dispatch(runs, None, &|r| part(r).iter().for_each(&f));
}

/// `par_map`: [`par_for`] with results, in the order of the items.
pub fn par_map<T: Sync, U: Send>(items: &[T], f: impl Fn(&T) -> U + Sync) -> Vec<U> {
    let (n, runs) = (items.len() as u64, pieces(items.len()));
    if runs == 1 {
        return items.iter().map(f).collect();
    }
    let mut out: Vec<U> = Vec::with_capacity(items.len());
    {
        let mut room = out.spare_capacity_mut();
        let mut parts = Vec::with_capacity(runs as usize);
        for r in 0..runs {
            let (lo, hi) = (split(n, runs, r) as usize, split(n, runs, r + 1) as usize);
            let (part, rest) = room.split_at_mut(hi - lo);
            parts.push(Mutex::new((&items[lo..hi], part)));
            room = rest;
        }
        dispatch(runs, None, &|r| {
            let part = &mut *lock(&parts[r as usize]);
            for (item, slot) in part.0.iter().zip(&mut *part.1) {
                slot.write(f(item));
            }
        });
    }
    // SAFETY: `dispatch` returned, so every piece ran to its end and wrote each of its slots.
    // When one panicked, `out` stays empty and what the others made is not dropped.
    unsafe { out.set_len(items.len()) };
    out
}

/// `par_for_chunks_mut`: runs `f` with every piece of `chunk_len` items and its number. Tasks take
/// the next piece from a counter, so one that is slow holds up only the piece it has.
pub fn par_for_chunks_mut<T: Send>(
    items: &mut [T],
    chunk_len: u64,
    f: impl Fn(u64, &mut [T]) + Sync,
) {
    assert!(chunk_len > 0, "pieces have a length");
    let len = usize::try_from(chunk_len).unwrap_or(usize::MAX);
    let n = items.len().div_ceil(len);
    let runs = pieces(n);
    if runs == 1 {
        items
            .chunks_mut(len)
            .enumerate()
            .for_each(|(i, c)| f(i as u64, c));
        return;
    }
    // Each lock is taken once, by the task that got the number of the piece.
    let chunks: Vec<Mutex<&mut [T]>> = items.chunks_mut(len).map(Mutex::new).collect();
    let next = AtomicU64::new(0);
    dispatch(runs, None, &|_| {
        while let i = next.fetch_add(1, Ordering::Relaxed)
            && let Some(chunk) = chunks.get(i as usize)
        {
            f(i, &mut lock(chunk));
        }
    });
}

/// `par_map_dynamic`: [`par_map`] whose tasks take the next `chunk_len` items from a counter.
pub fn par_map_dynamic<T: Sync, U: Send>(
    items: &[T],
    chunk_len: u64,
    f: impl Fn(&T) -> U + Sync,
) -> Vec<U> {
    let mut slots: Vec<Option<U>> = Vec::with_capacity(items.len());
    slots.resize_with(items.len(), || None);
    par_for_chunks_mut(&mut slots, chunk_len, |i, slots| {
        let from = i as usize * chunk_len as usize;
        for (item, slot) in items[from..].iter().zip(slots) {
            *slot = Some(f(item));
        }
    });
    let slots = slots.into_iter();
    slots.map(|s| s.expect("every piece ran")).collect()
}
