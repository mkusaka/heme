use crate::threads::translated::*;

/// Timed 0-FD wait: Linux `syscall(SYS_futex, ...)` (`202` x86-64, `98` aarch64), Darwin's public
/// `os_sync_wait_on_address_with_timeout` (libSystem, macOS 14.4+ / iOS 17.4+ / tvOS 17.4+ /
/// visionOS 1.1+ / watchOS 10.4+), and POSIX `nanosleep` for the bounded backoff used when a
/// native timed wait is absent or fails persistently.
pub mod wait_sys {
    use super::*;
    /// `syscall(SYS_futex, ..)`. -1 with `errno` when it fails, or when this is not Linux.
    pub fn futex_wait(
        nr: i64,
        word: &impl Futex,
        op: i32,
        val: u32,
        timeout: &mut Timespec,
        _uaddr2: u64,
        _val3: u32,
    ) -> i64 {
        #[cfg(all(not(loom), target_os = "linux"))]
        {
            let time = libc::timespec {
                tv_sec: timeout.sec as _,
                tv_nsec: timeout.nsec as _,
            };
            // SAFETY: `word` is borrowed, so its four bytes stay in place, and `time` lives until the call returns. No operation that
            // is asked for here writes.
            unsafe {
                libc::syscall(
                    nr as _,
                    word.pointer(),
                    op,
                    val,
                    &raw const time,
                    std::ptr::null::<u32>(),
                    0,
                ) as i64
            }
        }
        #[cfg(any(loom, not(target_os = "linux")))]
        {
            let _ = (nr, word, op, val, timeout);
            -1
        }
    }
    /// `os_sync_wait_on_address_with_timeout`. -1 with `errno` when it fails, or when this is not macOS.
    pub fn os_sync_wait_timeout(
        word: &impl Futex,
        val: u64,
        size: u64,
        flags: u32,
        clockid: u32,
        timeout_ns: u64,
    ) -> i32 {
        #[cfg(all(not(loom), target_os = "macos"))]
        {
            unsafe extern "C" {
                fn os_sync_wait_on_address_with_timeout(
                    addr: *mut std::ffi::c_void,
                    value: u64,
                    size: usize,
                    flags: u32,
                    clock: u32,
                    timeout_ns: u64,
                ) -> i32;
            }
            assert_eq!(size, 4);
            // SAFETY: `word` is borrowed, so its four bytes stay in place until the call returns.
            unsafe {
                os_sync_wait_on_address_with_timeout(
                    word.pointer().cast(),
                    val,
                    size as usize,
                    flags,
                    clockid,
                    timeout_ns,
                )
            }
        }
        #[cfg(any(loom, not(target_os = "macos")))]
        {
            let _ = (word, val, size, flags, clockid, timeout_ns);
            -1
        }
    }
    pub fn nanosleep(req: &mut Timespec, rem: &mut Timespec) -> i32 {
        let want = libc::timespec {
            tv_sec: req.sec as _,
            tv_nsec: req.nsec as _,
        };
        let mut left = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: both live until the call returns.
        let rc = unsafe { libc::nanosleep(&want, &mut left) };
        (rem.sec, rem.nsec) = (left.tv_sec as i64, left.tv_nsec as i64);
        rc
    }
}

/// Timed futex / Darwin `os_sync_wait_on_address_with_timeout` constants.
/// `OS_CLOCK_MACH_ABSOLUTE_TIME` (`32`) matches `std.rt.monotonic_ns()` (`CLOCK_UPTIME_RAW`).
/// `DARWIN_WAIT_MAX_NS` (`0x7FFF_FFFF * 1_000_000_000`) matches Linux's max slice, avoiding
/// 1 s spurious wakeups while staying well below `i64`/`u64` and `ns * 3` overflow on arm64.
pub const FUTEX_WAIT_PRIVATE: i32 = 128;

pub(crate) const OS_SYNC_WAIT_ON_ADDRESS_NONE: u32 = 0;

pub(crate) const OS_CLOCK_MACH_ABSOLUTE_TIME: u32 = 32;

