use crate::threads::translated::*;

/// The live lock words. `UNLOCKED` is acquirable, `LOCKED` is held by one thread, and
/// `LOCKED_CONTENDED` is held with at least one parked contender, so releasing it wakes one.
pub const MUTEX_UNLOCKED: u32 = 0;

pub const MUTEX_LOCKED: u32 = 1;

pub const MUTEX_LOCKED_CONTENDED: u32 = 2;

/// Unrecoverable: the guarded value may already be moved out of its slot (an `@export` trap skips
/// the `defer` write-back). A poisoned cell is never acquirable and never reopened, so
/// [[mutex_lock_slow_inner]], [[mutex_lock_raw_slow]], and every `try_*` path trap
/// deterministically instead of parking on, or reading, a dead cell.
pub const MUTEX_POISONED: u32 = 3;

/// `std.rt.RtTls` word 7: this thread's head of the critical sections that currently hold `T`
/// moved out of its slot (`MutexUnwindNode`s, innermost first). `@__blood_export_unwind` walks it
/// before `_longjmp` and poisons every section the skipped `defer` would have unlocked.
pub const TLS_HELD_MUTEX: u64 = 56;

/// `std.rt.RtTls` word 8: how many `@export` frames this thread is inside.
/// `@__blood_export_enter` raises it, `@__blood_export_leave` lowers it, and a section tagged at
/// depth `d` is poisoned only by the unwind of a frame at depth `d` — so a nested `@export` whose
/// call traps poisons its own sections and leaves an outer frame's live lock alone.
pub const TLS_EXPORT_DEPTH: u64 = 64;

/// The trap-unwind protocol this file and the compiler's emitted walk
/// (`compiler/llvm/llvm_crash_unwind.blood` `write_mutex_unwind`) share, stated once: the two
/// `RtTls` words above, the six words of the `MutexUnwindNode` a held section links
/// ([[MutexUnwindNode]]), and the poison word `MUTEX_POISONED` the walk exchanges into a skipped
/// section's lock. The emitted LLVM reads these, so the two writers cannot drift apart.
pub const MUTEX_NODE_PREV: u64 = 0;

pub const MUTEX_NODE_STATE: u64 = 8;

pub const MUTEX_NODE_OWNER: u64 = 16;

pub const MUTEX_NODE_DEPTH: u64 = 24;

/// Two optional `u32` futex words (`0` = none) that peers of this section park on outside the
/// lock, such as a channel's not-empty / not-full pair. Waking the lock word alone would leave
/// those peers parked forever on a cell nobody will signal again, so after poisoning the walk adds
/// `1` to each named word and wakes everything parked on it: a woken peer retries, finds the lock
/// poisoned and traps instead. The bump comes after the poison exchange, so a peer that reads the
/// bumped word also reads the poison, and a peer about to park on the old value sees it changed.
pub const MUTEX_NODE_WAKE_A: u64 = 32;

pub const MUTEX_NODE_WAKE_B: u64 = 40;

/// The node's size, the `[6 x i64]` its stack slot is.
pub const MUTEX_NODE_BYTES: u64 = 48;

/// Sentinel token returned by [[std.rt.mutex_unwind_enter]] when no `@export` frame is active
/// (`TLS_EXPORT_DEPTH == 0`) or under the VM: never equals an 8-byte-aligned stack node address.
pub(crate) const MUTEX_UNWIND_SKIP: u64 = 0xFFFF_FFFF_FFFF_FFFF;

/// True when `st` marks an unrecoverable mutex cell. The states a live critical section holds
/// (`MUTEX_LOCKED`, `MUTEX_LOCKED_CONTENDED`) are never poison states, so a held lock is never
/// mistaken for an abandoned one.
#[inline]
pub(crate) fn mutex_is_poisoned_state(st: u32) -> bool {
    st == MUTEX_POISONED
}

/// Traps deterministically on same-thread re-entry (pure in VM + native).
pub(crate) fn mutex_trap_deadlock(reentered: bool) {
    assert!(!reentered, "std.sync.mutex_trap_deadlock");
}

/// Traps deterministically when a poisoned cell (or a value still held by a live critical section)
/// would be unwrapped, relocked, or reclaimed.
pub(crate) fn mutex_trap_unrecoverable(bad: bool) {
    assert!(!bad, "std.sync.mutex_trap_unrecoverable");
}

