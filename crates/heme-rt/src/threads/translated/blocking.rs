use crate::threads::translated::*;

/// Bit 28 of the thread's flag word (`TLS_FLAGS`): thread is a `std.rt.OffPoolTasks` worker counted in `BLK_TOTAL_OFF`.
pub const BLK_WORKER_BIT: u64 = 0x1000_0000;

/// Lazy cached bounded blocking OS-thread pool behind `std.rt.OffPoolTasks`, on 128-byte lines.
pub const BLOCKING_MAX_IDLE: u64 = 16;

/// Thread cap while `BLK_CAP_OFF` is `0`; [[blocking_set_cap]] sets another while the pool is empty.
pub const BLOCKING_DEFAULT_CAP: u64 = 64;

/// Queued plus reserved jobs at which [[blocking_fork]] refuses with `.Overloaded` instead of parking.
pub const BLOCKING_QUEUE_CAP: u64 = 1024;

pub const BLOCKING_IDLE_NS: u64 = 5_000_000_000;

pub const BLOCKING_ENTRY_ARG: u64 = 0xFFFF_FFFF_FFFF_FFFF;

pub const BLK_LOCK_OFF: u64 = 17536;

pub const BLK_WAKE_OFF: u64 = 17540;

pub const BLK_OWNER_OFF: u64 = 17544;

pub const BLK_HEAD_OFF: u64 = 17552;

pub const BLK_TAIL_OFF: u64 = 17560;

pub const BLK_TOTAL_OFF: u64 = 17568;

pub const BLK_IDLE_OFF: u64 = 17576;

pub const BLK_QUEUED_OFF: u64 = 17584;

pub const BLK_SPAWN_FAIL_OFF: u64 = 17592;

/// Monotonic non-zero enqueue generation (guarded by `BLK_LOCK_OFF`, same 128-byte line).
pub const BLK_GEN_OFF: u64 = 17600;

/// Jobs admitted by [[blocking_reserve_at]] whose payload is still being copied, not yet linked
/// (guarded by `BLK_LOCK_OFF`, same 128-byte line).
pub const BLK_RESERVED_OFF: u64 = 17608;

/// Configured thread cap, `0` meaning `BLOCKING_DEFAULT_CAP` (written under `BLK_LOCK_OFF`).
pub const BLK_CAP_OFF: u64 = 17616;

/// Cached shared OS-thread budget from [[total_os_threads_max]] (`0` until initialized or on a
/// synthetic test page), shared between `PoolTasks` carriers and `std.rt.OffPoolTasks` threads.
pub(crate) const BLK_BUDGET_OFF: u64 = 17624;

/// Atomic count of currently reserved detached OS threads across `PoolTasks` and `std.rt.OffPoolTasks`
/// (slot 0 occupies the implicit `+ 1`), enforced via CAS before spawning against `BLK_BUDGET_OFF`.
pub(crate) const BLK_BUDGET_USED_OFF: u64 = 17632;

/// Workers owed to queued jobs after one failed to start or died before taking its job
/// ([[blocking_spawn_fail_arm_locked]]), started once a unit is free and the retry is due
/// (guarded by `BLK_LOCK_OFF`, read atomically as a fast-path filter before taking the lock).
pub(crate) const BLK_SPAWN_DEFERRED_OFF: u64 = 17640;

/// Earliest monotonic time (ns) a deferred blocking spawn may be retried after a worker failed to
/// start or died before taking its job (`0`: any time), armed with `BLK_SPAWN_FAIL_OFF` by
/// [[blocking_spawn_fail_arm_locked]] (written under `BLK_LOCK_OFF`, read atomically).
pub(crate) const BLK_SPAWN_RETRY_NS_OFF: u64 = 17648;

/// Exponential backoff (ns) behind `BLK_SPAWN_RETRY_NS_OFF`, `0` again after a spawn succeeds.
pub(crate) const BLK_SPAWN_BACKOFF_OFF: u64 = 17656;

pub const BLK_WAITERS_OFF: u64 = 17664;

pub const BLK_DONE_WAKE_OFF: u64 = 17668;

/// Advanced by every [[blocking_spawn_fail_arm_locked]] (guarded by `BLK_LOCK_OFF`): a creator
/// that read it when reserving its worker resets the backoff only if no failure armed one since
/// ([[blocking_finish_spawn_since]]), so a stale success never erases a newer backoff.
pub(crate) const BLK_SPAWN_ARM_GEN_OFF: u64 = 17672;

/// Heap FIFO node for `std.rt.OffPoolTasks`: `{ next, code, live, pay, gen, _pad, env... }` (16-byte aligned payload).
pub const BLK_NODE_NEXT: u64 = 0;

pub const BLK_NODE_CODE: u64 = 8;

pub const BLK_NODE_LIVE: u64 = 16;

pub const BLK_NODE_PAY: u64 = 24;

pub const BLK_NODE_GEN: u64 = 32;

pub const BLK_NODE_ENV: u64 = 48;

/// Why [[blocking_fork]] did not queue a job. Only `.Overloaded` leaves the pool untouched; it and
/// `.SpawnFailed` (the job's worker failed to start and the job was taken back unrun) hand the job
/// back, so the caller may run it itself ([[blocking_run_inline]]) and never parks behind busy
/// workers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockingForkError {
    OutOfMemory,
    Overloaded,
    SpawnFailed,
}

/// [[pool_scope_link]] for a `std.rt.OffPoolTasks` scope at its first fork on its owner thread (later
/// forks find it linked), so a trap that unwinds this thread into a C host first waits for the
/// scope's children instead of handing their stack borrows back to the host.
pub fn blocking_scope_link(node: BlkNode, cancel: u64, live: u64) {
    if node.w64(0).load(rt::sync::Ordering::Relaxed) == SCOPE_NODE_UNLINKED {
        pool_scope_link(node, cancel, live | SCOPE_BLOCKING_BIT);
    }
}

/// Latches the process's shared OS-thread budget ([[total_os_threads_max]]) into `BLK_BUDGET_OFF`
/// once before acquiring `BLK_LOCK_OFF`, so a trap while reading host limits never leaks the lock.
pub(crate) fn blocking_ensure_budget(page: Page) {
    if page.w64(BLK_BUDGET_OFF).load(rt::sync::Ordering::Acquire) != 0 {
        return;
    }
    let budget: u64 = total_os_threads_max(cpu_count());
    let _ = page.w64(BLK_BUDGET_OFF).compare_exchange(
        0,
        budget,
        rt::sync::Ordering::Release,
        rt::sync::Ordering::Relaxed,
    );
}

/// Concurrency hint for `std.rt.OffPoolTasks`: `min(max(cpus, 2), cap)` when the pool's page
/// can be had (`>= 2` even on 1-core hosts, since `blocking_fork` spawns a dedicated OS thread,
/// unless [[blocking_set_cap]] or the host's shared thread budget chose a cap of `1`).
pub fn blocking_width() -> u64 {
    let page: Page = pool_page();
    if page.is_none() {
        return 1;
    }
    blocking_ensure_budget(page);
    let cpus: u64 = cpu_count();
    let want: u64 = if cpus < 2 { 2 } else { cpus };
    let cap: u64 = blocking_cap_at(page);
    if cap == 0 {
        1
    } else if want > cap {
        cap
    } else {
        want
    }
}

/// Configured blocking thread cap on `page` before applying the shared OS-thread budget.
#[inline]
pub(crate) fn blocking_base_cap_at(page: Page) -> u64 {
    let cap: u64 = pool_ld(page.word(BLK_CAP_OFF));
    if cap == 0 { BLOCKING_DEFAULT_CAP } else { cap }
}

/// The effective blocking thread cap on `page`: `BLK_CAP_OFF` (or `BLOCKING_DEFAULT_CAP` while it
/// is `0`), clamped to the remaining atomic shared OS-thread budget in `BLK_BUDGET_OFF` minus
/// `BLK_BUDGET_USED_OFF + 1`. May return `0` when no blocking worker is running and shared room is
/// exhausted so the pool never oversubscribes the budget (waiters run queued children inline).
pub fn blocking_cap_at(page: Page) -> u64 {
    let base: u64 = blocking_base_cap_at(page);
    let budget: u64 = page.w64(BLK_BUDGET_OFF).load(rt::sync::Ordering::SeqCst);
    if budget == 0 {
        return base;
    }
    let used: u64 = page
        .w64(BLK_BUDGET_USED_OFF)
        .load(rt::sync::Ordering::SeqCst);
    let tot: u64 = page.w64(BLK_TOTAL_OFF).load(rt::sync::Ordering::Acquire);
    let room: u64 = sub_sat_u64(budget, used.wrapping_add(1));
    let limit: u64 = tot.wrapping_add(room);
    if base < limit { base } else { limit }
}

