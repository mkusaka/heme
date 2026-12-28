use crate::threads::translated::*;

#[derive(Debug)]
pub struct WaitFlag {
    pub(crate) state: Atomic<u32>,
    pub(crate) wake: Atomic<u32>,
    /// Circular `WaitLine` (`8 B` tail) for native cancellable waiters (eliminates
    /// per-cancel `wake_all_u32` broadcasts on `wake`).
    pub(crate) line: Atomic<u64>,
    /// Untracked 4 B leaf spin/futex lock guarding `line` (no lockdep key to retire on drop/move).
    pub(crate) line_lock: Atomic<u32>,
}

/// `state` bit [[WaitFlag.notify_all]] sets: the flag is set.
pub(crate) const WAIT_FLAG_SET: u32 = WAIT_FLAG_STATE_SET;

/// `state` bit [[wait_flag_wake_seq]] sets: a notify must bump and wake `wake` too.
pub(crate) const WAIT_FLAG_HAS_WAKE: u32 = WAIT_FLAG_STATE_HAS_WAKE;

/// `state` bit set once a native cancellable waiter links onto `line`.
pub(crate) const WAIT_FLAG_HAS_LINE: u32 = WAIT_FLAG_STATE_HAS_LINE;

/// How long [[WaitFlag.wait_cancel]] parks inside an `@export` frame before it checks its scope
/// again: a trap unwinding that frame skips the `defer` that would unlink a wait node.
pub(crate) const WAIT_FLAG_EXPORT_CANCEL_SLICE_NS: u64 = 20_000_000;

impl WaitFlag {
    /// Creates an unset `WaitFlag` (`is_set() == false`) using zero heap bytes and zero FDs.
    pub fn new() -> WaitFlag {
        WaitFlag {
            state: Atomic::<u32>::new(0),
            wake: Atomic::<u32>::new(0),
            line: Atomic::<u64>::new(0),
            line_lock: Atomic::<u32>::new(MUTEX_UNLOCKED),
        }
    }
}

impl WaitFlag {
    /// Consumes `f` once no sibling thread holds a borrow of it.
    pub fn close(self) {
        let WaitFlag {
            state,
            wake,
            line,
            line_lock,
        } = self;
        let _ = Atomic::<u32>::into_inner(state);
        let _ = Atomic::<u32>::into_inner(wake);
        let _ = Atomic::<u64>::into_inner(line);
        let _ = Atomic::<u32>::into_inner(line_lock);
    }
}

impl WaitFlag {
    /// Marks `f` set (`Release`/`SeqCst`) and wakes every thread parked in [[WaitFlag.wait_timeout]] or
    /// [[WaitFlag.wait_cancel]].
    pub fn notify_all(&self) {
        if (self.state.load(rt::sync::Ordering::Acquire) & WAIT_FLAG_SET) == 0 {
            // SAFETY: the word is a line as `wait_line_init` leaves it (0), it is used under the lock beside it, and the caller of this function keeps both.
            wait_flag_notify_commit_uc(
                &self.state,
                &self.wake,
                unsafe { Line::of(&self.line) },
                &self.line_lock,
            );
        }
    }
}

impl WaitFlag {
    /// Returns `true` once [[WaitFlag.notify_all]] has been called on `f`.
    #[inline]
    pub fn is_set(&self) -> bool {
        (self.state.load(rt::sync::Ordering::Acquire) & WAIT_FLAG_SET) != 0
    }
}

impl WaitFlag {
    /// Waits up to `timeout_ns` nanoseconds for `f` to be notified, returning `true` if set or
    /// `false` on timeout. Uses zero file descriptors natively (`SYS_futex` on Linux,
    /// `os_sync_wait_on_address_with_timeout` on Darwin); under VM fibers it parks on the flag word
    /// raced against a virtual-clock timer fiber so notifications wake promptly instead of sleeping
    /// the full timeout.
    /// Cancelling the caller's scope does not end the wait; see [[WaitFlag.wait_cancel]].
    pub fn wait_timeout(&self, timeout_ns: u64) -> bool {
        if self.is_set() {
            return true;
        }
        if timeout_ns == 0 {
            return false;
        }
        let addr = &self.state;
        let start: u64 = os::monotonic_ns();
        {
            let mut left: Option<u64> = Some(timeout_ns);
            loop {
                let st: u32 = self.state.load(rt::sync::Ordering::Acquire);
                if (st & WAIT_FLAG_SET) != 0 {
                    break true;
                }
                if matches!(left, Some(0)) {
                    break false;
                }
                park_point(addr, st, left, 0);
                let cur: u32 = self.state.load(rt::sync::Ordering::Acquire);
                if (cur & WAIT_FLAG_SET) != 0 {
                    break true;
                }
                // A timed park returns with the word unchanged only when its time is up. Otherwise a
                // `wait_cancel` waiter set `WAIT_FLAG_HAS_WAKE` or `WAIT_FLAG_HAS_LINE`, both sticky, so
                // even a stalled clock cannot make this wait again and again.
                if cur == st {
                    break false;
                }
                {
                    left = wait_flag_left(Some(timeout_ns), start, 0);
                    continue;
                };
            }
        }
    }
}

