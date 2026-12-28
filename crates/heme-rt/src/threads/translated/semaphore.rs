use crate::threads::translated::*;

/// Maximum duration of a single native park call on the 32-bit `seq` word so a thread suspended
/// across an exact `2^32` wrap re-checks `permits` and `poison` instead of sleeping forever.
pub(crate) const SEM_WRAP_SLICE_NS: u64 = 50_000_000;

/// Unfair counting and weighted semaphore tracking available `u64` permits inline.
#[derive(Debug)]
pub struct Semaphore {
    pub(crate) permits: Atomic<u64>,
    pub(crate) seq: Atomic<u32>,
    pub(crate) waiters: Atomic<u64>,
    pub(crate) poison: Atomic<u32>,
    pub(crate) poison_owner: Atomic<u64>,
}

pub(crate) fn sem_check_no_overflow(ok: bool) {
    assert!(ok, "std.sync.sem_check_no_overflow");
}

#[inline]
pub(crate) fn sem_check_unpoisoned(s: &Semaphore) {
    mutex_trap_unrecoverable(mutex_is_poisoned_state(
        s.poison.load(rt::sync::Ordering::Acquire),
    ));
}

impl Semaphore {
    /// Creates a `Semaphore` holding `permits` initially available permits (zero heap allocations).
    pub fn new(permits: u64) -> Semaphore {
        Semaphore {
            permits: Atomic::<u64>::new(permits),
            seq: Atomic::<u32>::new(0),
            waiters: Atomic::<u64>::new(0),
            poison: Atomic::<u32>::new(MUTEX_UNLOCKED),
            poison_owner: Atomic::<u64>::new(0),
        }
    }
}

impl Semaphore {
    /// Returns the number of currently available permits (`Acquire` ordering). Traps if poisoned.
    #[inline]
    pub fn available_permits(&self) -> u64 {
        sem_check_unpoisoned(self);
        let n: u64 = self.permits.load(rt::sync::Ordering::Acquire);
        sem_check_unpoisoned(self);
        n
    }
}

/// Lock-free attempt to take `n` permits (`n > 0`). When `node_a != 0`, links the caller's blank
/// [[MutexUnwindNode]] immediately before each CAS so a trap right after taking permits cannot
/// leak them; on success, returns `(true, tok)` with the node still linked until the caller
/// finishes releasing `n` and passes `tok` to [[std.rt.mutex_unwind_leave]].
pub(crate) fn sem_try_acquire_guarded(
    s: &Semaphore,
    n: u64,
    node_a: Node,
    depth: u64,
) -> (bool, u64) {
    {
        let mut cur: u64 = s.permits.load(rt::sync::Ordering::Acquire);
        loop {
            sem_check_unpoisoned(s);
            if cur < n {
                return (false, MUTEX_UNWIND_SKIP);
            }
            let tok: u64 = if !node_a.is_none() {
                sync_unwind_link_waking(node_a, &s.poison, &s.poison_owner, &s.seq, depth)
            } else {
                MUTEX_UNWIND_SKIP
            };
            let (prev, won) = s.permits.compare_exchange(
                cur,
                cur - n,
                rt::sync::Ordering::AcqRel,
                rt::sync::Ordering::Acquire,
            );
            if won {
                if mutex_is_poisoned_state(s.poison.load(rt::sync::Ordering::Acquire)) {
                    mutex_unwind_leave(tok);
                    mutex_trap_unrecoverable(true);
                }
                return (true, tok);
            }
            mutex_unwind_leave(tok);
            {
                cur = prev;
                continue;
            };
        }
    }
}

impl Semaphore {
    /// Attempts to acquire `n` permits without blocking. Returns `true` if acquired (always `true`
    /// when `n == 0`), or `false` if fewer than `n` permits are available. Traps if poisoned.
    ///
    /// Purely lock-free: never parks even if another thread is descheduled mid-`release` or
    /// mid-`acquire`. Raw acquisitions are not guarded across caller traps; use
    /// [[Semaphore.try_with_permit]] inside trap-recoverable `@export` boundaries.
    pub fn try_acquire(&self, n: u64) -> bool {
        sem_check_unpoisoned(self);
        if n == 0 {
            return true;
        }
        let (got, _) = sem_try_acquire_guarded(self, n, Node::NONE, 0);
        got
    }
}

impl Semaphore {
    /// Attempts to acquire a single permit without blocking.
    #[inline]
    pub fn try_acquire_one(&self) -> bool {
        self.try_acquire(1)
    }
}