/// Sets `page`'s thread cap (`0` restores `BLOCKING_DEFAULT_CAP`) only while it has no thread, no
/// queued job and no reserved job, so no live thread was ever counted against another cap.
pub fn blocking_set_cap_at(page: Page, cap: u64) -> bool {
    mutex_lock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
    let empty: bool = pool_ld(page.word(BLK_TOTAL_OFF)) == 0
        && pool_ld(page.word(BLK_QUEUED_OFF)) == 0
        && pool_ld(page.word(BLK_RESERVED_OFF)) == 0;
    if empty {
        pool_st(page.word(BLK_CAP_OFF), cap);
    }
    mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
    empty
}

/// Sets the blocking pool's thread cap (`0` restores `BLOCKING_DEFAULT_CAP`). Refused (`false`)
/// once the pool holds a thread or a job, or when its page cannot be had.
pub fn blocking_set_cap(cap: u64) -> bool {
    let page: Page = pool_page();
    if page.is_none() {
        return false;
    }
    blocking_set_cap_at(page, cap)
}

/// Admits one job on `page` while queued plus reserved jobs stay below `BLOCKING_QUEUE_CAP`,
/// counting it in `BLK_RESERVED_OFF` until [[blocking_fork]] links it. Never parks, and takes the
/// lock without a scheduler handoff, so admitting a job whose `live` is already counted cannot trap.
pub fn blocking_reserve_at(page: Page) -> bool {
    pool_lock_no_hint(page.word(BLK_LOCK_OFF), page.word(BLK_OWNER_OFF));
    let reserved: u64 = pool_ld(page.word(BLK_RESERVED_OFF));
    let admit: bool =
        pool_ld(page.word(BLK_QUEUED_OFF)).wrapping_add(reserved) < BLOCKING_QUEUE_CAP;
    if admit {
        pool_st(page.word(BLK_RESERVED_OFF), reserved.wrapping_add(1));
    }
    mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
    admit
}

/// Snapshot `(total, idle, queued)` of the cached blocking pool for diagnostics and tests.
pub fn blocking_counts() -> (u64, u64, u64) {
    if os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire) == 0 {
        return (0, 0, 0);
    }
    mutex_lock_at(pool_at(BLK_LOCK_OFF).r32(), pool_at(BLK_OWNER_OFF).r64());
    let out = (
        pool_ld(pool_at(BLK_TOTAL_OFF)),
        pool_ld(pool_at(BLK_IDLE_OFF)),
        pool_ld(pool_at(BLK_QUEUED_OFF)),
    );
    mutex_unlock_at(pool_at(BLK_LOCK_OFF).r32(), pool_at(BLK_OWNER_OFF).r64());
    out
}

/// Starts one `std.rt.OffPoolTasks` worker bound to `page` (its argument carries the page, so a later
/// `ROOT_POOL_PAGE` swap never moves it onto another page); `created_a` as in [[spawn_worker_raw]].
pub(crate) fn blocking_spawn_on(page: Page, created_a: Word) -> bool {
    let arg: u64 = if !page.is_none() && (page.addr() & 3) == 0 && page.addr() > POOL_SLOTS {
        page.addr() | POOL_BLOCKING_ARG_TAG
    } else {
        BLOCKING_ENTRY_ARG
    };
    spawn_worker_raw(arg, created_a.addr())
}

/// Spawns the one worker a caller already reserved (`BLK_TOTAL_OFF` and one shared-budget unit)
/// inside a trap firewall. A failed spawn, or a trap before the OS thread existed, rolls the
/// reservation back through [[blocking_abort_spawn_at]] (`node`/`gen` as there); a trap after it
/// existed leaves the reservation with the new thread, which owns it. Returns `(started, kept)`,
/// where `kept` is `true` when the thread started or rollback kept `(node, gen)` instead of freeing it.
pub(crate) fn blocking_spawn_guarded(page: Page, node: BlkNode, gen_: u64) -> (bool, bool) {
    let cell = Words::new([0]);
    // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
    let cell_a: Word = unsafe { Word::of(&cell) };
    let trap: u8 = rt_try_run(os::parts(&mut || {
        let _ = blocking_spawn_on(page, cell_a);
    }));
    let created: bool = cell_a.r64().load(rt::sync::Ordering::SeqCst) != 0;
    if trap != 0 {
        os::not_translated("unwind_recover_self_locks");
    }
    if created {
        let _ = std::hint::black_box::<u64>(cell_a.addr());
        return (true, true);
    }
    // The rollback runs inside its own firewall too (taking the blocking lock without a scheduler
    // handoff), so a second trap can never strand the one outstanding reservation.
    cell_a.r64().store(0, rt::sync::Ordering::SeqCst);
    let rb_trap: u8 = rt_try_run(os::parts(&mut || {
        if blocking_abort_spawn_at(page, node, gen_) {
            cell_a.r64().store(1, rt::sync::Ordering::SeqCst);
        }
    }));
    let kept: bool = cell_a.r64().load(rt::sync::Ordering::SeqCst) != 0;
    let _ = std::hint::black_box::<u64>(cell_a.addr());
    if rb_trap != 0 {
        os::not_translated("unwind_recover_self_locks");
    }
    (false, kept)
}

/// Advances and returns the next non-zero enqueue generation on `page` (`page + BLK_LOCK_OFF` held).
pub(crate) fn blocking_next_gen_locked(page: Page) -> u64 {
    let next: u64 = pool_ld(page.word(BLK_GEN_OFF)).wrapping_add(1);
    let gen_: u64 = if next == 0 { 1 } else { next };
    pool_st(page.word(BLK_GEN_OFF), gen_);
    gen_
}

/// Unlinks `(target, gen)` from `page`'s blocking FIFO queue while `page + BLK_LOCK_OFF` is held.
/// Matching `BLK_NODE_GEN` rejects a recycled allocation at `target` after the original node was
/// popped and freed while the caller dropped `BLK_LOCK_OFF` to call [[blocking_spawn]].
pub(crate) fn blocking_unlink_at_locked(page: Page, target: u64, gen_: u64) -> bool {
    let mut prev: BlkNode = BlkNode::NONE;
    // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
    let mut cur: BlkNode = unsafe { BlkNode::at(pool_ld(page.word(BLK_HEAD_OFF))) };
    while !cur.is_none() {
        let next: u64 = cur.w64(BLK_NODE_NEXT).get();
        if cur.addr() == target {
            if cur.w64(BLK_NODE_GEN).get() != gen_ {
                return false;
            }
            if prev.is_none() {
                pool_st(page.word(BLK_HEAD_OFF), next);
            } else {
                prev.w64(BLK_NODE_NEXT).set(next);
            }
            if pool_ld(page.word(BLK_TAIL_OFF)) == cur.addr() {
                pool_st(page.word(BLK_TAIL_OFF), prev.addr());
            }
            let q: u64 = sub_sat_u64(pool_ld(page.word(BLK_QUEUED_OFF)), 1);
            page.w64(BLK_QUEUED_OFF)
                .store(q, rt::sync::Ordering::Release);
            if q <= pool_ld(page.word(BLK_IDLE_OFF)) {
                pool_st(page.word(BLK_SPAWN_FAIL_OFF), 0);
                page.w64(BLK_SPAWN_DEFERRED_OFF)
                    .store(0, rt::sync::Ordering::Release);
            }
            return true;
        }
        prev = cur;
        // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
        cur = unsafe { BlkNode::at(next) };
    }
    false
}

/// Whether `page`'s queued blocking jobs have no worker coming (`page + BLK_LOCK_OFF` is held):
/// more queued than idle threads, and the pool at its effective cap ([[blocking_cap_at]], which the
/// shared OS-thread budget lowers to the workers already running once no unit is free) or a
/// concurrent spawn failed. A waiter in [[blocking_wait]] then runs its own queued child.
pub fn blocking_starved_at_locked(page: Page) -> bool {
    pool_ld(page.word(BLK_QUEUED_OFF)) > pool_ld(page.word(BLK_IDLE_OFF))
        && (pool_ld(page.word(BLK_TOTAL_OFF)) >= blocking_cap_at(page)
            || pool_ld(page.word(BLK_SPAWN_FAIL_OFF)) != 0)
}

/// Wakes every thread parked in [[blocking_wait]] on `page`, if any.
pub(crate) fn blocking_wake_waiters_at(page: Page) {
    if page.w32(BLK_WAITERS_OFF).load(rt::sync::Ordering::SeqCst) != 0 {
        let _ = page
            .w32(BLK_DONE_WAKE_OFF)
            .fetch_add(1, rt::sync::Ordering::SeqCst);
        os::wake_all(page.w32(BLK_DONE_WAKE_OFF));
    }
}

