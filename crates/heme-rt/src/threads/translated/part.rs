use crate::threads::translated::*;

/// Maximum millisecond slice passed to `WaitOnAddress` (`0x7FFF_FFFF`, never `0` or `INFINITE`).
pub const WIN_WAIT_MAX_MS: u32 = 0x7FFF_FFFF;

pub const WIN_WAIT_MAX_NS: u64 = 2_147_483_647_000_000;

/// Saturating `u64` subtraction so runtime queue accounting never traps while holding a lock.
#[inline]
pub(crate) fn sub_sat_u64(a: u64, b: u64) -> u64 {
    if a > b { a.wrapping_sub(b) } else { 0 }
}

/// Advances `budget` via [[wait_budget_charge]] (charging elapsed monotonic time when `now`
/// moved past `budget.last_now`, or `last_step` when the clock failed, stalled, or stepped
/// backward) and returns `(next_budget, step)` with `step` clamped to `slice_ns` when non-zero.
/// Returns `step == 0` once the budget is exhausted.
#[cfg(not(loom))]
pub(crate) fn park_point_next_step(
    budget: WaitBudget,
    now: u64,
    last_step: u64,
    slice_ns: u64,
) -> (WaitBudget, u64) {
    let next: WaitBudget = wait_budget_charge(budget, now, last_step);
    if next.rem == 0 {
        return (next, 0);
    }
    let step: u64 = if slice_ns == 0 || next.rem <= slice_ns {
        next.rem
    } else {
        slice_ns
    };
    (next, step)
}

pub const TRAP_ASSERTION_FAILED: u8 = 9;

pub const TRAP_BOUNDS_CHECK: u8 = 4;

pub const TRAP_FLAG_FATAL: u8 = 0x80;

pub const TRAP_INTEGER_OVERFLOW: u8 = 1;

pub const TRAP_REQUIRES_VIOLATION: u8 = 5;

pub const TRAP_USE_AFTER_FREE: u8 = 18;

/// `std.sync`-private wrapper around [[WaitBudget]] so native timed-wait loops in `std/sync` share
/// `std.rt`'s stalled-clock accounting without adding public API surface.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SyncWaitBudget {
    pub(crate) inner: WaitBudget,
}

/// [[wait_budget_start]] for `std.sync` native timed-wait callers (with `min_last_now == 0`).
#[inline]
pub(crate) fn sync_wait_budget_start(timeout_ns: u64, now: u64) -> SyncWaitBudget {
    SyncWaitBudget {
        inner: wait_budget_start(timeout_ns, now, 0),
    }
}

/// [[wait_budget_charge]] for `std.sync` native timed-wait callers.
#[inline]
pub(crate) fn sync_wait_budget_charge(
    b: SyncWaitBudget,
    now: u64,
    slept_ns: u64,
) -> SyncWaitBudget {
    SyncWaitBudget {
        inner: wait_budget_charge(b.inner, now, slept_ns),
    }
}

/// Remaining nanoseconds tracked by `b`.
#[inline]
pub(crate) fn sync_wait_budget_rem(b: SyncWaitBudget) -> u64 {
    b.inner.rem
}

/// Whether `b` holds a monotonic baseline rather than the `std.u64.MAX` sleep-only pin.
#[inline]
pub(crate) fn sync_wait_budget_has_baseline(b: SyncWaitBudget) -> bool {
    b.inner.last_now != u64::MAX
}

/// Monotonic baseline watermark (or `std.u64.MAX` when sleep-only) tracked by `b`, for passing as
/// `min_last_now` to [[park_u32_timeout]] and detecting forward clock progress without charging.
#[inline]
pub(crate) fn sync_wait_budget_last_now(b: SyncWaitBudget) -> u64 {
    b.inner.last_now
}

/// [[wait_stalled_nap_ns]] for `std.sync` native timed-wait callers.
#[inline]
pub(crate) fn sync_wait_stalled_nap_ns(b: SyncWaitBudget) -> u64 {
    wait_stalled_nap_ns(b.inner)
}

/// Longest slice of `rem` one native timed wait accepts on `os` (a `std.os.target_os()` tag).
pub const BUF_CAP_LIMIT: u64 = 281474976710656;

pub const SHARED_BOX_COUNT: u64 = 8;

pub const LOCKDEP_ID_TAG: u64 = 0x8000_0000_0000_0000;

pub const TLS_UNWIND_TRAP_CODE: u64 = 176;

pub const CANCEL_SCOPE_NONE: u8 = 0;

pub const CANCEL_SCOPE_LIVE: u8 = 1;

pub const CANCEL_SCOPE_CANCELLED: u8 = 2;

pub const CANCEL_COOP_NONE: u8 = 0;

pub const CANCEL_COOP_LINKED: u8 = 1;

pub const CANCEL_COOP_CANCELLED: u8 = 2;

pub const CANCEL_COOP_SLICE: u8 = 3;
