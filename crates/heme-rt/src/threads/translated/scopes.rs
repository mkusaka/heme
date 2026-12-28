use crate::threads::translated::*;

/// Sealed error marker for tasks that cannot fail (`Copy`). Zero-variant enums are
/// currently rejected (`compiler/resolve/items.blood`), so a private unit field prevents
/// construction outside `std.tasks`; `std.tasks` never constructs a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoError {
    pub(crate) _uninhabited: (),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cancelled {}
rt::shown_piece!(Cancelled);
impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Cancelled {}")
    }
}

/// Raised by `with_timeout(d) { ... }` when `d <= 0` (immediately, without running the body) or
/// when `d` elapses before the body finishes. `with_timeout` races the body against
/// `CancelToken.wait_timeout` through `Tasks.fork` (matching `race` and `race_ok`), so for `d > 0`
/// deadline cancellation requires a concurrent `Tasks` layer (`Tasks.Deterministic` under the BIR
/// VM's cooperative fibers, or `PoolTasks` natively). Under native
/// `Tasks.Deterministic` (where `Tasks.fork` runs inline) or when a pool falls back to inline
/// execution under exhaustion, a blocking or long-running body cannot be preempted by the timer
/// task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timeout {}
rt::shown_piece!(Timeout);
impl std::fmt::Display for Timeout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Timeout {}")
    }
}

/// A scope's cancellation flag, plus the parent flag it inherits. Its addresses are sealed, so a
/// token comes only from `Tasks`, `ScopeFrame.token`, or `CancelSource.token` and no caller can point one at arbitrary
/// memory: cancelling is one atomic store of `1`, through `Tasks`. Strictly scope-bound: its
/// address names the enclosing `ScopeFrame`'s inline `cancel_cell` (zero heap allocation).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CancelToken {
    pub(crate) cancel_addr: u64,
    pub(crate) parent_addr: u64,
}

impl CancelToken {
    pub fn cancel(self) {
        native_cancel(self);
    }
}

impl CancelToken {
    pub fn is_cancelled(self) -> bool {
        det_is_cancelled(self)
    }
}

/// Stack-pinned scope frame with inline atomic cancel/seq/PRNG/live cells (0 B heap per scope).
/// `cancel_cell` holds the parent scope's cancel address (`0` at a root) until cancelled or exited,
/// then `SCOPE_CANCELLED`, so a scope-bound `CancelToken` walks every enclosing scope inline.
/// Bit 62 tag marking `TaskInner.cancel_addr` as a `CancelHub` address so `Task.cancel` fires
/// registered wakers in addition to setting `SCOPE_CANCELLED` on `cancel_cell`.
pub(crate) const CANCEL_KEY_IS_HUB: u64 = 0x4000_0000_0000_0000;

pub(crate) const CANCEL_KEY_ADDR_MASK: u64 = 0x3FFF_FFFF_FFFF_FFFF;

/// One waiter on a [[CancelHub]]'s doubly linked `waiters` list (`next` / `prev`, so unlinking is
/// two neighbour writes). A fire detaches it under the hub lock, setting `firing` and setting
/// `linked_hub`'s detached bit ([[CANCEL_WAIT_DETACHED_BIT]]), then wakes it with every lock
/// released and drops `firing` as its last touch ([[cancel_wait_wake_futex_chain]]), so
/// [[cancel_wait_detach]] waits for `firing == 0` before the frame holding the node may return.
/// Keeping the hub address in `linked_hub` until the waiter finishes unlocking (cleared before
/// [[cancel_wait_drain]]) lets trap unwind recover a hub lock even when a fire detached the node
/// concurrently. `unwind_prev` /
/// `unwind_depth` put it on this thread's trap-unwind chain ([[TLS_CANCEL_WAIT]]) while an
/// `@export` frame is live (`0` depth: not on it). `wake_cell` is a [[std.sys.Poll.Live]] wake
/// cell a native fire signals ([[poll_cancel_wake]]), `0` for a futex-only waiter.
#[derive(Debug)]
pub(crate) struct CancelWaitCore {
    pub next: Atomic<u64>,
    pub prev: Atomic<u64>,
    pub linked_hub: Atomic<u64>,
    pub firing: Atomic<u32>,
    pub unwind_prev: Atomic<u64>,
    pub unwind_depth: Atomic<u64>,
    pub futex_u32_addr: Word,
    pub wake_cell: u64,
}

/// Stack-intrusive wait registration node (`0 B` heap) linked onto `CancelHub.waiters` while a
/// fiber or OS thread blocks in `CancelToken.wait*`.
#[derive(Debug)]
pub struct CancelWaitNode {
    pub(crate) inner: CancelWaitCore,
}

/// Inline cancellation waker hub embedded in `ScopeFrame` (`0 B` heap).
/// Lock hierarchy is strictly top-down (`parent_hub.lock -> child_hub.lock`), and waiter link/unlink
/// acquires only its own `hub.lock`. `sibling_next` / `sibling_prev` doubly link it on its parent's
/// `children`, so a retiring scope unlinks in O(1).
#[derive(Debug)]
pub(crate) struct CancelHub {
    pub lock: Atomic<u32>,
    pub owner: Atomic<u64>,
    pub linked: Atomic<u32>,
    pub fired: Atomic<u32>,
    pub cancel_at: Atomic<u64>,
    pub parent_hub_addr: Hub,
    pub sibling_next: Atomic<u64>,
    pub sibling_prev: Atomic<u64>,
    pub children: Atomic<u64>,
    pub waiters: Atomic<u64>,
    /// Separate head for cooperative continuation waiters so they never mix with stack-intrusive
    /// `CancelWaitCore` nodes on `waiters` or require pointer tagging.
    pub coop_waiters: Atomic<u64>,
}

#[derive(Debug)]
pub(crate) struct CancelHubSlot {
    pub inner: CancelHub,
}

#[derive(Debug)]
pub(crate) struct CancelHubAddrs {
    pub lock_a: Word,
    pub owner_a: Word,
    pub linked_a: Word,
    pub fired_a: Word,
    pub cancel_at_a: Word,
    pub parent_hub_addr: Hub,
    pub sibling_next_a: Word,
    pub sibling_prev_a: Word,
    pub children_a: Word,
    pub waiters_a: Word,
    pub coop_waiters_a: Word,
}

#[inline]
pub(crate) fn cancel_hub_addrs_of(h: &'static CancelHub) -> CancelHubAddrs {
    CancelHubAddrs {
        lock_a: Word::stays32(&h.lock),
        owner_a: Word::stays(&h.owner),
        linked_a: Word::stays32(&h.linked),
        fired_a: Word::stays32(&h.fired),
        cancel_at_a: Word::stays(&h.cancel_at),
        parent_hub_addr: h.parent_hub_addr,
        sibling_next_a: Word::stays(&h.sibling_next),
        sibling_prev_a: Word::stays(&h.sibling_prev),
        children_a: Word::stays(&h.children),
        waiters_a: Word::stays(&h.waiters),
        coop_waiters_a: Word::stays(&h.coop_waiters),
    }
}