impl WaitFlag {
    /// Waits for `f` to be notified, at most `timeout_ns` nanoseconds when given, and returns `true`
    /// once it is set. Returns `false` at the timeout, or as soon as the calling thread's task scope
    /// (or an enclosing one) is cancelled; `f` stays unset and its other waiters stay parked.
    ///
    /// A set flag wins over a cancelled scope and an elapsed timeout. Outside a scope, or natively
    /// inside a `defer` (which masks cancellation), only the flag or the timeout ends the wait. Uses
    /// zero file descriptors and zero heap bytes natively. On WASM, which cannot block, an unset flag
    /// answers `false` at once.
    pub fn wait_cancel(&self, timeout_ns: Option<u64>) -> bool {
        if self.is_set() {
            return true;
        }
        if matches!(timeout_ns, Some(0)) {
            return false;
        }
        let scope_state: u8 = os::cancel_scope_state();
        if scope_state == CANCEL_SCOPE_CANCELLED {
            return self.is_set();
        }
        if scope_state == CANCEL_SCOPE_NONE {
            if let Some(ns) = timeout_ns {
                return self.wait_timeout(ns);
            }
            return loop {
                let st: u32 = self.state.load(rt::sync::Ordering::Acquire);
                if (st & WAIT_FLAG_SET) != 0 {
                    break true;
                }
                park_point(&self.state, st, None, 0);
            };
        }
        if os::cancel_poll_trackable() {
            self.wait_armed(timeout_ns)
        } else {
            self.wait_sliced(timeout_ns)
        }
    }
}

/// Reads `f.wake` for the next park, then sets [[WAIT_FLAG_HAS_WAKE]] so [[WaitFlag.notify_all]]
/// bumps it. The caller then reads `state` with `SeqCst`: either it sees the flag set or the notify
/// changes the word it parks on.
pub(crate) fn wait_flag_wake_seq(f: &WaitFlag) -> u32 {
    let seq: u32 = f.wake.load(rt::sync::Ordering::SeqCst);
    if (f.state.load(rt::sync::Ordering::Acquire) & WAIT_FLAG_HAS_WAKE) == 0 {
        let _ = f
            .state
            .fetch_or(WAIT_FLAG_HAS_WAKE, rt::sync::Ordering::SeqCst);
    }
    seq
}

pub(crate) fn wait_flag_unlink_arm(f: &WaitFlag, arm_a: Arm) {
    if wait_arm_is_detached(arm_a) {
        return;
    }
    let lock_a = &f.line_lock;
    mutex_lock_raw(lock_a);
    // SAFETY: the word is a line as `wait_line_init` leaves it (0), it is used under the lock beside it, and the caller of this function keeps both.
    let _ = wait_line_unlink(unsafe { Line::of(&f.line) }, arm_a);
    mutex_unlock_raw(lock_a);
}

