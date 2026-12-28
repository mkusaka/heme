use crate::threads::translated::*;

/// Single-use countdown synchronization latch.
#[derive(Debug)]
pub struct Latch {
    pub(crate) remaining: Atomic<u64>,
    pub(crate) done: WaitFlag,
    pub(crate) poison: Atomic<u32>,
    pub(crate) poison_owner: Atomic<u64>,
}

/// [[sync_unwind_link_waking2]] with a single external wake word, for `Barrier`, `Semaphore` and
/// `SingleFlight`.
pub(crate) fn sync_unwind_link_waking(
    node_a: Node,
    state_a: &Atomic<u32>,
    owner_a: &Atomic<u64>,
    wake_a: &Atomic<u32>,
    depth: u64,
) -> u64 {
    sync_unwind_link_waking2(node_a, state_a, owner_a, wake_a, 0, depth)
}

/// Fills a blank caller-frame [[MutexUnwindNode]] at `node_a` with `(state_a, owner_a, depth)` and
/// the external wake words `wake_a` and `wake_b` (`0` for none), then links it onto
/// [[TLS_HELD_MUTEX]]. Caller must have checked `depth != 0` via [[mutex_unwind_depth]]. Shared by
/// `Latch`, `Barrier`, `Semaphore` and `SingleFlight` so the `depth == 0` fast path stays off
/// `TLS_HELD_MUTEX`.
pub(crate) fn sync_unwind_link_waking2(
    node_a: Node,
    state_a: &Atomic<u32>,
    owner_a: &Atomic<u64>,
    wake_a: &Atomic<u32>,
    wake_b: u64,
    depth: u64,
) -> u64 {
    node_a
        .state_a()
        .store(os::address(state_a), rt::sync::Ordering::Relaxed);
    node_a
        .owner_a()
        .store(os::address(owner_a), rt::sync::Ordering::Relaxed);
    node_a.depth().store(depth, rt::sync::Ordering::Relaxed);
    node_a
        .wake_a()
        .store(os::address(wake_a), rt::sync::Ordering::Relaxed);
    node_a.wake_b().store(wake_b, rt::sync::Ordering::Relaxed);
    mutex_unwind_enter_slow(node_a)
}

#[inline]
pub(crate) fn latch_check_unpoisoned(l: &Latch) {
    mutex_trap_unrecoverable(mutex_is_poisoned_state(
        l.poison.load(rt::sync::Ordering::Acquire),
    ));
}

impl Latch {
    /// Creates a `Latch` initialized with `count`. A latch created with `0` starts already released.
    pub fn new(count: u64) -> Latch {
        Latch {
            remaining: Atomic::<u64>::new(count),
            done: WaitFlag::new(),
            poison: Atomic::<u32>::new(MUTEX_UNLOCKED),
            poison_owner: Atomic::<u64>::new(0),
        }
    }
}

impl Latch {
    /// Returns the current remaining count (`Acquire` ordering). Traps if the latch was poisoned.
    #[inline]
    pub fn count(&self) -> u64 {
        latch_check_unpoisoned(self);
        let c: u64 = self.remaining.load(rt::sync::Ordering::Acquire);
        latch_check_unpoisoned(self);
        c
    }
}

impl Latch {
    /// Returns `true` once the latch's count has reached `0`, without blocking. Traps if poisoned.
    #[inline]
    pub fn try_wait(&self) -> bool {
        latch_check_unpoisoned(self);
        let ready: bool = self.remaining.load(rt::sync::Ordering::Acquire) == 0;
        latch_check_unpoisoned(self);
        ready
    }
}

impl Latch {
    /// Decrements the latch count by `1`, saturating at `0`, and wakes all waiters when it reaches `0`.
    #[inline]
    pub fn count_down(&self) {
        self.count_down_by(1);
    }
}