pub(crate) fn cancel_hub_addrs(hub_a: Hub) -> CancelHubAddrs {
    cancel_hub_addrs_of(hub_a.view())
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CancelWaitNodeAddrs {
    pub next_a: Word,
    pub prev_a: Word,
    pub linked_hub_a: Word,
    pub firing_a: Word,
    pub unwind_prev_a: Word,
    pub unwind_depth_a: Word,
    pub futex_u32_addr: Word,
    pub wake_cell: u64,
}

pub(crate) fn cancel_wait_core_addrs_of(c: &'static CancelWaitCore) -> CancelWaitNodeAddrs {
    CancelWaitNodeAddrs {
        next_a: Word::stays(&c.next),
        prev_a: Word::stays(&c.prev),
        linked_hub_a: Word::stays(&c.linked_hub),
        firing_a: Word::stays32(&c.firing),
        unwind_prev_a: Word::stays(&c.unwind_prev),
        unwind_depth_a: Word::stays(&c.unwind_depth),
        futex_u32_addr: c.futex_u32_addr,
        wake_cell: c.wake_cell,
    }
}

pub(crate) fn cancel_wait_node_addrs(node_a: WNode) -> CancelWaitNodeAddrs {
    cancel_wait_core_addrs_of(node_a.view())
}

#[inline]
pub(crate) fn cancel_hub_new(parent_hub_addr: Hub) -> CancelHub {
    CancelHub {
        lock: Atomic::<u32>::new(0),
        owner: Atomic::<u64>::new(0),
        linked: Atomic::<u32>::new(0),
        fired: Atomic::<u32>::new(0),
        cancel_at: Atomic::<u64>::new(0),
        parent_hub_addr,
        sibling_next: Atomic::<u64>::new(0),
        sibling_prev: Atomic::<u64>::new(0),
        children: Atomic::<u64>::new(0),
        waiters: Atomic::<u64>::new(0),
        coop_waiters: Atomic::<u64>::new(0),
    }
}

#[derive(Clone, Copy, Debug)]
pub enum ScopeExit {
    Cancel,
    /// A parallel dispatch joins without cancelling at submission's end. Its
    /// subtree still inherits caller cancellation and can be woken on a trap.
    Drain,
}

#[derive(Debug)]
pub struct ScopeFrame {
    pub(crate) on_exit: ScopeExit,
    /// The mask word it was opened under in a native `defer`, else `0`. The shield begins once `hub` is
    /// on the unwind list and ends before `hub` leaves it, so a trap that skips the exit still ends it.
    pub(crate) outer_mask: u64,
    pub(crate) parent_cancel_addr: u64,
    pub max_concurrency: Option<u64>,
    /// `live` counts every child not yet reaped: at most max_concurrency of the owner's forks run at
    /// once, an owner fork past it parks until one ends, and a scope's exit waits for them all
    /// ([[det_scope_exit]]), so no child or reaper outlives the frame whose cells it writes.
    pub(crate) cancel_cell: Atomic<u64>,
    pub(crate) task_seq: Atomic<u64>,
    pub(crate) rng_cell: Atomic<u64>,
    pub(crate) live: Atomic<u64>,
    /// The fiber (thread natively) that entered the scope: the one fiber that may wait for a slot
    /// ([[det_take_slot]]) and the one that exits it, so no fork is ever waiting while the scope exits.
    pub(crate) owner: u64,
    /// The scope's node on its thread's open-scope list ([[pool_scope_link]]), linked at its
    /// first tracked (`TLS_EXPORT_DEPTH != 0`) pool fork: `SCOPE_UNLINKED` until then.
    /// Stack-inline waker hub and thread-pinning marker (`!Portable && !Shareable`, `0 B` heap).
    pub(crate) hub: CancelHubSlot,
}

pub(crate) const SCOPE_UNLINKED: u64 = 0xFFFF_FFFF_FFFF_FFFF;

impl ScopeFrame {
    pub fn token(&self) -> CancelToken {
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        make_cancel_token(
            unsafe { Word::of64(&self.cancel_cell) }.addr(),
            scope_hub_ready(self),
        )
    }
}

/// The one place a `CancelToken` is built, so its sealed addresses are written only at home.
pub(crate) fn make_cancel_token(at: u64, parent: u64) -> CancelToken {
    CancelToken {
        cancel_addr: at,
        parent_addr: parent,
    }
}

/// The outcome box's state word is the sum of the two parties' marks, each added once: the job
/// adds [[TASK_BOX_DONE]] after its payload is in place, a cancel adds [[TASK_BOX_CANCELLED]].
/// Whichever adds second frees the box (and drops the payload), so the payload is read only once
/// written, and never twice. `conc_fork` writes the word 0 and adds 1 under the same names.
///
/// The box has one handle: the linear `Task` that names it, taken by `move` at both [[Task.join]]
/// and [[Task.cancel]], so exactly one of them reaches the word and no box is freed under a reader.
/// The marks are what keeps that one free safe: whoever adds second owns the payload, and a job
/// still running frees the box itself once the cancel beside it has marked it.
///
/// Until the worker starts the payload holds its parent CancelToken. The job reads
/// that Copy value before overwriting it with the result; a cancel may only drop a
/// payload after TASK_BOX_DONE. Both types share the larger size, never two allocations.
///
/// Bit 3 ([[TASK_BOX_INTERRUPTED]]) is the payloadless terminal mark for a job that exited by
/// interruption: mutually exclusive with [[TASK_BOX_DONE]], additive with [[TASK_BOX_CANCELLED]]
/// and [[TASK_BOX_TRAPPED_MARK]], and carrying no initialized payload at
/// [[TASK_BOX_PAYLOAD]].
///
/// These constants are the box's whole layout and are read by `compiler/check/conc.blood`'s
/// `conc_fork` too (through `std.tasks.TASK_BOX_*`), which builds and marks the same box when it
/// lowers `fork { .. }`: one state word, the payload at `TASK_BOX_PAYLOAD`, and the state marks.
pub const TASK_BOX_DONE: u64 = 1;

pub const TASK_BOX_CANCELLED: u64 = 2;

pub const TASK_BOX_INTERRUPTED: u64 = 8;

/// Where the payload starts: past the state word, at the 16 bytes `rt_alloc` aligns to.
pub const TASK_BOX_PAYLOAD: u64 = 16;

pub(crate) fn task_box_check(ok: bool) {
    assert!(ok, "std.tasks.task_box_check");
}

/// Routes a native-tagged `task_id` (`PoolTasks` or `OffPoolTasks`) to its spawning scheduler
/// across the closed-bundle VM purity barrier ([[pool_block_hint]]) without pulling
/// `pool_wait`/`blocking_wait` or `CCall` edges into pure `Tasks.Deterministic` cones. Returns
/// `true` when handled natively.
#[inline]
pub(crate) fn try_native_join(task_id: u64, cell_addr: u64) -> bool {
    if (task_id & TASK_ID_SCHED_MASK) != 0 {
        os::task_tls_write(TLS_NATIVE_JOIN_CELL, cell_addr);
        os::task_tls_write(TLS_NATIVE_JOIN_LIVE, task_id);
        pool_block_hint();
        true
    } else {
        false
    }
}

/// This thread's (in the VM, this fiber's) dynamic cancellation chain. Never a provider
/// or a frame: a helper can inherit cancellation but cannot close or fork on its caller.
#[inline]
pub fn exchange_scope(next: Option<CancelToken>) -> CancelToken {
    let previous = make_cancel_token(
        os::task_tls_read(TLS_CANCEL_CELL),
        os::task_tls_read(TLS_CANCEL_HUB),
    );
    if let Some(tok) = next {
        os::task_tls_write(TLS_CANCEL_CELL, tok.cancel_addr);
        os::task_tls_write(TLS_CANCEL_HUB, tok.parent_addr);
    }
    previous
}

pub(crate) const SCOPE_CANCELLED: u64 = 1;

/// The deepest scope chain a cancel check walks: a longer one is a corrupt frame, read as cancelled.
pub(crate) const SCOPE_MAX_DEPTH: u64 = 4096;

pub(crate) fn det_next_rng(seed: u64) -> (u64, u64) {
    let x = seed ^ (seed >> 12u64);
    let y = x ^ (x << 25u64);
    let next = y ^ (y >> 27u64);
    (next, next.wrapping_mul(0x2545f4914f6cdd1d))
}

/// A deterministic scope under `parent` whose `yield_now` stream starts from `seed`: the one
/// det_* entry other deterministic layers build on (`AltSeedTasks` in the tests). Its cancel word
/// lives inline in `ScopeFrame.cancel_cell` (zero heap allocation, zero leak).
#[inline]
pub(crate) fn det_scope_enter(
    parent: CancelToken,
    max_concurrency: Option<u64>,
    seed: u64,
) -> ScopeFrame {
    // A native `defer` ignores a cancel from outside, and so must a scope opened there, or its owner
    // would wait for a task that already left. It gets no parent and starts a shield
    // ([[scope_shield_begin]]), so a cancel from inside still reaches the owner's waits and the
    // scopes nested in it.
    let masked = os::interrupt_masked();
    let outer_mask = if masked { os::interrupt_mask_word() } else { 0 };
    let parent_hub: Hub = if outer_mask != 0 {
        Hub::NONE
    } else {
        cancel_token_hub(parent)
    };
    let parent_cancel = if outer_mask != 0 {
        0u64
    } else {
        cancel_token_cell(parent)
    };
    ScopeFrame {
        outer_mask,
        parent_cancel_addr: parent_cancel,
        max_concurrency,
        cancel_cell: Atomic::<u64>::new(parent_cancel),
        task_seq: Atomic::<u64>::new(0),
        rng_cell: Atomic::<u64>::new(seed),
        live: Atomic::<u64>::new(0),
        owner: os::pool_tid(),
        hub: CancelHubSlot {
            inner: cancel_hub_new(parent_hub),
        },
        on_exit: ScopeExit::Cancel,
    }
}

pub(crate) const HUB_UNINIT: u32 = 0;

pub(crate) const HUB_PREPARED: u32 = 1;

pub(crate) const HUB_LINKED: u32 = 2;

/// Untracked `PoolTasks` hub state: `cancel_at` is published without locking `parent_hub` or
/// taking a CAS. [[cancel_hub_ensure_linked]] promotes `3 -> 1` via CAS before touching
/// `parent_hub.lock` or `waiters`, so a scope whose hub was never waited on retires lock-free via
/// `CAS(3 -> 0)` on its own stack frame without acquiring `ha.lock` or `parent_hub.lock`.
pub(crate) const HUB_DEFERRED: u32 = 3;

/// Prepares `f.hub` lazily for untracked `PoolTasks` scopes (`TLS_EXPORT_DEPTH == 0`), falling
/// back to [[scope_hub_ready]] inside recoverable `@export` frames.
#[inline]
pub(crate) fn scope_hub_deferred(f: &ScopeFrame) -> u64 {
    if os::task_tls_read(TLS_EXPORT_DEPTH) != 0 {
        os::not_translated("the scopes of an export of a C library");
    }
    // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
    let hub_a: Hub = unsafe { Hub::of(&f.hub) };
    if f.hub.inner.linked.load(rt::sync::Ordering::Acquire) != HUB_UNINIT {
        return hub_a.addr();
    }
    // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
    f.hub.inner.cancel_at.store(
        unsafe { Word::of64(&f.cancel_cell) }.addr(),
        rt::sync::Ordering::Release,
    );
    f.hub
        .inner
        .linked
        .store(HUB_DEFERRED, rt::sync::Ordering::Release);
    scope_shield_begin(f);
    hub_a.addr()
}

/// Lifts the mask `f` was opened under for its owner, until the exit.
#[inline]
pub(crate) fn scope_shield_begin(f: &ScopeFrame) {
    if f.outer_mask != 0 && os::pool_tid() == f.owner {
        os::interrupt_shield_enter(f.outer_mask);
    }
}

/// Prepares `f.hub` once `f` sits at its final stack slot (`linked`: `0` uninit/retired, `1`
/// prepared without locking `parent_hub`, `2` linked onto `parent_hub.children` or root, `3`
/// deferred untracked `PoolTasks` hub). Leaf scopes that never publish a token or fork stay `0`
/// and avoid `parent_hub.lock`; [[cancel_hub_ensure_linked]] promotes `3 -> 1` and links the
/// ancestor chain on demand before any wait, and retiring a prepared (`1`) non-root hub serializes
/// with it under `parent_hub.lock`.
pub(crate) fn scope_hub_ready(f: &ScopeFrame) -> u64 {
    // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
    let hub_a: Hub = unsafe { Hub::of(&f.hub) };
    if f.hub.inner.linked.load(rt::sync::Ordering::Acquire) != 0 {
        return hub_a.addr();
    }
    // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
    let ca = unsafe { Word::of64(&f.cancel_cell) };
    // A host trap skips both restoration and unlink defers, even when no fork
    // was issued. Only the owner may put this pinned hub on its own unwind list.
    if os::task_tls_read(TLS_EXPORT_DEPTH) != 0 && os::pool_tid() == f.owner {
        os::not_translated("the scopes of an export of a C library");
    }
    f.hub
        .inner
        .cancel_at
        .store(ca.addr(), rt::sync::Ordering::Release);
    let want = if f.hub.inner.parent_hub_addr.is_none() {
        2u32
    } else {
        1
    };
    let _ = f.hub.inner.linked.compare_exchange(
        0,
        want,
        rt::sync::Ordering::AcqRel,
        rt::sync::Ordering::Acquire,
    );
    scope_shield_begin(f);
    hub_a.addr()
}

/// Bit 62 of `CancelWaitCore.linked_hub` (matching [[CANCEL_KEY_IS_HUB]] so bit 0 stays free for
/// odd BIR VM atomic cell IDs): a fire detached this node under the hub lock while a concurrent
/// [[cancel_wait_detach]] may still have been acquiring or holding that lock, so the hub address
/// stays readable for trap recovery until the waiter unlocks (if held) and clears it.
pub(crate) const CANCEL_WAIT_DETACHED_BIT: u64 = 0x4000_0000_0000_0000;

pub(crate) const CANCEL_WAIT_HUB_MASK: u64 = 0xBFFF_FFFF_FFFF_FFFF;

#[inline]
pub(crate) fn cancel_hub_held_by(ha: &CancelHubAddrs, tid: u64) -> bool {
    tid != 0
        && ha.lock_a.r32().load(rt::sync::Ordering::Acquire) != 0
        && ha.owner_a.r64().load(rt::sync::Ordering::Acquire) == tid
}

/// Rolls back any half-linked child at the head of `pa.children` while `pa.lock` is held by this
/// thread: [[cancel_hub_ensure_linked]] holds `pa.lock` from publishing `pa.children = child_a`
/// until transitioning `child.linked` to `2`, so at most the head can have `linked != 2` (and it
/// was being linked by this thread). Inspecting the actual head also catches a half-linked sibling
/// when `pa.lock` is inherited while recovering another child.
pub(crate) fn cancel_hub_rollback_half_link(pa: &CancelHubAddrs) {
    // SAFETY: the word holds only a hub that `cancel_hub_slot_addr` named, or 0. It stays until its scope has closed, which waits for the scopes inside of it.
    let head: Hub = unsafe { Hub::at(pa.children_a.r64().load(rt::sync::Ordering::Relaxed)) };
    if head.is_none() {
        return;
    }
    let ha = cancel_hub_addrs(head);
    if ha.linked_a.r32().load(rt::sync::Ordering::Acquire) == 2 {
        return;
    }
    // SAFETY: the word holds only a hub that `cancel_hub_slot_addr` named, or 0. It stays until its scope has closed, which waits for the scopes inside of it.
    let next: Hub = unsafe { Hub::at(ha.sibling_next_a.r64().load(rt::sync::Ordering::Relaxed)) };
    if !next.is_none() {
        let next_prev_a: Word = cancel_hub_addrs(next).sibling_prev_a;
        if next_prev_a.r64().load(rt::sync::Ordering::Relaxed) == head.addr() {
            next_prev_a.r64().store(0, rt::sync::Ordering::Relaxed);
        }
    }
    pa.children_a
        .r64()
        .store(next.addr(), rt::sync::Ordering::Release);
    ha.sibling_prev_a
        .r64()
        .store(0, rt::sync::Ordering::Relaxed);
    ha.sibling_next_a
        .r64()
        .store(0, rt::sync::Ordering::Relaxed);
}

/// Ensures `hub_a` and every ancestor hub are linked onto their parent's `children` list so parent
/// cancellation wakes any waiter or child task attached below `hub_a`. Recurses before locking
/// `parent_hub` to keep the strict top-down lock order (`parent -> child`), publishes
/// `pa.children = hub_a` before `first.sibling_prev = hub_a`, and transitions `ha.linked`
/// `1 -> 2` via CAS last (serialized with non-root [[cancel_hub_unlink_parent_with]] under
/// `parent_hub.lock`, rolling back if the CAS fails) so a trap mid-insert is cleanly detected and
/// rolled back by [[cancel_hub_rollback_half_link]].
pub(crate) fn cancel_hub_ensure_linked(hub_a: Hub) {
    if hub_a.is_none() {
        return;
    }
    let ha = cancel_hub_addrs(hub_a);
    let st0 = ha.linked_a.r32().load(rt::sync::Ordering::Acquire);
    if st0 == HUB_LINKED || st0 == HUB_UNINIT {
        return;
    }
    if st0 == HUB_DEFERRED {
        let (prev, won) = ha.linked_a.r32().compare_exchange(
            HUB_DEFERRED,
            HUB_PREPARED,
            rt::sync::Ordering::AcqRel,
            rt::sync::Ordering::Acquire,
        );
        if !won && prev != HUB_PREPARED {
            return;
        }
    }
    if ha.parent_hub_addr.is_none() {
        let _ = ha.linked_a.r32().compare_exchange(
            1,
            2,
            rt::sync::Ordering::AcqRel,
            rt::sync::Ordering::Acquire,
        );
        return;
    }
    cancel_hub_ensure_linked(ha.parent_hub_addr);
    let pa = cancel_hub_addrs(ha.parent_hub_addr);
    mutex_lock_at(pa.lock_a.r32(), pa.owner_a.r64());
    let (linked_ok, parent_fired) = if ha.linked_a.r32().load(rt::sync::Ordering::Acquire) == 1 {
        // SAFETY: the word holds only a hub that `cancel_hub_slot_addr` named, or 0. It stays until its scope has closed, which waits for the scopes inside of it.
        let first: Hub = unsafe { Hub::at(pa.children_a.r64().load(rt::sync::Ordering::Relaxed)) };
        let first_prev_a: Word = if !first.is_none() {
            cancel_hub_addrs(first).sibling_prev_a
        } else {
            Word::NONE
        };
        ha.sibling_next_a
            .r64()
            .store(first.addr(), rt::sync::Ordering::Relaxed);
        ha.sibling_prev_a
            .r64()
            .store(0, rt::sync::Ordering::Relaxed);
        pa.children_a
            .r64()
            .store(hub_a.addr(), rt::sync::Ordering::Release);
        if !first_prev_a.is_none() {
            first_prev_a
                .r64()
                .store(hub_a.addr(), rt::sync::Ordering::Relaxed);
        }
        let (_, won) = ha.linked_a.r32().compare_exchange(
            1,
            2,
            rt::sync::Ordering::AcqRel,
            rt::sync::Ordering::Acquire,
        );
        if won {
            (
                true,
                pa.fired_a.r32().load(rt::sync::Ordering::Acquire) != 0,
            )
        } else {
            cancel_hub_rollback_half_link(&pa);
            (false, false)
        }
    } else {
        (false, false)
    };
    mutex_unlock_at(pa.lock_a.r32(), pa.owner_a.r64());
    if linked_ok {
        // A non-root parent that has just been linked above is fired under its own lock before it
        // walks its children, so its `fired` bit already reports every hub-routed cancellation
        // above this link. Only a root parent can point at a cancel cell outside the hub tree.
        let cancelled: bool = if parent_fired {
            true
        } else if pa.parent_hub_addr.is_none() {
            let pca = pa.cancel_at_a.r64().load(rt::sync::Ordering::Acquire);
            pca != 0 && det_is_cancelled_at(pca)
        } else {
            false
        };
        if cancelled {
            det_cancel_hub_fire_at(hub_a);
        }
    }
}

pub(crate) fn scope_task_cancel_key(f: &ScopeFrame) -> u64 {
    // SAFETY: the word holds only a hub that `cancel_hub_slot_addr` named, or 0. It stays until its scope has closed, which waits for the scopes inside of it.
    let hub_a: Hub = unsafe { Hub::at(scope_hub_ready(f)) };
    cancel_hub_ensure_linked(hub_a);
    hub_a.addr() | CANCEL_KEY_IS_HUB
}

/// Native pool fork cancel key: readies the scope's hub (`cancel_at` set, `linked = 1`) without
/// eagerly splicing it onto its parent's children list. Waiters link their hub chain on demand
/// when they register (`cancel_hub_ensure_linked`), and `det_is_cancelled` walks the inline
/// `cancel_cell` chain, keeping the parent-hub mutex off every fork.
#[inline]
pub(crate) fn pool_task_cancel_key(f: &ScopeFrame) -> u64 {
    scope_hub_deferred(f) | CANCEL_KEY_IS_HUB
}

/// Detaches the waiters of `hub_a` and of each child hub linked below it onto the chain `acc`
/// (through `next`) and answers the chain's new head. Under each hub's own lock it marks the hub
/// `fired` (refusing later waiters, [[cancel_wait_link]]) and marks each detached node `firing` with
/// `linked_hub` tagged with [[CANCEL_WAIT_DETACHED_BIT]] and `prev` cleared, so the node's own
/// [[cancel_wait_detach]] neither touches the
/// list nor lets its frame die before the wake. A child is visited while its parent's lock is held
/// (the top-down order), so no child can unlink from `children` or pop its frame mid-walk. With
/// `keep_poll` (a VM-fiber fire, where no system poll waits exist) a poll node stays linked for the
/// next native fire, which is why a fired hub is walked again rather than skipped. `recovering_tid`
/// inherits a hub lock a trap left held by this thread ([[recover_hub_slot]]); every lock is
/// released on the way out. Every hub lock here is taken with the non-allocating, non-spawning
/// `mutex_lock_no_hint_at`.
pub(crate) fn cancel_hub_detach_tree(
    hub_a: Hub,
    recovering_tid: u64,
    acc: WNode,
    keep_poll: bool,
) -> WNode {
    if hub_a.is_none() {
        return acc;
    }
    let ha = cancel_hub_addrs(hub_a);
    let inherited = cancel_hub_held_by(&ha, recovering_tid);
    // Always the no-hint runtime lock: a contended `mutex_lock_at` enters the scheduler (it may
    // wake or spawn a carrier, which can trap) while this walk's detached nodes live only in `acc`,
    // unreachable from any hub, so a trap there would strand their waiters forever.
    if !inherited {
        mutex_lock_no_hint_at(ha.lock_a.r32(), ha.owner_a.r64());
    }
    let end_1__ = {
        if inherited {
            cancel_hub_rollback_half_link(&ha);
        }
        ha.fired_a.r32().store(1, rt::sync::Ordering::Release);
        // SAFETY: the list holds only nodes that `cancel_wait_link` put there, and each stays until it is off the list and `firing` is 0.
        let head: WNode =
            unsafe { WNode::at(ha.waiters_a.r64().load(rt::sync::Ordering::Relaxed)) };
        ha.waiters_a.r64().store(0, rt::sync::Ordering::Relaxed);
        // Detach, pin, and fire the cooperative WaitLine inside one step-uncounted boundary so
        // a recoverable step trap cannot split detach from fire (ha.fired_a is already 1 and every
        // detached arm carries WAIT_ARM_DETACHED_BIT, so unregister skips the hub lock).
        if ha.coop_waiters_a.r64().load(rt::sync::Ordering::Relaxed) != 0 {
            // SAFETY: the word is the line of this hub, whose lock this thread holds.
            wait_line_drain_and_fire_uc(unsafe { Line::at(ha.coop_waiters_a.addr()) }, true);
        }
        let chain: WNode = {
            let (mut cur, mut kept, mut out): (WNode, WNode, WNode) = (head, WNode::NONE, acc);
            loop {
                if cur.is_none() {
                    break out;
                }
                let wn = cancel_wait_node_addrs(cur);
                // SAFETY: the list holds only nodes that `cancel_wait_link` put there, and each stays until it is off the list and `firing` is 0.
                let next: WNode =
                    unsafe { WNode::at(wn.next_a.r64().load(rt::sync::Ordering::Relaxed)) };
                if keep_poll && wn.wake_cell != 0 {
                    wn.prev_a
                        .r64()
                        .store(kept.addr(), rt::sync::Ordering::Relaxed);
                    wn.next_a.r64().store(0, rt::sync::Ordering::Relaxed);
                    if kept.is_none() {
                        ha.waiters_a
                            .r64()
                            .store(cur.addr(), rt::sync::Ordering::Relaxed);
                    } else {
                        cancel_wait_node_addrs(kept)
                            .next_a
                            .r64()
                            .store(cur.addr(), rt::sync::Ordering::Relaxed);
                    }
                    {
                        (cur, kept) = (next, cur);
                        continue;
                    };
                }
                wn.firing_a.r32().store(1, rt::sync::Ordering::Relaxed);
                wn.prev_a.r64().store(0, rt::sync::Ordering::Relaxed);
                wn.next_a
                    .r64()
                    .store(out.addr(), rt::sync::Ordering::Relaxed);
                wn.linked_hub_a.r64().store(
                    hub_a.addr() | CANCEL_WAIT_DETACHED_BIT,
                    rt::sync::Ordering::Release,
                );
                {
                    (cur, out) = (next, cur);
                    continue;
                };
            }
        };
        {
            // SAFETY: the word holds only a hub that `cancel_hub_slot_addr` named, or 0. It stays until its scope has closed, which waits for the scopes inside of it.
            let (mut cur_c, mut out): (Hub, WNode) = (
                unsafe { Hub::at(ha.children_a.r64().load(rt::sync::Ordering::Acquire)) },
                chain,
            );
            loop {
                if cur_c.is_none() {
                    break out;
                }
                // SAFETY: the word holds only a hub that `cancel_hub_slot_addr` named, or 0. It stays until its scope has closed, which waits for the scopes inside of it.
                let next_c: Hub = unsafe {
                    Hub::at(
                        cancel_hub_addrs(cur_c)
                            .sibling_next_a
                            .r64()
                            .load(rt::sync::Ordering::Acquire),
                    )
                };
                {
                    (cur_c, out) = (
                        next_c,
                        cancel_hub_detach_tree(cur_c, recovering_tid, out, keep_poll),
                    );
                    continue;
                };
            }
        }
    };
    mutex_unlock_at(ha.lock_a.r32(), ha.owner_a.r64());
    end_1__
}

/// Wakes each futex waiter of a [[cancel_hub_detach_tree]] chain with every hub lock released.
/// Each node's `next` and wake word are read before its `firing` pin drops, and that `0` store is
/// the last touch: from then on its waiter may return and pop the frame holding it. Poll nodes are
/// never on this chain ([[cancel_hub_detach_tree]]'s `keep_poll`), keeping system calls out of the
/// deterministic call cone.
pub(crate) fn cancel_wait_wake_futex_chain(head: u64) {
    {
        // SAFETY: the list holds only nodes that `cancel_wait_link` put there, and each stays until it is off the list and `firing` is 0.
        let mut node_a: WNode = unsafe { WNode::at(head) };
        loop {
            if node_a.is_none() {
                break;
            }
            let wn = cancel_wait_node_addrs(node_a);
            let next = wn.next_a.r64().load(rt::sync::Ordering::Relaxed);
            if !wn.futex_u32_addr.is_none() {
                let _ = wn
                    .futex_u32_addr
                    .r32()
                    .fetch_add(1, rt::sync::Ordering::SeqCst);
                os::wake_all(wn.futex_u32_addr.r32());
            }
            wn.firing_a.r32().store(0, rt::sync::Ordering::Release);
            {
                // SAFETY: the list holds only nodes that `cancel_wait_link` put there, and each stays until it is off the list and `firing` is 0.
                node_a = unsafe { WNode::at(next) };
                continue;
            };
        }
    }
}

/// [[cancel_wait_wake_futex_chain]] that also signals each node's poll wake cell
/// ([[poll_cancel_wake]]) before dropping its pin.
pub(crate) fn cancel_wait_wake_native_chain(head: WNode) {
    {
        let mut node_a: WNode = head;
        loop {
            if node_a.is_none() {
                break;
            }
            let wn = cancel_wait_node_addrs(node_a);
            // SAFETY: the list holds only nodes that `cancel_wait_link` put there, and each stays until it is off the list and `firing` is 0.
            let next: WNode =
                unsafe { WNode::at(wn.next_a.r64().load(rt::sync::Ordering::Relaxed)) };
            if !wn.futex_u32_addr.is_none() {
                let _ = wn
                    .futex_u32_addr
                    .r32()
                    .fetch_add(1, rt::sync::Ordering::SeqCst);
                os::wake_all(wn.futex_u32_addr.r32());
            }
            if wn.wake_cell != 0 {
                os::poll_cancel_wake(wn.wake_cell);
            }
            wn.firing_a.r32().store(0, rt::sync::Ordering::Release);
            {
                node_a = next;
                continue;
            };
        }
    }
}

/// Fires waiters on `hub_a` and its active child scopes for `Tasks.Deterministic` / BIR-VM fibers.
/// Under the BIR VM (`std.perf.steps() != 0`, avoiding `fibers_active()`'s probe spawn so
/// `Fibers.rng` is untouched), `keep_poll` stays `true` (no system poll waiters exist) and only
/// futex waiters run. Natively (`std.perf.steps() == 0`), poll nodes are also detached and their
/// wake cells are signalled through the closed-bundle VM purity barrier ([[pool_block_hint]]
/// with [[TLS_POLL_CANCEL_WAKE]]), keeping `CCall`s out of the deterministic call cone so
/// `blood test` still runs `Tasks.Deterministic` suites on VM fibers while waking armed
/// [[std.sys.Poll.Live]] waits promptly (with zero extra calls when no poll node is present).
pub(crate) fn det_cancel_hub_fire_at(hub_a: Hub) {
    {
        let mut node_a: WNode = cancel_hub_detach_tree(hub_a, 0, WNode::NONE, false);
        loop {
            if node_a.is_none() {
                break;
            }
            let wn = cancel_wait_node_addrs(node_a);
            // SAFETY: the list holds only nodes that `cancel_wait_link` put there, and each stays until it is off the list and `firing` is 0.
            let next: WNode =
                unsafe { WNode::at(wn.next_a.r64().load(rt::sync::Ordering::Relaxed)) };
            if !wn.futex_u32_addr.is_none() {
                let _ = wn
                    .futex_u32_addr
                    .r32()
                    .fetch_add(1, rt::sync::Ordering::SeqCst);
                os::wake_all(wn.futex_u32_addr.r32());
            }
            if wn.wake_cell != 0 {
                os::task_tls_write(TLS_POLL_CANCEL_WAKE, wn.wake_cell);
                pool_block_hint();
            }
            wn.firing_a.r32().store(0, rt::sync::Ordering::Release);
            {
                node_a = next;
                continue;
            };
        }
    }
}

/// Fires all futex and poll waiters on `hub_a` and its active child scopes.
pub(crate) fn native_cancel_hub_fire_at(hub_a: Hub) {
    fire_native_tree(hub_a, 0);
}

/// A trap may have interrupted this thread inside the same top-down walk. Inherit
/// its locks rather than recursively acquiring them, then release on the way out.
/// Waiters are detached under the locks and woken after all of them are released.
pub fn fire_native_tree(hub_a: Hub, recovering_tid: u64) {
    cancel_wait_wake_native_chain(cancel_hub_detach_tree(
        hub_a,
        recovering_tid,
        WNode::NONE,
        false,
    ));
}

/// Retires `hs`'s raw stack-allocated hub lock from lockdep after it is unlocked and unlinked
/// (including the root-hub and deferred-hub early returns of [[cancel_hub_unlink_parent_with]])
/// so reusing the stack slot with reversed parent/child roles never triggers a false cycle.
#[inline]
pub(crate) fn cancel_hub_retire_lockdep(hs: &CancelHubSlot) {
    if os::lockdep_maybe_retire() {
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        os::lockdep_retire_if_ready(unsafe { Word::of32(&hs.inner.lock) }.addr());
    }
}

#[inline]
pub fn retire_cancel_hub(hs: &CancelHubSlot) {
    cancel_hub_unlink_parent_with(hs, false, 0);
    cancel_hub_retire_lockdep(hs);
    if os::task_tls_read(TLS_EXPORT_DEPTH) != 0 {
        os::not_translated("the scopes of an export of a C library");
    }
}

pub(crate) fn cancel_hub_unlink_parent_with(
    hs: &CancelHubSlot,
    no_hint: bool,
    recovering_tid: u64,
) {
    let st = hs.inner.linked.load(rt::sync::Ordering::Acquire);
    if st == HUB_UNINIT {
        return;
    }
    if st == HUB_DEFERRED {
        let (prev, won) = hs.inner.linked.compare_exchange(
            HUB_DEFERRED,
            HUB_UNINIT,
            rt::sync::Ordering::AcqRel,
            rt::sync::Ordering::Acquire,
        );
        if won || prev == HUB_UNINIT {
            return;
        }
    }
    // A root hub sits on no parent's `children` list, so retiring it only clears `linked` (the
    // mark a `par_*` reads in [[par_scope_quiet]]): [[cancel_hub_ensure_linked]] only CASes
    // `1 -> 2` on roots, so a concurrent call cannot resurrect `0 -> 2`. Non-root hubs (including
    // prepared-only `1`) always serialize under `parent.lock` and re-read `linked` there so a
    // concurrent [[cancel_hub_ensure_linked]] cannot race `1 -> 2` past a lock-free `1 -> 0`
    // store (leaving a retired child in `parent.children`) or finish rolling back after return.
    if hs.inner.parent_hub_addr.is_none() {
        hs.inner.linked.store(0, rt::sync::Ordering::Release);
        return;
    }
    // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
    let self_a: Hub = unsafe { Hub::of(hs) };
    let pa = cancel_hub_addrs(hs.inner.parent_hub_addr);
    let inherited = cancel_hub_held_by(&pa, recovering_tid);
    if !inherited {
        if no_hint {
            mutex_lock_no_hint_at(pa.lock_a.r32(), pa.owner_a.r64());
        } else {
            mutex_lock_at(pa.lock_a.r32(), pa.owner_a.r64());
        }
    }
    'defer_7: {
        if inherited {
            cancel_hub_rollback_half_link(&pa);
        }
        let st2 = hs.inner.linked.load(rt::sync::Ordering::Acquire);
        if st2 == 0 {
            break 'defer_7;
        }
        if st2 == 1 {
            hs.inner.linked.store(0, rt::sync::Ordering::Release);
            break 'defer_7;
        }
        // O(1): precompute neighbour addresses and update `next.sibling_prev` before
        // `prev.sibling_next` / `pa.children`, then clear `sibling_prev` before `sibling_next`, so a
        // mid-unlink trap leaves membership intact for idempotent recovery.
        // SAFETY: the word holds only a hub that `cancel_hub_slot_addr` named, or 0. It stays until its scope has closed, which waits for the scopes inside of it.
        let next: Hub = unsafe { Hub::at(hs.inner.sibling_next.load(rt::sync::Ordering::Relaxed)) };
        // SAFETY: the word holds only a hub that `cancel_hub_slot_addr` named, or 0. It stays until its scope has closed, which waits for the scopes inside of it.
        let prev: Hub = unsafe { Hub::at(hs.inner.sibling_prev.load(rt::sync::Ordering::Relaxed)) };
        // SAFETY: the word holds only a hub that `cancel_hub_slot_addr` named, or 0. It stays until its scope has closed, which waits for the scopes inside of it.
        let head: Hub = unsafe { Hub::at(pa.children_a.r64().load(rt::sync::Ordering::Relaxed)) };
        if !prev.is_none() {
            let prev_next_a: Word = cancel_hub_addrs(prev).sibling_next_a;
            let next_prev_a: Word = if !next.is_none() {
                cancel_hub_addrs(next).sibling_prev_a
            } else {
                Word::NONE
            };
            if !next_prev_a.is_none() {
                next_prev_a
                    .r64()
                    .store(prev.addr(), rt::sync::Ordering::Release);
            }
            prev_next_a
                .r64()
                .store(next.addr(), rt::sync::Ordering::Release);
        } else if head.addr() == self_a.addr() {
            let next_prev_a: Word = if !next.is_none() {
                cancel_hub_addrs(next).sibling_prev_a
            } else {
                Word::NONE
            };
            if !next_prev_a.is_none() {
                next_prev_a.r64().store(0, rt::sync::Ordering::Release);
            }
            pa.children_a
                .r64()
                .store(next.addr(), rt::sync::Ordering::Release);
        }
        hs.inner.sibling_prev.store(0, rt::sync::Ordering::Relaxed);
        hs.inner.sibling_next.store(0, rt::sync::Ordering::Relaxed);
        hs.inner.linked.store(0, rt::sync::Ordering::Release);
    };
    mutex_unlock_at(pa.lock_a.r32(), pa.owner_a.r64());
}