/// Wakes an idle blocking worker or reserves and starts budget-deferred workers on `page` once
/// shared OS-thread budget grows (e.g. after a `PoolTasks` carrier exited or before `blocking_wait`
/// parks). Only spawns for [[blocking_fork]] calls recorded in `BLK_SPAWN_DEFERRED_OFF`, never
/// doubling an already-booting worker. Non-root synthetic pages only wake parked waiters.
pub(crate) fn blocking_wake_capacity_with(page: Page, notify_starved: bool) {
    if page.is_none() {
        return;
    }
    os::fence(rt::sync::Ordering::SeqCst);
    if page.w64(BLK_QUEUED_OFF).load(rt::sync::Ordering::SeqCst) == 0 {
        return;
    }
    if !notify_starved
        && page
            .w64(BLK_SPAWN_DEFERRED_OFF)
            .load(rt::sync::Ordering::SeqCst)
            == 0
    {
        return;
    }
    let is_root: bool = page.addr() == os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire);
    if !is_root {
        if notify_starved {
            blocking_wake_waiters_at(page);
        }
        return;
    }
    // One reservation at a time: reserve one worker (`BLK_TOTAL_OFF` plus one budget unit) under
    // the lock, spawn it inside a trap firewall ([[blocking_spawn_guarded]], which rolls a failed or
    // trapped spawn back), and only then consider the next, so no trap can strand reservations.
    for iter in 0u64..POOL_SLOTS {
        pool_lock_no_hint(page.word(BLK_LOCK_OFF), page.word(BLK_OWNER_OFF));
        let queued: u64 = pool_ld(page.word(BLK_QUEUED_OFF));
        let idle: u64 = pool_ld(page.word(BLK_IDLE_OFF));
        let total: u64 = pool_ld(page.word(BLK_TOTAL_OFF));
        let base_cap: u64 = blocking_base_cap_at(page);
        let deferred: u64 = pool_ld(page.word(BLK_SPAWN_DEFERRED_OFF));
        let mut wake_one: bool = false;
        let mut reserved: bool = false;
        let arm_gen: u64 = pool_ld(page.word(BLK_SPAWN_ARM_GEN_OFF));
        if queued <= idle {
            pool_st(page.word(BLK_SPAWN_FAIL_OFF), 0);
            if deferred != 0 {
                page.w64(BLK_SPAWN_DEFERRED_OFF)
                    .store(0, rt::sync::Ordering::Release);
            }
            if queued > 0 && iter == 0 {
                let _ = page
                    .w32(BLK_WAKE_OFF)
                    .fetch_add(1, rt::sync::Ordering::Release);
                wake_one = true;
            }
        } else if deferred > 0
            && total < base_cap
            && blocking_spawn_retry_ok(page)
            && shared_budget_try_reserve(page)
        {
            page.w64(BLK_SPAWN_DEFERRED_OFF)
                .store(deferred - 1, rt::sync::Ordering::SeqCst);
            page.w64(BLK_TOTAL_OFF)
                .store(total + 1, rt::sync::Ordering::SeqCst);
            reserved = true;
        } else if queued > 0 && idle > 0 && iter == 0 {
            let _ = page
                .w32(BLK_WAKE_OFF)
                .fetch_add(1, rt::sync::Ordering::Release);
            wake_one = true;
        }
        let starved: bool = notify_starved && blocking_starved_at_locked(page);
        mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
        os::fence(rt::sync::Ordering::SeqCst);
        if starved {
            blocking_wake_waiters_at(page);
        }
        if wake_one {
            os::wake_one(page.w32(BLK_WAKE_OFF));
            return;
        }
        if !reserved {
            return;
        }
        if iter == 0 && page.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire) == POOL_RUNNING {
            pool_full_wake_deep_on(page);
        }
        let (started, _) = blocking_spawn_guarded(page, BlkNode::NONE, 0);
        if !started {
            return;
        }
        blocking_finish_spawn_since(page, arm_gen);
    }
}

/// Notifies `std.rt.OffPoolTasks` on `page` that shared OS-thread budget just grew.
pub fn blocking_wake_capacity_at(page: Page) {
    blocking_wake_capacity_with(page, true);
}

/// Rolls back `BLK_TOTAL_OFF` on `page` after a failed `blocking_spawn()` and ensures `node` is
/// never stranded behind busy workers: wakes an idle thread when enough exist, else unlinks
/// `(node, gen)` so the caller can unwind or run it inline (rejecting recycled addresses via `gen`,
/// and, if concurrent siblings remain queued, marking `BLK_SPAWN_FAIL_OFF` and arming a backed-off
/// retry of the missing worker, [[blocking_spawn_fail_arm_locked]]).
pub fn blocking_abort_spawn_at(page: Page, node: BlkNode, gen_: u64) -> bool {
    pool_lock_no_hint(page.word(BLK_LOCK_OFF), page.word(BLK_OWNER_OFF));
    let prev_total: u64 = pool_ld(page.word(BLK_TOTAL_OFF));
    let rem_total: u64 = sub_sat_u64(prev_total, 1);
    page.w64(BLK_TOTAL_OFF)
        .store(rem_total, rt::sync::Ordering::SeqCst);
    let q0: u64 = pool_ld(page.word(BLK_QUEUED_OFF));
    let idle: u64 = pool_ld(page.word(BLK_IDLE_OFF));
    let mut wake_idle: bool = false;
    let mut unlinked: bool = false;
    if q0 > 0 && idle >= q0 {
        let _ = page
            .w32(BLK_WAKE_OFF)
            .fetch_add(1, rt::sync::Ordering::Release);
        pool_st(page.word(BLK_SPAWN_FAIL_OFF), 0);
        page.w64(BLK_SPAWN_DEFERRED_OFF)
            .store(0, rt::sync::Ordering::Release);
        wake_idle = true;
    } else {
        unlinked = blocking_unlink_at_locked(page, node.addr(), gen_);
        if pool_ld(page.word(BLK_QUEUED_OFF)) > idle {
            blocking_spawn_fail_arm_locked(page);
        } else {
            pool_st(page.word(BLK_SPAWN_FAIL_OFF), 0);
            page.w64(BLK_SPAWN_DEFERRED_OFF)
                .store(0, rt::sync::Ordering::Release);
        }
    }
    let starved: bool = blocking_starved_at_locked(page);
    mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
    os::fence(rt::sync::Ordering::SeqCst);
    // The reservation's thread never started: its unit goes back now (wake-only, lock-free); that
    // release already wakes registered waiters, so they are woken once either way.
    let woke: bool = prev_total > 0 && pool_budget_release_woke(page, 1);
    if (starved || unlinked) && !woke {
        blocking_wake_waiters_at(page);
    }
    if wake_idle {
        os::wake_one(page.w32(BLK_WAKE_OFF));
        return true;
    }
    if unlinked {
        os::rt_free(node.addr());
        return false;
    }
    true
}

/// Clears a stale `BLK_SPAWN_FAIL_OFF` after `blocking_spawn()` succeeds, only once queued jobs
/// no longer exceed idle workers (matching [[blocking_pop_locked]]), and resets the retry backoff,
/// all under `BLK_LOCK_OFF`. The backoff is reset only while `BLK_SPAWN_ARM_GEN_OFF` still equals
/// `arm_gen`, read when the worker was reserved: a worker that failed or died meanwhile (this new
/// one included) armed a newer backoff, which a stale success must never erase.
pub(crate) fn blocking_finish_spawn_since(page: Page, arm_gen: u64) {
    if page
        .w64(BLK_SPAWN_BACKOFF_OFF)
        .load(rt::sync::Ordering::Acquire)
        == 0
        && page
            .w64(BLK_SPAWN_FAIL_OFF)
            .load(rt::sync::Ordering::Acquire)
            == 0
    {
        return;
    }
    // No scheduler handoff: callers include a registered `blocking_wait` waiter.
    pool_lock_no_hint(page.word(BLK_LOCK_OFF), page.word(BLK_OWNER_OFF));
    // A worker started and no failure armed since: the next one backs off from the minimum again.
    if pool_ld(page.word(BLK_SPAWN_ARM_GEN_OFF)) == arm_gen {
        page.w64(BLK_SPAWN_BACKOFF_OFF)
            .store(0, rt::sync::Ordering::Release);
        page.w64(BLK_SPAWN_RETRY_NS_OFF)
            .store(0, rt::sync::Ordering::SeqCst);
    }
    if pool_ld(page.word(BLK_QUEUED_OFF)) <= pool_ld(page.word(BLK_IDLE_OFF)) {
        pool_st(page.word(BLK_SPAWN_FAIL_OFF), 0);
    }
    mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
}

/// [[blocking_finish_spawn_since]] for a worker reserved after the latest armed failure.
pub(crate) fn blocking_finish_spawn_at(page: Page) {
    blocking_finish_spawn_since(
        page,
        page.w64(BLK_SPAWN_ARM_GEN_OFF)
            .load(rt::sync::Ordering::SeqCst),
    );
}

