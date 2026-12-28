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
use crate::service::{Inherited, Provided, Service, inherit};
use crate::threads::translated::over::{self as pool, Parker, Waiters};
use crate::threads::translated::*;
// By name: `made` has types of these names too, with the layout that the translated library sees.
use crate::threads::translated::{ScopeExit, ScopeFrame};
use std::any::Any;
use std::cell::UnsafeCell;
use std::marker::PhantomData;
use std::mem::ManuallyDrop;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicPtr, AtomicU64, Ordering};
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

/// As in Blood a token is the address of a scope, so it must not be used after the scope has closed. Blood's compiler checks that.
pub use crate::threads::translated::{CancelToken, Cancelled, NoError, Timeout, sleep};

/// The token of the innermost scope. Outside of all scopes, nothing is ever cancelled.
pub fn scope_token() -> CancelToken {
    crate::threads::translated::exchange_scope(None)
}

/// `std.rt.cancel_scope_state`: 0 outside of all scopes, 1 in one, 2 in one that is cancelled.
#[allow(dead_code)]
pub(crate) fn scope_state() -> u8 {
    crate::threads::translated::cancel_scope_state()
}

/// Whether the scope of this thread is cancelled.
pub fn scope_cancelled() -> bool {
    crate::threads::translated::scope_cancelled()
}

/// The moment `ns` from now, or one that is far away.
#[allow(dead_code)]
pub(crate) fn deadline(ns: u64) -> Instant {
    let far = std::time::Duration::from_secs(1 << 32);
    let now = Instant::now();
    now.checked_add(std::time::Duration::from_nanos(ns))
        .unwrap_or(now + far)
}

/// Sleeps on `waiters`, and wakes also when the scope of this thread is cancelled. Does not sleep when `ready` once everything that
/// can change it would wake this thread. The sleep is `std.rt.park_cancel` on the word of this thread.
#[allow(dead_code)]
pub(crate) fn sleep_on(waiters: &Waiters, end: Option<Instant>, ready: impl Fn() -> bool) {
    let me = Parker::current();
    let seen = me.seen();
    waiters.add(&me);
    if !ready() {
        let left = end.map(|e| e.saturating_duration_since(Instant::now()).as_nanos() as u64);
        // SAFETY: `me` keeps the word until this returns, and with that the node of the wait is off all lists.
        crate::threads::translated::park_cancel(
            unsafe { crate::threads::translated::Word::of32(me.word()) },
            seen,
            left,
        );
    }
    waiters.remove(&me);
}

// ---- scopes ---------------------------------------------------------------------------------

/// Whether this program provides a layer of `Tasks` here.
#[cfg(test)]
pub(crate) fn is_provided() -> bool {
    TASKS.active().is_some()
}

/// Which of Blood's layers of `Tasks` a scope was opened under.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Layer {
    Pool,
    OffPool,
    /// A layer that this program provides: every task runs inside of its fork.
    Inline,
}
/// The first panic of a task. It goes on in the owner of the scope.
struct Panic(AtomicPtr<Box<dyn Any + Send>>);
impl Panic {
    fn put(&self, panic: Box<dyn Any + Send>) {
        let new = Box::into_raw(Box::new(panic));
        if self
            .0
            .compare_exchange(
                std::ptr::null_mut(),
                new,
                Ordering::AcqRel,
                Ordering::Relaxed,
            )
            .is_err()
        {
            // SAFETY: nobody else has seen it.
            drop(unsafe { Box::from_raw(new) });
        }
    }
    fn take(&self) -> Option<Box<dyn Any + Send>> {
        if self.0.load(Ordering::Acquire).is_null() {
            return None;
        }
        let at = self.0.swap(std::ptr::null_mut(), Ordering::AcqRel);
        // SAFETY: `put` made it, and the swap gives it to one thread.
        (!at.is_null()).then(|| *unsafe { Box::from_raw(at) })
    }
}
impl Drop for Panic {
    fn drop(&mut self) {
        self.take();
    }
}