pub const DARWIN_WAIT_MAX_NS: u64 = 2_147_483_647_000_000_000;

pub(crate) const LINUX_FUTEX_MAX_SEC: u64 = 0x7FFF_FFFF;

/// Target-independent OS error codes used by the pure wait classifiers so unit tests cover
/// Linux, Darwin, and Windows branches identically on any host.
pub(crate) const LINUX_EINTR: i32 = 4;

pub(crate) const LINUX_EAGAIN: i32 = 11;

pub(crate) const LINUX_ETIMEDOUT: i32 = 110;

pub(crate) const DARWIN_EINTR: i32 = 4;

pub(crate) const DARWIN_ETIMEDOUT: i32 = 60;

pub(crate) const WIN_ERROR_TIMEOUT: u32 = 1460;

/// Bounded exponential backoff bounds (nanoseconds) when native timed wait is unavailable or
/// fails with a non-transient error (`100 us` initial, doubling up to `10 ms`).
pub const WAIT_FALLBACK_INIT_NS: u64 = 100_000;

pub const WAIT_FALLBACK_MAX_NS: u64 = 10_000_000;

/// Prompt native returns allowed in a row without clock progress before one bounded nap. A real
/// `EINTR` or spurious wake inside one clock tick never sleeps, and a stopped clock cannot spin.
pub(crate) const WAIT_STALLED_RETRY_LIMIT: u32 = 64;

/// Normalized outcome of one native timed wait call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitOutcome {
    /// Kernel reported a wake (or value mismatch before sleeping on Darwin/Windows).
    Woken,
    /// Transient signal interruption (`EINTR`) or word changed before sleeping (`EAGAIN`).
    Retry,
    /// Requested wait slice expired (`ETIMEDOUT` / `ERROR_TIMEOUT`).
    Timeout,
    /// Wait primitive is absent or failed persistently (`ENOSYS`, `EPERM`, `EINVAL`, `EFAULT`, etc.).
    Unsupported,
}

/// Action taken by `park_u32_timeout` after one native wait completes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitAction {
    /// Exit `park_u32_timeout` (deadline reached or unclamped timeout completed).
    Break,
    /// Re-check the atomic word and deadline and continue using the native wait primitive.
    ContinueNative(u64),
    /// Switch to bounded fallback sleeping for `sleep_ns` nanoseconds, then re-check.
    SleepFallback { sleep_ns: u64, next_backoff_ns: u64 },
}

/// What is left of one `park_u32_timeout` call. `last_now` is the latest time already charged: the
/// last clock reading, plus any sleep charged while the clock stood still, so a coarse clock that
/// ticks later never charges the same sleep twice.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WaitBudget {
    pub rem: u64,
    pub last_now: u64,
    pub stalled_retries: u32,
}

/// Linux `SYS_futex` syscall number (`202` on `x86_64`, `98` on `aarch64`).
pub fn linux_futex_nr(arch: CpuArch) -> i64 {
    match arch {
        CpuArch::Aarch64 => 98,
        CpuArch::X86_64 => 202,
    }
}

/// Maps an optional CPU architecture to Linux `SYS_futex`, returning `None` when unknown instead
/// of guessing `x86_64` (`202` is `SYS_accept` on `aarch64`).
pub fn linux_futex_nr_opt(arch: Option<CpuArch>) -> Option<i64> {
    match arch {
        Some(a) => Some(linux_futex_nr(a)),
        None => None,
    }
}

/// Maps a cached `std.rt.host_cpu_word()` (`1` = `x86_64`, `2` = `aarch64`) to Linux `SYS_futex`.
/// Any other value (including `0` uncached) returns `None`.
pub fn linux_futex_nr_from_word(word: u64) -> Option<i64> {
    if word == 2 {
        Some(98)
    } else if word == 1 {
        Some(202)
    } else {
        None
    }
}