/// A worker on `page` failed to start or died before taking a job while queued jobs exceed idle
/// workers (`page + BLK_LOCK_OFF` held): marks the pool starved for its waiters
/// (`BLK_SPAWN_FAIL_OFF`, so a joiner runs its own queued child), records the missing worker as a
/// deferred spawn (never more than the jobs without a thread), and spaces its retry by an
/// exponential backoff that the rescue thread, a watchdog handoff ([[pool_block_hint]]) and
/// [[blocking_wake_capacity_with]] honour ([[blocking_spawn_retry_ok]]). A failure thus delays the
/// retry; it never suppresses it, so a job whose producer waits on something other than
/// [[blocking_wait]] (a channel) still gets a thread.
pub(crate) fn blocking_spawn_fail_arm_locked(page: Page) {
    page.w64(BLK_SPAWN_ARM_GEN_OFF).store(
        pool_ld(page.word(BLK_SPAWN_ARM_GEN_OFF)).wrapping_add(1),
        rt::sync::Ordering::SeqCst,
    );
    page.w64(BLK_SPAWN_FAIL_OFF)
        .store(1, rt::sync::Ordering::SeqCst);
    let want: u64 = sub_sat_u64(
        pool_ld(page.word(BLK_QUEUED_OFF)),
        pool_ld(page.word(BLK_IDLE_OFF)),
    );
    let def: u64 = add_sat_u64(pool_ld(page.word(BLK_SPAWN_DEFERRED_OFF)), 1);
    page.w64(BLK_SPAWN_DEFERRED_OFF).store(
        if def > want { want } else { def },
        rt::sync::Ordering::SeqCst,
    );
    let prev: u64 = pool_ld(page.word(BLK_SPAWN_BACKOFF_OFF));
    let next: u64 = if prev == 0 {
        POOL_SPAWN_BACKOFF_MIN_NS
    } else if prev >= POOL_SPAWN_BACKOFF_MAX_NS / 2 {
        POOL_SPAWN_BACKOFF_MAX_NS
    } else {
        prev.wrapping_mul(2)
    };
    page.w64(BLK_SPAWN_BACKOFF_OFF)
        .store(next, rt::sync::Ordering::Release);
    page.w64(BLK_SPAWN_RETRY_NS_OFF).store(
        add_sat_u64(os::monotonic_ns(), next),
        rt::sync::Ordering::SeqCst,
    );
}

/// Whether a deferred blocking spawn on `page` may be attempted now: no start failed since the last
/// success, or the failure's backoff ([[blocking_spawn_fail_arm_locked]]) elapsed.
pub(crate) fn blocking_spawn_retry_ok(page: Page) -> bool {
    if page
        .w64(BLK_SPAWN_FAIL_OFF)
        .load(rt::sync::Ordering::SeqCst)
        == 0
    {
        return true;
    }
    let r: u64 = page
        .w64(BLK_SPAWN_RETRY_NS_OFF)
        .load(rt::sync::Ordering::SeqCst);
    r == 0 || os::monotonic_ns() >= r
}

/// Whether `page` has deferred blocking spawn demand whose retry is due ([[blocking_spawn_retry_ok]]).
pub(crate) fn blocking_spawn_due(page: Page) -> bool {
    page.w64(BLK_SPAWN_DEFERRED_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0
        && blocking_spawn_retry_ok(page)
}

/// Whether a deferred blocking worker could start on `page` right now: the pool is below its
/// configured cap and the shared OS-thread budget has a unit (or a retired thread's) free.
pub(crate) fn blocking_spawn_room_ok(page: Page) -> bool {
    page.w64(BLK_TOTAL_OFF).load(rt::sync::Ordering::SeqCst) < blocking_base_cap_at(page)
        && shared_budget_room_on(page) != 0
}

/// How long a thread that services deferred blocking spawns on `page` (the rescue thread) may
/// sleep before the next attempt. `0` (until woken) only when no attempt could succeed before
/// something wakes it anyway: no deferred demand, or no room for a worker, which only a budget
/// release (it wakes the rescue thread) can give. A retry still ahead answers the time left (at
/// least 1 ms); one already due while room exists answers [[POOL_SPAWN_BACKOFF_MIN_NS]], never `0`,
/// so a caller whose due check ran just before the deadline never sleeps through it.
pub(crate) fn blocking_spawn_retry_wait_ns(page: Page) -> u64 {
    if page
        .w64(BLK_SPAWN_DEFERRED_OFF)
        .load(rt::sync::Ordering::SeqCst)
        == 0
        || page.w64(BLK_QUEUED_OFF).load(rt::sync::Ordering::SeqCst) == 0
        || !blocking_spawn_room_ok(page)
    {
        return 0;
    }
    if page
        .w64(BLK_SPAWN_FAIL_OFF)
        .load(rt::sync::Ordering::SeqCst)
        == 0
    {
        return POOL_SPAWN_BACKOFF_MIN_NS;
    }
    let r: u64 = page
        .w64(BLK_SPAWN_RETRY_NS_OFF)
        .load(rt::sync::Ordering::SeqCst);
    let now: u64 = os::monotonic_ns();
    if r == 0 || now >= r {
        return POOL_SPAWN_BACKOFF_MIN_NS;
    }
    let left: u64 = r.wrapping_sub(now);
    if left < 1_000_000 { 1_000_000 } else { left }
}

/// A heap FIFO node for one job: `code`, `live` and a copy of the `pay`-byte packet at `env`
/// (the first `JOB_INLINE` bytes zeroed first), or `0` when it cannot be allocated.
pub(crate) fn blocking_node_new(live: u64, code: u64, env: u64, pay: u64) -> BlkNode {
    if pay > 0xFFFF_FFFF_FFFF_FFFF - BLK_NODE_ENV {
        return BlkNode::NONE;
    }
    let alloc_pay: u64 = if pay <= JOB_INLINE { JOB_INLINE } else { pay };
    // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
    let node: BlkNode = unsafe { BlkNode::at(os::rt_alloc(BLK_NODE_ENV + alloc_pay)) };
    if node.is_none() {
        return BlkNode::NONE;
    }
    node.w64(BLK_NODE_NEXT).set(0);
    node.w64(BLK_NODE_CODE).set(code);
    node.w64(BLK_NODE_LIVE).set(live);
    node.w64(BLK_NODE_PAY).set(pay);
    if pay <= JOB_INLINE {
        for i in 0u64..5 {
            node.w64(BLK_NODE_ENV + (i << 3u64)).set(0);
        }
    }
    if pay > 0 {
        // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
        unsafe { os::copy(node.addr(), BLK_NODE_ENV, env, 0, pay) };
    }
    node
}

/// Enqueues a blocking job onto the lazy cached blocking OS-thread pool, to run on a pool thread
/// when native (one is spawned even on 1-core hosts). It is not an off-thread guarantee: a waiter
/// in [[blocking_wait]] runs its own queued child once the pool is starved, and `std.tasks` runs an
/// `.Overloaded` or `.SpawnFailed` job on its producer, so a job must not depend on its producer
/// returning from `fork`. The job is admitted
/// ([[blocking_reserve_at]]) before its payload is copied; a full queue refuses with
/// `.Overloaded` at once, so a producer never parks behind busy workers. `.SpawnFailed` means
/// the worker started for it did not start (OS thread creation, `pthread_create` or `CreateThread`,
/// failed; a step before it failed without trapping, such as no storage for the thread's attributes
/// or a failed attribute initialization, stack size or guard setup; or a trap before the thread
/// existed, such as allocating its start argument), no idle worker was free for
/// every queued job, and the job was unlinked unrun before any thread claimed it (the caller may
/// run it itself, as for `.Overloaded`); a job a worker already popped, or one left queued for idle
/// workers, is never dropped nor handed back (`.Ok`). `live` is untouched on every `Err`.
///
/// Below the pool's cap a job is queued when a thread is there for it: an idle worker, or one
/// reserved for it now. With no idle worker and no unit of the shared OS-thread budget free
/// (carriers or busy workers hold them all), it is refused with `.Overloaded`
/// and runs on its producer when no blocking worker exists at all, or when the producer itself runs
/// a blocking job ([[blocking_in_job]]: a worker, or a job run inline): every busy worker may then
/// be that producer in a nested fork, or waiting on it, so queueing could wait forever. A producer
/// outside any blocking job queues it behind the busy workers instead (one that frees up takes it,
/// and a budget-deferred spawn, `BLK_SPAWN_DEFERRED_OFF`, starts a worker once a unit frees), so
/// `fork(receiver)` followed by a send never runs the receiver on the producer before the send. At
/// the cap a job queues from any producer (a waiter in [[blocking_wait]] runs its own queued child
/// once starved, [[blocking_starved_at_locked]]), unless the queue is full (`.Overloaded`, above).
/// A queued job therefore has a thread only once a worker frees up, a unit frees or a waiter joins
/// it: under a finite budget a busy worker must not wait on a channel for a queued job nobody joins
/// while its producer waits on that worker.
/// The caller counts the job on `live` before the call. Mapping the pool page and node allocation
/// run under trap firewalls; admission, between them, sits outside both and cannot trap (its lock,
/// like the queue lock after it, is taken without a scheduler handoff). A trap in either firewall
/// gives back the admission (if taken) and takes the job off `live` once before re-raising, so an
/// unwind never waits on a job that was never queued. Once linked, the job is its worker's (or its
/// waiter's) to take off `live`.
pub fn blocking_fork(live: u64, code: u64, env: u64, pay: u64) -> Result<(), BlockingForkError> {
    let nc = Words::new([0, 0, 0, 0, 0]);
    // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
    let nc_a: Env = unsafe { Env::of(&nc) };
    let pt: u8 = rt_try_run(os::parts(&mut || {
        let pg: Page = pool_page();
        if !pg.is_none() {
            let _ = os::rt_sanitize_flags();
            blocking_ensure_budget(pg);
        }
        nc_a.w64(8).set(pg.addr());
    }));
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let page: Page = unsafe { Page::at(nc_a.w64(8).get()) };
    if pt != 0 {
        let _ = std::hint::black_box::<u64>(nc_a.addr());
        blocking_done(live);
        os::trap(pt, 0);
    }
    if page.is_none() {
        return Err(BlockingForkError::OutOfMemory);
    }
    if !blocking_reserve_at(page) {
        return Err(BlockingForkError::Overloaded);
    }
    let nt: u8 = rt_try_run(os::parts(&mut || {
        nc_a.w64(0)
            .set(blocking_node_new(live, code, env, pay).addr())
    }));
    // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
    let node: BlkNode = unsafe { BlkNode::at(nc_a.w64(0).get()) };
    let _ = std::hint::black_box::<u64>(nc_a.addr());
    pool_lock_no_hint(page.word(BLK_LOCK_OFF), page.word(BLK_OWNER_OFF));
    pool_st(
        page.word(BLK_RESERVED_OFF),
        sub_sat_u64(pool_ld(page.word(BLK_RESERVED_OFF)), 1),
    );
    if nt != 0 || node.is_none() {
        mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
        if nt != 0 {
            if !node.is_none() {
                let _ = os::rt_try_free(node.addr());
            }
            blocking_done(live);
            os::trap(nt, 0);
        }
        return Err(BlockingForkError::OutOfMemory);
    }
    let queued: u64 = pool_ld(page.word(BLK_QUEUED_OFF)) + 1;
    let idle: u64 = pool_ld(page.word(BLK_IDLE_OFF));
    let total: u64 = pool_ld(page.word(BLK_TOTAL_OFF));
    let base_cap: u64 = blocking_base_cap_at(page);
    let mut wake_one: bool = false;
    let mut need_spawn: bool = false;
    let mut refuse: bool = false;
    let arm_gen: u64 = pool_ld(page.word(BLK_SPAWN_ARM_GEN_OFF));
    if queued <= idle {
        pool_st(page.word(BLK_SPAWN_FAIL_OFF), 0);
        page.w64(BLK_SPAWN_DEFERRED_OFF)
            .store(0, rt::sync::Ordering::Release);
        let _ = page
            .w32(BLK_WAKE_OFF)
            .fetch_add(1, rt::sync::Ordering::Release);
        wake_one = true;
    } else if total < base_cap {
        if shared_budget_try_reserve(page) {
            page.w64(BLK_TOTAL_OFF)
                .store(total + 1, rt::sync::Ordering::SeqCst);
            need_spawn = true;
        } else if total == 0 || blocking_in_job() {
            // No idle worker is left for it and no unit for a new one: no worker exists, or every
            // worker may be this job's own producer (a nested fork) or waiting on it.
            refuse = true;
        } else {
            // Busy workers exist and none of them is this producer: queue behind them, and owe the
            // job a worker for when a unit frees (never more than the jobs without a thread).
            let def: u64 = add_sat_u64(pool_ld(page.word(BLK_SPAWN_DEFERRED_OFF)), 1);
            let want: u64 = queued - idle;
            page.w64(BLK_SPAWN_DEFERRED_OFF).store(
                if def > want { want } else { def },
                rt::sync::Ordering::SeqCst,
            );
        }
    } else if idle > 0 {
        let _ = page
            .w32(BLK_WAKE_OFF)
            .fetch_add(1, rt::sync::Ordering::Release);
        wake_one = true;
    }
    if refuse {
        mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
        let _ = os::rt_try_free(node.addr());
        return Err(BlockingForkError::Overloaded);
    }
    let gen_: u64 = blocking_next_gen_locked(page);
    node.w64(BLK_NODE_GEN).set(gen_);
    // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
    let tail: BlkNode = unsafe { BlkNode::at(pool_ld(page.word(BLK_TAIL_OFF))) };
    if tail.is_none() {
        pool_st(page.word(BLK_HEAD_OFF), node.addr());
    } else {
        tail.w64(BLK_NODE_NEXT).set(node.addr());
    }
    pool_st(page.word(BLK_TAIL_OFF), node.addr());
    page.w64(BLK_QUEUED_OFF)
        .store(queued, rt::sync::Ordering::SeqCst);
    let starved: bool = blocking_starved_at_locked(page);
    mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
    os::fence(rt::sync::Ordering::SeqCst);
    if starved {
        blocking_wake_waiters_at(page);
    }
    if need_spawn && page.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire) == POOL_RUNNING {
        pool_full_wake_deep_on(page);
    }
    if wake_one {
        os::wake_one(page.w32(BLK_WAKE_OFF));
        return Ok(());
    }
    if need_spawn {
        let (started, kept) = blocking_spawn_guarded(page, node, gen_);
        if !started {
            if kept {
                return Ok(());
            }
            return Err(BlockingForkError::SpawnFailed);
        }
        blocking_finish_spawn_since(page, arm_gen);
    }
    Ok(())
}