/// `std.tasks.ScopeFrame` and what Rust needs beside it. Its address is known to others, so it stays where it was made.
struct Frame {
    frame: ScopeFrame,
    layer: Layer,
    panic: Panic,
}
/// `Tasks.scope_enter`.
fn enter_scope(parent: CancelToken, max: Option<u64>, on_exit: ScopeExit) -> Frame {
    let layer = if TASKS.active().is_some() {
        Layer::Inline
    } else if pool::is_off_pool() {
        Layer::OffPool
    } else {
        pool::start_limit();
        Layer::Pool
    };
    let mut frame = det_scope_enter(parent, max, 0x9e37_79b9_7f4a_7c15);
    frame.on_exit = on_exit;
    Frame {
        frame,
        layer,
        panic: Panic(AtomicPtr::new(std::ptr::null_mut())),
    }
}
impl Frame {
    /// `Tasks.token`.
    fn token(&self) -> CancelToken {
        match self.layer {
            Layer::Pool => {
                // SAFETY: `exit` closes the scope before the frame goes away.
                let at = unsafe { crate::threads::translated::Word::of64(&self.frame.cancel_cell) }
                    .addr();
                make_cancel_token(at, scope_hub_deferred(&self.frame))
            }
            Layer::OffPool | Layer::Inline => self.frame.token(),
        }
    }
    /// `Tasks.fork`: the id of the task.
    ///
    /// # Safety
    /// `code` is an `unsafe fn(u64)` that takes the address of `env`, which may be a copy, and everything it touches stays until
    /// [`Frame::exit`] has returned.
    unsafe fn fork(&self, code: unsafe fn(u64), env: &[u64; 2]) -> u64 {
        let job = JobParts {
            code: (code as *const ()).expose_provenance() as u64,
            env: std::ptr::from_ref(env).expose_provenance() as u64,
            pay: 16,
        };
        if self.layer == Layer::OffPool {
            scope_task_cancel_key(&self.frame);
            blocking_fork_id(&self.frame, job)
        } else {
            pool_task_cancel_key(&self.frame);
            pool_fork_id(&self.frame, job)
        }
    }
    /// `Tasks.scope_exit`: every task has ended when it returns.
    fn exit(&self) {
        match self.layer {
            Layer::Pool => pool_scope_exit(&self.frame),
            Layer::OffPool => blocking_scope_exit(&self.frame),
            Layer::Inline => det_scope_exit(&self.frame),
        }
    }
    fn fail(&self, panic: Box<dyn Any + Send>) {
        self.panic.put(panic);
    }
    fn take_panic(&self) -> Option<Box<dyn Any + Send>> {
        self.panic.take()
    }
}
/// `Tasks.scope_context`: the scope of this thread, until it is dropped.
struct Inside(CancelToken);
fn inside(token: CancelToken) -> Inside {
    Inside(crate::threads::translated::exchange_scope(Some(token)))
}
impl Drop for Inside {
    fn drop(&mut self) {
        crate::threads::translated::exchange_scope(Some(self.0));
    }
}

/// A block that its tasks do not outlive. Made by [`scope`].
pub struct Scope<'scope, 'env: 'scope> {
    own: Frame,
    scope: PhantomData<&'scope mut &'scope ()>,
    env: PhantomData<&'env mut &'env ()>,
}

/// The outcome box of a task (`c_box`): the state word at 0, as in Blood, and behind it what came out. The job lies in the same
/// block until it runs, so a fork takes one block of the heap.
#[repr(C)]
struct Head<T> {
    state: crate::threads::translated::Atomic<u64>,
    value: *mut T,
    free: unsafe fn(*mut Head<T>),
}
#[repr(C)]
struct Boxed<T, F> {
    head: Head<T>,
    body: UnsafeCell<Body<T, F>>,
}
union Body<T, F> {
    run: ManuallyDrop<F>,
    value: ManuallyDrop<T>,
}
/// # Safety
/// `at` came from `Box::into_raw` of a `Boxed<T, F>`, and this is the last use.
unsafe fn free_box<T, F>(at: *mut Head<T>) {
    // SAFETY: the caller promises it. What is in the body has been moved out.
    drop(unsafe { Box::from_raw(at.cast::<Boxed<T, F>>()) });
}