/// Inline, movable mutual-exclusion lock (`linear`, 0 heap allocs; `Portable + Shareable` iff `T: Portable`).
#[derive(Debug)]
pub struct Mutex<T> {
    pub(crate) slot: MutexSlot<T>,
    pub(crate) state: Atomic<u32>,
    pub(crate) ld_id: Atomic<u32>,
    pub(crate) owner_tid: Atomic<u64>,
}

#[inline]
pub(crate) fn mutex_new_any<T: Portable>(value: T) -> Mutex<T> {
    Mutex {
        slot: MutexSlot::new(value),
        state: Atomic::<u32>::new(MUTEX_UNLOCKED),
        ld_id: Atomic::<u32>::new(0),
        owner_tid: Atomic::<u64>::new(0),
    }
}

#[inline]
pub(crate) fn mutex_into_inner_any<T: Portable>(m: Mutex<T>) -> T {
    let st = Atomic::load(&m.state, rt::sync::Ordering::Acquire);
    mutex_trap_unrecoverable(st != MUTEX_UNLOCKED);
    if os::lockdep_maybe_retire() {
        let id = Atomic::load(&m.ld_id, rt::sync::Ordering::Acquire);
        if id != 0 {
            os::lockdep_retire_if_ready(LOCKDEP_ID_TAG | id as u64);
        }
    }
    m.slot.into_inner()
}

impl<T> Mutex<T> {
    pub fn new(value: T) -> Mutex<T>
    where
        T: Portable,
    {
        mutex_new_any::<T>(value)
    }
}

impl<T> Mutex<T> {
    pub fn into_inner(self) -> T
    where
        T: Portable,
    {
        mutex_into_inner_any::<T>(self)
    }
}

/// The lock word, owner word and guarded value's addresses, sealed to `std.sync`: `Shared` and
/// `Channel` read them in this namespace, and no other namespace can take a handle on the cell.
#[inline]
pub(crate) fn mutex_state_addr<T: Portable>(m: &Mutex<T>) -> &Atomic<u32> {
    &m.state
}

#[inline]
pub(crate) fn mutex_owner_addr<T: Portable>(m: &Mutex<T>) -> &Atomic<u64> {
    &m.owner_tid
}

#[inline]
pub(crate) fn mutex_id_addr<T: Portable>(m: &Mutex<T>) -> &Atomic<u32> {
    &m.ld_id
}

#[inline]
pub(crate) fn mutex_value_addr<T: Portable>(m: &Mutex<T>) -> &MutexSlot<T> {
    &m.slot
}

#[inline]
pub(crate) fn mutex_state_load<T: Portable>(m: &Mutex<T>) -> u32 {
    Atomic::load(&m.state, rt::sync::Ordering::Acquire)
}

#[inline]
pub(crate) fn mutex_addrs<'a, T: Portable>(
    m: &'a Mutex<T>,
) -> (&'a Atomic<u32>, &'a Atomic<u64>, &'a MutexSlot<T>) {
    (&m.state, &m.owner_tid, &m.slot)
}

#[inline]
pub(crate) fn mutex_addrs_id<'a, T: Portable>(
    m: &'a Mutex<T>,
) -> (
    &'a Atomic<u32>,
    &'a Atomic<u64>,
    &'a MutexSlot<T>,
    &'a Atomic<u32>,
) {
    (&m.state, &m.owner_tid, &m.slot, &m.ld_id)
}

#[inline]
pub(crate) fn mutex_parts_addrs<'a, T: Portable>(
    slot: &'a MutexSlot<T>,
    state: &'a Atomic<u32>,
    ld_id: &'a Atomic<u32>,
    owner: &'a Atomic<u64>,
) -> (
    &'a Atomic<u32>,
    &'a Atomic<u64>,
    &'a MutexSlot<T>,
    &'a Atomic<u32>,
) {
    (state, owner, slot, ld_id)
}

impl<T> Mutex<T> {
    /// True while a live holder owns the cell (`MUTEX_LOCKED` or `MUTEX_LOCKED_CONTENDED`). A
    /// poisoned cell is not held: it is [[Mutex.is_poisoned]].
    pub fn is_locked(&self) -> bool
    where
        T: Portable,
    {
        let st = mutex_state_load::<T>(self);
        st == MUTEX_LOCKED || st == MUTEX_LOCKED_CONTENDED
    }
}