/// Whether the calling thread runs a blocking job: it is a `std.rt.OffPoolTasks` worker, or a
/// [[PoolRunFrame]] on its chain runs one inline ([[blocking_run_inline]], [[blocking_help_own]]).
/// A fork from such a thread may be the job its producer's busy worker waits on.
pub(crate) fn blocking_in_job() -> bool {
    if (os::tls_get(TLS_FLAGS) & BLK_WORKER_BIT) != 0 {
        return true;
    }
    {
        // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
        let (mut f, mut steps): (Frame, u64) =
            (unsafe { Frame::at(os::tls_get(TLS_POOL_RUN_HEAD)) }, 0);
        loop {
            if f.is_none() || steps >= 4096 {
                break false;
            }
            if f.w64(RUN_FRAME_SLOT).get() == BLOCKING_ENTRY_ARG {
                break true;
            }
            {
                // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
                (f, steps) = (
                    unsafe { Frame::at(f.w64(RUN_FRAME_PREV).get()) },
                    steps.wrapping_add(1),
                );
                continue;
            };
        }
    }
}

/// Whether this thread is running, inline, a blocking job counted on `live`: an `.Overloaded` job
/// ([[blocking_run_inline]]) or a starved waiter's own child ([[blocking_help_own]]) on its
/// [[PoolRunFrame]] chain. Such a job already holds one of `live`'s slots.
pub fn blocking_runs_job_on(live: u64) -> bool {
    {
        // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
        let (mut f, mut steps): (Frame, u64) =
            (unsafe { Frame::at(os::tls_get(TLS_POOL_RUN_HEAD)) }, 0);
        loop {
            if f.is_none() || steps >= 4096 {
                break false;
            }
            if f.w64(RUN_FRAME_LIVE).get() == live {
                break true;
            }
            {
                // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
                (f, steps) = (
                    unsafe { Frame::at(f.w64(RUN_FRAME_PREV).get()) },
                    steps.wrapping_add(1),
                );
                continue;
            };
        }
    }
}

/// Runs, on the calling thread, a job [[blocking_fork]] refused with `.Overloaded`, exactly as a
/// starved waiter runs its own queued child ([[blocking_run_node]]), then takes it off `live`.
/// `false` (with `live` untouched) only when its node cannot be allocated.
///
/// The runnable token is handed off ([[enter_blocking]], which may wake or spawn a carrier and so
/// may trap) and the node allocated under a trap firewall: a trap there takes back the token, takes
/// the job off `live` once and re-raises, so an unwind never waits on a job that will not run.
/// Between that and [[blocking_run_node]] installing its recovery frame nothing can trap.
pub fn blocking_run_inline(live: u64, code: u64, env: u64, pay: u64) -> bool {
    let nc = Words::new([0, 0, 0, 0, 0]);
    // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
    let nc_a: Env = unsafe { Env::of(&nc) };
    let nt: u8 = rt_try_run(os::parts(&mut || {
        let t = enter_blocking(BlockKind::Syscall);
        nc_a.w64(8).set(t.page_id);
        nc_a.w64(16).set(t.slot);
        nc_a.w64(24).set(t.gen_);
        nc_a.w64(0)
            .set(blocking_node_new(live, code, env, pay).addr());
    }));
    let tok = BlockToken {
        page_id: nc_a.w64(8).get(),
        slot: nc_a.w64(16).get(),
        gen_: nc_a.w64(24).get(),
    };
    // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
    let node: BlkNode = unsafe { BlkNode::at(nc_a.w64(0).get()) };
    let _ = std::hint::black_box::<u64>(nc_a.addr());
    if nt != 0 || node.is_none() {
        exit_blocking(tok);
        if nt != 0 {
            blocking_done(live);
            os::trap(nt, 0);
        }
        return false;
    }
    blocking_run_node(node, false, true);
    exit_blocking(tok);
    true
}