impl Latch {
    /// Decrements the latch count by `n`, saturating at `0` (`n == 0` is a no-op), and wakes all
    /// waiters on the single transition that reaches `0`. Traps if the latch was poisoned.
    pub fn count_down_by(&self, n: u64) {
        latch_check_unpoisoned(self);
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
        let da = &self.done.state;
        let wa = &self.done.wake;
        {
            let mut cur: u64 = self.remaining.load(rt::sync::Ordering::Acquire);
            loop {
                latch_check_unpoisoned(self);
                if cur == 0 {
                    return;
                }
                let next: u64 = if n >= cur { 0 } else { cur - n };
                if next == 0 {
                    // Link before the `cur -> 0` CAS so no trap between publishing `0` and finishing
                    // `done.notify_all()` can leave waiters stranded on an unset `WaitFlag`: the unwind
                    // bumps and wakes `done.state`, the word they park on, and `done.wake`, so a future
                    // cancellable `Latch` wait wakes too (it must call `latch_check_unpoisoned` before it
                    // parks again).
                    let tok: u64 = if !node_a.is_none() {
                        sync_unwind_link_waking2(node_a, pa, oa, da, os::address(wa), depth)
                    } else {
                        MUTEX_UNWIND_SKIP
                    };
                    let (prev, won) = self.remaining.compare_exchange(
                        cur,
                        0,
                        rt::sync::Ordering::AcqRel,
                        rt::sync::Ordering::Acquire,
                    );
                    if won {
                        self.done.notify_all();
                        mutex_unwind_leave(tok);
                        latch_check_unpoisoned(self);
                        return;
                    }
                    mutex_unwind_leave(tok);
                    {
                        cur = prev;
                        continue;
                    };
                }
                let (prev, won) = self.remaining.compare_exchange(
                    cur,
                    next,
                    rt::sync::Ordering::AcqRel,
                    rt::sync::Ordering::Acquire,
                );
                if won {
                    return;
                }
                {
                    cur = prev;
                    continue;
                };
            }
        }
    }
}

#[cold]
pub(crate) fn latch_wait_slow(l: &Latch) {
    let addr = &l.done.state;
    loop {
        let st: u32 = l.done.state.load(rt::sync::Ordering::Acquire);
        // `@__blood_mutex_unwind` writes `MUTEX_POISONED` before it adds `1` to `done.state`, so an
        // `Acquire` load seeing the bumped word observes the poison too. A trap after the flag was
        // set moves the word `1 -> 2`, which clears `WAIT_FLAG_SET`, so check before testing it.
        latch_check_unpoisoned(l);
        if (st & WAIT_FLAG_SET) != 0 {
            break;
        }
        park_point(addr, st, None, 0);
    }
}

impl Latch {
    /// Blocks until the latch count reaches `0`. Returns immediately if already `0`. Traps if poisoned.
    #[inline]
    pub fn wait(&self) {
        if self.try_wait() {
            return;
        }
        latch_wait_slow(self);
    }
}

impl Latch {
    /// Blocks up to `timeout` until the latch count reaches `0`, returning `true` if released or
    /// `false` on timeout. Returns `true` immediately when already `0`, even for a zero or negative
    /// `timeout`. Traps if the latch is or becomes poisoned.
    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        if self.try_wait() {
            return true;
        }
        if timeout.ns <= 0 {
            return false;
        }
        let total_ns: u64 = timeout.ns as u64;
        // [[WaitFlag.wait_timeout]] would read a `1 -> 2` poison bump as `WAIT_FLAG_HAS_WAKE` and park
        // again for the time left, so this loop checks the poison after every load of `done.state`.
        let start: u64 = os::monotonic_ns();
        let addr = &self.done.state;
        {
            let mut left: u64 = total_ns;
            loop {
                let st: u32 = self.done.state.load(rt::sync::Ordering::Acquire);
                latch_check_unpoisoned(self);
                if (st & WAIT_FLAG_SET) != 0 {
                    break true;
                }
                if left == 0 {
                    break false;
                }
                park_point(addr, st, Some(left), 0);
                let cur: u32 = self.done.state.load(rt::sync::Ordering::Acquire);
                latch_check_unpoisoned(self);
                if (cur & WAIT_FLAG_SET) != 0 {
                    break true;
                }
                // A timed park returns with the word unchanged only when its time is up.
                let parked: u64 = if cur == st { total_ns } else { 0 };
                let next_left: u64 = wait_flag_left(Some(total_ns), start, parked).unwrap_or(0);
                {
                    left = next_left;
                    continue;
                };
            }
        }
    }
}

impl Latch {
    /// Decrements the latch count by `1` (saturating at `0`) and blocks until the count reaches `0`.
    #[inline]
    pub fn arrive_and_wait(&self) {
        self.count_down();
        self.wait();
    }
}