/// Resolves Linux `SYS_futex` from `std.rt.host_cpu_word()` or `std.os.host_arch_raw()` without
/// falling back to `x86_64` or caching a failed/unknown probe. `blood` 0.0.9 exposes only
/// compile-time OS queries (`@target(os = ...)`, `std.os.target_os()`), not a target arch.
pub(crate) fn resolve_linux_futex_nr() -> Option<i64> {
    let cached: Option<i64> = linux_futex_nr_from_word(os::host_cpu_word());
    if matches!(cached, Some(_)) {
        return cached;
    }
    match rt::os::host_arch_raw() {
        Some(arch) => {
            os::set_host_cpu_word(if matches!(arch, CpuArch::Aarch64) {
                2u64
            } else {
                1
            });
            Some(linux_futex_nr(arch))
        }
        None => None,
    }
}

/// Classifies Linux `syscall(SYS_futex, FUTEX_WAIT_PRIVATE, ...)` return value `rc` and `errno`.
pub fn classify_linux_futex_wait(rc: i64, err: i32) -> WaitOutcome {
    if rc == 0 {
        WaitOutcome::Woken
    } else if rc == -1 {
        if err == LINUX_EINTR || err == LINUX_EAGAIN {
            WaitOutcome::Retry
        } else if err == LINUX_ETIMEDOUT {
            WaitOutcome::Timeout
        } else {
            WaitOutcome::Unsupported
        }
    } else {
        WaitOutcome::Unsupported
    }
}

/// Classifies Darwin `os_sync_wait_on_address_with_timeout` return value `rc` and `errno`.
/// Returns `>= 0` (remaining waiters, or `0` on mismatch) on wake and `-1` with `errno` set on
/// failure. `EINVAL`, `EFAULT`, `ENOMEM`, and any `rc < -1` map to `.Unsupported`; because
/// `fallback` in `park_u32_timeout_since` is per-call local, a transient `EFAULT` or `ENOMEM`
/// sleeps with bounded backoff (`100 us`..`10 ms`) instead of spinning 64 times.
pub fn classify_darwin_os_sync_wait(rc: i32, err: i32) -> WaitOutcome {
    if rc >= 0 {
        WaitOutcome::Woken
    } else if rc == -1 && err == DARWIN_EINTR {
        WaitOutcome::Retry
    } else if rc == -1 && err == DARWIN_ETIMEDOUT {
        WaitOutcome::Timeout
    } else {
        WaitOutcome::Unsupported
    }
}

/// Classifies Windows `WaitOnAddress` `BOOL` return (`!= 0` woken, `0` failed) and `GetLastError()`.
pub fn classify_win_wait_on_address(ok: i32, last_err: u32) -> WaitOutcome {
    if ok != 0 {
        WaitOutcome::Woken
    } else if last_err == WIN_ERROR_TIMEOUT {
        WaitOutcome::Timeout
    } else {
        WaitOutcome::Unsupported
    }
}

/// Computes `(sleep_ns, next_backoff_ns)` for one fallback-sleep iteration, clamping `backoff_ns`
/// to `WAIT_FALLBACK_INIT_NS..=WAIT_FALLBACK_MAX_NS` and capping `sleep_ns` at `rem`.
pub fn wait_fallback_step(rem: u64, backoff_ns: u64) -> (u64, u64) {
    let cur: u64 = if backoff_ns < WAIT_FALLBACK_INIT_NS {
        WAIT_FALLBACK_INIT_NS
    } else if backoff_ns > WAIT_FALLBACK_MAX_NS {
        WAIT_FALLBACK_MAX_NS
    } else {
        backoff_ns
    };
    let sleep_ns: u64 = if rem < cur { rem } else { cur };
    let next: u64 = if cur >= WAIT_FALLBACK_MAX_NS / 2 {
        WAIT_FALLBACK_MAX_NS
    } else {
        cur * 2
    };
    (sleep_ns, next)
}