pub fn blocking_done_at(page: Page, live: u64) {
    // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
    let _ = unsafe { Word::at(live) }
        .r64()
        .fetch_add(LIVE_DONE, rt::sync::Ordering::SeqCst);
    os::fence(rt::sync::Ordering::SeqCst);
    if !page.is_none() {
        blocking_wake_waiters_at(page);
    }
}

/// Decrements `live` and wakes any thread parked in [[blocking_wait]] without mapping a pool page
/// or touching `live` again.
pub fn blocking_done(live: u64) {
    // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
    let _ = unsafe { Word::at(live) }
        .r64()
        .fetch_add(LIVE_DONE, rt::sync::Ordering::SeqCst);
    os::fence(rt::sync::Ordering::SeqCst);
    let page: Page = {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) }
    };
    if !page.is_none() {
        blocking_wake_waiters_at(page);
    }
}

/// Wait for `std.rt.OffPoolTasks`: parks on `pool_at(BLK_DONE_WAKE_OFF)` and never steals, so its children
/// run on their own threads. The one exception is starvation ([[blocking_starved_at_locked]]): with
/// every thread busy at the cap, a waiter whose own children sit queued would wait forever (`cap`
/// jobs each joining one child hold every thread), so it runs one of its own queued children itself
/// ([[blocking_help_own]]); its stack grows with the program's own nesting, never unrelated work.
pub fn blocking_wait(live: u64, cell: u64, cap: u64) {
    if pool_waited(live, cell, cap) {
        os::pool_wait_check_trap(live, cell);
        return;
    }
    // SAFETY: both names are for the same words, and the second record is not larger.
    let page: Page = unsafe { Page::at(pool_at(0).addr()) };
    let _ = page
        .w32(BLK_WAITERS_OFF)
        .fetch_add(1, rt::sync::Ordering::SeqCst);
    loop {
        let seq: u32 = page.w32(BLK_DONE_WAKE_OFF).load(rt::sync::Ordering::SeqCst);
        os::fence(rt::sync::Ordering::SeqCst);
        if pool_waited(live, cell, cap) {
            break;
        }
        blocking_wake_capacity_with(page, false);
        if pool_waited(live, cell, cap) {
            break;
        }
        if blocking_help_own(live) {
            continue;
        }
        // A pool thread joining a blocking child gives its runnable token back meanwhile. The
        // handoff may trap: drop this waiter's registration before re-raising it, so an unwind
        // never leaks a `BLK_WAITERS_OFF` count.
        let pt: u8 = rt_try_run(os::parts(&mut || {
            park_point(page.word(BLK_DONE_WAKE_OFF).r32(), seq, None, 0)
        }));
        if pt != 0 {
            let _ = page
                .w32(BLK_WAITERS_OFF)
                .fetch_add(0xFFFF_FFFF, rt::sync::Ordering::SeqCst);
            os::trap(pt, 0);
        }
    }
    let _ = page
        .w32(BLK_WAITERS_OFF)
        .fetch_add(0xFFFF_FFFF, rt::sync::Ordering::SeqCst);
    os::pool_wait_check_trap(live, cell);
}

/// Unlinks the oldest queued blocking job counted on `live` on `page` while the pool is starved.
/// Caller holds a `+1` registration on `page + BLK_WAITERS_OFF`; when returning non-zero, drops
/// that registration and wakes any remaining waiters before the caller runs the job inline.
pub(crate) fn blocking_take_own_at(page: Page, live: u64) -> BlkNode {
    // No scheduler handoff here (it may trap, and the caller holds a waiter registration and a
    // block token): the lock's holders never block while holding it.
    pool_lock_no_hint(page.word(BLK_LOCK_OFF), page.word(BLK_OWNER_OFF));
    let node: BlkNode = if blocking_starved_at_locked(page) {
        blocking_find_at_locked(page, live)
    } else {
        BlkNode::NONE
    };
    if !node.is_none() {
        let _ = blocking_unlink_at_locked(page, node.addr(), node.w64(BLK_NODE_GEN).get());
    }
    mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
    if node.is_none() {
        return BlkNode::NONE;
    }
    let _ = page
        .w32(BLK_WAITERS_OFF)
        .fetch_add(0xFFFF_FFFF, rt::sync::Ordering::SeqCst);
    os::fence(rt::sync::Ordering::SeqCst);
    blocking_wake_waiters_at(page);
    node
}

/// Runs, on the waiting thread, the oldest queued blocking job counted on `live` while the pool is
/// starved, dropping the caller's `BLK_WAITERS_OFF` registration across `blocking_run_node` so an
/// `@export` trap unwind never leaks a waiter count. Whether it ran one.
///
/// The runnable-token handoff ([[enter_blocking]], fallible) happens before the node is unlinked,
/// so from the unlink until [[blocking_run_node]] installs its frame nothing can trap. The handoff
/// runs inside a trap firewall: a trap there drops the caller's registration before it is raised
/// again, so an unwind never leaks a `BLK_WAITERS_OFF` count.
pub(crate) fn blocking_help_own(live: u64) -> bool {
    // SAFETY: both names are for the same words, and the second record is not larger.
    let page: Page = unsafe { Page::at(pool_at(0).addr()) };
    // Cheap unlocked prefilter: only a starved pool (more queued than idle) ever hands one back.
    if page.w64(BLK_QUEUED_OFF).load(rt::sync::Ordering::SeqCst)
        <= page.w64(BLK_IDLE_OFF).load(rt::sync::Ordering::SeqCst)
    {
        return false;
    }
    let tc = Words::new([0, 0, 0, 0, 0]);
    // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
    let tc_a: Env = unsafe { Env::of(&tc) };
    let ht: u8 = rt_try_run(os::parts(&mut || {
        let t = enter_blocking(BlockKind::Syscall);
        tc_a.w64(0).set(t.page_id);
        tc_a.w64(8).set(t.slot);
        tc_a.w64(16).set(t.gen_);
    }));
    if ht != 0 {
        os::not_translated("unwind_recover_self_locks");
        let _ = page
            .w32(BLK_WAITERS_OFF)
            .fetch_add(0xFFFF_FFFF, rt::sync::Ordering::SeqCst);
        os::trap(ht, 0);
    }
    let tok = BlockToken {
        page_id: tc_a.w64(0).get(),
        slot: tc_a.w64(8).get(),
        gen_: tc_a.w64(16).get(),
    };
    let _ = std::hint::black_box::<u64>(tc_a.addr());
    let node: BlkNode = blocking_take_own_at(page, live);
    if node.is_none() {
        exit_blocking(tok);
        return false;
    }
    blocking_run_node(node, false, false);
    exit_blocking(tok);
    let _ = page
        .w32(BLK_WAITERS_OFF)
        .fetch_add(1, rt::sync::Ordering::SeqCst);
    true
}

/// The oldest queued node counted on `live` on `page`, or `0`. `page + BLK_LOCK_OFF` is held.
pub(crate) fn blocking_find_at_locked(page: Page, live: u64) -> BlkNode {
    {
        // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
        let mut cur: BlkNode = unsafe { BlkNode::at(pool_ld(page.word(BLK_HEAD_OFF))) };
        loop {
            if cur.is_none() || cur.w64(BLK_NODE_LIVE).get() == live {
                break cur;
            }
            {
                // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
                cur = unsafe { BlkNode::at(cur.w64(BLK_NODE_NEXT).get()) };
                continue;
            };
        }
    }
}

pub(crate) fn blocking_pop_locked(page: Page) -> BlkNode {
    // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
    let head: BlkNode = unsafe { BlkNode::at(pool_ld(page.word(BLK_HEAD_OFF))) };
    if head.is_none() {
        return BlkNode::NONE;
    }
    let next: u64 = head.w64(BLK_NODE_NEXT).get();
    pool_st(page.word(BLK_HEAD_OFF), next);
    if next == 0 {
        pool_st(page.word(BLK_TAIL_OFF), 0);
    }
    let q: u64 = sub_sat_u64(pool_ld(page.word(BLK_QUEUED_OFF)), 1);
    page.w64(BLK_QUEUED_OFF)
        .store(q, rt::sync::Ordering::Release);
    if q <= pool_ld(page.word(BLK_IDLE_OFF)) {
        pool_st(page.word(BLK_SPAWN_FAIL_OFF), 0);
        page.w64(BLK_SPAWN_DEFERRED_OFF)
            .store(0, rt::sync::Ordering::Release);
    }
    head
}

/// The page a blocking worker serves: the one it captured at start (`WCTX_PAGE`), else the root.
#[inline]
pub(crate) fn blocking_ctx_page(ctx: Ctx) -> Page {
    let p: u64 = if !ctx.is_none() {
        ctx.w64(WCTX_PAGE).get()
    } else {
        0
    };
    if p != 0 {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        unsafe { Page::at(p) }
    } else {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) }
    }
}