/// A task of a scope. A dropped one goes on, and the scope still waits for it.
pub struct Task<'scope, T> {
    cell: *mut Head<T>,
    id: u64,
    cancel: CancelToken,
    scope: PhantomData<&'scope mut &'scope ()>,
    value: PhantomData<T>,
    panic: *const Panic,
}
// SAFETY: a task is the right to take the value, once. The box is shared through its atomic word, and the list of panics is a mutex.
unsafe impl<T: Send> Send for Task<'_, T> {}

impl<T> Task<'_, T> {
    /// Every task has an outcome box here. In Blood one that ended inside of its fork may have none.
    #[cfg(test)]
    pub(crate) fn has_box(&self) -> bool {
        !self.cell.is_null()
    }
    /// Waits for the task. Panics when it did.
    pub fn join(self) -> T {
        // SAFETY: the box stays until this handle or the job gives it up.
        let head = unsafe { &*self.cell };
        if self.id != 0 {
            crate::threads::translated::task_native_join(
                self.id,
                self.cell.expose_provenance() as u64,
            );
        }
        let state = head.state.load(Ordering::Acquire);
        let value = head.value;
        let (cell, panic) = (self.cell, self.panic);
        std::mem::forget(self);
        task_box_check(state == TASK_BOX_DONE || state == TASK_BOX_INTERRUPTED);
        // SAFETY: the job has written the value and is done with the box, and nobody else takes it.
        let value = (state == TASK_BOX_DONE).then(|| unsafe { value.read() });
        // SAFETY: the last use of the box.
        unsafe { ((*cell).free)(cell) };
        // SAFETY: the scope outlives its tasks.
        value.unwrap_or_else(|| match unsafe { &*panic }.take() {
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
        crate::threads::translated::native_cancel(self.cancel);
    }
}
impl<T> Drop for Task<'_, T> {
    /// The second half of `Task.cancel`: the box goes to the job, or away when the job has ended.
    fn drop(&mut self) {
        // SAFETY: the box stays until both sides have given it up.
        let before = unsafe { &(*self.cell).state }.fetch_add(TASK_BOX_CANCELLED, Ordering::AcqRel);
        if before == TASK_BOX_DONE || before == TASK_BOX_INTERRUPTED {
            // SAFETY: the job is done with the box, and nobody has taken the value.
            unsafe {
                let value = (*self.cell).value;
                let free = (*self.cell).free;
                let value = (before == TASK_BOX_DONE).then(|| value.read());
                free(self.cell);
                drop(value);
            }
        }
    }
}

/// The body that Blood's compiler writes around a `fork`.
///
/// # Safety
/// `env` is the address of one word: a box that `fork` made for this `T` and `F`. This is the only call for it.
unsafe fn start<T, F: FnOnce(&Panic) -> Option<T>>(env: u64) {
    // SAFETY: the caller promises it, and gives the box to this call.
    let [cell, panic] = unsafe { *std::ptr::with_exposed_provenance::<[u64; 2]>(env as usize) };
    let cell: *mut Boxed<T, F> = std::ptr::with_exposed_provenance_mut(cell as usize);
    // SAFETY: the frame of the scope stays until this job has ended.
    let panic = unsafe { &*std::ptr::with_exposed_provenance::<Panic>(panic as usize) };
    // SAFETY: `fork` put the job there, and it is taken once.
    let run =
        unsafe { ManuallyDrop::into_inner(std::ptr::read(&raw const (*(*cell).body.get()).run)) };
    let state = match run(panic) {
        Some(value) => {
            // SAFETY: the job has left the body, and nobody looks at it before the state says so.
            unsafe { (*cell).head.value.write(value) };
            TASK_BOX_DONE
        }
        None => TASK_BOX_INTERRUPTED,
    };
    // SAFETY: the box is there until both sides have given it up.
    let before = unsafe { &(*cell).head.state }.fetch_add(state, Ordering::AcqRel);
    if before & TASK_BOX_CANCELLED != 0 {
        // SAFETY: the handle is gone, so this is the last use.
        unsafe {
            let value = (state == TASK_BOX_DONE).then(|| (*cell).head.value.read());
            free_box::<T, F>(cell.cast());
            drop(value);
        }
    }
}