/// Pure transition after a native wait yields `outcome` on a slice where `clamped` records
/// whether the OS timeout capped `rem`, and `rem_after` is the remaining nanoseconds to deadline.
pub fn wait_action_after(
    outcome: WaitOutcome,
    clamped: bool,
    rem_after: u64,
    backoff_ns: u64,
) -> WaitAction {
    match outcome {
        WaitOutcome::Woken => WaitAction::ContinueNative(backoff_ns),
        WaitOutcome::Retry => WaitAction::ContinueNative(backoff_ns),
        WaitOutcome::Timeout => {
            if clamped {
                WaitAction::ContinueNative(backoff_ns)
            } else if rem_after == 0 {
                WaitAction::Break
            } else {
                let (sleep_ns, next_backoff_ns): (u64, u64) =
                    wait_fallback_step(rem_after, backoff_ns);
                WaitAction::SleepFallback {
                    sleep_ns,
                    next_backoff_ns,
                }
            }
        }
        WaitOutcome::Unsupported => {
            if rem_after == 0 {
                WaitAction::Break
            } else {
                let (sleep_ns, next_backoff_ns): (u64, u64) =
                    wait_fallback_step(rem_after, backoff_ns);
                WaitAction::SleepFallback {
                    sleep_ns,
                    next_backoff_ns,
                }
            }
        }
    }
}

/// Seeds a native `WaitBudget` for `timeout_ns`, flooring the initial clock reading `now` at
/// `min_last_now` so nested callers (such as [[park_point]]) do not let a clock catch-up over a
/// previously stalled or backward span also satisfy the inner slice. Passing `std.u64.MAX` as
/// `min_last_now`, or passing `now == 0` with `min_last_now == 0` (a failed native `monotonic_ns`
/// read with no baseline), pins `last_now` to `std.u64.MAX` for pure sleep-only accounting so a
/// later `0 -> T` recovery cannot drain `rem` at once. Do not use for VM fiber clocks, which start
/// at `0` as a valid virtual timestamp.
pub(crate) fn wait_budget_start(timeout_ns: u64, now: u64, min_last_now: u64) -> WaitBudget {
    let last_now = if now == 0 && min_last_now == 0 {
        u64::MAX
    } else if now > min_last_now {
        now
    } else {
        min_last_now
    };
    WaitBudget {
        rem: timeout_ns,
        last_now,
        stalled_retries: 0,
    }
}

/// Charges one wait step that ended at clock reading `now`. A clock that moved forward charges the
/// exact elapsed time. A clock that stood still or went backward charges `slept_ns`, the sleep
/// requested or known to have been served, and a step with no sleep adds one to `stalled_retries`.
pub(crate) fn wait_budget_charge(b: WaitBudget, now: u64, slept_ns: u64) -> WaitBudget {
    if now > b.last_now {
        return WaitBudget {
            rem: sub_sat_u64(b.rem, now - b.last_now),
            last_now: now,
            stalled_retries: 0,
        };
    }
    let charge: u64 = if slept_ns < b.rem { slept_ns } else { b.rem };
    let stalled_retries: u32 = if charge != 0 {
        0
    } else if b.stalled_retries < WAIT_STALLED_RETRY_LIMIT {
        b.stalled_retries + 1
    } else {
        WAIT_STALLED_RETRY_LIMIT
    };
    WaitBudget {
        rem: b.rem - charge,
        last_now: add_sat_u64(b.last_now, charge),
        stalled_retries,
    }
}

/// Nanoseconds a native wait on a `chunk_ns` slice is known to have slept from `outcome` alone.
/// Only an expired slice proves any: a wake or an error may return at once.
pub(crate) fn wait_outcome_slept_ns(outcome: WaitOutcome, chunk_ns: u64) -> u64 {
    if matches!(outcome, WaitOutcome::Timeout) {
        chunk_ns
    } else {
        0
    }
}

/// Nap owed before the next native wait: `0` until `WAIT_STALLED_RETRY_LIMIT` prompt returns in a
/// row saw no clock progress, then at most `WAIT_FALLBACK_INIT_NS`.
pub(crate) fn wait_stalled_nap_ns(b: WaitBudget) -> u64 {
    if b.stalled_retries < WAIT_STALLED_RETRY_LIMIT {
        0
    } else if b.rem < WAIT_FALLBACK_INIT_NS {
        b.rem
    } else {
        WAIT_FALLBACK_INIT_NS
    }
}