/// A blocking worker leaving the pool (page lock held): drops it from `BLK_TOTAL_OFF` and charges
/// its shared-budget unit to the exiting thread (`WCTX_OWES`), released only once the OS thread is
/// gone ([[pool_thread_exit_hook]]), never while it still runs beside a replacement.
pub(crate) fn blocking_retire_locked(page: Page, ctx: Ctx) {
    let prev_tot: u64 = pool_ld(page.word(BLK_TOTAL_OFF));
    page.w64(BLK_TOTAL_OFF)
        .store(sub_sat_u64(prev_tot, 1), rt::sync::Ordering::SeqCst);
    if !ctx.is_none() {
        if prev_tot > 0 {
            ctx.w64(WCTX_OWES).set(1);
        }
        ctx.w64(WCTX_EXIT).set(1);
    }
}

/// Pops the next queued blocking job, trimming slabs and parking up to `BLOCKING_IDLE_NS` when
/// idle (up to `BLOCKING_MAX_IDLE` cached threads), or tearing down and returning `0` to exit.
pub(crate) fn blocking_take_or_exit(san: bool) -> u64 {
    // SAFETY: the thread-local word holds the record of this thread, which is in the frame of its first function, or 0.
    let ctx: Ctx = unsafe { Ctx::at(os::tls_get(TLS_WORKER_CTX)) };
    let page: Page = blocking_ctx_page(ctx);
    mutex_lock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
    let fast: BlkNode = blocking_pop_locked(page);
    if !fast.is_none() {
        if !ctx.is_none() {
            worker_ctx_claim(
                ctx,
                fast.w64(BLK_NODE_LIVE).get(),
                fast.addr(),
                1,
                HELP_DEPTH_MAX,
                0,
            );
        }
        mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
        return fast.addr();
    }
    if pool_ld(page.word(BLK_IDLE_OFF)) >= BLOCKING_MAX_IDLE {
        blocking_retire_locked(page, ctx);
        mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
        worker_teardown(true);
        return 0;
    }
    mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
    if !san {
        // Blocking workers set `POOL_WORKER_BIT` and latch `!san` in `blocking_worker_main`.
        // Skip the intermediate `SLAB_KEEP_WORKER` trim in `worker_exit(true)` by passing
        // `false` to release the arena, then flush free lists and trim once to `SLAB_KEEP_IDLE`.
        worker_exit(false);
        let table: u64 = os::tls_get(TLS_BUF_EXT);
        for k in 0u64..BUF_CACHE_CLASSES {
            os::buf_flush_class(k, table, false);
        }
        if table >= 8 {
            os::slab_trim_pool(table, SLAB_KEEP_IDLE);
        }
    }
    let deadline: u64 = add_sat_u64(os::monotonic_ns(), BLOCKING_IDLE_NS);
    mutex_lock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
    loop {
        let got: BlkNode = blocking_pop_locked(page);
        if !got.is_none() {
            if !ctx.is_none() {
                worker_ctx_claim(
                    ctx,
                    got.w64(BLK_NODE_LIVE).get(),
                    got.addr(),
                    1,
                    HELP_DEPTH_MAX,
                    0,
                );
            }
            mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
            break got.addr();
        }
        let now: u64 = os::monotonic_ns();
        let idle: u64 = pool_ld(page.word(BLK_IDLE_OFF));
        if now >= deadline || idle >= BLOCKING_MAX_IDLE {
            blocking_retire_locked(page, ctx);
            mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
            worker_teardown(true);
            break 0;
        }
        pool_st(page.word(BLK_IDLE_OFF), idle + 1);
        if !ctx.is_none() {
            ctx.w64(WCTX_IDLE).set(1);
        }
        let seq: u32 = page.w32(BLK_WAKE_OFF).load(rt::sync::Ordering::Relaxed);
        mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
        park_u32_timeout(page.w32(BLK_WAKE_OFF), seq, deadline - now, 0);
        mutex_lock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
        pool_st(
            page.word(BLK_IDLE_OFF),
            sub_sat_u64(pool_ld(page.word(BLK_IDLE_OFF)), 1),
        );
        if !ctx.is_none() {
            ctx.w64(WCTX_IDLE).set(0);
        }
    }
}

pub(crate) fn blocking_worker_init_step(ctx_a: Ctx) {
    os::tsys_thread_init();
    os::tls_set(
        TLS_FLAGS,
        os::tls_get(TLS_FLAGS) | POOL_WORKER_BIT | BLK_WORKER_BIT,
    );
    let me: u64 = os::pool_tid();
    ctx_a.w64(WCTX_ME).set(me);
    let page: Page = blocking_ctx_page(ctx_a);
    ctx_a.w64(WCTX_PAGE).set(page.addr());
    pool_worker_scrub_tid(page, me);
    let san: bool = (os::rt_sanitize_flags() & CACHE_SAN_ACTIVE) != 0;
    ctx_a.w64(WCTX_SAN).set(if san { 1 } else { 0 });
    if !san {
        let _ = worker_try_enter();
    }
}

pub(crate) fn blocking_worker_loop_body(ctx_a: Ctx) {
    let me: u64 = ctx_a.w64(WCTX_ME).get();
    let san: bool = ctx_a.w64(WCTX_SAN).get() != 0;
    loop {
        // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
        let node: BlkNode = unsafe { BlkNode::at(blocking_take_or_exit(san)) };
        ctx_a.w64(WCTX_CONSEC).set(0);
        if node.is_none() {
            ctx_a.w64(WCTX_EXIT).set(1);
            pool_worker_scrub_tid(blocking_ctx_page(ctx_a), me);
            break;
        }
        blocking_run_node_exec(node, san, os::rt_state_get(STATE_ARENA_CAP), true, false);
    }
}

/// A `std.rt.OffPoolTasks` worker body on the calling thread, serving the root page (tests drive it directly).
pub fn blocking_worker_main() -> u64 {
    blocking_worker_main_on(Page::NONE, false)
}

/// A `std.rt.OffPoolTasks` worker serving `page` (the root page when `0`), captured once so a later
/// `ROOT_POOL_PAGE` swap never moves it. `spawned`: a pool-created OS thread, which releases a
/// budget unit it retired owing only after it exits ([[pool_worker_ctx_exit]]).
pub fn blocking_worker_main_on(page: Page, spawned: bool) -> u64 {
    let ctx = Words::ctx(BLOCKING_ENTRY_ARG, 1, page.addr());
    // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
    let ctx_a: Ctx = unsafe { Ctx::of(&ctx) };
    os::tls_set(TLS_WORKER_CTX, ctx_a.addr());
    let init_trap: u8 = rt_try_run(os::parts(&mut || blocking_worker_init_step(ctx_a)));
    if init_trap != 0 {
        let _ = rt_try_run(os::parts(&mut || {
            os::not_translated("blocking_worker_abort_exit")
        }));
        os::tls_set(TLS_WORKER_CTX, 0);
        pool_worker_ctx_exit(ctx_a, spawned);
        let _ = std::hint::black_box::<u64>(ctx_a.addr());
        return 0;
    }
    loop {
        let step_trap: u8 = rt_try_run(os::parts(&mut || blocking_worker_loop_body(ctx_a)));
        if step_trap == 0 {
            break;
        }
        let rec_trap: u8 = rt_try_run(os::parts(&mut || {
            os::not_translated("blocking_worker_recover")
        }));
        if rec_trap != 0 {
            let _ = rt_try_run(os::parts(&mut || {
                os::not_translated("blocking_worker_abort_exit")
            }));
            break;
        }
        if ctx_a.w64(WCTX_EXIT).get() != 0 {
            break;
        }
    }
    os::tls_set(TLS_WORKER_CTX, 0);
    pool_worker_ctx_exit(ctx_a, spawned);
    let _ = std::hint::black_box::<u64>(ctx_a.addr());
    0
}

/// Runs the queued job `node` holds, frees the node and takes the job off its scope's live word. A
/// sanitized worker (`san`) runs it in an arena of its own; a waiter helping ([[blocking_help_own]])
/// runs it in its own. `forked_inline`: the job's own fork runs it ([[blocking_run_inline]]).
pub(crate) fn blocking_run_node(node: BlkNode, san: bool, forked_inline: bool) {
    blocking_run_node_exec(
        node,
        san,
        os::rt_state_get(STATE_ARENA_CAP),
        false,
        forked_inline,
    );
}

pub(crate) fn blocking_run_node_with_cap(node: BlkNode, san: bool, arena_cap: u64) {
    blocking_run_node_exec(node, san, arena_cap, false, false);
}

