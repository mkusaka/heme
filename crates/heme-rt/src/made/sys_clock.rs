//! Translated from `std.sys.clock`.
pub use crate::made::sys_clock_test_control as test_control;
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/layers.blood
/// A deterministic `Clock` for tests: `now` always returns `0`, `wall` the Unix epoch
/// (`ns: 0`), `zone_offset` UTC (`0`) at every instant, and every `sleep` returns at once.
pub struct Fixed;
impl Fixed {
    pub fn provide() -> rt::service::Provided {
        CLOCK.provide_fixed(&(&Self as &dyn Clock))
    }
}
impl Clock for Fixed {
    fn now(&self) -> u64 {
        0
    }
    fn wall(&self) -> Timestamp {
        Timestamp { ns: 0 }
    }
    fn zone_offset(&self, _t: Timestamp) -> Result<i64, IoError> {
        Ok(0)
    }
    fn sleep(&self, _d: Duration) {}
}

// std/sys.blood
/// The machine's clocks, on every backend but Metal. `zone_offset` uses a dynamic timezone
/// lookup on Windows and `TZ` / `/etc/localtime` through `localtime_r` on POSIX; an instant it
/// can't convert fails `IoError` rather than reading as UTC. `sleep` uses a high-resolution
/// waitable timer on Windows (falling back to `Sleep`) and bounded `usleep` calls on POSIX; a
/// signal only ends the current call, not the sleep. On non-WASM targets, native sleeps bracket
/// the wait with `std.rt.enter_blocking(.Syscall)` / `exit_blocking` (fixing the monotonic
/// deadline before handoff and subtracting handoff latency first) and slice long sleeps to
/// `std.rt.pool_host_wait_slice_ns()`, calling `std.rt.pool_block_hint()` after each partial slice
/// so queued work cannot strand when no rescue thread is running.
///
/// On Wasm every operation calls wasi-libc, so using one needs it on the link line. Without it, as
/// on `wasm32-unknown-unknown`, the link fails on an undefined symbol (`__wasi_clock_time_get` for
/// `now` and `wall`); provide your own layer over the host's time instead ([[std.sys.Clock]]).
pub struct Live;
impl Live {
    pub fn provide() -> Option<rt::service::Provided> {
        CLOCK.active()?;
        Some(CLOCK.provide_fixed(&(&Self as &dyn Clock)))
    }
}
impl Clock for Live {
    fn now(&self) -> u64 {
        { rt::rt::monotonic_ns() }
    }
    fn wall(&self) -> Timestamp {
        Timestamp {
            ns: { rt::rt::wall_ns() },
        }
    }
    fn zone_offset(&self, t: Timestamp) -> Result<i64, IoError> {
        {
            let mut secs: i64 = rt::i64_::div_floor(t.ns, 1000000000);
            let mut tm: CTm = CTm { words: [0i64; 7] };
            let ok: i64 = rt::raw::sys::zone_sys::localtime_r(&mut secs, &mut tm);
            if ok == 0 {
                Err(rt::sys::io(IoKind::Invalid, ""))
            } else {
                Ok(tm.words[5])
            }
        }
    }
    fn sleep(&self, d: Duration) {
        if d.ns <= 0 {
            return;
        }
        let ns: u64 = d.ns as u64;
        let start = rt::rt::monotonic_ns();
        let is_wasm = false;
        let tok = { rt::rt::enter_blocking(rt::rt::BlockKind::Syscall) };
        'defer_1: {
            let now0 = rt::rt::monotonic_ns();
            let elapsed0: u64 = if start != 0 && now0 > start {
                now0 - start
            } else {
                0
            };
            if elapsed0 >= ns {
                break 'defer_1;
            }
            // Hand off first, then measure against the pre-handoff monotonic deadline.
            {
                {
                    let mut elapsed: u64 = elapsed0;
                    loop {
                        if elapsed >= ns {
                            break;
                        }
                        let rem = ns - elapsed;
                        let slice = { rt::rt::pool_host_wait_slice_ns() };
                        let budget = if slice != 0 && slice < rem {
                            slice
                        } else {
                            rem
                        };
                        let us = rt::sys::sleep_step_us(budget, 0);
                        if us == 0 {
                            break;
                        }
                        let rc = rt::raw::sys::sleep_sys::usleep(us);
                        // Hand off before checking elapsed time (including on native hosts whose clock
                        // returned 0) so a failed clock never skips the rescue-less slice hint.
                        // Hand off before checking elapsed time (including on native hosts whose clock
                        // returned 0) so a failed clock never skips the rescue-less slice hint.
                        if slice != 0 && slice < rem {
                            rt::rt::pool_block_hint();
                        }
                        // The runtime has no monotonic clock on Wasm. Only credit completed calls there.
                        // The runtime has no monotonic clock on Wasm. Only credit completed calls there.
                        if start == 0 {
                            let step = us as u64 * 1000;
                            if rc != 0 || step >= rem {
                                break;
                            }
                            {
                                elapsed = elapsed + step;
                                continue;
                            };
                        }
                        let now = rt::rt::monotonic_ns();
                        if now < start {
                            break;
                        }
                        {
                            elapsed = now - start;
                            continue;
                        };
                    }
                }
            }
        };
        rt::rt::exit_blocking(tok);
    }
}