/// Declares the cell unrecoverable: clears the owner, moves the lock word to `MUTEX_POISONED` so
/// no thread can acquire it, and wakes every parked contender so each traps with
/// [[mutex_trap_unrecoverable]] instead of parking forever. This is the transition a trap-unwind
/// guard performs once `T` may have been moved out of `slot_a`: `@__blood_export_unwind` performs
/// it for every section linked on [[TLS_HELD_MUTEX]] when a trap `_longjmp`s past the skipped
/// `defer`, and `std.sync` tests replay it here. A normal `fail` never poisons: its defers write
/// `T` back, pop the node and unlock.
pub(crate) fn mutex_poison_at(state_a: &Atomic<u32>, owner_a: &Atomic<u64>) {
    owner_a.store(0, rt::sync::Ordering::Release);
    let _prev = state_a.swap(MUTEX_POISONED, rt::sync::Ordering::AcqRel);
    os::wake_all(state_a);
    if os::lockdep_maybe_retire() {
        if os::lockdep_active_tls() {
            os::lockdep_on_unlock(os::address(state_a));
        }
        os::lockdep_retire_if_ready(os::address(state_a));
    }
}

impl<T> Mutex<T> {
    pub fn is_poisoned(&self) -> bool
    where
        T: Portable,
    {
        mutex_is_poisoned_state(mutex_state_load::<T>(self))
    }
}

/// Non-zero unique per-OS-thread ID from `current_tid` (the VM answers the running fiber's id).
/// Owner ID for suspendable locks; returns [[mutex_os_tid]] today and will return the tagged
/// continuation `TLS_TASK_ID` once cooperative parking is wired.
#[inline]
pub(crate) fn mutex_self_tid() -> u64 {
    os::thread_id()
}

#[inline]
pub(crate) fn mutex_same_thread(owner: u64, self_tid: u64) -> bool {
    owner != 0 && owner == self_tid
}

impl<T> Mutex<T> {
    /// True when the calling task (currently the calling OS thread; see [[mutex_self_tid]]) holds `m` (the predicate `mutex_lock_slow_inner` traps on).
    pub fn is_held_by_current_task(&self) -> bool
    where
        T: Portable,
    {
        mutex_same_thread(
            Atomic::load(&self.owner_tid, rt::sync::Ordering::Acquire),
            mutex_self_tid(),
        )
    }
}

/// Unhooked 3-state futex lock over a `u32` word for runtime internals (lockdep, future
/// deterministic scheduler). Never touches `owner_tid`, scheduler hints, or lockdep; traps
/// deterministically on [[MUTEX_POISONED]] (left by a trap an enclosing `@export` frame caught
/// inside [[std.rt.mutex_unwind_raw]]).
#[inline]
pub fn mutex_lock_raw(state_a: &Atomic<u32>) {
    let (cur, won) = state_a.compare_exchange(
        MUTEX_UNLOCKED,
        MUTEX_LOCKED,
        rt::sync::Ordering::Acquire,
        rt::sync::Ordering::Relaxed,
    );
    if won {
        return;
    }
    mutex_lock_raw_slow(state_a, cur);
}

#[cold]
pub(crate) fn mutex_lock_raw_slow(state_a: &Atomic<u32>, initial: u32) {
    let mut cur = initial;
    // Bounded spin before parking, without reading `std.perf.steps()` (`BirOp.PerfCounter`).
    let mut spins: u32 = 0;
    while cur == MUTEX_LOCKED && spins < os::LOCK_SPINS {
        cur = state_a.load(rt::sync::Ordering::Relaxed);
        spins = spins + 1;
    }
    let mut parked = false;
    loop {
        if cur == MUTEX_UNLOCKED {
            let want = if parked {
                MUTEX_LOCKED_CONTENDED
            } else {
                MUTEX_LOCKED
            };
            let (prev, won) = state_a.compare_exchange(
                MUTEX_UNLOCKED,
                want,
                rt::sync::Ordering::Acquire,
                rt::sync::Ordering::Relaxed,
            );
            if won {
                break;
            }
            cur = prev;
            continue;
        }
        mutex_trap_unrecoverable(mutex_is_poisoned_state(cur));
        if cur == MUTEX_LOCKED {
            let (prev, swapped) = state_a.compare_exchange(
                MUTEX_LOCKED,
                MUTEX_LOCKED_CONTENDED,
                rt::sync::Ordering::Relaxed,
                rt::sync::Ordering::Relaxed,
            );
            if !swapped {
                cur = prev;
                continue;
            }
        }
        parked = true;
        os::park(state_a, MUTEX_LOCKED_CONTENDED);
        cur = state_a.load(rt::sync::Ordering::Relaxed);
        continue;
    }
}

