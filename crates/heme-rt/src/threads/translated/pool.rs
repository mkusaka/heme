use crate::threads::translated::*;

/// `THREAD_BASIC_INFO`, its size in 32-bit words, and `TH_STATE_RUNNING` in its `run_state`.
pub(crate) const DARWIN_THREAD_BASIC_INFO: i32 = 3;

pub(crate) const DARWIN_THREAD_BASIC_INFO_WORDS: u32 = 10;

pub(crate) const DARWIN_THREAD_RUNNING: i32 = 1;

/// macOS `QOS_CLASS_USER_INITIATED` hint so pool workers prefer performance cores on Apple Silicon.
pub const MACOS_QOS_CLASS_USER_INITIATED: u32 = 0x19;

pub(crate) const POOL_HOOK_ENTER: u64 = 1;

pub(crate) const POOL_HOOK_EXIT: u64 = 2;

pub(crate) const POOL_HOOK_THREAD_EXIT: u64 = 3;

/// Malloc storage for an opaque pthread_attr_t: 56 bytes on Linux x86-64, 64 on Darwin arm64.
pub const THREAD_ATTR_BYTES: u64 = 64;

/// Every worker's stack, as the main thread's default: the pthread default (512 KiB on Darwin,
/// the rlimit on Linux) is too small for the compiler's own recursion (the old compiler's b12866).
pub const WORKER_STACK_BYTES: u64 = 8388608;

/// Guard below each POSIX worker stack, shared by the stealing and blocking pools.
pub const WORKER_GUARD_BYTES: u64 = 65536;

pub const POOL_WORKER_BIT: u64 = 4;

/// Bits 3..27 of the thread's flag word (`TLS_FLAGS`) store a pool worker's cached arena block capacity in
/// 64-byte units (up to 2 GiB), so `worker_enter` only reuses `STATE_ARENA_BASE` when its size
/// still matches `STATE_ARENA_CAP`.
pub const POOL_ARENA_CAP_SHIFT: u64 = 3;

pub const POOL_ARENA_CAP_MASK: u64 = 0x0FFF_FFF8;

/// The pool's page ([[pool_page]]), byte offsets padded to 128-byte Apple Silicon cache lines:
/// cold header (`0..128`), boot/handoff flags (`152..176`), slot thread IDs (`256..768`),
/// 64 × 256-byte Chase-Lev deques (`1024..17408`), injector (`17408..17536`), blocking pool
/// (`17536..17792`), external-waiter count and wake (`17792..17920`), per-slot active stolen/injected scope-live table (`17920..34304`),
/// isolated slot-0 active execution counter (`34304..34432`), the `IoSlot` fairness line
/// (`34432..34560`), the open-scope metadata table `SCOPE_META_*` (`34560..35200`: lock/owner
/// at `34560..34688`, 64-bucket hash table at `34688..35200`), and the rescue thread and retired
/// thread-handle ring (`35200..37376`), and four isolated 128-byte hot tail lines:
/// `POOL_PARKED_OFF` (`37376`), `POOL_DEEP_PARKED_OFF` (`37504`), `POOL_P_MASK_OFF` (`37632`),
/// and `POOL_SEARCHING_OFF` (`37760..37888`), followed by Clotmon's spin-suppress line
/// (`37888..38016`), cold monitor/scratch/external-counter line (`38016..38144`), and
/// `64 × 128`-byte per-slot relaxed stats lines (`38144..46336`).
pub const POOL_PAGE_BYTES: u64 = 49152;

/// The pool's state word (`u32`, read by `rt_buf` too through [[pool_state]]: not idle means threads may exist).
pub const POOL_STATE_OFF: u64 = 4;

/// Carrier slot cap: slots `0..cap` may ever hold a thread (`pool_cap_for_budget(total_os_threads_max(cpus))`, up to `POOL_MAX_SLOTS`).
pub const POOL_WIDTH_OFF: u64 = 8;

pub const POOL_PID_OFF: u64 = 16;

/// Initialized slot count (`1..=cap`; slot 0 is the starting caller, slots `1..spawned` are live detached carriers).
pub const POOL_SPAWNED_OFF: u64 = 24;

/// Lock guarding lazy ring allocation and on-demand `pthread_create` for slots `1..width`.
pub const POOL_SPAWN_LOCK_OFF: u64 = 32;

pub const POOL_SPAWN_OWNER_OFF: u64 = 40;

/// One bit per abnormally exited detached worker slot (`1..POOL_SLOTS`): never cleared by
/// [[pool_done_wake]], skipped by wake selection and availability counts, and treated as quiesced.
pub const POOL_DEAD_OFF: u64 = 48;

/// Count of replacement detached worker slots spawned past `POOL_WIDTH_OFF` on abnormal exit.
pub(crate) const POOL_RESPAWNS_OFF: u64 = 56;

pub(crate) const POOL_MAX_RESPAWNS: u64 = 16;

/// Count of aborting detached workers currently between marking `POOL_DEAD_OFF` and finishing
/// replacement/stranded-job retirement; prevents [[unwind_pool_quiesced]] from releasing stack-backed
/// `ScopeFrame.live` words while a retiring worker may still publish traps onto them.
pub(crate) const POOL_RETIRING_OFF: u64 = 64;

/// Target width (`next_slot + 1`) of an in-flight speculative replacement widening past
/// `POOL_WIDTH_OFF`, guarded strictly by `POOL_SPAWN_LOCK_OFF`. Committed once into
/// `POOL_RESPAWNS_OFF` when `POOL_SPAWNED_OFF` reaches this width, and cleared if `POOL_WIDTH_OFF`
/// shrinks strictly below it before publication.
pub(crate) const POOL_RESPAWN_PENDING_W_OFF: u64 = 72;

/// Runnable-token target, what [[pool_width]] answers. `0` on a synthetic page: read as the cap.
pub const POOL_TARGET_OFF: u64 = 80;

/// Original carrier slot cap recorded before any transient spawn-failure shrink (`0` on synthetic pages).
pub(crate) const POOL_BASE_CAP_OFF: u64 = 88;

/// Original runnable-token target recorded before any transient spawn-failure shrink (`0` on synthetic pages).
pub(crate) const POOL_BASE_TARGET_OFF: u64 = 96;

/// Monotonic timestamp (ns) after which a transient spawn-failure shrink may probe recovery (`0` = healthy).
pub(crate) const POOL_SPAWN_RETRY_NS_OFF: u64 = 104;

/// Current exponential backoff delay (ns) after a transient spawn failure (`0` = healthy).
pub(crate) const POOL_SPAWN_BACKOFF_OFF: u64 = 112;

/// Monotonic per-pool-page generation stamped in [[pool_start]] so [[exit_blocking]] rejects tokens
/// from a replaced pool page even when the OS remaps the same virtual address.
pub(crate) const POOL_PAGE_GEN_OFF: u64 = 120;

pub(crate) const POOL_SPAWN_BACKOFF_MIN_NS: u64 = 10_000_000;

pub(crate) const POOL_SPAWN_BACKOFF_MAX_NS: u64 = 1_000_000_000;

/// One bit per slot parked on its wake word, isolated on its own 128-byte cache line in the page
/// tail (`37376..37504`, past `POOL_RETIRED_RING_OFF + 256 * 8 = 37376`) so wake/park traffic
/// never false-shares with `POOL_DEEP_PARKED_OFF`, `POOL_P_MASK_OFF`, or `POOL_SEARCHING_OFF`.
pub const POOL_PARKED_OFF: u64 = 37376;

/// One bit per local-only waiter (depth limit or recoverable export): skipped by [[pool_wake_parked_mask_on]] (cannot
/// steal unrelated work) yet visible to `@__blood_scope_unwind` so deep-parked slots never spin it.
/// Isolated on its own 128-byte cache line (`37504..37632`).
pub const POOL_DEEP_PARKED_OFF: u64 = 37504;

/// 64-bit bitmask of slots (`0..POOL_SLOTS`) currently holding a runnable token (`1 << slot`).
/// Total held count is `popcount(mask)`, so every take, retake, and release updates slot ownership
/// and the global count in one atomic CAS with no intermediate busy state (immune to step-budget or
/// `@export` traps mid-transition). Shares its 128-byte cache line (`37632..37760`) with nothing but
/// `POOL_LENT_OFF`.
pub const POOL_P_MASK_OFF: u64 = 37632;

/// Tokens on loan beyond `POOL_TARGET_OFF` ([[pool_lent_due]]). Written only by the rescue thread. It
/// shares the token mask's line because whoever reads it reads the mask too.
pub(crate) const POOL_LENT_OFF: u64 = 37640;

/// Active detached workers (`slot >= 1`) currently scanning for work (never incremented by slot 0).
/// Throttled by `2 * searching < target`; isolated on its own 128-byte cache line (`37760..37888`).
pub(crate) const POOL_SEARCHING_OFF: u64 = 37760;

/// Non-zero when Clotmon observed active CFS throttling, high memory
/// pressure, or a single-core cgroup quota (`0` default so synthetic zeroed pages stay unaffected).
/// Isolated on its own 128-byte cache line (`37888..38016`).
pub const POOL_SPIN_SUPPRESS_OFF: u64 = 37888;

/// Clotmon's rescue-thread monitor state (`u32`, `38016..38144`): `0` unstarted/synthetic,
/// `1` `CLOTMON_STATE_ARMED` (active/preempt cadence), `2` `CLOTMON_STATE_DISARMED` (indefinite
/// park, woken by [[pool_clotmon_nudge_after_seqcst]], [[pool_wake_or_spawn_on]], or
/// [[pool_width_nudge_narrow]]), `3` `CLOTMON_STATE_ARMED_IDLE` (normal <= 230 ms idle sleep,
/// woken on queued work), `4` `CLOTMON_STATE_BACKOFF` (extended idle-CPU or quiet-watch backoff,
/// woken on queued work or narrowed width probes). Any state `>= CLOTMON_STATE_DISARMED` is woken
/// by [[pool_wake_or_spawn_on]] / [[pool_need_wake_after_seqcst]]; leaving `0` un-nudged preserves
/// zero-initialized synthetic pages that have no rescue thread.
pub(crate) const POOL_CLOTMON_ARMED_OFF: u64 = 38016;

pub(crate) const CLOTMON_STATE_ARMED: u32 = 1;

pub(crate) const CLOTMON_STATE_DISARMED: u32 = 2;

pub(crate) const CLOTMON_STATE_ARMED_IDLE: u32 = 3;

pub(crate) const CLOTMON_STATE_BACKOFF: u32 = 4;

/// Relaxed atomic counter for job completions executed by threads without a cached pool slot
/// (`slot >= POOL_SLOTS`). Shares the cold `38016..38144` line; untouched by pool workers.
pub(crate) const POOL_EXT_COMPLETED_OFF: u64 = 38024;

/// Address of the single `TelemetrySnapshot` scratch allocation owned solely by [[pool_rescue_main]]
/// (`0` when unallocated), stored on the page so the outer `rt_try_run` exit path always frees it
/// via [[rt_try_free]] even if the rescue loop traps.
pub(crate) const POOL_RESCUE_SNAP_OFF: u64 = 38032;

/// Encoded idle-carrier trim deadline written by [[pool_rescue_loop]] from `ClotmonTick.keepalive_ns`:
/// `0` = unset (use [[CARRIER_IDLE_NS]]), else `keepalive_ns + 1` (clamped to
/// `CARRIER_IDLE_MIN_NS..=CARRIER_IDLE_NS` when read so idle carriers never busy-loop or park forever).
/// Shares the cold `38016..38144` line.
pub(crate) const POOL_KEEPALIVE_NS_OFF: u64 = 38040;

/// Pending deferred entitlement-probe flag (`u32`, `0` = clear, `1` = requested) set by
/// [[pool_width_nudge_narrow]] when [[pool_width]] returns `1` while narrowed below
/// `POOL_BASE_TARGET_OFF`, so Clotmon probes on its due epoch and stays disarmed when idle.
/// Shares the cold `38016..38144` line.
pub(crate) const POOL_WIDTH_PROBE_OFF: u64 = 38048;

/// Per-slot 128-byte cache-line-isolated relaxed telemetry/state lines (`64 * 128 = 8192 B`,
/// `38144..46336`, inside `POOL_PAGE_BYTES = 49152`), laid out by the `ST_*` offsets. `ST_COMPLETED` and
/// `ST_TAKEN` are written solely by the owning slot with relaxed stores (zero atomic RMWs). `ST_PREEMPT`
/// and `ST_CPU_CLOCK` pass between the slot and the rescue thread, which alone writes the rest.
pub const POOL_SLOT_STATS_OFF: u64 = 38144;

pub const POOL_SLOT_STATS_STRIDE: u64 = 128;

/// Contiguous count of initialized 64-slot chunks (`1..=POOL_MAX_CHUNKS`), sitting on its own
/// 128-byte cache line past `POOL_SLOT_STATS_OFF + 64 * 128 = 46336`. Zero on synthetic zeroed
/// pages means chunk 0 (inline `0..POOL_SLOTS`) only, so the `<= 64` fast path stays single-word.
pub(crate) const POOL_CHUNKS_ACTIVE_OFF: u64 = 46336;

/// Overflow chunk pointer directory (`POOL_MAX_CHUNKS * 8 = 512` bytes, `46464..46976`, fitting
/// inside `POOL_PAGE_BYTES = 49152`). Entry 0 is unused (chunk 0 is inline on the pool page);
/// entries `1..POOL_CHUNKS_ACTIVE_OFF` hold lazily allocated, zero-initialized, page-lifetime
/// `POOL_CHUNK_BYTES` blocks for slots `64..POOL_MAX_SLOTS`.
pub(crate) const POOL_CHUNKS_OFF: u64 = 46464;

/// Active [[unwind_pool_quiesced]] scanners (`u64` refcount) and monotonic wake epoch (`u64`) on
/// one cold 128-byte line past `POOL_CHUNKS_OFF + 512 = 46976` (`46976..47104`). Both stay zero
/// during normal execution so [[pool_unwind_note_wake]] is a single shared `SeqCst` load with zero
/// writes unless an `@export` unwind is checking pool quiescence.
pub(crate) const POOL_UNWINDING_OFF: u64 = 46976;

pub(crate) const POOL_WAKE_EPOCH_OFF: u64 = 46984;

/// Function pointer for `@c_fn("blood_rt_pool_hook")` on its own cold 128-byte line past
/// `POOL_UNWINDING_OFF + 128 = 47104` (`47104..49152`, inside `POOL_PAGE_BYTES = 49152`).
/// Written strictly once in [[pool_page]] before the `AcqRel` CAS publishing `ROOT_POOL_PAGE`
/// and never overwritten by [[pool_start_init_body]]. Lets [[enter_blocking]] and [[exit_blocking]]
/// dispatch into the pool runtime indirectly without pulling the pool/clotmon/pthread closure into
/// single-threaded binaries that never call [[pool_page]].
pub(crate) const POOL_HOOK_OFF: u64 = 47104;

/// Advances `POOL_WAKE_EPOCH_OFF` (`SeqCst`) whenever an unwind quiescence scan is active.
/// Every in-pool waiter calls this on return from park (after clearing its parked bit, before
/// acting), and wakers call it after clearing a bit and before issuing futex wake so a cross-chunk
/// relay that parks after waking orders its epoch bump strictly before its own parked bit.
#[inline]
pub(crate) fn pool_unwind_note_wake(page: Page) {
    if page
        .w64(POOL_UNWINDING_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0
    {
        let _ = page
            .w64(POOL_WAKE_EPOCH_OFF)
            .fetch_add(1, rt::sync::Ordering::SeqCst);
    }
}

/// Per-overflow-chunk byte offsets (64 slots each; hot bitmasks on separate 128-byte lines).
pub(crate) const CH_DEAD_OFF: u64 = 0;

pub(crate) const CH_BOOTING_OFF: u64 = 8;

pub(crate) const CH_BUDGET_HELD_OFF: u64 = 16;

pub(crate) const CH_IOSLOT_BIND_OFF: u64 = 24;

pub(crate) const CH_IOSLOT_READY_OFF: u64 = 32;

pub(crate) const CH_IOSLOT_PARKED_OFF: u64 = 40;

pub(crate) const CH_PARKED_OFF: u64 = 128;

pub(crate) const CH_DEEP_PARKED_OFF: u64 = 256;

pub(crate) const CH_P_MASK_OFF: u64 = 384;

pub(crate) const CH_TIDS_OFF: u64 = 512;

pub(crate) const CH_DEQUES_OFF: u64 = 1024;

pub(crate) const CH_EXEC_LIVES_OFF: u64 = 17408;

pub(crate) const CH_SLOT_STATS_OFF: u64 = 33792;

pub(crate) const POOL_CHUNK_BYTES: u64 = 41984;

pub(crate) const ST_PREEMPT: u64 = 0;

/// How many queued jobs the slot ended.
pub(crate) const ST_COMPLETED: u64 = 8;

pub(crate) const ST_PREEMPT_LAST_DONE: u64 = 16;

pub(crate) const ST_PREEMPT_SINCE_NS: u64 = 24;

/// Continuous single-job quantum (2 ms) before Clotmon flags a `P`-holding slot for cooperative
/// preemption when other pool work is queued.
pub(crate) const POOL_PREEMPT_QUANTUM_NS: u64 = 2_000_000;

/// Brief yield slice (100 us) after releasing `P` inside [[pool_preempt_poll]] so waiting probes
/// can run their turn before this carrier retakes `P`.
pub(crate) const POOL_PREEMPT_YIELD_NS: u64 = 100_000;

/// How many times the slot went to take a token ([[pool_p_count]]).
pub(crate) const ST_TAKEN: u64 = 32;

/// `ST_COMPLETED + ST_TAKEN`, and the CPU time the slot's thread had used, at the last sample that found
/// the slot holding a token ([[pool_sample_holders]]).
pub(crate) const ST_MOVES: u64 = 40;

pub(crate) const ST_CPU_NS: u64 = 48;

/// The CPU clock of the slot's thread ([[thread_cpu_clock]]), or `0` while the rescue thread looks by it.
pub(crate) const ST_CPU_CLOCK: u64 = 56;

/// How long the rescue thread lets pass between two samples of the token holders ([[pool_lend]]). It may be
/// a little over twice that while no job is queued, when nobody takes a token that is on loan.
pub(crate) const POOL_LEND_EVERY_NS: u64 = 200_000_000;

/// The CPU time from which a token holder counts as awake between two samples. A thread that computes
/// stays below it only when a busy machine gives it no turn, and then it is ready to run
/// ([[thread_look]]).
pub(crate) const POOL_AWAKE_CPU_NS: u64 = 2_000_000;

pub(crate) const POOL_INJ_POLL_TICK: u64 = 61;

/// Maximum extra same-scope jobs [[pool_inj_take_batch_on]] moves into an idle detached worker's
/// empty stamped deque under one `INJ_LOCK_OFF` hold (marked with [[JOB_PAY_MIGRATED_BIT]]).
pub(crate) const INJ_BATCH_MAX: u64 = 64;

pub(crate) const SPILL_BATCH_MAX: u64 = 128;

/// One bit per published detached carrier slot still booting (before its first [[pool_p_take]] or exit),
/// subtracted from the spawn-side free-token count so queued bursts never spawn-storm to `POOL_SLOTS`.
pub(crate) const POOL_BOOTING_OFF: u64 = 152;

/// Non-zero (`u32`) when a non-blocking `try_spawn` caller observed `POOL_SPAWN_LOCK_OFF` contended and
/// needs the lock holder to re-run [[pool_p_handoff]] after unlocking.
pub(crate) const POOL_SPAWN_DIRTY_OFF: u64 = 160;

/// Non-zero (`u32`) when an unwind/abort wake-only unlock or blocking-worker exit could not wake
/// a parked detached carrier while queued work remained, telling waiters to re-probe briefly.
pub(crate) const POOL_HANDOFF_PENDING_OFF: u64 = 164;

/// One bit per detached carrier slot `1..POOL_SLOTS` currently holding a reservation in
/// `BLK_BUDGET_USED_OFF`, guaranteeing every slot's shared-budget reservation is released once.
pub(crate) const POOL_BUDGET_HELD_OFF: u64 = 168;

/// Rescue/retry thread state ([[pool_rescue_main]]): `0` off, `1` booting, `2` alive, `3` stopping.
/// One lazily started, futex-parked thread per live root pool (neither a carrier slot nor a unit of the
/// shared OS-thread budget) that turns every passive progress flag (a consumed spawn-dirty
/// recheck, a transient spawn-failure backoff, a wake-only abort that woke nobody, a retired thread
/// awaiting its join, a budget-deferred blocking spawn) into an active wake/spawn pass.
pub(crate) const POOL_RESCUE_STATE_OFF: u64 = 35200;

/// Futex word (`u32`) the rescue thread parks on; [[pool_rescue_wake]] advances it.
pub(crate) const POOL_RESCUE_GEN_OFF: u64 = 35208;

/// `1` (`u32`) while a rescue pass is requested and not yet started.
pub(crate) const POOL_RESCUE_NEEDED_OFF: u64 = 35212;

/// Retired joinable OS threads whose handle sits in `POOL_RETIRED_RING_OFF`, each still holding one
/// shared-budget unit until a reaper joins it ([[pool_reap_one_retired]]).
pub(crate) const POOL_RETIRED_COUNT_OFF: u64 = 35216;

/// Test-only fault injection: the number of upcoming [[pool_spawn_thread_on]] calls that fail as if
/// `pthread_create` returned `EAGAIN` (always `0` on a real page).
pub(crate) const POOL_FAULT_SPAWN_OFF: u64 = 35224;

/// Set when a last-worker replacement ([[pool_try_spawn_replacement_at]]) failed transiently and
/// must be retried once `POOL_SPAWN_RETRY_NS_OFF` passes.
pub(crate) const POOL_REPLACE_PENDING_OFF: u64 = 35232;

/// `pool_tid()` of the running rescue thread (`0` when none): a pass it runs never asks for
/// another pass of itself ([[pool_rescue_wake_from_peer]]).
pub(crate) const POOL_RESCUE_TID_OFF: u64 = 35240;

/// Earliest monotonic time (ns) another rescue thread start may be attempted after one failed
/// (`0`: any time), so retries from [[pool_block_hint]] never turn into a thread-creation storm.
pub(crate) const POOL_RESCUE_RETRY_NS_OFF: u64 = 35248;

/// Advanced by every lock-free abort that arms a replacement ([[pool_abort_arm_replacement]]) before
/// it writes `POOL_REPLACE_PENDING_OFF`: a creator that clears the request after its replacement is
/// published re-arms it when this moved meanwhile ([[pool_replace_clear_since]]), so the published
/// carrier aborting at once can never have its own request erased.
pub(crate) const POOL_REPLACE_EPOCH_OFF: u64 = 35256;

/// `1` when an aborting carrier left queued jobs that no replacement may ever run (every slot in use
/// or the respawn allowance spent): the abort itself stays lock-free, and a thread outside trap
/// cleanup retires them ([[pool_retire_stranded_if_flagged]]).
pub(crate) const POOL_STRANDED_OFF: u64 = 35264;

/// `1` while an exiting pool thread joins earlier retired threads and pushes its own handle
/// ([[pool_thread_exit_hook]]): exits are serialized so one never misses another's handle and no
/// two exiting threads ever join each other. Zero from the page's mapping and never reset: a
/// `std.rt.OffPoolTasks` worker may hold it on the page before [[pool_start]] runs.
pub(crate) const POOL_EXIT_REAP_OFF: u64 = 35272;

/// Ring of `POOL_RETIRED_SLOTS` retired joinable thread handles (`0` = empty slot). An exiting thread
/// joins the ones in it before it adds its own ([[pool_thread_exit_hook]]), and every reservation first
/// takes over a retired unit ([[shared_budget_try_reserve]]), so it never fills in practice.
pub(crate) const POOL_RETIRED_RING_OFF: u64 = 35328;

pub(crate) const POOL_RETIRED_SLOTS: u64 = 256;

/// How long a failed rescue thread start waits before the next attempt.
pub(crate) const POOL_RESCUE_RETRY_NS: u64 = 100_000_000;

/// The longest a host wait (`poll`, `kevent`, IOCP, `WaitOnAddress`, a futex park) blocks while
/// the pool has carriers but no running rescue thread ([[pool_host_wait_slice_ns]]).
pub(crate) const POOL_HOST_WATCHDOG_NS: u64 = 1_000_000_000;

/// `WaitForSingleObject`'s timeout meaning "until signalled", and its success result.
pub(crate) const WIN_WAIT_FOREVER: u32 = 0xFFFF_FFFF;

pub(crate) const WIN_WAIT_OBJECT_0: u32 = 0;

/// `WaitForSingleObject`'s result when the timeout expires before the handle is signalled.
pub(crate) const WIN_WAIT_TIMEOUT: u32 = 258;

/// `WaitForSingleObject`'s failure result, and the `GetLastError` code of a rejected handle.
pub(crate) const WIN_WAIT_FAILED: u32 = 0xFFFF_FFFF;

pub(crate) const WIN_ERROR_INVALID_HANDLE: u32 = 6;

/// Low tag bits on a page address passed as a thread argument: `1` starts [[pool_rescue_main]],
/// `2` a `std.rt.OffPoolTasks` worker bound to that page ([[blocking_worker_main_on]]).
pub(crate) const POOL_RESCUE_ARG_TAG: u64 = 1;
/// How long the rescue thread waits before its first pass, if nobody asks for one. Not in Blood.
pub(crate) const RESCUE_FIRST_NS: u64 = 5_000_000;

pub(crate) const POOL_BLOCKING_ARG_TAG: u64 = 2;

pub const POOL_TIDS_OFF: u64 = 256;

pub const POOL_DEQUES_OFF: u64 = 1024;

/// Inline chunk-0 slot count (and slots per overflow chunk).
pub const POOL_SLOTS: u64 = 64;

/// Maximum 64-slot chunks (chunk 0 inline + up to 63 dynamically allocated overflow chunks).
pub(crate) const POOL_MAX_CHUNKS: u64 = 64;

/// Maximum carrier slots (including slot 0) across chunk 0 and overflow chunks (`4096`, also
/// strictly below the lowest valid page-aligned pool pointer passed to [[pool_thread_entry]]).
pub const POOL_MAX_SLOTS: u64 = POOL_SLOTS * POOL_MAX_CHUNKS;

pub const POOL_IDLE: u32 = 0;

pub const POOL_STARTING: u32 = 1;

pub const POOL_RUNNING: u32 = 2;

/// No workers will ever start in this process: carrier cap is `<= 1`, or slot-0 setup failed.
pub const POOL_NONE: u32 = 3;

/// A deque's words split across two 128-byte Apple Silicon cache lines: the owner's 128 B line
/// (`bottom`, its ring, stolen-job depth, victim seed, busy flag, and waited-on `live` address),
/// then the thieves' 128 B line (`top` and the slot's permanent wake word).
pub const DQ_BOTTOM: u64 = 0;

pub const DQ_RING: u64 = 8;

pub const DQ_HELP: u64 = 16;

pub const DQ_SEED: u64 = 24;

pub const DQ_BUSY: u64 = 32;

/// Values stored in `DQ_BUSY` for detached workers `1..spawned`: idle/booting (`0`), actively
/// executing a claimed job (`1`), inside the non-blocking claim window (`2`) before committing
/// the deque/injector removal, or parked inside [[pool_wait]] while it owns no job of its own
/// (`3`, never "free": the waiter is waiting on a scope, not parked in the worker loop).
pub const DQ_IDLE: u64 = 0;

pub const DQ_RUNNING: u64 = 1;

pub const DQ_CLAIMING: u64 = 2;

pub const DQ_WAITING: u64 = 3;

pub const DQ_WAIT_LIVE: u64 = 40;

/// Monotonic slot generation, advanced each time [[pool_init_slot_on]] reuses the slot: a
/// recycled slot cannot match a stale token from its previous owner.
pub const DQ_GEN: u64 = 56;

/// Per-blocking-interval 64-bit generation (owner-only): odd exactly while a [[BlockToken]] is
/// outstanding. [[enter_blocking]] moves it even to odd when a token is given, [[exit_blocking]] odd
/// to even when consumed, and trap recovery to the next even value, so delayed duplicate or forged
/// tokens can neither ABA-replay nor retake a token while no block is outstanding.
pub const DQ_BLK_GEN: u64 = 64;

/// The deque's claim-stamp array (`RING_SLOTS` words, one per ring slot, right after the job slots
/// in the same block), or `0` for a ring [[pool_init_slot_on]] did not allocate (a synthetic test
/// ring), which then uses the plain index protocol. A slot's stamp is the owner's unique push sequence number for the job it holds
/// (`DQ_PUSH_SEQ`), `STAMP_WRITING` while the owner rewrites it, `STAMP_CLAIMED` or-ed in once some
/// thread owns that job, or `0` for an unstamped job. Every consumer (owner pop, thief, a joiner
/// claiming its task from the interior) takes a stamped job only by CAS-ing its exact stamp to
/// claimed, so a job runs exactly once and the claim is ABA-free across pops, re-pushes and ring
/// wrap-around; pops and steals skip claimed tombstones without running them.
pub const DQ_STAMPS: u64 = 72;

/// Owner-only monotonic push sequence (never reset, also across slot reuse), the next stamp: kept
/// below the two reserved stamp bits and never `0` ([[dq_next_push_seq]]).
pub const DQ_PUSH_SEQ: u64 = 80;

/// Claimed jobs from outside this slot's own deque it runs right now past `HELP_DEPTH_MAX`, where
/// they have no execution-table entry ([[page_exec_live_at]]): while non-zero the slot is never
/// treated as disjoint from a scope being unwound ([[unwind_slot_disjoint]]).
pub const DQ_DEEP_EXEC: u64 = 88;

/// Owner-only top-level dispatch counter; polls the global injector once every [[POOL_INJ_POLL_TICK]].
pub(crate) const DQ_TICK: u64 = 96;

/// Owner-only flag (`0` or `1`) indicating this detached slot (`slot >= 1`) holds one unit of
/// [[POOL_SEARCHING_OFF]]. Kept on the owner's 128-byte line (`< DQ_TOP`) to avoid false sharing
/// with thief `CAS` traffic on `DQ_TOP`.
pub(crate) const DQ_SEARCHING: u64 = 120;

pub const DQ_TOP: u64 = 128;

pub const DQ_WAKE: u64 = 136;

/// Awaited boxed-task outcome cell pointer published while parked in [[pool_park_inner_on]]
/// (`0` when waiting on scope count `< DQ_WAIT_CAP`). Compared as a raw `u64` (never dereferenced)
/// by [[pool_done_wake_filtered]] so completing an unrelated sibling skips the wakeup.
pub(crate) const DQ_WAIT_CELL: u64 = 144;

/// Awaited live-count threshold (`cap`) when `DQ_WAIT_CELL == 0`.
pub(crate) const DQ_WAIT_CAP: u64 = 152;

/// Monotonic 64-bit seqlock guarding `(DQ_WAIT_LIVE, DQ_WAIT_CELL, DQ_WAIT_CAP)` on this slot
/// (never reset to `0` on reuse): odd while updating, even while stable. Readers fall back to
/// waking unconditionally on `0`, odd, mismatch, or `DQ_WAIT_LIVE != live`.
pub(crate) const DQ_WAIT_SEQ: u64 = 160;

pub const DQ_BYTES: u64 = 256;

pub const RING_SLOTS: u64 = 1024;

pub const RING_MASK: u64 = 1023;

/// Bytes of a deque block [[pool_init_slot_on]] allocates: `RING_SLOTS` 64-byte job slots followed
/// by `RING_SLOTS` claim-stamp words.
pub(crate) const RING_BLOCK_BYTES: u64 = 73728;

/// Set in a ring slot's stamp ([[DQ_STAMPS]]) once a thread owns its job: a tombstone until its
/// index leaves the deque.
pub(crate) const STAMP_CLAIMED: u64 = 0x8000_0000_0000_0000;

/// A ring slot's stamp while its owner rewrites the slot (seqlock odd phase).
pub(crate) const STAMP_WRITING: u64 = 0x4000_0000_0000_0000;

/// The push-sequence bits of a stamp: everything below [[STAMP_WRITING]] and [[STAMP_CLAIMED]].
pub(crate) const STAMP_SEQ_MASK: u64 = 0x3FFF_FFFF_FFFF_FFFF;

/// A job slot: its code, the live word of the scope that counts it, its packet's size, then the
/// packet itself (up to `JOB_INLINE` bytes) or the heap copy of a larger one.
pub const JOB_CODE: u64 = 0;

pub const JOB_LIVE: u64 = 8;

pub const JOB_PAY: u64 = 16;

pub const JOB_ENV: u64 = 24;

pub const JOB_INLINE: u64 = 40;

pub const JOB_PAY_BYTES_MASK: u64 = 0x7FFF_FFFF;

/// Bit 31 of `JOB_PAY`: set on jobs migrated into a detached worker's deque by
/// [[pool_inj_take_batch_on]] so [[pool_pop_run_on]] tracks their `live` in `page_exec_live_at`
/// (or `DQ_DEEP_EXEC`) via [[pool_exec_claimed_with_wake_on]] instead of skipping it at
/// `HELP_DEPTH_MAX`.
pub(crate) const JOB_PAY_MIGRATED_BIT: u64 = 0x8000_0000;

pub const JOB_ROOT_SLOT0_TAG: u32 = 1;

/// Thread-local stack head of active [[PoolRunFrame]] job executions on this thread (RtTls word 5).
pub const TLS_POOL_RUN_HEAD: u64 = 40;

/// Thread-local inherited root scope-owner tag (1 = slot 0, >= 2 = foreign thread, 0 = top-level; RtTls word 6).
pub const TLS_POOL_ROOT_TAG: u64 = 48;

/// The pool page this thread last found its slot on (RtTls word 11), read with [[TLS_POOL_SLOT_HINT]].
pub const TLS_POOL_SLOT_PAGE: u64 = 88;

/// The slot [[pool_slot]] last found for this thread, plus one (`0` = none; RtTls word 12). Only a
/// hint: it is believed only after the page and the slot's owner are read again.
pub const TLS_POOL_SLOT_HINT: u64 = 96;

/// 1-based trap kind (`1..=127`) caught by `@blood_rt_run_job` under native `RtMode.Library`, or
/// `0` when the last job returned normally (RtTls word 19, past `TLS_CANCEL_WAIT` at byte 144 /
/// word 18).
pub const TLS_JOB_TRAP_CODE: u64 = 152;

/// Stashed boxed outcome cell address written directly by `conc_fork` while `TLS_EXPORT_DEPTH != 0`
/// (RtTls word 20). Consumed only when the matching job's `env[0]` and `cell + 16` cancel address
/// match, and restored/cleared on return, nested dispatch, or `_longjmp` unwind.
pub const TLS_PENDING_BOX: u64 = 160;

/// Optional typed drop-thunk code address paired with [[TLS_PENDING_BOX]] (RtTls word 21; `0` for
/// trivial `Result<T, E>` payloads). Runs in [[scope_meta_finish_at]] for DONE-before-trap boxes.
pub const TLS_PENDING_DROP: u64 = 168;

/// Thread-local doubly-linked head of pre-handoff / `DeterministicTasks` / custom-provider
/// `ScopeBoxNode`s owned by this thread while `TLS_EXPORT_DEPTH != 0` (RtTls word 23).
pub const TLS_UNWIND_BOX_HEAD: u64 = 184;

/// Detached worker stack [[WorkerCtx]] address covering the full worker-loop lifetime (RtTls word 24).
pub(crate) const TLS_WORKER_CTX: u64 = 192;

/// Thread-local LIFO stack of post-quiescence cleanup nodes (`[prev, code, env, depth]`) for raw
/// dispatches (`race`/`all`/`par_map`/`par_tiles`) active under `TLS_EXPORT_DEPTH != 0` (RtTls word 25).
pub const TLS_UNWIND_CLEANUP_HEAD: u64 = 200;

/// A pool-created Windows thread's own creation handle (RtTls word 26), kept by
/// [[pool_win_take_start]] before the thread runs anything else and handed to the retired ring as
/// it exits ([[pool_exit_push_self]]): the only handle a reaper waits on, so the unit it carries
/// passes on only once that very thread has exited.
pub(crate) const TLS_WIN_THREAD_HANDLE: u64 = 208;

/// Tagged native `task_id` and outcome `cell` address passed across the [[pool_block_hint]] VM
/// purity barrier when `std.tasks` joins a native `PoolTasks`/`std.rt.OffPoolTasks` task under
/// `DeterministicTasks` or a custom `Tasks` layer (RtTls words 27..28). Cleared on entry before
/// waiting so nested joins and trap unwinds never observe a stale request.
pub const TLS_NATIVE_JOIN_LIVE: u64 = 216;

pub const TLS_NATIVE_JOIN_CELL: u64 = 224;

/// Pending [[std.sys.Poll.Live]] wake cell address passed across the [[pool_block_hint]] VM
/// purity barrier when `std.tasks` fires a cancel hub natively under `DeterministicTasks`
/// (RtTls word 29). Mixed waits also use this word for tagged attach and wake
/// requests. Cleared before dispatch so nested calls cannot replay a request.
pub const TLS_POLL_CANCEL_WAKE: u64 = 232;

/// Top-two-bit scheduler tags carried in `std.tasks.TaskInner.task_id` for native `PoolTasks`
/// and `std.rt.OffPoolTasks` forks (matching `std.tasks.CANCEL_KEY_IS_HUB`'s 62-bit address layout).
/// Untagged (`0`) ids belong to deterministic/VM-fiber or custom `Tasks` layers.
pub const TASK_ID_SCHED_POOL: u64 = 0x4000_0000_0000_0000;

pub const TASK_ID_SCHED_BLOCKING: u64 = 0x8000_0000_0000_0000;

pub const TASK_ID_SCHED_MASK: u64 = 0xC000_0000_0000_0000;

pub const TASK_ID_ADDR_MASK: u64 = 0x3FFF_FFFF_FFFF_FFFF;

pub const RUN_FRAME_PREV: u64 = 0;

pub const RUN_FRAME_SCOPE: u64 = 8;

pub const RUN_FRAME_PAGE: u64 = 16;

pub const RUN_FRAME_SLOT: u64 = 24;

pub const RUN_FRAME_EXEC_DEPTH: u64 = 32;

pub const RUN_FRAME_PREV_HELP: u64 = 40;

pub const RUN_FRAME_PREV_TAG: u64 = 48;

pub const RUN_FRAME_LIVE: u64 = 56;

pub const RUN_FRAME_HEAP_ENV: u64 = 64;

pub const RUN_FRAME_EXPORT_DEPTH: u64 = 72;

pub(crate) const RUN_FRAME_PREV_JOB_ID: u64 = 80;

/// How many stolen jobs deep a thread may run while it waits: its own deque it always drains (only
/// its descendants are there), but a steal can be anyone's job, and an unbounded chain of them
/// grows the stack with every task in flight. Only unrelated helping is bounded: the awaited
/// task or scope's own jobs (its descendants, wherever they wait) run at any depth.
pub const HELP_DEPTH_MAX: u64 = 24;

/// `PoolRunFrame.exec_depth` of a claimed job run past `HELP_DEPTH_MAX` (counted in
/// [[DQ_DEEP_EXEC]] instead of the execution table), so trap unwind gives the count back.
pub(crate) const EXEC_DEPTH_DEEP: u64 = 25;

/// A scope's live word: its children still counted in bits `0..31`, [[LIVE_PLACE_BIT]] (bit 32) while
/// its owner is parked for a `max_concurrency` place, bits `33..39` unused (zero), the first captured
/// child trap kind (`1..=127`, `0` = none) in bits `40..46`, [[LIVE_META_BIT]] (bit 47) when a
/// `ScopeMeta` record is registered in the pool page's open-scope table, and the 16-bit waiter slot tag
/// (`slot + 1`) in bits `48..63` (covering all [[POOL_MAX_SLOTS]] slots). Adding `LIVE_DONE` takes
/// one child off without touching upper bits.
pub const LIVE_COUNT: u64 = 0xFFFF_FFFF;

pub const LIVE_DONE: u64 = 0xFFFF_FFFF_FFFF_FFFF;

pub(crate) const LIVE_TAG_SHIFT: u64 = 48;

pub(crate) const LIVE_TAG_MASK: u64 = 0xFFFF_0000_0000_0000;

pub const LIVE_TRAP_SHIFT: u64 = 40;

pub const LIVE_TRAP_MASK: u64 = 0x0000_7F00_0000_0000;

pub(crate) const LIVE_META_BIT: u64 = 0x0000_8000_0000_0000;

/// Set by a scope's owner around its park for a place ([[pool_wait_place]]) and only then, so a child
/// that ends meanwhile wakes it ([[live_done]]).
pub(crate) const LIVE_PLACE_BIT: u64 = 0x0000_0001_0000_0000;

/// Brief user-space steal/completion scans with bounded pause before parking on `park_u32` (0 `sched_yield`).
pub const SPIN_SCANS: u64 = if cfg!(loom) { 0 } else { 24 };

/// Jobs the global FIFO spill queue (the injector) admits: a full deque or an off-pool fork lands
/// there, and past it the producer runs its fork itself ([[pool_inject_on]]).
pub const QUEUE_SOFT_CAP: u64 = 4096;

/// A carrier past the token target that stays idle this long retires.
pub const CARRIER_IDLE_NS: u64 = 5_000_000_000;

/// External-thread injector ring, on its own 128-byte line past the 64 deques (`POOL_DEQUES_OFF + 64 * 256`), for `PoolTasks` (lazily allocated on first spilled or off-pool `pool_fork`).
pub const INJ_LOCK_OFF: u64 = 17408;

pub const INJ_OWNER_OFF: u64 = 17416;

pub const INJ_RING_OFF: u64 = 17424;

pub const INJ_HEAD_OFF: u64 = 17432;

pub const INJ_TAIL_OFF: u64 = 17440;

/// Number of `JOB_CODE == 0` tombstones currently inside `[INJ_HEAD_OFF, INJ_TAIL_OFF)` (guarded by
/// `INJ_LOCK_OFF`; starts at `0` so synthetic zeroed pages stay compatible).
pub(crate) const INJ_TOMBSTONES_OFF: u64 = 17456;

/// Compactions that moved the ring's tail ([[pool_inj_compact_locked]]), in the free word below
/// `INJ_TOMBSTONES_OFF` (guarded by `INJ_LOCK_OFF`): while the count stands, a ring position names
/// the same entry.
pub(crate) const INJ_COMPACT_GEN_OFF: u64 = 17448;

/// Address of the ring's trailing `u64[INJ_SLOTS]` fork stamps, one block with the ring
/// ([[pool_inject_with]]), or `0` for an unstamped synthetic ring. Read it through
/// [[pool_inj_stamps]] (guarded by `INJ_LOCK_OFF`).
pub(crate) const INJ_STAMPS_OFF: u64 = 17464;

/// The last fork stamp [[pool_inj_stamp_write]] handed out (guarded by `INJ_LOCK_OFF`).
pub(crate) const INJ_SEQ_OFF: u64 = 17472;

/// Waiters parked in [[pool_park_ext_on]] right now (`u32`), isolated on its own 128-byte line
/// (`17792..17920`) between `BLK_WAITERS_OFF` and `POOL_EXEC_LIVES_OFF` so the per-completion read
/// in [[pool_done_wake_filtered]] stays shared while `INJ_LOCK_OFF`, `INJ_HEAD_OFF`, and
/// `INJ_TAIL_OFF` mutate on `17408..17536`. Broadcasts on `INJ_WAIT_WAKE_OFF` while non-zero so
/// neither off-pool nor tag-collided waiters miss wakes.
pub const INJ_EXT_WAITERS_OFF: u64 = 17792;

pub const INJ_WAIT_WAKE_OFF: u64 = 17796;

pub const INJ_SLOTS: u64 = QUEUE_SOFT_CAP;

pub const INJ_MASK: u64 = QUEUE_SOFT_CAP - 1;

/// Per-slot active stolen/injected `PoolJob.live` words (`HELP_DEPTH_MAX` slots per worker, 256-byte
/// stride = two 128-byte lines per worker) for lock-free `scope_unwind_wait` wait-chain checks.
pub const POOL_EXEC_LIVES_OFF: u64 = 17920;

pub const POOL_EXEC_STRIDE: u64 = 256;

/// Nesting count of active claim/execution scopes on caller slot 0 (including speculative steals and tag checks; `0` whenever slot 0 is outside a claim or job),
/// isolated onto its own 128-byte cache line so slot-0 claim/release traffic never invalidates the cold header.
pub const POOL_SLOT0_ACTIVE_OFF: u64 = 34304;

/// The `IoSlot` fairness line (`34432..34560`), on its own 128-byte cache line right past
/// `POOL_SLOT0_ACTIVE_OFF`: three `u64` bitmasks with one bit per slot `0..POOL_SLOTS`. Nothing
/// writes it while no slot binds an `IoSlot`, so the hot read in [[pool_ioslot_should_yield_on]]
/// stays a shared cached load on every core.
pub const POOL_IOSLOT_OFF: u64 = 34432;

/// Slots with a bound `IoSlot` (`POOL_IOSLOT_OFF + 0`).
pub const POOL_IOSLOT_BIND_OFF: u64 = 34432;

/// Bound slots whose `IoSlot` has due I/O or timers (`POOL_IOSLOT_OFF + 8`). Invariant: a `ready`
/// bit is only ever set while the slot's `bind` bit is set ([[pool_ioslot_set_ready_on]]), and
/// clearing `bind` clears it too. Contract for the `IoSlot` that binds a slot: its owner clears
/// `ready` on every turn it takes, and it serializes its own `ready`/`parked` setters with its
/// unbind, so a set never outlives the binding it was meant for. A slot changing hands (a new
/// worker in [[pool_init_slot_on]], a worker exit, a new slot-0 owner in [[pool_slot_on]], or a
/// pool restart) has all three bits cleared.
pub const POOL_IOSLOT_READY_OFF: u64 = 34440;

/// Bound slots currently parked inside their `IoSlot` (`POOL_IOSLOT_OFF + 16`).
pub const POOL_IOSLOT_PARKED_OFF: u64 = 34448;

/// Intrusive open-scope metadata table on the pool page (past `POOL_IOSLOT_OFF + 128 = 34560`,
/// within `POOL_PAGE_BYTES = 49152`): maps `ScopeFrame.live` -> `(cancel_cell, cancel_hub,
/// boxes_head)` so detached-worker traps can wake `CancelToken.wait` and reclaim abandoned outcome
/// boxes. Lock and bucket array sit on distinct 128-byte cache lines (`34560..34688`, `34688..35200`).
pub(crate) const SCOPE_META_LOCK_OFF: u64 = 34560;

pub(crate) const SCOPE_META_OWNER_OFF: u64 = 34568;

pub(crate) const SCOPE_META_BUCKETS_OFF: u64 = 34688;

pub(crate) const SCOPE_META_BUCKETS: u64 = 64;

pub(crate) const SCOPE_META_MASK: u64 = 63;

pub(crate) const SMETA_NEXT: u64 = 0;

pub(crate) const SMETA_LIVE: u64 = 8;

pub(crate) const SMETA_CANCEL: u64 = 16;

pub(crate) const SMETA_HUB: u64 = 24;

pub(crate) const SMETA_BOXES: u64 = 32;

pub(crate) const SMETA_PARENT: u64 = 40;

pub(crate) const SMETA_FLAGS: u64 = 48;

pub(crate) const SMETA_REFS: u64 = 56;

pub(crate) const SMETA_DEPTH: u64 = 64;

pub(crate) const SMETA_BYTES: u64 = 72;

pub(crate) const SMETA_FLAG_SIGNALLED: u64 = 1;

/// Byte offset of the previous-node pointer inside a `ScopeBoxNode`.
pub const BNODE_PREV: u64 = 0;

/// Byte offset of the next-node pointer inside a `ScopeBoxNode`.
pub const BNODE_NEXT: u64 = 8;

pub(crate) const BNODE_FLAGS: u64 = 16;

/// Byte offset of the atomic `cell` word inside a `ScopeBoxNode` (cleared to `0` by `c_box_put`
/// when it drops and frees a cancelled box). Kept distinct from `TASK_BOX_PAYLOAD` (`16`).
pub const BNODE_CELL: u64 = 24;

/// Byte offset of the drop-callback word inside a `ScopeBoxNode`.
pub const BNODE_DROP: u64 = 32;

/// Byte offset of the export depth word inside a TLS-owned `ScopeBoxNode`.
/// Bit 63 ([[BNODE_DEPTH_HANDOFF_BIT]]) marks normal return from `Tasks.fork` (post-handoff);
/// bit 62 ([[BNODE_DEPTH_CANCELLED_BIT]]) marks `Task.cancel` before touching `cell`;
/// bit 61 ([[BNODE_DEPTH_QUIESCED_BIT]]) marks an owning native scope quiesced in unwind Pass 2.
pub const BNODE_DEPTH: u64 = 40;

/// Set on `BNODE_DEPTH` once `Tasks.fork` returns normally leaving the node TLS-owned.
pub const BNODE_DEPTH_HANDOFF_BIT: u64 = 0x8000_0000_0000_0000;

/// Set on `BNODE_DEPTH` by `Task.cancel` before adding `TASK_BOX_CANCELLED` on a TLS-owned box.
pub const BNODE_DEPTH_CANCELLED_BIT: u64 = 0x4000_0000_0000_0000;

pub(crate) const BNODE_DEPTH_QUIESCED_BIT: u64 = 0x2000_0000_0000_0000;

pub(crate) const BNODE_DEPTH_MASK: u64 = 0x1FFF_FFFF_FFFF_FFFF;

/// Byte offset of the owning scope's `cancel_cell` address inside a TLS-owned `ScopeBoxNode`.
pub const BNODE_CANCEL: u64 = 48;

/// Byte size of a `ScopeBoxNode` allocated on the host heap for exported outcome-box tracking.
pub const BNODE_BYTES: u64 = 56;

/// Byte offset of the previous-node pointer inside a `CleanupNode`.
pub const CNODE_PREV: u64 = 0;

/// Byte offset of the cleanup-code pointer inside a `CleanupNode`.
pub const CNODE_CODE: u64 = 8;

/// Byte offset of the cleanup-environment pointer inside a `CleanupNode`.
pub const CNODE_ENV: u64 = 16;

/// Byte offset of the export-depth word inside a `CleanupNode`.
pub const CNODE_DEPTH: u64 = 24;

pub(crate) const WCTX_PAGE: u64 = 0;

pub(crate) const WCTX_SLOT: u64 = 8;

pub(crate) const WCTX_ME: u64 = 16;

pub(crate) const WCTX_SAN: u64 = 24;

pub(crate) const WCTX_EXIT: u64 = 32;

pub(crate) const WCTX_CONSEC: u64 = 40;

pub(crate) const WCTX_LIVE: u64 = 48;

pub(crate) const WCTX_HEAP: u64 = 56;

pub(crate) const WCTX_IS_BLK: u64 = 64;

pub(crate) const WCTX_EXEC_D: u64 = 72;

pub(crate) const WCTX_PREV_HELP: u64 = 80;

pub(crate) const WCTX_FRAME: u64 = 88;

pub(crate) const WCTX_PROF: u64 = 96;

pub(crate) const WCTX_TRAP: u64 = 104;

pub(crate) const WCTX_IDLE: u64 = 112;

pub(crate) const WCTX_GEN: u64 = 120;

/// `1` once the worker has retired with a shared-budget unit still charged to it: released by
/// [[pool_thread_exit_hook]] only after the OS thread exits.
pub(crate) const WCTX_OWES: u64 = 128;

pub(crate) const WORKER_MAX_CONSEC_TRAPS: u64 = 16;

pub(crate) const BNODE_FLAG_ACTIVE: u64 = 0;

pub(crate) const BNODE_FLAG_CANCELLED: u64 = 1;

/// Set by [[scope_meta_cancel_boxes]] only when it won the `DONE -> DONE | CANCELLED` transition:
/// transfers sole ownership of the completed `Result<T, E>` payload to [[scope_meta_finish_at]].
pub(crate) const BNODE_FLAG_DROP_OWNED: u64 = 2;

pub(crate) const TASK_BOX_DONE_MARK: u64 = 1;

pub(crate) const TASK_BOX_CANCELLED_MARK: u64 = 2;

/// Bit 2 of a boxed outcome cell's state word: set once via `CAS(0 -> 4)` on the first child
/// trap while holding `SCOPE_META_LOCK`, before waking `CancelToken.wait`. Tells `c_box_put` to
/// drop the typed `Result<T, E>` immediately while leaving `cell` allocated for
/// [[scope_meta_finish_at]] so a concurrent `pool_wait`/`blocking_wait` never observes a UAF.
pub const TASK_BOX_TRAPPED_MARK: u64 = 4;

/// Bit 3 of a boxed outcome cell's state word: mirrors `std.tasks.TASK_BOX_INTERRUPTED`. Published
/// when a job terminates by interruption without initializing the payload; mutually exclusive with
/// [[TASK_BOX_DONE_MARK]] and additive with [[TASK_BOX_CANCELLED_MARK]] and
/// [[TASK_BOX_TRAPPED_MARK]].
pub(crate) const TASK_BOX_INTERRUPTED_MARK: u64 = 8;

pub(crate) const TASK_BOX_TERMINAL_MASK: u64 = TASK_BOX_DONE_MARK | TASK_BOX_INTERRUPTED_MARK;

#[inline]
pub(crate) fn pool_arena_cap_get() -> u64 {
    ((os::tls_get(TLS_FLAGS) & POOL_ARENA_CAP_MASK) >> POOL_ARENA_CAP_SHIFT) << 6u64
}

#[inline]
pub(crate) fn pool_arena_cap_set(cap: u64) {
    let enc: u64 = if cap >= ARENA_TAIL_BYTES && (cap & 63) == 0 && (cap >> 6u64) <= 0x1FF_FFFF {
        (cap >> 6u64) << POOL_ARENA_CAP_SHIFT
    } else {
        0
    };
    os::tls_set(
        TLS_FLAGS,
        (os::tls_get(TLS_FLAGS) & (POOL_ARENA_CAP_MASK ^ 0xFFFF_FFFF_FFFF_FFFF)) | enc,
    );
}

/// Fallible [[worker_enter_with]]: returns `false` with `STATE_ARENA_BASE == 0` on allocation
/// failure instead of trapping outside a guarded `@blood_rt_run_job` boundary.
pub(crate) fn worker_try_enter_with(cap: u64) -> bool {
    let base = os::arena_block_new(cap);
    if base == 0 && cap >= ARENA_TAIL_BYTES {
        os::rt_state_set(STATE_ARENA_BASE, 0);
        os::rt_state_set(STATE_ARENA_WM, 0);
        return false;
    }
    os::rt_state_set(STATE_ARENA_BASE, base);
    os::rt_state_set(STATE_ARENA_WM, 0);
    true
}

/// Fallible [[worker_enter_pool]] for persistent pool workers with arena capacity `cap`.
pub(crate) fn worker_try_enter_pool(cap: u64) -> bool {
    let base: u64 = os::rt_state_get(STATE_ARENA_BASE);
    if base != 0 && cap >= ARENA_TAIL_BYTES && pool_arena_cap_get() == cap {
        os::rt_state_set(STATE_ARENA_WM, 0);
        return true;
    }
    if base != 0 {
        os::rt_state_set(STATE_ARENA_BASE, 0);
        pool_arena_cap_set(0);
        os::arena_block_free(base);
    }
    let ok: bool = worker_try_enter_with(cap);
    pool_arena_cap_set(if ok && os::rt_state_get(STATE_ARENA_BASE) != 0 {
        cap
    } else {
        0
    });
    ok
}

/// Fallible [[worker_enter]] for an explicit arena capacity `cap`.
pub(crate) fn worker_try_enter_cap(cap: u64) -> bool {
    if (os::tls_get(TLS_FLAGS) & POOL_WORKER_BIT) != 0 {
        worker_try_enter_pool(cap)
    } else {
        os::tsys_thread_init();
        worker_try_enter_with(cap)
    }
}

/// Fallible [[worker_enter]] using `STATE_ARENA_CAP`.
pub(crate) fn worker_try_enter() -> bool {
    worker_try_enter_cap(os::rt_state_get(STATE_ARENA_CAP))
}

/// [[worker_enter]] for a persistent pool worker with arena capacity `cap`: reuses the cached block
/// only when its recorded capacity matches `cap`, otherwise frees the old block and allocates a
/// fresh one so a grown or changed `STATE_ARENA_CAP` never reuses a too-small block.
pub(crate) fn worker_enter_pool(cap: u64, site: u64) {
    if !worker_try_enter_pool(cap) {
        os::trap(TRAP_ARENA_OUT_OF_MEMORY, 0);
    }
}

/// The worker's block comes from [[arena_block_new]], its chain tail zeroed: the host may hand back
/// the very block an exited worker tagged as its own, the head since overwritten by its bookkeeping.
pub fn worker_enter(site: u64) {
    if !worker_try_enter() {
        os::trap(TRAP_ARENA_OUT_OF_MEMORY, 0);
    }
}

/// [[worker_enter]] for a `cap`-byte arena: a program with no arena (`cap < ARENA_TAIL_BYTES`)
/// runs its workers with no block.
pub(crate) fn worker_enter_with(cap: u64, site: u64) {
    if !worker_try_enter_with(cap) {
        os::trap(TRAP_ARENA_OUT_OF_MEMORY, 0);
    }
}

/// Releases a worker's cached slabs (`buf_flush` -> `slab_abandon_all`), `%BufCacheExt`, and arena block.
pub(crate) fn worker_teardown(flush: bool) {
    if flush {
        os::buf_flush();
    } else if os::rt_prof_active() {
        os::rt_prof_flush_thread(true);
    }
    os::arena_release();
    let base = os::rt_state_get(STATE_ARENA_BASE);
    os::rt_state_set(STATE_ARENA_BASE, 0);
    os::rt_state_set(STATE_ARENA_WM, 0);
    if (os::tls_get(TLS_FLAGS) & POOL_WORKER_BIT) != 0 {
        pool_arena_cap_set(0);
    }
    if base != 0 {
        os::arena_block_free(base);
    }
}

/// Number of isolated teardown steps in [[worker_release_step]].
pub(crate) const WORKER_RELEASE_STEPS: u64 = 3;

/// Step `step` (`0..WORKER_RELEASE_STEPS`) of releasing a non-pool OS thread's runtime state.
/// Callers run each step inside its own `JobSys.run` trap boundary so a trap in one does not skip
/// the rest: `0` flushes caches and releases the arena, `1` releases an arena left behind by a
/// trapped flush, and `2` releases the lockdep slot when active.
pub(crate) fn worker_release_step(step: u64) {
    if step == 0 {
        worker_teardown(true);
    } else if step == 1 {
        if os::rt_state_get(STATE_ARENA_BASE) != 0 {
            worker_teardown(false);
        }
    } else if os::lockdep_active_tls() {
        os::lockdep_thread_exit();
    }
}

/// Called after running the typed arena drops. They can refill the cache, so flush it last.
/// Persistent pool workers on a plain run flush thread-local `rt_buf` free lists back into their
/// slabs, abandon `SLAB_FULL` slabs and trim kept slabs to `SLAB_KEEP_WORKER` (512 KiB) while
/// keeping `SLAB_CUR` and `%BufCacheExt` hot across waves.
pub fn worker_exit(flush: bool) {
    worker_exit_keep(flush, SLAB_KEEP_WORKER);
}

/// [[worker_exit]] trimming kept slabs directly to `keep_max` in one pass on persistent workers.
pub(crate) fn worker_exit_keep(flush: bool, keep_max: u64) {
    if (os::tls_get(TLS_FLAGS) & POOL_WORKER_BIT) != 0
        && (os::rt_sanitize_flags() & CACHE_SAN_ACTIVE) == 0
    {
        os::arena_release();
        os::rt_state_set(STATE_ARENA_WM, 0);
        if flush {
            let table: u64 = os::tls_get(TLS_BUF_EXT);
            for k in 0u64..BUF_CACHE_CLASSES {
                os::buf_flush_class(k, table, false);
            }
            if table >= 8 {
                os::slab_trim_pool(table, keep_max);
            }
        }
        return;
    }
    worker_teardown(flush);
}

/// A `cpu_set_t` as Linux sizes it: `CPU_SETSIZE` bits, 1024 CPUs.
pub const CPU_SET_BYTES: u64 = 128;

/// Zeroes `addr` only on the heap-fallback path (after the caller recorded it for rollback).
pub(crate) fn pool_ring_zero_if_fallback(addr: Ring, bytes: u64) {
    if !addr.is_none() && (os::steps() != 0) {
        for wi in 0u64..(bytes >> 3u64) {
            pool_st(addr.word((wi << 3u64)), 0);
        }
    }
}

pub(crate) fn pool_page() -> Page {
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let have: Page =
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) };
    if !have.is_none() {
        return have;
    }
    let got: Page = {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        unsafe { Page::at(os::os_map(POOL_PAGE_BYTES)) }
    };
    if got.is_none() || got.is_none() {
        return Page::NONE;
    }
    // A mapped page is real from birth ([[pool_page_is_real]]), whoever maps it (a `std.rt.OffPoolTasks`
    // fork or [[pool_width]] alike): its retired threads are joined before their units come back.
    // [[pool_start]] stamps a fresh identity again.
    let g0: u64 = u64_add_wrap(
        os::root(ROOT_UNIQUE_ID).fetch_add(1, rt::sync::Ordering::Relaxed),
        1,
    );
    got.w64(POOL_PAGE_GEN_OFF)
        .store(if g0 == 0 { 1 } else { g0 }, rt::sync::Ordering::Release);
    got.w64(POOL_HOOK_OFF)
        .store(os::pool_hook_addr(), rt::sync::Ordering::Release);
    let (old, won): (u64, bool) = os::root(ROOT_POOL_PAGE).compare_exchange(
        0,
        got.addr(),
        rt::sync::Ordering::AcqRel,
        rt::sync::Ordering::Acquire,
    );
    if won {
        got
    } else {
        {
            let _ = os::os_unmap(got.addr(), POOL_PAGE_BYTES);
        }
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        unsafe { Page::at(old) }
    }
}

/// The pool page's word at `off`. Every caller runs once [[pool_start]] or [[blocking_fork]] has the
/// page; one that finds none (a job's end on a host that refused even that) traps out of memory.
#[inline]
pub(crate) fn pool_at(off: u64) -> Word {
    let page: Page = pool_page();
    if page.is_none() {
        os::trap(TRAP_ARENA_OUT_OF_MEMORY, 0);
    }
    page.word(off)
}

/// The pool's state (`POOL_IDLE` while no page is mapped), never mapping one: what a reader that only
/// asks whether threads may exist reads.
pub fn pool_state() -> u32 {
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let page: Page =
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) };
    if page.is_none() {
        POOL_IDLE
    } else {
        page.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire)
    }
}

pub(crate) fn pool_ld(addr: Word) -> u64 {
    addr.r64().load(rt::sync::Ordering::Relaxed)
}

pub(crate) fn pool_st(addr: Word, val: u64) {
    addr.r64().store(val, rt::sync::Ordering::Relaxed);
}

/// Number of contiguous 64-slot chunks backed on `page` (`1..=POOL_MAX_CHUNKS`).
#[inline]
pub(crate) fn pool_chunk_count(page: Page) -> u64 {
    let n: u64 = page
        .w64(POOL_CHUNKS_ACTIVE_OFF)
        .load(rt::sync::Ordering::Acquire);
    if n <= 1 {
        1
    } else if n > POOL_MAX_CHUNKS {
        POOL_MAX_CHUNKS
    } else {
        n
    }
}

/// Total slot capacity backed by allocated chunks on `page` (`64..=POOL_MAX_SLOTS`).
#[inline]
pub(crate) fn pool_alloc_slots(page: Page) -> u64 {
    pool_chunk_count(page) << 6u64
}

/// Base address of overflow chunk `ci` (`1 <= ci < POOL_MAX_CHUNKS`), or `0` if unallocated.
#[inline]
pub(crate) fn pool_chunk_at(page: Page, ci: u64) -> Chunk {
    if ci == 0 || ci >= POOL_MAX_CHUNKS {
        return Chunk::NONE;
    }
    // SAFETY: the word holds only what `pool_chunk_map_commit` mapped, or 0, and a chunk is never given back.
    unsafe {
        Chunk::at(
            page.w64(POOL_CHUNKS_OFF.wrapping_add((ci << 3u64)))
                .load(rt::sync::Ordering::Acquire),
        )
    }
}

/// Whether `slot` is below [[POOL_MAX_SLOTS]] and its backing chunk is already allocated on `page`.
#[inline]
pub(crate) fn pool_slot_chunk_ready(page: Page, slot: u64) -> bool {
    slot < POOL_SLOTS || (slot < POOL_MAX_SLOTS && !pool_chunk_at(page, slot >> 6u64).is_none())
}

/// `@cold` step-uncounted frame (registered in `compiler.unit_name_is_step_uncounted` alongside
/// [[pool_publish_slot_on]] and [[pool_claim_hole_slot]]) that maps one OS-zeroed, page-aligned
/// (`>= 4096 B`, divisible by 128 B) overflow chunk for `ci` and commits it to
/// `POOL_CHUNKS_OFF[ci]` (`Release`) and `POOL_CHUNKS_ACTIVE_OFF` (`SeqCst`). Calls direct OS map
/// syscalls and atomic intrinsics only (zero loops, zero counted helpers, zero rollback window), so
/// a recoverable step-budget trap can never leak an unpublished chunk or be swallowed as `false`.
/// Caller must hold `POOL_SPAWN_LOCK_OFF`. Kept `pub` inside realm-gated `std.rt` solely so
/// `public_symbol("std.rt.pool_chunk_map_commit")` matches in `unit_name_is_step_uncounted`.
#[cold]
pub fn pool_chunk_map_commit(page: Page, ci: u64) -> bool {
    if page.is_none() || ci == 0 || ci >= POOL_MAX_CHUNKS {
        return false;
    }
    if page
        .w64(POOL_CHUNKS_OFF.wrapping_add((ci << 3u64)))
        .load(rt::sync::Ordering::Acquire)
        == 0
    {
        let raw: u64 = { os::os_map(POOL_CHUNK_BYTES) };
        if raw == 0 || raw == 0xFFFF_FFFF_FFFF_FFFF {
            return false;
        }
        page.w64(POOL_CHUNKS_OFF.wrapping_add((ci << 3u64)))
            .store(raw, rt::sync::Ordering::Release);
    }
    if ci.wrapping_add(1)
        > page
            .w64(POOL_CHUNKS_ACTIVE_OFF)
            .load(rt::sync::Ordering::Acquire)
    {
        page.w64(POOL_CHUNKS_ACTIVE_OFF)
            .store(ci.wrapping_add(1), rt::sync::Ordering::SeqCst);
    }
    true
}

/// Ensures OS-zeroed, page-aligned overflow chunks up through `slot >> 6` are mapped and published
/// under `POOL_SPAWN_LOCK_OFF` via the step-uncounted [[pool_chunk_map_commit]] boundary. Chunks
/// live for the lifetime of `page` (matching [[pool_page]]). Returns `false` only on invalid
/// slot/page, WASM, or genuine OS mapping refusal.
#[cold]
pub(crate) fn pool_chunk_ensure_locked(page: Page, slot: u64) -> bool {
    if slot < POOL_SLOTS {
        return true;
    }
    if page.is_none() || slot >= POOL_MAX_SLOTS {
        return false;
    }
    let target_ci: u64 = slot >> 6u64;
    let cur_n: u64 = pool_chunk_count(page);
    if target_ci < cur_n && !pool_chunk_at(page, target_ci).is_none() {
        return true;
    }
    for c in 1u64..(target_ci + 1) {
        if (pool_chunk_at(page, c).is_none() || c + 1 > cur_n) && !pool_chunk_map_commit(page, c) {
            return false;
        }
    }
    true
}

#[inline]
pub(crate) fn page_deque_at(page: Page, slot: u64) -> Dq {
    if slot < POOL_SLOTS {
        Dq::within(page.part(
            POOL_DEQUES_OFF.wrapping_add(slot.wrapping_mul(DQ_BYTES)),
            Dq::BYTES,
        ))
    } else {
        Dq::within(pool_chunk_at(page, slot >> 6u64).part(
            CH_DEQUES_OFF.wrapping_add((slot & 63).wrapping_mul(DQ_BYTES)),
            Dq::BYTES,
        ))
    }
}

#[inline]
pub(crate) fn page_exec_live_at(page: Page, slot: u64, depth: u64) -> Word {
    if slot < POOL_SLOTS {
        page.word(
            POOL_EXEC_LIVES_OFF
                .wrapping_add(slot.wrapping_mul(POOL_EXEC_STRIDE))
                .wrapping_add((depth << 3u64)),
        )
    } else {
        pool_chunk_at(page, slot >> 6u64).word(
            CH_EXEC_LIVES_OFF
                .wrapping_add((slot & 63).wrapping_mul(POOL_EXEC_STRIDE))
                .wrapping_add((depth << 3u64)),
        )
    }
}

#[inline]
pub(crate) fn page_tid_at(page: Page, slot: u64) -> Word {
    if slot < POOL_SLOTS {
        page.word(POOL_TIDS_OFF.wrapping_add((slot << 3u64)))
    } else {
        pool_chunk_at(page, slot >> 6u64).word(CH_TIDS_OFF.wrapping_add(((slot & 63) << 3u64)))
    }
}

#[inline]
pub(crate) fn page_mask_word_at(page: Page, off0: u64, ch_off: u64, ci: u64) -> Word {
    if ci == 0 {
        page.word(off0)
    } else {
        let ch: Chunk = pool_chunk_at(page, ci);
        if ch.is_none() {
            Word::NONE
        } else {
            ch.word(ch_off)
        }
    }
}

#[inline]
pub(crate) fn pool_slot_mark_bit(page: Page, off0: u64, ch_off: u64, slot: u64, on: bool) -> bool {
    if slot < POOL_SLOTS {
        pool_mark_bit(page.word(off0), slot, on)
    } else if slot >= POOL_MAX_SLOTS {
        false
    } else {
        let a: u64 = page_mask_word_at(page, off0, ch_off, slot >> 6u64).addr();
        if a == 0 {
            false
        } else {
            // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
            pool_mark_bit(unsafe { Word::at(a) }, slot & 63, on)
        }
    }
}

#[inline]
pub(crate) fn pool_chunk_detached_mask(ci: u64, limit: u64) -> u64 {
    let base: u64 = ci << 6u64;
    if limit <= base {
        return 0;
    }
    let rem: u64 = limit.wrapping_sub(base);
    let m: u64 = if rem >= POOL_SLOTS {
        0xFFFF_FFFF_FFFF_FFFF
    } else {
        1u64.wrapping_shl(rem as u32).wrapping_sub(1)
    };
    if ci == 0 {
        m & 0xFFFF_FFFF_FFFF_FFFE
    } else {
        m
    }
}

#[inline]
pub(crate) fn pool_chunk_skip_mask(ci: u64, mask: u64, skip_slot: u64) -> u64 {
    if skip_slot < POOL_MAX_SLOTS && (skip_slot >> 6u64) == ci {
        mask & ((1u64 << (skip_slot & 63)) ^ 0xFFFF_FFFF_FFFF_FFFF)
    } else {
        mask
    }
}

pub(crate) fn pool_yield() {
    {
        let _ = os::tsys_yield_now();
    }
}

/// A job read out of its slot, every word atomically: the slot may be refilled once it is claimed.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PoolJob {
    pub code: u64,
    pub live: u64,
    pub pay: u64,
    pub tag: u32,
    pub migrated: bool,
    pub e0: u64,
    pub e1: u64,
    pub e2: u64,
    pub e3: u64,
    pub e4: u64,
}

/// This thread's raw [[TLS_JOB_ID]] word, saved in `prev_job_id` before a [[PoolRunFrame]] is
/// linked and [[job_id_enter]] replaces it, so a trap at any later point restores it.
#[inline(always)]
pub(crate) fn job_id_word() -> u64 {
    os::tls_get(TLS_JOB_ID)
}

/// Per-lock bits inside [[TLS_FLAG_UNWIND_LOCKS_MASK]] matching the four runtime locks inspected
/// by [[unwind_recover_self_locks]].
pub(crate) const UNWIND_LOCK_SPAWN: u64 = 1u64 << TLS_FLAG_UNWIND_LOCKS_SHIFT;

pub(crate) const UNWIND_LOCK_INJ: u64 = 2u64 << TLS_FLAG_UNWIND_LOCKS_SHIFT;

pub(crate) const UNWIND_LOCK_SCOPE_META: u64 = 4u64 << TLS_FLAG_UNWIND_LOCKS_SHIFT;

pub(crate) const UNWIND_LOCK_BLK: u64 = 8u64 << TLS_FLAG_UNWIND_LOCKS_SHIFT;

/// Byte size of the host-allocated Windows thread start record (`[arg, handle]`).
pub(crate) const WIN_START_RECORD_BYTES: u64 = 16;

#[inline]
pub(crate) fn unwind_self_lock_mask(page: Page) -> u64 {
    let l0: u32 = page
        .w32(POOL_SPAWN_LOCK_OFF)
        .load(rt::sync::Ordering::Relaxed);
    let l1: u32 = page.w32(INJ_LOCK_OFF).load(rt::sync::Ordering::Relaxed);
    let l2: u32 = page
        .w32(SCOPE_META_LOCK_OFF)
        .load(rt::sync::Ordering::Relaxed);
    let l3: u32 = page.w32(BLK_LOCK_OFF).load(rt::sync::Ordering::Relaxed);
    if (l0 | l1 | l2 | l3) == 0 {
        return 0;
    }
    let tid: u64 = os::pool_tid();
    let mut mask: u64 = 0;
    if l0 != 0
        && unwind_self_holds(
            page.word(POOL_SPAWN_LOCK_OFF),
            page.word(POOL_SPAWN_OWNER_OFF),
            tid,
        )
    {
        mask = mask | UNWIND_LOCK_SPAWN;
    }
    if l1 != 0 && unwind_self_holds(page.word(INJ_LOCK_OFF), page.word(INJ_OWNER_OFF), tid) {
        mask = mask | UNWIND_LOCK_INJ;
    }
    if l2 != 0
        && unwind_self_holds(
            page.word(SCOPE_META_LOCK_OFF),
            page.word(SCOPE_META_OWNER_OFF),
            tid,
        )
    {
        mask = mask | UNWIND_LOCK_SCOPE_META;
    }
    if l3 != 0 && unwind_self_holds(page.word(BLK_LOCK_OFF), page.word(BLK_OWNER_OFF), tid) {
        mask = mask | UNWIND_LOCK_BLK;
    }
    mask
}

/// Runs `JobSys.run` with `add_mask` merged into [[TLS_FLAG_UNWIND_LOCKS_MASK]] immediately around
/// the call and restores `prev_mask` on return (including after a caught trap). Kept `@cold` with
/// no intervening helper calls; registered in `compiler.unit_name_is_step_uncounted` so it runs
/// without step checks under `StepCount.Shared` / `StepCount.Own`. Assumes the callee does not
/// unlock and re-acquire a runtime lock owned by the enclosing frame.
#[cold]
pub fn rt_try_run_masked(code: u64, at: u64, add_mask: u64, prev_mask: u64) {
    let tls: Tls = Tls::here();
    // Direct intrinsics avoid counted helper calls around `JobSys.run`; bits 34..37 never touch bit 32.
    tls.w64(TLS_FLAGS).set(tls.w64(TLS_FLAGS).get() | add_mask);
    // SAFETY: the code came from `os::parts` together with an environment of this kind, and the environment is there until the call returns.
    unsafe { os::job_run(code, at) };
    let cur_flags: u64 = tls.w64(TLS_FLAGS).get();
    tls.w64(TLS_FLAGS)
        .set((cur_flags & (TLS_FLAG_UNWIND_LOCKS_MASK ^ 0xFFFF_FFFF_FFFF_FFFF)) | prev_mask);
}

/// Runs `(code, env)` inside `JobSys.run`'s per-job trap firewall with `TLS_PENDING_BOX`,
/// `TLS_PENDING_DROP`, and `TLS_JOB_TRAP_CODE` cleared, then clears `TLS_JOB_TRAP_CODE`, restores
/// the caller's pending box/drop words, and returns the caught 1-based trap kind (`0` on normal
/// return). Unlike [[rt_try_run]], does not snapshot outer pool locks or restore `PROF_TLS_ACTIVE`;
/// intended for step-uncounted worker-lifecycle frames.
///
/// Registered in `compiler.unit_name_is_step_uncounted`: calls only intrinsics and `JobSys.run`.
#[cold]
pub fn rt_job_run_uncounted(code: u64, env: u64) -> u32 {
    let tls = Tls::here();
    let prev_box = tls.w64(TLS_PENDING_BOX).get();
    let prev_drop = tls.w64(TLS_PENDING_DROP).get();
    tls.w64(TLS_JOB_TRAP_CODE).set(0);
    tls.w64(TLS_PENDING_BOX).set(0);
    tls.w64(TLS_PENDING_DROP).set(0);
    // SAFETY: the code came from `os::parts` together with an environment of this kind, and the environment is there until the call returns.
    unsafe { os::job_run(code, env) };
    let trap = (tls.w64(TLS_JOB_TRAP_CODE).get() & 0x7F) as u32;
    tls.w64(TLS_JOB_TRAP_CODE).set(0);
    tls.w64(TLS_PENDING_BOX).set(prev_box);
    tls.w64(TLS_PENDING_DROP).set(prev_drop);
    trap
}

/// Runs a `rt_job_parts_fn` packet `(code, env, pay)` inside `JobSys.run`'s per-job trap firewall
/// (a direct call outside native `RtMode.Library`) and returns any caught 1-based trap kind (`0`
/// on normal return). Takes pre-split `u64`s so callers in any `@overflow` mode pass closures via
/// `rt_job_parts_fn` directly without block expansion. Records any runtime pool/injector/scope-meta/
/// blocking locks already held by this thread on `ROOT_POOL_PAGE` in [[TLS_FLAG_UNWIND_LOCKS_MASK]]
/// so nested [[unwind_recover_self_locks]] leaves them for their enclosing unlock.
#[inline]
pub(crate) fn rt_try_run(parts: (u64, u64, u64)) -> u8 {
    let at: u64 = if parts.2 == 0 { 0 } else { parts.1 };
    let prev_pb: u64 = os::tls_get(TLS_PENDING_BOX);
    let prev_pd: u64 = os::tls_get(TLS_PENDING_DROP);
    let page0: Page = {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) }
    };
    let entry_flags = os::tls_get(TLS_FLAGS);
    let prev_mask = entry_flags & TLS_FLAG_UNWIND_LOCKS_MASK;
    let prev_prof = { entry_flags & PROF_TLS_ACTIVE };
    let outer_mask = if !page0.is_none() {
        unwind_self_lock_mask(page0)
    } else {
        0
    };
    let added_mask = outer_mask & (prev_mask ^ TLS_FLAG_UNWIND_LOCKS_MASK);
    os::tls_set(TLS_PENDING_BOX, 0);
    os::tls_set(TLS_PENDING_DROP, 0);
    if added_mask != 0 {
        rt_try_run_masked(parts.0, at, added_mask, prev_mask);
    } else {
        // SAFETY: the code came from `os::parts` together with an environment of this kind, and the environment is there until the call returns.
        unsafe { os::job_run(parts.0, at) };
    }
    let trap = tls_take_job_trap();
    if trap != 0 {
        if prev_prof != 0 {
            os::tls_set(TLS_FLAGS, os::tls_get(TLS_FLAGS) | PROF_TLS_ACTIVE);
        } else {
            os::tls_clear_reent_flags(PROF_TLS_ACTIVE);
        }
    }
    os::tls_set(TLS_PENDING_BOX, prev_pb);
    os::tls_set(TLS_PENDING_DROP, prev_pd);
    trap
}

#[inline]
pub(crate) fn worker_ctx_claim(
    ctx: Ctx,
    live: u64,
    heap: u64,
    is_blk: u64,
    exec_d: u64,
    prev_help: u64,
) {
    ctx.w64(WCTX_LIVE).set(live);
    ctx.w64(WCTX_HEAP).set(heap);
    ctx.w64(WCTX_IS_BLK).set(is_blk);
    ctx.w64(WCTX_EXEC_D).set(exec_d);
    ctx.w64(WCTX_PREV_HELP).set(prev_help);
    ctx.w64(WCTX_FRAME).set(0);
    ctx.w64(WCTX_PROF).set(0);
    ctx.w64(WCTX_TRAP).set(0);
}

#[inline]
pub(crate) fn job_pack_pay_migrated(pay: u64, tag: u32, migrated: bool) -> u64 {
    (pay & JOB_PAY_BYTES_MASK)
        | (if migrated { JOB_PAY_MIGRATED_BIT } else { 0 })
        | ((tag as u64) << 32u64)
}

#[inline]
pub(crate) fn job_pack_pay(pay: u64, tag: u32) -> u64 {
    job_pack_pay_migrated(pay, tag, false)
}

#[inline]
pub(crate) fn job_pay_bytes(raw: u64) -> u64 {
    raw & JOB_PAY_BYTES_MASK
}

#[inline]
pub(crate) fn job_pay_tag(raw: u64) -> u32 {
    (raw >> 32u64) as u32
}

#[inline]
pub(crate) fn tid_foreign_tag(tid: u64) -> u32 {
    let h: u64 = (tid ^ (tid >> 32u64)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let top: u32 = (h >> 32u64) as u32;
    if top < 2 { 2 } else { top }
}

#[inline]
pub(crate) fn current_root_tag(page: Page) -> u32 {
    let cur: u64 = os::tls_get(TLS_POOL_ROOT_TAG);
    if cur != 0 {
        return cur as u32;
    }
    let me_tid: u64 = os::pool_tid();
    if (os::tls_get(TLS_FLAGS) & BLK_WORKER_BIT) != 0 {
        return tid_foreign_tag(me_tid);
    }
    let s0_tid: u64 = if !page.is_none() {
        page.w64(POOL_TIDS_OFF).load(rt::sync::Ordering::Acquire)
    } else {
        0
    };
    if s0_tid != 0 && me_tid == s0_tid {
        JOB_ROOT_SLOT0_TAG
    } else {
        tid_foreign_tag(me_tid)
    }
}

/// Reads a 64-byte job slot, loading only the inline environment words covered by `pay` (or `e0`
/// alone when `pay > JOB_INLINE` carries a heap-spill pointer) so unused tail words stay `0`.
/// Loads `e0..e4` via `std.rt.atomic_load_at<u64>` directly instead of `pool_ld` (matching
/// [[pool_copy_inline_env]]) so even unfrozen padding bytes inside `pay` (e.g. from older seeds
/// or direct trusted callers) never cross a non-intrinsic `noundef i64` return boundary.
pub(crate) fn pool_read(s: Slot) -> PoolJob {
    let raw_pay: u64 = pool_ld(s.word(JOB_PAY));
    let pay: u64 = job_pay_bytes(raw_pay);
    let inline: bool = pay <= JOB_INLINE;
    PoolJob {
        code: pool_ld(s.word(JOB_CODE)),
        live: pool_ld(s.word(JOB_LIVE)),
        pay,
        tag: job_pay_tag(raw_pay),
        migrated: (raw_pay & JOB_PAY_MIGRATED_BIT) != 0,
        e0: if pay > 0 {
            s.w64(JOB_ENV).load(rt::sync::Ordering::Relaxed)
        } else {
            0
        },
        e1: if inline && pay > 8 {
            s.w64(JOB_ENV + 8).load(rt::sync::Ordering::Relaxed)
        } else {
            0
        },
        e2: if inline && pay > 16 {
            s.w64(JOB_ENV + 16).load(rt::sync::Ordering::Relaxed)
        } else {
            0
        },
        e3: if inline && pay > 24 {
            s.w64(JOB_ENV + 24).load(rt::sync::Ordering::Relaxed)
        } else {
            0
        },
        e4: if inline && pay > 32 {
            s.w64(JOB_ENV + 32).load(rt::sync::Ordering::Relaxed)
        } else {
            0
        },
    }
}

/// Live carrier-slot ceiling (including slot 0) on `page`: `POOL_WIDTH_OFF` minus permanently
/// dead detached slots, or `1` when `page` is null or cannot populate a detached carrier.
pub(crate) fn pool_carrier_limit_on(page: Page) -> u64 {
    if page.is_none() || !pool_has_worker_capacity_on(page) {
        return 1;
    }
    let w: u64 = page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire);
    if w <= 1 {
        return 1;
    }
    let cw: u64 = if w > POOL_MAX_SLOTS {
        POOL_MAX_SLOTS
    } else {
        w
    };
    let live_cap: u64 = sub_sat_u64(cw, pool_dead_count_on(page, cw));
    if live_cap <= 1 { 1 } else { live_cap }
}

/// Actual live carrier-slot ceiling (including slot 0) of the initialized root pool, starting it
/// on first use. Never recomputes a fresh host probe that could exceed a frozen or failed pool;
/// returns `1` when initialization failed or no detached carrier can run.
pub fn pool_carrier_limit() -> u64 {
    if !pool_running() {
        let _ = pool_start();
    }
    if !pool_running() {
        return 1;
    }
    // SAFETY: both names are for the same words, and the second record is not larger.
    pool_carrier_limit_on(unsafe { Page::at(pool_at(0).addr()) })
}

/// Effective runnable-token target on running `page`, clamped by live (non-dead) carrier capacity.
pub(crate) fn pool_effective_width_on(page: Page) -> u64 {
    let live_cap: u64 = pool_carrier_limit_on(page);
    if live_cap <= 1 {
        return 1;
    }
    let target: u64 = pool_target_on(page);
    if target < live_cap { target } else { live_cap }
}

/// Whether `page` is narrowed to runnable target `1` below a higher `POOL_BASE_TARGET_OFF` while
/// live detached carrier capacity remains and no explicit `lim == 1` pin is active.
#[inline]
pub(crate) fn pool_narrowed_to_one_with(page: Page, lim: u64) -> bool {
    if page.is_none() || lim == 1 {
        return false;
    }
    let bt: u64 = page
        .w64(POOL_BASE_TARGET_OFF)
        .load(rt::sync::Ordering::Acquire);
    bt > 1 && pool_target_on(page) <= 1 && pool_carrier_limit_on(page) > 1
}

#[inline]
pub(crate) fn pool_narrowed_to_one_on(page: Page) -> bool {
    pool_narrowed_to_one_with(
        page,
        os::root(ROOT_POOL_LIMIT).load(rt::sync::Ordering::Acquire),
    )
}

/// Records an entitlement-probe request when [[pool_width]] answers `1` because `POOL_TARGET_OFF`
/// sits below `POOL_BASE_TARGET_OFF` (e.g. startup at `cpu.max <= 1` CPU or a later shrink), and
/// starts or wakes the rescue thread so Clotmon observes quota scale-ups even while `par_map` /
/// `par_for` take their serial path. Emits no wakeups once armed for the current epoch.
#[cold]
pub(crate) fn pool_width_nudge_narrow(page: Page) {
    if !pool_page_is_live(page) || !pool_narrowed_to_one_on(page) {
        return;
    }
    if page
        .w32(POOL_WIDTH_PROBE_OFF)
        .load(rt::sync::Ordering::SeqCst)
        == 0
    {
        page.w32(POOL_WIDTH_PROBE_OFF)
            .store(1, rt::sync::Ordering::SeqCst);
    }
    if page
        .w64(POOL_RESCUE_STATE_OFF)
        .load(rt::sync::Ordering::SeqCst)
        == 0
    {
        // Under the spawn lock, because [[pool_ensure_first_worker_on]] takes a rescue thread in the making for
        // one that runs. When the lock is busy, the next [[pool_width]] tries again.
        if mutex_try_lock_at(
            page.w32(POOL_SPAWN_LOCK_OFF),
            page.w64(POOL_SPAWN_OWNER_OFF),
        ) {
            let _ = pool_rescue_start(page);
            pool_spawn_unlock_and_recheck(page, true);
        }
        return;
    }
    let cm_st = page
        .w32(POOL_CLOTMON_ARMED_OFF)
        .load(rt::sync::Ordering::SeqCst);
    if (cm_st == CLOTMON_STATE_DISARMED || cm_st == CLOTMON_STATE_BACKOFF)
        && page
            .w64(POOL_RESCUE_SNAP_OFF)
            .load(rt::sync::Ordering::Acquire)
            != 0
    {
        pool_rescue_wake_from_peer(page);
    }
}

/// How many pool threads run Blood code at once (its runnable tokens, clamped by live non-dead
/// carrier slots), the caller's included, starting it on first use: `BLOOD_THREADS` when set to
/// a decimal in `1..=POOL_MAX_SLOTS` (clamped by live carrier slots, up to [[POOL_MAX_SLOTS]]
/// (4096)), or otherwise (`0`, invalid, and `> POOL_MAX_SLOTS` are ignored and fall back to
/// [[cpu_count]]) one per CPU this process may run on (narrowed by Linux cgroup v2 `cpu.max` when
/// rescue headroom exists). `1` on one CPU (with `BLOOD_THREADS` unset or ignored), on Wasm, and
/// when it has no live workers.
/// Serial callers skip the fork that would retry a failed first worker. Probe here once its
/// backoff expires, or nudge Clotmon to detect a quota increase when carriers are available.
pub fn pool_width() -> u64 {
    let w = if pool_running() {
        // SAFETY: both names are for the same words, and the second record is not larger.
        pool_effective_width_on(unsafe { Page::at(pool_at(0).addr()) })
    } else {
        pool_start()
    };
    if w != 1 || !pool_running() {
        return w;
    }
    // SAFETY: both names are for the same words, and the second record is not larger.
    let page: Page = unsafe { Page::at(pool_at(0).addr()) };
    if page
        .w64(POOL_SPAWN_RETRY_NS_OFF)
        .load(rt::sync::Ordering::Acquire)
        == 0
    {
        pool_width_nudge_narrow(page);
    } else if page
        .w64(POOL_BASE_TARGET_OFF)
        .load(rt::sync::Ordering::Acquire)
        > 1
        && page
            .w64(POOL_REPLACE_PENDING_OFF)
            .load(rt::sync::Ordering::Acquire)
            == 0
        && !pool_has_worker_capacity_on(page)
        && pool_spawn_may_recover(page)
    {
        let _ = pool_fork_prepare_with(page, false, true, 0, (0, 0, 0));
        return pool_effective_width_on(page);
    }
    w
}

/// Whether the pool is up.
pub(crate) fn pool_running() -> bool {
    pool_state() == POOL_RUNNING
}

/// The CPUs this process may run on ([[affinity_cpus]]; `_SC_NPROCESSORS_ONLN` where the host will not
/// say), at least one, asked once per process and kept in [[RtRoot]].
pub fn cpu_count() -> u64 {
    let cached: u64 = pool_ld(Word::stays(os::root(ROOT_POOL_CPUS)));
    if cached != 0 {
        return cached;
    }
    let granted: u64 = os::affinity_cpus();
    let key: i32 = if cfg!(target_os = "linux") { 84 } else { 58 };
    let cores: i64 = if granted != 0 {
        granted as i64
    } else {
        os::tsys_config(key)
    };
    let fresh: u64 = if cores < 1 { 1 } else { cores as u64 };
    if cores >= 1 {
        pool_st(Word::stays(os::root(ROOT_POOL_CPUS)), fresh);
    }
    fresh
}

/// Shared OS-thread budget before [[pool_cap_for_budget]]: `max(256, min(cpus, POOL_MAX_SLOTS) * 16)`,
/// cut to a quarter of any finite soft `RLIMIT_NPROC` and of a Linux cgroup's tightest finite
/// `pids.max` (or [[CGROUP_PIDS_FALLBACK]] on read errors or unsafe cgroup paths; absent or
/// unmounted hierarchies are ignored), at least `1`. It covers carriers and blocking workers.
/// The rescue thread comes on top.
pub fn total_os_threads_max(cpus: u64) -> u64 {
    total_os_threads_max_for_pids(cpus, cgroup_limits(CgroupProbe::PidsOnly).0)
}

/// Shared OS-thread budget for `cpus` given an already-probed Linux cgroup `pids.max` (`0` when
/// unlimited or absent).
pub(crate) fn total_os_threads_max_for_pids(cpus: u64, pids: u64) -> u64 {
    let base = (cpus.min(POOL_MAX_SLOTS) * 16).max(256);
    let nproc = os::nproc_soft_limit();
    let by_nproc = if nproc != 0 {
        base.min(nproc / 4)
    } else {
        base
    };
    (if pids != 0 {
        by_nproc.min(pids / 4)
    } else {
        by_nproc
    })
    .max(1)
}

/// Largest cgroup control file [[cgroup_read_all]] accepts inclusively (files longer than this
/// count as unreadable).
pub(crate) const CGROUP_READ_MAX: u64 = 1048576;

/// Largest `/proc/self/cgroup`, `pids.max`, or `cpu.max` file read in a single `open` (the
/// allocated buffer is one byte larger so EOF is observed, fitting in the default arena block
/// with zero overflow slabs).
pub(crate) const CGROUP_SMALL_READ_CAP: u64 = 4096;

/// Largest `/proc/self/mountinfo` file read in a single `open` (128 KiB; the unzeroed arena
/// buffer is one byte larger so EOF is observed, holding large container mount tables in one
/// `open` while staying well within the default 1 MiB arena with zero overflow slabs).
pub(crate) const CGROUP_MOUNTINFO_READ_CAP: u64 = 131072;

/// Assumed `pids.max` (before the `/ 4` cut in [[total_os_threads_max_for_pids]]) when a cgroup
/// `pids` membership, mount table, or mounted `pids.max` fails to read ([[CG_ERROR]]) or carries
/// an unsafe path (`..` or NUL). Absent files and unmounted hierarchies return `0` instead.
pub(crate) const CGROUP_PIDS_FALLBACK: u64 = 256;

/// [[cgroup_read_all]] outcomes: read fully, absent (`ENOENT` or `ENOTDIR`), or failed (any other
/// error, or longer than [[CGROUP_READ_MAX]]).
pub(crate) const CG_OK: u8 = 0;

pub(crate) const CG_ABSENT: u8 = 1;

pub(crate) const CG_ERROR: u8 = 2;

/// Internal sentinel written to `slot_a[8]` when a buffer smaller than `CGROUP_READ_MAX + 1` fills
/// before EOF so the caller closes the descriptor first and retries with a doubled buffer.
pub(crate) const CG_MORE: u8 = 3;

/// Which Linux cgroup limits [[cgroup_limits]] resolves in one `/proc/self/*` pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CgroupProbe {
    PidsOnly,
    PidsAndCpu,
}

/// Reads all of control file `path` (up to [[CGROUP_READ_MAX]] bytes inclusive) through
/// [[CgroupRead]] into region memory, starting at [[CGROUP_SMALL_READ_CAP]].
pub(crate) fn cgroup_read_all(path: &[u8]) -> (u8, Vec<u8>) {
    os::cgroup_read_all_with_cap(path, CGROUP_SMALL_READ_CAP)
}

/// Returns the smaller positive limit, or the other when one is `0` (unlimited / absent).
#[inline]
pub(crate) fn cgroup_min_nonzero(a: u64, b: u64) -> u64 {
    if a == 0 {
        b
    } else if b == 0 {
        a
    } else if a < b {
        a
    } else {
        b
    }
}

/// Whether a comma-separated cgroup v1 controller list contains the exact `pids` token.
pub(crate) fn cgroup_has_pids_ctrl(ctrls: &[u8]) -> bool {
    let mut i: u64 = 0;
    while i < ctrls.len() as u64 {
        let start = i;
        while i < ctrls.len() as u64 && ctrls[i as usize] != 44 {
            i = i + 1;
        }
        if i - start == 4
            && ctrls[start as usize] == 112
            && ctrls[(start + 1) as usize] == 105
            && ctrls[(start + 2) as usize] == 100
            && ctrls[(start + 3) as usize] == 115
        {
            return true;
        }
        if i < ctrls.len() as u64 {
            i = i + 1;
        }
    }
    false
}

/// Whether a relative cgroup path from `/proc/self/cgroup` is safe to join (`/`-prefixed, no `..`
/// segment, and no NUL byte).
pub(crate) fn cgroup_rel_safe(rel: &[u8]) -> bool {
    if rel.is_empty() || rel[0] != 47 {
        return false;
    }
    let mut i: u64 = 0;
    while i < rel.len() as u64 {
        if rel[i as usize] == 0 {
            return false;
        }
        let start = i;
        while i < rel.len() as u64 && rel[i as usize] != 47 {
            if rel[i as usize] == 0 {
                return false;
            }
            i = i + 1;
        }
        if i - start == 2 && rel[start as usize] == 46 && rel[(start + 1) as usize] == 46 {
            return false;
        }
        if i < rel.len() as u64 {
            i = i + 1;
        }
    }
    true
}

/// Parses one `/proc/self/cgroup` line (`id:controllers:path`, stripped of trailing CR/LF).
/// Returns `(kind, start, end)` where `kind` is `2` for cgroup v2 (`0::`), `1` for a cgroup v1
/// `pids` hierarchy, or `0` otherwise, and `line[start..end]` is the safe relative cgroup path.
/// A membership in such a hierarchy whose path cannot be resolved safely (a `..` segment, a NUL)
/// answers `(kind, 0, 0)`: the caller then applies [[CGROUP_PIDS_FALLBACK]] instead of ignoring it.
pub(crate) fn cgroup_line_pids_rel(line: &[u8]) -> (u8, u64, u64) {
    let mut end: u64 = line.len() as u64;
    while end > 0 && (line[(end - 1) as usize] == 10 || line[(end - 1) as usize] == 13) {
        end = end - 1;
    }
    let mut c1: u64 = 0;
    while c1 < end && line[c1 as usize] != 58 {
        c1 = c1 + 1;
    }
    if c1 >= end {
        return (0, 0, 0);
    }
    let mut c2: u64 = c1 + 1;
    while c2 < end && line[c2 as usize] != 58 {
        c2 = c2 + 1;
    }
    if c2 >= end {
        return (0, 0, 0);
    }
    let pstart: u64 = c2 + 1;
    let kind: u8 = if c1 == 1 && line[0] == 48 && c2 == c1 + 1 {
        2
    } else if cgroup_has_pids_ctrl(&line[(c1 + 1) as usize..c2 as usize]) {
        1
    } else {
        0
    };
    if kind == 0 {
        return (0, 0, 0);
    }
    if !cgroup_rel_safe(&line[pstart as usize..end as usize]) {
        return (kind, 0, 0);
    }
    (kind, pstart, end)
}

/// Writes `src` into `out` (at least `src.len` bytes long), decoding `/proc/self/mountinfo`'s
/// `\ooo` octal escapes (space, tab, newline and backslash in a path). The bytes written.
pub(crate) fn cgroup_unescape(src: &[u8], out: &mut [u8]) -> u64 {
    let mut i: u64 = 0;
    let mut n: u64 = 0;
    while i < src.len() as u64 {
        let c: u8 = src[i as usize];
        let esc: bool = c == 92
            && i + 4 <= src.len() as u64
            && src[(i + 1) as usize] >= 48
            && src[(i + 1) as usize] <= 55
            && src[(i + 2) as usize] >= 48
            && src[(i + 2) as usize] <= 55
            && src[(i + 3) as usize] >= 48
            && src[(i + 3) as usize] <= 55;
        if esc {
            let v: u64 = ((src[(i + 1) as usize] as u64 - 48) << 6)
                | ((src[(i + 2) as usize] as u64 - 48) << 3)
                | (src[(i + 3) as usize] as u64 - 48);
            out[n as usize] = (v & 255) as u8;
            i = i + 4;
        } else {
            out[n as usize] = c;
            i = i + 1;
        }
        n = n + 1;
    }
    n
}

/// Parses one `/proc/self/mountinfo` line (`id parent dev root mountpoint opts [optional...] -
/// fstype source superopts`): `(kind, root_start, root_end, mnt_start, mnt_end)` where `kind` is
/// `2` for a `cgroup2` mount, `1` for a cgroup v1 mount carrying the `pids` controller, else `0`,
/// and the spans hold the still-escaped mount root (field 4) and mount point (field 5).
pub(crate) fn cgroup_mountinfo_line(line: &[u8]) -> (u8, u64, u64, u64, u64) {
    let mut end: u64 = line.len() as u64;
    while end > 0 && (line[(end - 1) as usize] == 10 || line[(end - 1) as usize] == 13) {
        end = end - 1;
    }
    let mut i: u64 = 0;
    let mut field: u64 = 0;
    let mut after: u64 = 0;
    let mut sep: bool = false;
    let mut rs: u64 = 0;
    let mut re: u64 = 0;
    let mut ms: u64 = 0;
    let mut me: u64 = 0;
    let mut fs: u64 = 0;
    let mut fe: u64 = 0;
    let mut ss: u64 = 0;
    let mut se: u64 = 0;
    while i < end {
        while i < end && line[i as usize] == 32 {
            i = i + 1;
        }
        if i >= end {
            break;
        }
        let s: u64 = i;
        while i < end && line[i as usize] != 32 {
            i = i + 1;
        }
        if !sep {
            if field == 3 {
                rs = s;
                re = i;
            } else if field == 4 {
                ms = s;
                me = i;
            } else if field >= 6 && i - s == 1 && line[s as usize] == 45 {
                sep = true;
            }
            field = field + 1;
        } else {
            if after == 0 {
                fs = s;
                fe = i;
            } else if after == 2 {
                ss = s;
                se = i;
            }
            after = after + 1;
        }
    }
    if !sep || re <= rs || me <= ms || fe <= fs {
        return (0, 0, 0, 0, 0);
    }
    if rt::bytes::eq(&line[fs as usize..fe as usize], b"cgroup2") {
        return (2, rs, re, ms, me);
    }
    if rt::bytes::eq(&line[fs as usize..fe as usize], b"cgroup")
        && se > ss
        && cgroup_has_pids_ctrl(&line[ss as usize..se as usize])
    {
        return (1, rs, re, ms, me);
    }
    (0, 0, 0, 0, 0)
}

/// Whether cgroup path `path` lies at or under mount root `root` (both `/`-prefixed), and the
/// offset in `path` of the part below `root` (`0` for the root `/`).
pub(crate) fn cgroup_path_under(path: &[u8], root: &[u8]) -> (bool, u64) {
    if root.is_empty() || root[0] != 47 || path.is_empty() || path[0] != 47 {
        return (false, 0);
    }
    let mut rlen: u64 = root.len() as u64;
    while rlen > 1 && root[(rlen - 1) as usize] == 47 {
        rlen = rlen - 1;
    }
    if rlen == 1 {
        return (true, 0);
    }
    if (path.len() as u64) < rlen {
        return (false, 0);
    }
    for k in 0u64..rlen {
        if path[k as usize] != root[k as usize] {
            return (false, 0);
        }
    }
    if path.len() as u64 == rlen || path[rlen as usize] == 47 {
        (true, rlen)
    } else {
        (false, 0)
    }
}

/// Builds a mutable scratch directory path `(dir, dlen, mount_len)` in the current `Arena` by
/// unescaping `mnt_escaped` and appending `rel[off..]`, trimming trailing `/` past `mount_len`,
/// with room for a control-file suffix (`/pids.max` or `/cpu.max`).
pub(crate) fn cgroup_mount_dir(mnt_escaped: &[u8], rel: &[u8], off: u64) -> (Vec<u8>, u64, u64) {
    let tail = rel.len() as u64 - off;
    let dir = &mut rt::filled::<u8>(0, mnt_escaped.len() as u64 + tail + 16)[..];
    let mount_len = cgroup_unescape(mnt_escaped, dir);
    let _ = copy_into(
        &mut dir[mount_len as usize..(mount_len + tail) as usize],
        &rel[off as usize..rel.len()],
    );
    let mut dlen = mount_len + tail;
    while dlen > mount_len && dir[(dlen - 1) as usize] == 47 {
        dlen -= 1;
    }
    (dir.to_vec(), dlen, mount_len)
}

/// Parent directory length when stepping one level up from `dir[0..dlen]` toward `mount_len`.
pub(crate) fn cgroup_parent_dir_len(dir: &[u8], dlen: u64, mount_len: u64) -> u64 {
    let mut cut = dlen;
    while cut > mount_len && dir[(cut - 1) as usize] != 47 {
        cut -= 1;
    }
    if cut > mount_len + 1 {
        cut - 1
    } else {
        mount_len
    }
}

/// Invokes `visit(mut dir, dlen, mount_len)` inside an isolated nested `Arena` for every mount
/// entry in `mi` matching hierarchy `kind` (`2` v2, `1` v1 `pids`) whose mount root contains
/// `rel`. Answers `true` iff at least one matching mount was visited.
pub(crate) fn cgroup_each_mount(
    mi: &[u8],
    kind: u8,
    rel: &[u8],
    mut visit: impl FnMut(&mut [u8], u64, u64),
) -> bool {
    let root = &mut rt::filled::<u8>(0, mi.len() as u64 + 1)[..];
    let mut seen = false;
    let mut at: u64 = 0;
    while at < mi.len() as u64 {
        let start = at;
        let end = rt::bytes::next_line(mi, &mut at);
        let line = &mi[start as usize..end as usize];
        let (k, rs, re, ms, me) = cgroup_mountinfo_line(line);
        if k != kind {
            continue;
        }
        let rn = cgroup_unescape(&line[rs as usize..re as usize], root);
        let (under, off) = cgroup_path_under(rel, &root[..rn as usize]);
        if !under {
            continue;
        }
        seen = true;
        {
            let (mut dir, dlen, mount_len) =
                cgroup_mount_dir(&line[ms as usize..me as usize], rel, off);
            visit(&mut dir, dlen, mount_len);
        }
    }
    seen
}

/// Smallest finite `pids.max` from the directory `dir[0..dlen]` up to and including the
/// hierarchy's mount point (its first `mount_len` bytes), with no depth limit (`dir` has room for a
/// `/pids.max` suffix). An absent file (the root group, or a level without the controller) is
/// skipped; an unreadable one counts as [[CGROUP_PIDS_FALLBACK]].
pub(crate) fn cgroup_pids_walk_dir(dir: &mut [u8], dlen0: u64, mount_len: u64) -> u64 {
    let suffix: &[u8] = b"/pids.max";
    let mut best: u64 = 0;
    let mut dlen = dlen0;
    loop {
        let _ = copy_into(
            &mut dir[dlen as usize..(dlen + suffix.len() as u64) as usize],
            suffix,
        );
        let (k, parsed): (u8, u64) = {
            let (rk, val) = cgroup_read_all(&dir[..(dlen + suffix.len() as u64) as usize]);
            (rk, if rk == CG_OK { pids_max_parse(&val) } else { 0 })
        };
        if k == CG_OK {
            best = cgroup_min_nonzero(best, parsed);
        } else if k == CG_ERROR {
            best = cgroup_min_nonzero(best, CGROUP_PIDS_FALLBACK);
        }
        if dlen <= mount_len {
            break;
        }
        let next = cgroup_parent_dir_len(dir, dlen, mount_len);
        if next >= dlen {
            break;
        }
        dlen = next;
    }
    best
}

/// The `pids` limit for cgroup path `rel` in hierarchy `kind` (`2` v2, `1` v1 `pids`), resolved
/// through mount table `mi`: every matching mount whose root contains `rel` maps it to a
/// directory below that mount point, walked up to the mount point, and the smallest finite limit
/// any of them shows wins (a subtree mount whose levels are all unlimited never hides a finite
/// ancestor another mount exposes). No such mount (the hierarchy is unmounted or no mount root
/// contains `rel`) answers `0` (unobserved).
pub(crate) fn cgroup_pids_for(mi: &[u8], kind: u8, rel: &[u8]) -> u64 {
    let mut best: u64 = 0;
    let seen = cgroup_each_mount(mi, kind, rel, |dir, dlen, mount_len| {
        best = cgroup_min_nonzero(best, cgroup_pids_walk_dir(dir, dlen, mount_len));
    });
    if seen { best } else { 0 }
}

/// Whether `/proc/self/cgroup` text `text` names at least one cgroup v2 (`0::`) or cgroup v1
/// `pids` membership line. When `false`, neither `pids.max` nor `cpu.max` applies and reading
/// `/proc/self/mountinfo` is unnecessary.
pub(crate) fn cgroup_text_has_hierarchy(text: &[u8]) -> bool {
    let mut at: u64 = 0;
    while at < text.len() as u64 {
        let start = at;
        let end = rt::bytes::next_line(text, &mut at);
        if cgroup_line_pids_rel(&text[start as usize..end as usize]).0 != 0 {
            return true;
        }
    }
    false
}

/// Smallest finite `pids.max` across this process's cgroup v2 group, cgroup v1 `pids` group, and
/// every ancestor up to each hierarchy's mount point, paired with the initial whole-CPU runnable
/// target hint (`ceil(quota_us / period_us)`) from cgroup v2 `cpu.max` (`0` for `.PidsOnly`,
/// unlimited, or absent). Located through `/proc/self/mountinfo` (so container and nested mount
/// roots resolve correctly) and read whole in one shared outer `Arena` probe (one open for
/// `/proc/self/cgroup` <= [[CGROUP_SMALL_READ_CAP]] and at most one open for `/proc/self/mountinfo`
/// <= [[CGROUP_MOUNTINFO_READ_CAP]], retrying with a doubled buffer if larger; `(0, 0)` on non-Linux, or
/// when `/proc/self/cgroup` or `/proc/self/mountinfo` is absent, or no `pids` / v2 hierarchy is
/// listed or mounted). [[CGROUP_PIDS_FALLBACK]] is folded into `pids_max` on read errors
/// ([[CG_ERROR]]) in the membership list, mount table, or a mounted `pids.max`, and on unsafe
/// (`..` or NUL) membership paths (even when `/proc/self/mountinfo` is absent).
pub(crate) fn cgroup_limits(probe: CgroupProbe) -> (u64, u64) {
    cgroup_limits_with(probe)
}

/// [[cgroup_limits]] over the active [[CgroupRead]] layer, returning `(0, 0)` off Linux.
pub(crate) fn cgroup_limits_with(probe: CgroupProbe) -> (u64, u64) {
    if !cfg!(target_os = "linux") {
        return (0, 0);
    }
    cgroup_limits_probe(probe)
}

/// [[cgroup_limits]]'s Linux probe body: keeps the shared `/proc/self/cgroup` and
/// `/proc/self/mountinfo` slices in an outer `Arena` and isolates each walk's scratch in nested
/// `Arena` regions. Absent proc files and unmounted hierarchies return `0`; read errors and
/// unsafe membership paths fold [[CGROUP_PIDS_FALLBACK]].
pub(crate) fn cgroup_limits_probe(probe: CgroupProbe) -> (u64, u64) {
    // Region memory: the probe's buffers never count as the caller's heap allocations (pool start
    // runs inside user code, under its `@budget`), and are all released when the probe returns.
    {
        let (ck, text) = cgroup_read_all(b"/proc/self/cgroup");
        if ck == CG_ABSENT {
            return (0, 0);
        }
        if ck != CG_OK {
            return (CGROUP_PIDS_FALLBACK, 0);
        }
        if !cgroup_text_has_hierarchy(&text) {
            return (0, 0);
        }
        let (mk, mi) = match os::cgroup_plain_mount(&text) {
            Some(line) => (CG_OK, line.to_vec()),
            None => {
                os::cgroup_read_all_with_cap(b"/proc/self/mountinfo", CGROUP_MOUNTINFO_READ_CAP)
            }
        };
        cgroup_limits_from(mk, &mi, &text, probe)
    }
}

/// Resolves `(pids_max, cpu_quota_cpus)` from `/proc/self/cgroup` bytes `text` and
/// `/proc/self/mountinfo` bytes `mi` (read with outcome `mk`), skipping the `cpu.max` walk for
/// `.PidsOnly`. Each walk runs in its own nested `Arena` so scratch allocations are never
/// retained across walks.
pub(crate) fn cgroup_limits_from(mk: u8, mi: &[u8], text: &[u8], probe: CgroupProbe) -> (u64, u64) {
    let mut best_pids: u64 = 0;
    let mut at: u64 = 0;
    while at < text.len() as u64 {
        let start = at;
        let end = rt::bytes::next_line(text, &mut at);
        best_pids = cgroup_min_nonzero(
            best_pids,
            cgroup_member_limit(mk, mi, &text[start as usize..end as usize]),
        );
    }
    let quota_cpus: u64 = match probe {
        CgroupProbe::PidsOnly => 0,
        CgroupProbe::PidsAndCpu => cgroup_cpu_quota_from(mk, mi, text),
    };
    (best_pids, quota_cpus)
}

/// The `pids` limit one `/proc/self/cgroup` line contributes (`0`: none or unobserved), given
/// mount table `mi` read with outcome `mk`: [[CGROUP_PIDS_FALLBACK]] for an unsafe path (`..` or
/// NUL) or a failed mount-table read, `0` when `mk == CG_ABSENT`, else [[cgroup_pids_for]].
pub(crate) fn cgroup_member_limit(mk: u8, mi: &[u8], line: &[u8]) -> u64 {
    let (kind, ps, pe) = cgroup_line_pids_rel(line);
    if kind == 0 {
        return 0;
    }
    if pe == 0 {
        return CGROUP_PIDS_FALLBACK;
    }
    if mk == CG_ABSENT {
        return 0;
    }
    if mk != CG_OK {
        return CGROUP_PIDS_FALLBACK;
    }
    { cgroup_pids_for(mi, kind, &line[ps as usize..pe as usize]) }
}

/// `pids.max`'s value: a decimal count, or `0` for `max` and anything unparsable.
pub fn pids_max_parse(text: &[u8]) -> u64 {
    let mut at: u64 = 0;
    match rt::bytes::parse_u64(text, 10, &mut at) {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => 0,
        Err(rt::OneOf2::B(Overflow {})) => 0,
    }
}

/// `cpu.max`'s finite `(quota_us, period_us)` pair (defaulting missing period to `100_000 us`),
/// or `(0, 100_000)` for `max` and anything unparsable. Zero heap allocations.
pub(crate) fn cpu_max_parse(text: &[u8]) -> (u64, u64) {
    let mut i: u64 = 0;
    while i < text.len() as u64 && (text[i as usize] == 32 || text[i as usize] == 9) {
        i = i + 1;
    }
    if i >= text.len() as u64 {
        return (0, 100_000);
    }
    if i + 3 <= text.len() as u64
        && text[i as usize] == 109
        && text[(i + 1) as usize] == 97
        && text[(i + 2) as usize] == 120
        && (i + 3 == text.len() as u64
            || text[(i + 3) as usize] == 32
            || text[(i + 3) as usize] == 9
            || text[(i + 3) as usize] == 10
            || text[(i + 3) as usize] == 13)
    {
        return (0, 100_000);
    }
    let mut at: u64 = i;
    let q: u64 = match rt::bytes::parse_u64(text, 10, &mut at) {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => return (0, 100_000),
        Err(rt::OneOf2::B(Overflow {})) => return (0, 100_000),
    };
    if q == 0
        || (at < text.len() as u64
            && text[at as usize] != 32
            && text[at as usize] != 9
            && text[at as usize] != 10
            && text[at as usize] != 13)
    {
        return (0, 100_000);
    }
    while at < text.len() as u64 && (text[at as usize] == 32 || text[at as usize] == 9) {
        at = at + 1;
    }
    if at >= text.len() as u64 || text[at as usize] == 10 || text[at as usize] == 13 {
        while at < text.len() as u64
            && (text[at as usize] == 32
                || text[at as usize] == 9
                || text[at as usize] == 10
                || text[at as usize] == 13)
        {
            at = at + 1;
        }
        return if at == text.len() as u64 {
            (q, 100_000)
        } else {
            (0, 100_000)
        };
    }
    let mut p_at: u64 = at;
    let p: u64 = match rt::bytes::parse_u64(text, 10, &mut p_at) {
        Ok(v) => v,
        Err(rt::OneOf2::A(Malformed { .. })) => return (0, 100_000),
        Err(rt::OneOf2::B(Overflow {})) => return (0, 100_000),
    };
    if p == 0 {
        return (0, 100_000);
    }
    while p_at < text.len() as u64
        && (text[p_at as usize] == 32
            || text[p_at as usize] == 9
            || text[p_at as usize] == 10
            || text[p_at as usize] == 13)
    {
        p_at = p_at + 1;
    }
    if p_at != text.len() as u64 {
        return (0, 100_000);
    }
    (q, p)
}

/// Returns the tighter finite `(quota_us, period_us)` pair, treating `quota_us == 0` as unlimited.
#[inline]
pub(crate) fn cgroup_tighter_ratio(a: (u64, u64), b: (u64, u64)) -> (u64, u64) {
    if b.0 == 0 {
        a
    } else if a.0 == 0 || telemetry_ratio_lt(b.0, b.1, a.0, a.1) {
        b
    } else {
        a
    }
}

/// Tightest finite cgroup v2 `cpu.max` ratio `(quota_us, period_us)` from `dir[0..dlen0]` up to
/// `mount_len`, or `(0, 100_000)` when unconstrained or absent.
pub(crate) fn cgroup_cpu_walk_dir(dir: &mut [u8], dlen0: u64, mount_len: u64) -> (u64, u64) {
    let suffix: &[u8] = b"/cpu.max";
    let mut best: (u64, u64) = (0, 100_000);
    let mut dlen = dlen0;
    loop {
        let _ = copy_into(
            &mut dir[dlen as usize..(dlen + suffix.len() as u64) as usize],
            suffix,
        );
        let candidate: (u64, u64) = {
            let (rk, val) = cgroup_read_all(&dir[..(dlen + suffix.len() as u64) as usize]);
            if rk == CG_OK {
                cpu_max_parse(&val)
            } else {
                (0, 100_000)
            }
        };
        best = cgroup_tighter_ratio(best, candidate);
        if dlen <= mount_len {
            break;
        }
        let next = cgroup_parent_dir_len(dir, dlen, mount_len);
        if next >= dlen {
            break;
        }
        dlen = next;
    }
    best
}

/// Initial whole-CPU runnable target hint (`ceil(quota_us / period_us)`) from Linux cgroup v2
/// `cpu.max` across the hierarchy, resolved from already-read `/proc/self/cgroup` bytes `text` and
/// `/proc/self/mountinfo` bytes `mi` (outcome `mk`), or `0` when unlimited/absent/unreadable.
/// Only narrows the initial runnable-token target `P` when `BLOOD_THREADS` is unset; never caps
/// total OS threads.
pub(crate) fn cgroup_cpu_quota_from(mk: u8, mi: &[u8], text: &[u8]) -> u64 {
    if mk != CG_OK {
        return 0;
    }
    let mut best: (u64, u64) = (0, 100_000);
    let mut at: u64 = 0;
    while at < text.len() as u64 {
        let start = at;
        let end = rt::bytes::next_line(text, &mut at);
        let line = &text[start as usize..end as usize];
        let (kind, ps, pe) = cgroup_line_pids_rel(line);
        if kind == 2 && pe > ps {
            let rel = &line[ps as usize..pe as usize];
            let line_best: (u64, u64) = {
                let mut cur: (u64, u64) = (0, 100_000);
                let _ = cgroup_each_mount(mi, 2, rel, |dir, dlen, mlen| {
                    cur = cgroup_tighter_ratio(cur, cgroup_cpu_walk_dir(dir, dlen, mlen));
                });
                cur
            };
            best = cgroup_tighter_ratio(best, line_best);
        }
    }
    if best.0 == 0 {
        return 0;
    }
    let whole = best.0 / best.1 + (if best.0 % best.1 != 0 { 1 } else { 0 });
    if whole == 0 { 1 } else { whole }
}

/// The carrier slot cap for a pool on `cpus` CPUs: every slot, unless the host's thread budget
/// ([[total_os_threads_max]], [[pool_cap_for_budget]]) is smaller.
pub(crate) fn pool_carrier_cap(cpus: u64) -> u64 {
    pool_cap_for_budget(total_os_threads_max(cpus))
}

/// The runnable-token target on `page` (its cap on a synthetic page that never set one).
#[inline]
pub(crate) fn pool_target_on(page: Page) -> u64 {
    let t = page.w64(POOL_TARGET_OFF).load(rt::sync::Ordering::Acquire);
    if t != 0 {
        t
    } else {
        page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire)
    }
}

/// How many tokens may be held on `page`: the target plus what is on loan. [[pool_width]] answers the
/// target alone, so no program ever sizes itself by a loan that goes back.
#[inline]
pub(crate) fn pool_p_limit_on(page: Page) -> u64 {
    pool_target_on(page).wrapping_add(page.w64(POOL_LENT_OFF).load(rt::sync::Ordering::Acquire))
}

/// Wrapping 64-bit addition for generation counters updated inside `@overflow(trap)` helpers.
#[inline]
pub(crate) fn u64_add_wrap(a: u64, b: u64) -> u64 {
    a.wrapping_add(b)
}

/// Dead detached carrier count below `limit` (`1..min(limit, POOL_MAX_SLOTS)`).
pub(crate) fn pool_dead_count_on(page: Page, limit: u64) -> u64 {
    let lim: u64 = if limit > POOL_MAX_SLOTS {
        POOL_MAX_SLOTS
    } else {
        limit
    };
    if lim <= 1 {
        return 0;
    }
    let d0: u64 = page.w64(POOL_DEAD_OFF).load(rt::sync::Ordering::Acquire);
    let mut sum: u64 = os::popcount(d0 & pool_chunk_detached_mask(0, lim));
    if lim <= POOL_SLOTS {
        return sum;
    }
    let nchunks: u64 = pool_chunk_count(page);
    for ci in 1u64..nchunks {
        let dm: u64 = pool_chunk_detached_mask(ci, lim);
        if dm == 0 {
            break;
        }
        let da: Word = page_mask_word_at(page, POOL_DEAD_OFF, CH_DEAD_OFF, ci);
        if !da.is_none() {
            sum = sum.wrapping_add(os::popcount(
                da.r64().load(rt::sync::Ordering::Acquire) & dm,
            ));
        }
    }
    sum
}

/// Whether any detached carrier slot in `0..POOL_MAX_SLOTS` is marked dead.
#[inline]
pub(crate) fn pool_any_dead_on(page: Page) -> bool {
    if page.w64(POOL_DEAD_OFF).load(rt::sync::Ordering::Acquire) != 0 {
        return true;
    }
    let nchunks: u64 = pool_chunk_count(page);
    if nchunks <= 1 {
        return false;
    }
    pool_any_dead_rest_on(page, nchunks)
}

#[cold]
pub(crate) fn pool_any_dead_rest_on(page: Page, nchunks: u64) -> bool {
    for ci in 1u64..nchunks {
        let da: Word = page_mask_word_at(page, POOL_DEAD_OFF, CH_DEAD_OFF, ci);
        if !da.is_none() && da.r64().load(rt::sync::Ordering::Acquire) != 0 {
            return true;
        }
    }
    false
}

/// Live (non-dead) detached carrier count below `limit` (`1..min(limit, POOL_MAX_SLOTS)`).
#[inline]
pub(crate) fn pool_live_detached_count_on(page: Page, limit: u64) -> u64 {
    let lim: u64 = if limit > POOL_MAX_SLOTS {
        POOL_MAX_SLOTS
    } else {
        limit
    };
    if lim <= 1 {
        return 0;
    }
    sub_sat_u64(lim.wrapping_sub(1), pool_dead_count_on(page, lim))
}

/// Live (non-dead) detached carriers published via [[pool_publish_slot_on]] that have not yet
/// completed their first [[pool_p_take]] or exited.
pub(crate) fn pool_booting_count_on(page: Page) -> u64 {
    let nchunks: u64 = pool_chunk_count(page);
    let mut sum: u64 = 0;
    for ci in 0u64..nchunks {
        let ba: Word = page_mask_word_at(page, POOL_BOOTING_OFF, CH_BOOTING_OFF, ci);
        if ba.is_none() {
            continue;
        }
        let boot: u64 = ba.r64().load(rt::sync::Ordering::SeqCst);
        let det: u64 = if ci == 0 {
            0xFFFF_FFFF_FFFF_FFFE
        } else {
            0xFFFF_FFFF_FFFF_FFFF
        };
        if (boot & det) == 0 {
            continue;
        }
        let da: Word = page_mask_word_at(page, POOL_DEAD_OFF, CH_DEAD_OFF, ci);
        let dead: u64 = if !da.is_none() {
            da.r64().load(rt::sync::Ordering::Acquire)
        } else {
            0
        };
        sum = sum.wrapping_add(os::popcount(boot & det & (dead ^ 0xFFFF_FFFF_FFFF_FFFF)));
    }
    sum
}

#[cold]
pub(crate) fn pool_p_held_rest(page: Page, nchunks: u64, sum0: u64, seqcst: bool) -> u64 {
    let lim: u64 = if nchunks > POOL_MAX_CHUNKS {
        POOL_MAX_CHUNKS
    } else {
        nchunks
    };
    let mut sum: u64 = sum0;
    for ci in 1u64..lim {
        let ma: Word = page_mask_word_at(page, POOL_P_MASK_OFF, CH_P_MASK_OFF, ci);
        if !ma.is_none() {
            let m: u64 = if seqcst {
                ma.r64().load(rt::sync::Ordering::SeqCst)
            } else {
                ma.r64().load(rt::sync::Ordering::Acquire)
            };
            sum = sum.wrapping_add(os::popcount(m));
        }
    }
    sum
}

/// Count of runnable tokens currently held on `page` (relaxed read; no syscall or pool init).
#[inline]
pub fn pool_p_held_relaxed(page: Page) -> u64 {
    let n: u64 = page
        .w64(POOL_CHUNKS_ACTIVE_OFF)
        .load(rt::sync::Ordering::Acquire);
    let sum0: u64 = os::popcount(page.w64(POOL_P_MASK_OFF).load(rt::sync::Ordering::Relaxed));
    if n <= 1 {
        sum0
    } else {
        pool_p_held_rest(page, n, sum0, false)
    }
}

#[inline]
pub(crate) fn pool_p_held_acq(page: Page) -> u64 {
    let n: u64 = page
        .w64(POOL_CHUNKS_ACTIVE_OFF)
        .load(rt::sync::Ordering::Acquire);
    let sum0: u64 = os::popcount(page.w64(POOL_P_MASK_OFF).load(rt::sync::Ordering::Acquire));
    if n <= 1 {
        sum0
    } else {
        pool_p_held_rest(page, n, sum0, false)
    }
}

#[inline]
pub(crate) fn pool_p_held_seqcst(page: Page) -> u64 {
    let n: u64 = page
        .w64(POOL_CHUNKS_ACTIVE_OFF)
        .load(rt::sync::Ordering::SeqCst);
    let sum0: u64 = os::popcount(page.w64(POOL_P_MASK_OFF).load(rt::sync::Ordering::SeqCst));
    if n <= 1 {
        sum0
    } else {
        pool_p_held_rest(page, n, sum0, true)
    }
}

#[inline]
pub(crate) fn pool_slot_holds_p(page: Page, slot: u64) -> bool {
    if slot < POOL_SLOTS {
        (page.w64(POOL_P_MASK_OFF).load(rt::sync::Ordering::Acquire)
            & 1u64.wrapping_shl(slot as u32))
            != 0
    } else if slot >= POOL_MAX_SLOTS {
        false
    } else {
        let ma: Word = page_mask_word_at(page, POOL_P_MASK_OFF, CH_P_MASK_OFF, slot >> 6u64);
        !ma.is_none() && (ma.r64().load(rt::sync::Ordering::Acquire) & (1u64 << (slot & 63))) != 0
    }
}

#[inline]
pub(crate) fn pool_slot_holds_p_seqcst(page: Page, slot: u64) -> bool {
    if slot < POOL_SLOTS {
        (page.w64(POOL_P_MASK_OFF).load(rt::sync::Ordering::SeqCst)
            & 1u64.wrapping_shl(slot as u32))
            != 0
    } else if slot >= POOL_MAX_SLOTS {
        false
    } else {
        let ma: Word = page_mask_word_at(page, POOL_P_MASK_OFF, CH_P_MASK_OFF, slot >> 6u64);
        !ma.is_none() && (ma.r64().load(rt::sync::Ordering::SeqCst) & (1u64 << (slot & 63))) != 0
    }
}

/// Runnable tokens no thread holds on `page`.
pub(crate) fn pool_p_free(page: Page) -> u64 {
    sub_sat_u64(pool_p_limit_on(page), pool_p_held_seqcst(page))
}

pub(crate) fn pool_p_digest_seqcst(page: Page, nchunks: u64) -> (u64, u64) {
    let p0: u64 = page.w64(POOL_P_MASK_OFF).load(rt::sync::Ordering::SeqCst);
    if nchunks <= 1 {
        return (p0, os::popcount(p0));
    }
    let mut sig: u64 = p0;
    let mut cnt: u64 = os::popcount(p0);
    for ci in 1u64..nchunks {
        let ma: Word = page_mask_word_at(page, POOL_P_MASK_OFF, CH_P_MASK_OFF, ci);
        if !ma.is_none() {
            let pm: u64 = ma.r64().load(rt::sync::Ordering::SeqCst);
            sig = sig ^ pm.wrapping_mul(0x9E37_79B9_7F4A_7C15u64.wrapping_add((ci << 1u64)));
            cnt = cnt.wrapping_add(os::popcount(pm));
        }
    }
    (sig, cnt)
}

/// Runnable-token headroom available to justify spawning a *new* carrier on `page`: deducts the
/// union of slots holding a token, live detached booting slots, and live detached idle carriers
/// (`1..min(spawned, width, pool_alloc_slots(page))` matching [[pool_worker_available]] — parked idle,
/// waking before their next [[pool_p_take]], or cycling back into [[pool_park_idle_on]]) so
/// already-spawned idle carriers are reused instead of spawning toward `POOL_MAX_SLOTS`. Retries
/// briefly if any chunk's `P` mask changes after observing a non-idle slot so a carrier transitioning
/// `idle -> P -> running` mid-scan is not dropped from the snapshot.
pub(crate) fn pool_spawn_room_on(page: Page, target: u64, spawned: u64, width: u64) -> u64 {
    let nchunks: u64 = pool_chunk_count(page);
    let lim: u64 = spawned.min(width).min(nchunks << 6u64);
    let mut room: u64 = target;
    for attempt in 0u64..4 {
        let mut n: u64 = 0;
        let mut p_sig: u64 = 0;
        let mut p_cnt: u64 = 0;
        let mut saw_busy: bool = false;
        for ci in 0u64..nchunks {
            let ma: Word = page_mask_word_at(page, POOL_P_MASK_OFF, CH_P_MASK_OFF, ci);
            if ma.is_none() {
                continue;
            }
            let p_mask: u64 = ma.r64().load(rt::sync::Ordering::SeqCst);
            if ci == 0 {
                p_sig = p_mask;
            } else {
                p_sig = p_sig
                    ^ p_mask.wrapping_mul(0x9E37_79B9_7F4A_7C15u64.wrapping_add((ci << 1u64)));
            }
            p_cnt = p_cnt.wrapping_add(os::popcount(p_mask));
            let boot: u64 = page_mask_word_at(page, POOL_BOOTING_OFF, CH_BOOTING_OFF, ci)
                .r64()
                .load(rt::sync::Ordering::SeqCst);
            let dead: u64 = page_mask_word_at(page, POOL_DEAD_OFF, CH_DEAD_OFF, ci)
                .r64()
                .load(rt::sync::Ordering::Acquire);
            let deep: u64 = page_mask_word_at(page, POOL_DEEP_PARKED_OFF, CH_DEEP_PARKED_OFF, ci)
                .r64()
                .load(rt::sync::Ordering::Acquire);
            let ready: u64 =
                page_mask_word_at(page, POOL_IOSLOT_READY_OFF, CH_IOSLOT_READY_OFF, ci)
                    .r64()
                    .load(rt::sync::Ordering::Acquire);
            let det: u64 = if ci == 0 {
                0xFFFF_FFFF_FFFF_FFFE
            } else {
                0xFFFF_FFFF_FFFF_FFFF
            };
            let live_det: u64 = det & (dead ^ 0xFFFF_FFFF_FFFF_FFFF);
            let covered: u64 = p_mask | (boot & live_det);
            n = n.wrapping_add(os::popcount(covered));
            if n >= target {
                return 0;
            }
            let cand: u64 = pool_chunk_detached_mask(ci, lim)
                & ((covered | dead | deep | ready) ^ 0xFFFF_FFFF_FFFF_FFFF);
            let base: u64 = ci << 6u64;
            {
                let mut rem: u64 = cand;
                loop {
                    if rem == 0 {
                        break;
                    }
                    let bit_i: u64 = rem.trailing_zeros() as u64;
                    if pool_worker_available(page, base.wrapping_add(bit_i)) {
                        n = n.wrapping_add(1);
                        if n >= target {
                            return 0;
                        }
                    } else {
                        saw_busy = true;
                    }
                    {
                        rem = rem & rem.wrapping_sub(1);
                        continue;
                    };
                }
            }
        }
        room = sub_sat_u64(target, n);
        if !saw_busy || attempt.wrapping_add(1) >= 4 {
            break;
        }
        let (sig2, cnt2): (u64, u64) = pool_p_digest_seqcst(page, nchunks);
        if sig2 == p_sig && cnt2 == p_cnt {
            break;
        }
    }
    room
}

/// Whether more tokens are held on `page` than its limit allows (threads back from blocks, or a loan
/// that ended).
pub(crate) fn pool_p_over(page: Page) -> bool {
    pool_p_held_acq(page) > pool_p_limit_on(page)
}

/// Slot `me` goes to take a token. Counted before it does, so whoever sees the token sees the count
/// ([[pool_sample_holders]]). A count without a token does no harm.
#[inline]
pub(crate) fn pool_p_count(page: Page, me: u64) {
    let st: Stats = pool_slot_stats_addr(page, me);
    if !st.is_none() {
        st.w64(ST_TAKEN).store(
            pool_ld(st.word(ST_TAKEN)).wrapping_add(1),
            rt::sync::Ordering::Relaxed,
        );
    }
}

/// Slot `me` takes a token while fewer than the limit are held. Single-CAS on [[POOL_P_MASK_OFF]]
/// while only inline chunk 0 is active; once overflow chunks exist, uses a lock-free `SeqCst`
/// publish-then-count (the last concurrent claimer observes every prior holder's bit and backs off
/// whenever `held > limit`, keeping zero separate counter and zero trap-leak window).
pub(crate) fn pool_p_take(page: Page, me: u64) -> bool {
    if me >= POOL_MAX_SLOTS {
        return false;
    }
    if pool_slot_holds_p(page, me) {
        return true;
    }
    pool_p_count(page, me);
    let ci: u64 = me >> 6u64;
    let bit_i: u64 = me & 63;
    let bit: u64 = 1u64 << bit_i;
    let limit: u64 = pool_p_limit_on(page);
    let mut cleared: bool = false;
    if ci == 0
        && page
            .w64(POOL_CHUNKS_ACTIVE_OFF)
            .load(rt::sync::Ordering::Acquire)
            <= 1
    {
        let ma: Word = page.word(POOL_P_MASK_OFF);
        loop {
            let m: u64 = ma.r64().load(rt::sync::Ordering::SeqCst);
            if os::popcount(m) >= limit {
                return false;
            }
            if ma
                .r64()
                .compare_exchange(
                    m,
                    m | bit,
                    rt::sync::Ordering::SeqCst,
                    rt::sync::Ordering::Relaxed,
                )
                .1
            {
                if page
                    .w64(POOL_CHUNKS_ACTIVE_OFF)
                    .load(rt::sync::Ordering::SeqCst)
                    <= 1
                    || pool_p_held_seqcst(page) <= limit
                {
                    pool_clotmon_nudge_after_seqcst(page);
                    return true;
                }
                let _ = pool_mark_bit(ma, bit_i, false);
                cleared = true;
                if pool_p_held_seqcst(page) >= limit {
                    return false;
                }
                pool_spin_pause(bit_i & 7);
                break;
            }
        }
    }
    let ma: Word = page_mask_word_at(page, POOL_P_MASK_OFF, CH_P_MASK_OFF, ci);
    if ma.is_none() {
        return false;
    }
    for attempt in 0u64..8 {
        if pool_p_held_seqcst(page) >= limit {
            break;
        }
        if !pool_mark_bit(ma, bit_i, true) {
            return true;
        }
        if pool_p_held_seqcst(page) <= limit {
            pool_clotmon_nudge_after_seqcst(page);
            return true;
        }
        let _ = pool_mark_bit(ma, bit_i, false);
        cleared = true;
        if pool_p_held_seqcst(page) >= limit {
            return false;
        }
        pool_spin_pause((bit_i + attempt) & 7);
    }
    if cleared && pool_p_held_seqcst(page) < limit && pool_any_work_on(page) {
        pool_p_handoff(page);
    }
    false
}

/// Slot `me` takes its token back after a block without waiting: the excess is shed by a
/// carrier at its next job boundary ([[pool_p_over]]), never by parking a thread that may hold locks.
/// Retires any still-odd `DQ_BLK_GEN` (`SeqCst`) first so reentrant pool work running inside
/// `blocking_run_inline` / `blocking_help_own` does not hold `P` under an odd blocking generation.
pub(crate) fn pool_p_retake(page: Page, me: u64) {
    if me >= POOL_MAX_SLOTS || !pool_slot_chunk_ready(page, me) {
        return;
    }
    let d: Dq = page_deque_at(page, me);
    if (pool_ld(d.word(DQ_BLK_GEN)) & 1) != 0 {
        blk_gen_invalidate(d);
    }
    if pool_slot_holds_p(page, me) {
        return;
    }
    pool_p_count(page, me);
    if pool_slot_mark_bit(page, POOL_P_MASK_OFF, CH_P_MASK_OFF, me, true) {
        pool_clotmon_nudge_after_seqcst(page);
    }
}

/// Slot `me` gives its token back. Whether it held one.
pub(crate) fn pool_p_give(page: Page, me: u64) -> bool {
    if me >= POOL_MAX_SLOTS {
        return false;
    }
    pool_slot_mark_bit(page, POOL_P_MASK_OFF, CH_P_MASK_OFF, me, false)
}

/// Slot `me` gives its runnable token back and re-runs the wake predicate when it did: queued
/// work a waker left asleep at the token cap cannot strand behind the release.
pub(crate) fn pool_p_release_on(page: Page, me: u64) -> bool {
    let gave = pool_p_give(page, me);
    if gave {
        pool_p_handoff(page);
    }
    gave
}

/// After a token is given back: wake or spawn a carrier when queued work can use it, or slot 0
/// parked in a join when no carrier can be woken (it skips jobs it may not run). The `SeqCst` give
/// pairs with a parking carrier's mark-then-recheck ([[pool_park_on]]).
/// With no rescue thread running it also takes over that thread's requested pass itself: clears the
/// request, joins retired threads (so a page started by [[pool_width]] alone never leaks their
/// handles or units), makes a due last-worker replacement ([[pool_ensure_first_worker_on]]), e.g.
/// one an abort armed, and replaces a dead carrier past the cap ([[pool_rescue_replace_dead]]).
pub(crate) fn pool_p_handoff(page: Page) {
    os::fence(rt::sync::Ordering::SeqCst);
    if page
        .w32(POOL_HANDOFF_PENDING_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0
    {
        page.w32(POOL_HANDOFF_PENDING_OFF)
            .store(0, rt::sync::Ordering::SeqCst);
    }
    let solo: bool = !pool_rescue_alive(page);
    if solo {
        page.w32(POOL_RESCUE_NEEDED_OFF)
            .store(0, rt::sync::Ordering::SeqCst);
        os::fence(rt::sync::Ordering::SeqCst);
        if pool_retired_count_on(page) != 0 {
            let _ = pool_reap_retired(page);
        }
        if pool_replace_due(page) && pool_any_work_on(page) {
            let _ = pool_ensure_first_worker_on(page);
        }
    }
    os::pool_retire_stranded_if_flagged(page);
    if pool_any_work_on(page) {
        pool_wake_or_spawn_on(page, JOB_ROOT_SLOT0_TAG, true);
        // The rescue pass's forced dead-slot replacement, made here when no rescue thread will:
        // a carrier that died beside a live but blocked one leaves its slot spawned, so no cap
        // spawn can ever take its place.
        if solo {
            pool_rescue_replace_dead(page);
        }
    }
}

/// Wakes one already-parked live detached carrier (or slot 0 when `tag == JOB_ROOT_SLOT0_TAG`
/// and no detached carrier is parked), never spawning. Returns `true` when a detached carrier was woken.
pub(crate) fn pool_wake_parked_only_on(page: Page, tag: u32) -> bool {
    if pool_wake_parked_worker_on(page, POOL_MAX_SLOTS) {
        return true;
    }
    if tag == JOB_ROOT_SLOT0_TAG
        && (page.w64(POOL_PARKED_OFF).load(rt::sync::Ordering::SeqCst) & 1) != 0
    {
        let _ = pool_wake_parked_word_on(page, 0, 1);
    }
    false
}

/// Re-runs the wake predicate after a carrier spawn failed and its cap/target rolled back: wakes
/// deep waiters (so they help with any job) and any already-parked carrier, never recursing into spawn.
pub(crate) fn pool_spawn_failed_rewake_on(page: Page, tag: u32) {
    pool_full_wake_deep_on(page);
    if pool_p_free(page) != 0 && pool_any_work_on(page) {
        let _ = pool_wake_parked_only_on(page, tag);
    }
}

/// Remaining detached OS threads available under the shared `PoolTasks` + `std.rt.OffPoolTasks` budget
/// in `BLK_BUDGET_OFF` minus `BLK_BUDGET_USED_OFF + 1` (unlimited when `BLK_BUDGET_OFF == 0`), plus
/// retired threads awaiting their join: [[shared_budget_try_reserve]] reclaims those by joining.
pub(crate) fn shared_budget_room_on(page: Page) -> u64 {
    let budget: u64 = page.w64(BLK_BUDGET_OFF).load(rt::sync::Ordering::SeqCst);
    if budget == 0 {
        return POOL_MAX_SLOTS;
    }
    let used: u64 = page
        .w64(BLK_BUDGET_USED_OFF)
        .load(rt::sync::Ordering::SeqCst);
    sub_sat_u64(budget, used.wrapping_add(1)).wrapping_add(pool_retired_count_on(page))
}

/// Retired joinable threads on `page` still holding a budget unit (`0` on a synthetic page).
#[inline]
pub(crate) fn pool_retired_count_on(page: Page) -> u64 {
    page.w64(POOL_RETIRED_COUNT_OFF)
        .load(rt::sync::Ordering::SeqCst)
}

/// Atomically reserves one detached OS-thread slot in `BLK_BUDGET_USED_OFF` before spawning.
/// Slot 0 occupies the implicit `+ 1`, so when `BLK_BUDGET_OFF != 0` only `used + 1 < budget` wins.
/// A retired thread's unit is taken over first ([[pool_reap_one_retired]]: the join proves the
/// thread exited, and its unit moves to this reservation unchanged), so `BLK_BUDGET_USED_OFF`
/// never dips between a reap and a re-reservation (no other reserver or notifier sees phantom
/// room), and every reservation keeps the retired ring drained, rescue thread or not.
pub fn shared_budget_try_reserve(page: Page) -> bool {
    if page.is_none() {
        return true;
    }
    if pool_retired_count_on(page) != 0 && pool_reap_one_retired(page) {
        return true;
    }
    let budget: u64 = page.w64(BLK_BUDGET_OFF).load(rt::sync::Ordering::SeqCst);
    loop {
        let used: u64 = page
            .w64(BLK_BUDGET_USED_OFF)
            .load(rt::sync::Ordering::SeqCst);
        if budget != 0 && used.wrapping_add(1) >= budget {
            break pool_reap_one_retired(page);
        }
        let (_, won): (u64, bool) = page.w64(BLK_BUDGET_USED_OFF).compare_exchange(
            used,
            used.wrapping_add(1),
            rt::sync::Ordering::SeqCst,
            rt::sync::Ordering::Relaxed,
        );
        if won {
            break true;
        }
    }
}

/// Drops one unit from `BLK_BUDGET_USED_OFF` (saturating at `0`) without notifying anyone: only
/// [[pool_budget_release_woke]] calls it, which notifies once afterwards.
pub(crate) fn shared_budget_release_raw(page: Page) {
    if page.is_none() {
        return;
    }
    loop {
        let used: u64 = page
            .w64(BLK_BUDGET_USED_OFF)
            .load(rt::sync::Ordering::SeqCst);
        if used == 0 {
            return;
        }
        let (_, won): (u64, bool) = page.w64(BLK_BUDGET_USED_OFF).compare_exchange(
            used,
            used.wrapping_sub(1),
            rt::sync::Ordering::SeqCst,
            rt::sync::Ordering::Relaxed,
        );
        if won {
            return;
        }
    }
}

/// The one way shared OS-thread budget is given back: drops `n` units from `BLK_BUDGET_USED_OFF`
/// and notifies both pools that room grew. Strictly wake-only (atomics and futex wakes: zero
/// allocation, zero locks, zero spawns), so every caller may use it, including abort and trap
/// cleanup and code holding the spawn or blocking lock: blocking waiters are woken whenever a
/// blocking spawn is deferred or a waiter is registered, parked compute carriers are woken (or a
/// deferred handoff armed) when queued compute work remains, and the rescue thread
/// ([[pool_rescue_wake]]) is asked to start whatever the freed room now allows.
pub fn pool_budget_release(page: Page, n: u64) {
    let _ = pool_budget_release_woke(page, n);
}

/// [[pool_budget_release]], answering whether it woke the blocking waiters (so a caller that must
/// wake them anyway does not wake them twice).
pub(crate) fn pool_budget_release_woke(page: Page, n: u64) -> bool {
    if page.is_none() || n == 0 {
        return false;
    }
    for _ in 0u64..n {
        shared_budget_release_raw(page);
    }
    pool_budget_freed_notify(page)
}

/// Wake-only notification half of [[pool_budget_release]]: blocking waiters are woken only while
/// queued blocking jobs exist (room can only help a job that still needs a worker). Whether it
/// woke them.
pub(crate) fn pool_budget_freed_notify(page: Page) -> bool {
    os::fence(rt::sync::Ordering::SeqCst);
    let queued: bool = page.w64(BLK_QUEUED_OFF).load(rt::sync::Ordering::SeqCst) != 0;
    let deferred: bool = page
        .w64(BLK_SPAWN_DEFERRED_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0;
    let waiters: bool = page.w32(BLK_WAITERS_OFF).load(rt::sync::Ordering::SeqCst) != 0;
    let wake: bool = queued && (deferred || waiters);
    if wake {
        let _ = page
            .w32(BLK_DONE_WAKE_OFF)
            .fetch_add(1, rt::sync::Ordering::SeqCst);
        os::wake_all(page.w32(BLK_DONE_WAKE_OFF));
    }
    // A replacement refused for want of a unit is due the moment one comes back.
    if page
        .w64(POOL_REPLACE_PENDING_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0
    {
        let r: u64 = page
            .w64(POOL_SPAWN_RETRY_NS_OFF)
            .load(rt::sync::Ordering::SeqCst);
        if r > 1 {
            let _ = page.w64(POOL_SPAWN_RETRY_NS_OFF).compare_exchange(
                r,
                1,
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::Relaxed,
            );
        }
    }
    pool_notify_budget_freed_wake_only(page);
    pool_rescue_wake(page);
    wake
}

/// Reserves a shared-budget slot for detached carrier `slot` (idempotent if already held).
pub(crate) fn pool_budget_try_reserve_slot(page: Page, slot: u64) -> bool {
    if page.is_none() || slot == 0 || slot >= POOL_MAX_SLOTS {
        return false;
    }
    let ha: Word = page_mask_word_at(page, POOL_BUDGET_HELD_OFF, CH_BUDGET_HELD_OFF, slot >> 6u64);
    if ha.is_none() {
        return false;
    }
    let bit_i: u64 = slot & 63;
    if (ha.r64().load(rt::sync::Ordering::SeqCst) & 1u64.wrapping_shl(bit_i as u32)) != 0 {
        return true;
    }
    if !shared_budget_try_reserve(page) {
        return false;
    }
    let _ = pool_mark_bit(ha, bit_i, true);
    true
}

/// Releases detached carrier `slot`'s shared-budget reservation at most once (a reservation whose
/// thread never started). Whether it released.
pub(crate) fn pool_budget_release_slot(page: Page, slot: u64) -> bool {
    if page.is_none() || slot == 0 || slot >= POOL_MAX_SLOTS {
        return false;
    }
    if !pool_slot_mark_bit(page, POOL_BUDGET_HELD_OFF, CH_BUDGET_HELD_OFF, slot, false) {
        return false;
    }
    pool_budget_release(page, 1);
    true
}

/// Moves detached carrier `slot`'s reservation off the slot onto its retiring OS thread (so the
/// slot may be reused at once) without releasing it: the thread's [[pool_thread_exit_hook]] gives it
/// back only after the kernel thread exits. Whether the slot held one.
pub(crate) fn pool_budget_transfer_slot(page: Page, slot: u64) -> bool {
    if page.is_none() || slot == 0 || slot >= POOL_MAX_SLOTS {
        return false;
    }
    pool_slot_mark_bit(page, POOL_BUDGET_HELD_OFF, CH_BUDGET_HELD_OFF, slot, false)
}

/// Whether `page` is a real pool page ([[pool_page]] or [[pool_start]] stamped its identity): only
/// such pages are never unmapped, so only they receive retired thread handles or a rescue thread.
#[inline]
pub(crate) fn pool_page_is_real(page: Page) -> bool {
    !page.is_none()
        && page
            .w64(POOL_PAGE_GEN_OFF)
            .load(rt::sync::Ordering::Acquire)
            != 0
}

/// Whether `page` is the pool of this process, and no page a test made or put in its place.
#[inline]
pub(crate) fn pool_page_is_live(page: Page) -> bool {
    pool_page_is_real(page)
        && page.addr() == os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)
}

/// Hands retired joinable thread handle `h` (still holding one budget unit) to `page`'s ring.
/// Lock-free and allocation-free. The handle is published before it is counted, so a reaper that
/// takes a count token ([[pool_reap_one_retired]]) always finds a handle waiting. `false` when the
/// ring is full.
#[cold]
pub fn pool_retired_push(page: Page, h: u64) -> bool {
    if page.is_none() || h == 0 {
        return false;
    }
    for i in 0u64..POOL_RETIRED_SLOTS {
        if page
            .w64(POOL_RETIRED_RING_OFF.wrapping_add((i << 3)))
            .compare_exchange(
                0,
                h,
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::Relaxed,
            )
            .1
        {
            let _ = page
                .w64(POOL_RETIRED_COUNT_OFF)
                .fetch_add(1, rt::sync::Ordering::SeqCst);
            return true;
        }
    }
    false
}

/// Joins one retired thread from `page`'s ring (it pushed its handle as its very last act, so
/// the join waits only for the kernel thread to finish exiting, never on a Blood lock). The reaped
/// thread's budget unit passes to the caller unchanged, which keeps it (a reservation,
/// [[shared_budget_try_reserve]]) or gives it back through [[pool_budget_release]]
/// ([[pool_reap_retired]]). A count token is taken before a handle, and a unit passes on only once
/// the join proved the thread gone: `pthread_join` returning `0` (retried on `EINTR`), or `ESRCH`
/// (no such thread is left to run), or `WaitForSingleObject` signalled on the thread's creation
/// handle. The caller's own handle, and a handle whose join fails for any other reason, goes back
/// to the ring with its unit still charged (never released for a thread that may still run, never
/// dropped while it may still be joined). A Windows handle the kernel rejects outright
/// (`WAIT_FAILED` with `ERROR_INVALID_HANDLE`) proves nothing about its thread: it is dropped
/// (neither closed nor waited on again, so no reaper spins on it) and its unit stays charged.
/// Whether one was reaped.
#[cold]
pub fn pool_reap_one_retired(page: Page) -> bool {
    if page.is_none() {
        return false;
    }
    let count_a: Word = page.word(POOL_RETIRED_COUNT_OFF);
    loop {
        let c: u64 = count_a.r64().load(rt::sync::Ordering::Acquire);
        if c == 0 {
            return false;
        }
        if count_a
            .r64()
            .compare_exchange(
                c,
                c.wrapping_sub(1),
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::Relaxed,
            )
            .1
        {
            break;
        }
    }
    let h: u64 = pool_retired_take(page);
    if h == 0 {
        let _ = count_a.r64().fetch_add(1, rt::sync::Ordering::SeqCst);
        return false;
    }
    let os: u8 = target_os() as u8;
    if os < 2 {
        let me: u64 = os::tsys_self_id();
        if h == me {
            let _ = pool_retired_push(page, h);
            return false;
        }
        let rc: i32 = {
            let mut tries: u64 = 0;
            loop {
                let r: i32 = os::tsys_join(h);
                if r == libc::EINTR && tries < 64 {
                    {
                        tries = tries.wrapping_add(1);
                        continue;
                    };
                }
                break r;
            }
        };
        if rc == 0 || rc == libc::ESRCH {
            return true;
        }
        let _ = pool_retired_push(page, h);
        false
    } else if os == 2 {
        let waited: u32 = 0;
        if waited == WIN_WAIT_OBJECT_0 {
            let _ = 0u32;
            return true;
        }
        // A handle the kernel rejects outright (`ERROR_INVALID_HANDLE`) can never prove its thread
        // exited: dropped without closing it, its unit stays charged. Any other failure keeps it
        // for a later reap.
        if waited == WIN_WAIT_FAILED && 0 == WIN_ERROR_INVALID_HANDLE {
            return false;
        }
        let _ = pool_retired_push(page, h);
        false
    } else {
        false
    }
}

/// Takes one published handle out of `page`'s retired ring for a reaper holding a count token
/// (one is guaranteed to be there, since a handle is counted only after it is published), or `0`
/// after a bounded number of empty scans (a corrupted count: the caller gives its token back).
#[cold]
pub fn pool_retired_take(page: Page) -> u64 {
    for _ in 0u64..POOL_RETIRED_SLOTS {
        for i in 0u64..POOL_RETIRED_SLOTS {
            let a: Word = page.word(POOL_RETIRED_RING_OFF.wrapping_add((i << 3)));
            let h: u64 = a.r64().load(rt::sync::Ordering::Acquire);
            if h != 0
                && a.r64()
                    .compare_exchange(
                        h,
                        0,
                        rt::sync::Ordering::SeqCst,
                        rt::sync::Ordering::Relaxed,
                    )
                    .1
            {
                return h;
            }
        }
    }
    0
}

/// Joins every retired thread on `page` and gives their units back through the common notifying
/// release ([[pool_budget_release]]), once for the whole batch.
#[cold]
pub fn pool_reap_retired(page: Page) -> u64 {
    let mut n: u64 = 0;
    while pool_reap_one_retired(page) {
        loop {
            let u: u64 = page
                .w64(BLK_BUDGET_USED_OFF)
                .load(rt::sync::Ordering::SeqCst);
            if u == 0 {
                break;
            }
            if page
                .w64(BLK_BUDGET_USED_OFF)
                .compare_exchange(
                    u,
                    u.wrapping_sub(1),
                    rt::sync::Ordering::SeqCst,
                    rt::sync::Ordering::Relaxed,
                )
                .1
            {
                break;
            }
        }
        n = n.wrapping_add(1);
    }
    if n != 0 {
        let _ = pool_budget_freed_notify(page);
    }
    n
}

/// Hands retired thread handle `h` to `page`'s ring; when the ring is full, first reaps another
/// retired thread (never this one, which is still running) and gives its unit back. Whether `h`
/// is now in the ring.
pub(crate) fn pool_retired_push_or_make_room(page: Page, h: u64) -> bool {
    if pool_retired_push(page, h) {
        return true;
    }
    if pool_reap_one_retired(page) {
        pool_budget_release(page, 1);
    }
    pool_retired_push(page, h)
}

/// The last act of every pool-owned OS thread. It first joins the threads that retired before it
/// on a real page (each pushed its handle as its very last act, so the join waits only for a kernel
/// exit), so a page with no rescue thread (one only `std.rt.OffPoolTasks` or [[pool_width]] ever started)
/// keeps at most one unjoined thread. A thread that still owes a budget unit then hands a joinable
/// handle to itself to `page`'s retired ring (its `pthread_t` on POSIX, its own creation handle on
/// Windows, [[TLS_WIN_THREAD_HANDLE]]), so the unit is released only after a reaper's
/// `pthread_join` or `WaitForSingleObject` proves the kernel thread exited (never joined by
/// itself, never inside trap cleanup), and wakes whoever that room may help
/// ([[pool_retired_notify]]). On a synthetic page, or with nothing owed, it detaches itself (closes
/// its handle on Windows) and releases at once. On a real page a unit is never released while the
/// thread runs: a ring that stays full (or, on Windows, a thread with no creation handle) leaves it
/// charged (the next reservation still finds room through other reaps). The reap and the push
/// run under the exit-reap spin word ([[pool_exit_reap_lock]]) so concurrent exits never leave
/// several threads unjoined. Never blocks on a Blood lock or allocates.
pub(crate) fn pool_thread_exit_hook(page: Page, owes: bool) {
    let os: u8 = target_os() as u8;
    let real: bool = pool_page_is_real(page);
    // This thread's own creation handle (a pool-created Windows thread), taken exactly once.
    let wh: u64 = if os == 2 {
        os::tls_get(TLS_WIN_THREAD_HANDLE)
    } else {
        0
    };
    if wh != 0 {
        os::tls_set(TLS_WIN_THREAD_HANDLE, 0);
    }
    if real && os <= 2 {
        // Exits are serialized from the reap through the push: every handle in the ring belongs to
        // a thread past its own reap (it only notifies and exits after unlocking), so this join can
        // never wait on a thread joining this one, and a concurrent exit always finds this thread's
        // handle and joins it. At most one exited thread is left unjoined, never several.
        pool_exit_reap_lock(page);
        if pool_retired_count_on(page) != 0 {
            let _ = pool_reap_retired(page);
        }
        let pushed: bool = owes && pool_exit_push_self(page, wh);
        pool_exit_reap_unlock(page);
        if pushed {
            pool_retired_notify(page);
            return;
        }
        if os == 2 {
            // Nothing owed, or the handle never reached the ring (none was had, or the ring stayed
            // full): a unit owed stays charged rather than passing on while this thread still runs.
            if wh != 0 {
                let _ = 0u32;
            }
            return;
        }
    } else if os == 2 {
        if wh != 0 {
            let _ = 0u32;
        }
        if owes {
            pool_budget_release(page, 1);
        }
        return;
    }
    if os >= 3 {
        if owes {
            pool_budget_release(page, 1);
        }
        return;
    }
    // POSIX with no handle in the ring: detach. A unit owed on a real page stays charged (a ring
    // that stayed full: the thread may still run); on a synthetic page it is returned at once.
    let h: u64 = os::tsys_self_id();
    os::tsys_detach(h);
    if owes && !real {
        pool_budget_release(page, 1);
    }
}

/// Takes `page`'s exit-reap lock ([[POOL_EXIT_REAP_OFF]]): a plain spin word held only by an
/// exiting pool thread across its reap and its own push, never across a Blood lock or a wait on a
/// thread that could be waiting for it.
pub(crate) fn pool_exit_reap_lock(page: Page) {
    let a: Word = page.word(POOL_EXIT_REAP_OFF);
    {
        let mut spins: u64 = 0;
        loop {
            if a.r64().load(rt::sync::Ordering::Relaxed) == 0
                && a.r64()
                    .compare_exchange(
                        0,
                        1,
                        rt::sync::Ordering::SeqCst,
                        rt::sync::Ordering::Relaxed,
                    )
                    .1
            {
                break;
            }
            if spins < 32 {
                pool_spin_pause(spins & 7);
            } else {
                os::yield_now();
            }
            {
                spins = spins.wrapping_add(1);
                continue;
            };
        }
    }
}

pub(crate) fn pool_exit_reap_unlock(page: Page) {
    page.w64(POOL_EXIT_REAP_OFF)
        .store(0, rt::sync::Ordering::SeqCst);
}

/// Hands a joinable handle to the calling, exiting thread to `page`'s retired ring: its
/// `pthread_t` on POSIX, its creation handle `wh` on Windows (`0`: none, never pushed), and
/// `false` on single-threaded WASM. Whether it is there now; on failure the caller still owns `wh`.
pub(crate) fn pool_exit_push_self(page: Page, wh: u64) -> bool {
    let os: u8 = target_os() as u8;
    if os < 2 {
        let h: u64 = os::tsys_self_id();
        pool_retired_push_or_make_room(page, h)
    } else if os == 2 {
        wh != 0 && pool_retired_push_or_make_room(page, wh)
    } else {
        false
    }
}

/// An exiting thread just handed its handle (and its unit) to `page`'s retired ring: room for a
/// reservation now exists. Asks the rescue thread for a pass, and when something is waiting for
/// that room (queued compute work, a budget-deferred blocking spawn, a refused replacement) wakes
/// it as a release would ([[pool_budget_freed_notify]]). Wake-only.
pub(crate) fn pool_retired_notify(page: Page) {
    os::fence(rt::sync::Ordering::SeqCst);
    if page
        .w64(BLK_SPAWN_DEFERRED_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0
        || page
            .w64(POOL_REPLACE_PENDING_OFF)
            .load(rt::sync::Ordering::SeqCst)
            != 0
        || pool_any_work_on(page)
    {
        let _ = pool_budget_freed_notify(page);
    } else {
        pool_rescue_wake(page);
    }
}

/// [[pool_thread_exit_hook]] for a worker context: its page (the root when it never learned one)
/// and whether it retired owing a budget unit (`WCTX_OWES`, cleared here so it is paid once).
/// Only a pool-created thread (`spawned`) detaches itself or hands over its handle.
pub(crate) fn pool_worker_ctx_exit(ctx_a: Ctx, spawned: bool) {
    let p0: u64 = ctx_a.w64(WCTX_PAGE).get();
    let page: Page = if p0 != 0 {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        unsafe { Page::at(p0) }
    } else {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) }
    };
    let owes: bool = ctx_a.w64(WCTX_OWES).get() != 0;
    ctx_a.w64(WCTX_OWES).set(0);
    if spawned {
        pool_thread_exit_hook(page, owes);
    } else if owes {
        // Run on a thread the pool never created (a test driving the body): nothing to join.
        pool_budget_release(page, 1);
    }
}

/// Asks `page`'s rescue thread for a pass: one store, one atomic increment and one futex wake.
/// Zero allocations, zero locks, zero thread creation, so it is safe inside abort and trap cleanup,
/// under the spawn lock, and in wake-only unlock paths.
pub fn pool_rescue_wake(page: Page) {
    if page.is_none() {
        return;
    }
    page.w32(POOL_RESCUE_NEEDED_OFF)
        .store(1, rt::sync::Ordering::SeqCst);
    let _ = page
        .w32(POOL_RESCUE_GEN_OFF)
        .fetch_add(1, rt::sync::Ordering::SeqCst);
    if page
        .w64(POOL_RESCUE_STATE_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0
    {
        os::wake_one(page.w32(POOL_RESCUE_GEN_OFF));
    }
}

/// [[pool_rescue_wake]] from a spawn path that may be running inside the rescue thread's own pass:
/// skipped there (the pass sleeps until the deadline it is waiting on) and when a pass is already
/// requested, so a backoff that blocks a spawn never turns into a pass-wakes-pass loop.
pub(crate) fn pool_rescue_wake_from_peer(page: Page) {
    if page.is_none()
        || page
            .w64(POOL_RESCUE_TID_OFF)
            .load(rt::sync::Ordering::SeqCst)
            == os::pool_tid()
    {
        return;
    }
    if page
        .w32(POOL_RESCUE_NEEDED_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0
    {
        return;
    }
    pool_rescue_wake(page);
}

/// Whether a `budget` of OS threads (`0` = unlimited) is wide enough for a rescue thread beside the
/// `cap` carriers a pool may advertise: at least two units above them (slot 0's implicit unit included).
/// The thread itself takes no unit: the others may all come to need it, so they must not use up its place,
/// and it must not keep one of them from starting. Once alive it never leaves (waits parked indefinitely
/// rely on it). A budget too tight for it runs without one, and every wait is then sliced by the watchdog
/// ([[pool_host_wait_slice_ns]], [[pool_wait_slice_ns_on]]).
#[inline]
pub(crate) fn pool_rescue_budget_has_room(budget: u64, cap: u64) -> bool {
    budget == 0 || (budget > cap && budget.wrapping_sub(cap) > 1)
}

/// Desired base runnable-token target before clamping to `cap` or applying Linux `cpu.max`:
/// explicit `BLOOD_THREADS` (`limit != 0`) sets it directly (capped at [[POOL_MAX_SLOTS]]),
/// otherwise one per available CPU (`cpus`, capped at [[POOL_MAX_SLOTS]]).
#[inline]
pub(crate) fn pool_base_want(cpus: u64, limit: u64) -> u64 {
    let raw: u64 = if limit != 0 { limit } else { cpus };
    if raw > POOL_MAX_SLOTS {
        POOL_MAX_SLOTS
    } else {
        raw
    }
}

/// Initial runnable-token target requested before clamping to `cap`: starts from
/// [[pool_base_want]] (`limit` when `BLOOD_THREADS` is set, else `cpus`) and narrows by
/// `quota_cpus` only when `limit == 0` and `eff_budget` has headroom to launch the rescue/Clotmon
/// thread (otherwise a later `cpu.max` scale-up could never be observed, stranding the pool narrow).
#[inline]
pub(crate) fn pool_initial_want(
    cpus: u64,
    limit: u64,
    quota_cpus: u64,
    eff_budget: u64,
    cap: u64,
) -> u64 {
    let base_want: u64 = pool_base_want(cpus, limit);
    let rescue_ok: bool = pool_rescue_budget_has_room(eff_budget, cap);
    if limit == 0 && rescue_ok && quota_cpus > 0 && quota_cpus < base_want {
        quota_cpus
    } else {
        base_want
    }
}

/// [[pool_rescue_budget_has_room]] for the budget and the carriers of `page`.
pub(crate) fn pool_rescue_budget_ok(page: Page) -> bool {
    let budget: u64 = page.w64(BLK_BUDGET_OFF).load(rt::sync::Ordering::SeqCst);
    if budget == 0 {
        return true;
    }
    let base_cap: u64 = page
        .w64(POOL_BASE_CAP_OFF)
        .load(rt::sync::Ordering::Acquire);
    let w: u64 = page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire);
    pool_rescue_budget_has_room(budget, base_cap.max(w))
}

/// Carrier slots a pool may advertise under an OS-thread `budget` (slot 0 included): for tiny
/// budgets (`<= 5`), keeps every unit so minimal pools (e.g. `1..=4` carriers or a 5-slot server)
/// do not shrink; for `budget >= 6`, leaves 2 units to `std.rt.OffPoolTasks` workers, the margin
/// [[pool_rescue_budget_has_room]] asks for, before capping at [[POOL_MAX_SLOTS]], so bounded budgets
/// (such as containers with `pids.max` of 64 or 256, or default 1..=16 CPU budgets of 256) keep Clotmon
/// and quota pacing alive.
#[inline]
pub(crate) fn pool_cap_for_budget(budget: u64) -> u64 {
    if budget <= 5 {
        return POOL_MAX_SLOTS.min(budget);
    }
    POOL_MAX_SLOTS.min(budget.wrapping_sub(2))
}

/// Whether `page`'s rescue thread is up and parked or running a pass (not booting or stopping).
#[inline]
pub(crate) fn pool_rescue_alive(page: Page) -> bool {
    !page.is_none()
        && page
            .w64(POOL_RESCUE_STATE_OFF)
            .load(rt::sync::Ordering::SeqCst)
            == 2
}

/// Launches `page`'s rescue thread inside a `JobSys.run` trap firewall, unless one is there or another
/// caller is launching it (`POOL_RESCUE_STATE_OFF`, `0 -> 1`). Answers whether the system refused the
/// thread, now or less than [[POOL_RESCUE_RETRY_NS]] ago. Direct intrinsics and [[rt_try_run_masked]] only:
/// registered in `compiler.unit_name_is_step_uncounted` so no step-budget trap can strand state `1`.
#[cold]
pub fn pool_rescue_start_commit(page: Page, now_ns: u64) -> bool {
    if now_ns
        < page
            .w64(POOL_RESCUE_RETRY_NS_OFF)
            .load(rt::sync::Ordering::SeqCst)
    {
        return true;
    }
    if !page
        .w64(POOL_RESCUE_STATE_OFF)
        .compare_exchange(
            0,
            1,
            rt::sync::Ordering::SeqCst,
            rt::sync::Ordering::Relaxed,
        )
        .1
    {
        return false;
    }
    let rc = Words::new([0, 0, 0, 0, 0]);
    // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
    let rc_a: Env = unsafe { Env::of(&rc) };
    let tls: Tls = Tls::here();
    let prev_pb: u64 = tls.w64(TLS_PENDING_BOX).get();
    let prev_pd: u64 = tls.w64(TLS_PENDING_DROP).get();
    tls.w64(TLS_PENDING_BOX).set(0);
    tls.w64(TLS_PENDING_DROP).set(0);
    os::rt_try_run_masked_of(
        os::parts(&mut || {
            let _ = spawn_worker_raw(page.addr() | POOL_RESCUE_ARG_TAG, rc_a.addr());
        }),
        UNWIND_LOCK_SPAWN,
        tls.w64(TLS_FLAGS).get() & TLS_FLAG_UNWIND_LOCKS_MASK,
    );
    if tls.w64(TLS_JOB_TRAP_CODE).get() != 0 {
        tls.w64(TLS_JOB_TRAP_CODE).set(0);
    }
    tls.w64(TLS_PENDING_BOX).set(prev_pb);
    tls.w64(TLS_PENDING_DROP).set(prev_pd);
    let created: bool = rc_a.w64(0).load(rt::sync::Ordering::SeqCst) != 0;
    let _ = std::hint::black_box::<u64>(rc_a.addr());
    if created {
        page.w64(POOL_RESCUE_RETRY_NS_OFF)
            .store(0, rt::sync::Ordering::SeqCst);
        return false;
    }
    let next_retry: u64 = if now_ns > 0xFFFF_FFFF_FFFF_FFFFu64.wrapping_sub(POOL_RESCUE_RETRY_NS) {
        0xFFFF_FFFF_FFFF_FFFF
    } else {
        now_ns.wrapping_add(POOL_RESCUE_RETRY_NS)
    };
    page.w64(POOL_RESCUE_RETRY_NS_OFF)
        .store(next_retry, rt::sync::Ordering::SeqCst);
    page.w64(POOL_RESCUE_STATE_OFF)
        .store(0, rt::sync::Ordering::SeqCst);
    true
}

/// Starts `page`'s rescue thread once (before the first carrier spawn of the live root pool, retried
/// from later ones and [[pool_block_hint]] while it is off), only when the shared OS-thread budget is wide
/// enough for it ([[pool_rescue_budget_ok]]): otherwise it stays off and waiters fall back to bounded
/// slices ([[pool_retry_slice_ns_on]], [[pool_host_wait_slice_ns]]). Answers `false` only when the system
/// refused the thread ([[pool_rescue_start_commit]]). One that another caller is starting counts as there.
pub(crate) fn pool_rescue_start(page: Page) -> bool {
    if !pool_page_is_live(page) {
        return true;
    }
    if page
        .w64(POOL_RESCUE_STATE_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0
    {
        return true;
    }
    !pool_rescue_budget_ok(page) || !pool_rescue_start_commit(page, os::monotonic_ns())
}

/// Retries the lazy rescue thread start from outside the spawn path (a host wait's handoff, every
/// bounded-slice retry): only while it is off and carriers exist, without waiting on the spawn lock.
pub(crate) fn pool_rescue_try_start(page: Page) {
    if !pool_page_is_real(page) {
        return;
    }
    if page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire) < 2 {
        return;
    }
    let _ = pool_rescue_start(page);
}

/// Asks `page`'s rescue thread to exit (tests; a live process pool never stops it).
pub fn pool_rescue_stop(page: Page) {
    if page.is_none() {
        return;
    }
    let _ = page.w64(POOL_RESCUE_STATE_OFF).compare_exchange(
        2,
        3,
        rt::sync::Ordering::SeqCst,
        rt::sync::Ordering::Relaxed,
    );
    let _ = page.w64(POOL_RESCUE_STATE_OFF).compare_exchange(
        1,
        3,
        rt::sync::Ordering::SeqCst,
        rt::sync::Ordering::Relaxed,
    );
    pool_rescue_wake(page);
}

/// One rescue pass on `page`, from a thread that holds no slot, no token and no job: joins retired
/// threads (releasing their budget), then re-runs the compute handoff when queued work exists
/// (waking a parked carrier or spawning one, probing an expired spawn-failure backoff, retrying a
/// failed last-worker replacement, and replacing dead carriers once the cap is exhausted), then
/// starts budget-deferred blocking workers. Never runs a job.
pub(crate) fn pool_rescue_pass(page: Page) {
    let _ = pool_reap_retired(page);
    os::pool_retire_stranded_if_flagged(page);
    if page.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire) == POOL_RUNNING
        && page.addr() == os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)
        && pool_any_work_on(page)
    {
        if pool_replace_due(page) {
            let _ = pool_try_spawn_replacement_guarded(page, false);
        }
        let sp: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
        if sp < 2 || !pool_has_live_worker_on(page, sp) {
            let _ = pool_ensure_first_worker_on(page);
        }
        pool_p_handoff(page);
        pool_rescue_replace_dead(page);
    }
    // Deferred blocking spawns; after a failed start only once its backoff elapsed
    // ([[blocking_spawn_due]]), so a release never turns into a retry spin and a failure never
    // suppresses the retry for good.
    if blocking_spawn_due(page) {
        blocking_wake_capacity_at(page);
    }
}

/// When queued compute work still has no free carrier, spawn room remains ([[pool_spawn_room_on]]), and the carrier
/// cap is exhausted only because dead carriers occupy slots, spawns one bounded replacement past the
/// cap ([[pool_try_spawn_replacement_at]] with `force`).
pub(crate) fn pool_rescue_replace_dead(page: Page) {
    let sp: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
    let w: u64 = page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire);
    if sp < w || sp < 2 {
        return;
    }
    // A failed forced replacement waits out its backoff (no tight respawn loop under EAGAIN).
    if page
        .w64(POOL_REPLACE_PENDING_OFF)
        .load(rt::sync::Ordering::Acquire)
        != 0
        && !pool_replace_due(page)
    {
        return;
    }
    if pool_live_detached_count_on(page, sp) + 1 >= sp {
        return;
    }
    if pool_spawn_room_on(page, pool_p_limit_on(page), sp, w) == 0
        || pool_need_spawn_on(page, sp) == 0
    {
        return;
    }
    let _ = pool_try_spawn_replacement_guarded(page, true);
}

/// How long the rescue thread may sleep (`0`: until woken). While a spawn-retry deadline is armed
/// and still ahead it sleeps exactly until it, queued work or not (work queued meanwhile behind the
/// backoff gets its retry on time even if nobody wakes this thread), never shorter than
/// [[POOL_SPAWN_BACKOFF_MIN_NS]] so a probe that cannot run yet never spins. Once the deadline has
/// passed: [[POOL_SPAWN_BACKOFF_MIN_NS]] while work waits (the pass just probed; a failure re-arms
/// a later deadline), else the deadline is cleared when nothing is left to recover, or left armed
/// for the next enqueuer to probe itself ([[pool_spawn_may_recover]]), and it sleeps until woken.
/// A blocking spawn retry still ahead ([[blocking_spawn_retry_wait_ns]]) caps the sleep too.
pub(crate) fn pool_rescue_sleep_ns(page: Page) -> u64 {
    let c: u64 = pool_rescue_compute_sleep_ns(page);
    let b: u64 = blocking_spawn_retry_wait_ns(page);
    if c == 0 {
        b
    } else if b == 0 || c < b {
        c
    } else {
        b
    }
}

/// [[pool_rescue_sleep_ns]] for the compute pool's own spawn-retry deadline alone.
pub(crate) fn pool_rescue_compute_sleep_ns(page: Page) -> u64 {
    // Read before the deadline: an abort that arms a replacement after this moves it.
    let e0: u64 = pool_replace_epoch(page);
    let retry_at: u64 = page
        .w64(POOL_SPAWN_RETRY_NS_OFF)
        .load(rt::sync::Ordering::SeqCst);
    if retry_at == 0 {
        return 0;
    }
    let now: u64 = os::monotonic_ns();
    if now < retry_at {
        let left: u64 = retry_at.wrapping_sub(now);
        if left < POOL_SPAWN_BACKOFF_MIN_NS {
            return POOL_SPAWN_BACKOFF_MIN_NS;
        }
        return left;
    }
    if pool_any_work_on(page) {
        return POOL_SPAWN_BACKOFF_MIN_NS;
    }
    let base_cap: u64 = page
        .w64(POOL_BASE_CAP_OFF)
        .load(rt::sync::Ordering::Acquire);
    let cur_w: u64 = page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire);
    let replace: bool = page
        .w64(POOL_REPLACE_PENDING_OFF)
        .load(rt::sync::Ordering::Acquire)
        != 0;
    if base_cap <= cur_w
        && !replace
        && page
            .w64(POOL_SPAWN_RETRY_NS_OFF)
            .compare_exchange(
                retry_at,
                0,
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::Relaxed,
            )
            .1
    {
        // The snapshot may be stale: since it, an abort may have armed a replacement (moving the
        // epoch), or a shrink armed a deadline a budget release then made due at the same value.
        // Neither may be left pending with no deadline (nothing would ever retry it): put a due one
        // back and come round again.
        os::fence(rt::sync::Ordering::SeqCst);
        let base2: u64 = page.w64(POOL_BASE_CAP_OFF).load(rt::sync::Ordering::SeqCst);
        let w2: u64 = page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::SeqCst);
        if pool_replace_epoch(page) != e0
            || base2 > w2
            || page
                .w64(POOL_REPLACE_PENDING_OFF)
                .load(rt::sync::Ordering::SeqCst)
                != 0
        {
            let _ = page.w64(POOL_SPAWN_RETRY_NS_OFF).compare_exchange(
                0,
                1,
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::Relaxed,
            );
            return POOL_SPAWN_BACKOFF_MIN_NS;
        }
    }
    0
}

/// Returns the address of `slot`'s 128-byte-isolated stats line on `page`, or `0` if out of
/// range or its chunk is not yet mapped.
#[inline]
pub(crate) fn pool_slot_stats_addr(page: Page, slot: u64) -> Stats {
    if page.is_none() {
        return Stats::NONE;
    }
    if slot < POOL_SLOTS {
        Stats::within(page.part(
            POOL_SLOT_STATS_OFF.wrapping_add(slot.wrapping_mul(POOL_SLOT_STATS_STRIDE)),
            Stats::BYTES,
        ))
    } else if slot < POOL_MAX_SLOTS {
        let ch: Chunk = pool_chunk_at(page, slot >> 6u64);
        if ch.is_none() {
            Stats::NONE
        } else {
            Stats::within(ch.part(
                CH_SLOT_STATS_OFF.wrapping_add((slot & 63).wrapping_mul(POOL_SLOT_STATS_STRIDE)),
                Stats::BYTES,
            ))
        }
    } else {
        Stats::NONE
    }
}

/// Clears `slot`'s pending preemption flag without dirtying an already-zero cache line.
#[inline]
pub(crate) fn pool_preempt_clear_slot(st_a: Stats) {
    if st_a.w64(ST_PREEMPT).load(rt::sync::Ordering::Relaxed) != 0 {
        st_a.w64(ST_PREEMPT).store(0, rt::sync::Ordering::Release);
    }
}

/// Binds `TLS_PREEMPT_PTR` to `slot`'s process-lifetime `ST_PREEMPT` word when `page` is the real
/// stamped global root pool page (never a synthetic test page), and clears it to `0` on any
/// ineligible rebinding so a cached pointer can never outlive its backing allocation.
#[inline]
pub(crate) fn pool_preempt_bind(page: Page, slot: u64, clear_flag: bool) {
    if os::steps() != 0 {
        return;
    }
    if pool_page_is_live(page) {
        let st_a: Stats = pool_slot_stats_addr(page, slot);
        if !st_a.is_none() {
            if clear_flag {
                pool_preempt_clear_slot(st_a);
            }
            os::tls_set(TLS_PREEMPT_PTR, st_a.word(ST_PREEMPT).addr());
            return;
        }
    }
    os::tls_set(TLS_PREEMPT_PTR, 0);
}

/// Clears any pending flag at `TLS_PREEMPT_PTR`, detaches the pointer, and drops
/// `TLS_FLAG_PREEMPT_ACTIVE` and `PROF_TLS_ACTIVE` on worker exit or slot scrub.
#[inline]
pub(crate) fn pool_preempt_unbind() {
    if os::steps() == 0 {
        // SAFETY: the number is a line of the page or of a chunk.
        let pp: Stats = unsafe { Stats::at(os::tls_get(TLS_PREEMPT_PTR)) };
        if !pp.is_none() {
            pool_preempt_clear_slot(pp);
        }
        os::tls_set(TLS_PREEMPT_PTR, 0);
    }
    os::tls_clear_reent_flags(TLS_FLAG_PREEMPT_ACTIVE | PROF_TLS_ACTIVE);
}

/// Scans `0..min(spawned, POOL_MAX_SLOTS)` from the single rescue/Clotmon thread: when `queued` is
/// true, flags any runnable `P`-holding slot whose `ST_COMPLETED` has not moved for at least
/// [[POOL_PREEMPT_QUANTUM_NS]]. Clears tracking timestamps and any stale pending `ST_PREEMPT` flag
/// (without dirtying already-zero lines) when backlog drains, a slot loses `P` or blocks (odd
/// `DQ_BLK_GEN`), or `ST_COMPLETED` advances before the previous request was consumed.
pub(crate) fn pool_preempt_scan(page: Page, now_ns: u64, queued: bool) {
    if page.is_none() || now_ns == 0 {
        return;
    }
    let sp_raw: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
    let sp: u64 = if sp_raw > POOL_MAX_SLOTS {
        POOL_MAX_SLOTS
    } else {
        sp_raw
    };
    for s in 0u64..sp {
        let st_a: Stats = pool_slot_stats_addr(page, s);
        if st_a.is_none() {
            continue;
        }
        if !queued || !pool_slot_chunk_ready(page, s) || !pool_slot_holds_p(page, s) {
            if pool_ld(st_a.word(ST_PREEMPT_SINCE_NS)) != 0 {
                pool_st(st_a.word(ST_PREEMPT_SINCE_NS), 0);
            }
            pool_preempt_clear_slot(st_a);
            continue;
        }
        let dq: Dq = page_deque_at(page, s);
        if (dq.w64(DQ_BLK_GEN).load(rt::sync::Ordering::Acquire) & 1) != 0 {
            if pool_ld(st_a.word(ST_PREEMPT_SINCE_NS)) != 0 {
                pool_st(st_a.word(ST_PREEMPT_SINCE_NS), 0);
            }
            pool_preempt_clear_slot(st_a);
            continue;
        }
        let done: u64 = st_a.w64(ST_COMPLETED).load(rt::sync::Ordering::Relaxed);
        let prev_done: u64 = pool_ld(st_a.word(ST_PREEMPT_LAST_DONE));
        let since: u64 = pool_ld(st_a.word(ST_PREEMPT_SINCE_NS));
        if done != prev_done {
            pool_st(st_a.word(ST_PREEMPT_LAST_DONE), done);
            pool_st(st_a.word(ST_PREEMPT_SINCE_NS), now_ns);
            pool_preempt_clear_slot(st_a);
        } else if since == 0 || now_ns < since {
            pool_st(st_a.word(ST_PREEMPT_SINCE_NS), now_ns);
        } else if now_ns.wrapping_sub(since) >= POOL_PREEMPT_QUANTUM_NS {
            pool_st(st_a.word(ST_PREEMPT_SINCE_NS), now_ns);
            st_a.w64(ST_PREEMPT).store(1, rt::sync::Ordering::Release);
        }
    }
}

/// Bare-runtime cooperative preemption slow path called from compiler-emitted loop-backedge
/// safepoints (`declare void @blood_rt_preempt_poll() cold noinline`).
///
/// Yields the current OS thread in place via [[enter_blocking]] + `park_u32_timeout` +
/// [[exit_blocking]] (never migrating the task or interleaving another task onto this stack,
/// thread ID, or cached worker arena). Skips (leaving `ST_PREEMPT` set for the next safe point)
/// while re-entered (`TLS_FLAG_PREEMPT_ACTIVE`), holding any internal pool spinlock
/// (`unwind_self_lock_mask` or `TLS_FLAG_UNWIND_LOCKS_MASK`), masked (`defer`/`errdefer`), inside
/// an `@export` boundary (`TLS_EXPORT_DEPTH != 0`, clearing `ST_PREEMPT` so loops inside `@export`
/// or `RtMode.Library` frames re-poll at most once per quantum instead of every backedge), or holding an unwind-tracked `Mutex` or hot
/// lease (note `TLS_HELD_MUTEX` and `TLS_HELD_HOT_LEASE` are linked only at `TLS_EXPORT_DEPTH != 0`;
/// in-place yield at depth 0 cannot self-deadlock or cross-unlock a user `Mutex`, at most adding
/// up to [[POOL_PREEMPT_YIELD_NS]] of hold latency without writing TLS on the uncontended lock fast
/// path). Only parks when [[block_token_held]] is true (passive tokens retire immediately). Because
/// [[exit_blocking]] retakes `P` without blocking, a replacement carrier running another long job
/// can temporarily run alongside this carrier until the next job boundary.
#[cold]
pub fn pool_preempt_poll() {
    if os::steps() != 0 {
        return;
    }
    let fl: u64 = os::tls_get(TLS_FLAGS);
    if (fl & (TLS_FLAG_PREEMPT_ACTIVE | TLS_FLAG_UNWIND_LOCKS_MASK)) != 0 {
        return;
    }
    let pp: u64 = os::tls_get(TLS_PREEMPT_PTR);
    if pp == 0
        // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
        || unsafe { Word::at(pp) }
            .r64()
            .load(rt::sync::Ordering::Acquire)
            == 0
    {
        return;
    }
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let page: Page =
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) };
    if !pool_page_is_real(page) || unwind_self_lock_mask(page) != 0 {
        return;
    }
    if (os::tls_get(TLS_MASK_DEPTH) & TLS_MASK_DEPTH_MASK) != 0 {
        return;
    }
    if os::tls_get(TLS_EXPORT_DEPTH) != 0 {
        // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
        unsafe { Word::at(pp) }
            .r64()
            .store(0, rt::sync::Ordering::Release);
        return;
    }
    if os::tls_get(TLS_HELD_MUTEX) != 0 {
        return;
    }
    if os::tls_get(264) != 0 {
        return;
    }
    // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
    unsafe { Word::at(pp) }
        .r64()
        .store(0, rt::sync::Ordering::Release);
    os::tls_set(TLS_FLAGS, fl | TLS_FLAG_PREEMPT_ACTIVE);
    {
        let tok: BlockToken = enter_blocking(BlockKind::Readiness);
        if block_token_held(tok) {
            let cell = Words::new([0, 0, 0, 0, 0]);
            // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
            let ca: Env = unsafe { Env::of(&cell) };
            park_u32_timeout(ca.w32(0), 0u32, POOL_PREEMPT_YIELD_NS, 0);
            let _ = std::hint::black_box::<u64>(ca.addr());
        }
        exit_blocking(tok);
    }
    os::tls_set(
        TLS_FLAGS,
        os::tls_get(TLS_FLAGS) & (TLS_FLAG_PREEMPT_ACTIVE ^ 0xFFFF_FFFF_FFFF_FFFF),
    );
}

/// Increments `slot`'s completed-job counter (owner-only relaxed load/store, zero RMWs) or the
/// cold external atomic counter when the thread has no slot.
#[inline]
pub(crate) fn pool_stat_completed_inc(page: Page, slot: u64) {
    if page.is_none() {
        return;
    }
    let st: Stats = pool_slot_stats_addr(page, slot);
    if !st.is_none() {
        st.w64(ST_COMPLETED).store(
            pool_ld(st.word(ST_COMPLETED)).wrapping_add(1),
            rt::sync::Ordering::Relaxed,
        );
    } else {
        let _ = page
            .w64(POOL_EXT_COMPLETED_OFF)
            .fetch_add(1, rt::sync::Ordering::Relaxed);
    }
}

/// Sum of `ST_COMPLETED` (plus `POOL_EXT_COMPLETED_OFF`) and `ST_TAKEN` across every initialized
/// chunk on `page` in a single pass (relaxed).
pub(crate) fn pool_stats_totals(page: Page) -> (u64, u64) {
    let mut completed = page
        .w64(POOL_EXT_COMPLETED_OFF)
        .load(rt::sync::Ordering::Relaxed);
    let mut taken: u64 = 0;
    let nchunks = pool_chunk_count(page);
    for ci in 0..nchunks {
        let base = if ci == 0 {
            page.word(POOL_SLOT_STATS_OFF)
        } else {
            let ch = pool_chunk_at(page, ci);
            if ch.is_none() {
                continue;
            }
            ch.word(CH_SLOT_STATS_OFF)
        };
        for si in 0..POOL_SLOTS {
            // SAFETY: the number is a line of the page or of a chunk.
            let line: Stats = unsafe {
                Stats::at(
                    base.addr()
                        .wrapping_add(si.wrapping_mul(POOL_SLOT_STATS_STRIDE)),
                )
            };
            completed =
                completed.wrapping_add(line.w64(ST_COMPLETED).load(rt::sync::Ordering::Relaxed));
            taken = taken.wrapping_add(line.w64(ST_TAKEN).load(rt::sync::Ordering::Relaxed));
        }
    }
    (completed, taken)
}

pub(crate) fn pool_stats_completed_total(page: Page) -> u64 {
    pool_stats_totals(page).0
}

/// The second half of [[thread_look]] on Linux. `false` when the system does not say.
pub(crate) fn linux_thread_ready(clock: u64) -> bool {
    if !cfg!(target_os = "linux") {
        return false;
    }
    // Above its three low bits a thread's clock id is the complement of the kernel's thread id.
    let tid: i32 = (clock as u32 as i32 >> 3) ^ -1;
    // `tid (name) state ..`, where the name may hold any character.
    let stat: Str = os::telemetry_read_small(rt::text(&[&"/proc/self/task/", &tid, &"/stat"]));
    let name_end: u64 = match rt::text::rfind(&stat, ")") {
        Ok(v) => v,
        Err(_) => return false,
    };
    name_end + 2 < stat.len() as u64 && stat.as_bytes()[(name_end + 2) as usize] == b'R'
}

/// Leaves `clock` in the stats line `st` of the slot its thread now has.
pub(crate) fn pool_slot_leave_clock(st: Stats, clock: u64) {
    os::thread_clock_drop(st.w64(ST_CPU_CLOCK).swap(clock, rt::sync::Ordering::AcqRel));
}

/// Samples every token holder on `page`. Answers how many are stalled: since the last sample they
/// ended no queued job and took no token. And how many of those are asleep, in a call the runtime was not
/// told about: they also used next to no CPU, and are not waiting for one. Only the rescue thread calls it.
pub(crate) fn pool_sample_holders(page: Page) -> (u64, u64) {
    let mut stalled: u64 = 0;
    let mut asleep: u64 = 0;
    for ci in 0u64..pool_chunk_count(page) {
        let ma: Word = page_mask_word_at(page, POOL_P_MASK_OFF, CH_P_MASK_OFF, ci);
        if ma.is_none() {
            continue;
        }
        {
            let mut held: u64 = ma.r64().load(rt::sync::Ordering::Acquire);
            loop {
                if held == 0 {
                    break;
                }
                let slot: u64 = (ci << 6u64).wrapping_add(held.trailing_zeros() as u64);
                let st: Stats = pool_slot_stats_addr(page, slot);
                let moves: u64 =
                    pool_ld(st.word(ST_COMPLETED)).wrapping_add(pool_ld(st.word(ST_TAKEN)));
                // A thread new in the slot drops the clock it finds there, so it finds none while this looks by it.
                let clock: u64 = st.w64(ST_CPU_CLOCK).swap(0, rt::sync::Ordering::AcqRel);
                let (cpu, ready) = os::thread_look(clock);
                if clock != 0
                    && !st
                        .w64(ST_CPU_CLOCK)
                        .compare_exchange(
                            0,
                            clock,
                            rt::sync::Ordering::AcqRel,
                            rt::sync::Ordering::Relaxed,
                        )
                        .1
                {
                    os::thread_clock_drop(clock);
                }
                if moves == pool_ld(st.word(ST_MOVES)) {
                    stalled = stalled.wrapping_add(1);
                    let before: u64 = pool_ld(st.word(ST_CPU_NS));
                    let idle: bool = !ready
                        && cpu != 0
                        && before != 0
                        && cpu.wrapping_sub(before) < POOL_AWAKE_CPU_NS;
                    // Whoever gave its token away meanwhile may sleep: the runtime knows about that wait.
                    if idle
                        && !linux_thread_ready(clock)
                        && pool_slot_holds_p_seqcst(page, slot)
                        && moves
                            == pool_ld(st.word(ST_COMPLETED))
                                .wrapping_add(pool_ld(st.word(ST_TAKEN)))
                    {
                        asleep = asleep.wrapping_add(1);
                    }
                }
                pool_st(st.word(ST_MOVES), moves);
                pool_st(st.word(ST_CPU_NS), cpu);
                {
                    held = held & held.wrapping_sub(1);
                    continue;
                };
            }
        }
    }
    (stalled, asleep)
}

/// How many tokens `page` should have on loan beyond its `target`, given how many it has (`lent`) and
/// whether jobs wait while no token is free (`starved`).
///
/// A thread in a blocking call the runtime was not told about keeps its token. When every token sits
/// in such a call, the job that would end the wait may be queued behind them for ever. So the pool may
/// hold one token more than it has stalled holders. Each loan stands in for a holder that sleeps, so a
/// program that computes gets none (where the system hides which threads wait for a CPU, it may get one
/// while a busy machine gives them no turn). A loan is made only when jobs wait for it, and goes back as
/// soon as fewer are due.
pub(crate) fn pool_lent_due(page: Page, target: u64, lent: u64, starved: bool) -> u64 {
    let (stalled, asleep) = pool_sample_holders(page);
    let due: u64 = asleep.min(sub_sat_u64(stalled.wrapping_add(1), target));
    if starved || due < lent { due } else { lent }
}

/// Puts on loan what [[pool_lent_due]] says. The rescue thread's next pass, asked for here, puts a new
/// token to use; one that is no longer on loan goes back at a job boundary ([[pool_p_over]]).
pub(crate) fn pool_lend(page: Page, target: u64, lent: u64, starved: bool) {
    let due: u64 = pool_lent_due(page, target, lent, starved);
    if due == lent {
        return;
    }
    page.w64(POOL_LENT_OFF)
        .store(due, rt::sync::Ordering::SeqCst);
    if due > lent {
        page.w32(POOL_RESCUE_NEEDED_OFF)
            .store(1, rt::sync::Ordering::SeqCst);
    }
}

/// Wakes the rescue thread when Clotmon is explicitly disarmed (`CLOTMON_STATE_DISARMED`) on the
/// live root page, relying on a `SeqCst` RMW on `POOL_P_MASK_OFF` just executed by the caller
/// (paired with [[pool_rescue_loop]]'s `SeqCst` store of `CLOTMON_STATE_DISARMED` -> fence -> load).
/// Leaving `0` (unstarted/synthetic) un-nudged avoids touching synthetic test pages.
#[inline]
pub(crate) fn pool_clotmon_nudge_after_seqcst(page: Page) {
    if !page.is_none()
        && page.addr() == os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)
        && page
            .w32(POOL_CLOTMON_ARMED_OFF)
            .load(rt::sync::Ordering::SeqCst)
            == CLOTMON_STATE_DISARMED
    {
        pool_rescue_wake_from_peer(page);
    }
}

/// Remaining sleep until `wake_at` (ns), floored at `1 ms` and capped at `230 ms` (returning
/// `230 ms` when `wake_at <= now_ns`), keeping Clotmon aligned with its jittered epoch.
#[inline]
pub(crate) fn pool_clotmon_ctl_sleep_ns(now_ns: u64, wake_at: u64) -> u64 {
    let ctl_rem = wake_at.saturating_sub(now_ns);
    if ctl_rem == 0 || ctl_rem > POOL_CLOTMON_EPOCH_BASE_NS {
        POOL_CLOTMON_EPOCH_BASE_NS
    } else if ctl_rem < 1_000_000 {
        1_000_000
    } else {
        ctl_rem
    }
}

/// Clears `perf_cpus` before feeding a live telemetry snapshot into `Clotmon` so its unthrottled
/// entitlement matches [[pool_start]]'s `cpu_count()` on hybrid hosts (for example Apple Silicon
/// where `hw.perflevel0.logicalcpu < hw.ncpu`). Leaving `perf_cpus` set drops `POOL_TARGET_OFF`
/// on Clotmon's first tick whenever `BLOOD_THREADS` is unset, idling non-level-0 cores and stranding
/// spin-barrier callers sized from an earlier [[pool_width]] read. Cgroup `cpu.max` quotas, steal,
/// PSI pressure, and `jobserver_ceiling` stay intact.
#[inline]
pub(crate) fn pool_clotmon_ctl_snap(snap: &TelemetrySnapshot) -> TelemetrySnapshot {
    let mut out = snap.clone();
    out.perf_cpus = 0;
    out
}

/// Computes the idle-armed rescue sleep aligned to the remaining time until Clotmon's jittered
/// controller epoch (`230 +- 23 ms`), floored at `1 ms` and capped at `230 ms`, so jittered epochs
/// shorter than `230 ms` are not pushed out to `~460 ms` by a flat clamp.
#[inline]
pub(crate) fn pool_clotmon_sleep_ns(now_ns: u64, tick: &ClotmonTick) -> u64 {
    if !tick.armed || tick.next_sleep_ns == 0 {
        return 0;
    }
    let min_sleep: u64 = pool_clotmon_ctl_sleep_ns(now_ns, tick.next_ctl_ns);
    if tick.next_sleep_ns < min_sleep {
        min_sleep
    } else {
        tick.next_sleep_ns
    }
}

/// Minimum non-zero park slice (1 ms) used when `POOL_KEEPALIVE_NS_OFF` encodes `0 ns`, so a
/// non-highest eligible carrier (or one racing `POOL_SPAWN_LOCK_OFF`) sleeps briefly instead of
/// busy-looping at 100% CPU under hard memory pressure.
pub(crate) const CARRIER_IDLE_MIN_NS: u64 = 1_000_000;

/// Encodes `keepalive_ns` for `POOL_KEEPALIVE_NS_OFF` (`0` = unset, `1` = `0 ns` -> floor [[CARRIER_IDLE_MIN_NS]]).
#[inline]
pub(crate) fn pool_keepalive_encode(keepalive_ns: u64) -> u64 {
    let clamped: u64 = if keepalive_ns < CARRIER_IDLE_NS {
        keepalive_ns
    } else {
        CARRIER_IDLE_NS
    };
    clamped.wrapping_add(1)
}

/// Effective idle-carrier keep-alive (ns) on `page`, defaulting to [[CARRIER_IDLE_NS]] when unset
/// and floored at [[CARRIER_IDLE_MIN_NS]] when encoded as `0 ns` (avoiding busy-spins or infinite park).
#[inline]
pub(crate) fn pool_keepalive_ns_on(page: Page) -> u64 {
    let raw: u64 = page
        .w64(POOL_KEEPALIVE_NS_OFF)
        .load(rt::sync::Ordering::Acquire);
    if raw == 0 {
        return CARRIER_IDLE_NS;
    }
    let v: u64 = raw.wrapping_sub(1);
    if v < CARRIER_IDLE_MIN_NS {
        CARRIER_IDLE_MIN_NS
    } else if v < CARRIER_IDLE_NS {
        v
    } else {
        CARRIER_IDLE_NS
    }
}

/// Applies `applied` to `POOL_TARGET_OFF` under hint-free `POOL_SPAWN_LOCK_OFF`, clamped to
/// `1..=min(lim, base_target, width)` and skipped while an `EAGAIN` spawn-failure backoff is active.
/// With a width set through `BLOOD_THREADS` (`lim`) it only ever brings that width back: jobs that
/// wait for each other were started because `Tasks.width()` had room for all of them, so narrowing
/// it under them hangs them.
/// Unlocks via [[pool_spawn_unlock_and_recheck]] so contending `try_spawn` dirty flags are not dropped.
pub(crate) fn pool_apply_ctl_target_with(
    page: Page,
    applied: u64,
    lim: u64,
    is_root: bool,
) -> bool {
    if page.is_none() || applied == 0 {
        return false;
    }
    if page
        .w64(POOL_SPAWN_RETRY_NS_OFF)
        .load(rt::sync::Ordering::Acquire)
        != 0
    {
        return false;
    }
    mutex_lock_no_hint_at(
        page.w32(POOL_SPAWN_LOCK_OFF),
        page.w64(POOL_SPAWN_OWNER_OFF),
    );
    let grew: bool = if page
        .w64(POOL_SPAWN_RETRY_NS_OFF)
        .load(rt::sync::Ordering::Acquire)
        != 0
    {
        false
    } else {
        let w_cap: u64 = page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire);
        let bt: u64 = page
            .w64(POOL_BASE_TARGET_OFF)
            .load(rt::sync::Ordering::Acquire);
        let ceil0: u64 = if lim != 0 && lim < w_cap { lim } else { w_cap };
        let ceil_t: u64 = if bt != 0 && bt < ceil0 { bt } else { ceil0 };
        if ceil_t == 0 {
            false
        } else {
            let next_t: u64 = if lim != 0 || applied > ceil_t {
                ceil_t
            } else {
                applied
            };
            let prev_t: u64 = pool_target_on(page);
            if next_t != prev_t {
                page.w64(POOL_TARGET_OFF)
                    .store(next_t, rt::sync::Ordering::SeqCst);
                next_t > prev_t
            } else {
                false
            }
        }
    };
    pool_spawn_unlock_and_recheck(page, is_root);
    grew
}

pub(crate) fn pool_apply_ctl_target(page: Page, applied: u64) -> bool {
    let lim: u64 = os::root(ROOT_POOL_LIMIT).load(rt::sync::Ordering::Acquire);
    let is_root: bool = page.addr() == os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire);
    pool_apply_ctl_target_with(page, applied, lim, is_root)
}

/// Baseline Clotmon controller epoch length (230 ms).
pub(crate) const POOL_CLOTMON_EPOCH_BASE_NS: u64 = 230_000_000;

/// Process CPU threshold (per mille of one CPU) below which [[pool_rescue_loop]] skips
/// procfs/cgroupfs sampling while no work is queued, no width probe is pending, no tokens are
/// lent, and memory pressure is clear.
pub(crate) const POOL_IDLE_SAMPLE_CPU_PM: u64 = 100;

pub(crate) const POOL_IDLE_SAMPLE_MIN_NS: u64 = POOL_CLOTMON_EPOCH_BASE_NS * 2;

pub(crate) const POOL_IDLE_SAMPLE_MAX_NS: u64 = 5_000_000_000;

/// Ceiling between full host-telemetry refreshes while `p_held != 0` under quiet CPU (so a
/// dynamic quota shrunk below [[POOL_IDLE_SAMPLE_CPU_PM]] is still observed in bounded time).
pub(crate) const POOL_IDLE_REFRESH_NS: u64 = 60_000_000_000;

/// Whether process CPU usage over `(prev_now_ns, prev_cpu_ns) -> (now_ns, cur_cpu_ns)` stayed
/// below [[POOL_IDLE_SAMPLE_CPU_PM]] (10% of one CPU). Fails open (`false`) when either reading
/// is unavailable (`0`), monotonic time did not advance, or CPU time went backwards.
#[inline]
pub(crate) fn pool_idle_cpu_quiet(
    prev_now_ns: u64,
    prev_cpu_ns: u64,
    now_ns: u64,
    cur_cpu_ns: u64,
) -> bool {
    if prev_cpu_ns == 0 || cur_cpu_ns == 0 || now_ns <= prev_now_ns || cur_cpu_ns < prev_cpu_ns {
        return false;
    }
    let dt_ns = now_ns.wrapping_sub(prev_now_ns);
    let d_cpu_ns = cur_cpu_ns.wrapping_sub(prev_cpu_ns);
    telemetry_mul_div(d_cpu_ns, 1000, dt_ns) < POOL_IDLE_SAMPLE_CPU_PM
}

/// Exponential idle telemetry probe backoff (`460 ms` .. `5 s`) while the pool has no backlog and
/// process CPU stays quiet.
#[inline]
pub(crate) fn pool_idle_sample_backoff_ns(prev_ns: u64) -> u64 {
    if prev_ns == 0 {
        return POOL_IDLE_SAMPLE_MIN_NS;
    }
    let doubled = prev_ns << 1;
    if doubled < prev_ns || doubled > POOL_IDLE_SAMPLE_MAX_NS {
        POOL_IDLE_SAMPLE_MAX_NS
    } else {
        doubled
    }
}

/// Publishes Clotmon's `state` word on `page` with `SeqCst` ordering; [[pool_rescue_loop]] is its
/// sole writer while running.
#[inline]
pub(crate) fn pool_clotmon_publish(page: Page, state: u32) {
    page.w32(POOL_CLOTMON_ARMED_OFF)
        .store(state, rt::sync::Ordering::SeqCst);
}

/// Switches `POOL_CLOTMON_ARMED_OFF` back to `CLOTMON_STATE_ARMED` when currently
/// `CLOTMON_STATE_DISARMED`, leaving `0`, `ARMED`, `ARMED_IDLE`, and `BACKOFF` untouched.
#[inline]
pub(crate) fn pool_clotmon_rearm_if_disarmed(page: Page) {
    // Sole writer while `pool_rescue_loop` runs, so `.Relaxed` reads its own latest store.
    if page
        .w32(POOL_CLOTMON_ARMED_OFF)
        .load(rt::sync::Ordering::Relaxed)
        == CLOTMON_STATE_DISARMED
    {
        pool_clotmon_publish(page, CLOTMON_STATE_ARMED);
    }
}

/// Inner rescue loop executed inside [[pool_rescue_main]]'s outer `rt_try_run` firewall.
pub(crate) fn pool_rescue_loop(page: Page) {
    let page_gen: u64 = pool_page_id_on(page);
    let mut cm_cfg = ClotmonConfig::default();
    cm_cfg.ctl.max_slots = POOL_MAX_SLOTS as u32;
    cm_cfg.ctl.mode = CtlMode::ObserveOnly;
    let mut clotmon: ClotmonState = ClotmonState::new(cm_cfg, page_gen);
    let mut prev_snap = TelemetrySnapshot {
        now_ns: 0,
        logical_cpus: 1,
        perf_cpus: 0,
        quota_us: 0,
        period_us: 100_000,
        nr_periods: 0,
        nr_throttled: 0,
        throttled_us: 0,
        psi_some_avg10_bp: 0,
        pids_max: 0,
        pids_current: 0,
        proc_cpu_ns: 0,
        cpu_total_ticks: 0,
        cpu_steal_ticks: 0,
        cpu_steal_pm: 0,
        mem_pressure_high: false,
        jobserver_ceiling: 0,
    };
    let mut has_prev = false;
    let mut mem_pressure = false;
    let mut single_core_quota = false;
    let mut last_ka_enc: u64 = 0;
    let mut sample_backoff_until: u64 = 0;
    let mut last_cpu_ns: u64 = 0;
    let mut last_cpu_at_ns: u64 = 0;
    let mut last_taken: u64 = 0;
    let mut has_taken = false;
    let mut idle_probe_ns: u64 = 0;
    let mut idle_probe_until: u64 = 0;
    let mut next_lend_ns: u64 = 0;
    let gen_a: Word = page.word(POOL_RESCUE_GEN_OFF);
    // A program that is done in a moment needs no pass and no sample of the system. Whoever asks for a pass ends the wait.
    let first: u32 = gen_a.r32().load(rt::sync::Ordering::SeqCst);
    if page
        .w32(POOL_RESCUE_NEEDED_OFF)
        .load(rt::sync::Ordering::SeqCst)
        == 0
        && page
            .w64(POOL_RESCUE_STATE_OFF)
            .load(rt::sync::Ordering::SeqCst)
            == 2
    {
        park_u32_timeout(gen_a.r32(), first, RESCUE_FIRST_NS, 0);
    }
    {
        if rt_try_run(os::parts(&mut || {
            let p: u64 = os::rt_alloc(std::mem::size_of::<TelemetrySnapshot>() as u64);
            pool_st(page.word(POOL_RESCUE_SNAP_OFF), p);
        })) != 0
        {
            os::not_translated("unwind_recover_self_locks");
        }
    }
    loop {
        let gen_: u32 = gen_a.r32().load(rt::sync::Ordering::SeqCst);
        // Clear `DISARMED` before dropping `POOL_RESCUE_NEEDED_OFF` so a waking pass never looks
        // disarmed while active, suppressing redundant `pool_p_retake` nudges mid-pass.
        if page
            .w32(POOL_RESCUE_NEEDED_OFF)
            .load(rt::sync::Ordering::SeqCst)
            != 0
        {
            pool_clotmon_rearm_if_disarmed(page);
            page.w32(POOL_RESCUE_NEEDED_OFF)
                .store(0, rt::sync::Ordering::SeqCst);
        }
        os::fence(rt::sync::Ordering::SeqCst);
        if page
            .w64(POOL_RESCUE_STATE_OFF)
            .load(rt::sync::Ordering::SeqCst)
            != 2
        {
            break;
        }
        if rt_try_run(os::parts(&mut || pool_rescue_pass(page))) != 0 {
            os::not_translated("unwind_recover_self_locks");
        }
        // Tick Clotmon (`CtlMode.ObserveOnly`), sampling host telemetry only on due jittered
        // ~230 ms epochs (and on the first pass) inside a trap firewall, updating
        // `POOL_SPIN_SUPPRESS_OFF`, and honoring starvation wakes inside `rt_try_run`.
        let mut cm_sleep: u64 = 0;
        let mut cm_disarmed: bool = false;
        let mut cm_armed_idle: bool = false;
        let mut cm_backoff = false;
        let mut cm_can_probe: bool = false;
        let now_ns: u64 = os::monotonic_ns();
        if now_ns != 0 && page.addr() == os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)
        {
            let p_held: u64 = pool_p_held_relaxed(page);
            let queued: bool = pool_any_work_on(page);
            let lent = pool_ld(page.word(POOL_LENT_OFF));
            let (completed, taken) = pool_stats_totals(page);
            let taken_moved = has_taken && taken != last_taken;
            let obs = ClotmonObs {
                runnable_ps: p_held as u32,
                queued_tasks: if queued { 1 } else { 0 },
                tasks_completed: completed,
                mem_pressure_high: mem_pressure,
                eagain_no_rewake: page
                    .w64(POOL_SPAWN_RETRY_NS_OFF)
                    .load(rt::sync::Ordering::Acquire)
                    != 0,
                blocked_ps: 0,
                mem_pressure_bp: 0,
                carrier_release_no_wake: false,
                mutex_contended: false,
                codel_min_wake_lag_ns: 0,
            };
            let snap_box: u64 = pool_ld(page.word(POOL_RESCUE_SNAP_OFF));
            // Skip procfs/cgroupfs sampling on an idle disarm tick once initialized; when work (or
            // a narrowed `pool_width() == 1` caller) nudges Clotmon, `controller_due` fires on time.
            let width_probe: bool = snap_box != 0
                && pool_narrowed_to_one_on(page)
                && page
                    .w32(POOL_WIDTH_PROBE_OFF)
                    .load(rt::sync::Ordering::SeqCst)
                    != 0;
            let active_telem = !has_prev || queued || width_probe || mem_pressure || lent != 0;
            if active_telem || (last_cpu_at_ns != 0 && now_ns < last_cpu_at_ns) {
                idle_probe_ns = 0;
                idle_probe_until = 0;
            }
            if !has_taken || now_ns >= idle_probe_until {
                last_taken = taken;
                has_taken = true;
            }
            let need_snap: bool = now_ns >= sample_backoff_until
                && (!has_prev
                    || ((p_held != 0 || queued || width_probe) && clotmon.controller_due(now_ns)));
            let refresh_due = has_prev
                && p_held != 0
                && sub_sat_u64(now_ns, prev_snap.now_ns) >= POOL_IDLE_REFRESH_NS;
            let sampled_ctl = if need_snap && snap_box != 0 {
                if active_telem || refresh_due {
                    idle_probe_ns = 0;
                    idle_probe_until = 0;
                    true
                } else if now_ns < idle_probe_until {
                    false
                } else {
                    let cur_cpu = os::proc_cpu_ns();
                    if cur_cpu != 0 && last_cpu_ns == 0 {
                        // Fresh wakeup after disarm: baseline process CPU and recheck after one
                        // backoff slice so a brief timed-wait return skips procfs/cgroupfs while
                        // sustained CPU work triggers sampling on the next check.
                        last_cpu_at_ns = now_ns;
                        last_cpu_ns = cur_cpu;
                        idle_probe_ns = pool_idle_sample_backoff_ns(0);
                        idle_probe_until = add_sat_u64(now_ns, idle_probe_ns);
                        false
                    } else if pool_idle_cpu_quiet(last_cpu_at_ns, last_cpu_ns, now_ns, cur_cpu) {
                        last_cpu_at_ns = now_ns;
                        last_cpu_ns = cur_cpu;
                        idle_probe_ns = pool_idle_sample_backoff_ns(idle_probe_ns);
                        idle_probe_until = add_sat_u64(now_ns, idle_probe_ns);
                        false
                    } else {
                        idle_probe_ns = 0;
                        idle_probe_until = 0;
                        true
                    }
                }
            } else {
                false
            };
            if sampled_ctl && width_probe {
                page.w32(POOL_WIDTH_PROBE_OFF)
                    .store(0, rt::sync::Ordering::SeqCst);
            }
            let tick: ClotmonTick = if sampled_ctl {
                let ok_a: u64 = snap_box;
                let trap: u8 = rt_try_run(os::parts(&mut || {
                    let s = telemetry_sample_host();
                    // SAFETY: the box was made for one snapshot, and only this thread uses it.
                    unsafe { os::put_snapshot(ok_a, s) };
                }));
                if trap == 0 {
                    // SAFETY: the box was made for one snapshot, and only this thread uses it.
                    let mut cur = unsafe { os::take_snapshot(snap_box) };
                    if has_prev {
                        cur.set_steal_since(&prev_snap);
                    }
                    cur = pool_clotmon_ctl_snap(&cur);
                    // A caller forced onto the serial path at `width == 1` cannot enqueue work;
                    // while it saturates its single token (>= `CTL_PROBE_BUSY_PM` = 850 permille),
                    // report backlog to `controller_step` only (not `clotmon.tick`'s starvation
                    // timer) so a mid-epoch throttle coinciding with a quota rise cannot strand it.
                    let dt_ns: u64 = if has_prev {
                        sub_sat_u64(cur.now_ns, prev_snap.now_ns)
                    } else {
                        0
                    };
                    let d_cpu_ns: u64 = if has_prev {
                        sub_sat_u64(cur.proc_cpu_ns, prev_snap.proc_cpu_ns)
                    } else {
                        0
                    };
                    let serial_busy: bool = width_probe
                        && !queued
                        && p_held <= 1
                        && !cur.mem_pressure_high
                        && dt_ns > 0
                        && telemetry_mul_div(d_cpu_ns, 1000, dt_ns) >= 850;
                    let t: ClotmonTick = if serial_busy {
                        let mut tk: ClotmonTick = clotmon.tick(now_ns, &obs);
                        if tk.ctl_due {
                            let ctl_obs: ClotmonObs = ClotmonObs {
                                runnable_ps: obs.runnable_ps,
                                queued_tasks: 1,
                                tasks_completed: obs.tasks_completed,
                                mem_pressure_high: obs.mem_pressure_high,
                                eagain_no_rewake: obs.eagain_no_rewake,
                                blocked_ps: 0,
                                mem_pressure_bp: 0,
                                carrier_release_no_wake: false,
                                mutex_contended: false,
                                codel_min_wake_lag_ns: 0,
                            };
                            let d: CtlDecision = clotmon.controller_step(now_ns, &cur, &ctl_obs);
                            tk.controller_stepped = true;
                            tk.ctl_mode = CtlMode::ObserveOnly;
                            tk.ctl_applied = d.applied_target;
                            tk.ctl_recommended = d.recommended_target;
                            tk.ctl_phase = d.phase;
                            tk.ctl_reason = d.reason;
                            tk.ctl_resized = d.resized;
                            tk.next_ctl_ns = add_sat_u64(now_ns, d.next_epoch_ns);
                        }
                        tk
                    } else {
                        clotmon.tick_with_snapshot(now_ns, &obs, &cur)
                    };
                    let d_thr: u64 = if has_prev {
                        cur.nr_throttled.saturating_sub(prev_snap.nr_throttled)
                    } else {
                        0
                    };
                    single_core_quota =
                        cur.quota_us > 0 && cur.period_us > 0 && cur.quota_us <= cur.period_us;
                    mem_pressure = cur.mem_pressure_high;
                    let suppress: u64 = if d_thr > 0 || mem_pressure || single_core_quota {
                        1
                    } else {
                        0
                    };
                    page.w64(POOL_SPIN_SUPPRESS_OFF)
                        .store(suppress, rt::sync::Ordering::Release);
                    last_cpu_at_ns = if cur.now_ns != 0 { cur.now_ns } else { now_ns };
                    last_cpu_ns = cur.proc_cpu_ns;
                    idle_probe_ns = 0;
                    idle_probe_until = 0;
                    prev_snap = cur;
                    has_prev = true;
                    t
                } else {
                    os::not_translated("unwind_recover_self_locks");
                    mem_pressure = false;
                    idle_probe_ns = 0;
                    idle_probe_until = 0;
                    sample_backoff_until = add_sat_u64(now_ns, POOL_CLOTMON_EPOCH_BASE_NS);
                    let keep_s: u64 = if single_core_quota { 1 } else { 0 };
                    page.w64(POOL_SPIN_SUPPRESS_OFF)
                        .store(keep_s, rt::sync::Ordering::Release);
                    clotmon.tick(now_ns, &obs)
                }
            } else {
                clotmon.tick(now_ns, &obs)
            };
            // `PoolTasks` runs jobs directly on OS carrier stacks with no preemption or safepoint
            // suspension, so Clotmon never takes `P` from a running carrier: clearing `P` without
            // suspending it would let `pool_p_handoff` wake/spawn past `pool_width`.
            // Blocking waits release `P` synchronously via `enter_blocking` / `pool_wait`.
            let ka_enc: u64 = pool_keepalive_encode(tick.keepalive_ns);
            if ka_enc != last_ka_enc {
                page.w64(POOL_KEEPALIVE_NS_OFF)
                    .store(ka_enc, rt::sync::Ordering::Release);
                last_ka_enc = ka_enc;
            }
            if tick.controller_stepped && tick.ctl_applied >= 1 {
                let applied_t: u64 = tick.ctl_applied as u64;
                if rt_try_run(os::parts(&mut || {
                    if pool_apply_ctl_target(page, applied_t) && pool_any_work_on(page) {
                        pool_p_handoff(page);
                    }
                })) != 0
                {
                    os::not_translated("unwind_recover_self_locks");
                }
            }
            // A carrier in a call the runtime was not told about keeps its `P`, so the pool lends another.
            let target: u64 = pool_target_on(page);
            if p_held < target {
                if lent != 0 {
                    page.w64(POOL_LENT_OFF).store(0, rt::sync::Ordering::SeqCst);
                }
            } else if (queued || lent != 0) && now_ns >= next_lend_ns {
                next_lend_ns = add_sat_u64(now_ns, POOL_LEND_EVERY_NS);
                let starved: bool = queued && p_held >= target.wrapping_add(lent);
                if rt_try_run(os::parts(&mut || pool_lend(page, target, lent, starved))) != 0 {
                    os::not_translated("unwind_recover_self_locks");
                }
            }
            if tick.starvation_wake && rt_try_run(os::parts(&mut || pool_p_handoff(page))) != 0 {
                os::not_translated("unwind_recover_self_locks");
            }
            let quiet_watch = !tick.armed
                && has_prev
                && snap_box != 0
                && !width_probe
                && (taken_moved || now_ns < idle_probe_until);
            if quiet_watch && now_ns >= idle_probe_until {
                // Tasks woke and blocked again without queueing work or holding `P` long enough to
                // keep Clotmon armed: hold in `BACKOFF` instead of disarming immediately so periodic
                // timed waits do not wake the rescue thread on every `pool_p_retake`. Reset backoff
                // if CPU was busy during the window so bursty workloads do not escalate to 5 s.
                let cur_cpu = os::proc_cpu_ns();
                if cur_cpu != 0 {
                    if last_cpu_ns != 0
                        && !pool_idle_cpu_quiet(last_cpu_at_ns, last_cpu_ns, now_ns, cur_cpu)
                    {
                        idle_probe_ns = 0;
                    }
                    last_cpu_at_ns = now_ns;
                    last_cpu_ns = cur_cpu;
                }
                idle_probe_ns = pool_idle_sample_backoff_ns(idle_probe_ns);
                idle_probe_until = add_sat_u64(now_ns, idle_probe_ns);
            }
            if !tick.armed {
                // Clear transient throttle/pressure suppression on idle disarm or quiet-watch;
                // keep it only when an active cgroup quota caps the process to <= 1 CPU.
                mem_pressure = false;
                if !quiet_watch {
                    last_cpu_at_ns = 0;
                    last_cpu_ns = 0;
                    idle_probe_ns = 0;
                    idle_probe_until = 0;
                }
                let keep: u64 = if single_core_quota { 1 } else { 0 };
                page.w64(POOL_SPIN_SUPPRESS_OFF)
                    .store(keep, rt::sync::Ordering::Release);
            }
            cm_can_probe = snap_box != 0 && (!has_prev || tick.next_ctl_ns != u64::MAX);
            let keep_armed = tick.armed
                || quiet_watch
                || (cm_can_probe
                    && pool_narrowed_to_one_on(page)
                    && page
                        .w32(POOL_WIDTH_PROBE_OFF)
                        .load(rt::sync::Ordering::SeqCst)
                        != 0);
            cm_disarmed = !keep_armed;
            let want_preempt: bool = queued && p_held != 0;
            pool_preempt_scan(page, now_ns, want_preempt);
            if tick.armed {
                cm_sleep = pool_clotmon_sleep_ns(now_ns, &tick);
                if queued && (cm_sleep == 0 || cm_sleep > POOL_PREEMPT_QUANTUM_NS) {
                    cm_sleep = POOL_PREEMPT_QUANTUM_NS;
                } else if !queued && idle_probe_until > now_ns {
                    if has_prev && p_held != 0 {
                        let refresh_at = add_sat_u64(prev_snap.now_ns, POOL_IDLE_REFRESH_NS);
                        if idle_probe_until > refresh_at {
                            idle_probe_until = refresh_at;
                        }
                    }
                    let idle_rem = sub_sat_u64(idle_probe_until, now_ns);
                    cm_sleep = if idle_rem < 1_000_000 {
                        1_000_000
                    } else {
                        idle_rem
                    };
                }
            } else if quiet_watch {
                let idle_rem = sub_sat_u64(idle_probe_until, now_ns);
                cm_sleep = if idle_rem < POOL_CLOTMON_EPOCH_BASE_NS {
                    POOL_CLOTMON_EPOCH_BASE_NS
                } else {
                    idle_rem
                };
            } else if keep_armed {
                let wake_at: u64 = if sample_backoff_until > tick.next_ctl_ns {
                    sample_backoff_until
                } else {
                    tick.next_ctl_ns
                };
                if !sampled_ctl && now_ns >= wake_at {
                    pool_clotmon_publish(page, CLOTMON_STATE_ARMED);
                    continue;
                }
                cm_sleep = pool_clotmon_ctl_sleep_ns(now_ns, wake_at);
            } else {
                cm_sleep = 0;
            }
            cm_armed_idle =
                keep_armed && !queued && (cm_sleep == 0 || cm_sleep > POOL_PREEMPT_QUANTUM_NS);
            cm_backoff = cm_armed_idle && (quiet_watch || cm_sleep > POOL_CLOTMON_EPOCH_BASE_NS);
            let cm_state: u32 = if !keep_armed {
                CLOTMON_STATE_DISARMED
            } else if cm_backoff {
                CLOTMON_STATE_BACKOFF
            } else if cm_armed_idle {
                CLOTMON_STATE_ARMED_IDLE
            } else {
                CLOTMON_STATE_ARMED
            };
            let pub_state = if cm_disarmed
                && page
                    .w32(POOL_RESCUE_NEEDED_OFF)
                    .load(rt::sync::Ordering::SeqCst)
                    != 0
            {
                CLOTMON_STATE_ARMED
            } else {
                cm_state
            };
            pool_clotmon_publish(page, pub_state);
        } else if now_ns == 0
            && page.addr() == os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)
            && page
                .w32(POOL_CLOTMON_ARMED_OFF)
                .load(rt::sync::Ordering::Relaxed)
                == CLOTMON_STATE_ARMED
        {
            // Monotonic clock returned 0 while armed (for example after leaving `DISARMED`); cap
            // each sleep to one epoch instead of parking indefinitely as `ARMED`.
            cm_sleep = POOL_CLOTMON_EPOCH_BASE_NS;
        }
        if page
            .w32(POOL_RESCUE_NEEDED_OFF)
            .load(rt::sync::Ordering::SeqCst)
            != 0
        {
            pool_clotmon_rearm_if_disarmed(page);
            continue;
        }
        let r_wait: u64 = pool_rescue_sleep_ns(page);
        let wait_ns: u64 = if r_wait == 0 {
            cm_sleep
        } else if cm_sleep == 0 || r_wait < cm_sleep {
            r_wait
        } else {
            cm_sleep
        };
        if wait_ns == 0 && cm_disarmed {
            // Best-effort refresh (not an exact atomic snapshot of `ST_TAKEN`) so startup
            // telemetry I/O cannot leave a stale count that turns a later wake into `BACKOFF`.
            // `fence(.SeqCst)` orders these `.Relaxed` loads before the `SeqCst` Dekker loads
            // below (preventing ARM64/LLVM from reordering `ldr` past `ldar`) and pairs with
            // `pool_clotmon_nudge_after_seqcst`, `pool_wake_or_spawn_on`, and
            // `pool_width_nudge_narrow`.
            let cur_taken = pool_stats_totals(page).1;
            os::fence(rt::sync::Ordering::SeqCst);
            if pool_p_held_seqcst(page) != 0
                || pool_any_work_on(page)
                || (cm_can_probe
                    && pool_narrowed_to_one_on(page)
                    && page
                        .w32(POOL_WIDTH_PROBE_OFF)
                        .load(rt::sync::Ordering::SeqCst)
                        != 0)
            {
                pool_clotmon_publish(page, CLOTMON_STATE_ARMED);
                continue;
            }
            last_taken = cur_taken;
        } else if (cm_armed_idle || cm_disarmed)
            && (wait_ns == 0 || wait_ns > POOL_PREEMPT_QUANTUM_NS)
        {
            // Dekker re-check paired with `pool_need_wake_after_seqcst` / `pool_wake_or_spawn_on`
            // (and `pool_clotmon_nudge_after_seqcst` for timed `DISARMED` sleeps, plus
            // `pool_width_nudge_narrow` on `DISARMED` and `BACKOFF` sleeps) so newly queued work
            // or a width probe wakes Clotmon promptly. When `cm_disarmed`, `cur_taken` is a
            // best-effort refresh (not an exact atomic snapshot of `ST_TAKEN`), ordered before
            // the `SeqCst` loads below by `fence(.SeqCst)`.
            let cur_taken = if cm_disarmed {
                pool_stats_totals(page).1
            } else {
                last_taken
            };
            os::fence(rt::sync::Ordering::SeqCst);
            let probe_wake = (cm_disarmed || cm_backoff)
                && cm_can_probe
                && pool_narrowed_to_one_on(page)
                && page
                    .w32(POOL_WIDTH_PROBE_OFF)
                    .load(rt::sync::Ordering::SeqCst)
                    != 0;
            if pool_any_work_on(page)
                || (cm_disarmed && pool_p_held_seqcst(page) != 0)
                || probe_wake
            {
                pool_clotmon_publish(page, CLOTMON_STATE_ARMED);
                continue;
            }
            if cm_disarmed {
                last_taken = cur_taken;
            }
        }
        if wait_ns == 0 {
            os::park(gen_a.r32(), gen_);
        } else {
            park_u32_timeout(gen_a.r32(), gen_, wait_ns, 0);
        }
    }
}

pub(crate) const POOL_RESCUE_BACKOFF_MIN_NS: u64 = 1_000_000;

pub(crate) const POOL_RESCUE_BACKOFF_MAX_NS: u64 = 100_000_000;

pub(crate) const POOL_RESCUE_BACKOFF_RESET_NS: u64 = 1_000_000_000;

/// Exponential trap backoff (`1 ms` .. `100 ms`), resetting to `1 ms` after at least `1 s` trap-free.
#[inline]
pub(crate) fn pool_rescue_trap_backoff_ns(prev_ns: u64, ran_ns: u64) -> u64 {
    if prev_ns == 0 || ran_ns >= POOL_RESCUE_BACKOFF_RESET_NS {
        return POOL_RESCUE_BACKOFF_MIN_NS;
    }
    let doubled: u64 = prev_ns << 1;
    if doubled > POOL_RESCUE_BACKOFF_MAX_NS {
        POOL_RESCUE_BACKOFF_MAX_NS
    } else {
        doubled
    }
}

/// Sleeps for `ns` on `POOL_RESCUE_STATE_OFF` while it remains `2` (so `POOL_RESCUE_GEN_OFF`
/// pokes cannot bypass consecutive-trap backoff, while shutdown returns promptly when state changes).
#[inline]
pub(crate) fn pool_rescue_backoff_sleep(page: Page, ns: u64) {
    let sa: Word = page.word(POOL_RESCUE_STATE_OFF);
    if sa.r64().load(rt::sync::Ordering::SeqCst) == 2 {
        park_u32_timeout(&LowerHalf(sa.r64()), 2, ns, 0);
    }
}

/// Minimal rescue loop without Clotmon or host telemetry: keeps reaping retired threads,
/// running deferred spawns, and servicing replacement requests while `POOL_RESCUE_STATE_OFF == 2`
/// after [[pool_rescue_loop]] traps, so waiters that disabled their watchdog slice stay serviced.
pub(crate) fn pool_rescue_minimal_loop(page: Page) {
    let gen_a: Word = page.word(POOL_RESCUE_GEN_OFF);
    let mut pass_backoff: u64 = 0;
    loop {
        let gen_: u32 = gen_a.r32().load(rt::sync::Ordering::SeqCst);
        page.w32(POOL_RESCUE_NEEDED_OFF)
            .store(0, rt::sync::Ordering::SeqCst);
        os::fence(rt::sync::Ordering::SeqCst);
        if page
            .w64(POOL_RESCUE_STATE_OFF)
            .load(rt::sync::Ordering::SeqCst)
            != 2
        {
            break;
        }
        if rt_try_run(os::parts(&mut || pool_rescue_pass(page))) != 0 {
            os::not_translated("unwind_recover_self_locks");
            pass_backoff = pool_rescue_trap_backoff_ns(pass_backoff, 0);
            pool_rescue_backoff_sleep(page, pass_backoff);
            continue;
        }
        pass_backoff = 0;
        if page
            .w32(POOL_RESCUE_NEEDED_OFF)
            .load(rt::sync::Ordering::SeqCst)
            != 0
        {
            continue;
        }
        let wait_ns: u64 = pool_rescue_sleep_ns(page);
        if wait_ns == 0 {
            os::park(gen_a.r32(), gen_);
        } else {
            park_u32_timeout(gen_a.r32(), gen_, wait_ns, 0);
        }
    }
}

/// Wakes every live slot currently marked in `POOL_PARKED_OFF` or `POOL_DEEP_PARKED_OFF` plus
/// `INJ_WAIT_WAKE_OFF` after `POOL_RESCUE_STATE_OFF` has been cleared to `0`, so any waiter that
/// observed state `2` and disabled its watchdog slice wakes to re-read state `0` and re-park with
/// a bounded watchdog timeout.
pub(crate) fn pool_rescue_wake_parked_waiters(page: Page) {
    os::fence(rt::sync::Ordering::SeqCst);
    let nchunks: u64 = pool_chunk_count(page);
    for ci in 0u64..nchunks {
        let pka: Word = page_mask_word_at(page, POOL_PARKED_OFF, CH_PARKED_OFF, ci);
        if pka.is_none() {
            continue;
        }
        let dead: u64 = page_mask_word_at(page, POOL_DEAD_OFF, CH_DEAD_OFF, ci)
            .r64()
            .load(rt::sync::Ordering::Acquire);
        let pk: u64 = pka.r64().load(rt::sync::Ordering::SeqCst);
        let dpk: u64 = page_mask_word_at(page, POOL_DEEP_PARKED_OFF, CH_DEEP_PARKED_OFF, ci)
            .r64()
            .load(rt::sync::Ordering::SeqCst);
        let base: u64 = ci << 6u64;
        {
            let mut rem: u64 = (pk | dpk) & (dead ^ 0xFFFF_FFFF_FFFF_FFFF);
            loop {
                if rem == 0 {
                    break;
                }
                let s: u64 = base.wrapping_add(rem.trailing_zeros() as u64);
                if page_deque_at(page, s)
                    .w64(DQ_WAIT_LIVE)
                    .load(rt::sync::Ordering::Acquire)
                    != 0
                {
                    let _ = rt_try_run(os::parts(&mut || pool_wake_slot_only(page, s)));
                }
                {
                    rem = rem & rem.wrapping_sub(1);
                    continue;
                };
            }
        }
    }
    let _ = rt_try_run(os::parts(&mut || {
        let _ = page
            .w32(INJ_WAIT_WAKE_OFF)
            .fetch_add(1, rt::sync::Ordering::SeqCst);
        pool_unwind_note_wake(page);
        os::wake_all(page.w32(INJ_WAIT_WAKE_OFF));
    }));
}

/// Frees the rescue thread's telemetry snapshot scratch box if allocated, clearing the slot first.
#[inline]
pub(crate) fn pool_rescue_free_snap(page: Page) {
    let sb: u64 = pool_ld(page.word(POOL_RESCUE_SNAP_OFF));
    pool_st(page.word(POOL_RESCUE_SNAP_OFF), 0);
    if sb != 0 {
        let _ = os::rt_try_free(sb);
    }
}

/// The rescue thread's entry point on `page` (its own argument, never re-read from `ROOT_POOL_PAGE`):
/// runs [[pool_rescue_loop]] inside an outer [[rt_try_run]] firewall. If Clotmon or telemetry ever
/// traps, releases self-held locks, frees `POOL_RESCUE_SNAP_OFF`, disables Clotmon/spin suppression,
/// and degrades in place to [[pool_rescue_minimal_loop]] while keeping `POOL_RESCUE_STATE_OFF == 2`.
/// On final exit (shutdown or clean minimal-loop return), runs [[worker_teardown]] and
/// [[pool_thread_exit_hook]], and then clears state to `0` and wakes parked waiters via
/// [[pool_rescue_wake_parked_waiters]].
pub(crate) fn pool_rescue_main(page: Page) -> u64 {
    os::tsys_thread_init();
    // Never enlisted as slot 0 or counted as a carrier: it only wakes, spawns, and ticks Clotmon.
    os::tls_set(TLS_FLAGS, os::tls_get(TLS_FLAGS) | POOL_WORKER_BIT);
    page.w64(POOL_RESCUE_TID_OFF)
        .store(os::pool_tid(), rt::sync::Ordering::SeqCst);
    let _ = page.w64(POOL_RESCUE_STATE_OFF).compare_exchange(
        1,
        2,
        rt::sync::Ordering::SeqCst,
        rt::sync::Ordering::Relaxed,
    );
    if rt_try_run(os::parts(&mut || pool_rescue_loop(page))) != 0 {
        os::not_translated("unwind_recover_self_locks");
        pool_rescue_free_snap(page);
        page.w32(POOL_CLOTMON_ARMED_OFF)
            .store(0, rt::sync::Ordering::SeqCst);
        page.w32(POOL_WIDTH_PROBE_OFF)
            .store(0, rt::sync::Ordering::SeqCst);
        page.w64(POOL_SPIN_SUPPRESS_OFF)
            .store(0, rt::sync::Ordering::SeqCst);
        page.w64(POOL_LENT_OFF).store(0, rt::sync::Ordering::SeqCst);
        // Stay alive in state 2 running minimal reaping/replacement/deferred-spawn until pool
        // shutdown (`POOL_RESCUE_STATE_OFF != 2`) or clean return; exiting on a trap cap would
        // leave channel receivers and mutex contenders parked on independent futexes without a
        // thread retrying deferred producer spawns. Back off on consecutive traps to avoid spin.
        let mut backoff_ns: u64 = 0;
        #[allow(clippy::never_loop)]
        loop {
            if page
                .w64(POOL_RESCUE_STATE_OFF)
                .load(rt::sync::Ordering::SeqCst)
                != 2
            {
                break;
            }
            let t0: u64 = os::monotonic_ns();
            if rt_try_run(os::parts(&mut || pool_rescue_minimal_loop(page))) == 0 {
                break;
            }
            os::not_translated("unwind_recover_self_locks");
            let ran_ns: u64 = sub_sat_u64(os::monotonic_ns(), t0);
            backoff_ns = pool_rescue_trap_backoff_ns(backoff_ns, ran_ns);
            pool_rescue_backoff_sleep(page, backoff_ns);
        }
    }
    pool_rescue_free_snap(page);
    page.w32(POOL_CLOTMON_ARMED_OFF)
        .store(0, rt::sync::Ordering::SeqCst);
    page.w32(POOL_WIDTH_PROBE_OFF)
        .store(0, rt::sync::Ordering::SeqCst);
    page.w64(POOL_SPIN_SUPPRESS_OFF)
        .store(0, rt::sync::Ordering::SeqCst);
    page.w64(POOL_LENT_OFF).store(0, rt::sync::Ordering::SeqCst);
    let _ = rt_try_run(os::parts(&mut || worker_teardown(true)));
    if os::rt_state_get(STATE_ARENA_BASE) != 0 {
        let _ = rt_try_run(os::parts(&mut || worker_teardown(false)));
    }
    pool_thread_exit_hook(page, false);
    page.w64(POOL_RESCUE_TID_OFF)
        .store(0, rt::sync::Ordering::SeqCst);
    page.w64(POOL_RESCUE_STATE_OFF)
        .store(0, rt::sync::Ordering::SeqCst);
    pool_rescue_wake_parked_waiters(page);
    0
}

/// Wake-only notification that shared OS-thread budget just grew (safe in abort/unwind paths).
/// Arms `POOL_HANDOFF_PENDING_OFF` on the root page when no parked detached carrier was woken and
/// queued compute work remains, so externally parked waiters re-probe in bounded time.
pub fn pool_notify_budget_freed_wake_only(page: Page) {
    if page.is_none() || page.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire) != POOL_RUNNING
    {
        return;
    }
    os::fence(rt::sync::Ordering::SeqCst);
    if unwind_wake_parked_detached(page, POOL_MAX_SLOTS) {
        return;
    }
    if page.addr() == os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire) {
        let width: u64 = pool_active_slots(page);
        if width <= POOL_MAX_SLOTS && unwind_queues_have_work(page, width) {
            page.w32(POOL_HANDOFF_PENDING_OFF)
                .store(1, rt::sync::Ordering::SeqCst);
        }
    }
}

/// Bounded sleep slice (ns) for a waiter parking while `page` runs without a confirmed-running
/// rescue thread. Never `0` while retired threads await their join (the waiter's next handoff
/// reaps them, [[pool_block_hint]]), nor, with queued work, while a carrier is booting (it may
/// still trap before it runs anything) or a rescue pass is requested that no rescue thread will make
/// (the waiter's next [[pool_p_handoff]] makes it and clears the request); otherwise bounded while
/// queued work has no parked carrier and a transient spawn-retry backoff, a pending last-worker
/// replacement or a deferred/in-flight handoff is pending (`0` when healthy or another carrier can
/// make progress). Pure atomics only (no `CCall`), so VM-reachable
/// [[park_point]] and contended `Mutex` waits stay pure under VM fibers.
pub(crate) fn pool_retry_slice_ns_on(page: Page) -> u64 {
    if page.is_none() || page.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire) != POOL_RUNNING
    {
        return 0;
    }
    // A live rescue thread turns every passive flag below into an active pass, so waits stay
    // indefinite (0% CPU); the bounded slices are only the fallback while it is off or booting.
    if pool_rescue_alive(page) {
        return 0;
    }
    os::fence(rt::sync::Ordering::SeqCst);
    if pool_retired_count_on(page) != 0 {
        return POOL_SPAWN_BACKOFF_MIN_NS;
    }
    // Jobs an abort left with no carrier wait for this waiter's next handoff to retire them.
    if page.w64(POOL_STRANDED_OFF).load(rt::sync::Ordering::SeqCst) != 0 {
        return 1_000_000;
    }
    let asked: bool = page
        .w32(POOL_RESCUE_NEEDED_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0;
    let booting: bool = pool_booting_count_on(page) != 0;
    let locked: bool = page
        .w32(POOL_SPAWN_LOCK_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0;
    let dirty: bool = page
        .w32(POOL_SPAWN_DIRTY_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0;
    let pending: bool = page
        .w32(POOL_HANDOFF_PENDING_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0;
    let retry_at: u64 = page
        .w64(POOL_SPAWN_RETRY_NS_OFF)
        .load(rt::sync::Ordering::SeqCst);
    let sp: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
    let cur_w: u64 = page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire);
    let budget_starved: bool = sp < cur_w
        && shared_budget_room_on(page) == 0
        && page.w64(BLK_TOTAL_OFF).load(rt::sync::Ordering::Acquire) > 0;
    if !locked && !dirty && !pending && retry_at == 0 && !budget_starved && !asked && !booting {
        return 0;
    }
    let width: u64 = pool_active_slots(page);
    if width > POOL_MAX_SLOTS || !unwind_queues_have_work(page, width) {
        return 0;
    }
    if booting || asked {
        return POOL_SPAWN_BACKOFF_MIN_NS;
    }
    if pool_any_parked_detached_on(page) {
        return 0;
    }
    if locked || dirty || pending {
        return 1_000_000;
    }
    if budget_starved {
        return POOL_SPAWN_BACKOFF_MIN_NS;
    }
    let base_cap: u64 = page
        .w64(POOL_BASE_CAP_OFF)
        .load(rt::sync::Ordering::Acquire);
    let replace: bool = page
        .w64(POOL_REPLACE_PENDING_OFF)
        .load(rt::sync::Ordering::Acquire)
        != 0;
    if base_cap <= cur_w && !replace {
        return 0;
    }
    let bo: u64 = page
        .w64(POOL_SPAWN_BACKOFF_OFF)
        .load(rt::sync::Ordering::Acquire);
    if bo < POOL_SPAWN_BACKOFF_MIN_NS {
        POOL_SPAWN_BACKOFF_MIN_NS
    } else if bo > POOL_SPAWN_BACKOFF_MAX_NS {
        POOL_SPAWN_BACKOFF_MAX_NS
    } else {
        bo
    }
}

/// The slice (ns) for a wait a thread makes after handing its runnable token off ([[park_point]],
/// a `poll`, `kevent`, IOCP or `WaitOnAddress` host wait): [[pool_retry_slice_ns_on]] when that is
/// bounded; `0` (indefinite) only outside a running pool, on a pool that can never start a
/// carrier, or while its rescue thread is confirmed running; otherwise [[POOL_HOST_WATCHDOG_NS]],
/// so an abort or dirty handoff that happens later, which no rescue thread would act on, is still
/// noticed by this thread's next [[pool_block_hint]]. Re-query it before every wait step. Never
/// blocks or maps a page.
pub fn pool_host_wait_slice_ns() -> u64 {
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    pool_wait_slice_ns_on(unsafe {
        Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire))
    })
}

/// [[pool_host_wait_slice_ns]] on `page`: the slice of every wait that must not outlive a rescue
/// pass nobody will make (a contended `Mutex`, a scope join, a host wait). Never blocks.
pub(crate) fn pool_wait_slice_ns_on(page: Page) -> u64 {
    let s: u64 = pool_retry_slice_ns_on(page);
    if s != 0 {
        return s;
    }
    if page.is_none() {
        return 0;
    }
    let b: u64 = pool_blocking_retry_slice_ns_on(page);
    if page.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire) != POOL_RUNNING {
        return b;
    }
    if pool_rescue_alive(page) {
        return 0;
    }
    if page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire) < 2
        && page
            .w64(POOL_BASE_CAP_OFF)
            .load(rt::sync::Ordering::Acquire)
            < 2
    {
        return b;
    }
    if b != 0 && b < POOL_HOST_WATCHDOG_NS {
        b
    } else {
        POOL_HOST_WATCHDOG_NS
    }
}

/// The slice (ns) for a wait on `page` while no rescue thread will start a `std.rt.OffPoolTasks` worker
/// that queued jobs may still need: a fork is between admission and queueing, a worker is starting
/// or busy (it may die before taking a job, or fork one, and arm a retry only after this wait
/// began), or jobs are queued while a worker exists (an idle one woken for them may die too) or one
/// is owed ([[blocking_spawn_fail_arm_locked]], or a fork queued behind busy workers with no unit
/// free). The counts are read together under `BLK_LOCK_OFF`, which every change to them holds, so a
/// change spanning two of them (a worker retiring before it arms its retry, a reservation turning
/// into a queued job) is never seen half done. The lock is only tried, never waited for: one still
/// held after a few spins, or held by this thread, means the counts are changing, and slices the
/// wait. The current blocking spawn backoff (clamped to
/// [[POOL_SPAWN_BACKOFF_MIN_NS]]..=[[POOL_HOST_WATCHDOG_NS]]), so the waiter's next
/// [[pool_block_hint]] makes the retry soon after it falls due, on a page whose compute pool never
/// started (`POOL_IDLE`) too. `0` otherwise: an idle blocking pool, or queued jobs with no worker
/// and none owed (only a starved joiner runs them). Never blocks.
pub(crate) fn pool_blocking_retry_slice_ns_on(page: Page) -> u64 {
    if pool_rescue_alive(page) {
        return 0;
    }
    let lock_a: Word = page.word(BLK_LOCK_OFF);
    let owner_a: Word = page.word(BLK_OWNER_OFF);
    let tid: u64 = os::pool_tid();
    let demand: bool = {
        let mut spins: u64 = 0;
        loop {
            if unwind_try_lock(lock_a, owner_a, tid) {
                let queued: bool = pool_ld(page.word(BLK_QUEUED_OFF)) != 0;
                let total: u64 = pool_ld(page.word(BLK_TOTAL_OFF));
                let d: bool = pool_ld(page.word(BLK_RESERVED_OFF)) != 0
                    || total > pool_ld(page.word(BLK_IDLE_OFF))
                    || (queued && (total != 0 || pool_ld(page.word(BLK_SPAWN_DEFERRED_OFF)) != 0));
                mutex_unlock_at(lock_a.r32(), owner_a.r64());
                break d;
            }
            if spins >= 64 || owner_a.r64().load(rt::sync::Ordering::Acquire) == tid {
                break true;
            }
            pool_spin_pause(spins & 7);
            {
                spins = spins.wrapping_add(1);
                continue;
            };
        }
    };
    if !demand {
        return 0;
    }
    let bo: u64 = page
        .w64(BLK_SPAWN_BACKOFF_OFF)
        .load(rt::sync::Ordering::Acquire);
    if bo < POOL_SPAWN_BACKOFF_MIN_NS {
        POOL_SPAWN_BACKOFF_MIN_NS
    } else if bo > POOL_HOST_WATCHDOG_NS {
        POOL_HOST_WATCHDOG_NS
    } else {
        bo
    }
}

/// Whether no additional carrier thread can currently start on `page` (either every slot up to
/// `POOL_WIDTH_OFF` is spawned or the shared OS-thread budget is exhausted): a widening waiter
/// ([[WaitHelp.WidenWhenFull]], such as [[pool_wait_place]]) then helps with any job, since no new
/// carrier can take its token.
pub(crate) fn pool_carriers_full(page: Page) -> bool {
    let sp: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::SeqCst);
    let w: u64 = page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::SeqCst);
    sp >= w || shared_budget_room_on(page) == 0
}

/// Once every carrier slot (or shared budget) is full, wakes live waiters deep-parked on their own
/// scope so widening waiters recheck and may now help with any job ([[pool_wait_local]]). Pairs
/// with the recheck after the deep mark in [[pool_park_inner_on]].
pub(crate) fn pool_full_wake_deep_on(page: Page) {
    os::fence(rt::sync::Ordering::SeqCst);
    if !pool_carriers_full(page) {
        return;
    }
    if pool_wake_all_deep_on(page) {
        pool_wake_ext_if_waiting(page);
    }
}

/// Whether a transient spawn-failure shrink on `page` has a saved higher cap whose backoff elapsed.
pub(crate) fn pool_spawn_may_recover(page: Page) -> bool {
    let retry_at: u64 = page
        .w64(POOL_SPAWN_RETRY_NS_OFF)
        .load(rt::sync::Ordering::Acquire);
    if retry_at == 0 {
        return false;
    }
    if pool_replace_due(page) {
        return true;
    }
    let base_cap: u64 = page
        .w64(POOL_BASE_CAP_OFF)
        .load(rt::sync::Ordering::Acquire);
    let cur_w: u64 = page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire);
    if base_cap <= cur_w {
        return false;
    }
    let now: u64 = os::monotonic_ns();
    now != 0 && now >= retry_at
}

/// Whether a transiently failed last-worker replacement on `page` waits for a retry whose backoff
/// elapsed ([[pool_replace_backoff_locked]]).
pub(crate) fn pool_replace_due(page: Page) -> bool {
    if page
        .w64(POOL_REPLACE_PENDING_OFF)
        .load(rt::sync::Ordering::Acquire)
        == 0
    {
        return false;
    }
    let retry_at: u64 = page
        .w64(POOL_SPAWN_RETRY_NS_OFF)
        .load(rt::sync::Ordering::Acquire);
    let now: u64 = os::monotonic_ns();
    retry_at != 0 && now != 0 && now >= retry_at
}

/// Advances `page`'s exponential spawn backoff and arms `POOL_SPAWN_RETRY_NS_OFF`, then asks the
/// rescue thread to come back once it passes. Caller holds `POOL_SPAWN_LOCK_OFF`.
pub(crate) fn pool_spawn_backoff_arm_locked(page: Page) {
    let prev_bo: u64 = pool_ld(page.word(POOL_SPAWN_BACKOFF_OFF));
    let next_bo: u64 = if prev_bo == 0 {
        POOL_SPAWN_BACKOFF_MIN_NS
    } else if prev_bo >= POOL_SPAWN_BACKOFF_MAX_NS / 2 {
        POOL_SPAWN_BACKOFF_MAX_NS
    } else {
        prev_bo * 2
    };
    page.w64(POOL_SPAWN_BACKOFF_OFF)
        .store(next_bo, rt::sync::Ordering::Release);
    let retry_at: u64 = add_sat_u64(os::monotonic_ns(), next_bo);
    page.w64(POOL_SPAWN_RETRY_NS_OFF)
        .store(retry_at, rt::sync::Ordering::SeqCst);
    pool_rescue_wake(page);
}

/// A last-worker replacement past the cap failed transiently: keeps the cap, marks the replacement
/// pending and arms the same backoff as a cap shrink, so [[pool_ensure_first_worker_on]] and the
/// rescue thread retry it once the deadline passes. Caller holds `POOL_SPAWN_LOCK_OFF`.
pub(crate) fn pool_replace_backoff_locked(page: Page) {
    page.w64(POOL_REPLACE_PENDING_OFF)
        .store(1, rt::sync::Ordering::SeqCst);
    pool_spawn_backoff_arm_locked(page);
}

/// Temporarily lowers the carrier cap on `page` to `slots` after a carrier failed to start,
/// delegating to [[pool_width_shrink_locked]] so `POOL_RESPAWN_PENDING_W_OFF` stays consistent,
/// clamping `POOL_TARGET_OFF` to `slots`, and recording the original cap/target plus exponential
/// backoff so transient `EAGAIN`/`ENOMEM` can recover once the host clears. Caller must hold
/// `POOL_SPAWN_LOCK_OFF`.
pub(crate) fn pool_cap_shrink_locked(page: Page, slots: u64) {
    let cur_w: u64 = page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire);
    let cur_t: u64 = pool_target_on(page);
    if pool_ld(page.word(POOL_BASE_CAP_OFF)) == 0 && cur_w > slots {
        page.w64(POOL_BASE_CAP_OFF)
            .store(cur_w, rt::sync::Ordering::Release);
    }
    if pool_ld(page.word(POOL_BASE_TARGET_OFF)) == 0 && cur_t > slots {
        page.w64(POOL_BASE_TARGET_OFF)
            .store(cur_t, rt::sync::Ordering::Release);
    }
    pool_width_shrink_locked(page, slots);
    if cur_t > slots {
        page.w64(POOL_TARGET_OFF)
            .store(slots, rt::sync::Ordering::SeqCst);
    }
    pool_spawn_backoff_arm_locked(page);
}

/// Restores saved `base_cap` and `base_target` and clears spawn backoff after a recovery probe
/// spawns `spawned`, keeping any replacement request armed since the creator read epoch `e0`
/// ([[pool_replace_clear_since]]). Caller must hold `POOL_SPAWN_LOCK_OFF`.
pub(crate) fn pool_spawn_restore_base_locked(
    page: Page,
    spawned: u64,
    base_cap: u64,
    base_target: u64,
    e0: u64,
) {
    let restored_w: u64 = if base_cap > spawned {
        base_cap
    } else {
        spawned
    };
    page.w64(POOL_WIDTH_OFF)
        .store(restored_w, rt::sync::Ordering::SeqCst);
    if base_target > 0 {
        page.w64(POOL_TARGET_OFF)
            .store(base_target, rt::sync::Ordering::SeqCst);
    }
    pool_replace_clear_since(page, e0, true);
}

/// Unlocks `POOL_SPAWN_LOCK_OFF` and, if a contending `try_spawn` caller flagged
/// `POOL_SPAWN_DIRTY_OFF` while the lock was held, re-runs [[pool_p_handoff]].
pub(crate) fn pool_spawn_unlock_and_recheck(page: Page, is_root: bool) {
    mutex_unlock_at(
        page.w32(POOL_SPAWN_LOCK_OFF),
        page.w64(POOL_SPAWN_OWNER_OFF),
    );
    if !is_root {
        return;
    }
    os::fence(rt::sync::Ordering::SeqCst);
    if page
        .w32(POOL_SPAWN_DIRTY_OFF)
        .compare_exchange(
            1,
            0,
            rt::sync::Ordering::SeqCst,
            rt::sync::Ordering::Relaxed,
        )
        .1
    {
        pool_p_handoff(page);
    }
}

/// Zero-alloc, zero-spawn, `@overflow(wrap)` unlock of `POOL_SPAWN_LOCK_OFF` for unwind, abort,
/// and post-failure paths. When `POOL_SPAWN_DIRTY_OFF` was flagged, consumes it via CAS, arms
/// `POOL_HANDOFF_PENDING_OFF` before clearing dirty when `arm_retry` is true with queued work on
/// the root page (closing any observer gap), and wakes already-parked live detached carriers; when
/// none was woken it asks the rescue thread ([[pool_rescue_wake]]) to run the handoff instead.
pub(crate) fn pool_spawn_unlock_and_recheck_wake_only(page: Page, arm_retry: bool) {
    mutex_unlock_at(
        page.w32(POOL_SPAWN_LOCK_OFF),
        page.w64(POOL_SPAWN_OWNER_OFF),
    );
    os::fence(rt::sync::Ordering::SeqCst);
    if page
        .w32(POOL_SPAWN_DIRTY_OFF)
        .load(rt::sync::Ordering::SeqCst)
        == 0
    {
        return;
    }
    let width: u64 = pool_active_slots(page);
    let armed: bool = arm_retry
        && page.addr() == os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)
        && width <= POOL_MAX_SLOTS
        && unwind_queues_have_work(page, width);
    if armed {
        page.w32(POOL_HANDOFF_PENDING_OFF)
            .store(1, rt::sync::Ordering::SeqCst);
    }
    if !page
        .w32(POOL_SPAWN_DIRTY_OFF)
        .compare_exchange(
            1,
            0,
            rt::sync::Ordering::SeqCst,
            rt::sync::Ordering::Relaxed,
        )
        .1
    {
        return;
    }
    let woke: bool = unwind_wake_parked_detached(page, POOL_MAX_SLOTS);
    if armed && woke {
        page.w32(POOL_HANDOFF_PENDING_OFF)
            .store(0, rt::sync::Ordering::SeqCst);
    }
    // The consumed recheck woke nobody: hand it to the rescue thread instead of leaving only a
    // passive flag no indefinitely parked thread would ever read again.
    if !woke {
        pool_rescue_wake(page);
    }
}

/// Maximum `spins` step honored by [[pool_spin_pause]] (16 hints: ~0.6 to 1.1 us at 36 to 66 ns
/// x86-64 `pause`, ~130 ns at 8 ns arm64 `isb`), bounding blind spin time between memory re-polls.
pub(crate) const POOL_SPIN_PAUSE_MAX: u64 = 7;

/// Brief user-space backoff before parking on `park_u32` (zero `sched_yield` syscalls).
#[inline]
pub(crate) fn pool_spin_pause(spins: u64) {
    let step = spins.min(POOL_SPIN_PAUSE_MAX);
    let reps = step.wrapping_add(1) << 1;
    for _ in 0..reps {
        os::spin_loop_hint();
    }
}

/// Currently initialized slot count `1..=width` (falling back to `POOL_WIDTH_OFF` on synthetic
/// zeroed test pages where `POOL_SPAWNED_OFF` was left `0`).
#[inline]
pub(crate) fn pool_active_slots(page: Page) -> u64 {
    let w: u64 = page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire);
    let sp: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
    let raw: u64 = if sp >= 1 && sp <= w { sp } else { w };
    let cap: u64 = pool_alloc_slots(page);
    if raw < cap { raw } else { cap }
}

/// Allocates (or reuses on retry) slot `slot`'s 64 KiB Chase-Lev ring and zeroes its deque state on `page`.
pub(crate) fn pool_init_slot_on(page: Page, slot: u64) -> bool {
    pool_init_slot_with(page, slot, false)
}

/// [[pool_init_slot_on]]; with `keep_jobs` (a dead carrier's slot a replacement takes over,
/// [[pool_reusable_dead_slot_locked]]) the deque keeps its top and bottom, so jobs still queued on
/// it pass to the new owner exactly as if the old one had never left.
pub(crate) fn pool_init_slot_with(page: Page, slot: u64, keep_jobs: bool) -> bool {
    if !pool_chunk_ensure_locked(page, slot) {
        return false;
    }
    let d: Dq = page_deque_at(page, slot);
    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped, or 0, and a ring that was published is never given back.
    let mut ring: Ring = unsafe { Ring::at(d.w64(DQ_RING).get()) };
    let fresh = ring.is_none();
    if fresh {
        // One block: the 64-byte job slots, then one claim-stamp word per slot ([[DQ_STAMPS]]).
        // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped, or 0, and a ring that was published is never given back.
        ring = unsafe { Ring::at(os::pool_ring_alloc(RING_BLOCK_BYTES)) };
        if ring.is_none() {
            return false;
        }
        pool_ring_zero_if_fallback(ring, RING_BLOCK_BYTES);
        d.w64(DQ_RING).set(ring.addr());
        d.w64(DQ_STAMPS).set(ring.word((RING_SLOTS << 6)).addr());
    }
    // A reused slot (its carrier retired) keeps its empty deque's top, so a thief still holding a
    // claim read before the retirement loses its CAS instead of taking a finished job again.
    if fresh || !keep_jobs {
        let top = if fresh { 0 } else { pool_ld(d.word(DQ_TOP)) };
        pool_st(d.word(DQ_BOTTOM), top);
        pool_st(d.word(DQ_TOP), top);
    }
    pool_st(d.word(DQ_HELP), 0);
    d.w64(DQ_SEED).set((slot << 32u64) | 0x9E37);
    pool_st(d.word(DQ_BUSY), 0);
    pool_wait_meta_clear(d);
    let _ = pool_p_give(page, slot);
    // Dead-slot takeover (`keep_jobs == true`) already bumped `DQ_GEN` into the rollback cell and
    // cleared `POOL_DEAD_OFF` / set `POOL_BOOTING_OFF` right after reserving the slot's budget.
    if !keep_jobs {
        let gen_ = d.w64(DQ_GEN).load(rt::sync::Ordering::SeqCst);
        d.w64(DQ_GEN)
            .store(u64_add_wrap(gen_, 1), rt::sync::Ordering::SeqCst);
    }
    // A new incarnation retires any blocking interval the slot's previous owner left outstanding.
    blk_gen_invalidate(d);
    d.w32(DQ_WAKE).store(0, rt::sync::Ordering::SeqCst);
    for k in 0u64..HELP_DEPTH_MAX {
        pool_st(page_exec_live_at(page, slot, k), 0);
    }
    d.w64(DQ_DEEP_EXEC).store(0, rt::sync::Ordering::SeqCst);
    d.w64(DQ_TICK).set(0);
    d.w64(DQ_SEARCHING).store(0, rt::sync::Ordering::Relaxed);
    pool_st(page_tid_at(page, slot), 0);
    if !keep_jobs {
        let _ = pool_slot_mark_bit(page, POOL_BOOTING_OFF, CH_BOOTING_OFF, slot, false);
        let _ = pool_slot_mark_bit(page, POOL_DEAD_OFF, CH_DEAD_OFF, slot, false);
        pool_unwind_note_wake(page);
    }
    pool_ioslot_reset_on(page, slot);
    true
}

#[inline]
pub(crate) fn pool_slot_dead(page: Page, slot: u64) -> bool {
    if slot < POOL_SLOTS {
        (page
            .w64(POOL_DEAD_OFF)
            .load(rt::sync::Ordering::Acquire)
            .wrapping_shr(slot as u32)
            & 1)
            != 0
    } else if slot >= POOL_MAX_SLOTS {
        true
    } else {
        let da: Word = page_mask_word_at(page, POOL_DEAD_OFF, CH_DEAD_OFF, slot >> 6u64);
        !da.is_none() && ((da.r64().load(rt::sync::Ordering::Acquire) >> (slot & 63)) & 1) != 0
    }
}

pub(crate) fn pool_has_live_worker_on(page: Page, spawned: u64) -> bool {
    let lim: u64 = if spawned > POOL_MAX_SLOTS {
        POOL_MAX_SLOTS
    } else {
        spawned
    };
    if lim <= 1 {
        return false;
    }
    let dm0: u64 = pool_chunk_detached_mask(0, lim);
    let d0: u64 = page.w64(POOL_DEAD_OFF).load(rt::sync::Ordering::Acquire);
    if (dm0 & (d0 ^ 0xFFFF_FFFF_FFFF_FFFF)) != 0 {
        return true;
    }
    if lim <= POOL_SLOTS {
        return false;
    }
    let nchunks: u64 = pool_chunk_count(page);
    for ci in 1u64..nchunks {
        let dm: u64 = pool_chunk_detached_mask(ci, lim);
        if dm == 0 {
            break;
        }
        let da: Word = page_mask_word_at(page, POOL_DEAD_OFF, CH_DEAD_OFF, ci);
        let dead: u64 = if !da.is_none() {
            da.r64().load(rt::sync::Ordering::Acquire)
        } else {
            0
        };
        if (dm & (dead ^ 0xFFFF_FFFF_FFFF_FFFF)) != 0 {
            return true;
        }
    }
    false
}

/// Lowest dead detached carrier slot below `limit` on `page`, or `0` when none is dead.
pub(crate) fn pool_first_dead_slot_on(page: Page, limit: u64) -> u64 {
    let lim: u64 = if limit > POOL_MAX_SLOTS {
        POOL_MAX_SLOTS
    } else {
        limit
    };
    if lim <= 1 {
        return 0;
    }
    let nchunks: u64 = pool_chunk_count(page);
    for ci in 0u64..nchunks {
        let dm: u64 = pool_chunk_detached_mask(ci, lim);
        if dm == 0 {
            break;
        }
        let da: Word = page_mask_word_at(page, POOL_DEAD_OFF, CH_DEAD_OFF, ci);
        if da.is_none() {
            continue;
        }
        let m: u64 = dm & da.r64().load(rt::sync::Ordering::SeqCst);
        if m != 0 {
            return (ci << 6u64).wrapping_add(m.trailing_zeros() as u64);
        }
    }
    0
}

/// Whether any detached carrier slot below `limit` on `page` is marked dead.
#[inline]
pub(crate) fn pool_has_dead_slot_on(page: Page, limit: u64) -> bool {
    pool_first_dead_slot_on(page, limit) != 0
}

/// Whether any live detached carrier slot on `page` is currently marked normal-parked.
pub(crate) fn pool_any_parked_detached_on(page: Page) -> bool {
    let nchunks: u64 = pool_chunk_count(page);
    for ci in 0u64..nchunks {
        let pka: Word = page_mask_word_at(page, POOL_PARKED_OFF, CH_PARKED_OFF, ci);
        if pka.is_none() {
            continue;
        }
        let pk: u64 = pka.r64().load(rt::sync::Ordering::SeqCst);
        let det: u64 = if ci == 0 {
            0xFFFF_FFFF_FFFF_FFFE
        } else {
            0xFFFF_FFFF_FFFF_FFFF
        };
        if (pk & det) == 0 {
            continue;
        }
        let dead: u64 = page_mask_word_at(page, POOL_DEAD_OFF, CH_DEAD_OFF, ci)
            .r64()
            .load(rt::sync::Ordering::Acquire);
        if (pk & det & (dead ^ 0xFFFF_FFFF_FFFF_FFFF)) != 0 {
            return true;
        }
    }
    false
}

/// Wakes every live deep-parked slot across all allocated chunks. Returns whether any was woken.
pub(crate) fn pool_wake_all_deep_on(page: Page) -> bool {
    let nchunks: u64 = pool_chunk_count(page);
    let mut woke: bool = false;
    for ci in 0u64..nchunks {
        let dpka: Word = page_mask_word_at(page, POOL_DEEP_PARKED_OFF, CH_DEEP_PARKED_OFF, ci);
        if dpka.is_none() {
            continue;
        }
        let dead: u64 = page_mask_word_at(page, POOL_DEAD_OFF, CH_DEAD_OFF, ci)
            .r64()
            .load(rt::sync::Ordering::Acquire);
        let deep: u64 =
            dpka.r64().load(rt::sync::Ordering::SeqCst) & (dead ^ 0xFFFF_FFFF_FFFF_FFFF);
        let base: u64 = ci << 6u64;
        {
            let mut rem: u64 = deep;
            loop {
                if rem == 0 {
                    break;
                }
                pool_wake_slot_only(page, base.wrapping_add(rem.trailing_zeros() as u64));
                woke = true;
                {
                    rem = rem & rem.wrapping_sub(1);
                    continue;
                };
            }
        }
    }
    woke
}

/// The lowest dead carrier slot below `limit` on `page` that a replacement may take over, or `0`.
/// Only its own carrier's abort cleanup marks a slot dead, raising `POOL_RETIRING_OFF` before the
/// mark and dropping it after its last touch of the slot; with no abort (nor stranded retirement)
/// in flight, nothing touches a dead slot again, and its old carrier stops owning it once
/// [[pool_init_slot_with]] advances its `DQ_GEN`. Caller holds `POOL_SPAWN_LOCK_OFF`.
pub(crate) fn pool_reusable_dead_slot_locked(page: Page, limit: u64) -> u64 {
    let s: u64 = pool_first_dead_slot_on(page, limit);
    if s == 0 || page.w64(POOL_RETIRING_OFF).load(rt::sync::Ordering::SeqCst) != 0 {
        return 0;
    }
    s
}

#[inline]
pub(crate) fn pool_has_worker_capacity_on(page: Page) -> bool {
    let sp: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
    if sp >= 2 && pool_has_live_worker_on(page, sp) {
        return true;
    }
    let w: u64 = page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire);
    w >= 2 && sp < w
}

/// Commits an armed speculative replacement widening once `spawned` reaches it.
/// Caller must hold `POOL_SPAWN_LOCK_OFF`.
pub(crate) fn pool_respawn_commit_locked(page: Page, spawned: u64) {
    let pending: u64 = pool_ld(page.word(POOL_RESPAWN_PENDING_W_OFF));
    if pending != 0 && spawned >= pending {
        pool_st(
            page.word(POOL_RESPAWNS_OFF),
            pool_ld(page.word(POOL_RESPAWNS_OFF)).wrapping_add(1),
        );
        pool_st(page.word(POOL_RESPAWN_PENDING_W_OFF), 0);
    }
}

/// Shrinks `POOL_WIDTH_OFF` to `new_w` (`Release` + `SeqCst` fence), clearing any armed
/// `POOL_RESPAWN_PENDING_W_OFF` strictly above `new_w` so an unpublished widening is never charged.
/// Caller must hold `POOL_SPAWN_LOCK_OFF`.
pub(crate) fn pool_width_shrink_locked(page: Page, new_w: u64) {
    let pending: u64 = pool_ld(page.word(POOL_RESPAWN_PENDING_W_OFF));
    if pending != 0 && new_w < pending {
        pool_st(page.word(POOL_RESPAWN_PENDING_W_OFF), 0);
    }
    page.w64(POOL_WIDTH_OFF)
        .store(new_w, rt::sync::Ordering::Release);
    os::fence(rt::sync::Ordering::SeqCst);
}

/// Publishes `slot + 1` into `POOL_SPAWNED_OFF` (`SeqCst`, never lowering it), commits any pending
/// respawn widening, and unconditionally wakes `slot` so a worker parked in [[pool_wait_published]]
/// proceeds without ever setting `POOL_PARKED_OFF`. Caller must hold `POOL_SPAWN_LOCK_OFF`.
/// Uses direct atomic and wake intrinsics only and is registered in
/// `compiler.unit_name_is_step_uncounted` so post-spawn publication cannot trap on step budget.
#[cold]
pub fn pool_publish_slot_on(page: Page, slot: u64) {
    // A dead slot taken over below the spawned count ([[pool_reusable_dead_slot_locked]]) leaves it.
    let sp0: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::SeqCst);
    let next_sp: u64 = if slot.wrapping_add(1) > sp0 {
        slot.wrapping_add(1)
    } else {
        sp0
    };
    let ch: Chunk = if slot >= POOL_SLOTS && slot < POOL_MAX_SLOTS {
        // SAFETY: the word holds only what `pool_chunk_map_commit` mapped, or 0, and a chunk is never given back.
        unsafe {
            Chunk::at(
                page.w64(POOL_CHUNKS_OFF.wrapping_add(((slot >> 6u64) << 3u64)))
                    .load(rt::sync::Ordering::Acquire),
            )
        }
    } else {
        Chunk::NONE
    };
    if slot >= POOL_SLOTS && (slot >= POOL_MAX_SLOTS || ch.is_none()) {
        return;
    }
    if slot >= sp0 && slot > 0 {
        let bit: u64 = 1u64 << (slot & 63);
        let boot_a: Word = if slot < POOL_SLOTS {
            page.word(POOL_BOOTING_OFF)
        } else {
            ch.word(CH_BOOTING_OFF)
        };
        let dead_a: Word = if slot < POOL_SLOTS {
            page.word(POOL_DEAD_OFF)
        } else {
            ch.word(CH_DEAD_OFF)
        };
        if (dead_a.r64().load(rt::sync::Ordering::Acquire) & bit) == 0 {
            loop {
                let m: u64 = boot_a.r64().load(rt::sync::Ordering::SeqCst);
                if (m & bit) != 0 {
                    break;
                }
                if boot_a
                    .r64()
                    .compare_exchange(
                        m,
                        m | bit,
                        rt::sync::Ordering::SeqCst,
                        rt::sync::Ordering::Relaxed,
                    )
                    .1
                {
                    break;
                }
            }
            if (dead_a.r64().load(rt::sync::Ordering::Acquire) & bit) != 0 {
                loop {
                    let m: u64 = boot_a.r64().load(rt::sync::Ordering::SeqCst);
                    if (m & bit) == 0 {
                        break;
                    }
                    if boot_a
                        .r64()
                        .compare_exchange(
                            m,
                            m ^ bit,
                            rt::sync::Ordering::SeqCst,
                            rt::sync::Ordering::Relaxed,
                        )
                        .1
                    {
                        break;
                    }
                }
            }
        }
    }
    page.w64(POOL_SPAWNED_OFF)
        .store(next_sp, rt::sync::Ordering::SeqCst);
    // Step-uncounted commit boundary: use direct atomic intrinsics (no counted helper call).
    if page
        .w64(POOL_UNWINDING_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0
    {
        let _ = page
            .w64(POOL_WAKE_EPOCH_OFF)
            .fetch_add(1, rt::sync::Ordering::SeqCst);
    }
    let pending: u64 = page
        .w64(POOL_RESPAWN_PENDING_W_OFF)
        .load(rt::sync::Ordering::Relaxed);
    if pending != 0 && next_sp >= pending {
        let cur_r: u64 = page
            .w64(POOL_RESPAWNS_OFF)
            .load(rt::sync::Ordering::Relaxed);
        page.w64(POOL_RESPAWNS_OFF)
            .store(cur_r.wrapping_add(1), rt::sync::Ordering::Relaxed);
        page.w64(POOL_RESPAWN_PENDING_W_OFF)
            .store(0, rt::sync::Ordering::Relaxed);
    }
    let wake_a: Word = (if slot < POOL_SLOTS {
        Dq::within(page.part(
            POOL_DEQUES_OFF.wrapping_add(slot.wrapping_mul(DQ_BYTES)),
            Dq::BYTES,
        ))
    } else {
        Dq::within(ch.part(
            CH_DEQUES_OFF.wrapping_add((slot & 63).wrapping_mul(DQ_BYTES)),
            Dq::BYTES,
        ))
    })
    .word(DQ_WAKE);
    let _ = wake_a.r32().fetch_add(1, rt::sync::Ordering::SeqCst);
    os::wake_one(wake_a.r32());
    if page
        .w32(INJ_EXT_WAITERS_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0
    {
        let _ = page
            .w32(INJ_WAIT_WAKE_OFF)
            .fetch_add(1, rt::sync::Ordering::SeqCst);
        os::wake_all(page.w32(INJ_WAIT_WAKE_OFF));
    }
}

/// Starts one OS thread running [[pool_thread_entry]] (without `POOL_SPAWNED_OFF` publication) and
/// stores `1` at `created_a` (when non-zero) the moment the thread exists, before any step that can
/// trap, so a caller's trap firewall can tell a reservation the new thread now owns from one that
/// must be rolled back.
pub(crate) fn spawn_worker_raw(arg: u64, created_a: u64) -> bool {
    os::spawn_worker_raw_publish(arg, Page::NONE, 0, created_a)
}

/// Starts one detached OS thread for `slot` (`1..width`) on `page` and publishes `slot + 1` in
/// `POOL_SPAWNED_OFF` before attribute storage is freed, storing `1` at `created_a` (when non-zero)
/// once the thread exists ([[spawn_worker_raw]]).
pub(crate) fn pool_spawn_thread_on(page: Page, slot: u64, created_a: Word) -> bool {
    let fault: u64 = page
        .w64(POOL_FAULT_SPAWN_OFF)
        .load(rt::sync::Ordering::SeqCst);
    if fault != 0
        && page
            .w64(POOL_FAULT_SPAWN_OFF)
            .compare_exchange(
                fault,
                fault - 1,
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::Relaxed,
            )
            .1
    {
        return false;
    }
    os::spawn_worker_raw_publish(slot, page, slot, created_a.addr())
}

/// Whether detached worker `slot` is genuinely free to steal a new job: idle in the worker loop,
/// not deep-parked (a worker at `HELP_DEPTH_MAX` only drains its own deque and is never woken by
/// [[pool_wake_or_spawn_on]]), not parked inside [[pool_wait]] on a scope, and not holding a ready
/// `IoSlot` turn ([[pool_ioslot_should_yield_on]], which skips remote steals and injector jobs). A
/// worker in any of those states must never be counted as available work capacity.
#[inline]
pub(crate) fn pool_worker_available(page: Page, slot: u64) -> bool {
    if pool_slot_dead(page, slot) {
        return false;
    }
    let d: Dq = page_deque_at(page, slot);
    if d.w64(DQ_BUSY).load(rt::sync::Ordering::Acquire) != DQ_IDLE {
        return false;
    }
    let dpka: Word =
        page_mask_word_at(page, POOL_DEEP_PARKED_OFF, CH_DEEP_PARKED_OFF, slot >> 6u64);
    if !dpka.is_none() && ((dpka.r64().load(rt::sync::Ordering::Acquire) >> (slot & 63)) & 1) != 0 {
        return false;
    }
    if d.w64(DQ_WAIT_LIVE).load(rt::sync::Ordering::Acquire) != 0 {
        return false;
    }
    if pool_ioslot_should_yield_on(page, slot) {
        return false;
    }
    if pool_slot_dead(page, slot) {
        return false;
    }
    true
}

/// Stealable jobs queued across deques `0..spawned` and the injector, each deque's top read before
/// its bottom so a steal racing the read can only inflate the count, never hide a job.
pub(crate) fn pool_queued(page: Page, spawned: u64) -> u64 {
    let mut total: u64 = 0;
    for s in 0u64..spawned {
        let d: Dq = page_deque_at(page, s);
        let ts: u64 = d.w64(DQ_TOP).load(rt::sync::Ordering::Acquire);
        let bs: u64 = d.w64(DQ_BOTTOM).load(rt::sync::Ordering::Acquire);
        total = total + sub_sat_u64(bs, ts);
    }
    total + pool_inj_live_count_on(page)
}

/// Computes how many additional detached workers are needed so every stealable job across all
/// initialized deques and the injector has a genuinely free detached worker
/// ([[pool_worker_available]]: idle in its loop, not deep-parked, not waiting on a scope).
/// Reads queue depths BEFORE busy states after a `SeqCst` fence so a concurrent steal/pop that
/// transitions `DQ_CLAIMING -> DQ_RUNNING` is never undercounted; briefly retries while any slot
/// is inside the non-blocking `DQ_CLAIMING` CAS window so a 2-item wave never double-counts the
/// job being stolen and over-spawns past slot 1. A steal can also pass through the whole
/// `DQ_CLAIMING` window between the depth reads and the busy reads, so it shows `DQ_RUNNING` while
/// its job is still counted queued; the depths are re-read after the busy reads and any drop
/// retries the snapshot (the last attempt keeps the first, larger depth: over-spawning is safe,
/// stranding is not). Slot 0's own queued jobs count in full: the caller is never credited with
/// running one, because a caller that parks outside [[pool_wait]] (on a mutex, flag, poller or
/// plain syscall) would strand it.
pub(crate) fn pool_need_spawn_on(page: Page, spawned: u64) -> u64 {
    if spawned <= 1 {
        return 0;
    }
    // Bounded 64-iteration retry over the `DQ_CLAIMING` window: if a worker is OS-preempted or
    // waiting on `INJ_LOCK_OFF` inside `DQ_CLAIMING` across all 64 short spins, attempt 63 falls through without crediting any
    // `DQ_CLAIMING` slot in `eff_avail`, safely over-spawning up to `width` rather than stranding work.
    for attempt in 0u64..64 {
        os::fence(rt::sync::Ordering::SeqCst);
        let need: u64 = pool_queued(page, spawned);
        if need == 0 {
            return 0;
        }
        let mut avail: u64 = 0;
        let mut claiming: bool = false;
        for s in 1u64..spawned {
            let st: u64 = page_deque_at(page, s)
                .w64(DQ_BUSY)
                .load(rt::sync::Ordering::Acquire);
            if st == DQ_CLAIMING {
                claiming = true;
            } else if pool_worker_available(page, s) {
                avail = avail + 1;
            }
        }
        let retry_ok: bool = attempt + 1 < 64;
        if claiming && retry_ok {
            pool_spin_pause(0);
            continue;
        }
        os::fence(rt::sync::Ordering::SeqCst);
        if retry_ok && pool_queued(page, spawned) < need {
            pool_spin_pause(0);
            continue;
        }
        let eff_avail: u64 = if claiming {
            let mut a_all: u64 = 0;
            for s in 1u64..spawned {
                if pool_worker_available(page, s) {
                    a_all = a_all + 1;
                }
            }
            a_all
        } else {
            avail
        };
        return sub_sat_u64(need, eff_avail);
    }
    0
}

/// Ensures at least one live detached worker exists on `page` before `pool_fork` or `pool_inject_on`
/// enqueues work, and before that worker's thread the rescue thread: once every worker sleeps in a call the
/// runtime was not told about, nobody else can help ([[pool_lent_due]]). Checks the shared OS-thread
/// budget atomically before spawning; on transient init or thread-creation failure of either, keeps
/// `POOL_RUNNING` and shrinks with exponential backoff (never permanently storing `POOL_NONE`) so callers
/// run inline until [[pool_spawn_may_recover]] probes.
pub(crate) fn pool_ensure_first_worker_on(page: Page) -> bool {
    let sp0: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
    if sp0 >= 2 && pool_has_live_worker_on(page, sp0) {
        return true;
    }
    let w0: u64 = page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire);
    if (w0 < 2 || sp0 >= w0) && !pool_spawn_may_recover(page) {
        return false;
    }
    if page.addr() != os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire) {
        return false;
    }
    // A last-worker replacement past the cap failed transiently and its backoff elapsed: retry
    // exactly that replacement (no cap probe can, since the cap itself never shrank).
    if sp0 >= w0 && pool_replace_due(page) {
        let _ = pool_try_spawn_replacement_guarded(page, true);
        let sp1: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
        return sp1 >= 2 && pool_has_live_worker_on(page, sp1);
    }
    // Hint-free: waiting on POOL_SPAWN_LOCK_OFF must never hand off P or set POOL_SPAWN_DIRTY_OFF
    // (doing so turns spawn-lock contention into a self-amplifying carrier spawn cascade).
    mutex_lock_no_hint_at(
        page.w32(POOL_SPAWN_LOCK_OFF),
        page.w64(POOL_SPAWN_OWNER_OFF),
    );
    let cur: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
    if cur >= 2 && pool_has_live_worker_on(page, cur) {
        pool_spawn_unlock_and_recheck(page, true);
        return true;
    }
    let width: u64 = page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire);
    let next_slot: u64 = if cur >= 1 { cur } else { 1 };
    let rec_now: bool = pool_spawn_may_recover(page);
    let base_cap: u64 = if rec_now {
        page.w64(POOL_BASE_CAP_OFF)
            .load(rt::sync::Ordering::Acquire)
    } else {
        0
    };
    let base_target: u64 = if rec_now {
        page.w64(POOL_BASE_TARGET_OFF)
            .load(rt::sync::Ordering::Acquire)
    } else {
        0
    };
    let probing: bool =
        rec_now && (width < 2 || next_slot >= width) && base_cap >= 2 && next_slot < base_cap;
    let lim_w: u64 = if probing { next_slot + 1 } else { width };
    if lim_w < 2 || next_slot >= lim_w {
        pool_spawn_unlock_and_recheck_wake_only(page, true);
        return false;
    }
    if !pool_chunk_ensure_locked(page, next_slot) {
        pool_cap_shrink_locked(page, if cur < 2 { 1 } else { cur });
        pool_spawn_unlock_and_recheck_wake_only(page, false);
        pool_full_wake_deep_on(page);
        return false;
    }
    if !pool_budget_try_reserve_slot(page, next_slot) {
        pool_spawn_unlock_and_recheck_wake_only(page, false);
        pool_full_wake_deep_on(page);
        return false;
    }
    if !pool_rescue_start(page) || !pool_init_slot_on(page, next_slot) {
        let _ = pool_budget_release_slot(page, next_slot);
        pool_cap_shrink_locked(page, if cur < 2 { 1 } else { cur });
        pool_spawn_unlock_and_recheck_wake_only(page, false);
        pool_full_wake_deep_on(page);
        return false;
    }
    if probing {
        page.w64(POOL_WIDTH_OFF)
            .store(next_slot + 1, rt::sync::Ordering::Release);
    }
    let e0: u64 = pool_replace_epoch(page);
    if !pool_spawn_thread_on(page, next_slot, Word::NONE) {
        let _ = pool_budget_release_slot(page, next_slot);
        pool_cap_shrink_locked(page, if cur < 2 { 1 } else { cur });
        pool_spawn_unlock_and_recheck_wake_only(page, false);
        pool_full_wake_deep_on(page);
        return false;
    }
    if probing {
        pool_spawn_restore_base_locked(page, next_slot + 1, base_cap, base_target, e0);
    }
    let sp_after: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
    let ok: bool = sp_after >= 2 && pool_has_live_worker_on(page, sp_after);
    pool_full_wake_deep_on(page);
    pool_spawn_unlock_and_recheck(page, true);
    ok
}

/// Fast inline guard after a `SeqCst` fence or RMW: returns `false` only when
/// [[pool_wake_or_spawn_on]] is a guaranteed no-op (Clotmon is not explicitly disarmed, all
/// runnable tokens are already held, and no spawn-recovery retry deadline is armed).
#[inline]
pub(crate) fn pool_need_wake_after_seqcst(page: Page) -> bool {
    page.w32(POOL_CLOTMON_ARMED_OFF)
        .load(rt::sync::Ordering::SeqCst)
        >= CLOTMON_STATE_DISARMED
        || pool_p_held_seqcst(page) < pool_p_limit_on(page)
        || page
            .w64(POOL_SPAWN_RETRY_NS_OFF)
            .load(rt::sync::Ordering::Acquire)
            != 0
}

/// While a runnable token is free, wakes a parked live carrier on `page` (preferring detached
/// workers over caller slot 0), and while capacity remains lazily spawns detached carriers under
/// `POOL_SPAWN_LOCK_OFF` whenever global stealable work exceeds free detached workers, bounded by
/// unreserved free tokens (deducting `POOL_BOOTING_OFF` and live idle detached carriers via
/// [[pool_spawn_room_on]]) and the shared
/// `PoolTasks` + `std.rt.OffPoolTasks` thread budget. Iterative (never recurses). With `try_spawn` it
/// never waits for the spawn lock; instead it sets `POOL_SPAWN_DIRTY_OFF` so the holder rechecks on
/// unlock. After a transient spawn failure's backoff expires, probes one spawn to restore the saved
/// cap and target. Callers must issue a `SeqCst` fence (or `SeqCst` RMW) after publishing queued
/// work before calling, so the `POOL_CLOTMON_ARMED_OFF` and `POOL_PARKED_OFF` reads below pair
/// with the rescue thread and parking workers without a redundant fence.
pub(crate) fn pool_wake_or_spawn_on(page: Page, tag: u32, try_spawn: bool) {
    let is_root: bool = page.addr() == os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire);
    if is_root
        && page
            .w32(POOL_CLOTMON_ARMED_OFF)
            .load(rt::sync::Ordering::SeqCst)
            >= CLOTMON_STATE_DISARMED
    {
        pool_rescue_wake_from_peer(page);
    }
    let lock_a: Word = page.word(POOL_SPAWN_LOCK_OFF);
    let owner_a: Word = page.word(POOL_SPAWN_OWNER_OFF);
    {
        let mut iter: u64 = 0;
        loop {
            let held0: u64 = pool_p_held_acq(page);
            let target0: u64 = pool_p_limit_on(page);
            let may_rec: bool = if is_root {
                pool_spawn_may_recover(page)
            } else {
                false
            };
            if held0 >= target0 && !may_rec {
                break;
            }
            // An active detached searcher (`slot >= 1`) scans all root tags and wakes a peer on `1 -> 0`
            // (or rescans after a `SeqCst` decrement + fence before parking); suppress redundant detached
            // wakes while still preserving targeted slot-0 wakes and rescue-thread nudges.
            if !may_rec
                && page
                    .w64(POOL_SEARCHING_OFF)
                    .load(rt::sync::Ordering::Acquire)
                    != 0
            {
                let slot0_parked: bool = tag == JOB_ROOT_SLOT0_TAG
                    && (page.w64(POOL_PARKED_OFF).load(rt::sync::Ordering::Acquire) & 1) != 0;
                if !slot0_parked {
                    if is_root {
                        let w0: u64 = page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire);
                        if page
                            .w64(POOL_SPAWN_RETRY_NS_OFF)
                            .load(rt::sync::Ordering::Acquire)
                            != 0
                            || pool_has_dead_slot_on(page, w0)
                        {
                            pool_rescue_wake_from_peer(page);
                        }
                    }
                    break;
                }
            }
            let p_free: u64 = sub_sat_u64(target0, held0);
            if p_free != 0 {
                let _ = pool_wake_parked_only_on(page, tag);
            }
            if !is_root {
                break;
            }
            let eff_target: u64 = if may_rec {
                let bt: u64 = page
                    .w64(POOL_BASE_TARGET_OFF)
                    .load(rt::sync::Ordering::Acquire);
                let ct: u64 = pool_p_limit_on(page);
                if bt > ct { bt } else { ct }
            } else {
                pool_p_limit_on(page)
            };
            let width: u64 = page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire);
            let spawned: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::SeqCst);
            if spawned >= width && !may_rec {
                // A backoff still ahead, or a dead carrier's slot only the rescue pass's forced
                // replacement can take over, is all that blocks this spawn: make sure the rescue thread
                // acts on the work just queued even with no deadline armed (lock-free; never from its
                // own pass).
                if (page
                    .w64(POOL_SPAWN_RETRY_NS_OFF)
                    .load(rt::sync::Ordering::SeqCst)
                    != 0
                    || pool_has_dead_slot_on(page, width))
                    && pool_spawn_room_on(page, eff_target, spawned, width) != 0
                {
                    pool_rescue_wake_from_peer(page);
                }
                break;
            }
            if shared_budget_room_on(page) == 0 {
                break;
            }
            if pool_spawn_room_on(page, eff_target, spawned, width) == 0 {
                break;
            }
            if pool_need_spawn_on(page, spawned) == 0 {
                break;
            }
            let use_try: bool = try_spawn || iter > 0;
            if use_try {
                if !mutex_try_lock_at(lock_a.r32(), owner_a.r64()) {
                    page.w32(POOL_SPAWN_DIRTY_OFF)
                        .store(1, rt::sync::Ordering::SeqCst);
                    os::fence(rt::sync::Ordering::SeqCst);
                    if lock_a.r32().load(rt::sync::Ordering::SeqCst) == 0 && iter + 1 < POOL_SLOTS {
                        {
                            iter = iter + 1;
                            continue;
                        };
                    }
                    break;
                }
            } else {
                // Hint-free (matching INJ_LOCK_OFF): avoid releasing P and re-entering pool_wake_or_spawn_on
                // while waiting on POOL_SPAWN_LOCK_OFF during an active thread spawn.
                mutex_lock_no_hint_at(lock_a.r32(), owner_a.r64());
            }
            page.w32(POOL_SPAWN_DIRTY_OFF)
                .store(0, rt::sync::Ordering::SeqCst);
            let w2: u64 = page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire);
            let mut slot: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
            let rec_now: bool = pool_spawn_may_recover(page);
            let base_cap: u64 = if rec_now {
                page.w64(POOL_BASE_CAP_OFF)
                    .load(rt::sync::Ordering::Acquire)
            } else {
                0
            };
            let base_target: u64 = if rec_now {
                page.w64(POOL_BASE_TARGET_OFF)
                    .load(rt::sync::Ordering::Acquire)
            } else {
                0
            };
            let probing: bool = rec_now && slot >= w2 && slot < base_cap;
            let lim_w: u64 = if probing { slot + 1 } else { w2 };
            let mut failed = false;
            let mut recovered = false;
            if slot < lim_w {
                let cur_t: u64 = pool_p_limit_on(page);
                let spawn_t: u64 = if probing && base_target > cur_t {
                    base_target
                } else {
                    cur_t
                };
                let want_n: u64 = pool_need_spawn_on(page, slot);
                let budget_room: u64 = shared_budget_room_on(page);
                let room: u64 = (lim_w - slot).min(budget_room);
                let p_room: u64 = pool_spawn_room_on(page, spawn_t, slot, w2);
                let mut to_spawn: u64 = want_n.min(p_room).min(room);
                // Pre-EAGAIN damping once elastic blocking carriers enter the top quarter of the cap
                // (`M > P`): spawn one carrier per lock trip so waking peers reclaim `P` before `EAGAIN`.
                if slot >= spawn_t && w2 > spawn_t && slot >= w2 - (w2 >> 2u64) && to_spawn > 1 {
                    to_spawn = 1;
                }
                for _ in 0u64..to_spawn {
                    if !pool_chunk_ensure_locked(page, slot) {
                        pool_cap_shrink_locked(page, if slot >= 1 { slot } else { 1 });
                        failed = true;
                        break;
                    }
                    if !pool_budget_try_reserve_slot(page, slot) {
                        break;
                    }
                    if !pool_init_slot_on(page, slot) {
                        let _ = pool_budget_release_slot(page, slot);
                        pool_cap_shrink_locked(page, if slot >= 1 { slot } else { 1 });
                        failed = true;
                        break;
                    }
                    if probing {
                        page.w64(POOL_WIDTH_OFF)
                            .store(slot + 1, rt::sync::Ordering::Release);
                    }
                    let e0: u64 = pool_replace_epoch(page);
                    if !pool_spawn_thread_on(page, slot, Word::NONE) {
                        let _ = pool_budget_release_slot(page, slot);
                        pool_cap_shrink_locked(page, if slot >= 1 { slot } else { 1 });
                        failed = true;
                        break;
                    }
                    slot = slot + 1;
                    if probing {
                        pool_spawn_restore_base_locked(page, slot, base_cap, base_target, e0);
                        recovered = true;
                        break;
                    }
                }
            }
            if failed {
                pool_spawn_unlock_and_recheck_wake_only(page, false);
                pool_spawn_failed_rewake_on(page, tag);
                break;
            }
            mutex_unlock_at(lock_a.r32(), owner_a.r64());
            pool_full_wake_deep_on(page);
            let _ = pool_rescue_start(page);
            os::fence(rt::sync::Ordering::SeqCst);
            let dirty: bool = page
                .w32(POOL_SPAWN_DIRTY_OFF)
                .compare_exchange(
                    1,
                    0,
                    rt::sync::Ordering::SeqCst,
                    rt::sync::Ordering::Relaxed,
                )
                .1;
            if (dirty || recovered)
                && (pool_p_free(page) != 0 || pool_spawn_may_recover(page))
                && pool_any_work_on(page)
            {
                if iter + 1 < POOL_SLOTS {
                    {
                        iter = iter + 1;
                        continue;
                    };
                }
                if dirty && is_root {
                    page.w32(POOL_HANDOFF_PENDING_OFF)
                        .store(1, rt::sync::Ordering::SeqCst);
                    pool_rescue_wake(page);
                }
            }
            break;
        }
    }
}

/// Probes host limits before claiming `POOL_STARTING`, returning `(cpus, quota_cpus, budget, cap)`
/// and skipping the Linux `cpu.max` walk when `ROOT_POOL_LIMIT` is already latched.
pub(crate) fn pool_probe_host_limits() -> (u64, u64, u64, u64) {
    let cpus = cpu_count();
    let limit = os::root(ROOT_POOL_LIMIT).load(rt::sync::Ordering::Acquire);
    let probe: CgroupProbe = if limit == 0 {
        CgroupProbe::PidsAndCpu
    } else {
        CgroupProbe::PidsOnly
    };
    let (pids, quota_cpus) = cgroup_limits_with(probe);
    let budget = total_os_threads_max_for_pids(cpus, pids);
    let cap = pool_cap_for_budget(budget);
    (cpus, quota_cpus, budget, cap)
}

/// Starts the pool header once per process with zero detached OS threads spawned upfront:
/// sanitizer flags and slot 0's deque are initialized here, while carriers `1..cap` spawn lazily
/// on demand in [[pool_fork]] / [[pool_inject_on]]. No token is held yet: slot 0 takes one at a fork
/// and gives it back when its join ends ([[pool_wait]]), so a host thread that leaves holds none.
/// Answers the token target, at most the carrier cap, and `1` when no carrier can ever start.
pub(crate) fn pool_start() -> u64 {
    pool_start_with_cgroup()
}

/// [[pool_start]]'s body over the active [[CgroupRead]] layer so tests can count per-path reads
/// and inject deterministic cgroup fixtures without modifying production startup logic.
pub(crate) fn pool_start_with_cgroup() -> u64 {
    let page: Page = pool_page();
    if page.is_none() {
        return 1;
    }
    let _ = os::rt_sanitize_flags();
    // Host limits are read before claiming `POOL_STARTING`, so a trap while probing them never
    // leaves the page wedged for other threads.
    if page.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire) == POOL_IDLE {
        crate::heme_alloc::threads_start();
        let (cpus, quota_cpus, budget, cap) = pool_probe_host_limits();
        let none: (u64, u64, u64) = (0, 0, 0);
        let started = pool_start_commit_with(
            page,
            cpus,
            quota_cpus,
            budget,
            cap,
            os::pool_tid(),
            none,
            Env::NONE,
        );
        if started != 0 {
            return started;
        }
    }
    {
        let mut spins: u64 = 0;
        loop {
            let s = page.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire);
            if s == POOL_RUNNING {
                break pool_effective_width_on(page);
            }
            if s != POOL_STARTING {
                break 1;
            }
            {
                spins = once_spin_or_park(page.word(POOL_STATE_OFF), POOL_STARTING, spins);
                continue;
            };
        }
    }
}

pub(crate) fn pool_start_init_body(
    page: Page,
    cpus: u64,
    limit: u64,
    quota_cpus: u64,
    budget: u64,
    cap: u64,
    out_a: Env,
) {
    let base_want = pool_base_want(cpus, limit);
    // The system gives the page with zeroes, and the generation says whether a pool has used it since.
    let used = page
        .w64(POOL_PAGE_GEN_OFF)
        .load(rt::sync::Ordering::Acquire)
        != 0;
    for slot in 0u64..if used { POOL_SLOTS } else { 0 } {
        page_deque_at(page, slot).w64(DQ_RING).set(0);
        page_deque_at(page, slot).w64(DQ_STAMPS).set(0);
        pool_st(page.word(POOL_TIDS_OFF + (slot << 3)), 0);
    }
    pool_st(page.word(POOL_PARKED_OFF), 0);
    pool_st(page.word(POOL_DEEP_PARKED_OFF), 0);
    pool_st(page.word(POOL_SEARCHING_OFF), 0);
    pool_st(page.word(POOL_DEAD_OFF), 0);
    pool_st(page.word(POOL_RESPAWNS_OFF), 0);
    page.w64(POOL_RETIRING_OFF)
        .store(0, rt::sync::Ordering::Relaxed);
    pool_st(page.word(POOL_RESPAWN_PENDING_W_OFF), 0);
    pool_st(page.word(POOL_BOOTING_OFF), 0);
    page.w32(POOL_SPAWN_DIRTY_OFF)
        .store(0, rt::sync::Ordering::Relaxed);
    page.w32(POOL_HANDOFF_PENDING_OFF)
        .store(0, rt::sync::Ordering::Relaxed);
    pool_st(page.word(POOL_BUDGET_HELD_OFF), 0);
    pool_st(page.word(POOL_SPAWN_RETRY_NS_OFF), 0);
    pool_st(page.word(POOL_SPAWN_BACKOFF_OFF), 0);
    pool_st(page.word(INJ_TOMBSTONES_OFF), 0);
    // `INJ_RING_OFF` is kept, so `INJ_STAMPS_OFF` is too.
    pool_st(page.word(INJ_COMPACT_GEN_OFF), 0);
    pool_st(page.word(INJ_SEQ_OFF), 0);
    pool_st(page.word(POOL_STRANDED_OFF), 0);
    pool_st(page.word(POOL_SPIN_SUPPRESS_OFF), 0);
    page.w32(POOL_CLOTMON_ARMED_OFF)
        .store(0, rt::sync::Ordering::Relaxed);
    pool_st(page.word(POOL_EXT_COMPLETED_OFF), 0);
    pool_st(page.word(POOL_RESCUE_SNAP_OFF), 0);
    pool_st(page.word(POOL_KEEPALIVE_NS_OFF), 0);
    page.w32(POOL_WIDTH_PROBE_OFF)
        .store(0, rt::sync::Ordering::Relaxed);
    for si in 0u64..if used { POOL_SLOTS } else { 0 } {
        let base: Stats = Stats::within(page.part(
            POOL_SLOT_STATS_OFF + si * POOL_SLOT_STATS_STRIDE,
            Stats::BYTES,
        ));
        for wi in 0u64..16 {
            pool_st(base.word((wi << 3)), 0);
        }
    }
    for ci in 0u64..if used { POOL_MAX_CHUNKS } else { 0 } {
        page.w64(POOL_CHUNKS_OFF + (ci << 3u64))
            .store(0, rt::sync::Ordering::Relaxed);
    }
    // `POOL_UNWINDING_OFF` and `POOL_WAKE_EPOCH_OFF` start zero from OS-zeroed `pool_page()`
    // allocation and are never reset here so a concurrent `std.rt.OffPoolTasks` unwind scanner cannot
    // lose its refcount or epoch across first compute-pool startup. `POOL_HOOK_OFF` is also
    // preserved untouched (written once by `pool_page()`).
    page.w64(POOL_CHUNKS_ACTIVE_OFF)
        .store(1, rt::sync::Ordering::Release);
    let page_gen: u64 = u64_add_wrap(
        os::root(ROOT_UNIQUE_ID).fetch_add(1, rt::sync::Ordering::Relaxed),
        1,
    );
    page.w64(POOL_PAGE_GEN_OFF).store(
        if page_gen == 0 { 1 } else { page_gen },
        rt::sync::Ordering::Release,
    );
    let (prev_budget, _): (u64, bool) = page.w64(BLK_BUDGET_OFF).compare_exchange(
        0,
        budget,
        rt::sync::Ordering::Release,
        rt::sync::Ordering::Acquire,
    );
    let eff_budget: u64 = if prev_budget != 0 {
        prev_budget
    } else {
        budget
    };
    let want: u64 = pool_initial_want(cpus, limit, quota_cpus, eff_budget, cap);
    pool_st(page.word(POOL_SLOT0_ACTIVE_OFF), 0);
    pool_st(page.word(POOL_IOSLOT_BIND_OFF), 0);
    pool_st(page.word(POOL_IOSLOT_READY_OFF), 0);
    pool_st(page.word(POOL_IOSLOT_PARKED_OFF), 0);
    page.w32(POOL_SPAWN_LOCK_OFF)
        .store(0, rt::sync::Ordering::Relaxed);
    pool_st(page.word(POOL_SPAWN_OWNER_OFF), 0);
    let slot0_ok: bool = if cap > 1 {
        // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped, or 0, and a ring that was published is never given back.
        let r0: Ring = unsafe { Ring::at(os::pool_ring_alloc(RING_BLOCK_BYTES)) };
        if r0.is_none() {
            false
        } else {
            // Record `r0` before any fallback zeroing so a trap mid-zero still frees it on rollback.
            out_a.w64(24).set(r0.addr());
            pool_ring_zero_if_fallback(r0, RING_BLOCK_BYTES);
            let d0: Dq = page_deque_at(page, 0);
            pool_st(d0.word(DQ_TOP), 0);
            d0.w64(DQ_RING).set(r0.addr());
            d0.w64(DQ_STAMPS).set(r0.word((RING_SLOTS << 6)).addr());
            pool_init_slot_on(page, 0)
        }
    } else {
        false
    };
    page.w64(POOL_P_MASK_OFF)
        .store(0, rt::sync::Ordering::SeqCst);
    pool_st(page.word(POOL_LENT_OFF), 0);
    let width: u64 = if slot0_ok { cap } else { 1 };
    let base_target: u64 = if slot0_ok { base_want.min(cap) } else { 1 };
    let target: u64 = if slot0_ok { want.min(cap) } else { 1 };
    page.w64(POOL_BASE_CAP_OFF)
        .store(width, rt::sync::Ordering::Release);
    page.w64(POOL_BASE_TARGET_OFF)
        .store(base_target, rt::sync::Ordering::Release);
    page.w64(POOL_TARGET_OFF)
        .store(target, rt::sync::Ordering::Release);
    page.w64(POOL_WIDTH_OFF)
        .store(width, rt::sync::Ordering::Release);
    page.w64(POOL_SPAWNED_OFF)
        .store(1, rt::sync::Ordering::Release);
    pool_st(page.word(POOL_PID_OFF), rt::os::current_pid() as u64);
    out_a.w64(0).set(target);
    out_a
        .w64(8)
        .set((if width > 1 { POOL_RUNNING } else { POOL_NONE }) as u64);
    out_a.w64(16).set(if slot0_ok { 1 } else { 0 });
}

/// Claims `POOL_STATE_OFF` (`POOL_IDLE -> POOL_STARTING`) and runs `pool_start`'s initialization
/// inside a `JobSys.run` trap firewall within one `@cold` frame (returning `0` when another thread
/// won the CAS). On a trap, clears the slot-0 ring fields, restores `POOL_IDLE` (plus
/// `wake_all_u32_raw`), frees any freshly allocated slot-0 ring, and re-raises so waiters never wedge.
#[cold]
pub fn pool_start_commit_with(
    page: Page,
    cpus: u64,
    quota_cpus: u64,
    budget: u64,
    cap: u64,
    self_tid: u64,
    init_hook: (u64, u64, u64),
    out_a: Env,
) -> u64 {
    // Direct intrinsics and `JobSys.run` keep zero counted helper calls between claiming
    // `POOL_STARTING` and settling `POOL_STATE_OFF` once registered in `unit_name_is_step_uncounted`.
    if !page
        .w32(POOL_STATE_OFF)
        .compare_exchange(
            POOL_IDLE,
            POOL_STARTING,
            rt::sync::Ordering::AcqRel,
            rt::sync::Ordering::Acquire,
        )
        .1
    {
        return 0;
    }
    let res = Words::new([1, POOL_NONE as u64, 0, 0, 0]);
    // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
    let local_a: Env = unsafe { Env::of(&res) };
    let res_a: Env = if !out_a.is_none() { out_a } else { local_a };
    res_a.w64(0).set(1);
    res_a.w64(8).set(POOL_NONE as u64);
    res_a.w64(16).set(0);
    res_a.w64(24).set(0);
    let tls: Tls = Tls::here();
    let prev_pb: u64 = tls.w64(TLS_PENDING_BOX).get();
    let prev_pd: u64 = tls.w64(TLS_PENDING_DROP).get();
    tls.w64(TLS_PENDING_BOX).set(0);
    tls.w64(TLS_PENDING_DROP).set(0);
    if init_hook.0 != 0 {
        let at: u64 = if init_hook.2 == 0 { 0 } else { init_hook.1 };
        // SAFETY: the code came from `os::parts` together with an environment of this kind, and the environment is there until the call returns.
        unsafe { os::job_run(init_hook.0, at) };
    } else {
        os::job_run_parts(os::parts(&mut || {
            let limit: u64 = os::root(ROOT_POOL_LIMIT).load(rt::sync::Ordering::Acquire);
            pool_start_init_body(page, cpus, limit, quota_cpus, budget, cap, res_a);
        }));
    }
    let raw_trap: u64 = tls.w64(TLS_JOB_TRAP_CODE).get();
    if raw_trap != 0 {
        tls.w64(TLS_JOB_TRAP_CODE).set(0);
    }
    let trap: u8 = (raw_trap & 0x7F) as u8;
    tls.w64(TLS_PENDING_BOX).set(prev_pb);
    tls.w64(TLS_PENDING_DROP).set(prev_pd);
    let target: u64 = res_a.w64(0).get();
    let next_state: u32 = res_a.w64(8).get() as u32;
    let slot0_ok: bool = res_a.w64(16).get() != 0;
    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped, or 0, and a ring that was published is never given back.
    let r0: Ring = unsafe { Ring::at(res_a.w64(24).get()) };
    let _ = std::hint::black_box::<u64>(local_a.addr());
    if trap != 0 {
        if !r0.is_none() {
            let d0: Dq = Dq::within(page.part(POOL_DEQUES_OFF, Dq::BYTES));
            d0.w64(DQ_RING).set(0);
            d0.w64(DQ_STAMPS).set(0);
        }
        let _ = page.w32(POOL_STATE_OFF).compare_exchange(
            POOL_STARTING,
            POOL_IDLE,
            rt::sync::Ordering::Release,
            rt::sync::Ordering::Relaxed,
        );
        os::wake_all(page.w32(POOL_STATE_OFF));
        if !r0.is_none() {
            let from_hook: bool = init_hook.0 != 0;
            let _ = rt_try_run(os::parts(&mut || {
                if from_hook {
                    os::rt_host_free(r0.addr());
                } else {
                    os::pool_ring_free(r0.addr(), RING_BLOCK_BYTES);
                }
            }));
            res_a.w64(24).set(0);
        }
        os::trap(trap, 0);
        return 1;
    }
    let remember: bool =
        slot0_ok && (tls.w64(TLS_FLAGS).get() & (POOL_WORKER_BIT | BLK_WORKER_BIT)) == 0;
    if remember {
        page.w64(POOL_TIDS_OFF)
            .store(self_tid, rt::sync::Ordering::Relaxed);
    }
    page.w32(POOL_STATE_OFF)
        .store(next_state, rt::sync::Ordering::Release);
    os::wake_all(page.w32(POOL_STATE_OFF));
    if remember {
        let _ = pool_slot_remember(page, 0);
    }
    if target == 0 { 1 } else { target }
}

/// Publishes `me` as `slot`'s owner on `page` and records [[TLS_POOL_SLOT_HINT]], first clearing
/// any stale `me` an exited thread left in another slot (`pool_tid()` is the address of
/// `@__blood_tls_tid`, unique only among live threads). Keeping each live tid in at most one
/// `POOL_TIDS_OFF` entry ensures [[pool_slot]] and [[scope_unwind_wait]]'s linear scan always
/// agree on slot ownership.
pub(crate) fn pool_worker_register(page: Page, slot: u64, me: u64) {
    let lim: u64 = pool_alloc_slots(page);
    for other in 0u64..lim {
        if other != slot {
            let _ = page_tid_at(page, other).r64().compare_exchange(
                me,
                0,
                rt::sync::Ordering::AcqRel,
                rt::sync::Ordering::Acquire,
            );
        }
    }
    page_tid_at(page, slot)
        .r64()
        .store(me, rt::sync::Ordering::Release);
    let _ = pool_slot_remember(page, slot);
}

/// Enters the searching state for detached worker `slot >= 1` while `2 * searching < target`.
/// Slot 0 (local-tag only) never enters, so it can never suppress detached-worker wakes.
pub(crate) fn pool_search_try_enter_on(page: Page, slot: u64) -> bool {
    if slot == 0 || slot >= POOL_MAX_SLOTS || !pool_slot_chunk_ready(page, slot) {
        return false;
    }
    let d: Dq = page_deque_at(page, slot);
    if d.w64(DQ_SEARCHING).load(rt::sync::Ordering::Relaxed) != 0 {
        return true;
    }
    let target: u64 = pool_target_on(page);
    if target == 0 {
        return false;
    }
    loop {
        let cur: u64 = page
            .w64(POOL_SEARCHING_OFF)
            .load(rt::sync::Ordering::Acquire);
        if (cur << 1) >= target {
            return false;
        }
        if page
            .w64(POOL_SEARCHING_OFF)
            .compare_exchange(
                cur,
                cur.wrapping_add(1),
                rt::sync::Ordering::AcqRel,
                rt::sync::Ordering::Relaxed,
            )
            .1
        {
            d.w64(DQ_SEARCHING).store(1, rt::sync::Ordering::Relaxed);
            return true;
        }
    }
}

/// Drops `slot`'s searching reservation (non-trapping, lock-free, no wake/spawn). Returns
/// `(was_searching, was_last)` where `was_last` is `true` iff this call dropped
/// `POOL_SEARCHING_OFF` `1 -> 0`. Callers entering job execution pass `was_last` into
/// `pool_run_on_exec` (`wake_backlog`) so the wake/spawn runs only after `PoolRunFrame` is live;
/// callers about to park run a `SeqCst` fence + `pool_any_work_on` when `was_searching` is true.
pub(crate) fn pool_search_dec_on(page: Page, slot: u64) -> (bool, bool) {
    if slot == 0 || slot >= POOL_MAX_SLOTS || !pool_slot_chunk_ready(page, slot) {
        return (false, false);
    }
    let d: Dq = page_deque_at(page, slot);
    if d.w64(DQ_SEARCHING).load(rt::sync::Ordering::Relaxed) == 0 {
        return (false, false);
    }
    d.w64(DQ_SEARCHING).store(0, rt::sync::Ordering::Relaxed);
    let prev: u64 = loop {
        let cur: u64 = page
            .w64(POOL_SEARCHING_OFF)
            .load(rt::sync::Ordering::SeqCst);
        if cur == 0 {
            break 0;
        }
        if page
            .w64(POOL_SEARCHING_OFF)
            .compare_exchange(
                cur,
                cur.wrapping_sub(1),
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::Relaxed,
            )
            .1
        {
            break cur;
        }
    };
    (true, prev == 1)
}

/// Wakes every non-dead deep-parked slot (unconditionally, even when `spawned < width`) and,
/// when `saw_slot0` is true and slot 0 is parked, wakes slot 0 directly. Called after advancing
/// `INJ_TAIL_OFF` or `DQ_BOTTOM` following a spill or single-scope injector batch so a waiter scanning deques/injector
/// during the claim-to-publish window cannot miss the moved job (including off-pool waiters parked
/// on `INJ_WAIT_WAKE_OFF`). Non-trapping (atomics + futex).
pub(crate) fn pool_wake_migrated_on(page: Page, saw_slot0: bool) {
    os::fence(rt::sync::Ordering::SeqCst);
    let _ = pool_wake_all_deep_on(page);
    if saw_slot0 && (page.w64(POOL_PARKED_OFF).load(rt::sync::Ordering::SeqCst) & 1) != 0 {
        pool_wake_slot_only(page, 0);
    }
    pool_wake_ext_if_waiting(page);
}

/// Drops `slot`'s searching reservation, fences `SeqCst`, and checks `pool_any_work_on`. Whenever
/// this call dropped `POOL_SEARCHING_OFF` `1 -> 0` and work is visible, immediately wakes/spawns
/// a peer so a suppressed pusher is never stranded. Returns `true` iff `slot` was searching and
/// work was visible.
pub(crate) fn pool_search_leave_on(page: Page, slot: u64) -> bool {
    let (was_s, was_last) = pool_search_dec_on(page, slot);
    if !was_s {
        return false;
    }
    os::fence(rt::sync::Ordering::SeqCst);
    let any: bool = pool_any_work_on(page);
    if was_last && any {
        pool_wake_or_spawn_on(page, 0, true);
    }
    any
}

/// Brackets top-level injector/steal execution with `DQ_HELP` `depth -> depth + 1 -> depth` so
/// a nested help inside the executed job cannot overwrite `page_exec_live_at[slot][0]`.
pub(crate) fn pool_top_try_inj_on(page: Page, slot: u64, d: Dq, also_steal: bool) -> bool {
    let depth: u64 = pool_ld(d.word(DQ_HELP));
    pool_st(d.word(DQ_HELP), depth + 1);
    let end_86__ = {
        pool_inj_run_on(page, 0, 0, 0, slot, depth, true)
            || (also_steal && pool_steal_one_random_on(page, slot, d, depth, 0, true))
    };
    pool_st(d.word(DQ_HELP), depth);
    end_86__
}

/// Clears `slot`'s `IoSlot` fairness bits and its tid on `page` (`CAS(me -> 0)`) and resets [[TLS_POOL_SLOT_HINT]] before a
/// detached worker exits on a width shrink, so a later thread that recycles `me` never inherits a
/// dead worker's slot entry.
pub(crate) fn pool_worker_unregister(page: Page, slot: u64, me: u64) {
    let _ = pool_search_leave_on(page, slot);
    pool_ioslot_reset_on(page, slot);
    if slot < POOL_MAX_SLOTS && pool_slot_chunk_ready(page, slot) {
        let _ = page_tid_at(page, slot).r64().compare_exchange(
            me,
            0,
            rt::sync::Ordering::AcqRel,
            rt::sync::Ordering::Acquire,
        );
    }
    pool_preempt_unbind();
    os::tls_set(TLS_POOL_SLOT_PAGE, 0);
    os::tls_set(TLS_POOL_SLOT_HINT, 0);
}

/// Scrubs any stale `me` from all allocated slot tid entries on `page` (`CAS(me -> 0)`) and resets
/// [[TLS_POOL_SLOT_HINT]], so a `std.rt.OffPoolTasks` worker that recycles an exited slot-0 owner's
/// `@__blood_tls_tid` never leaves its tid behind on entry or exit.
pub fn pool_worker_scrub_tid(page: Page, me: u64) {
    if !page.is_none() && me != 0 {
        let lim: u64 = pool_alloc_slots(page);
        for slot in 0u64..lim {
            let _ = page_tid_at(page, slot).r64().compare_exchange(
                me,
                0,
                rt::sync::Ordering::AcqRel,
                rt::sync::Ordering::Acquire,
            );
        }
    }
    pool_preempt_unbind();
    os::tls_set(TLS_POOL_SLOT_PAGE, 0);
    os::tls_set(TLS_POOL_SLOT_HINT, 0);
}

/// Waits until `slot` is published in `POOL_SPAWNED_OFF` (or a synthetic zeroed page leaves it `0`
/// or `POOL_WIDTH_OFF` already shrank past `slot`). Parks on `DQ_WAKE` without setting
/// `POOL_PARKED_OFF`, paired with [[pool_publish_slot_on]]. When `park_probe != 0`, stores
/// `seq + 1` (`SeqCst`) immediately before each `park_u32` so tests can observe the exact wake
/// sequence without sleeping.
#[inline]
pub(crate) fn pool_wait_published_with(page: Page, slot: u64, park_probe: Word) {
    let wake_a: Word = page_deque_at(page, slot).word(DQ_WAKE);
    loop {
        let seq: u32 = wake_a.r32().load(rt::sync::Ordering::SeqCst);
        let sp: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::SeqCst);
        let w: u64 = page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::SeqCst);
        if sp > slot || sp == 0 || slot >= w {
            return;
        }
        if !park_probe.is_none() {
            park_probe
                .r64()
                .store(seq as u64 + 1, rt::sync::Ordering::SeqCst);
        }
        os::park(wake_a.r32(), seq);
    }
}

/// Waits until `slot` is published in `POOL_SPAWNED_OFF`, without setting `POOL_PARKED_OFF`.
pub(crate) fn pool_wait_published(page: Page, slot: u64) {
    pool_wait_published_with(page, slot, Word::NONE);
}

/// A pool worker: it takes its slot (scrubbing any recycled-tid duplicate first so a live thread
/// owns at most one `POOL_TIDS_OFF` entry), runs jobs (its own, else stolen) until there are none,
/// pauses briefly in user space, and parks on its futex wake word with its slab caches trimmed.
/// On a width shrink it tears down its arena and slab caches, clears its slot tid and
/// [[TLS_POOL_SLOT_HINT]], and exits.
pub(crate) fn pool_worker_init_step(slot: u64, ctx_a: Ctx) {
    os::tsys_thread_init();
    os::tls_set(TLS_FLAGS, os::tls_get(TLS_FLAGS) | POOL_WORKER_BIT);
    // SAFETY: both names are for the same words, and the second record is not larger.
    let page: Page = unsafe { Page::at(pool_at(0).addr()) };
    let me: u64 = os::pool_tid();
    ctx_a.w64(WCTX_PAGE).set(page.addr());
    ctx_a.w64(WCTX_ME).set(me);
    if slot == 0 || slot >= POOL_MAX_SLOTS || !pool_slot_chunk_ready(page, slot) {
        ctx_a.w64(WCTX_EXIT).set(2);
        return;
    }
    ctx_a.w64(WCTX_GEN).set(
        page_deque_at(page, slot)
            .w64(DQ_GEN)
            .load(rt::sync::Ordering::Acquire),
    );
    pool_worker_register(page, slot, me);
    pool_wait_published(page, slot);
    if slot >= page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire) {
        let _ = pool_slot_mark_bit(page, POOL_BOOTING_OFF, CH_BOOTING_OFF, slot, false);
        let _ = pool_p_give(page, slot);
        ctx_a.w64(WCTX_EXIT).set(1);
        worker_teardown(true);
        if pool_budget_transfer_slot(page, slot) {
            ctx_a.w64(WCTX_OWES).set(1);
        }
        pool_worker_unregister(page, slot, me);
        ctx_a.w64(WCTX_EXIT).set(2);
        return;
    }
    let san: bool = (os::rt_sanitize_flags() & CACHE_SAN_ACTIVE) != 0;
    ctx_a.w64(WCTX_SAN).set(if san { 1 } else { 0 });
    if !san {
        let _ = worker_try_enter();
    }
}

pub(crate) fn pool_worker_loop_body(slot: u64, ctx_a: Ctx) {
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let page: Page = unsafe { Page::at(ctx_a.w64(WCTX_PAGE).get()) };
    let me: u64 = ctx_a.w64(WCTX_ME).get();
    let san: bool = ctx_a.w64(WCTX_SAN).get() != 0;
    let mut boot_cleared = false;
    let self_dq: Dq = page_deque_at(page, slot);
    pool_preempt_bind(page, slot, true);
    {
        let mut spins: u64 = 0;
        loop {
            if (pool_ld(self_dq.word(DQ_BLK_GEN)) & 1) != 0 {
                blk_gen_invalidate(self_dq);
            }
            {
                if os::steps() == 0 {
                    // SAFETY: the number is a line of the page or of a chunk.
                    let pp0: Stats = unsafe { Stats::at(os::tls_get(TLS_PREEMPT_PTR)) };
                    if !pp0.is_none() {
                        pool_preempt_clear_slot(pp0);
                    }
                    os::tls_clear_reent_flags(TLS_FLAG_PREEMPT_ACTIVE | PROF_TLS_ACTIVE);
                } else {
                    os::tls_clear_reent_flags(PROF_TLS_ACTIVE);
                }
            }
            let holds = pool_p_take(page, slot);
            if !boot_cleared {
                // Clear `POOL_BOOTING_OFF` right after `pool_p_take` so the reservation hands straight
                // over to `POOL_P_MASK_OFF` (or the worker is about to park/recheck) with no gap.
                let _ = pool_slot_mark_bit(page, POOL_BOOTING_OFF, CH_BOOTING_OFF, slot, false);
                boot_cleared = true;
            }
            if holds {
                let d: Dq = page_deque_at(page, slot);
                let tick: u64 = d.w64(DQ_TICK).get() + 1;
                let local_ran: bool = if tick >= POOL_INJ_POLL_TICK {
                    d.w64(DQ_TICK).set(0);
                    pool_top_try_inj_on(page, slot, d, false)
                        || pool_pop_run_on(page, slot, d, true, false)
                } else {
                    d.w64(DQ_TICK).set(tick);
                    pool_pop_run_on(page, slot, d, true, false)
                };
                if local_ran {
                    ctx_a.w64(WCTX_CONSEC).set(0);
                    let _ = pool_search_leave_on(page, slot);
                    if pool_p_over(page) {
                        let _ = pool_p_release_on(page, slot);
                    }
                    {
                        spins = 0;
                        continue;
                    };
                }
                let io_yield: bool = pool_ioslot_should_yield_on(page, slot);
                let searching: bool = if io_yield {
                    false
                } else {
                    pool_search_try_enter_on(page, slot)
                };
                let ran: bool = if searching {
                    pool_help_on(page, slot, true, 0, 0, WaitHelp::WidenWhenFull)
                } else if io_yield {
                    false
                } else {
                    pool_top_try_inj_on(page, slot, d, true)
                };
                if ran {
                    ctx_a.w64(WCTX_CONSEC).set(0);
                    let _ = pool_search_leave_on(page, slot);
                    if pool_p_over(page) {
                        let _ = pool_p_release_on(page, slot);
                    }
                    {
                        spins = 0;
                        continue;
                    };
                }
                if searching
                    && spins < 4
                    && pool_ld(page.word(POOL_SPIN_SUPPRESS_OFF)) == 0
                    && pool_slot_holds_p(page, slot)
                {
                    pool_spin_pause(spins);
                    {
                        spins = spins + 1;
                        continue;
                    };
                }
                // Dekker push-vs-searcher-park handshake: drop `POOL_SEARCHING_OFF` with `SeqCst`,
                // fence, rescan, and always wake when `1 -> 0` sees work (never discarding `was_last`
                // across `continue(0)` or an `IoSlot` yield).
                if pool_search_leave_on(page, slot) && !pool_ioslot_should_yield_on(page, slot) {
                    {
                        spins = 0;
                        continue;
                    };
                }
            } else {
                let _ = pool_search_leave_on(page, slot);
            }
            let _ = pool_p_release_on(page, slot);
            if !san {
                worker_exit_keep(true, SLAB_KEEP_IDLE);
            }
            if slot >= page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire) {
                ctx_a.w64(WCTX_EXIT).set(1);
                worker_teardown(true);
                if pool_budget_transfer_slot(page, slot) {
                    ctx_a.w64(WCTX_OWES).set(1);
                }
                pool_worker_unregister(page, slot, me);
                ctx_a.w64(WCTX_EXIT).set(2);
                break;
            }
            if pool_park_idle_on(page, slot) && pool_carrier_retire_with(page, slot, me, ctx_a) {
                // Slot is already unregistered and `WCTX_EXIT == 2`: never let a trap in teardown
                // resurrect this worker or mark the possibly-reused slot in `POOL_DEAD_OFF`.
                ctx_a.w64(WCTX_EXIT).set(2);
                let _ = rt_try_run(os::parts(&mut || worker_teardown(true)));
                if os::rt_state_get(STATE_ARENA_BASE) != 0 {
                    let _ = rt_try_run(os::parts(&mut || worker_teardown(false)));
                }
                break;
            }
            ctx_a.w64(WCTX_CONSEC).set(0);
            {
                spins = 0;
                continue;
            };
        }
    }
}

/// Spawns a bounded replacement detached worker on the global root pool when the last live
/// worker aborts with queued work remaining: into a dead carrier's slot below `POOL_WIDTH_OFF` once
/// its abort cleanup ended ([[pool_reusable_dead_slot_locked]]), else by advancing into a fresh
/// slot up to `POOL_SLOTS` (including at `width == 2`), capped at `POOL_MAX_RESPAWNS` past
/// `POOL_WIDTH_OFF`. Returns `true` once another worker is live, no work remains, or
/// `pool_spawn_thread_on` hands ownership to the new thread. When `rb != 0`, records
/// `[old_w, 0, widened_w]` at `rb + 8..32` around a speculative widening so a trap can roll it back
/// if `next_slot` was never published, and a taken-over dead slot at `rb + 16` (with `rb + 0` set
/// once its thread exists) so a trap can give it back if no thread took it.
pub(crate) fn pool_try_spawn_replacement_at(page: Page, rb: Env) -> bool {
    pool_try_spawn_replacement_with(page, rb, false)
}

/// Atomically reserves a budget unit (if not already held for `slot`), advances `DQ_GEN`, records
/// `(rb + 8 = g_next, rb + 16 = slot)` (disjoint from `over_w`'s `old_w`), clears `POOL_DEAD_OFF`,
/// and marks `POOL_BOOTING_OFF` using direct intrinsics only. Caller holds `POOL_SPAWN_LOCK_OFF`.
/// Registered in `compiler.unit_name_is_step_uncounted` so no step-budget trap can interrupt a
/// dead-slot takeover between reserving its budget unit and populating `rb`.
#[cold]
pub fn pool_claim_hole_slot(page: Page, slot: u64, rb: Env) -> bool {
    if page.is_none() || slot == 0 || slot >= POOL_MAX_SLOTS {
        return false;
    }
    let ch: Chunk = if slot >= POOL_SLOTS {
        // SAFETY: the word holds only what `pool_chunk_map_commit` mapped, or 0, and a chunk is never given back.
        unsafe {
            Chunk::at(
                page.w64(POOL_CHUNKS_OFF.wrapping_add(((slot >> 6u64) << 3u64)))
                    .load(rt::sync::Ordering::Acquire),
            )
        }
    } else {
        Chunk::NONE
    };
    if slot >= POOL_SLOTS && ch.is_none() {
        return false;
    }
    let bit: u64 = 1u64 << (slot & 63);
    let held_a: Word = if slot < POOL_SLOTS {
        page.word(POOL_BUDGET_HELD_OFF)
    } else {
        ch.word(CH_BUDGET_HELD_OFF)
    };
    if (held_a.r64().load(rt::sync::Ordering::SeqCst) & bit) == 0 {
        let budget: u64 = page.w64(BLK_BUDGET_OFF).load(rt::sync::Ordering::SeqCst);
        loop {
            let used: u64 = page
                .w64(BLK_BUDGET_USED_OFF)
                .load(rt::sync::Ordering::SeqCst);
            if budget != 0 && used.wrapping_add(1) >= budget {
                return false;
            }
            if page
                .w64(BLK_BUDGET_USED_OFF)
                .compare_exchange(
                    used,
                    used.wrapping_add(1),
                    rt::sync::Ordering::SeqCst,
                    rt::sync::Ordering::Relaxed,
                )
                .1
            {
                break;
            }
        }
        loop {
            let m: u64 = held_a.r64().load(rt::sync::Ordering::SeqCst);
            if (m & bit) != 0 {
                break;
            }
            if held_a
                .r64()
                .compare_exchange(
                    m,
                    m | bit,
                    rt::sync::Ordering::SeqCst,
                    rt::sync::Ordering::Relaxed,
                )
                .1
            {
                break;
            }
        }
    }
    let d_hole: Dq = if slot < POOL_SLOTS {
        Dq::within(page.part(
            POOL_DEQUES_OFF.wrapping_add(slot.wrapping_mul(DQ_BYTES)),
            Dq::BYTES,
        ))
    } else {
        Dq::within(ch.part(
            CH_DEQUES_OFF.wrapping_add((slot & 63).wrapping_mul(DQ_BYTES)),
            Dq::BYTES,
        ))
    };
    let g_next: u64 = d_hole
        .w64(DQ_GEN)
        .load(rt::sync::Ordering::SeqCst)
        .wrapping_add(1);
    d_hole.w64(DQ_GEN).store(g_next, rt::sync::Ordering::SeqCst);
    if !rb.is_none() {
        rb.w64(8).set(g_next);
        rb.w64(16).set(slot);
    }
    let dead_a: Word = if slot < POOL_SLOTS {
        page.word(POOL_DEAD_OFF)
    } else {
        ch.word(CH_DEAD_OFF)
    };
    loop {
        let m: u64 = dead_a.r64().load(rt::sync::Ordering::SeqCst);
        if (m & bit) == 0 {
            break;
        }
        if dead_a
            .r64()
            .compare_exchange(
                m,
                m ^ bit,
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::Relaxed,
            )
            .1
        {
            break;
        }
    }
    // Step-uncounted commit boundary: use direct atomic intrinsics (no counted helper call).
    if page
        .w64(POOL_UNWINDING_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0
    {
        let _ = page
            .w64(POOL_WAKE_EPOCH_OFF)
            .fetch_add(1, rt::sync::Ordering::SeqCst);
    }
    let boot_a: Word = if slot < POOL_SLOTS {
        page.word(POOL_BOOTING_OFF)
    } else {
        ch.word(CH_BOOTING_OFF)
    };
    loop {
        let m: u64 = boot_a.r64().load(rt::sync::Ordering::SeqCst);
        if (m & bit) != 0 {
            break;
        }
        if boot_a
            .r64()
            .compare_exchange(
                m,
                m | bit,
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::Relaxed,
            )
            .1
        {
            break;
        }
    }
    true
}

/// [[pool_try_spawn_replacement_at]]; with `force` (the rescue thread, or a due retry of a failed
/// replacement) it also replaces when a live but blocked carrier remains, as long as queued work
/// still has no free carrier. A transient `EAGAIN` past the cap arms [[pool_replace_backoff_locked]]
/// so the replacement is retried once the deadline passes; success clears it.
pub(crate) fn pool_try_spawn_replacement_with(page: Page, rb: Env, force: bool) -> bool {
    if page.is_none() || page.addr() != os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire) {
        return false;
    }
    // Read before any carrier is judged live or idle: a carrier that aborts after this read and
    // arms its own replacement moves the epoch, so the clears below re-arm its request.
    let e_in: u64 = pool_replace_epoch(page);
    pool_spawn_lock_no_hint(page);
    let cur: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
    let live_ok: bool = cur >= 2 && pool_has_live_worker_on(page, cur);
    if live_ok && (!force || pool_need_spawn_on(page, cur) == 0) {
        if page
            .w64(POOL_REPLACE_PENDING_OFF)
            .load(rt::sync::Ordering::SeqCst)
            != 0
        {
            pool_replace_clear_since(page, e_in, false);
        }
        pool_spawn_unlock_and_recheck_wake_only(page, true);
        return true;
    }
    if !pool_any_work_on(page) {
        pool_spawn_unlock_and_recheck_wake_only(page, true);
        return true;
    }
    let old_w: u64 = page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire);
    // A dead carrier's slot below the width is taken over before a fresh one past it: that widens
    // nothing and spends no respawn allowance, so neither a full slot table nor a spent allowance
    // leaves queued work without a carrier while carriers keep dying and their units come back.
    let lim: u64 = cur.min(old_w);
    let hole: u64 = pool_reusable_dead_slot_locked(page, lim);
    let next_slot: u64 = if hole != 0 {
        hole
    } else if cur >= 1 {
        cur
    } else {
        1
    };
    let over_w: bool = hole == 0 && next_slot >= old_w;
    let respawns: u64 = pool_ld(page.word(POOL_RESPAWNS_OFF));
    if hole == 0 && (next_slot >= POOL_MAX_SLOTS || (over_w && respawns >= POOL_MAX_RESPAWNS)) {
        if pool_has_dead_slot_on(page, lim) {
            // A dead slot whose abort cleanup is still finishing is free to take over shortly:
            // keep the replacement pending behind a backoff.
            pool_replace_backoff_locked(page);
            pool_spawn_unlock_and_recheck_wake_only(page, true);
            return false;
        }
        if next_slot < POOL_MAX_SLOTS {
            page.w64(POOL_REPLACE_PENDING_OFF)
                .store(0, rt::sync::Ordering::SeqCst);
            // An abort that armed a request since `e_in` can no longer be served by any
            // replacement: its jobs go stranded, exactly as that abort would have flagged them
            // with the allowance spent.
            if pool_replace_epoch(page) != e_in {
                os::not_translated("pool_abort_flag_stranded");
            }
        }
        pool_spawn_unlock_and_recheck_wake_only(page, true);
        return false;
    }
    let reserved_ok: bool = if hole != 0 {
        if pool_retired_count_on(page) != 0 {
            let _ = pool_reap_retired(page);
        }
        pool_claim_hole_slot(page, next_slot, rb)
    } else if !pool_chunk_ensure_locked(page, next_slot) {
        if !over_w {
            pool_cap_shrink_locked(page, next_slot);
        }
        pool_spawn_unlock_and_recheck_wake_only(page, false);
        return false;
    } else {
        pool_budget_try_reserve_slot(page, next_slot)
    };
    if !reserved_ok {
        // No unit free (it may still be charged to the aborting worker until its join): keep the
        // replacement pending behind a backoff instead of dropping it, so a later first-worker
        // attempt is not refused for good by `spawned >= width`. The join that frees the unit
        // makes the retry due at once and wakes the rescue thread ([[pool_budget_freed_notify]]).
        if over_w || hole != 0 {
            pool_replace_backoff_locked(page);
        }
        pool_spawn_unlock_and_recheck_wake_only(page, true);
        return false;
    }
    if !pool_init_slot_with(page, next_slot, hole != 0) {
        if hole != 0 {
            let _ = pool_slot_mark_bit(page, POOL_BOOTING_OFF, CH_BOOTING_OFF, next_slot, false);
            let _ = pool_slot_mark_bit(page, POOL_DEAD_OFF, CH_DEAD_OFF, next_slot, true);
            pool_replace_backoff_locked(page);
        } else if !over_w {
            pool_cap_shrink_locked(page, next_slot);
        }
        let _ = pool_budget_release_slot(page, next_slot);
        if !rb.is_none() && hole != 0 {
            rb.w64(16).set(0);
        }
        pool_spawn_unlock_and_recheck_wake_only(page, false);
        return false;
    }
    if hole != 0 {
        // The old carrier's parked marks go with it, and until the new thread exists the slot
        // counts as booting, never as an idle carrier free to take work.
        let _ = pool_slot_mark_bit(
            page,
            POOL_DEEP_PARKED_OFF,
            CH_DEEP_PARKED_OFF,
            next_slot,
            false,
        );
        let _ = pool_slot_mark_bit(page, POOL_PARKED_OFF, CH_PARKED_OFF, next_slot, false);
        pool_unwind_note_wake(page);
        let _ = pool_slot_mark_bit(page, POOL_BOOTING_OFF, CH_BOOTING_OFF, next_slot, true);
    }
    if over_w {
        let widened_w: u64 = next_slot + 1;
        if !rb.is_none() {
            rb.w64(8).set(old_w);
            rb.w64(16).set(0);
            rb.w64(24).set(widened_w);
        }
        pool_st(page.word(POOL_RESPAWN_PENDING_W_OFF), widened_w);
        // Widen `POOL_WIDTH_OFF` before `pool_spawn_thread_on` publishes `next_slot` so
        // `pool_worker_init_step` never sees `next_slot >= width` and exits immediately.
        page.w64(POOL_WIDTH_OFF)
            .store(widened_w, rt::sync::Ordering::Release);
    }
    // Read before the new carrier can exist: a request it arms by aborting at once is kept.
    let e0: u64 = pool_replace_epoch(page);
    if !pool_spawn_thread_on(
        page,
        next_slot,
        if hole != 0 {
            // SAFETY: both names are for the same words, and the second record is not larger.
            unsafe { Word::at(rb.addr()) }
        } else {
            Word::NONE
        },
    ) {
        if hole != 0 {
            // The slot stays a dead one, its jobs untouched, for the retry after the backoff.
            let _ = pool_slot_mark_bit(page, POOL_BOOTING_OFF, CH_BOOTING_OFF, next_slot, false);
            let _ = pool_slot_mark_bit(page, POOL_DEAD_OFF, CH_DEAD_OFF, next_slot, true);
        }
        let _ = pool_budget_release_slot(page, next_slot);
        if !rb.is_none() {
            rb.w64(16).set(0);
        }
        if over_w || hole != 0 {
            if over_w {
                pool_width_shrink_locked(page, old_w);
            }
            pool_replace_backoff_locked(page);
        } else {
            pool_cap_shrink_locked(page, next_slot);
        }
        if !rb.is_none() {
            rb.w64(24).set(0);
        }
        pool_spawn_unlock_and_recheck_wake_only(page, false);
        return false;
    }
    if !rb.is_none() {
        rb.w64(16).set(0);
        rb.w64(24).set(0);
    }
    if page
        .w64(POOL_REPLACE_PENDING_OFF)
        .load(rt::sync::Ordering::Acquire)
        != 0
    {
        let base_cap: u64 = page
            .w64(POOL_BASE_CAP_OFF)
            .load(rt::sync::Ordering::Acquire);
        let healthy: bool = base_cap <= page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire);
        pool_replace_clear_since(page, e0, healthy);
    }
    pool_spawn_unlock_and_recheck_wake_only(page, true);
    let _ = pool_rescue_start(page);
    true
}

pub(crate) fn pool_try_spawn_replacement_on(page: Page) -> bool {
    pool_try_spawn_replacement_at(page, Env::NONE)
}

/// [[pool_try_spawn_replacement_with]] for callers outside the abort cleanup (the rescue pass, a due
/// retry): records the speculative widening in a local rollback cell and runs the attempt inside a
/// trap firewall, so a trap before the new slot is published releases the spawn lock and any
/// unpublished reservation ([[unwind_recover_self_locks]]) and rolls the widening back
/// ([[pool_rollback_widening_body]]), or a taken-over dead slot no thread took
/// ([[pool_rollback_hole_body]]), before the trap is raised again. Whether a carrier is live.
pub(crate) fn pool_try_spawn_replacement_guarded(page: Page, force: bool) -> bool {
    let rb = Words::new([0, 0, 0, 0, 0]);
    // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
    let rb_a: Env = unsafe { Env::of(&rb) };
    let trap: u8 = rt_try_run(os::parts(&mut || {
        if pool_try_spawn_replacement_with(page, rb_a, force) {
            rb_a.w64(32).set(1);
        }
    }));
    let ok: bool = rb_a.w64(32).get() != 0;
    let _ = std::hint::black_box::<u64>(rb_a.addr());
    if trap == 0 {
        return ok;
    }
    let tid: u64 = os::pool_tid();
    os::not_translated("unwind_recover_self_locks");
    if rb_a.w64(24).get() != 0 {
        if rt_try_run(os::parts(&mut || pool_rollback_widening_body(page, rb_a))) != 0 {
            os::not_translated("unwind_recover_self_locks");
        }
    }
    if rb_a.w64(16).get() != 0 {
        if rt_try_run(os::parts(&mut || pool_rollback_hole_body(page, rb_a))) != 0 {
            os::not_translated("unwind_recover_self_locks");
        }
    }
    os::trap(trap, 0);
    false
}

pub(crate) fn pool_steal_take_on(v: Dq) -> PoolJob {
    let none = PoolJob {
        code: 0,
        live: 0,
        pay: 0,
        tag: 0,
        e0: 0,
        e1: 0,
        e2: 0,
        e3: 0,
        e4: 0,
        migrated: false,
    };
    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped, or 0, and a ring that was published is never given back.
    let ring: Ring = unsafe { Ring::at(v.w64(DQ_RING).get()) };
    if ring.is_none() {
        return none;
    }
    loop {
        let t: u64 = v.w64(DQ_TOP).load(rt::sync::Ordering::Acquire);
        os::fence(rt::sync::Ordering::SeqCst);
        let b: u64 = v.w64(DQ_BOTTOM).load(rt::sync::Ordering::Acquire);
        if t >= b {
            return none;
        }
        let st_a: Word = dq_stamp_addr(v, t);
        let (job, st, _) = dq_read_stamped(
            Slot::within(ring.part(((t & RING_MASK) << 6), Slot::BYTES)),
            st_a,
        );
        if st == STAMP_WRITING {
            continue;
        }
        let claimed: bool = (st & STAMP_CLAIMED) == 0 && dq_claim_stamp(st_a, st);
        let (_, won): (u64, bool) = v.w64(DQ_TOP).compare_exchange(
            t,
            t.wrapping_add(1),
            rt::sync::Ordering::SeqCst,
            rt::sync::Ordering::Relaxed,
        );
        if won {
            dq_stamp_retire(st_a, st | STAMP_CLAIMED);
        }
        if claimed && (st != 0 || won) {
            return job;
        }
    }
}

/// Acquires a runtime mutex without calling [[pool_block_hint]], avoiding off-pool wake/spawn
/// allocation on rollback and stranded-job claim while wake/spawn and trap-chain metadata
/// publication remain wrapped in [[rt_try_run]].
/// Pairs directly with [[std.rt.mutex_unlock_at]] and records owner tid for [[unwind_recover_self_locks]].
pub(crate) fn pool_lock_no_hint(lock_a: Word, owner_a: Word) {
    let mut spins: u64 = 0;
    while !mutex_try_lock_at(lock_a.r32(), owner_a.r64()) {
        if spins < 32 {
            pool_spin_pause(spins & 7);
            spins = spins.wrapping_add(1);
        } else {
            os::yield_now();
        }
    }
}

#[inline]
pub(crate) fn pool_spawn_lock_no_hint(page: Page) {
    pool_lock_no_hint(
        page.word(POOL_SPAWN_LOCK_OFF),
        page.word(POOL_SPAWN_OWNER_OFF),
    );
}

/// Marks a last-worker replacement on `page` pending and due now (an already armed deadline
/// stands). Lock-free.
pub(crate) fn pool_replace_arm_now(page: Page) {
    page.w64(POOL_REPLACE_PENDING_OFF)
        .store(1, rt::sync::Ordering::SeqCst);
    let _ = page.w64(POOL_SPAWN_RETRY_NS_OFF).compare_exchange(
        0,
        1,
        rt::sync::Ordering::SeqCst,
        rt::sync::Ordering::Relaxed,
    );
}

/// `page`'s replacement epoch ([[POOL_REPLACE_EPOCH_OFF]]), read by a creator before it publishes a
/// carrier whose start satisfies the pending request.
#[inline]
pub(crate) fn pool_replace_epoch(page: Page) -> u64 {
    page.w64(POOL_REPLACE_EPOCH_OFF)
        .load(rt::sync::Ordering::SeqCst)
}

/// Clears `page`'s pending replacement (and, with `retry`, its spawn-retry deadline and backoff)
/// once a carrier published after the creator read epoch `e0` satisfied it. An abort that armed a
/// new request since (its epoch bump precedes its writes, and this re-reads the epoch after the
/// clears) is re-armed, so the request of a just-published carrier that aborted at once survives.
/// Caller holds `POOL_SPAWN_LOCK_OFF`.
pub(crate) fn pool_replace_clear_since(page: Page, e0: u64, retry: bool) {
    page.w64(POOL_REPLACE_PENDING_OFF)
        .store(0, rt::sync::Ordering::SeqCst);
    if retry {
        page.w64(POOL_SPAWN_BACKOFF_OFF)
            .store(0, rt::sync::Ordering::Release);
        page.w64(POOL_SPAWN_RETRY_NS_OFF)
            .store(0, rt::sync::Ordering::SeqCst);
    }
    if pool_replace_epoch(page) != e0 {
        pool_replace_arm_now(page);
        pool_rescue_wake(page);
    }
}

/// Rolls back a speculative widening recorded at `rb_a` (`[spawned_or_live, old_w, 0, widened_w]`)
/// under [[pool_spawn_lock_no_hint]] if `next_slot` was never published, or commits any still-armed
/// `POOL_RESPAWN_PENDING_W_OFF` if publication already happened. A competing shrink before rollback
/// already cleared `POOL_RESPAWN_PENDING_W_OFF` via [[pool_width_shrink_locked]].
pub(crate) fn pool_rollback_widening_body(page: Page, rb_a: Env) {
    let widened_w: u64 = rb_a.w64(24).get();
    if widened_w == 0 {
        return;
    }
    let old_w: u64 = rb_a.w64(8).get();
    pool_spawn_lock_no_hint(page);
    let spawned: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
    if spawned >= widened_w {
        // Thread was published before the trap (e.g. post-spawn `rt_free`); commit idempotently.
        pool_respawn_commit_locked(page, spawned);
        rb_a.w64(0).set(1);
    } else if page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire) == widened_w {
        pool_width_shrink_locked(page, old_w);
    }
    pool_spawn_unlock_and_recheck_wake_only(page, true);
}

/// Gives back the dead slot `rb_a + 16` that [[pool_try_spawn_replacement_with]] took over when a
/// trap unwound past its failure cleanup before any thread took it (`rb_a + 0` still `0`): the slot
/// is dead again and not booting, its budget unit released (at most once, so never twice with that
/// cleanup) and the replacement kept pending behind a backoff. Unwinding releases only reservations
/// at or above `POOL_SPAWNED_OFF` ([[unwind_recover_self_locks]]), never this one below it.
pub(crate) fn pool_rollback_hole_body(page: Page, rb_a: Env) {
    let slot: u64 = rb_a.w64(16).get();
    if slot == 0
        || slot >= POOL_MAX_SLOTS
        || !pool_slot_chunk_ready(page, slot)
        || rb_a.w64(0).get() != 0
    {
        return;
    }
    pool_spawn_lock_no_hint(page);
    if page_deque_at(page, slot)
        .w64(DQ_GEN)
        .load(rt::sync::Ordering::Acquire)
        != rb_a.w64(8).get()
    {
        rb_a.w64(16).set(0);
        pool_spawn_unlock_and_recheck_wake_only(page, false);
        return;
    }
    let _ = pool_slot_mark_bit(page, POOL_BOOTING_OFF, CH_BOOTING_OFF, slot, false);
    let _ = pool_slot_mark_bit(page, POOL_DEAD_OFF, CH_DEAD_OFF, slot, true);
    let _ = pool_budget_release_slot(page, slot);
    pool_replace_backoff_locked(page);
    rb_a.w64(16).set(0);
    pool_spawn_unlock_and_recheck_wake_only(page, false);
}

/// The OS-thread entry of every pool-owned thread (`pthread_create` / [[pool_worker_main_win]]):
/// dispatches on its argument to a compute carrier ([[pool_worker_run]]), a `std.rt.OffPoolTasks` worker
/// ([[blocking_worker_main_on]], bound to the page tagged in its argument, or the root page for the
/// legacy [[BLOCKING_ENTRY_ARG]]) or the rescue thread ([[pool_rescue_main]]). Each ends with
/// [[pool_thread_exit_hook]], so a budget unit it still owes is released only after it has exited.
pub fn pool_thread_entry(arg: u64) -> u64 {
    let end_96__ = 'defer_96: {
        if arg == BLOCKING_ENTRY_ARG {
            break 'defer_96 blocking_worker_main_on(Page::NONE, true);
        }
        if arg >= POOL_MAX_SLOTS {
            let tag: u64 = arg & 3;
            if tag == POOL_RESCUE_ARG_TAG {
                // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                break 'defer_96 pool_rescue_main(unsafe { Page::at(arg - tag) });
            }
            if tag == POOL_BLOCKING_ARG_TAG {
                // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                break 'defer_96 blocking_worker_main_on(unsafe { Page::at(arg - tag) }, true);
            }
        }
        pool_worker_run(arg, true)
    };
    if os::lockdep_active_tls() {
        os::lockdep_thread_exit();
    }
    end_96__
}

/// A compute carrier body run on the calling thread (tests drive it directly): exactly
/// [[pool_worker_run]] for a thread the pool did not spawn, so a budget unit it retires owing is
/// released at once rather than through a join.
pub fn pool_worker_main(slot: u64) -> u64 {
    if slot == BLOCKING_ENTRY_ARG {
        return blocking_worker_main();
    }
    pool_worker_run(slot, false)
}

/// Entry point for a detached pool carrier thread: wraps [[pool_worker_init_step]] and
/// [[pool_worker_loop_body]] in `rt_try_run` trap firewalls backed by a stack-pinned [[WorkerCtx]]
/// so traps never abort a cdylib host, leak pool locks, or strand `POOL_P_MASK_OFF`. `spawned`:
/// the calling thread is a pool-created OS thread ([[pool_worker_ctx_exit]]).
pub(crate) fn pool_worker_run(slot: u64, spawned: bool) -> u64 {
    let ctx = Words::ctx(slot, 0, 0);
    // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
    let ctx_a: Ctx = unsafe { Ctx::of(&ctx) };
    os::tls_set(TLS_WORKER_CTX, ctx_a.addr());
    let init_trap: u8 = rt_try_run(os::parts(&mut || pool_worker_init_step(slot, ctx_a)));
    if init_trap != 0 {
        let _ = rt_try_run(os::parts(&mut || {
            os::not_translated("pool_worker_abort_cleanup")
        }));
        os::tls_set(TLS_WORKER_CTX, 0);
        pool_worker_ctx_exit(ctx_a, spawned);
        let _ = std::hint::black_box::<u64>(ctx_a.addr());
        return 0;
    }
    if ctx_a.w64(WCTX_EXIT).get() != 0 {
        os::tls_set(TLS_WORKER_CTX, 0);
        pool_worker_ctx_exit(ctx_a, spawned);
        let _ = std::hint::black_box::<u64>(ctx_a.addr());
        return 0;
    }
    loop {
        let step_trap: u8 = rt_try_run(os::parts(&mut || pool_worker_loop_body(slot, ctx_a)));
        if step_trap == 0 {
            break;
        }
        if ctx_a.w64(WCTX_EXIT).get() >= 2 {
            let p_done: u64 = ctx_a.w64(WCTX_PAGE).get();
            if p_done != 0 {
                os::not_translated("unwind_recover_self_locks");
            }
            let _ = rt_try_run(os::parts(&mut || worker_teardown(true)));
            if os::rt_state_get(STATE_ARENA_BASE) != 0 {
                let _ = rt_try_run(os::parts(&mut || worker_teardown(false)));
            }
            break;
        }
        let rec_trap: u8 = rt_try_run(os::parts(&mut || os::not_translated("pool_worker_recover")));
        if rec_trap != 0 {
            let _ = rt_try_run(os::parts(&mut || {
                os::not_translated("pool_worker_abort_cleanup")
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

/// Whether live detached carrier `slot` is above the minimum live carrier count
/// (`max(target, 2)` including slot 0, counting only non-dead detached slots below `slot` so dead
/// `POOL_DEAD_OFF` holes never cause the last live detached worker to retire).
pub(crate) fn pool_slot_may_retire_on(page: Page, slot: u64) -> bool {
    if slot < 2 || slot >= POOL_MAX_SLOTS || pool_slot_dead(page, slot) {
        return false;
    }
    let target: u64 = pool_target_on(page);
    let keep: u64 = if target > 2 { target } else { 2 };
    let live_below: u64 = pool_live_detached_count_on(page, slot);
    live_below >= 1 && live_below.wrapping_add(1) >= keep
}

/// Parks idle carrier `slot` until new work and a free token wake it. A carrier eligible to retire
/// parks at most [[CARRIER_IDLE_NS]]; returns `true` only when it actually timed out without an
/// external wake, without its wake sequence advancing, and with no queued work remaining.
pub(crate) fn pool_park_idle_on(page: Page, slot: u64) -> bool {
    if !pool_slot_may_retire_on(page, slot) {
        let _ = pool_park_on(page, slot, 0, 0, 0, WaitHelp::WidenWhenFull);
        return false;
    }
    let ka: u64 = pool_keepalive_ns_on(page);
    let start: u64 = os::monotonic_ns();
    let (woken, parked, seq_changed) =
        pool_park_inner_on(page, slot, 0, 0, 0, ka, WaitHelp::WidenWhenFull);
    if woken || !parked || seq_changed || pool_any_work_on(page) {
        return false;
    }
    sub_sat_u64(os::monotonic_ns(), start) >= ka
}

/// Retires idle carrier `slot` when it is still above the live target (accounting for
/// `POOL_DEAD_OFF` holes), the highest spawned slot, holding no token, and the entire pool has no
/// queued work (so a live carrier never exits and forces an `EAGAIN`-prone respawn). Under the
/// spawn lock so slots stay `0..spawned`. Always re-runs [[pool_p_handoff]] after unlock when it
/// retired or when a contending `try_spawn` set `POOL_SPAWN_DIRTY_OFF`. Whether it retired.
pub(crate) fn pool_carrier_retire_with(page: Page, slot: u64, me: u64, ctx_a: Ctx) -> bool {
    let lock_a = page.word(POOL_SPAWN_LOCK_OFF);
    let owner_a = page.word(POOL_SPAWN_OWNER_OFF);
    if !mutex_try_lock_at(lock_a.r32(), owner_a.r64()) {
        return false;
    }
    os::fence(rt::sync::Ordering::SeqCst);
    let d = page_deque_at(page, slot);
    let spawned = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::SeqCst);
    let mut retire = pool_slot_may_retire_on(page, slot)
        && slot + 1 == spawned
        && !pool_slot_holds_p(page, slot)
        && !pool_own_work(d)
        && !pool_any_work_on(page);
    if retire {
        page.w64(POOL_SPAWNED_OFF)
            .store(slot, rt::sync::Ordering::SeqCst);
        os::fence(rt::sync::Ordering::SeqCst);
        if pool_any_work_on(page) || !pool_slot_may_retire_on(page, slot) {
            page.w64(POOL_SPAWNED_OFF)
                .store(spawned, rt::sync::Ordering::SeqCst);
            retire = false;
        } else {
            let _ = pool_slot_mark_bit(page, POOL_BOOTING_OFF, CH_BOOTING_OFF, slot, false);
            // The budget unit moves onto this retiring thread: released only after it exits
            // ([[pool_thread_exit_hook]]), never while it and its replacement could both run.
            if pool_budget_transfer_slot(page, slot) {
                if !ctx_a.is_none() {
                    ctx_a.w64(WCTX_OWES).set(1);
                } else {
                    pool_budget_release(page, 1);
                }
            }
            // Mark retired/unregistered *before* releasing `slot` and unlocking so no trap in
            // post-retire handoff or teardown can resurrect this worker onto a reused slot.
            if !ctx_a.is_none() {
                ctx_a.w64(WCTX_EXIT).set(2);
            }
            pool_worker_unregister(page, slot, me);
        }
    }
    mutex_unlock_at(lock_a.r32(), owner_a.r64());
    os::fence(rt::sync::Ordering::SeqCst);
    let dirty: bool = page
        .w32(POOL_SPAWN_DIRTY_OFF)
        .compare_exchange(
            1,
            0,
            rt::sync::Ordering::SeqCst,
            rt::sync::Ordering::Relaxed,
        )
        .1;
    if retire {
        if rt_try_run(os::parts(&mut || pool_p_handoff(page))) != 0 {
            os::not_translated("unwind_recover_self_locks");
            pool_notify_budget_freed_wake_only(page);
            pool_rescue_wake(page);
        }
    } else if dirty {
        pool_p_handoff(page);
    }
    retire
}

pub(crate) fn pool_carrier_retire_on(page: Page, slot: u64, me: u64) -> bool {
    pool_carrier_retire_with(page, slot, me, Ctx::NONE)
}

/// This thread's slot on running pool page `page`, or `POOL_SLOTS` when it has none.
#[inline]
pub(crate) fn pool_slot_on(page: Page) -> u64 {
    if (os::tls_get(TLS_FLAGS) & BLK_WORKER_BIT) != 0 {
        return POOL_MAX_SLOTS;
    }
    let me: u64 = os::pool_tid();
    let active: u64 = pool_active_slots(page);
    let hint: u64 = os::tls_get(TLS_POOL_SLOT_HINT);
    if hint != 0 && os::tls_get(TLS_POOL_SLOT_PAGE) == page.addr() {
        let cached: u64 = hint - 1;
        if cached < active && pool_ld(page_tid_at(page, cached)) == me {
            return cached;
        }
    }
    let found: u64 = 'find_98: {
        for slot in 0u64..active {
            if pool_ld(page_tid_at(page, slot)) == me {
                break 'find_98 slot;
            }
        }
        POOL_MAX_SLOTS
    };
    if found < POOL_MAX_SLOTS {
        return pool_slot_remember(page, found);
    }
    if pool_ld(page.word(POOL_TIDS_OFF)) == 0 && (os::tls_get(TLS_FLAGS) & POOL_WORKER_BIT) == 0 {
        let (_, won): (u64, bool) = page.w64(POOL_TIDS_OFF).compare_exchange(
            0,
            me,
            rt::sync::Ordering::AcqRel,
            rt::sync::Ordering::Acquire,
        );
        if won {
            // A new slot-0 owner never inherits the previous owner's `IoSlot` bits.
            pool_ioslot_reset_on(page, 0);
            return pool_slot_remember(page, 0);
        }
    }
    POOL_MAX_SLOTS
}

/// This thread's slot in the running pool, or `POOL_SLOTS` when it has none (`std.rt.OffPoolTasks`
/// workers always answer `POOL_SLOTS`). Every fork and wait
/// asks, so the slot found last time ([[TLS_POOL_SLOT_HINT]]) is tried first: it stands only while
/// the root still names the page it was found on, the slot is still active, and the slot still
/// names this thread. [[pool_worker_register]] clears any recycled-tid duplicate before publishing
/// a worker's tid and [[pool_worker_unregister]] clears a shrinking worker's tid on exit, so each
/// live tid occupies at most one `POOL_TIDS_OFF` slot and the hint always agrees with
/// [[scope_unwind_wait]]'s `0..width` scan. A reset zeroes the slot's tid and a page remapped at
/// the same address holds other tids, so neither can answer stale. Otherwise the active slots are
/// scanned and the answer remembered. "No slot" is never remembered: slot 0 may still be claimed
/// below.
pub(crate) fn pool_slot() -> u64 {
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let page: Page =
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) };
    if page.is_none() || page.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire) != POOL_RUNNING
    {
        return POOL_MAX_SLOTS;
    }
    pool_slot_on(page)
}

/// Records `slot` on `page` as this thread's [[pool_slot]] hint (`slot + 1`), with the thread's CPU
/// clock beside it for the rescue thread ([[pool_sample_holders]]), and returns it.
/// Invariant: whenever a thread owns slot 0 (`POOL_TIDS_OFF[0] == me`), its `TLS_POOL_SLOT_HINT`
/// is `1` ([[pool_slot0_release]] bails out early on `hint != 1`).
pub(crate) fn pool_slot_remember(page: Page, slot: u64) -> u64 {
    os::tls_set(TLS_POOL_SLOT_PAGE, page.addr());
    os::tls_set(TLS_POOL_SLOT_HINT, slot + 1);
    pool_preempt_bind(page, slot, false);
    let st: Stats = pool_slot_stats_addr(page, slot);
    if !st.is_none() && pool_page_is_live(page) {
        pool_slot_leave_clock(st, os::thread_cpu_clock());
    }
    slot
}

/// Copies a job's `pay`-byte inline packet (`pay <= JOB_INLINE`) at `env` into the job slot at
/// `s + JOB_ENV` using only 8-byte relaxed atomic stores matching [[pool_read]]'s 8-byte atomic loads:
/// whole words for the aligned prefix, then the remaining `pay & 7` bytes packed into a local `u64`
/// and written in one aligned `atomic_store_at<u64>` (never reading past `env + pay` under
/// `BLOOD_RT_GUARD=1`, staying strictly within the 64-byte job slot since `JOB_ENV == 24` and
/// `head <= 32`, and calling the atomic-store intrinsic directly instead of `pool_st` so no
/// non-intrinsic `i64 noundef` parameter boundary is crossed).
pub(crate) fn pool_copy_inline_env(s: Slot, env: u64, pay: u64) {
    let words: u64 = pay >> 3u64;
    for i in 0u64..words {
        // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
        s.w64(JOB_ENV + (i << 3u64)).store(
            unsafe { os::word_at(env, i << 3u64) },
            rt::sync::Ordering::Relaxed,
        );
    }
    let tail: u64 = pay & 7;
    if tail != 0 {
        let head: u64 = words << 3u64;
        let mut packed: u64 = 0;
        for k in 0u64..tail {
            // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
            packed = packed | ((unsafe { os::byte_at(env, head + k) } as u64) << (k << 3u64));
        }
        s.w64(JOB_ENV + head)
            .store(packed, rt::sync::Ordering::Relaxed);
    }
}

/// Drains slot 0's deque inline while no detached worker capacity remains, stopping before an
/// enclosing export's job when `live` belongs to a recoverable `@export` scope. `inline_first`: the
/// calling fork ([[pool_fork_with]]) just pushed the newest job, so the first pop, which finds that
/// job or its tombstone, is marked [[JOB_INLINE_BIT]]. Earlier queued siblings never are.
pub(crate) fn pool_drain_slot0_on(page: Page, d: Dq, live: u64, inline_first: bool) {
    let rec: bool = pool_recoverable_wait(live);
    let mut first: bool = inline_first;
    loop {
        if !pool_own_work(d) {
            break;
        }
        if rec && !pool_owns_run(d, live, 0) {
            break;
        }
        if pool_ensure_first_worker_on(page) {
            break;
        }
        let is_inline: bool = first;
        first = false;
        if !pool_pop_run_on(page, 0, d, false, is_inline) {
            break;
        }
    }
}

/// Optional pre-split `rt_job_parts_fn` overrides for [[pool_fork_with]] and [[pool_inject_with]];
/// zero `code` words run the real production steps (and a zero `out_a` uses a local [[JobEnv]]).
#[derive(Debug)]
pub(crate) struct ForkHooks {
    pub prepare: (u64, u64, u64),
    pub alloc: (u64, u64, u64),
    pub ring: (u64, u64, u64),
    pub out_a: u64,
}

/// Starts the pool and ensures at least one live detached worker on the cold path of
/// [[pool_fork_with]] under an [[rt_try_run]] firewall. Returns the ready pool page, or `0` when
/// no carrier can start (caller runs inline and keeps `live`). A trap invokes
/// [[pool_fork_abort_trap]] once before re-raising.
#[cold]
pub(crate) fn pool_fork_prepare_with(
    page: Page,
    need_start: bool,
    need_recover: bool,
    live: u64,
    hook: (u64, u64, u64),
) -> Page {
    let rc = Words::new([0, 0, 0, 0, 0]);
    // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
    let rc_a: Env = unsafe { Env::of(&rc) };
    rc_a.w64(0).set(page.addr());
    let trap: u8 = if hook.0 != 0 {
        rt_try_run(hook)
    } else {
        rt_try_run(os::parts(&mut || {
            let mut pg: Page = page;
            let ok: bool = if need_start {
                let _ = pool_start();
                // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                pg =
                    unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) };
                rc_a.w64(0).set(pg.addr());
                !pg.is_none()
                    && pg.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire) == POOL_RUNNING
            } else if need_recover {
                pool_spawn_may_recover(pg)
            } else {
                true
            };
            if ok && pool_ensure_first_worker_on(pg) {
                rc_a.w64(8).set(1);
            }
        }))
    };
    let prepared: u64 = rc_a.w64(0).get();
    let ready: bool = rc_a.w64(8).get() != 0;
    let _ = std::hint::black_box::<u64>(rc_a.addr());
    if trap != 0 {
        os::not_translated("pool_fork_abort_trap");
        return Page::NONE;
    }
    if ready {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        unsafe { Page::at(prepared) }
    } else {
        Page::NONE
    }
}

/// Allocates and copies a spilled `pay`-byte (`pay > JOB_INLINE`) job packet under an
/// [[rt_try_run]] firewall. Returns `0` when allocation is refused (caller runs inline and keeps
/// `live`). On a trap, frees any unpublished buffer via [[rt_try_free]] and invokes
/// [[pool_fork_abort_trap]].
#[cold]
pub(crate) fn pool_alloc_spill_with(
    page: Page,
    live: u64,
    env: u64,
    pay: u64,
    hook: (u64, u64, u64),
    out_a: Env,
) -> u64 {
    let cell = Words::new([0, 0, 0, 0, 0]);
    // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
    let local_a: Env = unsafe { Env::of(&cell) };
    let ca: Env = if !out_a.is_none() { out_a } else { local_a };
    ca.w64(0).set(0);
    let trap: u8 = if hook.0 != 0 {
        rt_try_run(hook)
    } else {
        rt_try_run(os::parts(&mut || {
            let p: u64 = os::rt_alloc(pay);
            ca.w64(0).set(p);
            if p != 0 {
                // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
                unsafe { os::copy(p, 0, env, 0, pay) };
            }
        }))
    };
    let p: u64 = ca.w64(0).get();
    let _ = std::hint::black_box::<u64>(local_a.addr());
    if trap != 0 {
        if p != 0 {
            let _ = os::rt_try_free(p);
        }
        os::not_translated("pool_fork_abort_trap");
        return 0;
    }
    p
}

#[inline]
pub(crate) fn pool_fork_with(live: u64, code: u64, env: u64, pay: u64, hooks: &ForkHooks) -> bool {
    if pay > JOB_PAY_BYTES_MASK {
        return false;
    }
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let mut page: Page =
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) };
    let need_start: bool = page.is_none()
        || page.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire) != POOL_RUNNING;
    let need_recover: bool =
        !need_start && page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire) < 2;
    let need_worker: bool = !need_start && !need_recover && {
        let sp0: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
        !(sp0 >= 2 && pool_has_live_worker_on(page, sp0))
    };
    if need_start || need_recover || need_worker || hooks.prepare.0 != 0 {
        page = pool_fork_prepare_with(page, need_start, need_recover, live, hooks.prepare);
        if page.is_none() {
            return false;
        }
    }
    let me: u64 = pool_slot_on(page);
    let cur_tag: u64 = os::tls_get(TLS_POOL_ROOT_TAG);
    // `pool_slot_on == 0` already confirmed non-blocking slot-0 ownership (`BLK_WORKER_BIT == 0`).
    let tag: u32 = if cur_tag != 0 {
        cur_tag as u32
    } else if me == 0 {
        JOB_ROOT_SLOT0_TAG
    } else {
        current_root_tag(page)
    };
    if me >= POOL_MAX_SLOTS {
        // SAFETY: the caller keeps the record in its frame until this returns, or gives 0.
        return pool_inject_with(
            page,
            live,
            code,
            env,
            pay,
            tag,
            hooks.alloc,
            hooks.ring,
            unsafe { Env::at(hooks.out_a) },
        );
    }
    pool_p_retake(page, me);
    let d: Dq = page_deque_at(page, me);
    let b: u64 = pool_ld(d.word(DQ_BOTTOM));
    let t: u64 = d.w64(DQ_TOP).load(rt::sync::Ordering::Acquire);
    if b - t >= RING_SLOTS {
        if hooks.alloc.0 == 0 && hooks.ring.0 == 0 {
            return pool_spill_and_inject_on(page, d, live, code, env, pay, tag);
        }
        // SAFETY: the caller keeps the record in its frame until this returns, or gives 0.
        return pool_inject_with(
            page,
            live,
            code,
            env,
            pay,
            tag,
            hooks.alloc,
            hooks.ring,
            unsafe { Env::at(hooks.out_a) },
        );
    }
    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped, or 0, and a ring that was published is never given back.
    let s: Slot = Slot::within(
        unsafe { Ring::at(d.w64(DQ_RING).get()) }.part(((b & RING_MASK) << 6u64), Slot::BYTES),
    );
    let spill: u64 = if pay > JOB_INLINE {
        // SAFETY: the caller keeps the record in its frame until this returns, or gives 0.
        let p: u64 = pool_alloc_spill_with(page, live, env, pay, hooks.alloc, unsafe {
            Env::at(hooks.out_a)
        });
        if p == 0 {
            return false;
        }
        p
    } else {
        0
    };
    let env0: u64 = if pay > JOB_INLINE {
        // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
        let f = unsafe { os::word_at(env, 0) };
        f
    } else {
        0
    };
    // Seqlock the slot (`STAMP_WRITING`, release fence, words, then the fresh stamp) only after
    // any spilled payload is allocated and copied, so a stale claimer either sees the new job
    // whole or fails its stamp CAS and a null return or trap never leaves `STAMP_WRITING` dirty
    // or advances `DQ_PUSH_SEQ`.
    let st_a: Word = dq_stamp_addr(d, b);
    let stamp: u64 = if !st_a.is_none() {
        let n: u64 = dq_next_push_seq(d);
        st_a.r64().store(STAMP_WRITING, rt::sync::Ordering::Relaxed);
        os::fence(rt::sync::Ordering::Release);
        n
    } else {
        0
    };
    if pay > JOB_INLINE {
        pool_st(s.word(JOB_ENV), spill);
        // Mirror the first capture word (a boxed fork's outcome cell) in the unused tail of the
        // 64-byte slot so [[job_slot_has_cell]] never dereferences a heap spill a thief may free.
        s.w64(JOB_ENV + 8).store(env0, rt::sync::Ordering::Relaxed);
    } else {
        pool_copy_inline_env(s, env, pay);
    }
    let next_b: u64 = u64_add_wrap(b, 1);
    pool_st(s.word(JOB_CODE), code);
    pool_st(s.word(JOB_LIVE), live);
    pool_st(s.word(JOB_PAY), job_pack_pay(pay, tag));
    if !st_a.is_none() {
        st_a.r64().store(stamp, rt::sync::Ordering::Release);
    }
    d.w64(DQ_BOTTOM).store(next_b, rt::sync::Ordering::Release);
    os::fence(rt::sync::Ordering::SeqCst);
    let cur_t: u64 = d.w64(DQ_TOP).load(rt::sync::Ordering::Acquire);
    if next_b > cur_t {
        if pool_need_wake_after_seqcst(page) {
            pool_wake_or_spawn_on(page, tag, false);
        }
        if me == 0 && next_b > d.w64(DQ_TOP).load(rt::sync::Ordering::Acquire) {
            // Skip the redundant second `SeqCst` fence + `pool_ensure_first_worker_on` when at
            // least one detached worker is alive; the `SeqCst` fence after publishing `DQ_BOTTOM`
            // already pairs with an aborting worker's `POOL_DEAD_OFF` mark.
            let sp0: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
            if sp0 < 2 || pool_any_dead_on(page) {
                os::fence(rt::sync::Ordering::SeqCst);
                if !pool_ensure_first_worker_on(page) {
                    pool_drain_slot0_on(page, d, live, true);
                }
            }
        }
    }
    true
}

/// Pushes the job `code(env)`, its packet `pay` bytes at `env`, onto the calling thread's deque,
/// counted in the live word at `live` (already raised for it). A full deque or a thread with no slot
/// spills to the FIFO injector ([[pool_inject_on]]), so a fork never runs on its producer while a
/// carrier can exist, even with one runnable token. False when no carrier can ever start (no
/// threads on this host, or the first one refused), when memory runs out, or when the deque and
/// the injector are both full: `live` is left untouched and the caller runs the job itself. Cold
/// pool start / first-worker setup and spilled-payload allocation run under [[rt_try_run]]
/// firewalls (matching [[blocking_fork]]): a trap before publication frees any unpublished spill,
/// releases self-held pool locks, takes the job off `live` once, and re-raises without leaving
/// `STAMP_WRITING` dirty. Once published, the job belongs to a worker or unwind drain. A full spill
/// queue is bounded by [[QUEUE_SOFT_CAP]] and never parks its producer: a root supervisor and a
/// nested job at any exec depth both run the fork inline instead, so neither can deadlock behind
/// its own queue. A pool thread takes a runnable token here if it holds none (slot 0 between joins,
/// a thread back from a raw [[pool_block_hint]] park: [[pool_p_retake]]).
/// Always fences `SeqCst` and wakes a parked worker (or spawns one on demand), so even a 1-child
/// fork whose parent blocks on a channel or mutex before joining cannot deadlock.
pub fn pool_fork(live: u64, code: u64, env: u64, pay: u64) -> bool {
    let none: (u64, u64, u64) = (0, 0, 0);
    pool_fork_with(
        live,
        code,
        env,
        pay,
        &ForkHooks {
            prepare: none,
            alloc: none,
            ring: none,
            out_a: 0,
        },
    )
}

/// Bumps and wakes only `slot`'s `DQ_WAKE` futex word without checking `INJ_EXT_WAITERS_OFF`.
/// Multi-slot wake loops call this per slot and finish with a single [[pool_wake_ext_if_waiting]].
pub(crate) fn pool_wake_slot_only(page: Page, slot: u64) {
    let w: Word = page_deque_at(page, slot).word(DQ_WAKE);
    let _ = w.r32().fetch_add(1, rt::sync::Ordering::SeqCst);
    pool_unwind_note_wake(page);
    os::wake_one(w.r32());
}

/// Broadcasts once on `INJ_WAIT_WAKE_OFF` while `INJ_EXT_WAITERS_OFF` (`SeqCst`) is non-zero.
pub(crate) fn pool_wake_ext_if_waiting(page: Page) {
    if page
        .w32(INJ_EXT_WAITERS_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0
    {
        let _ = page
            .w32(INJ_WAIT_WAKE_OFF)
            .fetch_add(1, rt::sync::Ordering::SeqCst);
        pool_unwind_note_wake(page);
        os::wake_all(page.w32(INJ_WAIT_WAKE_OFF));
    }
}

/// Wakes `slot` and broadcasts once on `INJ_WAIT_WAKE_OFF` while external waiters are parked.
pub(crate) fn pool_wake_at(page: Page, slot: u64) {
    pool_wake_slot_only(page, slot);
    pool_wake_ext_if_waiting(page);
}

/// Reads and clears the 1-based trap kind recorded by `@blood_rt_run_job` for the job that just
/// returned on this thread (`0` when it returned normally or outside native `RtMode.Library`).
#[inline]
pub(crate) fn tls_take_job_trap() -> u8 {
    let raw: u64 = os::tls_get(TLS_JOB_TRAP_CODE);
    if raw == 0 {
        return 0;
    }
    os::tls_set(TLS_JOB_TRAP_CODE, 0);
    (raw & 0x7F) as u8
}

/// First captured child trap kind stored in `live` (`1..=127`), or `0` when no child has trapped.
#[inline]
pub(crate) fn live_trap_code(live: u64) -> u8 {
    // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
    (unsafe { Word::at(live) }
        .r64()
        .load(rt::sync::Ordering::Acquire)
        & LIVE_TRAP_MASK)
        .wrapping_shr(LIVE_TRAP_SHIFT as u32) as u8
}

/// Takes one child off `live`, wakes an owner parked for a place, and returns the previous word.
#[inline]
pub(crate) fn live_done(live: u64) -> u64 {
    // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
    let prev: u64 = unsafe { Word::at(live) }
        .r64()
        .fetch_add(LIVE_DONE, rt::sync::Ordering::SeqCst);
    live_wake_place(live, prev);
    prev
}

/// Wakes the owner of `live` when `prev`, the word before a child left it, shows it parked for a
/// place. Uses the address alone: by now the owner may have ended the scope and popped its frame.
#[inline]
pub(crate) fn live_wake_place(live: u64, prev: u64) {
    if (prev & LIVE_PLACE_BIT) != 0 {
        // The owner may be gone by now: the address alone is used.
        os::wake_all_at(live);
    }
}

/// Publishes `(live, cell, cap)` into slot deque `d` under the monotonic `DQ_WAIT_SEQ` seqlock
/// (ending with a `SeqCst` store to the even epoch, paired with `live`'s `SeqCst` `fetch_add`).
#[inline]
pub(crate) fn pool_wait_meta_set(d: Dq, live: u64, cell: u64, cap: u64) {
    let wsq: u64 = pool_ld(d.word(DQ_WAIT_SEQ));
    let odd: u64 = u64_add_wrap(wsq, if (wsq & 1) != 0 { 2 } else { 1 });
    d.w64(DQ_WAIT_SEQ).store(odd, rt::sync::Ordering::Release);
    d.w64(DQ_WAIT_CELL).store(cell, rt::sync::Ordering::Release);
    d.w64(DQ_WAIT_CAP).store(cap, rt::sync::Ordering::Release);
    d.w64(DQ_WAIT_LIVE).store(live, rt::sync::Ordering::Release);
    d.w64(DQ_WAIT_SEQ)
        .store(u64_add_wrap(odd, 1), rt::sync::Ordering::SeqCst);
}

/// Clears `(DQ_WAIT_LIVE, DQ_WAIT_CELL, DQ_WAIT_CAP)` while advancing `DQ_WAIT_SEQ` monotonically.
#[inline]
pub(crate) fn pool_wait_meta_clear(d: Dq) {
    let wsq: u64 = pool_ld(d.word(DQ_WAIT_SEQ));
    let odd: u64 = u64_add_wrap(wsq, if (wsq & 1) != 0 { 2 } else { 1 });
    d.w64(DQ_WAIT_SEQ).store(odd, rt::sync::Ordering::SeqCst);
    d.w64(DQ_WAIT_LIVE).store(0, rt::sync::Ordering::Release);
    d.w64(DQ_WAIT_CELL).store(0, rt::sync::Ordering::Release);
    d.w64(DQ_WAIT_CAP).store(0, rt::sync::Ordering::Release);
    d.w64(DQ_WAIT_SEQ)
        .store(u64_add_wrap(odd, 1), rt::sync::Ordering::Release);
}

/// Returns `true` only when a consistent `DQ_WAIT_SEQ` snapshot proves `slot` is parked on `live`
/// and this normal, non-final completion (`job_cell`, remaining count `rem > 0`) cannot satisfy it.
/// Any trap, `rem == 0`, `live == 0`, torn/zero/odd epoch, or unknown `job_cell == 0` returns `false`.
#[inline]
pub(crate) fn pool_done_may_skip_wake(
    page: Page,
    slot: u64,
    prev: u64,
    live: u64,
    job_cell: u64,
) -> bool {
    let cnt: u64 = prev & LIVE_COUNT;
    let rem: u64 = if cnt > 0 { cnt.wrapping_sub(1) } else { 0 };
    if rem == 0 || live == 0 || (prev & LIVE_TRAP_MASK) != 0 {
        return false;
    }
    let ds: Dq = page_deque_at(page, slot);
    let s1: u64 = ds.w64(DQ_WAIT_SEQ).load(rt::sync::Ordering::Acquire);
    if s1 == 0 || (s1 & 1) != 0 {
        return false;
    }
    let wl: u64 = ds.w64(DQ_WAIT_LIVE).load(rt::sync::Ordering::Acquire);
    let wc: u64 = ds.w64(DQ_WAIT_CELL).load(rt::sync::Ordering::Acquire);
    let wcap: u64 = ds.w64(DQ_WAIT_CAP).load(rt::sync::Ordering::Acquire);
    let s2: u64 = ds.w64(DQ_WAIT_SEQ).load(rt::sync::Ordering::Acquire);
    if s1 != s2 || wl != live {
        return false;
    }
    if wc != 0 {
        job_cell != 0 && wc != job_cell
    } else {
        wcap > 0 && rem >= wcap
    }
}

pub(crate) fn pool_done_wake_filtered(page: Page, prev: u64, live: u64, job_cell: u64) {
    let mut woke_slot: bool = false;
    let tag: u64 = (prev & LIVE_TAG_MASK).wrapping_shr(LIVE_TAG_SHIFT as u32);
    if tag != 0 {
        let slot: u64 = tag.wrapping_sub(1);
        if slot < POOL_MAX_SLOTS
            && pool_slot_chunk_ready(page, slot)
            && !pool_done_may_skip_wake(page, slot, prev, live, job_cell)
        {
            let _ = pool_slot_mark_bit(page, POOL_PARKED_OFF, CH_PARKED_OFF, slot, false);
            let _ = pool_slot_mark_bit(page, POOL_DEEP_PARKED_OFF, CH_DEEP_PARKED_OFF, slot, false);
            pool_wake_at(page, slot);
            woke_slot = true;
        }
    }
    // `pool_wake_at` already checks `INJ_EXT_WAITERS_OFF` (`SeqCst`) and broadcasts on
    // `INJ_WAIT_WAKE_OFF`, matching `pool_wake_migrated_on`; skip the duplicate load/broadcast here.
    if !woke_slot {
        pool_wake_ext_if_waiting(page);
    }
}

pub(crate) fn pool_done_wake(page: Page, prev: u64) {
    pool_done_wake_filtered(page, prev, 0, 0);
}

pub(crate) fn pool_done_at_cell(page: Page, live: u64, job_cell: u64) {
    let prev: u64 = live_done(live);
    if !page.is_none() {
        pool_done_wake_filtered(page, prev, live, job_cell);
    }
}

pub(crate) fn pool_done_at(page: Page, live: u64) {
    let prev: u64 = live_done(live);
    if !page.is_none() {
        pool_done_wake_filtered(page, prev, 0, 0);
    }
}

#[inline]
pub(crate) fn scope_meta_bucket(page: Page, live: u64) -> u64 {
    let h: u64 = (live ^ (live >> 12u64)) >> 3u64;
    page.word(SCOPE_META_BUCKETS_OFF.wrapping_add(((h & SCOPE_META_MASK) << 3u64)))
        .addr()
}

pub(crate) fn scope_meta_find_locked(page: Page, live: u64) -> u64 {
    {
        // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
        let mut cur: u64 = pool_ld(unsafe { Word::at(scope_meta_bucket(page, live)) });
        loop {
            if cur == 0
                // SAFETY: the record is on a list of the table of scopes, whose lock this thread holds, or it is the word of a task that the caller joins.
                || unsafe { Word::at(cur.wrapping_add(SMETA_LIVE)) }
                    .r64()
                    .get()
                    == live
            {
                break cur;
            }
            {
                // SAFETY: the record is on a list of the table of scopes, whose lock this thread holds, or it is the word of a task that the caller joins.
                cur = unsafe { Word::at(cur.wrapping_add(SMETA_NEXT)) }
                    .r64()
                    .get();
                continue;
            };
        }
    }
}

/// Consumes `(TLS_PENDING_BOX, TLS_PENDING_DROP)` only when `TLS_EXPORT_DEPTH != 0` and the
/// stashed cell matches this exact `conc_fork` job (`env[0] == cell`, guaranteed by
/// `OpenBody.first_capture` even when the body invokes outer callables or fills outer locals, and
/// `*(cell + 16) == cancel_addr`). Leaves the TLS-owned tracking node attached to `cell + 8` until
/// [[scope_box_register]] moves it to `ScopeMeta` (or [[scope_discard_pending_box]] frees it).
#[inline]
pub fn scope_take_pending_box_for(cancel_addr: u64, env: u64, pay: u64) -> (u64, u64) {
    if os::tls_get(TLS_EXPORT_DEPTH) == 0 {
        return (0, 0);
    }
    let cell: u64 = os::tls_get(TLS_PENDING_BOX);
    if cell == 0 || env == 0 || pay < 8 {
        return (0, 0);
    }
    // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
    let env0_f = unsafe { os::word_at(env, 0) };
    if env0_f != cell {
        return (0, 0);
    }
    // SAFETY: the record is on a list of the table of scopes, whose lock this thread holds, or it is the word of a task that the caller joins.
    if cancel_addr == 0 || unsafe { Word::at(cell.wrapping_add(16)) }.r64().get() != cancel_addr {
        return (0, 0);
    }
    let drop_code: u64 = os::tls_get(TLS_PENDING_DROP);
    os::tls_set(TLS_PENDING_BOX, 0);
    os::tls_set(TLS_PENDING_DROP, 0);
    (cell, drop_code)
}

/// Unlinks `node` from `TLS_UNWIND_BOX_HEAD` without touching `cell` or freeing `node`.
/// Pure (atomic ops + `task_tls_write` only, no `pool_page()`).
pub(crate) fn task_box_unlink_node_tls(node: BlkNode) {
    let prev: u64 = node.w64(BNODE_PREV).load(rt::sync::Ordering::Relaxed);
    let next: u64 = node.w64(BNODE_NEXT).load(rt::sync::Ordering::Relaxed);
    if prev == 0 {
        os::task_tls_write(TLS_UNWIND_BOX_HEAD, next);
    } else {
        // SAFETY: the record is on a list of the table of scopes, whose lock this thread holds, or it is the word of a task that the caller joins.
        unsafe { Word::at(prev.wrapping_add(BNODE_NEXT)) }
            .r64()
            .store(next, rt::sync::Ordering::Relaxed);
    }
    if next != 0 {
        // SAFETY: the record is on a list of the table of scopes, whose lock this thread holds, or it is the word of a task that the caller joins.
        unsafe { Word::at(next.wrapping_add(BNODE_PREV)) }
            .r64()
            .store(prev, rt::sync::Ordering::Relaxed);
    }
    node.w64(BNODE_PREV).store(0, rt::sync::Ordering::Relaxed);
    node.w64(BNODE_NEXT).store(0, rt::sync::Ordering::Relaxed);
}

/// Reaps all TLS-owned tracking nodes whose `BNODE_CELL` was already cleared to `0`
/// (e.g. cancelled unfinished VM fibers or wrapped tasks). Pure (`TestPurity.Pure`).
pub fn task_box_reap_tls() {
    let mut cur: u64 = os::task_tls_read(TLS_UNWIND_BOX_HEAD);
    while cur != 0 {
        // SAFETY: the record is on a list of the table of scopes, whose lock this thread holds, or it is the word of a task that the caller joins.
        let nxt: u64 = unsafe { Word::at(cur.wrapping_add(BNODE_NEXT)) }
            .r64()
            .load(rt::sync::Ordering::Relaxed);
        // SAFETY: the record is on a list of the table of scopes, whose lock this thread holds, or it is the word of a task that the caller joins.
        if unsafe { Word::at(cur.wrapping_add(BNODE_CELL)) }
            .r64()
            .load(rt::sync::Ordering::Acquire)
            == 0
        {
            // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
            task_box_unlink_node_tls(unsafe { BlkNode::at(cur) });
            os::rt_free_host(cur);
        }
        cur = nxt;
    }
}

pub(crate) fn scope_box_unlink_node_locked(meta: u64, node: BlkNode) {
    let prev: u64 = node.w64(BNODE_PREV).get();
    let next: u64 = node.w64(BNODE_NEXT).get();
    if prev == 0 {
        // SAFETY: the record is on a list of the table of scopes, whose lock this thread holds, or it is the word of a task that the caller joins.
        unsafe { Word::at(meta.wrapping_add(SMETA_BOXES)) }
            .r64()
            .set(next);
    } else {
        // SAFETY: the record is on a list of the table of scopes, whose lock this thread holds, or it is the word of a task that the caller joins.
        unsafe { Word::at(prev.wrapping_add(BNODE_NEXT)) }
            .r64()
            .set(next);
    }
    if next != 0 {
        // SAFETY: the record is on a list of the table of scopes, whose lock this thread holds, or it is the word of a task that the caller joins.
        unsafe { Word::at(next.wrapping_add(BNODE_PREV)) }
            .r64()
            .set(prev);
    }
    node.w64(BNODE_PREV).set(0);
    node.w64(BNODE_NEXT).set(0);
}

pub(crate) fn scope_box_mark_cancelled_at(page: Page, live: u64, cell: u64) {
    mutex_lock_no_hint_at(
        page.w32(SCOPE_META_LOCK_OFF),
        page.w64(SCOPE_META_OWNER_OFF),
    );
    let meta: u64 = scope_meta_find_locked(page, live);
    if meta != 0
        // SAFETY: the record is on a list of the table of scopes, whose lock this thread holds, or it is the word of a task that the caller joins.
        && unsafe { Word::at(meta.wrapping_add(SMETA_BOXES)) }
            .r64()
            .get()
            != 0
    {
        // SAFETY: the record is on a list of the table of scopes, whose lock this thread holds, or it is the word of a task that the caller joins.
        let raw: u64 = unsafe { Word::at(cell.wrapping_add(8)) }
            .r64()
            .load(rt::sync::Ordering::Acquire);
        if raw != 0 && (raw & 1) == 0 {
            // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
            unsafe { Word::at(raw.wrapping_add(BNODE_FLAGS)) }
                .r64()
                .store(BNODE_FLAG_CANCELLED, rt::sync::Ordering::Release);
        }
    }
    mutex_unlock_at(
        page.w32(SCOPE_META_LOCK_OFF),
        page.w64(SCOPE_META_OWNER_OFF),
    );
}

/// Unlinks and frees `cell`'s tracking node just before `Task.join` or `Task.cancel` frees `cell`.
/// Looks up `live` by integer equality without dereferencing it (safe for VM fiber IDs).
pub fn scope_box_unlink(live: u64, cell: u64) {
    if live == 0 || cell == 0 {
        return;
    }
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let page: Page =
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) };
    if page.is_none() {
        return;
    }
    scope_box_unlink_at(page, live, cell);
}

pub(crate) fn scope_box_unlink_at(page: Page, live: u64, cell: u64) {
    mutex_lock_no_hint_at(
        page.w32(SCOPE_META_LOCK_OFF),
        page.w64(SCOPE_META_OWNER_OFF),
    );
    let meta: u64 = scope_meta_find_locked(page, live);
    let mut node: BlkNode = BlkNode::NONE;
    if meta != 0
        // SAFETY: the record is on a list of the table of scopes, whose lock this thread holds, or it is the word of a task that the caller joins.
        && unsafe { Word::at(meta.wrapping_add(SMETA_BOXES)) }
            .r64()
            .get()
            != 0
    {
        // SAFETY: the record is on a list of the table of scopes, whose lock this thread holds, or it is the word of a task that the caller joins.
        let raw: u64 = unsafe { Word::at(cell.wrapping_add(8)) }
            .r64()
            .load(rt::sync::Ordering::Acquire);
        if raw != 0 && (raw & 1) == 0 {
            // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
            node = unsafe { BlkNode::at(raw) };
            // SAFETY: the record is on a list of the table of scopes, whose lock this thread holds, or it is the word of a task that the caller joins.
            unsafe { Word::at(cell.wrapping_add(8)) }
                .r64()
                .store(0, rt::sync::Ordering::Release);
            scope_box_unlink_node_locked(meta, node);
        }
    }
    mutex_unlock_at(
        page.w32(SCOPE_META_LOCK_OFF),
        page.w64(SCOPE_META_OWNER_OFF),
    );
    if !node.is_none() {
        os::rt_free_host(node.addr());
    }
}

/// Takes one child off the live word at `live`, wakes the slot tagged on it, and wakes every
/// off-pool waiter while any is parked ([[pool_park_ext_on]]). The word is never touched again: once
/// its count is 0 the scope's owner may pop the frame it lives in. The `SeqCst` take runs before
/// reading `ROOT_POOL_PAGE` (`SeqCst`, never mapping a page) and the waiter count (`SeqCst`),
/// pairing with [[pool_page]]'s publish and the waiter's register-then-check so no wake is lost
/// and inline fallbacks on Wasm or after pool-page allocation failure never trap.
pub fn pool_done(live: u64) {
    let prev: u64 = live_done(live);
    let page: Page = {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::SeqCst)) }
    };
    if !page.is_none() {
        pool_done_wake(page, prev);
    }
}

/// Picks the parked slot to wake from non-zero `cand`, preferring a genuinely idle detached worker
/// ([[pool_worker_available]]: `DQ_IDLE`, not deep-parked, not `IoSlot`-ready, `DQ_WAIT_LIVE == 0`) over a slot parked
/// inside [[pool_wait]] on a scope (or caller slot 0), so a new-work wake is not consumed by a
/// waiter whose own scope may already be finishing.
pub(crate) fn pool_pick_parked_in_chunk(page: Page, ci: u64, cand: u64) -> u64 {
    let base: u64 = ci << 6u64;
    let init: u64 = if ci == 0 {
        cand & 0xFFFF_FFFF_FFFF_FFFE
    } else {
        cand
    };
    {
        let mut rem: u64 = init;
        loop {
            if rem == 0 {
                break cand.trailing_zeros() as u64;
            }
            let bit_i: u64 = rem.trailing_zeros() as u64;
            if pool_worker_available(page, base + bit_i) {
                break bit_i;
            }
            {
                rem = rem & (rem - 1);
                continue;
            };
        }
    }
}

/// Claims one parked slot's bit in `mask` inside chunk `ci` on `page` and wakes it (preferring
/// idle detached workers over scope waiters), returning `true` when a parked slot was woken.
pub(crate) fn pool_wake_parked_word_on(page: Page, ci: u64, mask: u64) -> bool {
    if mask == 0 {
        return false;
    }
    let pk_ptr: Word = page_mask_word_at(page, POOL_PARKED_OFF, CH_PARKED_OFF, ci);
    if pk_ptr.is_none() {
        return false;
    }
    let base: u64 = ci << 6u64;
    loop {
        let m: u64 = pk_ptr.r64().load(rt::sync::Ordering::SeqCst);
        let cand: u64 = m & mask;
        if cand == 0 {
            break false;
        }
        let bit_i: u64 = pool_pick_parked_in_chunk(page, ci, cand);
        let bit: u64 = 1u64 << bit_i;
        let (_, won): (u64, bool) = pk_ptr.r64().compare_exchange(
            m,
            m ^ bit,
            rt::sync::Ordering::SeqCst,
            rt::sync::Ordering::Relaxed,
        );
        if won {
            pool_wake_at(page, base + bit_i);
            break true;
        }
    }
}

/// Claims and wakes one parked live detached carrier (excluding `skip_slot`) across all chunks,
/// preferring lower chunks first so overflow carriers stay idle and can retire.
pub(crate) fn pool_wake_parked_worker_on(page: Page, skip_slot: u64) -> bool {
    let nchunks: u64 = pool_chunk_count(page);
    for ci in 0u64..nchunks {
        let pk_ptr: Word = page_mask_word_at(page, POOL_PARKED_OFF, CH_PARKED_OFF, ci);
        if pk_ptr.is_none() {
            continue;
        }
        let pk: u64 = pk_ptr.r64().load(rt::sync::Ordering::SeqCst);
        let det: u64 = if ci == 0 {
            0xFFFF_FFFF_FFFF_FFFE
        } else {
            0xFFFF_FFFF_FFFF_FFFF
        };
        let base_mask: u64 = pool_chunk_skip_mask(ci, det, skip_slot);
        if (pk & base_mask) == 0 {
            continue;
        }
        let dead: u64 = page_mask_word_at(page, POOL_DEAD_OFF, CH_DEAD_OFF, ci)
            .r64()
            .load(rt::sync::Ordering::Acquire);
        let worker_mask: u64 = base_mask & (dead ^ 0xFFFF_FFFF_FFFF_FFFF);
        if (pk & worker_mask) != 0 && pool_wake_parked_word_on(page, ci, worker_mask) {
            return true;
        }
    }
    false
}

/// Forwards a wake to another parked slot when slot `me` exits [[pool_wait]] after its own
/// parked bit was cleared externally (so a new-work wake may have landed on this waiter
/// right as its scope finished, or right before it stole a job whose own wake was suppressed).
/// Caller slot 0 is woken only when no detached worker is parked and slot-0-tagged work exists.
pub(crate) fn pool_forward_wake_on(page: Page, me: u64) {
    let nchunks: u64 = pool_chunk_count(page);
    let any_other: bool = 'find_108: {
        for ci in 0u64..nchunks {
            let pk_ptr: Word = page_mask_word_at(page, POOL_PARKED_OFF, CH_PARKED_OFF, ci);
            if pk_ptr.is_none() {
                continue;
            }
            let pk: u64 = pk_ptr.r64().load(rt::sync::Ordering::SeqCst);
            if pool_chunk_skip_mask(ci, pk, me) != 0 {
                break 'find_108 true;
            }
        }
        false
    };
    if !any_other || !pool_any_work_on(page) {
        return;
    }
    if pool_wake_parked_worker_on(page, me) {
        return;
    }
    if me != 0
        && (page.w64(POOL_PARKED_OFF).load(rt::sync::Ordering::SeqCst) & 1) != 0
        && pool_slot0_any_work_on(page, JOB_ROOT_SLOT0_TAG)
    {
        let _ = pool_wake_parked_word_on(page, 0, 1);
    }
}

/// Sets (`on`) or clears `slot`'s bit in the parked bitmask at `addr`, returning `true` when this
/// call flipped the bit (`false` when another thread had already set or cleared it).
pub(crate) fn pool_mark_bit(addr: Word, slot: u64, on: bool) -> bool {
    let bit: u64 = 1u64.wrapping_shl(slot as u32);
    loop {
        let m: u64 = addr.r64().load(rt::sync::Ordering::SeqCst);
        if ((m & bit) != 0) == on {
            break false;
        }
        let (_, won): (u64, bool) = addr.r64().compare_exchange(
            m,
            m ^ bit,
            rt::sync::Ordering::SeqCst,
            rt::sync::Ordering::Relaxed,
        );
        if won {
            break true;
        }
    }
}

/// Whether `slot`'s bit is set in the `IoSlot` bitmask at `page + off` (`SeqCst`, paired with
/// [[pool_mark_bit]] on the set/clear side so bind/ready races resolve in one total order).
#[inline]
pub(crate) fn pool_ioslot_bit_on(page: Page, off0: u64, ch_off: u64, slot: u64) -> bool {
    let a: u64 = page_mask_word_at(page, off0, ch_off, slot >> 6u64).addr();
    // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
    a != 0
        && (unsafe { Word::at(a) }
            .r64()
            .load(rt::sync::Ordering::SeqCst)
            & (1u64 << (slot & 63)))
            != 0
}

/// Clears all three of `slot`'s `IoSlot` bits on `page` (a fresh or exiting slot), so a recycled
/// slot never inherits a stale `ready` bit that would keep it from stealing.
pub(crate) fn pool_ioslot_reset_on(page: Page, slot: u64) {
    if page.is_none() || slot >= POOL_MAX_SLOTS {
        return;
    }
    let _ = pool_slot_mark_bit(page, POOL_IOSLOT_BIND_OFF, CH_IOSLOT_BIND_OFF, slot, false);
    let _ = pool_slot_mark_bit(
        page,
        POOL_IOSLOT_READY_OFF,
        CH_IOSLOT_READY_OFF,
        slot,
        false,
    );
    let _ = pool_slot_mark_bit(
        page,
        POOL_IOSLOT_PARKED_OFF,
        CH_IOSLOT_PARKED_OFF,
        slot,
        false,
    );
}

/// Sets (`on`) or clears `slot`'s `bind` bit on `page`; clearing it clears `ready` and
/// `parked` too. `true` when this call flipped `bind`; `false` for `page == 0`,
/// `slot >= POOL_MAX_SLOTS`, or an unallocated overflow chunk.
pub fn pool_ioslot_set_bind_on(page: Page, slot: u64, on: bool) -> bool {
    if page.is_none() || slot >= POOL_MAX_SLOTS {
        return false;
    }
    let flipped: bool =
        pool_slot_mark_bit(page, POOL_IOSLOT_BIND_OFF, CH_IOSLOT_BIND_OFF, slot, on);
    if !on {
        let _ = pool_slot_mark_bit(
            page,
            POOL_IOSLOT_READY_OFF,
            CH_IOSLOT_READY_OFF,
            slot,
            false,
        );
        let _ = pool_slot_mark_bit(
            page,
            POOL_IOSLOT_PARKED_OFF,
            CH_IOSLOT_PARKED_OFF,
            slot,
            false,
        );
    }
    flipped
}

/// Sets `ready` (or `parked`) for a bound `slot`, or clears it. A set refuses an unbound slot and
/// rechecks `bind` after it lands: an unbind racing in between (which clears `bind` before `ready`,
/// all `SeqCst`) either clears this bit itself or is seen here. An unbind followed by a rebind
/// inside that window is not detectable here; the binding `IoSlot` serializes its setters with its
/// own unbind ([[POOL_IOSLOT_READY_OFF]]).
pub(crate) fn pool_ioslot_mark_bound_on(
    page: Page,
    off0: u64,
    ch_off: u64,
    slot: u64,
    on: bool,
) -> bool {
    if page.is_none() || slot >= POOL_MAX_SLOTS {
        return false;
    }
    if !on {
        return pool_slot_mark_bit(page, off0, ch_off, slot, false);
    }
    if !pool_ioslot_bit_on(page, POOL_IOSLOT_BIND_OFF, CH_IOSLOT_BIND_OFF, slot) {
        return false;
    }
    let flipped: bool = pool_slot_mark_bit(page, off0, ch_off, slot, true);
    if pool_ioslot_bit_on(page, POOL_IOSLOT_BIND_OFF, CH_IOSLOT_BIND_OFF, slot) {
        return flipped;
    }
    let _ = pool_slot_mark_bit(page, off0, ch_off, slot, false);
    false
}

/// Marks bound `slot`'s `IoSlot` as having due I/O or timers (`on`) or not. A set on an
/// unbound slot is refused (`false`). `true` when this call flipped the bit.
pub fn pool_ioslot_set_ready_on(page: Page, slot: u64, on: bool) -> bool {
    pool_ioslot_mark_bound_on(page, POOL_IOSLOT_READY_OFF, CH_IOSLOT_READY_OFF, slot, on)
}

/// Marks bound `slot` as parked inside its `IoSlot` (`on`) or not. A set on an unbound slot is
/// refused (`false`). `true` when this call flipped the bit.
pub fn pool_ioslot_set_parked_on(page: Page, slot: u64, on: bool) -> bool {
    pool_ioslot_mark_bound_on(page, POOL_IOSLOT_PARKED_OFF, CH_IOSLOT_PARKED_OFF, slot, on)
}

/// Whether slot `me` should go back to its `IoSlot` turn instead of claiming remote work (a steal
/// or an injected job): one `Acquire` load of `ready` and a bit test. `false` for an unmapped
/// page, `me >= POOL_MAX_SLOTS` (an off-pool thread), or an unallocated overflow chunk.
#[inline]
pub fn pool_ioslot_should_yield_on(page: Page, me: u64) -> bool {
    if page.is_none() || me >= POOL_MAX_SLOTS {
        return false;
    }
    if me < POOL_SLOTS {
        (page
            .w64(POOL_IOSLOT_READY_OFF)
            .load(rt::sync::Ordering::Acquire)
            & (1u64 << me))
            != 0
    } else {
        let a: Word =
            page_mask_word_at(page, POOL_IOSLOT_READY_OFF, CH_IOSLOT_READY_OFF, me >> 6u64);
        !a.is_none() && (a.r64().load(rt::sync::Ordering::Acquire) & (1u64 << (me & 63))) != 0
    }
}

/// Whether the deque at `d` holds a job.
/// Address of deque `d`'s claim stamp for ring index `idx` (`0` on an unstamped synthetic deque).
#[inline]
pub(crate) fn dq_stamp_addr(d: Dq, idx: u64) -> Word {
    // SAFETY: the word holds only the stamps behind a ring, or 0.
    let stamps: Stamps = unsafe { Stamps::at(d.w64(DQ_STAMPS).get()) };
    if stamps.is_none() {
        Word::NONE
    } else {
        stamps.word(((idx & RING_MASK) << 3))
    }
}

/// Advances deque `d`'s owner-only push sequence and answers the next stamp: masked below the two
/// reserved bits ([[STAMP_CLAIMED]], [[STAMP_WRITING]]) and never `0` (an unstamped job), so a
/// fresh stamp can never read as claimed or mid-rewrite however many jobs the slot has pushed.
/// The sequence wraps only after `2^62 - 1` pushes on one slot (about 146 years at one push per
/// nanosecond), far beyond the life of any job still queued: stamp ABA freedom rests on that bound.
#[inline]
pub(crate) fn dq_next_push_seq(d: Dq) -> u64 {
    let n: u64 = d.w64(DQ_PUSH_SEQ).get().wrapping_add(1) & STAMP_SEQ_MASK;
    let next: u64 = if n == 0 { 1 } else { n };
    d.w64(DQ_PUSH_SEQ).set(next);
    next
}

/// Seqlock read of ring slot `s` whose stamp word is `st_a` (`0`: unstamped deque): the job, its
/// stamp (`0` for an unstamped job; `STAMP_WRITING` when the read raced a rewrite and must not be
/// trusted), and its boxed-task outcome cell word (the first capture word, mirrored at
/// `JOB_ENV + 8` for a spilled packet, frozen through [[FrozenCell]] / [[pool_freeze_word_at]]),
/// all read inside the same validated window.
pub(crate) fn dq_read_stamped(s: Slot, st_a: Word) -> (PoolJob, u64, u64) {
    let st1: u64 = if !st_a.is_none() {
        st_a.r64().load(rt::sync::Ordering::Acquire)
    } else {
        0
    };
    let job: PoolJob = pool_read(s);
    let cell: u64 = if job.pay < 8 {
        0
    } else if job.pay <= JOB_INLINE {
        let frozen = job.e0;
        frozen
    } else {
        os::pool_freeze_word_at(s.w64(JOB_ENV + 8))
    };
    if st_a.is_none() {
        return (job, 0, cell);
    }
    os::fence(rt::sync::Ordering::Acquire);
    let st2: u64 = st_a.r64().load(rt::sync::Ordering::Relaxed);
    if st1 != st2 || (st1 & STAMP_WRITING) != 0 {
        return (job, STAMP_WRITING, cell);
    }
    (job, st1, cell)
}

/// Resets the claimed stamp `claimed` (a tombstone whose index this thread just retired from the
/// top) back to `0`, unless the owner already rewrote the slot for a newer push (then the CAS fails).
#[inline]
pub(crate) fn dq_stamp_retire(st_a: Word, claimed: u64) {
    if !st_a.is_none() && (claimed & STAMP_CLAIMED) != 0 && (claimed & STAMP_WRITING) == 0 {
        let _ = st_a.r64().compare_exchange(
            claimed,
            0,
            rt::sync::Ordering::SeqCst,
            rt::sync::Ordering::Relaxed,
        );
    }
}

/// Takes ownership of a stamped job by CAS-ing its exact unclaimed stamp `st` to claimed (an
/// unstamped job, `st == 0`, is owned through the index protocol alone). Whether it won.
#[inline]
pub(crate) fn dq_claim_stamp(st_a: Word, st: u64) -> bool {
    st == 0
        || st_a
            .r64()
            .compare_exchange(
                st,
                st | STAMP_CLAIMED,
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::Relaxed,
            )
            .1
}

pub(crate) fn pool_own_work(d: Dq) -> bool {
    d.w64(DQ_TOP).load(rt::sync::Ordering::Acquire)
        < d.w64(DQ_BOTTOM).load(rt::sync::Ordering::Acquire)
}

/// Whether any initialized deque or the injector on `page` holds a job.
pub(crate) fn pool_any_work_on(page: Page) -> bool {
    if pool_inj_has_work_on(page) {
        return true;
    }
    let active: u64 = pool_active_slots(page);
    'find_111: {
        for slot in 0u64..active {
            let d: Dq = page_deque_at(page, slot);
            if d.w64(DQ_TOP).load(rt::sync::Ordering::Acquire)
                < d.w64(DQ_BOTTOM).load(rt::sync::Ordering::Acquire)
            {
                break 'find_111 true;
            }
        }
        false
    }
}

/// Whether any work runnable by caller slot 0 (want_tag) exists on `page`: slot 0's own deque, an injector
/// job with tag == want_tag, or a top-of-deque job on a peer slot with tag == want_tag.
pub(crate) fn pool_slot0_any_work_on(page: Page, want_tag: u32) -> bool {
    if pool_own_work(page_deque_at(page, 0)) {
        return true;
    }
    if pool_inj_holds_tag_on(page, want_tag) {
        return true;
    }
    let active: u64 = pool_active_slots(page);
    'find_113: {
        for slot in 1u64..active {
            let d: Dq = page_deque_at(page, slot);
            let t: u64 = d.w64(DQ_TOP).load(rt::sync::Ordering::Acquire);
            let b: u64 = d.w64(DQ_BOTTOM).load(rt::sync::Ordering::Acquire);
            if t < b {
                // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped, or 0, and a ring that was published is never given back.
                let ring: Ring = unsafe { Ring::at(d.w64(DQ_RING).get()) };
                if !ring.is_none()
                    && job_pay_tag(pool_ld(ring.word(((t & RING_MASK) << 6u64) + JOB_PAY)))
                        == want_tag
                {
                    break 'find_113 true;
                }
            }
        }
        false
    }
}

/// Sentinel returned by [[pool_enter_claim_on]] when a detached slot does not hold a runnable
/// token. Any other return value is the prior `DQ_BUSY` state to pass back to [[pool_leave_exec_on]].
pub(crate) const CLAIM_DENIED: u64 = 0xFFFF_FFFF_FFFF_FFFF;

#[inline]
pub(crate) fn pool_enter_claim_on(page: Page, me: u64, top: bool) -> u64 {
    if me == 0 {
        let _ = page
            .w64(POOL_SLOT0_ACTIVE_OFF)
            .fetch_add(1, rt::sync::Ordering::SeqCst);
        pool_unwind_note_wake(page);
        return 0;
    }
    if me < POOL_MAX_SLOTS {
        let d: Dq = page_deque_at(page, me);
        let prev_busy: u64 = if top {
            DQ_IDLE
        } else {
            pool_ld(d.word(DQ_BUSY))
        };
        d.w64(DQ_BUSY)
            .store(DQ_CLAIMING, rt::sync::Ordering::SeqCst);
        if !pool_slot_holds_p_seqcst(page, me) {
            d.w64(DQ_BUSY).store(prev_busy, rt::sync::Ordering::SeqCst);
            return CLAIM_DENIED;
        }
        return prev_busy;
    }
    0
}

#[inline]
pub(crate) fn pool_commit_exec_on(page: Page, me: u64) {
    if me > 0 && me < POOL_MAX_SLOTS {
        let d: Dq = page_deque_at(page, me);
        d.w64(DQ_BUSY).store(DQ_RUNNING, rt::sync::Ordering::SeqCst);
    }
}

#[inline]
pub(crate) fn pool_leave_exec_on(page: Page, me: u64, prev_busy: u64) {
    if me == 0 {
        let _ = page
            .w64(POOL_SLOT0_ACTIVE_OFF)
            .fetch_add(LIVE_DONE, rt::sync::Ordering::SeqCst);
    } else if me < POOL_MAX_SLOTS {
        page_deque_at(page, me)
            .w64(DQ_BUSY)
            .store(prev_busy, rt::sync::Ordering::SeqCst);
    }
}

/// An export can jump past a job's result publication. Retiring its live count
/// then suffices only when its waiting owner is unwinding too. Root tags alone
/// cannot distinguish a peer dispatch or even an outer export on this thread.
#[inline]
pub fn pool_recoverable_wait(live: u64) -> bool {
    live != 0 && os::tls_get(TLS_EXPORT_DEPTH) != 0
}

/// Whether job slot `s` carries the boxed-task outcome cell `cell` (first capture word of a
/// `fork { ... }` packet, read inline from `JOB_ENV` or from the mirrored slot `JOB_ENV + 8` when
/// spilled, so a thief concurrently freeing a heap spill can never be dereferenced).
#[inline]
pub(crate) fn job_slot_has_cell(s: Slot, cell: u64) -> bool {
    if cell == 0 {
        return true;
    }
    let pay: u64 = job_pay_bytes(pool_ld(s.word(JOB_PAY)));
    if pay < 8 {
        return false;
    }
    let off: u64 = if pay <= JOB_INLINE {
        JOB_ENV
    } else {
        JOB_ENV.wrapping_add(8)
    };
    os::pool_freeze_word_at(s.w64(off)) == cell
}

/// Only the owner moves bottom. A thief racing this check can take the last
/// job (the pop then loses), but cannot replace it with a different packet.
/// When `cell != 0` (joining one boxed task), matches only that task's slot so joining an earlier
/// sibling cannot run a newer sibling inline and deadlock on post-join state. A claimed tombstone
/// at the bottom (a job some joiner already owns) always matches: popping it runs no user code and
/// adds no help depth ([[pool_pop_run_on]] drops it), and it may be all that hides an awaited job
/// beneath it from a waiter that may not widen (`cell == 0` past `HELP_DEPTH_MAX`).
pub fn pool_owns_run(d: Dq, live: u64, cell: u64) -> bool {
    let b = pool_ld(d.word(DQ_BOTTOM));
    if b <= d.w64(DQ_TOP).load(rt::sync::Ordering::Acquire) {
        return false;
    }
    let st_a: Word = dq_stamp_addr(d, b - 1);
    if !st_a.is_none() && (st_a.r64().load(rt::sync::Ordering::Acquire) & STAMP_CLAIMED) != 0 {
        return true;
    }
    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped, or 0, and a ring that was published is never given back.
    let slot: Slot = Slot::within(
        unsafe { Ring::at(d.w64(DQ_RING).get()) }.part((((b - 1) & RING_MASK) << 6), Slot::BYTES),
    );
    pool_ld(slot.word(JOB_LIVE)) == live && job_slot_has_cell(slot, cell)
}

/// Both the tagged and the shared wake-word path must recheck exactly what
/// this waiter can run ([[pool_help_on]]). A local-only waiter never consumes a thief's wake.
/// Whether any active deque's `DQ_TOP` holds an entry matching `want_live`, `want_cell`, and `want_tag`.
pub(crate) fn pool_deques_top_hold_on(
    page: Page,
    want_live: u64,
    want_cell: u64,
    want_tag: u32,
) -> bool {
    let active: u64 = pool_active_slots(page);
    let limit: u64 = if active > POOL_MAX_SLOTS {
        POOL_MAX_SLOTS
    } else {
        active
    };
    'find_115: {
        for v in 0u64..limit {
            let dv: Dq = page_deque_at(page, v);
            let t: u64 = dv.w64(DQ_TOP).load(rt::sync::Ordering::Acquire);
            let b: u64 = dv.w64(DQ_BOTTOM).load(rt::sync::Ordering::Acquire);
            if t >= b {
                continue;
            }
            // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped, or 0, and a ring that was published is never given back.
            let ring: Ring = unsafe { Ring::at(dv.w64(DQ_RING).get()) };
            if ring.is_none() {
                continue;
            }
            let s: Slot = Slot::within(ring.part(((t & RING_MASK) << 6), Slot::BYTES));
            let ok_live: bool = want_live == 0 || pool_ld(s.word(JOB_LIVE)) == want_live;
            let ok_tag: bool = want_tag == 0 || job_pay_tag(pool_ld(s.word(JOB_PAY))) == want_tag;
            if ok_live && ok_tag && job_slot_has_cell(s, want_cell) {
                break 'find_115 true;
            }
        }
        false
    }
}

pub fn pool_runnable_on(
    page: Page,
    me: u64,
    d: Dq,
    live: u64,
    cell: u64,
    local_only: bool,
) -> bool {
    if pool_recoverable_wait(live) || local_only {
        if pool_owns_run(d, live, cell) {
            return true;
        }
        // Matching jobs of the awaited scope stay runnable at any help depth ([[pool_help_on]]) and
        // whatever this slot's `IoSlot` holds: the waiter is about to park on them, so it cannot
        // go back to its `IoSlot` turn until they finish. Only unrelated work defers to the turn.
        let want_tag: u32 = if me == 0 { current_root_tag(page) } else { 0 };
        if pool_inj_has_work_on(page) && pool_inj_holds_on(page, live, cell, want_tag) {
            return true;
        }
        let check_peers: bool = cell != 0 || (live != 0 && !pool_recoverable_wait(live));
        return check_peers
            && (pool_deques_top_hold_on(page, live, cell, want_tag)
                || pool_deques_interior_hold_on(page, live, cell, want_tag));
    }
    if me == 0 {
        return pool_slot0_any_work_on(page, current_root_tag(page));
    }
    pool_any_work_on(page)
}

/// Whether a waiter on `(live, cell)` stays on its own `live` scope's jobs or widens to unrelated
/// queued jobs once [[pool_carriers_full]] holds.
#[derive(Clone, Copy, Debug)]
pub(crate) enum WaitHelp {
    /// Run only jobs matching `(live, cell)`, even when no further carrier can start.
    OwnOnly,
    /// Run matching jobs first, then widen to unrelated jobs once [[pool_carriers_full]] holds
    /// (unless `cell != 0`, past [[HELP_DEPTH_MAX]], or inside a recoverable export).
    WidenWhenFull,
}

/// Runs one job this thread can find on `page`: its own newest, else (while it is not too deep in
/// stolen jobs) another thread's oldest. `top` is a worker between jobs, whose sanitized runs tear
/// its arena down after every job. A waiter on `(live, cell)` checks matching jobs across its local
/// bottom, the injector, and active deque tops/interiors first (skipping peer deque tops/interiors
/// when [[pool_recoverable_wait]] holds with `cell == 0`); when `help` is `.OwnOnly` or
/// `cell != 0` (joining one boxed task), it never widens to unrelated jobs even when
/// [[pool_carriers_full]] holds. Whether it ran one.
pub(crate) fn pool_help_on(
    page: Page,
    me: u64,
    top: bool,
    live: u64,
    cell: u64,
    help: WaitHelp,
) -> bool {
    let d: Dq = page_deque_at(page, me);
    // The awaited task/scope's own jobs first, wherever they wait; anything else only once widened.
    let mine = live == 0 || pool_owns_run(d, live, cell);
    if mine && pool_pop_run_on(page, me, d, top, false) {
        return true;
    }
    if live != 0 && pool_help_inj_own_on(page, me, d, live, cell, top) {
        return true;
    }
    let search_peers: bool = live != 0 && (cell != 0 || !pool_recoverable_wait(live));
    if search_peers && pool_help_steal_own_on(page, me, d, live, cell, top) {
        return true;
    }
    if search_peers && pool_help_interior_on(page, me, d, live, cell, top) {
        return true;
    }
    if pool_recoverable_wait(live) || (!top && pool_wait_local(page, d, live, cell, help)) {
        return false;
    }
    let depth: u64 = d.w64(DQ_HELP).get();
    let want_tag: u32 = if me == 0 { current_root_tag(page) } else { 0 };
    if !mine && pool_pop_run_on(page, me, d, top, false) {
        return true;
    }
    if depth >= HELP_DEPTH_MAX {
        return false;
    }
    pool_st(d.word(DQ_HELP), depth + 1);
    let ran: bool = pool_inj_run_on(page, 0, 0, want_tag, me, depth, top)
        || pool_steal_run_on(page, me, d, depth, want_tag, top);
    pool_st(d.word(DQ_HELP), depth);
    ran
}

/// Slot `me` steals and runs an exact `(live, cell)` job from the `DQ_TOP` of any active deque
/// (including its own oldest entry when a newer sibling sits above it) at any help depth: the job
/// is the task this thread waits on, so its stack grows only with the program's own nesting.
pub(crate) fn pool_help_steal_own_on(
    page: Page,
    me: u64,
    d: Dq,
    live: u64,
    cell: u64,
    top: bool,
) -> bool {
    let depth: u64 = d.w64(DQ_HELP).get();
    let active: u64 = pool_active_slots(page);
    let limit: u64 = if active > POOL_MAX_SLOTS {
        POOL_MAX_SLOTS
    } else {
        active
    };
    let want_tag: u32 = if me == 0 { current_root_tag(page) } else { 0 };
    pool_st(d.word(DQ_HELP), depth + 1);
    let ran: bool = 'find_117: {
        for v in 0u64..limit {
            if pool_steal_from_matching_on(
                page,
                me,
                page_deque_at(page, v),
                live,
                cell,
                depth,
                want_tag,
                top,
            ) {
                break 'find_117 true;
            }
        }
        false
    };
    pool_st(d.word(DQ_HELP), depth);
    ran
}

/// Slot `me` runs an injected job counted on `live` (and matching `cell` when non-zero) at any
/// help depth: a job of the awaited scope is this thread's own descendant. Whether it ran one.
pub(crate) fn pool_help_inj_own_on(
    page: Page,
    me: u64,
    d: Dq,
    live: u64,
    cell: u64,
    top: bool,
) -> bool {
    let depth = d.w64(DQ_HELP).get();
    if !pool_inj_has_work_on(page) {
        return false;
    }
    let want_tag: u32 = if me == 0 { current_root_tag(page) } else { 0 };
    pool_st(d.word(DQ_HELP), depth + 1);
    let ran = pool_inj_run_on(page, live, cell, want_tag, me, depth, top);
    pool_st(d.word(DQ_HELP), depth);
    ran
}

/// Whether a waiter on `(live, cell)` runs only matching work instead of widening to arbitrary
/// siblings/strangers: always true when `help` is `.OwnOnly`, when joining a specific boxed task
/// (`cell != 0`), past `HELP_DEPTH_MAX`, inside a recoverable export, or while another carrier slot
/// can still start.
pub(crate) fn pool_wait_local(page: Page, d: Dq, live: u64, cell: u64, help: WaitHelp) -> bool {
    live != 0
        && (matches!(help, WaitHelp::OwnOnly)
            || cell != 0
            || d.w64(DQ_HELP).get() >= HELP_DEPTH_MAX
            || pool_recoverable_wait(live)
            || !pool_carriers_full(page))
}

/// Runs a locally popped job carrying [[JOB_PAY_MIGRATED_BIT]] while recording `job.live` in
/// `page_exec_live_at` / `DQ_DEEP_EXEC` (and bracketing `DQ_HELP` so nested waits occupy higher
/// slots), then restores `DQ_BUSY` to `prev_busy`.
#[cold]
pub(crate) fn pool_pop_run_migrated_on(
    page: Page,
    me: u64,
    d: Dq,
    job: PoolJob,
    prev_help: u64,
    top: bool,
    wake_extra: bool,
    prev_busy: u64,
) {
    pool_st(d.word(DQ_HELP), prev_help + 1);
    pool_exec_claimed_with_wake_on(page, me, job, prev_help, top, wake_extra, false);
    pool_st(d.word(DQ_HELP), prev_help);
    pool_leave_exec_on(page, me, prev_busy);
}

/// The owner's pop, from the bottom. The last job left is raced for against the thieves on `top`.
/// Once the index is the owner's, a stamped job is taken only by claiming its stamp
/// ([[dq_claim_stamp]]); a job a joiner already claimed from the interior is a tombstone, dropped
/// without running (still `true`: the deque shrank, so callers loop instead of parking).
/// `forked_inline`: slot 0 drains the job its fork just pushed ([[pool_drain_slot0_on]]).
pub(crate) fn pool_pop_run_on(page: Page, me: u64, d: Dq, top: bool, forked_inline: bool) -> bool {
    let b0: u64 = pool_ld(d.word(DQ_BOTTOM));
    if b0 <= d.w64(DQ_TOP).load(rt::sync::Ordering::Acquire) {
        return false;
    }
    let prev_busy: u64 = pool_enter_claim_on(page, me, top);
    if prev_busy == CLAIM_DENIED {
        return false;
    }
    let b: u64 = b0 - 1;
    pool_st(d.word(DQ_BOTTOM), b);
    os::fence(rt::sync::Ordering::SeqCst);
    let t: u64 = pool_ld(d.word(DQ_TOP));
    if t > b {
        pool_st(d.word(DQ_BOTTOM), b0);
        pool_leave_exec_on(page, me, prev_busy);
        return false;
    }
    let st_a: Word = dq_stamp_addr(d, b);
    let st: u64 = if !st_a.is_none() {
        st_a.r64().load(rt::sync::Ordering::Acquire)
    } else {
        0
    };
    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped, or 0, and a ring that was published is never given back.
    let job: PoolJob = pool_read(Slot::within(
        unsafe { Ring::at(d.w64(DQ_RING).get()) }.part(((b & RING_MASK) << 6u64), Slot::BYTES),
    ));
    if t == b {
        let (_, won): (u64, bool) = d.w64(DQ_TOP).compare_exchange(
            t,
            t + 1,
            rt::sync::Ordering::SeqCst,
            rt::sync::Ordering::Relaxed,
        );
        pool_st(d.word(DQ_BOTTOM), b0);
        if !won {
            pool_leave_exec_on(page, me, prev_busy);
            return false;
        }
    }
    let owned: bool = (st & (STAMP_CLAIMED | STAMP_WRITING)) == 0 && dq_claim_stamp(st_a, st);
    // The index left the deque on the owner's side: no thief can still win it, so the slot's
    // stamp resets for the next push (or a hand-written unstamped job).
    if !st_a.is_none() {
        st_a.r64().store(0, rt::sync::Ordering::Release);
    }
    if !owned {
        pool_leave_exec_on(page, me, prev_busy);
        if top && me > 0 {
            let _ = pool_search_leave_on(page, me);
        }
        return true;
    }
    let prev_help: u64 = d.w64(DQ_HELP).get();
    if me > 0 && job.migrated {
        pool_pop_run_migrated_on(page, me, d, job, prev_help, top, t < b, prev_busy);
        return true;
    }
    pool_commit_exec_on(page, me);
    if top {
        // SAFETY: the thread-local word holds the record of this thread, which is in the frame of its first function, or 0.
        let ctx: Ctx = unsafe { Ctx::at(os::tls_get(TLS_WORKER_CTX)) };
        if !ctx.is_none() {
            worker_ctx_claim(
                ctx,
                job.live,
                if job.pay > JOB_INLINE { job.e0 } else { 0 },
                0,
                HELP_DEPTH_MAX,
                prev_help,
            );
        }
    }
    let was_last: bool = if top && me > 0 {
        pool_search_dec_on(page, me).1
    } else {
        false
    };
    pool_run_on(
        page,
        job,
        me,
        HELP_DEPTH_MAX,
        prev_help,
        top,
        t < b || was_last,
        forked_inline,
    );
    pool_leave_exec_on(page, me, prev_busy);
    true
}

/// One steal attempt from a single victim, chosen uniformly at random among the other initialized
/// slots (never `me`), so an idle thief touches one foreign deque line per attempt instead of every
/// one. An empty pick is not lost work: callers retry with a fresh seed, and before parking
/// [[pool_park_on]] rechecks every deque ([[pool_runnable_on]]) after its `SeqCst` fence, so a
/// thief never sleeps while a deque it can steal from holds a job. A slot whose `IoSlot` has due
/// I/O ([[pool_ioslot_should_yield_on]]) claims nothing and returns to its `IoSlot` turn.
pub(crate) fn pool_steal_run_on(
    page: Page,
    me: u64,
    d: Dq,
    depth: u64,
    want_tag: u32,
    top: bool,
) -> bool {
    let active: u64 = pool_active_slots(page);
    if active < 2 {
        return false;
    }
    if pool_ioslot_should_yield_on(page, me) {
        return false;
    }
    let x0: u64 = d.w64(DQ_SEED).get();
    let x1: u64 = x0 ^ (x0 << 13u64);
    let x2: u64 = x1 ^ (x1 >> 7u64);
    let x3: u64 = x2 ^ (x2 << 17u64);
    d.w64(DQ_SEED).set(x3);
    if !top || me >= POOL_MAX_SLOTS {
        let others: u64 = if me < active {
            active.wrapping_sub(1)
        } else {
            active
        };
        let pick: u64 = x3 % others;
        let v: u64 = if me < active && pick >= me {
            pick.wrapping_add(1)
        } else {
            pick
        };
        return pool_steal_from_on(page, me, page_deque_at(page, v), depth, want_tag, top);
    }
    let start: u64 = x3 % active;
    let mut step: u64 = (x3 >> 16) % active;
    if step == 0 {
        step = 1;
    }
    while pool_gcd(step, active) != 1 {
        step = step.wrapping_add(1);
        if step >= active {
            step = 1;
        }
    }
    // Include dead slots too: `pool_abort_wake_step` relies on live carriers draining a dead
    // slot's remaining deque (and `pool_any_work_on` counts them).
    for _round in 0u64..4 {
        let mut v: u64 = start;
        for _i in 0u64..active {
            if v != me {
                if pool_steal_from_on(page, me, page_deque_at(page, v), depth, want_tag, true) {
                    return true;
                }
            }
            v = v.wrapping_add(step);
            if v >= active {
                v = v.wrapping_sub(active);
            }
        }
    }
    false
}

/// Single random-victim steal probe for throttled (non-searching) detached workers so they can
/// still claim peer-deque work without scanning every victim or entering `POOL_SEARCHING_OFF`.
pub(crate) fn pool_steal_one_random_on(
    page: Page,
    me: u64,
    d: Dq,
    depth: u64,
    want_tag: u32,
    top: bool,
) -> bool {
    let active: u64 = pool_active_slots(page);
    if active < 2 {
        return false;
    }
    if pool_ioslot_should_yield_on(page, me) {
        return false;
    }
    let x0: u64 = d.w64(DQ_SEED).get();
    let x1: u64 = x0 ^ (x0 << 13);
    let x2: u64 = x1 ^ (x1 >> 7);
    let x3: u64 = x2 ^ (x2 << 17);
    d.w64(DQ_SEED).set(x3);
    let others: u64 = if me < active {
        active.wrapping_sub(1)
    } else {
        active
    };
    let pick: u64 = x3 % others;
    let v: u64 = if me < active && pick >= me {
        pick.wrapping_add(1)
    } else {
        pick
    };
    pool_steal_from_on(page, me, page_deque_at(page, v), depth, want_tag, top)
}

#[inline]
pub(crate) fn pool_gcd(a: u64, b: u64) -> u64 {
    let mut x = a;
    let mut y = b;
    while y != 0 {
        let r = x % y;
        x = y;
        y = r;
    }
    x
}

/// Writes an already-owned `PoolJob` (with mirrored `JOB_ENV + 8` cell when `job.pay > JOB_INLINE`)
/// directly into slot `dst` using atomic relaxed stores (caller publishes `DQ_BOTTOM` / `INJ_TAIL`
/// with `Release`).
#[inline]
pub(crate) fn pool_write_job_raw(dst: Slot, job: PoolJob, mirror_cell: u64) {
    // Store env words via atomic_store_at directly (matching `pool_read`) so unfrozen padding bytes
    // inside `pay` never cross a non-intrinsic `noundef i64` parameter boundary.
    dst.w64(JOB_ENV).store(job.e0, rt::sync::Ordering::Relaxed);
    if job.pay > JOB_INLINE {
        dst.w64(JOB_ENV.wrapping_add(8))
            .store(mirror_cell, rt::sync::Ordering::Relaxed);
        dst.w64(JOB_ENV.wrapping_add(16))
            .store(0, rt::sync::Ordering::Relaxed);
        dst.w64(JOB_ENV.wrapping_add(24))
            .store(0, rt::sync::Ordering::Relaxed);
        dst.w64(JOB_ENV.wrapping_add(32))
            .store(0, rt::sync::Ordering::Relaxed);
    } else {
        dst.w64(JOB_ENV.wrapping_add(8))
            .store(job.e1, rt::sync::Ordering::Relaxed);
        dst.w64(JOB_ENV.wrapping_add(16))
            .store(job.e2, rt::sync::Ordering::Relaxed);
        dst.w64(JOB_ENV.wrapping_add(24))
            .store(job.e3, rt::sync::Ordering::Relaxed);
        dst.w64(JOB_ENV.wrapping_add(32))
            .store(job.e4, rt::sync::Ordering::Relaxed);
    }
    pool_st(dst.word(JOB_CODE), job.code);
    pool_st(dst.word(JOB_LIVE), job.live);
    pool_st(
        dst.word(JOB_PAY),
        job_pack_pay_migrated(job.pay, job.tag, job.migrated),
    );
}

/// A thief's take from the top of deque `v` on `page`: an empty victim returns before the `SeqCst` fence,
/// and the slot is read before the claim, since once the claim lands its owner may wrap around and
/// refill it. Caller slot 0 (`want_tag != 0`) refuses foreign-root jobs so its `@export` jump
/// buffer never hijacks traps or orphans scopes belonging to another OS thread.
pub(crate) fn pool_steal_from_on(
    page: Page,
    me: u64,
    v: Dq,
    depth: u64,
    want_tag: u32,
    top: bool,
) -> bool {
    pool_steal_from_matching_on(page, me, v, 0, 0, depth, want_tag, top)
}

pub(crate) fn pool_steal_from_matching_on(
    page: Page,
    me: u64,
    v: Dq,
    want_live: u64,
    want_cell: u64,
    depth: u64,
    want_tag: u32,
    top: bool,
) -> bool {
    let t0: u64 = pool_ld(v.word(DQ_TOP));
    if t0 >= pool_ld(v.word(DQ_BOTTOM)) {
        return false;
    }
    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped, or 0, and a ring that was published is never given back.
    let ring: Ring = unsafe { Ring::at(v.w64(DQ_RING).get()) };
    if ring.is_none() {
        return false;
    }
    let prev_busy: u64 = pool_enter_claim_on(page, me, top);
    if prev_busy == CLAIM_DENIED {
        return false;
    }
    let t: u64 = v.w64(DQ_TOP).load(rt::sync::Ordering::Acquire);
    os::fence(rt::sync::Ordering::SeqCst);
    if t >= v.w64(DQ_BOTTOM).load(rt::sync::Ordering::Acquire) {
        pool_leave_exec_on(page, me, prev_busy);
        return false;
    }
    let s: Slot = Slot::within(ring.part(((t & RING_MASK) << 6), Slot::BYTES));
    let st_a: Word = dq_stamp_addr(v, t);
    let (job, st, jcell) = dq_read_stamped(s, st_a);
    if st == STAMP_WRITING {
        pool_leave_exec_on(page, me, prev_busy);
        return false;
    }
    if (st & STAMP_CLAIMED) != 0 {
        // A joiner already owns this job: retire the tombstone's index without running it.
        if v.w64(DQ_TOP)
            .compare_exchange(
                t,
                t + 1,
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::Relaxed,
            )
            .1
        {
            dq_stamp_retire(st_a, st);
        }
        pool_leave_exec_on(page, me, prev_busy);
        if top && me > 0 {
            let _ = pool_search_leave_on(page, me);
        }
        return true;
    }
    if (want_live != 0 && job.live != want_live)
        || (want_cell != 0 && jcell != want_cell)
        || (want_tag != 0 && job.tag != want_tag)
    {
        pool_leave_exec_on(page, me, prev_busy);
        return false;
    }
    // A stamped job is claimed by identity before the index CAS (once top moves past `t`, the
    // owner may rewrite the slot); the index CAS then only retires `t`. An unstamped job is owned
    // by winning the index CAS alone.
    if !dq_claim_stamp(st_a, st) {
        pool_leave_exec_on(page, me, prev_busy);
        return false;
    }
    let (_, won_idx): (u64, bool) = v.w64(DQ_TOP).compare_exchange(
        t,
        t + 1,
        rt::sync::Ordering::SeqCst,
        rt::sync::Ordering::Relaxed,
    );
    if won_idx {
        dq_stamp_retire(st_a, st | STAMP_CLAIMED);
    }
    let won: bool = st != 0 || won_idx;
    if won {
        pool_exec_claimed_on(page, me, job, depth, top);
    }
    pool_leave_exec_on(page, me, prev_busy);
    won
}

/// Runs `job`, which slot `me` owns exclusively (stolen or claimed from a deque interior), inside
/// the caller's claim bracket: commits the busy state, records the job's live word in slot `me`'s
/// execution table at `depth`, claims the worker context for a top-level worker, and runs it.
pub(crate) fn pool_exec_claimed_on(page: Page, me: u64, job: PoolJob, depth: u64, top: bool) {
    pool_exec_claimed_with_wake_on(page, me, job, depth, top, false, false);
}

pub(crate) fn pool_exec_claimed_with_wake_on(
    page: Page,
    me: u64,
    job: PoolJob,
    depth: u64,
    top: bool,
    wake_extra: bool,
    forked_inline: bool,
) {
    pool_commit_exec_on(page, me);
    let exec_d: u64 = pool_exec_depth(me, depth);
    let exec_a: Word = if exec_d < HELP_DEPTH_MAX {
        page_exec_live_at(page, me, exec_d)
    } else {
        Word::NONE
    };
    if !exec_a.is_none() {
        exec_a.r64().store(job.live, rt::sync::Ordering::SeqCst);
    }
    let deep_a: Word = if exec_d == EXEC_DEPTH_DEEP {
        page_deque_at(page, me).word(DQ_DEEP_EXEC)
    } else {
        Word::NONE
    };
    if !deep_a.is_none() {
        let _ = deep_a.r64().fetch_add(1, rt::sync::Ordering::SeqCst);
    }
    if top {
        // SAFETY: the thread-local word holds the record of this thread, which is in the frame of its first function, or 0.
        let ctx: Ctx = unsafe { Ctx::at(os::tls_get(TLS_WORKER_CTX)) };
        if !ctx.is_none() {
            worker_ctx_claim(
                ctx,
                job.live,
                if job.pay > JOB_INLINE { job.e0 } else { 0 },
                0,
                exec_d,
                depth,
            );
        }
    }
    let was_last: bool = if top && me > 0 {
        pool_search_dec_on(page, me).1
    } else {
        false
    };
    pool_run_on(
        page,
        job,
        me,
        exec_d,
        depth,
        top,
        wake_extra || was_last,
        forked_inline,
    );
    if !exec_a.is_none() {
        exec_a.r64().store(0, rt::sync::Ordering::Release);
    }
    if !deep_a.is_none() {
        dq_deep_exec_leave(deep_a);
    }
}

/// Where slot `me` records a claimed job it runs at help depth `depth`: its execution-table entry
/// below `HELP_DEPTH_MAX`, [[EXEC_DEPTH_DEEP]] past it ([[DQ_DEEP_EXEC]]), and `HELP_DEPTH_MAX`
/// (nothing) for a thread with no slot.
#[inline]
pub(crate) fn pool_exec_depth(me: u64, depth: u64) -> u64 {
    if me >= POOL_MAX_SLOTS {
        HELP_DEPTH_MAX
    } else if depth < HELP_DEPTH_MAX {
        depth
    } else {
        EXEC_DEPTH_DEEP
    }
}

/// Takes one claimed deep job off the [[DQ_DEEP_EXEC]] count at `a` (never below `0`, so a count
/// reset by worker recovery is never driven negative).
pub(crate) fn dq_deep_exec_leave(a: Word) {
    loop {
        let n: u64 = a.r64().load(rt::sync::Ordering::SeqCst);
        if n == 0 {
            return;
        }
        if a.r64()
            .compare_exchange(
                n,
                n.wrapping_sub(1),
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::Relaxed,
            )
            .1
        {
            return;
        }
    }
}

/// Slot `me`, joining boxed task `(live, cell)`, claims that exact task from the interior of any
/// active deque (its own included) when neither end of a deque nor the injector holds it: a task
/// queued between siblings (`top = a, b, bottom = c` while joining `b`) would otherwise wait for a
/// carrier that may never come. The claim CASes the job's unique stamp ([[DQ_STAMPS]]), so it
/// never runs an unrelated sibling and never races a pop, steal or ring wrap-around into a double
/// run; the slot stays behind as a tombstone that pops and steals drop. Not bounded by
/// `HELP_DEPTH_MAX`: the claimed job is the very task this thread waits on, and refusing it at
/// the limit would leave a nested join at cap 2 with nobody to run it.
pub(crate) fn pool_help_interior_on(
    page: Page,
    me: u64,
    d: Dq,
    live: u64,
    cell: u64,
    top: bool,
) -> bool {
    if live == 0 {
        return false;
    }
    let depth: u64 = d.w64(DQ_HELP).get();
    let active: u64 = pool_active_slots(page);
    let limit: u64 = if active > POOL_MAX_SLOTS {
        POOL_MAX_SLOTS
    } else {
        active
    };
    let want_tag: u32 = if me == 0 { current_root_tag(page) } else { 0 };
    pool_st(d.word(DQ_HELP), depth + 1);
    let ran: bool = 'find_124: {
        for v in 0u64..limit {
            if pool_claim_interior_from(
                page,
                me,
                page_deque_at(page, v),
                live,
                cell,
                depth,
                want_tag,
                top,
            ) {
                break 'find_124 true;
            }
        }
        false
    };
    pool_st(d.word(DQ_HELP), depth);
    ran
}

/// Scans deque `v`'s live span `[top, bottom)` for an unclaimed stamped job carrying exactly
/// `(live, cell)` (and `want_tag` when non-zero), claims it by stamp CAS and runs it. Whether it ran one.
pub(crate) fn pool_claim_interior_from(
    page: Page,
    me: u64,
    v: Dq,
    live: u64,
    cell: u64,
    depth: u64,
    want_tag: u32,
    top: bool,
) -> bool {
    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped, or 0, and a ring that was published is never given back.
    let ring: Ring = unsafe { Ring::at(v.w64(DQ_RING).get()) };
    if ring.is_none() || v.w64(DQ_STAMPS).get() == 0 {
        return false;
    }
    let t: u64 = v.w64(DQ_TOP).load(rt::sync::Ordering::Acquire);
    let b: u64 = v.w64(DQ_BOTTOM).load(rt::sync::Ordering::Acquire);
    if t >= b {
        return false;
    }
    let n: u64 = if b - t > RING_SLOTS {
        RING_SLOTS
    } else {
        b - t
    };
    let prev_busy: u64 = pool_enter_claim_on(page, me, top);
    if prev_busy == CLAIM_DENIED {
        return false;
    }
    let ran: bool = 'find_126: {
        for k in 0u64..n {
            let i: u64 = t + k;
            let st_a: Word = dq_stamp_addr(v, i);
            let st0: u64 = st_a.r64().load(rt::sync::Ordering::Acquire);
            if st0 == 0 || (st0 & (STAMP_CLAIMED | STAMP_WRITING)) != 0 {
                continue;
            }
            let slot_p: Slot = Slot::within(ring.part(((i & RING_MASK) << 6), Slot::BYTES));
            if pool_ld(slot_p.word(JOB_LIVE)) != live || !job_slot_has_cell(slot_p, cell) {
                continue;
            }
            let (job, st, jcell) = dq_read_stamped(slot_p, st_a);
            if st == 0 || (st & (STAMP_CLAIMED | STAMP_WRITING)) != 0 {
                continue;
            }
            if job.code == 0
                || job.live != live
                || (cell != 0 && jcell != cell)
                || (want_tag != 0 && job.tag != want_tag)
            {
                continue;
            }
            if !dq_claim_stamp(st_a, st) {
                continue;
            }
            pool_exec_claimed_on(page, me, job, depth, top);
            break 'find_126 true;
        }
        false
    };
    pool_leave_exec_on(page, me, prev_busy);
    ran
}

/// Whether any active deque's live span on `page` holds an unclaimed stamped job carrying exactly
/// `(live, cell)` (and `want_tag` when non-zero): what [[pool_help_interior_on]] could claim.
pub(crate) fn pool_deques_interior_hold_on(
    page: Page,
    live: u64,
    cell: u64,
    want_tag: u32,
) -> bool {
    if live == 0 {
        return false;
    }
    let active: u64 = pool_active_slots(page);
    let limit: u64 = if active > POOL_MAX_SLOTS {
        POOL_MAX_SLOTS
    } else {
        active
    };
    'find_128: {
        for v in 0u64..limit {
            let dv: Dq = page_deque_at(page, v);
            // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped, or 0, and a ring that was published is never given back.
            let ring: Ring = unsafe { Ring::at(dv.w64(DQ_RING).get()) };
            if ring.is_none() || dv.w64(DQ_STAMPS).get() == 0 {
                continue;
            }
            let t: u64 = dv.w64(DQ_TOP).load(rt::sync::Ordering::Acquire);
            let b: u64 = dv.w64(DQ_BOTTOM).load(rt::sync::Ordering::Acquire);
            if t >= b {
                continue;
            }
            let n: u64 = if b - t > RING_SLOTS {
                RING_SLOTS
            } else {
                b - t
            };
            let hit: bool = 'find_130: {
                for k in 0u64..n {
                    let i: u64 = t + k;
                    let st_a: Word = dq_stamp_addr(dv, i);
                    let st0: u64 = st_a.r64().load(rt::sync::Ordering::Acquire);
                    if st0 == 0 || (st0 & (STAMP_CLAIMED | STAMP_WRITING)) != 0 {
                        continue;
                    }
                    let slot_p: Slot = Slot::within(ring.part(((i & RING_MASK) << 6), Slot::BYTES));
                    if pool_ld(slot_p.word(JOB_LIVE)) != live || !job_slot_has_cell(slot_p, cell) {
                        continue;
                    }
                    let (job, st, jcell) = dq_read_stamped(slot_p, st_a);
                    if st == 0 || (st & (STAMP_CLAIMED | STAMP_WRITING)) != 0 {
                        continue;
                    }
                    if job.live == live
                        && (cell == 0 || jcell == cell)
                        && (want_tag == 0 || job.tag == want_tag)
                    {
                        break 'find_130 true;
                    }
                }
                false
            };
            if hit {
                break 'find_128 true;
            }
        }
        false
    }
}

/// Runs `job` on `page` against a stack copy of its packet (a larger one runs from its heap copy,
/// freed after), linking a stack [[PoolRunFrame]] so an `@export` trap `_longjmp` still frees
/// `job.e0`, restores slot metadata, and calls [[pool_done_at]] on `job.live`.
pub(crate) fn pool_run_on(
    page: Page,
    job: PoolJob,
    me: u64,
    exec_depth: u64,
    prev_help: u64,
    top: bool,
    wake_backlog: bool,
    forked_inline: bool,
) {
    let san: bool = top && (os::rt_sanitize_flags() & CACHE_SAN_ACTIVE) != 0;
    pool_run_on_exec(
        page,
        job,
        me,
        exec_depth,
        prev_help,
        wake_backlog,
        san,
        os::rt_state_get(STATE_ARENA_CAP),
        top,
        forked_inline,
    );
}

pub(crate) fn pool_run_on_with_cap(
    page: Page,
    job: PoolJob,
    me: u64,
    exec_depth: u64,
    prev_help: u64,
    wake_backlog: bool,
    san: bool,
    arena_cap: u64,
) {
    pool_run_on_exec(
        page,
        job,
        me,
        exec_depth,
        prev_help,
        wake_backlog,
        san,
        arena_cap,
        false,
        false,
    );
}

pub(crate) fn pool_run_on_exec(
    page: Page,
    job: PoolJob,
    me: u64,
    exec_depth: u64,
    prev_help: u64,
    wake_backlog: bool,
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
    let env = Words::new([job.e0, job.e1, job.e2, job.e3, job.e4]);
    let at: u64 = if job.pay == 0 {
        0
    } else if job.pay <= JOB_INLINE {
        // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
        unsafe { Env::of(&env) }.addr()
    } else {
        job.e0
    };
    let heap_env: u64 = if job.pay > JOB_INLINE { job.e0 } else { 0 };
    // Snapshot and freeze the first capture word (a boxed task's outcome cell pointer, matching
    // `job_slot_has_cell`) before `JobSys.run` or `rt_try_free(heap_env)`. Non-boxed packets with
    // `pay >= 8` (from older seeds or direct trusted callers) may hold undefined padding bytes in
    // that word; reading through `FrozenCell` emits `freeze i64` before `job_cell` crosses
    // `pool_done_at_cell`'s `noundef i64` boundary or any comparison/branch.
    let job_cell: u64 = if job.pay < 8 {
        0
    } else if heap_env != 0 {
        // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
        os::pool_freeze_word_at(unsafe { Word::at(heap_env) }.r64())
    } else {
        let frozen = job.e0;
        frozen
    };
    let prev_frame: u64 = os::tls_get(TLS_POOL_RUN_HEAD);
    let prev_tag: u64 = os::tls_get(TLS_POOL_ROOT_TAG);
    let prev_cancel_cell: u64 = os::tls_get(TLS_CANCEL_CELL);
    let prev_cancel_hub: u64 = os::tls_get(TLS_CANCEL_HUB);
    let prev_pb: u64 = os::tls_get(TLS_PENDING_BOX);
    let prev_pd: u64 = os::tls_get(TLS_PENDING_DROP);
    let entry_depth: u64 = os::tls_get(TLS_EXPORT_DEPTH);
    let prev_job_id: u64 = job_id_word();
    let frame = Words::new([
        prev_frame,
        os::rt_state_get(STATE_ACTIVE_SCOPE),
        page.addr(),
        me,
        exec_depth,
        prev_help,
        prev_tag,
        job.live,
        heap_env,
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
    if job.tag != 0 {
        os::tls_set(TLS_POOL_ROOT_TAG, job.tag as u64);
    }
    let prof_job: bool = os::rt_prof_job_enter();
    if !ctx.is_none() && prof_job {
        ctx.w64(WCTX_PROF).set(1);
    }
    // Wake/spawn remaining deque backlog only after `PoolRunFrame` and `rt_prof_job_enter` are
    // live, so a guard-free trap during spawn still unwinds `job.live` and frees `heap_env`.
    if !page.is_none() && wake_backlog && pool_need_wake_after_seqcst(page) {
        os::fence(rt::sync::Ordering::SeqCst);
        pool_wake_or_spawn_on(page, job.tag, top);
    }
    // Slot 0 defers `pool_p_retake` while polling a boxed task (`cell != 0`) in `pool_wait`;
    // reclaim its token here if it actually executes a job (before user code).
    if me == 0 && !page.is_none() {
        pool_p_retake(page, 0);
    }
    let mut trap: u8 = if san && !worker_try_enter_cap(arena_cap) {
        TRAP_ARENA_OUT_OF_MEMORY
    } else {
        // SAFETY: the code came from `os::parts` together with an environment of this kind, and the environment is there until the call returns.
        unsafe { os::job_run(job.code, at) };
        tls_take_job_trap()
    };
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
    if heap_env != 0 {
        // Clear heap ownership before freeing while `frame_a` stays linked, so a guard-free trap
        // under `BLOOD_RT_GUARD=1` neither double-frees `heap_env` nor strands `job.live`.
        frame_a.w64(RUN_FRAME_HEAP_ENV).set(0);
        if !ctx.is_none() {
            ctx.w64(WCTX_HEAP).set(0);
        }
        let ft: u8 = os::rt_try_free(heap_env);
        if ft != 0 && trap == 0 {
            trap = ft;
            if !ctx.is_none() {
                ctx.w64(WCTX_TRAP).set(ft as u64);
            }
        }
    }
    if !ctx.is_none() {
        ctx.w64(WCTX_FRAME).set(0);
    }
    os::tls_set(TLS_POOL_ROOT_TAG, prev_tag);
    os::tls_set(TLS_POOL_RUN_HEAD, prev_frame);
    let _ = std::hint::black_box::<u64>(frame_a.addr());
    if prof_job {
        os::rt_prof_flush_thread(false);
        os::rt_prof_job_leave();
        if !ctx.is_none() {
            ctx.w64(WCTX_PROF).set(0);
        }
    }
    pool_stat_completed_inc(page, me);
    if trap != 0 {
        let _ = os::not_translated("scope_meta_publish_trap_chain");
        if !ctx.is_none() {
            ctx.w64(WCTX_LIVE).set(0);
            ctx.w64(WCTX_TRAP).set(0);
        }
        let prev: u64 = os::not_translated("live_done_trap");
        if !page.is_none() {
            pool_done_wake(page, prev);
        }
    } else {
        if !ctx.is_none() {
            ctx.w64(WCTX_LIVE).set(0);
        }
        pool_done_at_cell(page, job.live, job_cell);
    }
}

/// Runs a job refused by [[pool_fork]] directly on the calling thread using its borrowed packet
/// `(code, env, pay)` with zero heap allocation (`heap_env = 0`, `slot = POOL_SLOTS`). Links a
/// [[PoolRunFrame]] and runs through `JobSys.run` so a trap retires `live` (never leaving a
/// phantom `+1`) and records its trap code without freeing the caller's borrowed packet.
pub fn pool_run_inline(live: u64, code: u64, env: u64, pay: u64) {
    let at: u64 = if pay == 0 { 0 } else { env };
    let prev_frame: u64 = os::tls_get(TLS_POOL_RUN_HEAD);
    let prev_tag: u64 = os::tls_get(TLS_POOL_ROOT_TAG);
    let prev_cancel_cell: u64 = os::tls_get(TLS_CANCEL_CELL);
    let prev_cancel_hub: u64 = os::tls_get(TLS_CANCEL_HUB);
    let prev_pb: u64 = os::tls_get(TLS_PENDING_BOX);
    let prev_pd: u64 = os::tls_get(TLS_PENDING_DROP);
    let prev_job_id: u64 = job_id_word();
    let page: Page = {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) }
    };
    let frame = Words::new([
        prev_frame,
        os::rt_state_get(STATE_ACTIVE_SCOPE),
        page.addr(),
        POOL_MAX_SLOTS,
        HELP_DEPTH_MAX,
        0,
        prev_tag,
        live,
        0,
        os::tls_get(TLS_EXPORT_DEPTH),
        prev_job_id,
    ]);
    // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
    let frame_a: Frame = unsafe { Frame::of(&frame) };
    os::tls_set(TLS_POOL_RUN_HEAD, frame_a.addr());
    os::tls_set(TLS_PENDING_BOX, 0);
    os::tls_set(TLS_PENDING_DROP, 0);
    let (prev_mask, prev_cont) = os::interrupt_save_clear();
    let _ = os::job_id_enter(true);
    let prof_job: bool = os::rt_prof_job_enter();
    // SAFETY: the code came from `os::parts` together with an environment of this kind, and the environment is there until the call returns.
    unsafe { os::job_run(code, at) };
    let trap: u8 = tls_take_job_trap();
    os::tls_set(TLS_PENDING_BOX, prev_pb);
    os::tls_set(TLS_PENDING_DROP, prev_pd);
    os::tls_set(TLS_CANCEL_CELL, prev_cancel_cell);
    os::tls_set(TLS_CANCEL_HUB, prev_cancel_hub);
    os::interrupt_restore(prev_mask, prev_cont);
    os::job_id_restore(prev_job_id);
    os::tls_set(TLS_POOL_ROOT_TAG, prev_tag);
    os::tls_set(TLS_POOL_RUN_HEAD, prev_frame);
    let _ = std::hint::black_box::<u64>(frame_a.addr());
    if prof_job {
        os::rt_prof_flush_thread(false);
        os::rt_prof_job_leave();
    }
    let done_page: Page = if !page.is_none() {
        page
    } else {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) }
    };
    if trap != 0 {
        os::not_translated("pool_done_trap_at");
    } else {
        pool_done_at(done_page, live);
    }
}

/// Whether a wait is over: the outcome box at `cell` marked done or interrupted, (no box) fewer
/// than `cap` children counted on `live`, or a child of `live` recorded a caught trap under
/// `RtMode.Library`.
pub(crate) fn pool_waited(live: u64, cell: u64, cap: u64) -> bool {
    if cell != 0 {
        // SAFETY: the record is on a list of the table of scopes, whose lock this thread holds, or it is the word of a task that the caller joins.
        if (unsafe { Word::at(cell) }
            .r64()
            .load(rt::sync::Ordering::Acquire)
            & TASK_BOX_TERMINAL_MASK)
            != 0
        {
            return true;
        }
        live != 0 && live_trap_code(live) != 0
    } else {
        // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
        let v: u64 = unsafe { Word::at(live) }
            .r64()
            .load(rt::sync::Ordering::Acquire);
        (v & LIVE_COUNT) < cap || (v & LIVE_TRAP_MASK) != 0
    }
}

/// Lets an off-pool waiter (`me == POOL_SLOTS`) steal or interior-claim a matching `(live, cell)`
/// job from active worker deques so batch migration from the injector cannot strand a cross-layer
/// exact joiner or non-recoverable scope waiter.
pub(crate) fn pool_ext_help_deques_on(page: Page, live: u64, cell: u64) -> bool {
    let active: u64 = pool_active_slots(page);
    let limit: u64 = if active > POOL_MAX_SLOTS {
        POOL_MAX_SLOTS
    } else {
        active
    };
    'find_132: {
        for v in 0u64..limit {
            let dv: Dq = page_deque_at(page, v);
            if pool_steal_from_matching_on(
                page,
                POOL_MAX_SLOTS,
                dv,
                live,
                cell,
                HELP_DEPTH_MAX,
                0,
                false,
            ) || pool_claim_interior_from(
                page,
                POOL_MAX_SLOTS,
                dv,
                live,
                cell,
                HELP_DEPTH_MAX,
                0,
                false,
            ) {
                break 'find_132 true;
            }
        }
        false
    }
}

/// Runs jobs until the wait [[pool_waited]] names is over: only direct jobs matching `live` (and
/// when `cell != 0`, only that joined boxed task, never a same-scope sibling) across local,
/// injector, and peer deques (skipping peer deque tops/interiors when [[pool_recoverable_wait]]
/// holds with `cell == 0`). It never widens to unrelated queued jobs, even once
/// [[pool_carriers_full]] holds, so a wait cannot run an unrelated job inline that contends for a
/// `Mutex`, `Semaphore` permit, or other resource held by the caller. Out of work, it pauses
/// briefly in user space, gives its runnable token to a carrier
/// ([[pool_p_handoff]]), then parks on its own futex wake word, tagged on the live word so the child
/// whose end it waits for wakes it, and takes its token back when it wakes. A thread with no slot
/// runs matching injected jobs ([[pool_inj_run_on]]) or steals/claims matching peer-deque jobs
/// ([[pool_ext_help_deques_on]]), then parks off-pool. Slot 0 holds a token
/// while it helps and gives it back once the wait is over ([[pool_slot0_release]]), before
/// [[pool_wait_check_trap]] may re-trap into an enclosing `@export`.
pub fn pool_wait(live: u64, cell: u64, cap: u64) {
    pool_wait_with(live, cell, cap, WaitHelp::OwnOnly);
}

pub(crate) fn pool_wait_with(live: u64, cell: u64, cap: u64, help: WaitHelp) {
    if pool_waited(live, cell, cap) {
        pool_slot0_release();
        os::pool_wait_check_trap(live, cell);
        return;
    }
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let mut page: Page =
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) };
    let running: bool = !page.is_none()
        && page.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire) == POOL_RUNNING;
    let me: u64 = if running {
        pool_slot_on(page)
    } else {
        POOL_MAX_SLOTS
    };
    if page.is_none() {
        // SAFETY: both names are for the same words, and the second record is not larger.
        page = unsafe { Page::at(pool_at(0).addr()) };
    }
    // A detached worker that enters a wait without owning a top-level job (its `top` claim has
    // already been released, or it was woken straight into a wait) must not look idle/free to
    // [[pool_need_spawn_on]] while it sits on a scope: mark it `DQ_WAITING` for the whole wait and
    // restore `DQ_IDLE` explicitly before `pool_wait_check_trap` (which may `_longjmp` past `defer`).
    let my_dq: Dq = if me < POOL_MAX_SLOTS {
        page_deque_at(page, me)
    } else {
        Dq::NONE
    };
    let marked_waiting: bool = me > 0
        && me < POOL_MAX_SLOTS
        && my_dq.w64(DQ_BUSY).load(rt::sync::Ordering::Acquire) == DQ_IDLE;
    if marked_waiting {
        my_dq
            .w64(DQ_BUSY)
            .store(DQ_WAITING, rt::sync::Ordering::Release);
    }
    {
        let (mut spins, mut woken_ext): (u64, bool) = (0, false);
        loop {
            if pool_waited(live, cell, cap) {
                if woken_ext && me < POOL_MAX_SLOTS {
                    pool_forward_wake_on(page, me);
                }
                if me == 0 {
                    pool_slot0_give_on(page);
                }
                break;
            }
            // A thread back from a raw [[pool_block_hint]] park holds no token until it takes one here.
            // Slot 0 joining a specific boxed task (`cell != 0`) outside a nested pool job defers
            // `pool_p_retake` until it actually executes work (in `pool_run_on_exec`), so a FIFO join
            // loop polling an already-running sibling does not bump `POOL_P_MASK_OFF` above `target`
            // and evict active carriers. Host code resumed after such a join remains uncounted in
            // `POOL_P_MASK_OFF` until its next `pool_fork`, scope wait, or `pool_run_on_exec`.
            let defer_s0: bool =
                me == 0 && cell != 0 && pool_ld(page.word(POOL_SLOT0_ACTIVE_OFF)) == 0;
            if me < POOL_MAX_SLOTS && !defer_s0 {
                pool_p_retake(page, me);
            }
            if me < POOL_MAX_SLOTS {
                // For a boxed-task join (`cell != 0`), search on entry (`spins == 0`) and once more
                // right before releasing `P` and parking (`spins >= SPIN_SCANS`), since
                // `pool_park_inner_on` checks only `pool_waited`. Skipping intermediate full-deque
                // rescans avoids cache-line churn while the owning carrier runs the job; waking from
                // a park restarts at `spins == 0`.
                if (cell == 0 || spins == 0 || spins >= SPIN_SCANS)
                    && pool_help_on(page, me, false, live, cell, help)
                {
                    {
                        spins = 0;
                        continue;
                    };
                }
            } else if pool_inj_run_on(page, live, cell, 0, POOL_MAX_SLOTS, 0, false)
                || (live != 0
                    && (cell != 0 || !pool_recoverable_wait(live))
                    && pool_ext_help_deques_on(page, live, cell))
            {
                {
                    spins = 0;
                    continue;
                };
            }
            let s0_holds: bool = !defer_s0 || (!page.is_none() && pool_slot_holds_p(page, 0));
            if s0_holds
                && spins < SPIN_SCANS
                && pool_ld(page.word(POOL_SPIN_SUPPRESS_OFF)) == 0
                && !pool_p_over(page)
            {
                pool_spin_pause(spins);
                {
                    spins = spins + 1;
                    continue;
                };
            }
            let gave = me < POOL_MAX_SLOTS && pool_p_release_on(page, me);
            let ext: bool = if me < POOL_MAX_SLOTS {
                pool_park_on(page, me, live, cell, cap, help)
            } else {
                let _ = pool_park_ext_on(page, POOL_MAX_SLOTS, live, cell, cap, help);
                false
            };
            if gave && !defer_s0 {
                pool_p_retake(page, me);
            }
            {
                (spins, woken_ext) = (0, woken_ext || ext);
                continue;
            };
        }
    }
    if marked_waiting {
        my_dq
            .w64(DQ_BUSY)
            .store(DQ_IDLE, rt::sync::Ordering::Release);
    }
    os::pool_wait_check_trap(live, cell);
}

/// Hard scan ceiling before a fork waiting for a place parks (one `spin_loop_hint` per
/// `pool_waited` poll), paired with [[PLACE_SPIN_NS]] so the spin stays bounded even when the
/// monotonic clock is coarse or returns zero.
pub(crate) const PLACE_SPIN_SCANS: u64 = if cfg!(loom) { 0 } else { 1280 };

/// Monotonic spin budget before a fork waiting for a place parks (sampled every 32 hints after the
/// first 32 so sub-microsecond hits skip the clock read), keeping the window near 10 us across
/// varying x86-64 `pause` and arm64 `isb` latencies without holding a token for a millisecond.
pub(crate) const PLACE_SPIN_NS: u64 = 10_000;

/// The first and the longest park of a fork waiting for a place. Each doubles the one before.
pub(crate) const PLACE_FIRST_SLICE_NS: u64 = 1_000_000;

pub(crate) const PLACE_SLICE_NS: u64 = 50_000_000;

/// Waits, for a fork past `max_concurrency = cap`, until fewer than `cap` children are counted on
/// `live` or one trapped. Only the scope's owner may call it. Unlike [[pool_wait]] it runs no job
/// meanwhile, since the places other children free would stay empty until that job ends, and the job
/// may wait for a child the owner has yet to fork. It lends its token to a carrier ([[park_point]]).
///
/// Once no further carrier can start ([[pool_carriers_full]]) it falls back to the helping wait
/// ([[pool_wait_with]] with `.WidenWhenFull`) and may run other queued jobs (including nested
/// descendant scopes), since queued jobs may have nobody else to run them. When `cap == 1`, it
/// always enters that helping wait (every child must end before the next fork) and widens to
/// unrelated queued jobs only once [[pool_carriers_full]] holds.
pub fn pool_wait_place(live: u64, cap: u64) {
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let page: Page =
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) };
    if cap > 1
        && !page.is_none()
        && page.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire) == POOL_RUNNING
        && pool_block_for_place_on(page, live, cap)
    {
        pool_slot0_release();
        os::pool_wait_check_trap(live, 0);
    } else {
        pool_wait_with(live, 0, cap, WaitHelp::WidenWhenFull);
    }
}

/// [[pool_wait_place]]'s wait without running a job. Answers whether it is over; if not, no further
/// carrier can start on `page`.
///
/// The next child to end wakes the owner ([[live_done]]): the count it parks on comes from the same
/// access that sets [[LIVE_PLACE_BIT]], so a child that ends later sees that bit, and one that ended
/// before is not in the count. A trap published before its child ends and a pool that fills up
/// meanwhile wake nobody here; the owner sees them after a slice.
pub(crate) fn pool_block_for_place_on(page: Page, live: u64, cap: u64) -> bool {
    // Looking keeps this thread's token, so only while no queued job could use it.
    let looks: bool = pool_ld(page.word(POOL_SPIN_SUPPRESS_OFF)) == 0
        && !pool_carriers_full(page)
        && (pool_p_free(page) > 0 || !pool_any_work_on(page));
    if looks {
        let mut start_ns: u64 = 0;
        for spins in 0..PLACE_SPIN_SCANS {
            if pool_waited(live, 0, cap) {
                return true;
            }
            if spins != 0 && (spins & 31) == 0 {
                if pool_ld(page.word(POOL_SPIN_SUPPRESS_OFF)) != 0 {
                    break;
                }
                if (spins & 127) == 0 && pool_carriers_full(page) {
                    break;
                }
                let now = os::monotonic_ns();
                if start_ns == 0 {
                    start_ns = now;
                } else if now.saturating_sub(start_ns) >= PLACE_SPIN_NS {
                    break;
                }
            }
            os::spin_loop_hint();
        }
    }
    {
        let mut slice: u64 = PLACE_FIRST_SLICE_NS;
        loop {
            if pool_waited(live, 0, cap) {
                break true;
            }
            if pool_carriers_full(page) {
                break false;
            }
            // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
            let v: u64 = unsafe { Word::at(live) }
                .r64()
                .fetch_or(LIVE_PLACE_BIT, rt::sync::Ordering::SeqCst);
            let count: u64 = v & LIVE_COUNT;
            if count >= cap && (v & LIVE_TRAP_MASK) == 0 {
                // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
                park_point(
                    &LowerHalf(unsafe { Word::at(live) }.r64()),
                    count as u32,
                    Some(slice),
                    0,
                );
            }
            // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
            let _ = pool_mark_bit(unsafe { Word::at(live) }, 32, false);
            {
                slice = if slice < PLACE_SLICE_NS / 2 {
                    slice * 2
                } else {
                    PLACE_SLICE_NS
                };
                continue;
            };
        }
    }
}

/// Slot 0 gives back the token it took at a fork: between a join and its next fork the host
/// thread runs as itself, so one that returns to its host or exits strands no token.
#[inline]
pub(crate) fn pool_slot0_release() {
    // Only the thread owning slot 0 can hold slot 0's token, and `pool_slot_remember` records
    // `slot + 1 == 1` when slot 0 is claimed. Workers and off-pool threads bail out on one TLS
    // read instead of touching page state, active-slot mask, and the tid table.
    if os::tls_get(TLS_POOL_SLOT_HINT) != 1 {
        return;
    }
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let page: Page =
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) };
    if page.is_none() || page.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire) != POOL_RUNNING
    {
        return;
    }
    // Once running (ordered by the `POOL_STATE_OFF` Acquire load above), only slot 0 writes
    // `POOL_SLOT0_ACTIVE_OFF` and bit 0 of `POOL_P_MASK_OFF`, so `Relaxed` reads see our own writes
    // via coherence; a thread with a stale hint exits at `pool_slot_peek` anyway.
    if page
        .w64(POOL_SLOT0_ACTIVE_OFF)
        .load(rt::sync::Ordering::Relaxed)
        != 0
    {
        return;
    }
    if (page.w64(POOL_P_MASK_OFF).load(rt::sync::Ordering::Relaxed) & 1) == 0 {
        return;
    }
    if pool_slot_peek(page) == 0 {
        pool_slot0_give_on(page);
    }
}

/// Slot 0 gives its token back unless it is still running a pool job (a join nested in one).
pub(crate) fn pool_slot0_give_on(page: Page) {
    if page
        .w64(POOL_SLOT0_ACTIVE_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0
    {
        return;
    }
    let _ = pool_p_release_on(page, 0);
}

/// What a pool thread is about to block on ([[enter_blocking]]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    /// A park until a channel, flag, token or timer is ready ([[park_point]]).
    Readiness,
    /// A contended `Mutex`: its holder may need a queued job to run before it lets go.
    ContendedMutex,
    /// A blocking host wait (`poll`, `kevent`, an IOCP port, a signal wait).
    Syscall,
}

/// The token [[enter_blocking]] answers and [[exit_blocking]] consumes: the full 64-bit identity of
/// the pool page that issued it (`POOL_PAGE_GEN_OFF`, drawn once per page from the process-wide
/// `ROOT_UNIQUE_ID` counter), the issuing slot plus one (`0` = no token), and the slot's full 64-bit
/// blocking generation at issue time, always odd (`DQ_BLK_GEN` is odd exactly while a block is
/// outstanding). Plain words: `Copy`, zero allocation.
#[derive(Clone, Copy, Debug)]
pub struct BlockToken {
    pub page_id: u64,
    pub slot: u64,
    pub gen_: u64,
}

/// The empty token: [[exit_blocking]] ignores it. Non-blocking callers (a zero timeout) pass it.
#[inline]
pub fn block_token_none() -> BlockToken {
    BlockToken {
        page_id: 0,
        slot: 0,
        gen_: 0,
    }
}

/// Tag bit on `BlockToken.slot` for an outermost [[enter_blocking]] interval started while this
/// slot held no runnable token (e.g. deferred slot-0 wait): [[exit_blocking]] still retires the
/// odd `DQ_BLK_GEN` guard back to even without calling [[pool_p_retake]].
pub(crate) const BLK_TOKEN_PASSIVE_BIT: u64 = 0x8000_0000_0000_0000;

/// Whether `tok` carries a runnable token to take back ([[exit_blocking]] may still reject it).
#[inline]
pub fn block_token_held(tok: BlockToken) -> bool {
    tok.slot != 0 && (tok.slot & BLK_TOKEN_PASSIVE_BIT) == 0
}

/// The full 64-bit identity of `page` stamped by [[pool_start]] (its address on a synthetic test
/// page that never ran [[pool_start]]), so [[exit_blocking]] rejects tokens from a replaced or
/// remapped pool page.
#[inline]
pub(crate) fn pool_page_id_on(page: Page) -> u64 {
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let pg: Page = unsafe {
        Page::at(
            page.w64(POOL_PAGE_GEN_OFF)
                .load(rt::sync::Ordering::Acquire),
        )
    };
    if !pg.is_none() {
        pg.addr()
    } else {
        page.addr()
    }
}

/// Retires any outstanding blocking interval on deque `d`: advances `DQ_BLK_GEN` to the next even
/// (inactive) value strictly above the current one, so every token issued before is rejected.
#[inline]
pub(crate) fn blk_gen_invalidate(d: Dq) {
    let bg: u64 = d.w64(DQ_BLK_GEN).load(rt::sync::Ordering::Acquire);
    d.w64(DQ_BLK_GEN)
        .store((bg | 1).wrapping_add(1), rt::sync::Ordering::SeqCst);
}

/// Called by a pool thread just before it blocks outside [[pool_wait]]: returns the [[BlockToken]]
/// [[exit_blocking]] takes, through the indirect [[POOL_HOOK_OFF]] entry installed by [[pool_page]].
/// Answers [[block_token_none]] outside a running pool (`ROOT_POOL_PAGE == 0`), under the VM
/// (`std.perf.steps() != 0`), on WASM, and when the hook slot is not installed.
/// `RT_PROCESS_BOUNDARIES` treats this frame as VM-pure so pure tests stay on VM fibers, and the
/// indirect hook keeps single-threaded binaries from pulling in the pool closure. Non-blocking
/// callers skip it.
pub fn enter_blocking(kind: BlockKind) -> BlockToken {
    if os::steps() != 0 {
        return block_token_none();
    }
    let out = Words::new([0, 0, 0]);
    // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
    let out_a = unsafe { Env::of(&out) };
    let tok = enter_blocking_into(kind, out_a);
    let _ = std::hint::black_box::<u64>(out_a.addr());
    tok
}

/// Native-only shared body of [[enter_blocking]] writing `(page_id, slot, gen)` directly into the
/// caller-pinned 24-byte [[BlockTokenOut]]-shaped buffer at `out_a` so unwind-tracked callers
/// (such as [[thread_join]]) can settle an issued token if a trap fires after `PoolHookCall.call`
/// records `gen`. Callers must exclude Wasm and the BIR VM (`std.perf.steps() != 0`) first;
/// [[enter_blocking]] runs that guard ahead of `block_token_out_addr` so the VM skips `atomic_addr`
/// and does not expose a heap cell per call.
pub(crate) fn enter_blocking_into(kind: BlockKind, out_a: Env) -> BlockToken {
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let page: Page =
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) };
    if page.is_none() {
        return block_token_none();
    }
    let fp = page.w64(POOL_HOOK_OFF).load(rt::sync::Ordering::Acquire);
    if fp == 0 {
        return block_token_none();
    }
    let kind_u: u64 = match kind {
        BlockKind::Readiness => 0,
        BlockKind::ContendedMutex => 1,
        BlockKind::Syscall => 2,
    };
    let _ = pool_hook_entry(POOL_HOOK_ENTER, page, kind_u, out_a.addr(), 0);
    let page_id = out_a.w64(0).get();
    let slot = out_a.w64(8).get();
    let gen_ = out_a.w64(16).get();
    BlockToken {
        page_id,
        slot,
        gen_,
    }
}

/// [[enter_blocking]]'s in-pool body on `page`: every kind gives its runnable token back so a
/// carrier runs queued work meanwhile ([[pool_block_hint]]). A few loads and no syscall;
/// [[block_token_none]] for a thread with no slot and for a slot that holds no runnable token.
/// Issuing a token moves the slot's `DQ_BLK_GEN` from even (inactive) to odd (active); a stale odd
/// generation left by an abandoned interval advances by two so it stays active under a fresh value.
pub(crate) fn enter_blocking_impl(page: Page, kind: BlockKind) -> BlockToken {
    if page.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire) != POOL_RUNNING
        || (page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire) < 2
            && page
                .w64(POOL_BASE_CAP_OFF)
                .load(rt::sync::Ordering::Acquire)
                < 2)
    {
        // No token to give back, but a deferred blocking worker may be due ([[pool_block_hint]]).
        if pool_blocking_retry_slice_ns_on(page) != 0 {
            pool_block_hint();
        }
        return block_token_none();
    }
    let _ = kind;
    let me = pool_slot_peek(page);
    if me >= POOL_MAX_SLOTS {
        // Must go through [[pool_block_hint]] (the closed-bundle VM purity barrier) so pure tests stay on VM fibers.
        pool_block_hint();
        return block_token_none();
    }
    let d = page_deque_at(page, me);
    let bg = d.w64(DQ_BLK_GEN).load(rt::sync::Ordering::Acquire);
    // Publish odd `DQ_BLK_GEN` (`SeqCst`) before giving `P` (returning a passive token when `P`
    // was already unheld so [[exit_blocking]] retires `DQ_BLK_GEN` without calling [[pool_p_retake]]).
    // A nested call while `DQ_BLK_GEN` is already odd and `P` is unheld preserves the outer token.
    let (opened, gen_): (bool, u64) = if (bg & 1) == 0 {
        let next = u64_add_wrap(bg, 1);
        d.w64(DQ_BLK_GEN).store(next, rt::sync::Ordering::SeqCst);
        (true, next)
    } else if pool_slot_holds_p_seqcst(page, me) {
        let next = u64_add_wrap(bg, 2);
        d.w64(DQ_BLK_GEN).store(next, rt::sync::Ordering::SeqCst);
        (true, next)
    } else {
        (false, 0)
    };
    let held = opened && pool_slot_holds_p_seqcst(page, me);
    let page_id = pool_page_id_on(page);
    // Must stay behind [[pool_block_hint]] (closed-bundle VM-purity barrier in closed_bundle.blood).
    pool_block_hint();
    if held {
        BlockToken {
            page_id,
            slot: me + 1,
            gen_,
        }
    } else if opened {
        BlockToken {
            page_id,
            slot: (me + 1) | BLK_TOKEN_PASSIVE_BIT,
            gen_,
        }
    } else {
        block_token_none()
    }
}

/// Indirect dispatch target installed at `POOL_HOOK_OFF` by [[pool_page]]. Decouples
/// [[enter_blocking]], [[exit_blocking]], and dedicated-thread exit from `PoolTasks` reachability
/// in binaries that never map a pool page; emitted bare (no `setjmp` or export frame) by
/// `compiler/llvm/unit/export.blood`.
pub fn pool_hook_entry(op: u64, page: Page, a: u64, b: u64, c: u64) -> u64 {
    if page.is_none() {
        return 0;
    }
    if op == POOL_HOOK_ENTER {
        if b == 0 {
            return 0;
        }
        let kind: BlockKind = match a {
            0 => BlockKind::Readiness,
            1 => BlockKind::ContendedMutex,
            _ => BlockKind::Syscall,
        };
        let tok: BlockToken = enter_blocking_impl(page, kind);
        // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
        unsafe { Word::at(b) }.r64().set(tok.page_id);
        // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
        unsafe { Word::at(b.wrapping_add(8)) }.r64().set(tok.slot);
        // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
        unsafe { Word::at(b.wrapping_add(16)) }.r64().set(tok.gen_);
    } else if op == POOL_HOOK_EXIT {
        exit_blocking_impl(
            page,
            BlockToken {
                page_id: a,
                slot: b,
                gen_: c,
            },
        );
    } else if op == POOL_HOOK_THREAD_EXIT {
        pool_slot0_release();
        pool_worker_scrub_tid(page, os::pool_tid());
    }
    0
}

/// Takes back the runnable token [[enter_blocking]] gave, without waiting for one: a carrier sheds
/// the excess at its next job boundary. Rejects an empty or malformed token before touching
/// `ROOT_POOL_PAGE` (so `block_token_none()` never maps a page and an
/// `enter_blocking -> pool_page -> exit_blocking` straddle returns at once), then dispatches
/// `POOL_HOOK_EXIT` through the [[POOL_HOOK_OFF]] entry installed by [[pool_page]]. No-op when
/// `ROOT_POOL_PAGE == 0`, under the VM (`std.perf.steps() != 0`), on WASM, or with no hook.
pub fn exit_blocking(tok: BlockToken) {
    let raw_slot: u64 = tok.slot & (BLK_TOKEN_PASSIVE_BIT ^ 0xFFFF_FFFF_FFFF_FFFF);
    if raw_slot == 0 || raw_slot > POOL_MAX_SLOTS || (tok.gen_ & 1) == 0 {
        return;
    }
    if os::steps() != 0 {
        return;
    }
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let page: Page =
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) };
    if page.is_none() {
        return;
    }
    let fp: u64 = page.w64(POOL_HOOK_OFF).load(rt::sync::Ordering::Acquire);
    if fp == 0 {
        return;
    }
    let _ = pool_hook_entry(POOL_HOOK_EXIT, page, tok.page_id, tok.slot, tok.gen_);
}

/// [[exit_blocking]]'s in-pool body on `page`. Validates the slot, running pool state, full 64-bit
/// page identity, non-dead status, calling-thread ownership ([[pool_slot_peek]]), that the slot's
/// blocking interval is still outstanding (odd `DQ_BLK_GEN`) and that the token's full 64-bit
/// generation equals it, then retires the interval (odd to even) before retaking. An inactive slot
/// rejects every token, including a forged future generation, so no phantom token is ever taken.
pub(crate) fn exit_blocking_impl(page: Page, tok: BlockToken) {
    let passive: bool = (tok.slot & BLK_TOKEN_PASSIVE_BIT) != 0;
    let raw_slot: u64 = tok.slot & (BLK_TOKEN_PASSIVE_BIT ^ 0xFFFF_FFFF_FFFF_FFFF);
    if raw_slot == 0 || raw_slot > POOL_MAX_SLOTS || (tok.gen_ & 1) == 0 {
        return;
    }
    let me: u64 = raw_slot.wrapping_sub(1);
    if page.is_none() || page.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire) != POOL_RUNNING
    {
        return;
    }
    if pool_page_id_on(page) != tok.page_id {
        return;
    }
    if pool_slot_dead(page, me) {
        return;
    }
    if pool_slot_peek(page) != me {
        return;
    }
    let d: Dq = page_deque_at(page, me);
    let bg: u64 = d.w64(DQ_BLK_GEN).load(rt::sync::Ordering::Acquire);
    if (bg & 1) == 0 || bg != tok.gen_ {
        return;
    }
    d.w64(DQ_BLK_GEN)
        .store(u64_add_wrap(bg, 1), rt::sync::Ordering::SeqCst);
    if !passive {
        pool_p_retake(page, me);
    }
}

/// Native cooperative yield for [[std.tasks.PoolTasks.yield_now]]: no-op (zero page map, zero
/// syscall) when no pool is running, no peer work is queued, or a runnable token is already free.
/// Otherwise releases `P`, yields the OS thread slice, and retakes `P`.
pub fn pool_yield_now() {
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let page: Page =
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) };
    if page.is_none() || page.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire) != POOL_RUNNING
    {
        return;
    }
    let me: u64 = pool_slot_peek(page);
    if me >= POOL_MAX_SLOTS {
        return;
    }
    if !pool_any_work_on(page) {
        return;
    }
    if pool_p_over(page) {
        os::yield_now();
        return;
    }
    if pool_p_free(page) > 0 {
        return;
    }
    let gave: bool = pool_p_release_on(page, me);
    os::yield_now();
    if gave {
        pool_p_retake(page, me);
    }
}

/// The park every blocking `std` wait goes through: [[enter_blocking]] `.Readiness`, then parks
/// while `*addr == expect` (at most `timeout_ns` when given). A zero timeout (`.Some(0)`) returns
/// immediately without handing off the runnable token or reading the clock. When `timeout_ns` is a
/// positive `.Some(ns)`, `min_last_now` floors the initial `WaitBudget` watermark (matching
/// [[park_u32_timeout]]) so a backward clock step or catch-up jump after a prior stall cannot end
/// the inner wait before an outer caller's watermark; `std.u64.MAX` pins pure sleep-only
/// accounting, and `min_last_now` is ignored when `timeout_ns` is `.None` or `.Some(0)`. Each wait
/// step is clamped to [[pool_host_wait_slice_ns]] (re-queried every step: bounded whenever no
/// rescue thread is confirmed running) and re-runs [[pool_block_hint]] on timeout so the pool
/// cannot strand. Under the VM's fibers it is a plain fiber park.
#[cfg(not(loom))]
pub fn park_point(addr: &impl Futex, expect: u32, timeout_ns: Option<u64>, min_last_now: u64) {
    if matches!(timeout_ns, Some(0)) {
        return;
    }
    // A finite wait's monotonic deadline starts before the handoff, so a slow handoff counts
    // against it. An untimed or sleep-only (`std.u64.MAX`) wait skips `park_point`'s own clock
    // reads (nested `park_u32_timeout` may still sample `monotonic_ns()`, including on pool-sliced
    // `.None` waits, though `std.u64.MAX` disables clock-based charging).
    let start = if matches!(timeout_ns, Some(_)) && min_last_now != u64::MAX {
        os::monotonic_ns()
    } else {
        0
    };
    let tok = enter_blocking(BlockKind::Readiness);
    match timeout_ns {
        None => loop {
            let slice = pool_host_wait_slice_ns();
            if slice == 0 {
                os::park(addr, expect);
                break;
            }
            park_u32_timeout(addr, expect, slice, 0);
            if addr.load(rt::sync::Ordering::Acquire) != expect {
                break;
            }
            pool_block_hint();
        },
        Some(ns) => {
            // Seed `WaitBudget` with `wait_budget_start` (matching `park_u32_timeout_since`), so
            // handoff, delays between slices, and slices cut short by spurious wakes neither extend
            // nor shorten the wait while the clock advances, and `min_last_now` prevents a backward
            // step or catch-up jump from ending the wait before an outer caller's watermark. When
            // the clock fails, stalls, or steps backward, each completed slice is charged once and
            // `last_now` stays monotonic (pinned to `std.u64.MAX` for sleep-only accounting when
            // `min_last_now == std.u64.MAX` or both `start` and `min_last_now` are `0`). Passing
            // `next_budget.last_now` to `park_u32_timeout` keeps the inner wait on the same floor.
            {
                let (mut budget, mut last_step): (WaitBudget, u64) =
                    (wait_budget_start(ns, start, min_last_now), 0);
                loop {
                    // Query the slice, then measure, then park: what is left is never stale by the
                    // handoff or the slice query, and an expired deadline never parks again.
                    let s = pool_host_wait_slice_ns();
                    let now = if budget.last_now == u64::MAX {
                        0
                    } else {
                        os::monotonic_ns()
                    };
                    let (next_budget, step) = park_point_next_step(budget, now, last_step, s);
                    if step == 0 {
                        break;
                    }
                    park_u32_timeout(addr, expect, step, next_budget.last_now);
                    if addr.load(rt::sync::Ordering::Acquire) != expect {
                        break;
                    }
                    if s != 0 {
                        pool_block_hint();
                    }
                    if next_budget.last_now == u64::MAX && step == next_budget.rem {
                        break;
                    }
                    {
                        (budget, last_step) = (next_budget, step);
                        continue;
                    };
                }
            }
        }
    }
    exit_blocking(tok);
}

/// A deferred `std.rt.OffPoolTasks` spawn on `page` (a worker that failed to start or died before taking
/// its job, or one owed to a job queued behind busy workers) whose retry is due and that room now
/// allows, started by a thread about to wait while no rescue thread runs: nothing else would start
/// it, and the waiting thread may be the one its job must reach (a channel receive).
pub(crate) fn pool_blocking_retry_from_waiter(page: Page) {
    if pool_rescue_alive(page) {
        return;
    }
    if blocking_spawn_due(page)
        && shared_budget_room_on(page) != 0
        && !unwind_self_holds(
            page.word(BLK_LOCK_OFF),
            page.word(BLK_OWNER_OFF),
            os::pool_tid(),
        )
    {
        blocking_wake_capacity_at(page);
    }
}

/// Waits for a native `PoolTasks` or `std.rt.OffPoolTasks` task on its spawning scheduler and unlinks
/// its tracked outcome box node when `TLS_EXPORT_DEPTH != 0`. Untagged (`0`) ids (native inline
/// `DeterministicTasks` or custom layers) return immediately without dereferencing `task_id`;
/// a zero address or unknown non-zero scheduler tag traps fail-closed.
#[inline]
pub fn task_native_join(task_id: u64, cell: u64) {
    let tag: u64 = task_id & TASK_ID_SCHED_MASK;
    if tag == 0 {
        return;
    }
    let live: u64 = task_id & TASK_ID_ADDR_MASK;
    if live == 0 {
        os::trap(TRAP_REQUIRES_VIOLATION, 0);
        return;
    }
    if tag == TASK_ID_SCHED_POOL {
        pool_wait(live, cell, 1);
    } else if tag == TASK_ID_SCHED_BLOCKING {
        blocking_wait(live, cell, 1);
    } else {
        os::trap(TRAP_REQUIRES_VIOLATION, 0);
        return;
    }
    if cell != 0 && os::task_tls_read(TLS_EXPORT_DEPTH) != 0 {
        scope_box_unlink(live, cell);
    }
}

/// The handoff half of [[enter_blocking]], run before any park outside [[pool_wait]]: an in-pool
/// thread gives its runnable token back and wakes or try-spawns a carrier for any queued work
/// ([[pool_p_handoff]]); an off-pool caller wakes or try-spawns when the injector holds live work
/// (or a spawn-retry/deferred handoff is pending). Strictly wake/try-spawn-only (never executes
/// jobs inline or waits on the spawn lock). Also serves as the closed-bundle VM purity barrier
/// for [[task_native_join]] when `std.tasks` posts a pending tagged id in
/// [[TLS_NATIVE_JOIN_LIVE]] (cleared before waiting) and for native poll requests posted in
/// [[TLS_POLL_CANCEL_WAKE]] by deterministic cancellation or a mixed wait.
/// Outside a running pool with no pending request
/// it only starts a due deferred `std.rt.OffPoolTasks` worker ([[pool_blocking_retry_from_waiter]]); it
/// never maps the pool page, so WASM and the VM skip it.
pub fn pool_block_hint() {
    let join_req: u64 = os::task_tls_read(TLS_NATIVE_JOIN_LIVE);
    if join_req != 0 {
        let join_cell: u64 = os::task_tls_read(TLS_NATIVE_JOIN_CELL);
        os::task_tls_write(TLS_NATIVE_JOIN_LIVE, 0);
        os::task_tls_write(TLS_NATIVE_JOIN_CELL, 0);
        task_native_join(join_req, join_cell);
        return;
    }
    // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
    let poll_wake: Word = unsafe { Word::at(os::task_tls_read(TLS_POLL_CANCEL_WAKE)) };
    if !poll_wake.is_none() {
        os::task_tls_write(TLS_POLL_CANCEL_WAKE, 0);
        os::poll_wake_dispatch(poll_wake.addr());
        return;
    }
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let page: Page =
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) };
    if page.is_none() {
        return;
    }
    if page.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire) != POOL_RUNNING
        || (page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire) < 2
            && page
                .w64(POOL_BASE_CAP_OFF)
                .load(rt::sync::Ordering::Acquire)
                < 2)
    {
        // No carrier and no rescue thread serve this page (only `std.rt.OffPoolTasks` may have run on
        // it): the waiting thread starts a deferred blocking worker itself once it is due.
        pool_blocking_retry_from_waiter(page);
        return;
    }
    // A thread about to wait while no rescue thread runs retries starting one first, so the wait
    // can stay indefinite ([[pool_host_wait_slice_ns]]); failing that, its wait is sliced.
    if !pool_rescue_alive(page) {
        pool_rescue_try_start(page);
        if pool_retired_count_on(page) != 0 {
            let _ = pool_reap_retired(page);
        }
        pool_blocking_retry_from_waiter(page);
    }
    let me: u64 = pool_slot_peek(page);
    if me >= POOL_MAX_SLOTS {
        if pool_spawn_may_recover(page)
            || page
                .w32(POOL_HANDOFF_PENDING_OFF)
                .load(rt::sync::Ordering::Acquire)
                != 0
            || (!pool_rescue_alive(page)
                && page
                    .w32(POOL_RESCUE_NEEDED_OFF)
                    .load(rt::sync::Ordering::Acquire)
                    != 0)
        {
            pool_p_handoff(page);
            return;
        }
        if !pool_inj_has_work_on(page) {
            return;
        }
        os::fence(rt::sync::Ordering::SeqCst);
        pool_wake_or_spawn_on(page, current_root_tag(page), true);
        return;
    }
    let _ = pool_p_give(page, me);
    pool_p_handoff(page);
}

/// This thread's pool slot like [[pool_slot]], but read-only: it never claims slot 0, so a lock or
/// park on a thread outside the pool cannot enlist it. `POOL_SLOTS` when it has none.
pub(crate) fn pool_slot_peek(page: Page) -> u64 {
    if (os::tls_get(TLS_FLAGS) & BLK_WORKER_BIT) != 0 {
        return POOL_MAX_SLOTS;
    }
    let me: u64 = os::pool_tid();
    let raw_active: u64 = pool_active_slots(page);
    let active: u64 = if raw_active > POOL_MAX_SLOTS {
        POOL_MAX_SLOTS
    } else {
        raw_active
    };
    let hint: u64 = os::tls_get(TLS_POOL_SLOT_HINT);
    if hint != 0 && os::tls_get(TLS_POOL_SLOT_PAGE) == page.addr() {
        let cached: u64 = hint.wrapping_sub(1);
        if cached < active && pool_ld(page_tid_at(page, cached)) == me {
            return cached;
        }
    }
    'find_139: {
        for slot in 0u64..active {
            if pool_ld(page_tid_at(page, slot)) == me {
                break 'find_139 slot;
            }
        }
        POOL_MAX_SLOTS
    }
}

/// Parks slot `me` on `page` on its wake word until something wakes it. With `live` (a waiter's), it first
/// tags the live word (preserving `LIVE_TRAP_MASK` and `LIVE_META_BIT`), or parks via [[pool_park_ext_on]]
/// when another slot already holds `live`'s tag; without (an idle worker), only new work wakes it. Every
/// condition is checked again after the marks and `SeqCst` Dekker fence are up, so a wake that lands
/// before the park is never lost. Returns `true` when a non-deep parked slot's `POOL_PARKED_OFF` bit
/// was cleared externally.
pub(crate) fn pool_park_on(
    page: Page,
    me: u64,
    live: u64,
    cell: u64,
    cap: u64,
    help: WaitHelp,
) -> bool {
    pool_park_inner_on(page, me, live, cell, cap, 0, help).0
}

/// [[pool_park_on]] for at most `idle_ns` (`0`: until woken). Returns
/// `(woken_ext, did_park, seq_changed)` so [[pool_park_idle_on]] only treats an un-woken, timed-out
/// sleep whose wake sequence stayed unchanged as an idle timeout.
pub(crate) fn pool_park_inner_on(
    page: Page,
    me: u64,
    live: u64,
    cell: u64,
    cap: u64,
    idle_ns: u64,
    help: WaitHelp,
) -> (bool, bool, bool) {
    let d: Dq = page_deque_at(page, me);
    let wake: Word = d.word(DQ_WAKE);
    let seq: u32 = wake.r32().load(rt::sync::Ordering::SeqCst);
    let tag: u64 = (me + 1) << LIVE_TAG_SHIFT;
    let keep_mask: u64 = LIVE_TAG_MASK ^ 0xFFFF_FFFF_FFFF_FFFF;
    if live != 0 {
        let state: u8 = loop {
            // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
            let v: u64 = unsafe { Word::at(live) }
                .r64()
                .load(rt::sync::Ordering::SeqCst);
            if pool_waited(live, cell, cap) {
                break 0;
            }
            let cur_tag: u64 = v & LIVE_TAG_MASK;
            if cur_tag != 0 && cur_tag != tag {
                break 2;
            }
            // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
            let (_, won): (u64, bool) = unsafe { Word::at(live) }.r64().compare_exchange(
                v,
                (v & keep_mask) | tag,
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::Relaxed,
            );
            if won {
                break 1;
            }
        };
        if state == 0 {
            return (false, false, false);
        }
        if state == 2 {
            return (
                pool_park_ext_on(page, me, live, cell, cap, help),
                true,
                false,
            );
        }
    }
    let deep = pool_wait_local(page, d, live, cell, help);
    let park_word: Word = if deep {
        page_mask_word_at(page, POOL_DEEP_PARKED_OFF, CH_DEEP_PARKED_OFF, me >> 6u64)
    } else {
        page_mask_word_at(page, POOL_PARKED_OFF, CH_PARKED_OFF, me >> 6u64)
    };
    let park_bit: u64 = me & 63;
    if live != 0 {
        pool_wait_meta_set(d, live, cell, cap);
    }
    if !park_word.is_none() {
        let _ = pool_mark_bit(park_word, park_bit, true);
    }
    os::fence(rt::sync::Ordering::SeqCst);
    if me > 0 && pool_slot_holds_p_seqcst(page, me) {
        let _ = pool_p_release_on(page, me);
    }
    let over: bool = live != 0 && pool_waited(live, cell, cap);
    let work: bool =
        pool_runnable_on(page, me, d, live, cell, deep) && (live != 0 || pool_p_free(page) != 0);
    // The last carrier slot filled after a widening waiter chose a deep park: it may widen now.
    let widened = deep && !pool_wait_local(page, d, live, cell, help);
    let did_park: bool = !over && !work && !widened;
    if did_park {
        let rns: u64 = if live != 0 {
            pool_wait_slice_ns_on(page)
        } else {
            0
        };
        let wait_ns: u64 = if idle_ns != 0 && (rns == 0 || idle_ns < rns) {
            idle_ns
        } else {
            rns
        };
        if wait_ns == 0 {
            os::park(wake.r32(), seq);
        } else {
            park_u32_timeout(wake.r32(), seq, wait_ns, 0);
        }
    }
    let cleared_self: bool = if !park_word.is_none() {
        pool_mark_bit(park_word, park_bit, false)
    } else {
        true
    };
    pool_unwind_note_wake(page);
    let seq_changed: bool = wake.r32().load(rt::sync::Ordering::SeqCst) != seq;
    if live != 0 {
        pool_wait_meta_clear(d);
        loop {
            // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
            let v: u64 = unsafe { Word::at(live) }
                .r64()
                .load(rt::sync::Ordering::SeqCst);
            if (v & LIVE_TAG_MASK) != tag {
                break;
            }
            // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
            let (_, won): (u64, bool) = unsafe { Word::at(live) }.r64().compare_exchange(
                v,
                v & keep_mask,
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::Relaxed,
            );
            if won {
                break;
            }
        }
    }
    (!deep && !cleared_self, did_park, seq_changed)
}

/// The open-scope list `std.rt.scope_unwind` walks before a trap unwinds into a C host: `node` is
/// a scope's `{ prev, cancel cell, live cell or tagged hub }`. A recoverable export
/// links each owned hub before publication; the first fork also links the live counter.
pub fn pool_scope_link(node: BlkNode, cancel: u64, live: u64) {
    if false {
        os::not_translated("scope_unwind");
    }
    node.w64(8).set(cancel);
    node.w64(16).set(live);
    node.w64(0).set(os::rt_state_get(STATE_ACTIVE_SCOPE));
    os::rt_state_set(STATE_ACTIVE_SCOPE, node.addr());
}

/// Unlinks `node` from `STATE_ACTIVE_SCOPE` (fast path when `head == node`; in-place predecessor
/// splice when an inner node remained linked) and puts its `prev` word back to
/// [[SCOPE_NODE_UNLINKED]], so [[scope_unlink_linked]] is idempotent and `std.tasks` can prove a
/// scope's exit unlinked it without skipping intermediate nodes. Traps fail-closed on a corrupt or
/// cyclic active-scope chain rather than marking an unspliced node unlinked.
pub(crate) const SCOPE_CHAIN_MAX_STEPS: u64 = 1_048_576;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScopeUnlink {
    Done,
    MissingNode,
    CorruptChain,
}

/// The `prev` word a scope's node holds until its first fork links it, and again once it is popped.
pub const SCOPE_NODE_UNLINKED: u64 = 0xFFFF_FFFF_FFFF_FFFF;

/// Bit 0 of a linked node's live address (always 8-byte aligned) marks a `std.rt.OffPoolTasks` scope: its
/// children run on blocking threads, so `@__blood_scope_unwind` also cancels its queued blocking
/// jobs and waits for every blocking thread to go idle, not only the pool's.
pub const SCOPE_BLOCKING_BIT: u64 = 1;

/// An owned cancellation hub, not a live counter. Linked even for serial work so
/// the export's saved scope head is also the exact token restoration boundary.
pub const SCOPE_HUB_BIT: u64 = 2;

/// Whether `my_tid` already owns `(lock_a, owner_a)` from a critical section interrupted by a trap on this thread.
#[inline]
pub(crate) fn unwind_self_holds(lock_a: Word, owner_a: Word, my_tid: u64) -> bool {
    my_tid != 0
        && lock_a.r32().load(rt::sync::Ordering::Acquire) != 0
        && owner_a.r64().load(rt::sync::Ordering::Acquire) == my_tid
}

/// Non-blocking try-lock for panic unwind: returns `false` when this thread already owns the lock
/// (trap inside the critical section; avoids self-deadlock) or another thread holds it.
pub(crate) fn unwind_try_lock(lock_a: Word, owner_a: Word, my_tid: u64) -> bool {
    if owner_a.r64().load(rt::sync::Ordering::Acquire) == my_tid {
        return false;
    }
    mutex_try_lock_at(lock_a.r32(), owner_a.r64())
}

/// Whether any pool deque or the off-pool injector ring currently holds queued work.
pub(crate) fn unwind_queues_have_work(page: Page, width: u64) -> bool {
    'find_143: {
        for k in 0u64..width {
            let d: Dq = page_deque_at(page, k);
            let t: u64 = d.w64(DQ_TOP).load(rt::sync::Ordering::Acquire);
            let b: u64 = d.w64(DQ_BOTTOM).load(rt::sync::Ordering::Acquire);
            if t < b {
                break 'find_143 true;
            }
        }
        pool_inj_has_work_on(page)
    }
}

/// Wakes every parked live detached worker below `width` (excluding `skip_slot`) across all
/// chunks (both `DQ_WAKE` and tag-collided `INJ_WAIT_WAKE_OFF`).
pub(crate) fn unwind_wake_all_any(page: Page, width: u64, skip_slot: u64) -> bool {
    let lim: u64 = width.min(pool_alloc_slots(page));
    let nchunks: u64 = pool_chunk_count(page);
    let mut woke_any: bool = false;
    for ci in 0u64..nchunks {
        let want0: u64 = pool_chunk_skip_mask(ci, pool_chunk_detached_mask(ci, lim), skip_slot);
        if want0 == 0 {
            continue;
        }
        let pk_ptr: Word = page_mask_word_at(page, POOL_PARKED_OFF, CH_PARKED_OFF, ci);
        if pk_ptr.is_none() {
            continue;
        }
        let dead: u64 = page_mask_word_at(page, POOL_DEAD_OFF, CH_DEAD_OFF, ci)
            .r64()
            .load(rt::sync::Ordering::Acquire);
        let want: u64 = want0 & (dead ^ 0xFFFF_FFFF_FFFF_FFFF);
        let base: u64 = ci << 6u64;
        {
            let mut rem: u64 = want;
            loop {
                if rem == 0 {
                    break;
                }
                let bit_i: u64 = rem.trailing_zeros() as u64;
                let bit: u64 = 1u64.wrapping_shl(bit_i as u32);
                loop {
                    let pm: u64 = pk_ptr.r64().load(rt::sync::Ordering::SeqCst);
                    if (pm & bit) == 0 {
                        break;
                    }
                    let (_, won): (u64, bool) = pk_ptr.r64().compare_exchange(
                        pm,
                        pm ^ bit,
                        rt::sync::Ordering::SeqCst,
                        rt::sync::Ordering::Relaxed,
                    );
                    if won {
                        let w: Word = page_deque_at(page, base.wrapping_add(bit_i)).word(DQ_WAKE);
                        let _ = w.r32().fetch_add(1, rt::sync::Ordering::SeqCst);
                        pool_unwind_note_wake(page);
                        os::wake_one(w.r32());
                        woke_any = true;
                        break;
                    }
                }
                {
                    rem = rem & rem.wrapping_sub(1);
                    continue;
                };
            }
        }
    }
    let iw: Word = page.word(INJ_WAIT_WAKE_OFF);
    let _ = iw.r32().fetch_add(1, rt::sync::Ordering::SeqCst);
    pool_unwind_note_wake(page);
    os::wake_all(iw.r32());
    woke_any
}

pub(crate) fn unwind_has_parked_detached(page: Page, width: u64, skip_slot: u64) -> bool {
    let lim: u64 = width.min(pool_alloc_slots(page));
    let nchunks: u64 = pool_chunk_count(page);
    for ci in 0u64..nchunks {
        let want0: u64 = pool_chunk_skip_mask(ci, pool_chunk_detached_mask(ci, lim), skip_slot);
        if want0 == 0 {
            continue;
        }
        let pk_ptr: Word = page_mask_word_at(page, POOL_PARKED_OFF, CH_PARKED_OFF, ci);
        if pk_ptr.is_none() {
            continue;
        }
        let dead: u64 = page_mask_word_at(page, POOL_DEAD_OFF, CH_DEAD_OFF, ci)
            .r64()
            .load(rt::sync::Ordering::Acquire);
        let want: u64 = want0 & (dead ^ 0xFFFF_FFFF_FFFF_FFFF);
        if (pk_ptr.r64().load(rt::sync::Ordering::SeqCst) & want) != 0 {
            return true;
        }
    }
    false
}

/// Wakes already-parked live detached carriers (excluding `skip_slot`) via [[unwind_wake_all_any]],
/// without allocating, locking, or spawning. Returns whether at least one carrier was woken.
pub(crate) fn unwind_wake_parked_detached(page: Page, skip_slot: u64) -> bool {
    if page.is_none() {
        return false;
    }
    if page.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire) != POOL_RUNNING {
        return false;
    }
    let width: u64 = pool_active_slots(page);
    if width <= 1 || width > POOL_MAX_SLOTS {
        return false;
    }
    if unwind_has_parked_detached(page, width, skip_slot) {
        return unwind_wake_all_any(page, width, skip_slot);
    }
    false
}

/// Lock-free count of live (non-tombstone) jobs in `page`'s injector ring. Writers under
/// `INJ_LOCK_OFF` store `INJ_TOMBSTONES_OFF` (`Release`) strictly before advancing `INJ_HEAD_OFF`
/// or lowering `INJ_TAIL_OFF`; bounded re-reads guard against racing updates and fall back to the
/// raw `t - h` span (never undercounting a live job).
pub(crate) fn pool_inj_live_count_on(page: Page) -> u64 {
    for _ in 0u64..4 {
        let h: u64 = page.w64(INJ_HEAD_OFF).load(rt::sync::Ordering::Acquire);
        let t: u64 = page.w64(INJ_TAIL_OFF).load(rt::sync::Ordering::Acquire);
        if t <= h {
            return 0;
        }
        let tomb: u64 = page
            .w64(INJ_TOMBSTONES_OFF)
            .load(rt::sync::Ordering::Acquire);
        let h2: u64 = page.w64(INJ_HEAD_OFF).load(rt::sync::Ordering::Acquire);
        let t2: u64 = page.w64(INJ_TAIL_OFF).load(rt::sync::Ordering::Acquire);
        if h == h2 && t == t2 {
            return sub_sat_u64(t.wrapping_sub(h), tomb);
        }
    }
    let h: u64 = page.w64(INJ_HEAD_OFF).load(rt::sync::Ordering::Acquire);
    let t: u64 = page.w64(INJ_TAIL_OFF).load(rt::sync::Ordering::Acquire);
    sub_sat_u64(t, h)
}

/// Lock-free check whether `page`'s injector ring holds a live (non-tombstone) job.
#[inline]
pub(crate) fn pool_inj_has_work_on(page: Page) -> bool {
    pool_inj_live_count_on(page) != 0
}

/// Address of the fork stamps trailing `ring`, or `0` when it has none. Only an address right past
/// `ring` counts, so stamps left by a ring since replaced are never read or written.
#[inline]
pub(crate) fn pool_inj_stamps(page: Page, ring: Inj) -> InjStamps {
    // SAFETY: the word holds only the stamps behind the ring of the injector, or 0.
    let s: InjStamps = unsafe { InjStamps::at(pool_ld(page.word(INJ_STAMPS_OFF))) };
    if !ring.is_none() && s.addr() == ring.word((INJ_SLOTS << 6)).addr() {
        s
    } else {
        InjStamps::NONE
    }
}

/// Stamps ring position `idx` with a fresh non-zero sequence number, so the fork that queued its job
/// there finds that exact job again ([[pool_inj_take_exact_locked_on]]), and answers it (`0` on an
/// unstamped ring). Caller must hold `INJ_LOCK_OFF`.
#[inline]
pub(crate) fn pool_inj_stamp_write(page: Page, ring: Inj, idx: u64) -> u64 {
    let stamps: InjStamps = pool_inj_stamps(page, ring);
    if stamps.is_none() {
        return 0;
    }
    let n: u64 = pool_ld(page.word(INJ_SEQ_OFF)).wrapping_add(1);
    let seq: u64 = if n == 0 { 1 } else { n };
    pool_st(page.word(INJ_SEQ_OFF), seq);
    pool_st(stamps.word(((idx & INJ_MASK) << 3)), seq);
    seq
}

/// Clears the fork stamp of ring position `idx` (nothing when `stamps == 0`). Caller must hold
/// `INJ_LOCK_OFF`.
#[inline]
pub(crate) fn pool_inj_stamp_clear(stamps: InjStamps, idx: u64) {
    if !stamps.is_none() {
        pool_st(stamps.word(((idx & INJ_MASK) << 3)), 0);
    }
}

/// Compacts live (`JOB_CODE != 0`) entries in `page`'s injector ring tightly toward `INJ_HEAD_OFF`,
/// discarding internal tombstones and returning the new `INJ_TAIL_OFF`. Fork stamps move with their
/// entries, and `INJ_COMPACT_GEN_OFF` counts every compaction that moved the tail. Caller must hold
/// `INJ_LOCK_OFF`. Stores `INJ_TOMBSTONES_OFF = 0` (`Release`) strictly before lowering
/// `INJ_TAIL_OFF` (`Release`) so [[pool_inj_live_count_on]] never undercounts.
pub(crate) fn pool_inj_compact_locked(page: Page, ring: Inj) -> u64 {
    let h: u64 = pool_ld(page.word(INJ_HEAD_OFF));
    let t: u64 = pool_ld(page.word(INJ_TAIL_OFF));
    if pool_ld(page.word(INJ_TOMBSTONES_OFF)) == 0 {
        return t;
    }
    let stamps: InjStamps = pool_inj_stamps(page, ring);
    let mut dst: u64 = h;
    for i in h..t {
        let src: Slot = inj_slot(ring, i);
        if pool_ld(src.word(JOB_CODE)) != 0 {
            if dst != i {
                let out: Slot = inj_slot(ring, dst);
                for w in 0u64..8 {
                    let word: u64 = src.w64((w << 3)).load(rt::sync::Ordering::Relaxed);
                    out.w64((w << 3)).store(word, rt::sync::Ordering::Relaxed);
                }
                if !stamps.is_none() {
                    let src_st: Word = stamps.word(((i & INJ_MASK) << 3));
                    pool_st(stamps.word(((dst & INJ_MASK) << 3)), pool_ld(src_st));
                    pool_st(src_st, 0);
                }
                pool_st(src.word(JOB_CODE), 0);
            }
            dst = dst.wrapping_add(1);
        }
    }
    page.w64(INJ_TOMBSTONES_OFF)
        .store(0, rt::sync::Ordering::Release);
    if dst != t {
        pool_st(
            page.word(INJ_COMPACT_GEN_OFF),
            u64_add_wrap(pool_ld(page.word(INJ_COMPACT_GEN_OFF)), 1),
        );
        page.w64(INJ_TAIL_OFF)
            .store(dst, rt::sync::Ordering::Release);
    }
    dst
}

/// Pushes a job into the lazily allocated injector ring on `page` and wakes or spawns a pool
/// worker on demand. Compacts tombstones in place before rejecting at [[QUEUE_SOFT_CAP]] live
/// jobs; returns `false` (leaving `live` untouched) only when [[QUEUE_SOFT_CAP]] live jobs actually
/// wait or memory runs out. Takes `INJ_LOCK_OFF` via [[std.rt.mutex_lock_no_hint_at]] (no scheduler handoff)
/// and runs spill allocation and lazy ring allocation under [[rt_try_run]] firewalls so a trap
/// before `INJ_TAIL_OFF` publication unlocks `INJ_LOCK_OFF`, frees any unpublished buffers, takes
/// the job off `live` once, and re-raises.
pub(crate) fn pool_inject_with(
    page: Page,
    live: u64,
    code: u64,
    env: u64,
    pay: u64,
    tag: u32,
    alloc_hook: (u64, u64, u64),
    ring_hook: (u64, u64, u64),
    out_a: Env,
) -> bool {
    let spill: u64 = if pay > JOB_INLINE {
        let p: u64 = pool_alloc_spill_with(page, live, env, pay, alloc_hook, out_a);
        if p == 0 {
            return false;
        }
        p
    } else {
        0
    };
    let env0: u64 = if pay > JOB_INLINE {
        // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
        let f = unsafe { os::word_at(env, 0) };
        f
    } else {
        0
    };
    let lock_a: Word = page.word(INJ_LOCK_OFF);
    let owner_a: Word = page.word(INJ_OWNER_OFF);
    mutex_lock_no_hint_at(lock_a.r32(), owner_a.r64());
    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
    let mut ring: Inj = unsafe { Inj::at(pool_ld(page.word(INJ_RING_OFF))) };
    let mut dup_ring: Inj = Inj::NONE;
    if ring.is_none() {
        // No ring, no stamps: a new ring at a freed one's address must not inherit its stamps.
        pool_st(page.word(INJ_STAMPS_OFF), 0);
        // Release `INJ_LOCK_OFF` before entering `rt_try_run` so a trap cannot unwind under it.
        mutex_unlock_at(lock_a.r32(), owner_a.r64());
        let rc = Words::new([0, 0, 0, 0, 0]);
        // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
        let local_a: Env = unsafe { Env::of(&rc) };
        let rc_a: Env = if !out_a.is_none() { out_a } else { local_a };
        rc_a.w64(0).set(0);
        let mut rt: u8 = if ring_hook.0 != 0 {
            rt_try_run(ring_hook)
        } else {
            rt_try_run(os::parts(&mut || {
                // One block: the 64-byte job slots, then one fork-stamp word per slot.
                let inj_bytes: u64 = (INJ_SLOTS << 6) + (INJ_SLOTS << 3);
                let b: u64 = os::pool_ring_alloc(inj_bytes);
                rc_a.w64(0).set(b);
                // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped, or 0, and a ring that was published is never given back.
                pool_ring_zero_if_fallback(unsafe { Ring::at(b) }, inj_bytes);
            }))
        };
        // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
        let cand: Inj = unsafe { Inj::at(rc_a.w64(0).get()) };
        let _ = std::hint::black_box::<u64>(local_a.addr());
        if ring_hook.0 != 0 && rt == 0 && !cand.is_none() {
            rt = rt_try_run(os::parts(&mut || {
                for wi in 0u64..(INJ_SLOTS << 3) {
                    pool_st(cand.word((wi << 3)), 0);
                }
            }));
        }
        if rt != 0 || cand.is_none() {
            if !cand.is_none() {
                let from_hook: bool = ring_hook.0 != 0;
                let _ = rt_try_run(os::parts(&mut || {
                    if from_hook {
                        os::rt_host_free(cand.addr());
                    } else {
                        os::pool_ring_free(cand.addr(), (INJ_SLOTS << 6) + (INJ_SLOTS << 3));
                    }
                }));
            }
            if spill != 0 {
                let _ = os::rt_try_free(spill);
            }
            if rt != 0 {
                os::not_translated("pool_fork_abort_trap");
            }
            return false;
        }
        mutex_lock_no_hint_at(lock_a.r32(), owner_a.r64());
        // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
        ring = unsafe { Inj::at(pool_ld(page.word(INJ_RING_OFF))) };
        if ring.is_none() {
            pool_st(page.word(INJ_RING_OFF), cand.addr());
            pool_st(
                page.word(INJ_STAMPS_OFF),
                if ring_hook.0 == 0 {
                    u64_add_wrap(cand.addr(), INJ_SLOTS << 6)
                } else {
                    0
                },
            );
            ring = cand;
        } else {
            dup_ring = cand;
        }
    }
    let h: u64 = pool_ld(page.word(INJ_HEAD_OFF));
    let mut t: u64 = pool_ld(page.word(INJ_TAIL_OFF));
    if t - h >= INJ_SLOTS {
        t = pool_inj_compact_locked(page, ring);
        if t - h >= INJ_SLOTS {
            mutex_unlock_at(lock_a.r32(), owner_a.r64());
            if !dup_ring.is_none() {
                let from_hook: bool = ring_hook.0 != 0;
                let _ = rt_try_run(os::parts(&mut || {
                    if from_hook {
                        os::rt_host_free(dup_ring.addr());
                    } else {
                        os::pool_ring_free(dup_ring.addr(), (INJ_SLOTS << 6) + (INJ_SLOTS << 3));
                    }
                }));
            }
            if spill != 0 {
                let _ = os::rt_try_free(spill);
            }
            return false;
        }
    }
    let s: Slot = Slot::within(ring.part(((t & INJ_MASK) << 6), Slot::BYTES));
    if pay > JOB_INLINE {
        pool_st(s.word(JOB_ENV), spill);
        s.w64(JOB_ENV + 8).store(env0, rt::sync::Ordering::Relaxed);
    } else {
        // `INJ_LOCK_OFF` is held, so zero-filling all 5 inline words plus `rt_memcpy` is race-free
        // and keeps enqueue out of `i64` loads/stores (`pool_inj_take_on` still reads active
        // `s + JOB_ENV` words via `pool_read` as direct relaxed 8-byte atomic loads).
        for i in 0u64..5 {
            pool_st(s.word(JOB_ENV + (i << 3)), 0);
        }
        if pay > 0 {
            // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
            unsafe { os::copy(s.addr(), JOB_ENV, env, 0, pay) };
        }
    }
    let next_t: u64 = u64_add_wrap(t, 1);
    pool_st(s.word(JOB_CODE), code);
    pool_st(s.word(JOB_LIVE), live);
    pool_st(s.word(JOB_PAY), job_pack_pay(pay, tag));
    let my_seq: u64 = pool_inj_stamp_write(page, ring, t);
    let my_gen: u64 = pool_ld(page.word(INJ_COMPACT_GEN_OFF));
    page.w64(INJ_TAIL_OFF)
        .store(next_t, rt::sync::Ordering::Release);
    mutex_unlock_at(lock_a.r32(), owner_a.r64());
    if !dup_ring.is_none() {
        let from_hook: bool = ring_hook.0 != 0;
        let _ = rt_try_run(os::parts(&mut || {
            if from_hook {
                os::rt_host_free(dup_ring.addr());
            } else {
                os::pool_ring_free(dup_ring.addr(), (INJ_SLOTS << 6) + (INJ_SLOTS << 3));
            }
        }));
    }
    os::fence(rt::sync::Ordering::SeqCst);
    if page.addr() == os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire) {
        pool_wake_or_spawn_on(page, tag, false);
    }
    os::fence(rt::sync::Ordering::SeqCst);
    if !pool_ensure_first_worker_on(page) && live != 0 {
        pool_inj_drain_after_fork_on(page, live, t, my_gen, my_seq);
    }
    true
}

pub(crate) fn pool_inject_on(
    page: Page,
    live: u64,
    code: u64,
    env: u64,
    pay: u64,
    tag: u32,
) -> bool {
    let none: (u64, u64, u64) = (0, 0, 0);
    pool_inject_with(page, live, code, env, pay, tag, none, none, Env::NONE)
}

/// The injector slot for ring position `i`.
#[inline]
pub(crate) fn inj_slot(ring: Inj, i: u64) -> Slot {
    Slot::within(ring.part(((i & INJ_MASK) << 6), Slot::BYTES))
}

/// Settles `page`'s injector ring after a take tombstoned `added` entries of `h..t`: advances
/// `INJ_HEAD_OFF` past leading tombstones, updates `INJ_TOMBSTONES_OFF` strictly before advancing
/// `INJ_HEAD_OFF`, and compacts in place once tombstones reach half of the live span (`>= 64`).
/// Caller must hold `INJ_LOCK_OFF`.
pub(crate) fn pool_inj_finish_take_locked(page: Page, ring: Inj, h: u64, t: u64, added: u64) {
    let nh: u64 = {
        let mut i: u64 = h;
        loop {
            if i >= t || pool_ld(inj_slot(ring, i).word(JOB_CODE)) != 0 {
                break i;
            }
            {
                i = i + 1;
                continue;
            };
        }
    };
    let cleared: u64 = sub_sat_u64(nh, h);
    let old_tomb: u64 = pool_ld(page.word(INJ_TOMBSTONES_OFF));
    let new_tomb: u64 = if nh >= t {
        0
    } else {
        sub_sat_u64(old_tomb + added, cleared)
    };
    page.w64(INJ_TOMBSTONES_OFF)
        .store(new_tomb, rt::sync::Ordering::Release);
    if nh != h {
        page.w64(INJ_HEAD_OFF)
            .store(nh, rt::sync::Ordering::Release);
    }
    if new_tomb >= 64 && new_tomb * 2 >= sub_sat_u64(t, nh) {
        let _ = pool_inj_compact_locked(page, ring);
    }
}

/// Takes the oldest job off `page`'s injector ring matching `want` (when non-zero), `want_cell`
/// (when non-zero), and `want_tag` (when non-zero), then settles the ring
/// ([[pool_inj_finish_take_locked]]).
pub(crate) fn pool_inj_take_locked_on(
    page: Page,
    want: u64,
    want_cell: u64,
    want_tag: u32,
) -> PoolJob {
    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
    let ring: Inj = unsafe { Inj::at(pool_ld(page.word(INJ_RING_OFF))) };
    let h: u64 = pool_ld(page.word(INJ_HEAD_OFF));
    let t: u64 = pool_ld(page.word(INJ_TAIL_OFF));
    let none = PoolJob {
        code: 0,
        live: 0,
        pay: 0,
        tag: 0,
        e0: 0,
        e1: 0,
        e2: 0,
        e3: 0,
        e4: 0,
        migrated: false,
    };
    let job: PoolJob = if ring.is_none() {
        none
    } else {
        'find_155: {
            for i in h..t {
                let s: Slot = inj_slot(ring, i);
                let ok_live: bool = want == 0 || pool_ld(s.word(JOB_LIVE)) == want;
                let ok_tag: bool =
                    want_tag == 0 || job_pay_tag(pool_ld(s.word(JOB_PAY))) == want_tag;
                if pool_ld(s.word(JOB_CODE)) != 0
                    && ok_live
                    && ok_tag
                    && job_slot_has_cell(s, want_cell)
                {
                    let found: PoolJob = pool_read(s);
                    pool_st(s.word(JOB_CODE), 0);
                    pool_inj_stamp_clear(pool_inj_stamps(page, ring), i);
                    break 'find_155 found;
                }
            }
            none
        }
    };
    if !ring.is_none() {
        pool_inj_finish_take_locked(page, ring, h, t, if job.code != 0 { 1 } else { 0 });
    }
    job
}

/// Takes one matching job from `page`'s injector ring under `INJ_LOCK_OFF` via
/// [[std.rt.mutex_lock_no_hint_at]] (parks without handing off `P` on the short lock hold).
pub(crate) fn pool_inj_take_on(page: Page, want: u64, want_cell: u64, want_tag: u32) -> PoolJob {
    let lock_a: Word = page.word(INJ_LOCK_OFF);
    let owner_a: Word = page.word(INJ_OWNER_OFF);
    mutex_lock_no_hint_at(lock_a.r32(), owner_a.r64());
    let job: PoolJob = pool_inj_take_locked_on(page, want, want_cell, want_tag);
    mutex_unlock_at(lock_a.r32(), owner_a.r64());
    job
}

/// Whether ring position `i` holds an unstarted job counted on `live` under fork stamp `seq` (`0`:
/// any, on an unstamped ring). Caller must hold `INJ_LOCK_OFF`.
#[inline]
pub(crate) fn pool_inj_holds_fork(ring: Inj, stamps: Stamps, i: u64, live: u64, seq: u64) -> bool {
    let s: Slot = inj_slot(ring, i);
    pool_ld(s.word(JOB_CODE)) != 0
        && pool_ld(s.word(JOB_LIVE)) == live
        && (seq == 0 || pool_ld(stamps.word(((i & INJ_MASK) << 3))) == seq)
}

/// Takes the one job a fork queued at ring position `my_idx` under stamp `my_seq`, while
/// `INJ_COMPACT_GEN_OFF` read `my_gen`, or nothing once another thread took it. After a compaction
/// the stamp finds the job wherever it moved. An unstamped ring (`my_seq == 0`) then answers nothing,
/// so an older sibling is never taken in its place. Caller must hold `INJ_LOCK_OFF`.
pub(crate) fn pool_inj_take_exact_locked_on(
    page: Page,
    live: u64,
    my_idx: u64,
    my_gen: u64,
    my_seq: u64,
) -> PoolJob {
    let none = PoolJob {
        code: 0,
        live: 0,
        pay: 0,
        tag: 0,
        e0: 0,
        e1: 0,
        e2: 0,
        e3: 0,
        e4: 0,
        migrated: false,
    };
    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
    let ring: Inj = unsafe { Inj::at(pool_ld(page.word(INJ_RING_OFF))) };
    // SAFETY: both names are for the same words, and the second record is not larger.
    let stamps: Stamps = unsafe { Stamps::at(pool_inj_stamps(page, ring).addr()) };
    if ring.is_none() || (my_seq != 0 && stamps.is_none()) {
        return none;
    }
    let h: u64 = pool_ld(page.word(INJ_HEAD_OFF));
    let t: u64 = pool_ld(page.word(INJ_TAIL_OFF));
    let in_place: bool =
        pool_ld(page.word(INJ_COMPACT_GEN_OFF)) == my_gen && my_idx >= h && my_idx < t;
    let pos: u64 = if in_place && pool_inj_holds_fork(ring, stamps, my_idx, live, my_seq) {
        my_idx
    } else if my_seq == 0 {
        t
    } else {
        'find_157: {
            for i in h..t {
                if pool_inj_holds_fork(ring, stamps, i, live, my_seq) {
                    break 'find_157 i;
                }
            }
            t
        }
    };
    if pos == t {
        return none;
    }
    let s: Slot = inj_slot(ring, pos);
    let job: PoolJob = pool_read(s);
    pool_st(s.word(JOB_CODE), 0);
    // SAFETY: both names are for the same words, and the second record is not larger.
    pool_inj_stamp_clear(unsafe { InjStamps::at(stamps.addr()) }, pos);
    pool_inj_finish_take_locked(page, ring, h, t, 1);
    job
}

/// [[pool_inj_take_exact_locked_on]] under `INJ_LOCK_OFF` via [[std.rt.mutex_lock_no_hint_at]].
pub(crate) fn pool_inj_take_exact_on(
    page: Page,
    live: u64,
    my_idx: u64,
    my_gen: u64,
    my_seq: u64,
) -> PoolJob {
    let lock_a: Word = page.word(INJ_LOCK_OFF);
    let owner_a: Word = page.word(INJ_OWNER_OFF);
    mutex_lock_no_hint_at(lock_a.r32(), owner_a.r64());
    let job: PoolJob = pool_inj_take_exact_locked_on(page, live, my_idx, my_gen, my_seq);
    mutex_unlock_at(lock_a.r32(), owner_a.r64());
    job
}

/// Runs `live`'s injected jobs on the forking thread while no detached worker can start: first the
/// job this fork just queued ([[pool_inj_take_exact_on]]), the only one marked [[JOB_INLINE_BIT]],
/// then older siblings, oldest first.
pub(crate) fn pool_inj_drain_after_fork_on(
    page: Page,
    live: u64,
    my_idx: u64,
    my_gen: u64,
    my_seq: u64,
) {
    if pool_inj_has_work_on(page) && !pool_ensure_first_worker_on(page) {
        let prev_busy: u64 = pool_enter_claim_on(page, POOL_MAX_SLOTS, false);
        if prev_busy != CLAIM_DENIED {
            let job: PoolJob = pool_inj_take_exact_on(page, live, my_idx, my_gen, my_seq);
            if job.code != 0 {
                pool_exec_claimed_with_wake_on(
                    page,
                    POOL_MAX_SLOTS,
                    job,
                    HELP_DEPTH_MAX,
                    false,
                    false,
                    true,
                );
            }
            pool_leave_exec_on(page, POOL_MAX_SLOTS, prev_busy);
        }
    }
    while pool_inj_has_work_on(page) && !pool_ensure_first_worker_on(page) {
        if !pool_inj_run_on(page, live, 0, 0, POOL_MAX_SLOTS, HELP_DEPTH_MAX, false) {
            break;
        }
    }
}

/// Spills up to [[SPILL_BATCH_MAX]] oldest stamped jobs from a full local deque `d` together with
/// the newly forked job into the global injector under a single `INJ_LOCK_OFF` acquisition,
/// slashing lock traffic on large fork floods. Falls back to single-job [[pool_inject_on]] if the
/// injector lacks room or `d` is unstamped (never returning `false` without holding `INJ_LOCK_OFF`).
pub(crate) fn pool_spill_and_inject_on(
    page: Page,
    d: Dq,
    live: u64,
    code: u64,
    env: u64,
    pay: u64,
    tag: u32,
) -> bool {
    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped, or 0, and a ring that was published is never given back.
    let d_ring: Ring = unsafe { Ring::at(d.w64(DQ_RING).get()) };
    if d_ring.is_none() || d.w64(DQ_STAMPS).get() == 0 {
        return pool_inject_on(page, live, code, env, pay, tag);
    }
    let none_hook: (u64, u64, u64) = (0, 0, 0);
    let spill: u64 = if pay > JOB_INLINE {
        let p: u64 = pool_alloc_spill_with(page, live, env, pay, none_hook, Env::NONE);
        if p == 0 {
            return false;
        }
        p
    } else {
        0
    };
    let lock_a: Word = page.word(INJ_LOCK_OFF);
    let owner_a: Word = page.word(INJ_OWNER_OFF);
    mutex_lock_no_hint_at(lock_a.r32(), owner_a.r64());
    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
    let ring: Inj = unsafe { Inj::at(pool_ld(page.word(INJ_RING_OFF))) };
    if ring.is_none() {
        mutex_unlock_at(lock_a.r32(), owner_a.r64());
        if spill != 0 {
            let _ = os::rt_try_free(spill);
        }
        return pool_inject_on(page, live, code, env, pay, tag);
    }
    let mut ih: u64 = pool_ld(page.word(INJ_HEAD_OFF));
    let mut it: u64 = pool_ld(page.word(INJ_TAIL_OFF));
    if sub_sat_u64(INJ_SLOTS, sub_sat_u64(it, ih)) < SPILL_BATCH_MAX + 2 {
        it = pool_inj_compact_locked(page, ring);
        ih = pool_ld(page.word(INJ_HEAD_OFF));
        if sub_sat_u64(INJ_SLOTS, sub_sat_u64(it, ih)) < SPILL_BATCH_MAX + 2 {
            mutex_unlock_at(lock_a.r32(), owner_a.r64());
            if spill != 0 {
                let _ = os::rt_try_free(spill);
            }
            return pool_inject_on(page, live, code, env, pay, tag);
        }
    }
    let stamps: InjStamps = pool_inj_stamps(page, ring);
    let mut moved: u64 = 0;
    let mut saw_slot0: bool = tag == JOB_ROOT_SLOT0_TAG;
    for _i in 0u64..SPILL_BATCH_MAX {
        let t: u64 = d.w64(DQ_TOP).load(rt::sync::Ordering::Acquire);
        let b: u64 = pool_ld(d.word(DQ_BOTTOM));
        if sub_sat_u64(b, t) <= (RING_SLOTS >> 1) {
            break;
        }
        let s: Slot = Slot::within(d_ring.part(((t & RING_MASK) << 6), Slot::BYTES));
        let st_a: Word = dq_stamp_addr(d, t);
        let (job, st, jcell) = dq_read_stamped(s, st_a);
        if st == 0 || st == STAMP_WRITING {
            break;
        }
        let next_top: u64 = u64_add_wrap(t, 1);
        if (st & STAMP_CLAIMED) != 0 {
            if d.w64(DQ_TOP)
                .compare_exchange(
                    t,
                    next_top,
                    rt::sync::Ordering::SeqCst,
                    rt::sync::Ordering::Relaxed,
                )
                .1
            {
                dq_stamp_retire(st_a, st);
            }
            continue;
        }
        let mirror: u64 = if job.pay > JOB_INLINE { jcell } else { 0 };
        if !dq_claim_stamp(st_a, st) {
            break;
        }
        if d.w64(DQ_TOP)
            .compare_exchange(
                t,
                next_top,
                rt::sync::Ordering::SeqCst,
                rt::sync::Ordering::Relaxed,
            )
            .1
        {
            dq_stamp_retire(st_a, st | STAMP_CLAIMED);
        }
        if job.tag == JOB_ROOT_SLOT0_TAG {
            saw_slot0 = true;
        }
        pool_write_job_raw(inj_slot(ring, u64_add_wrap(it, moved)), job, mirror);
        pool_inj_stamp_clear(stamps, u64_add_wrap(it, moved));
        moved = moved + 1;
    }
    // Append the newly forked job directly at `it + moved` under the same `INJ_LOCK_OFF` hold.
    let at: u64 = u64_add_wrap(it, moved);
    let ns: Slot = inj_slot(ring, at);
    if pay > JOB_INLINE {
        ns.w64(JOB_ENV).store(spill, rt::sync::Ordering::Relaxed);
        // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
        let env0_f = unsafe { os::word_at(env, 0) };
        ns.w64(JOB_ENV + 8)
            .store(env0_f, rt::sync::Ordering::Relaxed);
        ns.w64(JOB_ENV + 16).store(0, rt::sync::Ordering::Relaxed);
        ns.w64(JOB_ENV + 24).store(0, rt::sync::Ordering::Relaxed);
        ns.w64(JOB_ENV + 32).store(0, rt::sync::Ordering::Relaxed);
    } else {
        for i in 0u64..5 {
            ns.w64(JOB_ENV + (i << 3))
                .store(0, rt::sync::Ordering::Relaxed);
        }
        if pay > 0 {
            // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
            unsafe { os::copy(ns.addr(), JOB_ENV, env, 0, pay) };
        }
    }
    pool_st(ns.word(JOB_CODE), code);
    pool_st(ns.word(JOB_LIVE), live);
    pool_st(ns.word(JOB_PAY), job_pack_pay(pay, tag));
    let my_seq: u64 = pool_inj_stamp_write(page, ring, at);
    let my_gen: u64 = pool_ld(page.word(INJ_COMPACT_GEN_OFF));
    page.w64(INJ_TAIL_OFF)
        .store(u64_add_wrap(at, 1), rt::sync::Ordering::Release);
    mutex_unlock_at(lock_a.r32(), owner_a.r64());
    pool_wake_migrated_on(page, saw_slot0);
    if page.addr() == os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire) {
        pool_wake_or_spawn_on(page, tag, false);
    }
    os::fence(rt::sync::Ordering::SeqCst);
    if !pool_ensure_first_worker_on(page) && live != 0 {
        pool_inj_drain_after_fork_on(page, live, at, my_gen, my_seq);
    }
    true
}

/// Appends one injector-migrated `PoolJob` into `me`'s stamped deque at `pos` (caller publishes
/// `DQ_BOTTOM` with `Release`), setting [[JOB_PAY_MIGRATED_BIT]] so [[pool_pop_run_on]] tracks
/// `job.live` in `page_exec_live_at` / `DQ_DEEP_EXEC`.
#[inline]
pub(crate) fn pool_append_local_migrated(
    d: Dq,
    ring: Inj,
    pos: u64,
    job: PoolJob,
    mirror_cell: u64,
) {
    let mj = PoolJob {
        code: job.code,
        live: job.live,
        pay: job.pay,
        tag: job.tag,
        migrated: true,
        e0: job.e0,
        e1: job.e1,
        e2: job.e2,
        e3: job.e3,
        e4: job.e4,
    };
    let st_a: Word = dq_stamp_addr(d, pos);
    let stamp: u64 = if !st_a.is_none() {
        let n: u64 = dq_next_push_seq(d);
        st_a.r64().store(STAMP_WRITING, rt::sync::Ordering::Relaxed);
        os::fence(rt::sync::Ordering::Release);
        n
    } else {
        0
    };
    pool_write_job_raw(
        Slot::within(ring.part(((pos & RING_MASK) << 6), Slot::BYTES)),
        mj,
        mirror_cell,
    );
    if !st_a.is_none() {
        st_a.r64().store(stamp, rt::sync::Ordering::Release);
    }
}

/// Takes one job to run plus up to [[INJ_BATCH_MAX]] extra jobs belonging to the exact same
/// non-meta scope (`first.live`) into an idle detached worker's empty stamped deque under one
/// `INJ_LOCK_OFF` hold (using [[std.rt.mutex_lock_no_hint_at]]). Stops immediately at empty
/// tombstones, scope boundaries (`s_live != first.live`), foreign tags, or `JOB_ROOT_SLOT0_TAG`
/// while slot 0 is in nested help or deep-parked, and calls [[pool_wake_migrated_on]] after publish.
pub(crate) fn pool_inj_take_batch_on(page: Page, want_tag: u32, me: u64) -> (PoolJob, u64) {
    let lock_a: Word = page.word(INJ_LOCK_OFF);
    let owner_a: Word = page.word(INJ_OWNER_OFF);
    mutex_lock_no_hint_at(lock_a.r32(), owner_a.r64());
    let first: PoolJob = pool_inj_take_locked_on(page, 0, 0, want_tag);
    let mut pushed: u64 = 0;
    let mut saw_slot0: bool = false;
    if first.code != 0
        && first.live != 0
        // SAFETY: the scope of this job keeps its word until its count is 0, and this job or this wait is part of that count.
        && (unsafe { Word::at(first.live) }
            .r64()
            .load(rt::sync::Ordering::Acquire)
            & LIVE_META_BIT)
            == 0
        && want_tag == 0
        && me > 0
        && me < POOL_MAX_SLOTS
    {
        let d: Dq = page_deque_at(page, me);
        // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped, or 0, and a ring that was published is never given back.
        let me_ring: Ring = unsafe { Ring::at(d.w64(DQ_RING).get()) };
        if !me_ring.is_none() && d.w64(DQ_STAMPS).get() != 0 {
            let me_b: u64 = pool_ld(d.word(DQ_BOTTOM));
            let me_t: u64 = d.w64(DQ_TOP).load(rt::sync::Ordering::Acquire);
            let me_used: u64 = sub_sat_u64(me_b, me_t);
            let me_space: u64 = sub_sat_u64(RING_SLOTS, me_used);
            let ih: u64 = pool_ld(page.word(INJ_HEAD_OFF));
            let it: u64 = pool_ld(page.word(INJ_TAIL_OFF));
            let tomb: u64 = pool_ld(page.word(INJ_TOMBSTONES_OFF));
            let avail: u64 = sub_sat_u64(sub_sat_u64(it, ih), tomb);
            if me_used == 0 && me_space >= 4 && avail >= 2 {
                let extra: u64 = ((avail + 1) >> 1).min((me_space - 1).min(INJ_BATCH_MAX));
                // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
                let iring: Inj = unsafe { Inj::at(pool_ld(page.word(INJ_RING_OFF))) };
                let istamps: InjStamps = pool_inj_stamps(page, iring);
                for _i in 0u64..extra {
                    let cur_h: u64 = pool_ld(page.word(INJ_HEAD_OFF));
                    let cur_t: u64 = pool_ld(page.word(INJ_TAIL_OFF));
                    if cur_h >= cur_t {
                        break;
                    }
                    let s: Slot = inj_slot(iring, cur_h);
                    let s_code: u64 = pool_ld(s.word(JOB_CODE));
                    let s_live: u64 = pool_ld(s.word(JOB_LIVE));
                    let s_tag: u32 = job_pay_tag(pool_ld(s.word(JOB_PAY)));
                    if s_code == 0
                        || s_live != first.live
                        || (s_tag != 0 && s_tag != JOB_ROOT_SLOT0_TAG)
                    {
                        break;
                    }
                    if s_tag == JOB_ROOT_SLOT0_TAG
                        && (pool_ld(page_deque_at(page, 0).word(DQ_HELP)) != 0
                            || (pool_ld(page.word(POOL_DEEP_PARKED_OFF)) & 1) != 0)
                    {
                        break;
                    }
                    let j: PoolJob = pool_read(s);
                    let mirror: u64 = if j.pay > JOB_INLINE {
                        os::pool_freeze_word_at(s.w64(JOB_ENV + 8))
                    } else {
                        0
                    };
                    pool_st(s.word(JOB_CODE), 0);
                    pool_inj_stamp_clear(istamps, cur_h);
                    let nh: u64 = u64_add_wrap(cur_h, 1);
                    if nh >= cur_t {
                        page.w64(INJ_TOMBSTONES_OFF)
                            .store(0, rt::sync::Ordering::Release);
                    }
                    page.w64(INJ_HEAD_OFF)
                        .store(nh, rt::sync::Ordering::Release);
                    if j.tag == JOB_ROOT_SLOT0_TAG {
                        saw_slot0 = true;
                    }
                    // SAFETY: both names are for the same words, and the second record is not larger.
                    pool_append_local_migrated(
                        d,
                        unsafe { Inj::at(me_ring.addr()) },
                        u64_add_wrap(me_b, pushed),
                        j,
                        mirror,
                    );
                    pushed = pushed + 1;
                }
                if pushed > 0 {
                    // Advance `INJ_HEAD_OFF` past any leading tombstones if migration stopped at one,
                    // preserving `pool_inj_take_locked_on`'s head-at-live invariant (tombstones first).
                    let h0: u64 = pool_ld(page.word(INJ_HEAD_OFF));
                    let t0: u64 = pool_ld(page.word(INJ_TAIL_OFF));
                    let nh: u64 = {
                        let mut i: u64 = h0;
                        loop {
                            if i >= t0 || pool_ld(inj_slot(iring, i).word(JOB_CODE)) != 0 {
                                break i;
                            }
                            {
                                i = u64_add_wrap(i, 1);
                                continue;
                            };
                        }
                    };
                    if nh != h0 {
                        let cleared: u64 = sub_sat_u64(nh, h0);
                        let new_tomb: u64 = if nh >= t0 {
                            0
                        } else {
                            sub_sat_u64(pool_ld(page.word(INJ_TOMBSTONES_OFF)), cleared)
                        };
                        page.w64(INJ_TOMBSTONES_OFF)
                            .store(new_tomb, rt::sync::Ordering::Release);
                        page.w64(INJ_HEAD_OFF)
                            .store(nh, rt::sync::Ordering::Release);
                    }
                    d.w64(DQ_BOTTOM)
                        .store(u64_add_wrap(me_b, pushed), rt::sync::Ordering::Release);
                }
            }
        }
    }
    mutex_unlock_at(lock_a.r32(), owner_a.r64());
    if pushed > 0 {
        pool_wake_migrated_on(page, saw_slot0);
    }
    (first, pushed)
}

/// Runs one injected job on `page` matching `want`, `want_cell`, and `want_tag` (each `0` = any).
/// A slot whose `IoSlot` has due I/O ([[pool_ioslot_should_yield_on]]) claims no unrelated job
/// (`want == 0`); a waiter's own scope's jobs (`want != 0`) and an off-pool waiter are never gated.
pub(crate) fn pool_inj_run_on(
    page: Page,
    want: u64,
    want_cell: u64,
    want_tag: u32,
    me: u64,
    depth: u64,
    top: bool,
) -> bool {
    if !pool_inj_has_work_on(page) {
        return false;
    }
    if want == 0 && pool_ioslot_should_yield_on(page, me) {
        return false;
    }
    let prev_busy: u64 = pool_enter_claim_on(page, me, top);
    if prev_busy == CLAIM_DENIED {
        return false;
    }
    let (job, pushed) =
        if top && want == 0 && want_cell == 0 && want_tag == 0 && me > 0 && me < POOL_MAX_SLOTS {
            pool_inj_take_batch_on(page, want_tag, me)
        } else {
            (pool_inj_take_on(page, want, want_cell, want_tag), 0)
        };
    if job.code != 0 {
        // Defer any `1 -> 0` or batch-fanout wake until `pool_run_on_exec` after `PoolRunFrame` is live.
        pool_exec_claimed_with_wake_on(page, me, job, depth, top, pushed > 0, false);
    }
    pool_leave_exec_on(page, me, prev_busy);
    job.code != 0
}

/// Whether `page`'s injector ring holds an untombstoned job matching `want`, `want_cell`, and
/// `want_tag` (each `0` = any).
pub(crate) fn pool_inj_holds_on(page: Page, want: u64, want_cell: u64, want_tag: u32) -> bool {
    if !pool_inj_has_work_on(page) {
        return false;
    }
    let lock_a: Word = page.word(INJ_LOCK_OFF);
    let owner_a: Word = page.word(INJ_OWNER_OFF);
    mutex_lock_no_hint_at(lock_a.r32(), owner_a.r64());
    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
    let ring: Inj = unsafe { Inj::at(pool_ld(page.word(INJ_RING_OFF))) };
    let t: u64 = pool_ld(page.word(INJ_TAIL_OFF));
    let found: bool = if ring.is_none() {
        false
    } else {
        'find_164: {
            for i in pool_ld(page.word(INJ_HEAD_OFF))..t {
                let s: Slot = inj_slot(ring, i);
                let ok_live: bool = want == 0 || pool_ld(s.word(JOB_LIVE)) == want;
                let ok_tag: bool =
                    want_tag == 0 || job_pay_tag(pool_ld(s.word(JOB_PAY))) == want_tag;
                if pool_ld(s.word(JOB_CODE)) != 0
                    && ok_live
                    && ok_tag
                    && job_slot_has_cell(s, want_cell)
                {
                    break 'find_164 true;
                }
            }
            false
        }
    };
    mutex_unlock_at(lock_a.r32(), owner_a.r64());
    found
}

/// Whether `page`'s injector ring holds an untombstoned job carrying root owner tag `want_tag`.
pub(crate) fn pool_inj_holds_tag_on(page: Page, want_tag: u32) -> bool {
    pool_inj_holds_on(page, 0, 0, want_tag)
}

/// Parks an off-pool waiter (`me >= POOL_SLOTS`) or tag-collided in-pool waiter (`me < POOL_SLOTS`)
/// on `page + INJ_WAIT_WAKE_OFF` until [[pool_done_at]], [[pool_wake_at]], or [[unwind_wake_all]] bumps
/// it. In-pool waiters mark their parked bit and check [[pool_any_work_on]] after the `SeqCst` fence
/// so deque work is never stranded on 2-slot or full-width pools. Returns `true` when a non-deep
/// in-pool waiter's `POOL_PARKED_OFF` bit was cleared externally.
pub(crate) fn pool_park_ext_on(
    page: Page,
    me: u64,
    live: u64,
    cell: u64,
    cap: u64,
    help: WaitHelp,
) -> bool {
    let in_pool: bool = me < POOL_MAX_SLOTS && pool_slot_chunk_ready(page, me);
    let d: Dq = if in_pool {
        page_deque_at(page, me)
    } else {
        Dq::NONE
    };
    let deep = in_pool && pool_wait_local(page, d, live, cell, help);
    let park_word: Word = if !in_pool {
        Word::NONE
    } else if deep {
        page_mask_word_at(page, POOL_DEEP_PARKED_OFF, CH_DEEP_PARKED_OFF, me >> 6u64)
    } else {
        page_mask_word_at(page, POOL_PARKED_OFF, CH_PARKED_OFF, me >> 6u64)
    };
    let park_bit: u64 = me & 63;
    let ext_w: Word = page.word(INJ_EXT_WAITERS_OFF);
    let wait_w: Word = page.word(INJ_WAIT_WAKE_OFF);
    let _ = ext_w.r32().fetch_add(1, rt::sync::Ordering::SeqCst);
    let seq: u32 = wait_w.r32().load(rt::sync::Ordering::SeqCst);
    if in_pool {
        if live != 0 {
            d.w64(DQ_WAIT_LIVE).store(live, rt::sync::Ordering::SeqCst);
        }
        if !park_word.is_none() {
            let _ = pool_mark_bit(park_word, park_bit, true);
        }
    }
    os::fence(rt::sync::Ordering::SeqCst);
    if in_pool && me > 0 && pool_slot_holds_p_seqcst(page, me) {
        let _ = pool_p_release_on(page, me);
    }
    let over: bool = pool_waited(live, cell, cap);
    let work: bool = if !in_pool {
        pool_inj_holds_on(page, live, cell, 0)
            || (live != 0
                && (cell != 0 || !pool_recoverable_wait(live))
                && (pool_deques_top_hold_on(page, live, cell, 0)
                    || pool_deques_interior_hold_on(page, live, cell, 0)))
    } else {
        pool_runnable_on(page, me, d, live, cell, deep)
    };
    let widened = deep && !pool_wait_local(page, d, live, cell, help);
    let mut sliced_ext: bool = false;
    if !over && !work && !widened {
        let rns: u64 = pool_wait_slice_ns_on(page);
        if rns == 0 {
            os::park(wait_w.r32(), seq);
        } else {
            park_u32_timeout(wait_w.r32(), seq, rns, 0);
            sliced_ext = !in_pool && wait_w.r32().load(rt::sync::Ordering::Acquire) == seq;
        }
    }
    let woken_ext: bool = if in_pool {
        let cleared_self: bool = if !park_word.is_none() {
            pool_mark_bit(park_word, park_bit, false)
        } else {
            true
        };
        pool_unwind_note_wake(page);
        if live != 0 {
            d.w64(DQ_WAIT_LIVE).store(0, rt::sync::Ordering::Release);
        }
        !deep && !cleared_self
    } else {
        false
    };
    let _ = ext_w
        .r32()
        .fetch_add(0xFFFF_FFFF, rt::sync::Ordering::SeqCst);
    if sliced_ext && !pool_waited(live, cell, cap) {
        pool_block_hint();
    }
    woken_ext
}

pub const ARENA_TAIL_BYTES: u64 = 64;

pub const BUF_CACHE_CLASSES: u64 = 15;

pub const BUF_CACHE_EXT_BYTES: u64 = 256;

pub const CACHE_NOCACHE_ON: u64 = 536870912;

pub const CACHE_PROF_LIVE_ON: u64 = 1u64 << 38u64;

pub const CACHE_SAN_ACTIVE: u64 = CACHE_SCRUB_ON | CACHE_NOCACHE_ON | CACHE_GUARD_ON;

pub const CACHE_SAN_INIT: u64 = 2147483648;

pub const ONCE_SPIN_BEFORE_PARK: u64 = 64;

pub(crate) const POOL_ENV_EINTR_MAX: u64 = 64;

pub const PROF_TLS_ACTIVE: u64 = 1u64 << 40;

pub const ROOT_CSTR_STATE: u64 = 192;

pub const ROOT_POOL_CPUS: u64 = 392;

pub const ROOT_POOL_LIMIT: u64 = 408;

pub const ROOT_POOL_PAGE: u64 = 384;

pub const ROOT_UNIQUE_ID: u64 = 416;

pub const SLAB_BYTES: u64 = 16384;

pub const SLAB_CUR: u64 = 0;

pub const SLAB_CURSOR_AT: u64 = SLAB_CELLS_AT + SLAB_ALL_CLASSES * 24;

pub const SLAB_FULL: u64 = 2;

pub const SLAB_KEEP_IDLE: u64 = 8;

pub const SLAB_KEEP_WORKER: u64 = 32;

pub const SLAB_LIMIT_AT: u64 = SLAB_CURSOR_AT + 8;

pub const SLAB_OWNER: u64 = 0;

pub const SLAB_REMOTE: u64 = 64;

pub const SLAB_SPENT_AT: u64 = SLAB_CURSOR_AT + 32;

pub const STATE_ACTIVE_SCOPE: u8 = 17;

pub const STATE_ARENA_BASE: u8 = 0;

pub const STATE_ARENA_CAP: u8 = 2;

pub const STATE_ARENA_DROPS: u8 = 3;

pub const STATE_ARENA_WM: u8 = 1;

pub const TLS_BUF_EXT: u64 = 24;

pub const TLS_BUF_HEAD_0: u64 = 8;

pub const TLS_BUF_HEAD_1: u64 = 16;

pub const TLS_CANCEL_CELL: u64 = 72;

pub const TLS_CANCEL_HUB: u64 = 80;

pub const TLS_FLAGS: u64 = 0;

pub(crate) const TLS_FLAG_EXT_512: u64 = 0x1_0000_0000;

pub const TLS_FLAG_PREEMPT_ACTIVE: u64 = 0x80_0000_0000;

pub(crate) const TLS_FLAG_UNWIND_LOCKS_MASK: u64 = 0x3C_0000_0000;

pub(crate) const TLS_FLAG_UNWIND_LOCKS_SHIFT: u64 = 34;

pub const TLS_JOB_ID: u64 = 296;

pub const TLS_MASK_DEPTH: u64 = 280;

pub const TLS_MASK_DEPTH_MASK: u64 = 0xFFFF_FFFF;

pub const TLS_PREEMPT_PTR: u64 = 344;

pub const TRAP_ARENA_OUT_OF_MEMORY: u8 = 7;

pub const TRAP_STEP_BUDGET_EXCEEDED: u8 = 8;

pub const WIN_ALL_PROCESSOR_GROUPS: u16 = 0xFFFF;

pub const WIN_MEM_COMMIT: u32 = 0x0000_1000;

pub const WIN_MEM_RELEASE: u32 = 0x0000_8000;

pub const WIN_MEM_RESERVE: u32 = 0x0000_2000;

pub const WIN_PAGE_READWRITE: u32 = 0x04;

pub const CACHE_SCRUB_ON: u64 = 1073741824;

pub const CACHE_GUARD_ON: u64 = 1;

pub const SLAB_CELLS_AT: u64 = BUF_CACHE_CLASSES * 8;

pub const SLAB_ALL_CLASSES: u64 = 3;