impl<'scope> Scope<'scope, '_> {
    /// Starts a task. With a limit on the tasks of the scope, waits for a place first.
    pub fn fork<T: Send + 'scope>(
        &'scope self,
        f: impl FnOnce() -> T + Send + 'scope,
    ) -> Task<'scope, T> {
        let token = self.own.token();
        let layers = (self.own.layer != Layer::Inline).then(inherit);
        let off = self.own.layer == Layer::OffPool;
        self.launch(token, move |panics: &Panic| {
            let _layers = layers.as_ref().map(|l| l.enter());
            let _layer = pool::enter_layer(off);
            let _scope = inside(token);
            match catch_unwind(AssertUnwindSafe(f)) {
                Ok(value) => Some(value),
                // Before the state tells the thread that joins, or it would find neither.
                Err(panic) => {
                    panics.put(panic);
                    None
                }
            }
        })
    }
    fn launch<T: Send + 'scope, F: FnOnce(&Panic) -> Option<T> + Send + 'scope>(
        &'scope self,
        cancel: CancelToken,
        run: F,
    ) -> Task<'scope, T> {
        let head = Head {
            state: crate::threads::translated::Atomic::<u64>::new(0),
            value: std::ptr::null_mut(),
            free: free_box::<T, F>,
        };
        let cell = Box::into_raw(Box::new(Boxed {
            head,
            body: UnsafeCell::new(Body {
                run: ManuallyDrop::new(run),
            }),
        }));
        // SAFETY: the box was just made, and nobody else knows it.
        unsafe { (*cell).head.value = (&raw mut (*(*cell).body.get()).value).cast() };
        let env = [
            cell.expose_provenance() as u64,
            std::ptr::from_ref(&self.own.panic).expose_provenance() as u64,
        ];
        let id = if self.own.layer == Layer::Inline {
            // SAFETY: the box is one of this kind, and this is the only call for it.
            unsafe { start::<T, F>(std::ptr::from_ref(&env).expose_provenance() as u64) };
            0
        } else {
            // SAFETY: as above, and `scope_with` waits for all tasks before it returns or unwinds. `run` borrows nothing that does
            // not outlive the scope.
            unsafe { self.own.fork(start::<T, F>, &env) }
        };
        let task = Task {
            cell: cell.cast(),
            id,
            cancel,
            scope: PhantomData,
            value: PhantomData,
            panic: &raw const self.own.panic,
        };
        if id == 0
            && let Some(panic) = self.own.take_panic()
        {
            drop(task);
            resume_unwind(panic);
        }
        task
    }

    pub fn token(&self) -> CancelToken {
        self.own.token()
    }
}

/// Runs `f` with a scope for tasks. When `f` returns, cancels the scope and waits for its tasks.
pub fn scope<'env, R>(f: impl for<'scope> FnOnce(&'scope Scope<'scope, 'env>) -> R) -> R {
    scope_with(pool::take_places(), f)
}