// Callers issue a `SeqCst` fence after updating `permits` (pairing with each waiter's `SeqCst`
// `waiters` increment and `SeqCst` fence before reading `permits`) so `waiters == 0` cannot be
// observed by a releaser while a waiter misses the new permits. Always bumps `seq` via `fetch_add`
// (never a plain `store`, so `@__blood_mutex_unwind`'s bump cannot be overwritten) and wakes all
// waiters so a concurrently arriving weighted waiter cannot steal a single-waiter wake and strand
// smaller ones.
pub(crate) fn sem_wake(s: &Semaphore) {
    if s.waiters.load(rt::sync::Ordering::Acquire) == 0 {
        return;
    }
    let seq_addr = &s.seq;
    let _ = s.seq.fetch_add(1, rt::sync::Ordering::SeqCst);
    os::wake_all(seq_addr);
}

/// Parks once on `seq_addr` while `*seq_addr == expected`. Under VM fibers (`fibers == true`),
/// parks directly with `.None` instead of arming recurring synthetic timers (preserving VM
/// deadlock detection and O(1) memory, matching `channel.blood` and `wait_flag.blood`). Natively,
/// bounds each park to [[SEM_WRAP_SLICE_NS]] (50 ms) so a thread suspended across an exact `2^32`
/// wrap of `seq` re-checks `permits` and `poison` instead of sleeping forever.
pub(crate) fn sem_park_once(seq_addr: &Atomic<u32>, expected: u32, fibers: bool) {
    if fibers {
        park_point(seq_addr, expected, None, 0);
        return;
    }
    park_point(seq_addr, expected, Some(SEM_WRAP_SLICE_NS), 0);
}

#[cold]
pub(crate) fn sem_acquire_slow(s: &Semaphore, n: u64, node_a: Node, depth: u64) -> u64 {
    let seq_addr = &s.seq;
    let fibers: bool = os::fibers_active();
    let _ = s.waiters.fetch_add(1, rt::sync::Ordering::SeqCst);
    let end_2__ = {
        loop {
            let seq: u32 = s.seq.load(rt::sync::Ordering::Acquire);
            os::fence(rt::sync::Ordering::SeqCst);
            let (got, tok) = sem_try_acquire_guarded(s, n, node_a, depth);
            if got {
                break tok;
            }
            sem_park_once(seq_addr, seq, fibers);
        }
    };
    let _ = s.waiters.fetch_sub(1, rt::sync::Ordering::SeqCst);
    end_2__
}

pub(crate) fn sem_acquire_inner(s: &Semaphore, n: u64, node_a: Node, depth: u64) -> u64 {
    sem_check_unpoisoned(s);
    if n == 0 {
        return MUTEX_UNWIND_SKIP;
    }
    let (got, tok) = sem_try_acquire_guarded(s, n, node_a, depth);
    if got {
        return tok;
    }
    sem_acquire_slow(s, n, node_a, depth)
}

/// Advances a native `Semaphore.acquire_timeout` budget after a step that served `slept_ns` and
/// returns `(next_budget, next_step, nap_ns)`, clamping `next_step` to [[SEM_WRAP_SLICE_NS]].
/// `next_step == 0` means the budget is exhausted; a non-zero `nap_ns` asks the caller to take a
/// bounded backoff nap after repeated zero-sleep returns on a stalled clock.
pub(crate) fn sem_wait_next_step(
    budget: SyncWaitBudget,
    now: u64,
    slept_ns: u64,
) -> (SyncWaitBudget, u64, u64) {
    let next = sync_wait_budget_charge(budget, now, slept_ns);
    let rem = sync_wait_budget_rem(next);
    if rem == 0 {
        return (next, 0, 0);
    }
    let nap = sync_wait_stalled_nap_ns(next);
    let step = rem.min(SEM_WRAP_SLICE_NS);
    (next, step, nap)
}