/// Releases a lock acquired with [[std.rt.mutex_lock_raw]].
#[inline]
pub fn mutex_unlock_raw(state_a: &Atomic<u32>) {
    let prev = state_a.swap(MUTEX_UNLOCKED, rt::sync::Ordering::Release);
    if prev == MUTEX_LOCKED_CONTENDED {
        os::wake_one(state_a);
    }
}

#[inline]
pub(crate) fn mutex_lock_impl(
    state_a: &Atomic<u32>,
    owner_a: &Atomic<u64>,
    id_a: u64,
    suspendable: bool,
) {
    let ld_ts = if os::lockdep_maybe_on() {
        if id_a != 0 {
            os::lockdep_before_lock_id(id_a)
        } else {
            os::lockdep_before_lock(os::address(state_a))
        }
    } else {
        0
    };
    let tid = if suspendable {
        mutex_self_tid()
    } else {
        os::thread_id()
    };
    let (cur, won) = state_a.compare_exchange(
        MUTEX_UNLOCKED,
        MUTEX_LOCKED,
        rt::sync::Ordering::Acquire,
        rt::sync::Ordering::Relaxed,
    );
    if won {
        owner_a.store(tid, rt::sync::Ordering::Release);
        if ld_ts != 0 {
            let key = if id_a != 0 {
                os::lockdep_read_id_key(id_a)
            } else {
                os::address(state_a)
            };
            if key != 0 {
                os::lockdep_after_acquire(ld_ts, key);
            }
        }
        return;
    }
    mutex_lock_slow_inner(state_a, owner_a, cur, true, suspendable);
    if ld_ts != 0 {
        let key = if id_a != 0 {
            os::lockdep_read_id_key(id_a)
        } else {
            os::address(state_a)
        };
        if key != 0 {
            os::lockdep_after_acquire(ld_ts, key);
        }
    }
}

#[inline]
pub fn mutex_lock_at(state_a: &Atomic<u32>, owner_a: &Atomic<u64>) {
    mutex_lock_impl(state_a, owner_a, 0, false);
}

/// Hint-free, non-allocating runtime mutex acquisition for unwind paths (including VM-reachable
/// cancel-hub recovery in `std.tasks`): never calls `enter_blocking` or `pool_block_hint`, while
/// still trapping deterministically on same-thread re-entry and `MUTEX_POISONED`.
#[inline]
pub fn mutex_lock_no_hint_at(state_a: &Atomic<u32>, owner_a: &Atomic<u64>) {
    let ld_ts = if os::lockdep_maybe_on() && os::tls_get(TLS_UNWIND_TRAP_CODE) == 0 {
        os::lockdep_before_lock(os::address(state_a))
    } else {
        0
    };
    let tid = os::thread_id();
    let (cur, won) = state_a.compare_exchange(
        MUTEX_UNLOCKED,
        MUTEX_LOCKED,
        rt::sync::Ordering::Acquire,
        rt::sync::Ordering::Relaxed,
    );
    if won {
        owner_a.store(tid, rt::sync::Ordering::Release);
        if ld_ts != 0 {
            os::lockdep_after_acquire(ld_ts, os::address(state_a));
        }
        return;
    }
    mutex_lock_slow_inner(state_a, owner_a, cur, false, false);
    if ld_ts != 0 {
        os::lockdep_after_acquire(ld_ts, os::address(state_a));
    }
}