/// [`scope`] with at most `max` tasks at a time, or any number for 0.
pub fn scope_with<'env, R>(
    max: u64,
    f: impl for<'scope> FnOnce(&'scope Scope<'scope, 'env>) -> R,
) -> R {
    let own = enter_scope(
        crate::threads::translated::exchange_scope(None),
        (max > 0).then_some(max),
        ScopeExit::Cancel,
    );
    let s = Scope {
        own,
        scope: PhantomData,
        env: PhantomData,
    };
    let result = {
        let _scope = inside(s.own.token());
        catch_unwind(AssertUnwindSafe(|| f(&s)))
    };
    s.own.exit();
    match (result, s.own.take_panic()) {
        (Err(panic), _) | (Ok(_), Some(panic)) => resume_unwind(panic),
        (Ok(r), None) => r,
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

// ---- loops ----------------------------------------------------------------------------------

/// `par_split`: where piece `r` of `runs` begins.
fn split(n: u64, runs: u64, r: u64) -> u64 {
    crate::threads::translated::par_split(n, runs, r)
}

/// The scope that every worker of a loop opens for itself, and the loop when it needs no worker.
fn local<R>(parent: CancelToken, f: impl FnOnce() -> R) -> R {
    let own = enter_scope(parent, None, ScopeExit::Cancel);
    let result = {
        let _scope = inside(own.token());
        catch_unwind(AssertUnwindSafe(f))
    };
    own.exit();
    result.unwrap_or_else(|panic| resume_unwind(panic))
}

/// What the workers of a loop share. It lies in the frame of the loop, which ends after them.
struct Shared<'a> {
    started: crate::threads::translated::Atomic<u64>,
    dispatch: CancelToken,
    layers: Inherited,
    off: bool,
    own: &'a Frame,
    work: &'a (dyn Fn(u64) + Sync),
}
impl Shared<'_> {
    fn run(&self, r: u64) {
        if self.started.fetch_or(1 << r, Ordering::AcqRel) & (1 << r) != 0 {
            return;
        }
        if let Err(panic) =
            catch_unwind(AssertUnwindSafe(|| local(self.dispatch, || (self.work)(r))))
        {
            self.own.fail(panic);
        }
    }
}
/// # Safety
/// `env` is the address of two words: a `Shared` that stays until this has returned, and the number of the worker.
unsafe fn worker(env: u64) {
    // SAFETY: the caller promises both.
    let [shared, r] = unsafe { *std::ptr::with_exposed_provenance::<[u64; 2]>(env as usize) };
    // SAFETY: as above. The lifetime is not longer than that of this call.
    let shared = unsafe { &*std::ptr::with_exposed_provenance::<Shared<'_>>(shared as usize) };
    let _layers = shared.layers.enter();
    let _layer = pool::enter_layer(shared.off);
    shared.run(r);
}

/// Runs `work(r)` for every `r` below `runs` as tasks, the one with number `here` on this thread after the others were forked.
/// Waits for all of them, also when the scope around is cancelled (`on_exit = .Drain`).
fn dispatch(runs: u64, here: Option<u64>, work: &(dyn Fn(u64) + Sync)) {
    let own = enter_scope(
        crate::threads::translated::exchange_scope(None),
        None,
        ScopeExit::Drain,
    );
    let inline = own.layer == Layer::Inline;
    let shared = Shared {
        started: crate::threads::translated::Atomic::<u64>::new(0),
        dispatch: own.token(),
        layers: inherit(),
        off: own.layer == Layer::OffPool,
        own: &own,
        work,
    };
    for r in (0..runs).filter(|r| Some(*r) != here) {
        if inline {
            shared.run(r);
        } else {
            let env = [std::ptr::from_ref(&shared).expose_provenance() as u64, r];
            // SAFETY: `exit` waits for the workers, and nothing here unwinds before it.
            unsafe { own.fork(worker, &env) };
        }
    }
    if let Some(r) = here {
        shared.run(r);
    }
    own.exit();
    let started = shared.started.load(Ordering::Acquire);
    if let Some(panic) = own.take_panic() {
        resume_unwind(panic);
    }
    task_box_check(started == par_worker_mask(runs));
}

/// `parallel_for`: runs `f` for every number below `workers`, 0 on this thread and each other one
/// as a task, whatever the width. Beyond 64, neighbours share a task and run one after another.
pub fn parallel_for(workers: u64, f: impl Fn(u64) + Sync) {
    if workers == 0 {
        return;
    }
    let runs = workers.min(MAX_RUNS);
    let work = |r| (split(workers, runs, r)..split(workers, runs, r + 1)).for_each(&f);
    dispatch(runs, Some(0), &work);
}

/// Where a loop puts what its workers make. Each place belongs to one worker, which `split` or a counter gave it.
struct Places<T>(*mut T);
// SAFETY: a worker writes only the places that are its own, and the loop looks at them after all workers have ended.
unsafe impl<T: Send> Sync for Places<T> {}
impl<T> Places<T> {
    /// # Safety
    /// Place `i` is inside of the block, belongs to the caller alone, and holds nothing.
    unsafe fn put(&self, i: u64, value: T) {
        // SAFETY: the caller promises it.
        unsafe { self.0.add(i as usize).write(value) }
    }
}

/// `run_workers`: [`parallel_for`] with results, in the order of the numbers.
pub fn run_workers<T: Send>(workers: u64, run_one: impl Fn(u64) -> T + Sync) -> Vec<T> {
    if workers == 0 {
        return Vec::new();
    }
    if workers == 1 {
        return vec![run_one(0)];
    }
    let mut out: Vec<T> = Vec::with_capacity(workers as usize);
    let base = Places(out.as_mut_ptr());
    // SAFETY: there is room for `workers`, and `parallel_for` runs each number once.
    parallel_for(workers, |i| unsafe { base.put(i, run_one(i)) });
    // SAFETY: `parallel_for` returned, so every number ran to its end. When one panicked, `out` stays empty and what the others
    // made is not dropped.
    unsafe { out.set_len(workers as usize) };
    out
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
        return local(crate::threads::translated::exchange_scope(None), || {
            items.iter().for_each(f)
        });
    }
    let part = |r| &items[split(n, runs, r) as usize..split(n, runs, r + 1) as usize];
    dispatch(runs, None, &|r| part(r).iter().for_each(&f));
}