pub(crate) fn native_wait_chunk_ns(os: u8, rem: u64) -> u64 {
    let max_ns: u64 = if os == 2 {
        WIN_WAIT_MAX_NS
    } else if os == 1 {
        DARWIN_WAIT_MAX_NS
    } else {
        LINUX_FUTEX_MAX_SEC * 1_000_000_000
    };
    if rem > max_ns { max_ns } else { rem }
}

/// Converts remaining nanoseconds `rem > 0` into one Windows `WaitOnAddress` millisecond slice,
/// rounded up and clamped to `1..=0x7FFF_FFFF` (never `0` and never `INFINITE = 0xFFFF_FFFF`).
pub fn win_wait_chunk_ms(rem: u64) -> u32 {
    if rem >= WIN_WAIT_MAX_NS {
        WIN_WAIT_MAX_MS
    } else {
        let ms: u64 = (rem + 999_999) / 1_000_000;
        if ms == 0 {
            1
        } else if ms > WIN_WAIT_MAX_MS as u64 {
            WIN_WAIT_MAX_MS
        } else {
            ms as u32
        }
    }
}

/// Saturating `u64` addition for monotonic deadline arithmetic.
pub fn add_sat_u64(a: u64, b: u64) -> u64 {
    if b > 0xFFFF_FFFF_FFFF_FFFF - a {
        0xFFFF_FFFF_FFFF_FFFF
    } else {
        a + b
    }
}

/// Sleeps for at most `WAIT_FALLBACK_MAX_NS` (`10 ms`) without busy-spinning when a native timed
/// wait is absent or fails persistently.
pub(crate) fn fallback_sleep_ns(ns: u64) {
    if ns == 0 {
        return;
    }
    let clamped: u64 = if ns > WAIT_FALLBACK_MAX_NS {
        WAIT_FALLBACK_MAX_NS
    } else {
        ns
    };
    {
        let mut req: Timespec = Timespec {
            sec: 0,
            nsec: clamped as i64,
        };
        let mut rem: Timespec = Timespec { sec: 0, nsec: 0 };
        let rc: i32 = wait_sys::nanosleep(&mut req, &mut rem);
        if rc == -1 && os::errno(0i32) != libc::EINTR {
            os::yield_now();
        }
    }
}

/// Issues one platform-native timed wait for `chunk_ns > 0` nanoseconds, a slice from
/// [[native_wait_chunk_ns]], returning its classified outcome.
pub(crate) fn native_wait_once(addr: &impl Futex, expected: u32, chunk_ns: u64) -> WaitOutcome {
    if cfg!(target_os = "linux") {
        let nr: i64 = match resolve_linux_futex_nr() {
            Some(n) => n,
            None => return WaitOutcome::Unsupported,
        };
        let sec: i64 = (chunk_ns / 1_000_000_000) as i64;
        let nsec: i64 = (chunk_ns % 1_000_000_000) as i64;
        let mut ts: Timespec = Timespec { sec, nsec };
        let rc: i64 = wait_sys::futex_wait(nr, addr, FUTEX_WAIT_PRIVATE, expected, &mut ts, 0, 0);
        let err: i32 = if rc == -1 { os::errno(0i32) } else { 0 };
        classify_linux_futex_wait(rc, err)
    } else if cfg!(target_os = "macos") {
        let rc = wait_sys::os_sync_wait_timeout(
            addr,
            expected as u64,
            4,
            OS_SYNC_WAIT_ON_ADDRESS_NONE,
            OS_CLOCK_MACH_ABSOLUTE_TIME,
            chunk_ns,
        );
        let err = if rc == -1 { os::errno(0) } else { 0 };
        classify_darwin_os_sync_wait(rc, err)
    } else {
        WaitOutcome::Unsupported
    }
}