pub(crate) fn cancel_wait_node_make(futex_u32_addr: Word, wake_cell: u64) -> CancelWaitNode {
    CancelWaitNode {
        inner: CancelWaitCore {
            next: Atomic::<u64>::new(0),
            prev: Atomic::<u64>::new(0),
            linked_hub: Atomic::<u64>::new(0),
            firing: Atomic::<u32>::new(0),
            unwind_prev: Atomic::<u64>::new(0),
            unwind_depth: Atomic::<u64>::new(0),
            futex_u32_addr,
            wake_cell,
        },
    }
}

/// Std-realm cancellation wait primitives shared with `Channel` (`0 B` heap).
pub fn cancel_wait_futex_node(futex_u32_addr: Word) -> CancelWaitNode {
    cancel_wait_node_make(futex_u32_addr, 0)
}

/// [[cancel_wait_link]]'s answers: no hub could ever wake the node (nothing linked, not cancelled),
/// linked on its hub, or already cancelled (nothing linked).
pub(crate) const CANCEL_LINK_NONE: u8 = 0;

pub(crate) const CANCEL_LINK_LINKED: u8 = 1;

pub(crate) const CANCEL_LINK_CANCELLED: u8 = 2;

/// The hub a waiter on `tok` links onto: the task's own hub for a task cancel key, else the hub
/// of the scope the token names.
pub(crate) fn cancel_token_hub(tok: CancelToken) -> Hub {
    if (tok.cancel_addr & CANCEL_KEY_IS_HUB) != 0 {
        // SAFETY: the word holds only a hub that `cancel_hub_slot_addr` named, or 0. It stays until its scope has closed, which waits for the scopes inside of it.
        unsafe { Hub::at(tok.cancel_addr & CANCEL_KEY_ADDR_MASK) }
    } else {
        // SAFETY: the word holds only a hub that `cancel_hub_slot_addr` named, or 0. It stays until its scope has closed, which waits for the scopes inside of it.
        unsafe { Hub::at(tok.parent_addr) }
    }
}