#[cold]
pub(crate) fn mutex_lock_slow_inner(
    state_a: &Atomic<u32>,
    owner_a: &Atomic<u64>,
    initial: u32,
    hint: bool,
    suspendable: bool,
) {
    let tid = if suspendable {
        mutex_self_tid()
    } else {
        os::thread_id()
    };
    mutex_trap_deadlock(mutex_same_thread(
        owner_a.load(rt::sync::Ordering::Acquire),
        tid,
    ));
    mutex_trap_unrecoverable(mutex_is_poisoned_state(initial));
    let mut cur = initial;
    if os::steps() == 0 {
        let mut spins: u32 = 0;
        while cur == MUTEX_LOCKED && spins < os::LOCK_SPINS {
            cur = state_a.load(rt::sync::Ordering::Relaxed);
            spins = spins + 1;
        }
    }
    let mut parked = false;
    loop {
        if cur == MUTEX_UNLOCKED {
            // Never-parked contenders acquire `MUTEX_LOCKED` so uncontended releases skip a wake
            // syscall; a thread that parked acquires `MUTEX_LOCKED_CONTENDED` so any remaining
            // parked waiter is still woken on unlock (3-state futex invariant).
            let want = if parked {
                MUTEX_LOCKED_CONTENDED
            } else {
                MUTEX_LOCKED
            };
            let (prev, won) = state_a.compare_exchange(
                MUTEX_UNLOCKED,
                want,
                rt::sync::Ordering::Acquire,
                rt::sync::Ordering::Relaxed,
            );
            if won {
                owner_a.store(tid, rt::sync::Ordering::Release);
                break;
            }
            cur = prev;
            continue;
        }
        mutex_trap_unrecoverable(mutex_is_poisoned_state(cur));
        if cur == MUTEX_LOCKED {
            let (prev, swapped) = state_a.compare_exchange(
                MUTEX_LOCKED,
                MUTEX_LOCKED_CONTENDED,
                rt::sync::Ordering::Relaxed,
                rt::sync::Ordering::Relaxed,
            );
            if !swapped {
                cur = prev;
                continue;
            }
        }
        parked = true;
        if hint {
            let tok = os::enter_blocking();
            // Sliced whenever no rescue thread is confirmed running (not only while a recovery
            // flag is already up): an abort that arms a replacement after this park began wakes
            // only the rescue thread, so the next slice's handoff must make it instead.
            let retry_ns = os::host_wait_slice_ns();
            if retry_ns == 0 {
                os::park(state_a, MUTEX_LOCKED_CONTENDED);
            } else {
                park_u32_timeout(state_a, MUTEX_LOCKED_CONTENDED, retry_ns, 0);
                if state_a.load(rt::sync::Ordering::Acquire) == MUTEX_LOCKED_CONTENDED {
                    os::block_hint();
                }
            }
            os::exit_blocking(tok);
        } else {
            os::park(state_a, MUTEX_LOCKED_CONTENDED);
        }
        cur = state_a.load(rt::sync::Ordering::Relaxed);
        continue;
    }
}

#[inline]
pub(crate) fn mutex_try_lock_impl(
    state_a: &Atomic<u32>,
    owner_a: &Atomic<u64>,
    id_a: u64,
    suspendable: bool,
) -> bool {
    let ld_ts = if os::lockdep_maybe_on() && os::tls_get(TLS_UNWIND_TRAP_CODE) == 0 {
        if id_a != 0 {
            os::lockdep_prepare_try_lock_id(id_a)
        } else {
            os::lockdep_prepare_try_lock()
        }
    } else {
        0
    };
    let tid = if suspendable {
        mutex_self_tid()
    } else {
        os::thread_id()
    };
    let (_, won) = state_a.compare_exchange(
        MUTEX_UNLOCKED,
        MUTEX_LOCKED,
        rt::sync::Ordering::Acquire,
        rt::sync::Ordering::Relaxed,
    );
    if won {
        owner_a.store(tid, rt::sync::Ordering::Release);
        if ld_ts != 0 {
            let key = if id_a != 0 {
                os::lockdep_read_id_key(id_a)
            } else {
                os::address(state_a)
            };
            if key != 0 {
                os::lockdep_after_acquire(ld_ts, key);
            }
        }
        return true;
    }
    false
}

#[inline]
pub fn mutex_try_lock_at(state_a: &Atomic<u32>, owner_a: &Atomic<u64>) -> bool {
    mutex_try_lock_impl(state_a, owner_a, 0, false)
}

#[inline]
pub(crate) fn mutex_unlock_notify(state_a: &Atomic<u32>, id_a: u64) {
    if os::lockdep_active_tls() && os::tls_get(TLS_UNWIND_TRAP_CODE) == 0 {
        let key = if id_a != 0 {
            os::lockdep_read_id_key(id_a)
        } else {
            os::address(state_a)
        };
        if key != 0 {
            os::lockdep_on_unlock(key);
        }
    }
}