impl WaitFlag {
    /// [[WaitFlag.wait_cancel]] in a trackable native scope: enrolls a stack-allocated 2-arm
    /// `WaitRound` on `f.line` and `CancelHub.coop_waiters` (`0 B` heap) so cancelling one waiter wakes
    /// only that waiter's private `bell` without waking sibling waiters. Never holds `f.line_lock`
    /// and `CancelHub.lock` simultaneously.
    pub(crate) fn wait_armed_try(&self, timeout_ns: Option<u64>) -> Option<bool> {
        let dl: u64 = if let Some(ns) = timeout_ns {
            let now: u64 = os::monotonic_ns();
            if now == 0 {
                return None;
            }
            wait_deadline_from(now, ns)
        } else {
            WAIT_DEADLINE_NONE
        };
        let buf = WaitFlagRoundBuf::new();
        // SAFETY: the buffer has room for the head and two arms, and stays in this frame until `wait_round_retire` has returned.
        let round_a: Round = unsafe { Round::of(&buf) };
        // SAFETY: the memory above has that size, and nobody else knows it yet.
        unsafe { wait_round_init_at(round_a, 2, WAIT_BACKEND_NATIVE, 0, 1, dl) };
        let end_3__ = 'defer_3: {
            // SAFETY: the round was just made with more arms than that.
            let arm0: Arm = unsafe { wait_round_arm_at(round_a, 0) };
            // SAFETY: the round was just made with more arms than that.
            let arm1: Arm = unsafe { wait_round_arm_at(round_a, 1) };
            wait_arm_set_kind(arm1, WAIT_ARM_CANCEL);
            let lock_a = &self.line_lock;
            // SAFETY: the word is a line as `wait_line_init` leaves it (0), it is used under the lock beside it, and the caller of this function keeps both.
            let line_a: Line = unsafe { Line::of(&self.line) };
            mutex_lock_raw(lock_a);
            if (self.state.load(rt::sync::Ordering::Acquire) & WAIT_FLAG_SET) != 0 {
                mutex_unlock_raw(lock_a);
                break 'defer_3 Some(true);
            }
            wait_line_push_back(line_a, arm0);
            if (self.state.load(rt::sync::Ordering::Acquire) & WAIT_FLAG_HAS_LINE) == 0 {
                let _ = self
                    .state
                    .fetch_or(WAIT_FLAG_HAS_LINE, rt::sync::Ordering::SeqCst);
            }
            if (self.state.load(rt::sync::Ordering::SeqCst) & WAIT_FLAG_SET) != 0 {
                let _ = wait_line_unlink(line_a, arm0);
                mutex_unlock_raw(lock_a);
                break 'defer_3 Some(true);
            }
            mutex_unlock_raw(lock_a);
            let end_4__ = {
                let (cst, hub_a): (u8, u64) = os::cancel_coop_arm(arm1);
                let end_5__ = 'defer_5: {
                    if cst == CANCEL_COOP_CANCELLED {
                        break 'defer_5 Some(self.is_set());
                    }
                    if cst == CANCEL_COOP_SLICE {
                        break 'defer_5 None;
                    }
                    let _ = wait_round_park_native(round_a);
                    Some(self.is_set())
                };
                os::cancel_coop_unregister(hub_a, arm1);
                end_5__
            };
            wait_flag_unlink_arm(self, arm0);
            end_4__
        };
        wait_round_retire(round_a);
        end_3__
    }
}

impl WaitFlag {
    pub(crate) fn wait_armed(&self, timeout_ns: Option<u64>) -> bool {
        match self.wait_armed_try(timeout_ns) {
            Some(v) => v,
            None => self.wait_sliced(timeout_ns),
        }
    }
}

impl WaitFlag {
    /// [[WaitFlag.wait_cancel]] inside an `@export` frame: parks on `state` in short slices.
    pub(crate) fn wait_sliced(&self, timeout_ns: Option<u64>) -> bool {
        let start: u64 = if matches!(timeout_ns, Some(_)) {
            os::monotonic_ns()
        } else {
            0
        };
        {
            let (mut left, mut spent): (Option<u64>, u64) = (timeout_ns, 0);
            loop {
                let st: u32 = self.state.load(rt::sync::Ordering::Acquire);
                if (st & WAIT_FLAG_SET) != 0 {
                    break true;
                }
                if matches!(left, Some(0)) || os::cancel_scope_state() == CANCEL_SCOPE_CANCELLED {
                    break self.is_set();
                }
                let slice: u64 = if let Some(ns) = left
                    && ns < WAIT_FLAG_EXPORT_CANCEL_SLICE_NS
                {
                    ns
                } else {
                    WAIT_FLAG_EXPORT_CANCEL_SLICE_NS
                };
                park_point(&self.state, st, Some(slice), 0);
                // Only a park that left `state` unchanged ran its whole slice.
                let parked: u64 = if matches!(timeout_ns, Some(_))
                    && self.state.load(rt::sync::Ordering::Acquire) == st
                {
                    spent + slice
                } else {
                    spent
                };
                {
                    (left, spent) = (wait_flag_left(timeout_ns, start, parked), parked);
                    continue;
                };
            }
        }
    }
}

/// What is left of `timeout_ns` once the clock ran from `start` and `parked` nanoseconds of parks
/// went by, whichever is longer (so a stalled clock cannot extend a sliced wait).
pub(crate) fn wait_flag_left(timeout_ns: Option<u64>, start: u64, parked: u64) -> Option<u64> {
    let Some(ns) = timeout_ns else {
        return None;
    };
    let now: u64 = os::monotonic_ns();
    let ran: u64 = if start != 0 && now > start {
        now - start
    } else {
        0
    };
    let used: u64 = ran.max(parked);
    Some(if ns > used { ns - used } else { 0 })
}