pub(crate) fn park_u32_timeout_since(
    addr: &impl Futex,
    expected: u32,
    timeout_ns: u64,
    min_last_now: u64,
) {
    if timeout_ns == 0 {
        return;
    }
    if addr.load(rt::sync::Ordering::Acquire) != expected {
        return;
    }
    let start: WaitBudget = wait_budget_start(timeout_ns, rt::monotonic_ns(), min_last_now);
    {
        let (mut fallback, mut backoff_ns, mut budget): (bool, u64, WaitBudget) =
            (false, WAIT_FALLBACK_INIT_NS, start);
        loop {
            if addr.load(rt::sync::Ordering::Acquire) != expected {
                break;
            }
            if budget.rem == 0 {
                break;
            }
            if fallback {
                let (sleep_ns, next_backoff): (u64, u64) =
                    wait_fallback_step(budget.rem, backoff_ns);
                fallback_sleep_ns(sleep_ns);
                {
                    (fallback, backoff_ns, budget) = (
                        true,
                        next_backoff,
                        wait_budget_charge(budget, rt::monotonic_ns(), sleep_ns),
                    );
                    continue;
                };
            }
            let chunk_ns: u64 = native_wait_chunk_ns(target_os() as u8, budget.rem);
            let clamped: bool = chunk_ns < budget.rem;
            let outcome: WaitOutcome = native_wait_once(addr, expected, chunk_ns);
            if addr.load(rt::sync::Ordering::Acquire) != expected {
                break;
            }
            let after: WaitBudget = wait_budget_charge(
                budget,
                rt::monotonic_ns(),
                wait_outcome_slept_ns(outcome, chunk_ns),
            );
            match wait_action_after(outcome, clamped, after.rem, backoff_ns) {
                WaitAction::Break => break,
                WaitAction::ContinueNative(nb) => {
                    let nap_ns: u64 = wait_stalled_nap_ns(after);
                    if nap_ns == 0 {
                        {
                            (fallback, backoff_ns, budget) = (false, nb, after);
                            continue;
                        };
                    }
                    fallback_sleep_ns(nap_ns);
                    {
                        (fallback, backoff_ns, budget) = (
                            false,
                            nb,
                            wait_budget_charge(after, rt::monotonic_ns(), nap_ns),
                        );
                        continue;
                    };
                }
                WaitAction::SleepFallback {
                    sleep_ns,
                    next_backoff_ns,
                } => {
                    fallback_sleep_ns(sleep_ns);
                    {
                        (fallback, backoff_ns, budget) = (
                            true,
                            next_backoff_ns,
                            wait_budget_charge(after, rt::monotonic_ns(), sleep_ns),
                        );
                        continue;
                    };
                }
            }
        }
    }
}

/// Parks the calling thread while `*addr == expected` for up to `timeout_ns` nanoseconds with
/// zero file descriptors (`WaitOnAddress` on Windows, `SYS_futex` on Linux, and
/// `os_sync_wait_on_address_with_timeout` on Darwin, clamped to [[DARWIN_WAIT_MAX_NS]] per call).
/// Persistent OS errors or an unrecognized Linux architecture drop into
/// bounded exponential backoff sleeps (`100 us`..`10 ms`) instead of tight-looping. When the
/// monotonic clock fails or stops, each sleep is charged as requested, so the wait still ends.
pub fn park_u32_timeout_raw(addr: &impl Futex, expected: u32, timeout_ns: u64) {
    park_u32_timeout_since(addr, expected, timeout_ns, 0);
}

/// Hookable timed futex wait; calls [[park_u32_timeout_since]] directly (sharing it with
/// [[park_u32_timeout_raw]]) with an optional `min_last_now` watermark floor so outer callers
/// sharing a `WaitBudget` (such as [[park_point]]) do not double-charge a catch-up jump after a
/// stall or backward clock step. Passing `std.u64.MAX` as `min_last_now` disables clock-based
/// charging (pure sleep-only accounting, since no `u64` reading is strictly greater than
/// `std.u64.MAX`) for callers without a baseline clock reading.
#[inline]
pub fn park_u32_timeout(addr: &impl Futex, expected: u32, timeout_ns: u64, min_last_now: u64) {
    park_u32_timeout_since(addr, expected, timeout_ns, min_last_now);
}