#[inline]
pub(crate) fn mutex_unlock_impl(state_a: &Atomic<u32>, owner_a: &Atomic<u64>, id_a: u64) {
    let cur = state_a.load(rt::sync::Ordering::Relaxed);
    if cur == MUTEX_LOCKED {
        owner_a.store(0, rt::sync::Ordering::Relaxed);
        let (prev, done) = state_a.compare_exchange(
            MUTEX_LOCKED,
            MUTEX_UNLOCKED,
            rt::sync::Ordering::Release,
            rt::sync::Ordering::Relaxed,
        );
        if done {
            mutex_unlock_notify(state_a, id_a);
            return;
        }
        mutex_unlock_slow(state_a, owner_a, id_a, prev, true);
    } else {
        mutex_unlock_slow(state_a, owner_a, id_a, cur, false);
    }
}

#[inline]
pub fn mutex_unlock_at(state_a: &Atomic<u32>, owner_a: &Atomic<u64>) {
    mutex_unlock_impl(state_a, owner_a, 0);
}

#[cold]
pub(crate) fn mutex_unlock_slow(
    state_a: &Atomic<u32>,
    owner_a: &Atomic<u64>,
    id_a: u64,
    initial: u32,
    owner_cleared: bool,
) {
    let mut cur = initial;
    if mutex_is_poisoned_state(cur) {
        if !owner_cleared {
            owner_a.store(0, rt::sync::Ordering::Relaxed);
        }
        os::wake_all(state_a);
        mutex_unlock_notify(state_a, id_a);
        return;
    }
    if cur != MUTEX_LOCKED && cur != MUTEX_LOCKED_CONTENDED {
        // Still clear this thread's lockdep entry when a nested unwind (`unwind_recover_self_locks`)
        // already unlocked an outer-depth lock while skipping `mutex_unlock_notify`.
        mutex_unlock_notify(state_a, id_a);
        return;
    }
    if !owner_cleared {
        owner_a.store(0, rt::sync::Ordering::Relaxed);
    }
    loop {
        let (prev, done) = state_a.compare_exchange(
            cur,
            MUTEX_UNLOCKED,
            rt::sync::Ordering::Release,
            rt::sync::Ordering::Relaxed,
        );
        if done {
            if cur == MUTEX_LOCKED_CONTENDED {
                os::wake_one(state_a);
            }
            mutex_unlock_notify(state_a, id_a);
            return;
        }
        cur = prev;
        if mutex_is_poisoned_state(cur) {
            os::wake_all(state_a);
            mutex_unlock_notify(state_a, id_a);
            return;
        }
        if cur != MUTEX_LOCKED && cur != MUTEX_LOCKED_CONTENDED {
            mutex_unlock_notify(state_a, id_a);
            return;
        }
    }
}

/// One critical section whose `T` is currently moved out of its slot: `{ prev, state_a, owner_a,
/// depth, wake_a, wake_b }`, the node `@__blood_export_unwind` reads at exactly those six offsets.
/// It is a stack value in the frame that runs the section, so the list costs no allocation, and
/// `depth` is the export depth that pushed it: the unwind of the frame at that depth poisons it,
/// and an outer frame's live lock (a smaller depth) is left alone. `wake_a` / `wake_b` name the
/// futex words peers park on outside the lock ([[MUTEX_NODE_WAKE_A]]), `0` when there are none.
/// `@interior_mut`: its stack address is taken via `atomic_addr` and linked into `TLS_HELD_MUTEX`,
/// where fields are written via raw atomic stores and read by `@__blood_export_unwind`.
#[derive(Debug)]
#[repr(C)]
pub(crate) struct MutexUnwindNode {
    pub prev: Atomic<u64>,
    pub state_a: Atomic<u64>,
    pub owner_a: Atomic<u64>,
    pub depth: Atomic<u64>,
    pub wake_a: Atomic<u64>,
    pub wake_b: Atomic<u64>,
}

/// Zeroed stack-slot [[MutexUnwindNode]] for a plain mutex critical section (no external wake
/// words). Declare it in the critical section's outer scope so its address stays live until
/// `defer std.rt.mutex_unwind_leave(tok)` runs; take its address and fill it only when
/// [[mutex_unwind_depth]] is non-zero, keeping the `depth == 0` fast path off `TLS_HELD_MUTEX`.
#[inline(always)]
pub(crate) fn mutex_unwind_blank() -> MutexUnwindNode {
    MutexUnwindNode {
        prev: Atomic::<u64>::new(0),
        state_a: Atomic::<u64>::new(0),
        owner_a: Atomic::<u64>::new(0),
        depth: Atomic::<u64>::new(0),
        wake_a: Atomic::<u64>::new(0),
        wake_b: Atomic::<u64>::new(0),
    }
}