pub(crate) fn blocking_run_node_exec(
    node: BlkNode,
    san: bool,
    arena_cap: u64,
    top: bool,
    forked_inline: bool,
) {
    let ctx: Ctx = if top {
        // SAFETY: the thread-local word holds the record of this thread, which is in the frame of its first function, or 0.
        unsafe { Ctx::at(os::tls_get(TLS_WORKER_CTX)) }
    } else {
        Ctx::NONE
    };
    let code: u64 = node.w64(BLK_NODE_CODE).get();
    let live: u64 = node.w64(BLK_NODE_LIVE).get();
    let pay: u64 = node.w64(BLK_NODE_PAY).get();
    let prev_frame: u64 = os::tls_get(TLS_POOL_RUN_HEAD);
    let prev_tag: u64 = os::tls_get(TLS_POOL_ROOT_TAG);
    let prev_cancel_cell: u64 = os::tls_get(TLS_CANCEL_CELL);
    let prev_cancel_hub: u64 = os::tls_get(TLS_CANCEL_HUB);
    let prev_pb: u64 = os::tls_get(TLS_PENDING_BOX);
    let prev_pd: u64 = os::tls_get(TLS_PENDING_DROP);
    let entry_depth: u64 = os::tls_get(TLS_EXPORT_DEPTH);
    let prev_job_id: u64 = job_id_word();
    let page: Page = if !ctx.is_none() {
        blocking_ctx_page(ctx)
    } else {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) }
    };
    let mut prof_job: bool = false;
    let mut trap: u8 = 0;
    if pay <= JOB_INLINE {
        let e0: u64 = node.w64(BLK_NODE_ENV).get();
        let e1: u64 = node.w64(BLK_NODE_ENV + 8).get();
        let e2: u64 = node.w64(BLK_NODE_ENV + 16).get();
        let e3: u64 = node.w64(BLK_NODE_ENV + 24).get();
        let e4: u64 = node.w64(BLK_NODE_ENV + 32).get();
        if !ctx.is_none() {
            ctx.w64(WCTX_HEAP).set(0);
        }
        let pre_ft: u8 = os::rt_try_free(node.addr());
        if pre_ft != 0 {
            let _ = os::not_translated("scope_meta_publish_trap_chain");
            if !ctx.is_none() {
                ctx.w64(WCTX_LIVE).set(0);
            }
            let _ = os::not_translated("live_done_trap");
            os::fence(rt::sync::Ordering::SeqCst);
            let p2: Page = if !page.is_none() {
                page
            } else {
                // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) }
            };
            if !p2.is_none() {
                blocking_wake_waiters_at(p2);
            }
            return;
        }
        let env = Words::new([e0, e1, e2, e3, e4]);
        let at: u64 = if pay == 0 {
            0
        } else {
            // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
            unsafe { Env::of(&env) }.addr()
        };
        let frame = Words::new([
            prev_frame,
            os::rt_state_get(STATE_ACTIVE_SCOPE),
            page.addr(),
            BLOCKING_ENTRY_ARG,
            HELP_DEPTH_MAX,
            0,
            prev_tag,
            live,
            0,
            entry_depth,
            prev_job_id,
        ]);
        // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
        let frame_a: Frame = unsafe { Frame::of(&frame) };
        if !ctx.is_none() {
            ctx.w64(WCTX_FRAME).set(frame_a.addr());
        }
        os::tls_set(TLS_POOL_RUN_HEAD, frame_a.addr());
        os::tls_set(TLS_PENDING_BOX, 0);
        os::tls_set(TLS_PENDING_DROP, 0);
        let (prev_mask, prev_cont) = os::interrupt_save_clear();
        let _ = os::job_id_enter(forked_inline);
        prof_job = os::rt_prof_job_enter();
        if !ctx.is_none() && prof_job {
            ctx.w64(WCTX_PROF).set(1);
        }
        if san && !worker_try_enter_cap(arena_cap) {
            trap = TRAP_ARENA_OUT_OF_MEMORY;
        } else {
            // SAFETY: the code came from `os::parts` together with an environment of this kind, and the environment is there until the call returns.
            unsafe { os::job_run(code, at) };
            trap = tls_take_job_trap();
        }
        if !ctx.is_none() && trap != 0 {
            ctx.w64(WCTX_TRAP).set(trap as u64);
        }
        os::tls_set(TLS_PENDING_BOX, prev_pb);
        os::tls_set(TLS_PENDING_DROP, prev_pd);
        os::tls_set(TLS_CANCEL_CELL, prev_cancel_cell);
        os::tls_set(TLS_CANCEL_HUB, prev_cancel_hub);
        os::interrupt_restore(prev_mask, prev_cont);
        os::job_id_restore(prev_job_id);
        if san {
            let tt: u8 = rt_try_run(os::parts(&mut || worker_teardown(true)));
            if tt != 0 && trap == 0 {
                trap = tt;
                if !ctx.is_none() {
                    ctx.w64(WCTX_TRAP).set(tt as u64);
                }
            }
            if os::rt_state_get(STATE_ARENA_BASE) != 0 {
                let _ = rt_try_run(os::parts(&mut || worker_teardown(false)));
            }
        }
        if !ctx.is_none() {
            ctx.w64(WCTX_FRAME).set(0);
        }
        os::tls_set(TLS_POOL_RUN_HEAD, prev_frame);
        let _ = std::hint::black_box::<u64>(frame_a.addr());
    } else {
        let frame = Words::new([
            prev_frame,
            os::rt_state_get(STATE_ACTIVE_SCOPE),
            page.addr(),
            BLOCKING_ENTRY_ARG,
            HELP_DEPTH_MAX,
            0,
            prev_tag,
            live,
            node.addr(),
            entry_depth,
            prev_job_id,
        ]);
        // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
        let frame_a: Frame = unsafe { Frame::of(&frame) };
        if !ctx.is_none() {
            ctx.w64(WCTX_FRAME).set(frame_a.addr());
        }
        os::tls_set(TLS_POOL_RUN_HEAD, frame_a.addr());
        os::tls_set(TLS_PENDING_BOX, 0);
        os::tls_set(TLS_PENDING_DROP, 0);
        let (prev_mask, prev_cont) = os::interrupt_save_clear();
        let _ = os::job_id_enter(forked_inline);
        prof_job = os::rt_prof_job_enter();
        if !ctx.is_none() && prof_job {
            ctx.w64(WCTX_PROF).set(1);
        }
        if san && !worker_try_enter_cap(arena_cap) {
            trap = TRAP_ARENA_OUT_OF_MEMORY;
        } else {
            // SAFETY: the code came from `os::parts` together with an environment of this kind, and the environment is there until the call returns.
            unsafe { os::job_run(code, node.word(BLK_NODE_ENV).addr()) };
            trap = tls_take_job_trap();
        }
        if !ctx.is_none() && trap != 0 {
            ctx.w64(WCTX_TRAP).set(trap as u64);
        }
        os::tls_set(TLS_PENDING_BOX, prev_pb);
        os::tls_set(TLS_PENDING_DROP, prev_pd);
        os::tls_set(TLS_CANCEL_CELL, prev_cancel_cell);
        os::tls_set(TLS_CANCEL_HUB, prev_cancel_hub);
        os::interrupt_restore(prev_mask, prev_cont);
        os::job_id_restore(prev_job_id);
        if san {
            let tt: u8 = rt_try_run(os::parts(&mut || worker_teardown(true)));
            if tt != 0 && trap == 0 {
                trap = tt;
                if !ctx.is_none() {
                    ctx.w64(WCTX_TRAP).set(tt as u64);
                }
            }
            if os::rt_state_get(STATE_ARENA_BASE) != 0 {
                let _ = rt_try_run(os::parts(&mut || worker_teardown(false)));
            }
        }
        // Clear heap ownership before freeing while `frame_a` stays linked, so a guard-free trap
        // under `BLOOD_RT_GUARD=1` neither double-frees `node` nor strands `live`.
        frame_a.w64(RUN_FRAME_HEAP_ENV).set(0);
        if !ctx.is_none() {
            ctx.w64(WCTX_HEAP).set(0);
        }
        let ft: u8 = os::rt_try_free(node.addr());
        if ft != 0 && trap == 0 {
            trap = ft;
            if !ctx.is_none() {
                ctx.w64(WCTX_TRAP).set(ft as u64);
            }
        }
        if !ctx.is_none() {
            ctx.w64(WCTX_FRAME).set(0);
        }
        os::tls_set(TLS_POOL_RUN_HEAD, prev_frame);
        let _ = std::hint::black_box::<u64>(frame_a.addr());
    }
    if prof_job {
        os::rt_prof_flush_thread(false);
        os::rt_prof_job_leave();
        if !ctx.is_none() {
            ctx.w64(WCTX_PROF).set(0);
        }
    }
    if trap != 0 {
        let _ = os::not_translated("scope_meta_publish_trap_chain");
        if !ctx.is_none() {
            ctx.w64(WCTX_LIVE).set(0);
            ctx.w64(WCTX_TRAP).set(0);
        }
        let _ = os::not_translated("live_done_trap");
        os::fence(rt::sync::Ordering::SeqCst);
        let p2: Page = if !page.is_none() {
            page
        } else {
            // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
            unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) }
        };
        if !p2.is_none() {
            blocking_wake_waiters_at(p2);
        }
    } else {
        if !ctx.is_none() {
            ctx.w64(WCTX_LIVE).set(0);
        }
        if !ctx.is_none() && !page.is_none() {
            blocking_done_at(page, live);
        } else {
            blocking_done(live);
        }
    }
}