/// The `cancel_cell` address for `tok`: resolves a hub-tagged task cancel key through the hub's
/// `cancel_at` slot (`0` when the hub address is `0` or unset), else returns `tok.cancel_addr`.
#[inline]
pub(crate) fn cancel_token_cell(tok: CancelToken) -> u64 {
    if (tok.cancel_addr & CANCEL_KEY_IS_HUB) != 0 {
        // SAFETY: the word holds only a hub that `cancel_hub_slot_addr` named, or 0. It stays until its scope has closed, which waits for the scopes inside of it.
        let hub_a: Hub = unsafe { Hub::at(tok.cancel_addr & CANCEL_KEY_ADDR_MASK) };
        if hub_a.is_none() {
            0
        } else {
            let ha = cancel_hub_addrs(hub_a);
            ha.cancel_at_a.r64().load(rt::sync::Ordering::Acquire)
        }
    } else {
        tok.cancel_addr
    }
}

/// Links `node` at the head of `tok`'s hub (O(1), under that hub's lock) unless the token is
/// cancelled or the hub already fired. `linked_hub` is stored and the node is pushed onto this
/// thread's trap-unwind chain before [[cancel_hub_ensure_linked]] or acquiring `ha.lock`, and
/// `linked_hub` is cleared only after `ha.lock` is released (on the already-cancelled path), so a
/// trap at any point between leaves neither a stranded hub/ancestor lock nor a dangling waiter.
/// `ha.waiters` is written before `head.prev` so a trap between the two still reports the node as
/// the list head for idempotent removal.
pub(crate) fn cancel_wait_link(tok: CancelToken, node: &CancelWaitNode) -> u8 {
    if det_is_cancelled(tok) {
        return CANCEL_LINK_CANCELLED;
    }
    let hub_a: Hub = cancel_token_hub(tok);
    if hub_a.is_none() {
        return if det_is_cancelled(tok) {
            CANCEL_LINK_CANCELLED
        } else {
            CANCEL_LINK_NONE
        };
    }
    // SAFETY: `cancel_wait_unregister` takes the node off the list before its frame goes away.
    let node_a: WNode = unsafe { WNode::of(node) };
    node.inner.next.store(0, rt::sync::Ordering::Relaxed);
    node.inner.prev.store(0, rt::sync::Ordering::Relaxed);
    node.inner.firing.store(0, rt::sync::Ordering::Relaxed);
    node.inner
        .linked_hub
        .store(hub_a.addr(), rt::sync::Ordering::Release);
    cancel_hub_ensure_linked(hub_a);
    let ha = cancel_hub_addrs(hub_a);
    mutex_lock_at(ha.lock_a.r32(), ha.owner_a.r64());
    let already = ha.fired_a.r32().load(rt::sync::Ordering::Acquire) != 0 || det_is_cancelled(tok);
    if already {
        mutex_unlock_at(ha.lock_a.r32(), ha.owner_a.r64());
        node.inner.linked_hub.store(0, rt::sync::Ordering::Release);
        return CANCEL_LINK_CANCELLED;
    }
    // SAFETY: the list holds only nodes that `cancel_wait_link` put there, and each stays until it is off the list and `firing` is 0.
    let head: WNode = unsafe { WNode::at(ha.waiters_a.r64().load(rt::sync::Ordering::Relaxed)) };
    let head_prev_a: Word = if !head.is_none() {
        cancel_wait_node_addrs(head).prev_a
    } else {
        Word::NONE
    };
    node.inner
        .next
        .store(head.addr(), rt::sync::Ordering::Relaxed);
    node.inner.prev.store(0, rt::sync::Ordering::Relaxed);
    ha.waiters_a
        .r64()
        .store(node_a.addr(), rt::sync::Ordering::Release);
    if !head_prev_a.is_none() {
        head_prev_a
            .r64()
            .store(node_a.addr(), rt::sync::Ordering::Relaxed);
    }
    mutex_unlock_at(ha.lock_a.r32(), ha.owner_a.r64());
    CANCEL_LINK_LINKED
}