#[cold]
pub(crate) fn sem_wait_timed_native(s: &Semaphore, n: u64, timeout_ns: u64, start: u64) -> bool {
    let seq_addr = &s.seq;
    let _ = s.waiters.fetch_add(1, rt::sync::Ordering::SeqCst);
    let end_4__ = {
        {
            let (mut budget, mut slept, mut waited): (SyncWaitBudget, u64, bool) =
                (sync_wait_budget_start(timeout_ns, start), 0, false);
            loop {
                let seq = s.seq.load(rt::sync::Ordering::Acquire);
                os::fence(rt::sync::Ordering::SeqCst);
                if s.try_acquire(n) {
                    break true;
                }
                let now = os::monotonic_ns();
                // Before the first park, debit only real forward clock progress from the initial attempt so
                // an unchanged reading does not count as a stalled zero-sleep return.
                let (next, step, nap) = if waited || (start != 0 && now > start) {
                    sem_wait_next_step(budget, now, slept)
                } else {
                    (
                        budget,
                        sync_wait_budget_rem(budget).min(SEM_WRAP_SLICE_NS),
                        0,
                    )
                };
                if step == 0 {
                    break false;
                }
                if nap != 0 {
                    // Park on a private, never-woken word via `park_point` so `PoolTasks` hands off its
                    // runnable token and the call stays behind the VM-fiber and capability boundary.
                    let nap_word = Atomic::<u32>::new(0);
                    park_point(&nap_word, 0, Some(nap), 0);
                    {
                        (budget, slept, waited) = (next, nap, true);
                        continue;
                    };
                }
                park_point(seq_addr, seq, Some(step), 0);
                // `park_point` returns with `seq` unchanged after serving `step` or observing a clock
                // advance (which `SyncWaitBudget` charges instead), modulo an exact `2^32` wrap of `seq` or a
                // catch-up jump after a prior stall. A changed `seq` may have woken immediately, so charge
                // 0 and let `SyncWaitBudget` bound a stalled-clock storm.
                let served = if s.seq.load(rt::sync::Ordering::Acquire) == seq {
                    step
                } else {
                    0
                };
                {
                    (budget, slept, waited) = (next, served, true);
                    continue;
                };
            }
        }
    };
    let _ = s.waiters.fetch_sub(1, rt::sync::Ordering::SeqCst);
    end_4__
}

impl Semaphore {
    /// Blocks until `n` permits are available and acquires them (`n == 0` returns immediately). Traps
    /// if the semaphore is or becomes poisoned.
    ///
    /// Parks via [[std.rt.park_point]] on contention so `PoolTasks` releases its runnable token.
    /// Under native `Tasks.Deterministic`, `fork` runs inline; use `PoolTasks` or `Tasks.Deterministic`
    /// on the BIR VM for cooperating callers. Raw acquisitions are not
    /// guarded across caller traps; use [[Semaphore.with_permit]] inside trap-recoverable `@export`
    /// boundaries.
    #[inline]
    pub fn acquire(&self, n: u64) {
        if self.try_acquire(n) {
            return;
        }
        let _ = sem_acquire_slow(self, n, Node::NONE, 0);
    }
}

impl Semaphore {
    /// Blocks up to `timeout` until `n` permits are available and acquires them, returning `true` on
    /// acquisition or `false` on timeout. If `n` permits are already available (or `n == 0`),
    /// returns `true` immediately even for a zero or negative `timeout`. A zero or negative `timeout`
    /// is purely lock-free and never parks or arms a VM timer. Traps if poisoned.
    ///
    /// Because `release` always wakes all waiters, a timed-out caller never consumes another waiter's
    /// wakeup and does not need to emit a synthetic wake on timeout. Raw acquisitions are not guarded
    /// across caller traps; use [[Semaphore.with_permit]] or [[Semaphore.try_with_permit]] inside
    /// trap-recoverable `@export` boundaries.
    pub fn acquire_timeout(&self, n: u64, timeout: Duration) -> bool {
        if timeout.ns <= 0 {
            return self.try_acquire(n);
        }
        let timeout_ns: u64 = timeout.ns as u64;
        // On native targets, capture the monotonic baseline before the first lock-free attempt so
        // preemption or CAS contention during that attempt counts against the caller's budget.
        if os::steps() == 0 {
            let start = os::monotonic_ns();
            if self.try_acquire(n) {
                return true;
            }
            return sem_wait_timed_native(self, n, timeout_ns, start);
        }
        if self.try_acquire(n) {
            return true;
        }
        sem_wait_timed_native(self, n, timeout_ns, os::monotonic_ns())
    }
}