/// `par_map`: [`par_for`] with results, in the order of the items.
pub fn par_map<T: Sync, U: Send>(items: &[T], f: impl Fn(&T) -> U + Sync) -> Vec<U> {
    let (n, runs) = (items.len() as u64, pieces(items.len()));
    if runs == 1 {
        return local(crate::threads::translated::exchange_scope(None), || {
            items.iter().map(f).collect()
        });
    }
    let mut out: Vec<U> = Vec::with_capacity(items.len());
    let base = Places(out.as_mut_ptr());
    dispatch(runs, None, &|r| {
        for i in split(n, runs, r)..split(n, runs, r + 1) {
            // SAFETY: there is room for all items, and the pieces do not overlap.
            unsafe { base.put(i, f(&items[i as usize])) };
        }
    });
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
    assert!(chunk_len > 0, "std.tasks.par_check_chunk_len");
    let len = usize::try_from(chunk_len).unwrap_or(usize::MAX);
    let n = items.len().div_ceil(len);
    let runs = pieces(n);
    if runs == 1 {
        return local(crate::threads::translated::exchange_scope(None), || {
            items
                .chunks_mut(len)
                .enumerate()
                .for_each(|(i, c)| f(i as u64, c))
        });
    }
    let (total, base) = (items.len(), Places(items.as_mut_ptr()));
    let (next, base) = (crate::threads::translated::Atomic::<u64>::new(0), &base);
    dispatch(runs, None, &|_| {
        while let i = next.fetch_add(1, Ordering::AcqRel)
            && i < n as u64
        {
            let from = i as usize * len;
            // SAFETY: the counter gives each number once, so nobody else has these items, and they are inside of `items`.
            let chunk =
                unsafe { std::slice::from_raw_parts_mut(base.0.add(from), len.min(total - from)) };
            f(i, chunk);
        }
    });
}

/// `par_map_dynamic`: [`par_map`] whose tasks take the next `chunk_len` items from a counter.
pub fn par_map_dynamic<T: Sync, U: Send>(
    items: &[T],
    chunk_len: u64,
    f: impl Fn(&T) -> U + Sync,
) -> Vec<U> {
    let mut out: Vec<U> = Vec::with_capacity(items.len());
    par_for_chunks_mut(
        &mut out.spare_capacity_mut()[..items.len()],
        chunk_len,
        |i, slots| {
            let from = i as usize * chunk_len as usize;
            for (item, slot) in items[from..].iter().zip(slots) {
                slot.write(f(item));
            }
        },
    );
    // SAFETY: as in `par_map`.
    unsafe { out.set_len(items.len()) };
    out
}