pub fn cancel_wait_register(tok: CancelToken, node: &CancelWaitNode) -> bool {
    cancel_wait_link(tok, node) != CANCEL_LINK_CANCELLED
}

/// Idempotent: unlinks `node` in O(1) if it is still on its hub, waits out a fire still waking it,
/// then takes it off this thread's trap-unwind chain (last, so a trap mid-unlink still finds it).
/// Once this returns no thread touches the node.
pub fn cancel_wait_unregister(node: &CancelWaitNode) {
    // SAFETY: `cancel_wait_unregister` takes the node off the list before its frame goes away.
    let node_a: WNode = unsafe { WNode::of(node) };
    cancel_wait_detach(node_a, 0);
}

/// Unlinks `node_a` from `ha.waiters` while `ha.lock` is held. Actual list membership is checked
/// via `prev != 0 || ha.waiters == node_a` (since `linked_hub` stays set across lock acquisition
/// and release even when the node is not on the list). Precomputes neighbour addresses, writes
/// `next.prev` before `prev.next` / `ha.waiters`, and clears `prev` before `next` so a trap at any
/// step is safe to replay idempotently.
pub(crate) fn cancel_wait_unlink_locked(
    ha: &CancelHubAddrs,
    wn: CancelWaitNodeAddrs,
    node_a: WNode,
) {
    // SAFETY: the list holds only nodes that `cancel_wait_link` put there, and each stays until it is off the list and `firing` is 0.
    let prev: WNode = unsafe { WNode::at(wn.prev_a.r64().load(rt::sync::Ordering::Relaxed)) };
    // SAFETY: the list holds only nodes that `cancel_wait_link` put there, and each stays until it is off the list and `firing` is 0.
    let next: WNode = unsafe { WNode::at(wn.next_a.r64().load(rt::sync::Ordering::Relaxed)) };
    // SAFETY: the list holds only nodes that `cancel_wait_link` put there, and each stays until it is off the list and `firing` is 0.
    let head: WNode = unsafe { WNode::at(ha.waiters_a.r64().load(rt::sync::Ordering::Relaxed)) };
    if !prev.is_none() {
        let prev_next_a: Word = cancel_wait_node_addrs(prev).next_a;
        let next_prev_a: Word = if !next.is_none() {
            cancel_wait_node_addrs(next).prev_a
        } else {
            Word::NONE
        };
        if !next_prev_a.is_none() {
            next_prev_a
                .r64()
                .store(prev.addr(), rt::sync::Ordering::Relaxed);
        }
        prev_next_a
            .r64()
            .store(next.addr(), rt::sync::Ordering::Release);
    } else if head.addr() == node_a.addr() {
        let next_prev_a: Word = if !next.is_none() {
            cancel_wait_node_addrs(next).prev_a
        } else {
            Word::NONE
        };
        if !next_prev_a.is_none() {
            next_prev_a.r64().store(0, rt::sync::Ordering::Relaxed);
        }
        ha.waiters_a
            .r64()
            .store(next.addr(), rt::sync::Ordering::Release);
    }
    wn.prev_a.r64().store(0, rt::sync::Ordering::Relaxed);
    wn.next_a.r64().store(0, rt::sync::Ordering::Relaxed);
}