/// Current enclosing `@export` frame depth, or `0` outside any `@export` frame or under the VM
/// (VM fibers have no native `@export` unwind frames or raw TLS). Read once per critical section
/// so the fast path skips linking on one branch and the active path reuses `depth` without
/// re-reading `std.perf.steps()` or [[TLS_EXPORT_DEPTH]].
#[inline(always)]
pub(crate) fn mutex_unwind_depth() -> u64 {
    if os::steps() == 0 {
        os::tls_get(TLS_EXPORT_DEPTH)
    } else {
        0
    }
}

/// Stack node for a section whose peers also park outside the lock, on the futex words
/// `wake_a` and `wake_b` (`0` for none): a trap-unwind poison bumps and wakes them too, so a
/// parked peer traps on the poisoned lock instead of sleeping forever.
#[inline]
pub(crate) fn mutex_unwind_node_waking(
    state_a: u64,
    owner_a: u64,
    wake_a: u64,
    wake_b: u64,
) -> MutexUnwindNode {
    MutexUnwindNode {
        prev: Atomic::<u64>::new(0),
        state_a: Atomic::<u64>::new(state_a),
        owner_a: Atomic::<u64>::new(owner_a),
        depth: Atomic::<u64>::new(mutex_unwind_depth()),
        wake_a: Atomic::<u64>::new(wake_a),
        wake_b: Atomic::<u64>::new(wake_b),
    }
}

#[cold]
pub(crate) fn mutex_unwind_enter_slow(node_a: Node) -> u64 {
    let prev = os::tls_get(TLS_HELD_MUTEX);
    node_a.prev().store(prev, rt::sync::Ordering::Release);
    os::tls_set(TLS_HELD_MUTEX, node_a.addr());
    prev
}

/// Fills a blank caller-frame [[MutexUnwindNode]] at `node_a` (from [[mutex_unwind_blank]],
/// leaving `wake_a` and `wake_b` zero) with `(state_a, owner_a, depth)` and links it onto
/// [[TLS_HELD_MUTEX]], returning the previous head for [[std.rt.mutex_unwind_leave]].
#[cold]
pub(crate) fn mutex_unwind_link_slot(
    node_a: Node,
    state_a: &Atomic<u32>,
    owner_a: &Atomic<u64>,
    depth: u64,
) -> u64 {
    node_a
        .state_a()
        .store(os::address(state_a), rt::sync::Ordering::Relaxed);
    node_a
        .owner_a()
        .store(os::address(owner_a), rt::sync::Ordering::Relaxed);
    node_a.depth().store(depth, rt::sync::Ordering::Relaxed);
    mutex_unwind_enter_slow(node_a)
}

/// Links `node_a` (a caller-frame [[MutexUnwindNode]]'s address) at this thread's
/// held-critical-section head and returns the previous head, the token
/// [[std.rt.mutex_unwind_leave]] restores. Skips TLS linking when `depth == 0` (no enclosing
/// `@export` trap-unwind frame, matching `std.tasks`) or under the VM.
#[inline]
pub fn mutex_unwind_enter(node_a: Node) -> u64 {
    if os::steps() > 0 {
        return MUTEX_UNWIND_SKIP;
    }
    if node_a.depth().load(rt::sync::Ordering::Relaxed) == 0 {
        return MUTEX_UNWIND_SKIP;
    }
    mutex_unwind_enter_slow(node_a)
}

/// Pops back to `token`, the head [[std.rt.mutex_unwind_enter]] reported: this section's `T` is
/// written back, so the trap-unwind guard must no longer poison it.
#[inline(always)]
pub fn mutex_unwind_leave(token: u64) {
    if token != MUTEX_UNWIND_SKIP && os::steps() == 0 {
        os::tls_set(TLS_HELD_MUTEX, token);
    }
}