// std/test/layers.blood
/// A `std.sys.Clock` that starts at `0` (the Unix epoch for `wall`) and moves only when driven
/// or slept: `now` and `wall` share one saturating nanosecond counter (each read adds its step,
/// with `wall` clamped at `std.i64.MAX`), `sleep` advances it by `d` at once (no-op for a zero or
/// negative `d`), and the zone is UTC. Provide `std.sys.Clock.Test` alone — each `provide`
/// creates fresh state shared by `std.sys.Clock` and `std.sys.Clock.TestControl`.
/// `std.sys.Clock.Fixed` is the stateless zero clock.
pub struct Test {
    state: std::sync::Arc<rt::sync::Mutex<ClockTestState>>,
}
impl Test {
    pub fn provide() -> (rt::service::Provided, rt::service::Provided) {
        let state = std::sync::Arc::new(rt::sync::Mutex::new(rt::test::clock_test_empty()));
        let layer = std::sync::Arc::new(Self { state });
        let guard_0 = CLOCK.provide(layer.clone());
        let guard_1 = TEST_CONTROL.provide(layer);
        (guard_1, guard_0)
    }
}
impl Clock for Test {
    fn now(&self) -> u64 {
        rt::test::clock_test_read(&self.state)
    }
    fn wall(&self) -> Timestamp {
        Timestamp {
            ns: rt::test::step_wall_ns(rt::test::clock_test_read(&self.state)),
        }
    }
    fn zone_offset(&self, _t: Timestamp) -> Result<i64, IoError> {
        Ok(0)
    }
    fn sleep(&self, d: Duration) {
        rt::test::clock_test_advance(&self.state, d);
    }
}
impl TestControl for Test {
    fn advance(&self, d: Duration) {
        rt::test::clock_test_advance(&self.state, d);
    }
    fn set_step(&self, d: Duration) {
        rt::test::clock_test_set_step(&self.state, d);
    }
    fn reset(&self) {
        rt::test::clock_test_reset(&self.state);
    }
    fn reading(&self) -> u64 {
        rt::test::clock_test_reading(&self.state)
    }
}

// std/sys.blood
/// Nanoseconds from an arbitrary fixed point, for measuring elapsed time.
pub fn now() -> u64 {
    match CLOCK.active() {
        Some(layer) => layer.now(),
        None => Live.now(),
    }
}
/// Wall-clock UTC time as a `std.time.Timestamp`.
pub fn wall() -> Timestamp {
    match CLOCK.active() {
        Some(layer) => layer.wall(),
        None => Live.wall(),
    }
}
/// Seconds east of UTC at `t` in the local time zone, daylight saving included (`3600` for
/// UTC+1, `-25200` for PDT). Fails `IoError` when the zone can't answer, rather than reading
/// as UTC.
pub fn zone_offset(t: Timestamp) -> Result<i64, IoError> {
    match CLOCK.active() {
        Some(layer) => layer.zone_offset(t),
        None => Live.zone_offset(t),
    }
}
/// Blocks for at least about `d` (microsecond resolution natively); a `d` of zero or less
/// returns at once.
pub fn sleep(d: Duration) {
    match CLOCK.active() {
        Some(layer) => layer.sleep(d),
        None => Live.sleep(d),
    }
}

// std/test/layers.blood
/// Internal control service for `std.sys.Clock.Test` (no duplicate `now` op).
/// Call `std.sys.Clock.Test.{advance, set_step, reset, reading}` rather than its ops directly;
/// list `std.sys.Clock.TestControl` in `needs { ... }` on helpers that drive the test clock.
pub trait TestControl: Send + Sync {
    /// Adds `d` to the reading when `d.ns > 0` (saturating at `std.u64.MAX`).
    fn advance(&self, d: Duration) {
        rt::service::undefined("std.sys.Clock.TestControl.advance")
    }
    /// Makes every later `now` or `wall` add `d` after returning (clamped at `0` for `d.ns <= 0`).
    fn set_step(&self, d: Duration) {
        rt::service::undefined("std.sys.Clock.TestControl.set_step")
    }
    /// Returns the clock to `0` with no step.
    fn reset(&self) {
        rt::service::undefined("std.sys.Clock.TestControl.reset")
    }
    /// The reading the next `now` returns, without stepping.
    fn reading(&self) -> u64 {
        rt::service::undefined("std.sys.Clock.TestControl.reading")
    }
}
pub static TEST_CONTROL: rt::service::Service<dyn TestControl> = rt::service::Service::new();