/// Unlinks the node at `node_a` from its hub under that hub's lock (unless a fire already tagged
/// `linked_hub` with [[CANCEL_WAIT_DETACHED_BIT]]), clears `linked_hub` only after releasing the
/// lock, then waits until no fire still holds its `firing` pin. When `recovering_tid != 0`
/// ([[cancel_wait_unwind]]), also releases any ancestor lock held by `recovering_tid` and
/// inherits (or unlocks, when already detached) `ha.lock` if owned by `recovering_tid`, never
/// unlocking a mutex held by another thread.
pub(crate) fn cancel_wait_detach(node_a: WNode, recovering_tid: u64) {
    let wn = cancel_wait_node_addrs(node_a);
    let raw = wn.linked_hub_a.r64().load(rt::sync::Ordering::Acquire);
    if raw != 0 {
        // SAFETY: the word holds only a hub that `cancel_hub_slot_addr` named, or 0. It stays until its scope has closed, which waits for the scopes inside of it.
        let hub_a: Hub = unsafe { Hub::at(raw & CANCEL_WAIT_HUB_MASK) };
        let detached = (raw & CANCEL_WAIT_DETACHED_BIT) != 0;
        if recovering_tid != 0 {
            os::not_translated("the scopes of an export of a C library");
        }
        if detached {
            wn.linked_hub_a.r64().store(0, rt::sync::Ordering::Release);
        } else if !hub_a.is_none() {
            let ha = cancel_hub_addrs(hub_a);
            let inherited = cancel_hub_held_by(&ha, recovering_tid);
            if !inherited {
                if recovering_tid != 0 {
                    mutex_lock_no_hint_at(ha.lock_a.r32(), ha.owner_a.r64());
                } else {
                    mutex_lock_at(ha.lock_a.r32(), ha.owner_a.r64());
                }
            } else {
                cancel_hub_rollback_half_link(&ha);
            }
            if wn.linked_hub_a.r64().load(rt::sync::Ordering::Relaxed) == hub_a.addr() {
                cancel_wait_unlink_locked(&ha, wn, node_a);
            }
            mutex_unlock_at(ha.lock_a.r32(), ha.owner_a.r64());
            wn.linked_hub_a.r64().store(0, rt::sync::Ordering::Release);
        }
    }
    cancel_wait_drain(wn.firing_a);
}

/// Spins on a detached node's `firing` pin before napping in short timed parks: a fire past its
/// detach only owes a few wakes, and it never writes the pin's word after its final `0`, so no
/// wake is needed (or sent) to end the nap.
pub(crate) const CANCEL_DRAIN_SPINS: u32 = if cfg!(loom) { 0 } else { 64 };

pub(crate) const CANCEL_DRAIN_NS: u64 = 20_000;

pub(crate) fn cancel_wait_drain(firing_a: Word) {
    {
        let mut spin: u32 = 0;
        loop {
            if firing_a.r32().load(rt::sync::Ordering::Acquire) == 0 {
                break;
            }
            if spin < CANCEL_DRAIN_SPINS {
                {
                    spin = spin + 1;
                    continue;
                };
            }
            if cfg!(loom) {
                os::spin_loop_hint();
            } else {
                park_u32_timeout(firing_a.r32(), 1u32, CANCEL_DRAIN_NS, 0);
            }
            continue;
        }
    }
}

/// Whether the calling thread runs inside a task scope ([[exchange_scope]]'s token), and
/// whether that scope or an enclosing one is cancelled. Always `NONE` under the BIR VM
/// (`std.perf.steps() != 0`, avoiding `fibers_active()`'s probe spawn so `Fibers.rng` stays
/// untouched and pure callers do not acquire `fiber_spawn`/`fiber_join` edges in `fiber_case`,
/// which would mark them `vm_only` and block native scrub runs).
pub fn cancel_scope_state() -> u8 {
    if os::interrupt_masked() {
        return CANCEL_SCOPE_NONE;
    }
    let tok = exchange_scope(None);
    if tok.cancel_addr == 0 && tok.parent_addr == 0 {
        return CANCEL_SCOPE_NONE;
    }
    if det_is_cancelled(tok) {
        CANCEL_SCOPE_CANCELLED
    } else {
        CANCEL_SCOPE_LIVE
    }
}

/// True when `tok` belongs to the calling thread's active native scope or an ancestor scope
/// (so [[std.sys.Poll.Live]] `wait` wakes promptly when `tok` is cancelled, including through
/// native [[Tasks.Deterministic]], via its armed wake node or bounded 20 ms slices inside `@export`
/// or when no wake channel can be opened). Always `false` outside a scope, under the BIR VM
/// (`std.perf.steps() != 0`, avoiding `fibers_active()`'s probe spawn so `Fibers.rng` stays
/// untouched and pure callers stay out of `vm_only`), or for an empty token.
pub fn scope_watches(tok: CancelToken) -> bool {
    if os::interrupt_masked() {
        return false;
    }
    let target = cancel_token_cell(tok);
    if target == 0 || target == SCOPE_CANCELLED {
        return false;
    }
    let cur = exchange_scope(None);
    {
        let (mut addr, mut depth): (u64, u64) = (cancel_token_cell(cur), 0);
        loop {
            if addr == 0 || addr == SCOPE_CANCELLED || depth >= SCOPE_MAX_DEPTH {
                break false;
            }
            if addr == target {
                break true;
            }
            {
                // SAFETY: a token is used only while its scope is open. The scopes around it stay open for longer, and each holds the word that the chain names next.
                (addr, depth) = (
                    unsafe { Word::at(addr) }
                        .r64()
                        .load(rt::sync::Ordering::Acquire),
                    depth + 1,
                );
                continue;
            };
        }
    }
}

/// Whether a [[std.sys.Poll.Live]] wait may arm a wait node: not inside an `@export` frame, whose
/// trap unwind would have to unlink it, so such a wait re-checks its scope in short slices instead.
pub fn cancel_poll_trackable() -> bool {
    os::task_tls_read(TLS_EXPORT_DEPTH) == 0
}

/// A wait node a native fire answers by signalling the [[std.sys.Poll.Live]] wake cell at `wake_cell`.
pub fn cancel_poll_node(wake_cell: u64) -> CancelWaitNode {
    cancel_wait_node_make(Word::NONE, wake_cell)
}

/// Links `node` on the calling thread's innermost scope hub; `false` once that scope (or an
/// enclosing one) is cancelled, with nothing linked. Pair with [[cancel_wait_unregister]].
pub fn cancel_poll_arm(node: &CancelWaitNode) -> bool {
    cancel_wait_link(exchange_scope(None), node) != CANCEL_LINK_CANCELLED
}

/// How long [[park_cancel]] parks at a time inside an `@export` frame (20 ms, like [[std.sys.Poll.Live]]).
pub(crate) const PARK_CANCEL_SLICE_NS: u64 = 20_000_000;

/// Outcome of [[park_cancel_inner]], keeping the exact `Option<u64>` timeout passed to
/// [[park_point]] so an untimed park (`.None`) is distinct from `.Some(0)`.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ParkCancelOutcome {
    /// The calling scope was already cancelled; `park_point` was not called.
    Cancelled,
    /// `park_point` ran with the carried timeout (`.None` when untimed and unclamped).
    Parked(Option<u64>),
}

/// Shared body of [[park_cancel]] and [[park_cancel_timed]], forwarding
/// `min_last_now` to [[park_point]] so a backward clock step or catch-up jump cannot end an
/// inner timed wait before the caller's watermark.
pub(crate) fn park_cancel_inner(
    addr: Word,
    expect: u32,
    timeout_ns: Option<u64>,
    min_last_now: u64,
) -> ParkCancelOutcome {
    let state = os::cancel_scope_state();
    if state == CANCEL_SCOPE_CANCELLED {
        return ParkCancelOutcome::Cancelled;
    }
    if state == CANCEL_SCOPE_NONE {
        park_point(addr.r32(), expect, timeout_ns, min_last_now);
        return ParkCancelOutcome::Parked(timeout_ns);
    }
    if !os::cancel_poll_trackable() {
        let left = timeout_ns.unwrap_or(PARK_CANCEL_SLICE_NS);
        let slice = if left < PARK_CANCEL_SLICE_NS {
            left
        } else {
            PARK_CANCEL_SLICE_NS
        };
        park_point(addr.r32(), expect, Some(slice), min_last_now);
        return ParkCancelOutcome::Parked(Some(slice));
    }
    let node = cancel_wait_futex_node(addr);
    if !cancel_poll_arm(&node) {
        return ParkCancelOutcome::Cancelled;
    }
    let end_10__ = {
        park_point(addr.r32(), expect, timeout_ns, min_last_now);
        ParkCancelOutcome::Parked(timeout_ns)
    };
    cancel_wait_unregister(&node);
    end_10__
}

/// [[park_point]] for a wait that a cancel may end. Returns `false`, without parking, once the
/// calling thread's scope (or an enclosing one) is cancelled. A cancel that comes during the park adds
/// one to the word at `addr` and wakes everyone parked there, so callers look again after each return.
pub fn park_cancel(addr: Word, expect: u32, timeout_ns: Option<u64>) -> bool {
    matches!(
        park_cancel_inner(addr, expect, timeout_ns, 0),
        ParkCancelOutcome::Parked(_)
    )
}

/// Timed [[park_cancel]] for `std.sync` `WaitBudget` callers, forwarding `min_last_now` to
/// [[park_point]]. Returns `.None` without parking when the calling scope is already
/// cancelled, or `.Some(actual_ns)` carrying the exact bound passed to [[park_point]]
/// (reflecting the [[PARK_CANCEL_SLICE_NS]] clamp inside an `@export` frame so callers never
/// over-credit a sliced wait).
#[inline]
pub(crate) fn park_cancel_timed(
    addr: Word,
    expect: u32,
    timeout_ns: u64,
    min_last_now: u64,
) -> Option<u64> {
    match park_cancel_inner(addr, expect, Some(timeout_ns), min_last_now) {
        ParkCancelOutcome::Cancelled => None,
        ParkCancelOutcome::Parked(bound) => bound,
    }
}

/// Links an unlinked, ready `WaitArm` (`arm_a`) onto `tok`'s `CancelHub.coop_waiters` `WaitLine`.
/// Returns `(CANCEL_COOP_LINKED, hub_a)` on success (pass `hub_a` to [[cancel_coop_unregister]]
/// before retiring), or `(status, 0)` otherwise.
pub fn cancel_coop_register(tok: CancelToken, arm_a: Arm) -> (u8, u64) {
    if det_is_cancelled(tok) {
        return (CANCEL_COOP_CANCELLED, 0);
    }
    let hub_a: Hub = cancel_token_hub(tok);
    if hub_a.is_none() {
        return (
            if det_is_cancelled(tok) {
                CANCEL_COOP_CANCELLED
            } else {
                CANCEL_COOP_NONE
            },
            0,
        );
    }
    if !os::cancel_poll_trackable() {
        return (CANCEL_COOP_SLICE, 0);
    }
    wait_arm_check_ready(arm_a);
    cancel_hub_ensure_linked(hub_a);
    let ha = cancel_hub_addrs(hub_a);
    mutex_lock_no_hint_at(ha.lock_a.r32(), ha.owner_a.r64());
    let already = ha.fired_a.r32().load(rt::sync::Ordering::Acquire) != 0 || det_is_cancelled(tok);
    if already {
        mutex_unlock_at(ha.lock_a.r32(), ha.owner_a.r64());
        return (CANCEL_COOP_CANCELLED, 0);
    }
    // SAFETY: the word is the line of this hub, whose lock this thread holds.
    wait_line_push_back(unsafe { Line::at(ha.coop_waiters_a.addr()) }, arm_a);
    mutex_unlock_at(ha.lock_a.r32(), ha.owner_a.r64());
    (CANCEL_COOP_LINKED, hub_a.addr())
}