/// Lets a trap caught by an enclosing `@export` frame poison the lock at `state_a`. `node` is a
/// [[mutex_unwind_blank]] in the caller's frame. Returns the token for [[std.rt.mutex_unwind_leave]].
#[inline(always)]
pub(crate) fn mutex_unwind_link(
    node: &MutexUnwindNode,
    state_a: &Atomic<u32>,
    owner_a: &Atomic<u64>,
) -> u64 {
    let depth = mutex_unwind_depth();
    if depth == 0 {
        return MUTEX_UNWIND_SKIP;
    }
    // SAFETY: the node stays in this frame until `mutex_unwind_leave` has taken it off the list again.
    mutex_unwind_link_slot(unsafe { Node::of(node) }, state_a, owner_a, depth)
}

/// Runs `body` while the caller already holds the raw lock word at `state_a`
/// ([[std.rt.mutex_lock_raw]]). Does not unlock `state_a`; the caller must still release it via
/// [[std.rt.mutex_unlock_raw]] after this call returns (for example with an outer `defer`). A trap
/// in `body` that an enclosing `@export` frame catches
/// leaves [[MUTEX_POISONED]] there and wakes all who wait.
#[inline]
pub fn mutex_unwind_raw<E, R>(
    state_a: &Atomic<u32>,
    body: impl FnOnce() -> Result<R, E>,
) -> Result<R, E> {
    let node = mutex_unwind_blank();
    let depth = mutex_unwind_depth();
    let tok = if depth == 0 {
        MUTEX_UNWIND_SKIP
    } else {
        // SAFETY: the node stays in this frame until `mutex_unwind_leave` has taken it off the list again.
        let node_a: Node = unsafe { Node::of(&node) };
        // A raw word has no owner word for the unwind to clear, so it clears the node's own.
        mutex_unwind_link_slot(node_a, state_a, node_a.owner_a(), depth)
    };
    let end_6__ = { body() };
    mutex_unwind_leave(tok);
    end_6__
}

impl<T> Mutex<T> {
    /// Lends the value to `body` under the lock. When `body` returns or fails, the value is written back and
    /// the lock let go. A trap that an enclosing `@export` frame catches poisons the lock instead.
    #[inline]
    pub fn with<E, R>(&self, body: impl FnOnce(&mut T) -> Result<R, E>) -> Result<R, E>
    where
        T: Portable,
    {
        let (sa, oa, va, ia) =
            mutex_parts_addrs::<T>(&self.slot, &self.state, &self.ld_id, &self.owner_tid);
        mutex_lock_impl(&sa, &oa, os::address(ia), true);
        let end_7__ = {
            let node = mutex_unwind_blank();
            let tok = mutex_unwind_link(&node, &sa, &oa);
            let end_8__ = {
                // SAFETY: this thread holds the lock, so nobody else is at the value until it is let go.
                let val = unsafe { va.lent() };
                body(val)
            };
            mutex_unwind_leave(tok);
            end_8__
        };
        mutex_unlock_impl(&sa, &oa, os::address(ia));
        end_7__
    }
}

impl<T> Mutex<T> {
    /// [[Mutex.with]] without the wait: `.None` when somebody holds the lock. Traps when it is poisoned.
    #[inline]
    pub fn try_with<E, R>(&self, body: impl FnOnce(&mut T) -> Result<R, E>) -> Result<Option<R>, E>
    where
        T: Portable,
    {
        let (sa, oa, va, ia) =
            mutex_parts_addrs::<T>(&self.slot, &self.state, &self.ld_id, &self.owner_tid);
        if !mutex_try_lock_impl(&sa, &oa, os::address(ia), true) {
            // A live holder means "busy", reported as `.None`. A poisoned cell is unrecoverable, so it
            // traps here rather than reporting `.None` forever over moved-from bytes.
            mutex_trap_unrecoverable(mutex_is_poisoned_state(
                sa.load(rt::sync::Ordering::Acquire),
            ));
            return Ok(None);
        }
        let end_9__ = {
            let node = mutex_unwind_blank();
            let tok = mutex_unwind_link(&node, &sa, &oa);
            let end_10__ = 'defer_10: {
                // SAFETY: this thread holds the lock, so nobody else is at the value until it is let go.
                let val = unsafe { va.lent() };
                Ok(Some(match body(val) {
                    Ok(v) => v,
                    Err(e) => break 'defer_10 Err(e),
                }))
            };
            mutex_unwind_leave(tok);
            end_10__
        };
        mutex_unlock_impl(&sa, &oa, os::address(ia));
        end_9__
    }
}