impl Semaphore {
    /// Releases `n` permits back to `s` (`n == 0` is a no-op) and wakes all waiting callers when at
    /// least one waiter is parked. Traps if the semaphore is poisoned.
    ///
    /// Traps if adding `n` would overflow `u64`, leaving the permit count unchanged and without
    /// poisoning the semaphore on a standalone call. Always wakes all parked waiters on contention
    /// (skipping the syscall when no waiter is registered) so a concurrently arriving weighted waiter
    /// (`n > 1`) cannot steal a single-waiter wake and strand smaller waiters with permits available.
    pub fn release(&self, n: u64) {
        sem_check_unpoisoned(self);
        if n == 0 {
            return;
        }
        let node = mutex_unwind_blank();
        let depth: u64 = mutex_unwind_depth();
        let node_a: Node = if depth != 0 {
            // SAFETY: the node stays in this frame until `mutex_unwind_leave` has taken it off the list again.
            unsafe { Node::of(&node) }
        } else {
            Node::NONE
        };
        let pa = &self.poison;
        let oa = &self.poison_owner;
        let sa = &self.seq;
        {
            let mut cur: u64 = self.permits.load(rt::sync::Ordering::Acquire);
            loop {
                sem_check_unpoisoned(self);
                // Check overflow before linking so a standalone overflowing `release` leaves `s` unpoisoned.
                sem_check_no_overflow(n <= u64::MAX - cur);
                let tok: u64 = if !node_a.is_none() {
                    sync_unwind_link_waking(node_a, pa, oa, sa, depth)
                } else {
                    MUTEX_UNWIND_SKIP
                };
                let (prev, won) = self.permits.compare_exchange(
                    cur,
                    cur + n,
                    rt::sync::Ordering::AcqRel,
                    rt::sync::Ordering::Acquire,
                );
                if won {
                    os::fence(rt::sync::Ordering::SeqCst);
                    sem_wake(self);
                    mutex_unwind_leave(tok);
                    sem_check_unpoisoned(self);
                    return;
                }
                mutex_unwind_leave(tok);
                {
                    cur = prev;
                    continue;
                };
            }
        }
    }
}

impl Semaphore {
    /// Acquires `n` permits, runs `body` inline (preserving caller `needs` and forwarding `fails`),
    /// and releases `n` permits via `defer` on every normal exit. Inside a trap-recoverable `@export`
    /// boundary, a trap unwinding past `body` (or between acquisition and wake completion) poisons the
    /// semaphore and wakes all parked waiters so no sibling blocks forever on a leaked permit.
    #[inline]
    pub fn with_permit<E, R>(&self, n: u64, body: impl FnOnce() -> Result<R, E>) -> Result<R, E> {
        let node = mutex_unwind_blank();
        let depth: u64 = if n != 0 { mutex_unwind_depth() } else { 0 };
        let node_a: Node = if depth != 0 {
            // SAFETY: the node stays in this frame until `mutex_unwind_leave` has taken it off the list again.
            unsafe { Node::of(&node) }
        } else {
            Node::NONE
        };
        let tok: u64 = sem_acquire_inner(self, n, node_a, depth);
        let end_7__ = {
            let end_8__ = { body() };
            self.release(n);
            end_8__
        };
        mutex_unwind_leave(tok);
        end_7__
    }
}

pub(crate) fn sem_try_acquire_inner(
    s: &Semaphore,
    n: u64,
    node_a: Node,
    depth: u64,
) -> (bool, u64) {
    sem_check_unpoisoned(s);
    if n == 0 {
        return (true, MUTEX_UNWIND_SKIP);
    }
    sem_try_acquire_guarded(s, n, node_a, depth)
}

impl Semaphore {
    /// Non-blocking variant of [[Semaphore.with_permit]]: returns `.None` if `n` permits are not
    /// immediately available, otherwise runs `body` inline and releases `n` permits on every normal
    /// exit (or poisons the semaphore and wakes parked waiters if a trap unwinds past `body` across
    /// an `@export` boundary).
    #[inline]
    pub fn try_with_permit<E, R>(
        &self,
        n: u64,
        body: impl FnOnce() -> Result<R, E>,
    ) -> Result<Option<R>, E> {
        let node = mutex_unwind_blank();
        let depth: u64 = if n != 0 { mutex_unwind_depth() } else { 0 };
        let node_a: Node = if depth != 0 {
            // SAFETY: the node stays in this frame until `mutex_unwind_leave` has taken it off the list again.
            unsafe { Node::of(&node) }
        } else {
            Node::NONE
        };
        let (got, tok) = sem_try_acquire_inner(self, n, node_a, depth);
        if !got {
            return Ok(None);
        }
        let end_9__ = {
            let end_10__ = 'defer_10: {
                Ok(Some(match body() {
                    Ok(v) => v,
                    Err(e) => break 'defer_10 Err(e),
                }))
            };
            self.release(n);
            end_10__
        };
        mutex_unwind_leave(tok);
        end_9__
    }
}