/// Arms `arm_a` on the calling thread's innermost scope hub, honoring native interruption masking.
pub fn cancel_coop_arm(arm_a: Arm) -> (u8, u64) {
    let state = os::cancel_scope_state();
    if state == CANCEL_SCOPE_CANCELLED {
        return (CANCEL_COOP_CANCELLED, 0);
    }
    if state == CANCEL_SCOPE_NONE {
        return (CANCEL_COOP_NONE, 0);
    }
    if !os::cancel_poll_trackable() {
        return (CANCEL_COOP_SLICE, 0);
    }
    cancel_coop_register(exchange_scope(None), arm_a)
}

/// Idempotently unlinks `arm_a` from `hub_a`'s `coop_waiters` line. Skips `hub.lock` only when
/// [[wait_arm_is_detached]] observes `WAIT_ARM_DETACHED_BIT` with `Acquire`. Callers must
/// keep `hub_a` alive across this call and run [[wait_round_retire]] before reusing `arm_a`.
pub fn cancel_coop_unregister(hub_a: Hub, arm_a: Arm) {
    if hub_a.is_none() || wait_arm_is_detached(arm_a) {
        return;
    }
    let ha = cancel_hub_addrs(hub_a);
    mutex_lock_no_hint_at(ha.lock_a.r32(), ha.owner_a.r64());
    // SAFETY: the word is the line of this hub, whose lock this thread holds.
    let _ = wait_line_unlink(unsafe { Line::at(ha.coop_waiters_a.addr()) }, arm_a);
    mutex_unlock_at(ha.lock_a.r32(), ha.owner_a.r64());
}

impl CancelToken {
    /// Parks without spinning until `tok` (or an enclosing parent scope) is cancelled. Zero heap allocation.
    pub fn wait(self) {
        if det_is_cancelled(self) {
            return;
        }
        let wake_word = Atomic::<u32>::new(0);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let wake_a: Word = unsafe { Word::of32(&wake_word) };
        let node = cancel_wait_node_make(wake_a, 0);
        if !cancel_wait_register(self, &node) {
            return;
        }
        {
            loop {
                let seq = wake_word.load(rt::sync::Ordering::Acquire);
                if det_is_cancelled(self) {
                    break;
                }
                park_point(wake_a.r32(), seq, None, 0);
            }
        }
        cancel_wait_unregister(&node);
    }
}

impl CancelToken {
    /// Parks up to `timeout_ns` nanoseconds waiting for `tok` to be cancelled, returning `true` if
    /// cancelled or `false` on timeout (`0` FDs; `0 B` heap natively; under VM fibers parks on a local
    /// wait word raced against a virtual-clock timer fiber so cancellation wakes promptly).
    pub fn wait_timeout(self, timeout_ns: u64) -> bool {
        if det_is_cancelled(self) {
            return true;
        }
        if timeout_ns == 0 {
            return false;
        }
        let wake_word = Atomic::<u32>::new(0);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let wake_a: Word = unsafe { Word::of32(&wake_word) };
        let node = cancel_wait_node_make(wake_a, 0);
        if !cancel_wait_register(self, &node) {
            return true;
        }
        let end_13__ = {
            if !det_is_cancelled(self) {
                park_point(wake_a.r32(), 0, Some(timeout_ns), 0);
            }
            det_is_cancelled(self)
        };
        cancel_wait_unregister(&node);
        end_13__
    }
}

/// Sleeps for `d`, failing [[Cancelled]] if the calling thread's current scope (or an enclosing
/// scope) is already cancelled or is cancelled before `d` elapses. Non-positive durations still
/// check cancellation and otherwise return immediately. Uses [[CancelToken.wait_timeout]] (`0` FDs;
/// `0 B` heap natively; virtual clock under VM fibers). Outside a scope, waits the full duration.
pub fn sleep(d: Duration) -> Result<(), Cancelled> {
    let tok = exchange_scope(None);
    if d.ns <= 0 {
        if det_is_cancelled(tok) {
            return Err(Cancelled {});
        }
        return Ok(());
    }
    if CancelToken::wait_timeout(tok, d.ns as u64) {
        return Err(Cancelled {});
    };
    Ok(())
}

/// Upper bound on live handles to one [[CancelSource]] (`2^62`, matching `Shared`).
pub(crate) const CANCEL_SOURCE_MAX_REFS: u64 = 4611686018427387904;

pub(crate) fn cancel_source_check(ok: bool) {
    assert!(ok, "std.tasks.cancel_source_check");
}

/// Cancels the scope, wakes registered waiters, then parks until every child and its reaper has run
/// to the end: a child still running reads the frame's inline `cancel_cell` and its reaper writes
/// `live`, so the frame is popped only once `live` is 0. Only the owner exits, and the owner is the
/// only fork that waits for a slot, so no fork can be waiting here; the contract traps a scope exited
/// from another fiber. Natively `live` is already 0.
pub(crate) fn det_scope_exit(frame: &ScopeFrame) {
    det_owner_check(os::pool_tid() == frame.owner);
    if frame.outer_mask != 0 {
        os::interrupt_shield_leave(frame.outer_mask);
    }
    if matches!(frame.on_exit, ScopeExit::Cancel) {
        frame
            .cancel_cell
            .store(SCOPE_CANCELLED, rt::sync::Ordering::SeqCst);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        det_cancel_hub_fire_at(unsafe { Hub::of(&frame.hub) });
    }
    loop {
        let held = frame.live.load(rt::sync::Ordering::SeqCst);
        if (held & POOL_LIVE_COUNT) == 0 {
            break;
        }
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        os::park(unsafe { Word::of64(&frame.live) }.r32(), held as u32);
        continue;
    }
    retire_cancel_hub(&frame.hub);
    if os::task_tls_read(TLS_EXPORT_DEPTH) != 0 {
        os::not_translated("the scopes of an export of a C library");
    }
}

pub(crate) fn det_owner_check(ok: bool) {
    assert!(ok, "std.tasks.det_owner_check");
}

/// Whether the scope has begun to close: a fork that arrives now could never be given a slot before
/// the exit pops the frame its cells live in, so it runs its job over the cap instead.
pub(crate) fn det_scope_closed(frame: &ScopeFrame) -> bool {
    frame.cancel_cell.load(rt::sync::Ordering::SeqCst) == SCOPE_CANCELLED
}

pub(crate) fn det_cancel(tok: CancelToken) {
    let ca = cancel_token_cell(tok);
    if ca != 0 {
        // SAFETY: a token is used only while its scope is open. The scopes around it stay open for longer, and each holds the word that the chain names next.
        unsafe { Word::at(ca) }
            .r64()
            .store(SCOPE_CANCELLED, rt::sync::Ordering::SeqCst);
    }
    let hub_a: Hub = cancel_token_hub(tok);
    if !hub_a.is_none() {
        det_cancel_hub_fire_at(hub_a);
    }
}

pub(crate) fn native_cancel(tok: CancelToken) {
    let ca = cancel_token_cell(tok);
    if ca != 0 {
        // SAFETY: a token is used only while its scope is open. The scopes around it stay open for longer, and each holds the word that the chain names next.
        unsafe { Word::at(ca) }
            .r64()
            .store(SCOPE_CANCELLED, rt::sync::Ordering::SeqCst);
    }
    let hub_a: Hub = cancel_token_hub(tok);
    if !hub_a.is_none() {
        native_cancel_hub_fire_at(hub_a);
    }
}

pub(crate) fn det_is_cancelled_at(start: u64) -> bool {
    {
        let (mut addr, mut depth): (u64, u64) = (start, 0);
        loop {
            if addr == 0 {
                break false;
            }
            if depth >= SCOPE_MAX_DEPTH {
                break true;
            }
            // SAFETY: a token is used only while its scope is open. The scopes around it stay open for longer, and each holds the word that the chain names next.
            let up = unsafe { Word::at(addr) }
                .r64()
                .load(rt::sync::Ordering::Acquire);
            if up == SCOPE_CANCELLED {
                break true;
            }
            {
                (addr, depth) = (up, depth + 1);
                continue;
            };
        }
    }
}

/// Walks the token's scope and every enclosing one through the parent addresses their cancel
/// cells hold, so cancelling a grandparent reaches a grandchild.
pub(crate) fn det_is_cancelled(tok: CancelToken) -> bool {
    det_is_cancelled_at(cancel_token_cell(tok))
}

/// Draws the scope's next deterministic schedule word without invoking `fiber_yield`.
pub(crate) fn det_yield_rng(frame: &ScopeFrame) -> u64 {
    let (next, out) = det_next_rng(frame.rng_cell.load(rt::sync::Ordering::Relaxed));
    frame.rng_cell.store(next, rt::sync::Ordering::Relaxed);
    out
}

/// A packed live word's child count (the high half tags a waiting thread, [[pool_park_on]]).
pub(crate) const POOL_LIVE_COUNT: u64 = 0xFFFF_FFFF;

/// The live word of the [[PoolTasks]] scope at `live_addr` (a task's [[Task.id]]): its live
/// children and the first trap one of them recorded (`0` when none has), so an owner waiting on
/// its children's messages tells a trapped child from a slow one. `(0, 0)` for no address and
/// under the VM's fibers, where a task's id names a fiber rather than a live word.
pub fn pool_live_state(live_addr: u64) -> (u64, u8) {
    if live_addr == 0 {
        return (0, 0);
    }
    // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
    let v = unsafe { Word::at(live_addr) }
        .r64()
        .load(rt::sync::Ordering::Acquire);
    (
        v & POOL_LIVE_COUNT,
        ((v & LIVE_TRAP_MASK) >> LIVE_TRAP_SHIFT) as u8,
    )
}

/// Selects the native wait backend shared by [[PoolTasks]] and [[OffPoolTasks]].
#[derive(Clone, Copy, Debug)]
pub(crate) enum NativeWait {
    Pool,
    Blocking,
}

/// [[det_take_slot]] for native schedulers: only the owner waits, blocked in [[pool_wait_place]]
/// for `Pool` or parked via [[blocking_park_live_below]] for `Blocking`. Either runs jobs itself only
/// once no further thread can start (`Pool` also when `cap` is 1).
pub(crate) fn native_take_slot(frame: &ScopeFrame, cap: u64, wait: NativeWait) {
    // An owner already running one of this scope's `Blocking` jobs inline (an `.Overloaded` fork or
    // a starved wait's own child) holds the slot it would wait for, so it takes one like any child.
    // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
    let inline_child = matches!(wait, NativeWait::Blocking)
        && blocking_runs_job_on(unsafe { Word::of64(&frame.live) }.addr());
    let waits = os::pool_tid() == frame.owner && !inline_child;
    loop {
        let cur = frame.live.load(rt::sync::Ordering::SeqCst);
        if (cur & POOL_LIVE_COUNT) < cap || !waits || det_scope_closed(frame) {
            let (_, won) = frame.live.compare_exchange(
                cur,
                cur + 1,
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::SeqCst,
            );
            if won {
                break;
            }
            continue;
        }
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let live_addr = unsafe { Word::of64(&frame.live) };
        match wait {
            NativeWait::Pool => pool_wait_place(live_addr.addr(), cap),
            NativeWait::Blocking => blocking_park_live_below(live_addr.addr(), cap),
        }
        continue;
    }
}

/// A pool fork's id is its scope's live address: joining a raw task waits for the scope to drain,
/// a boxed one for its box. Past `max_concurrency` the owner waits until a slot frees
/// ([[native_take_slot]]). A job the pool cannot take (no carrier thread can start, memory ran out, or
/// the spill queue is full) runs at once on this thread.
pub(crate) fn pool_fork_id(frame: &ScopeFrame, job: JobParts) -> u64 {
    // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
    let live_addr = unsafe { Word::of64(&frame.live) };
    task_box_check((live_addr.addr() & TASK_ID_SCHED_MASK) == 0);
    // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
    let cancel_addr = unsafe { Word::of64(&frame.cancel_cell) };
    let (code, env, pay) = (job.code, job.env, job.pay);
    // Every catchable trap boundary (`@export` wrappers and cdylib `run_job`) increments
    // `TLS_EXPORT_DEPTH`; at depth 0 a trap aborts the process so `STATE_ACTIVE_SCOPE` is never unwound.
    let tracked = os::task_tls_read(TLS_EXPORT_DEPTH) != 0;
    if tracked {
        os::not_translated("the scopes of an export of a C library");
    }
    let cap: u64 = frame.max_concurrency.unwrap_or(0);
    if cap > 0 {
        native_take_slot(frame, cap, NativeWait::Pool);
    } else if frame.live.load(rt::sync::Ordering::Acquire) == 0 && os::pool_tid() == frame.owner {
        // No child is live and no tag/trap/meta bit is set; only the owner can lift `live` from 0,
        // and `pool_fork` issues `SeqCst` before publishing the job.
        frame.live.store(1, rt::sync::Ordering::Relaxed);
    } else {
        let _ = frame.live.fetch_add(1, rt::sync::Ordering::AcqRel);
    }
    if !pool_fork(live_addr.addr(), code, env, pay) {
        pool_run_inline(live_addr.addr(), code, env, pay);
    }
    live_addr.addr() | TASK_ID_SCHED_POOL
}

/// [[det_scope_exit]] for the pool: cancel, run jobs until no child is live, then unlink the node.
pub(crate) fn pool_scope_exit(frame: &ScopeFrame) {
    det_owner_check(os::pool_tid() == frame.owner);
    if frame.outer_mask != 0 {
        os::interrupt_shield_leave(frame.outer_mask);
    }
    let tracked = os::task_tls_read(TLS_EXPORT_DEPTH) != 0;
    // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
    let live_addr = unsafe { Word::of64(&frame.live) };
    let live_v = frame.live.load(rt::sync::Ordering::Acquire);
    if matches!(frame.on_exit, ScopeExit::Cancel) {
        let st = frame.hub.inner.linked.load(rt::sync::Ordering::Acquire);
        if live_v == 0 && st == HUB_DEFERRED {
            // No waiter ever promoted `linked` out of `HUB_DEFERRED`. Publish `SCOPE_CANCELLED`
            // before retiring `3 -> 0` so any racing `cancel_hub_ensure_linked` that loses the CAS
            // sees `SCOPE_CANCELLED` under `ha.lock` via the release-acquire chain on `linked`;
            // if a waiter won `3 -> 1`, fall back to firing under `ha.lock`.
            frame
                .cancel_cell
                .store(SCOPE_CANCELLED, rt::sync::Ordering::Release);
            let (prev, won) = frame.hub.inner.linked.compare_exchange(
                HUB_DEFERRED,
                HUB_UNINIT,
                rt::sync::Ordering::AcqRel,
                rt::sync::Ordering::Acquire,
            );
            if !won && prev != HUB_UNINIT {
                // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
                native_cancel_hub_fire_at(unsafe { Hub::of(&frame.hub) });
            }
        } else {
            frame
                .cancel_cell
                .store(SCOPE_CANCELLED, rt::sync::Ordering::SeqCst);
            if st != HUB_UNINIT {
                // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
                native_cancel_hub_fire_at(unsafe { Hub::of(&frame.hub) });
            }
        }
    }
    if live_v != 0 || os::task_tls_read(TLS_POOL_SLOT_HINT) == 1 {
        pool_wait(live_addr.addr(), 0, 1);
    }
    if tracked || live_v != 0 {
        os::scope_meta_finish(live_addr.addr());
    }
    if tracked || frame.hub.inner.linked.load(rt::sync::Ordering::Acquire) != HUB_UNINIT {
        retire_cancel_hub(&frame.hub);
    } else {
        cancel_hub_retire_lockdep(&frame.hub);
    }
    if tracked {
        os::not_translated("the scopes of an export of a C library");
    }
}

pub(crate) fn blocking_pool_page_loaded() -> u64 {
    os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)
}

pub(crate) fn blocking_queued_at(page: Page) -> u64 {
    if page.is_none() {
        return 0;
    }
    mutex_lock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
    let q = page.w64(BLK_QUEUED_OFF).load(rt::sync::Ordering::Relaxed);
    mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
    q
}

/// Current number of unpopped FIFO jobs queued on `OffPoolTasks` (`0` under VM fibers or before init).
pub(crate) fn blocking_queued() -> u64 {
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    blocking_queued_at(unsafe { Page::at(blocking_pool_page_loaded()) })
}

/// Parks on `BLK_DONE_WAKE_OFF` until `(live & POOL_LIVE_COUNT) < cap` ([[blocking_wait]]).
/// It never steals another scope's job, but once the pool is starved (every thread busy at the cap,
/// or a failed spawn left queued jobs with no thread coming) it runs one of its own queued children,
/// exactly as a join does, so a slot no thread would ever free cannot strand the producer.
pub(crate) fn blocking_park_live_below(live_addr: u64, cap: u64) {
    blocking_wait(live_addr, 0, cap);
}

/// Traps if a job can be neither queued nor run on its producer (out of memory), never silently
/// dropping `job()`.
pub(crate) fn blocking_admitted_check(admitted: bool) {
    assert!(admitted, "std.tasks.blocking_admitted_check");
}

/// Queues `job` on the blocking pool ([[OffPoolTasks]] lists every case). A full queue
/// (`BLOCKING_QUEUE_CAP`) never parks the producer behind busy workers, which may be waiting
/// on it: the producer runs that one job itself. So does a fork below the pool's cap that finds no
/// idle worker and no free unit of the shared OS-thread budget while no blocking worker exists, or
/// while the producer itself runs a blocking job (a nested fork: every busy worker may be that
/// producer, or waiting on it). A producer outside any blocking job instead queues the job behind
/// the busy workers, so `fork(receiver)` followed by a send never runs the receiver before the send
/// ([[blocking_fork]]). A job whose worker failed to start and that no idle worker can take
/// comes back unrun (`.SpawnFailed`) and runs on its producer too, never dropped.
pub(crate) fn blocking_fork_id(frame: &ScopeFrame, job: JobParts) -> u64 {
    // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
    let live_addr = unsafe { Word::of64(&frame.live) };
    task_box_check((live_addr.addr() & TASK_ID_SCHED_MASK) == 0);
    // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
    let cancel_addr = unsafe { Word::of64(&frame.cancel_cell) };
    let (code, env, pay) = (job.code, job.env, job.pay);
    let tracked = os::task_tls_read(TLS_EXPORT_DEPTH) != 0;
    if tracked {
        os::not_translated("the scopes of an export of a C library");
    }
    let cap: u64 = frame.max_concurrency.unwrap_or(0);
    if cap > 0 {
        native_take_slot(frame, cap, NativeWait::Blocking);
    } else {
        let _ = frame.live.fetch_add(1, rt::sync::Ordering::AcqRel);
    }
    let admitted = match blocking_fork(live_addr.addr(), code, env, pay) {
        Ok(_) => true,
        Err(BlockingForkError::Overloaded) => blocking_run_inline(live_addr.addr(), code, env, pay),
        Err(BlockingForkError::SpawnFailed) => {
            blocking_run_inline(live_addr.addr(), code, env, pay)
        }
        Err(_) => false,
    };
    if !admitted {
        blocking_done(live_addr.addr());
        blocking_admitted_check(false);
    }
    live_addr.addr() | TASK_ID_SCHED_BLOCKING
}

pub(crate) fn blocking_scope_exit(frame: &ScopeFrame) {
    det_owner_check(os::pool_tid() == frame.owner);
    if frame.outer_mask != 0 {
        os::interrupt_shield_leave(frame.outer_mask);
    }
    if matches!(frame.on_exit, ScopeExit::Cancel) {
        frame
            .cancel_cell
            .store(SCOPE_CANCELLED, rt::sync::Ordering::SeqCst);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        native_cancel_hub_fire_at(unsafe { Hub::of(&frame.hub) });
    }
    // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
    let live_addr = unsafe { Word::of64(&frame.live) };
    blocking_wait(live_addr.addr(), 0, 1);
    os::scope_meta_finish(live_addr.addr());
    retire_cancel_hub(&frame.hub);
    if os::task_tls_read(TLS_EXPORT_DEPTH) != 0 {
        os::not_translated("the scopes of an export of a C library");
    }
}

/// Upper bound on `par_map` / `par_for` worker chunks (`POOL_SLOTS`), fitting per-chunk
/// claim and completion bitmasks in one 64-bit atomic word.
pub(crate) const PAR_MAX_RUNS: u64 = 64;

pub fn par_worker_mask(count: u64) -> u64 {
    if count == PAR_MAX_RUNS {
        u64::MAX
    } else {
        (1u64 << count) - 1
    }
}

pub(crate) fn par_split(n: u64, runs: u64, r: u64) -> u64 {
    let q = n / runs;
    let rem = n % runs;
    q * r + (if r < rem { r } else { rem })
}

#[derive(Clone, Copy, Debug)]
pub struct JobParts {
    pub code: u64,
    pub env: u64,
    pub pay: u64,
}
