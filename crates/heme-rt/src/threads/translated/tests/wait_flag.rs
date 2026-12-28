use crate::threads::translated::os;
use crate::threads::translated::tests::shim::{rt, *};
use crate::threads::translated::*;

pub(crate) fn wf_open_fd_count() -> u64 {
    std::fs::read_dir("/proc/self/fd").map_or(0, |d| d.count() as u64)
}

#[test]
fn waitflag_zero_timeout_already_set_fast_path_and_idempotent_notify_all() {
    rt::testing::check(|| {
        let f = WaitFlag::new();
        assert!(!f.is_set());
        assert!(!f.wait_timeout(0));
        f.notify_all();
        assert!(f.is_set());
        assert!(f.wait_timeout(0));
        assert!(f.wait_timeout(1_000_000_000));
        f.notify_all();
        assert!(f.is_set());
        WaitFlag::close(f);
        Ok(())
    });
}

#[test]
fn waitflag_timed_wait_returns_false_near_deadline_with_zero_extra_fds() {
    rt::testing::check(|| {
        let fd_before: u64 = wf_open_fd_count();
        let f = WaitFlag::new();
        let t0: u64 = os::monotonic_ns();
        let got: bool = f.wait_timeout(25_000_000);
        let elapsed: u64 = os::monotonic_ns() - t0;
        let fd_during: u64 = wf_open_fd_count();
        WaitFlag::close(f);
        assert!(!got);
        assert!(elapsed >= 20_000_000 && elapsed < 500_000_000);
        if cfg!(target_os = "linux") {
            assert!(fd_before > 0 && fd_during == fd_before);
        };
        Ok(())
    });
}

#[test]
fn waitflag_notify_all_from_pooltasks_worker_wakes_waiter_immediately_50_ms_on_2_s_timeout() {
    rt::testing::check(|| {
        let done = WaitFlag::new();
        let wake_ns = Atomic::<u64>::new(0);
        let mut waited_ok: bool = false;
        let mut after_ns: u64 = 0;
        rt::tasks::scope(|scope_1__| {
            let t = {
                let done = &done;
                let wake_ns = &wake_ns;
                scope_1__.fork(move || -> Result<_, std::convert::Infallible> {
                    if os::fibers_active() {
                        rt::tasks::fiber_sleep(10_000_000);
                    } else {
                        let gate = WaitFlag::new();
                        let _ = gate.wait_timeout(15_000_000);
                        WaitFlag::close(gate);
                        wake_ns.store(os::monotonic_ns(), rt::sync::Ordering::Release);
                    }
                    done.notify_all();
                    Ok(())
                })
            };
            waited_ok = done.wait_timeout(2_000_000_000);
            after_ns = os::monotonic_ns();
            let _ = t.join();
        });
        let notified_at: u64 = Atomic::<u64>::into_inner(wake_ns);
        WaitFlag::close(done);
        assert!(waited_ok);
        if !os::fibers_active() && after_ns > notified_at {
            assert!(after_ns - notified_at < 50_000_000);
        };
        Ok(())
    });
}

#[test]
fn waitflag_notify_all_wakes_multiple_concurrent_waiters() {
    rt::testing::check(|| {
        let go = WaitFlag::new();
        let ready = Atomic::<u32>::new(0);
        let woke = Atomic::<u32>::new(0);
        rt::tasks::scope(|scope_2__| {
            let a = {
                let go = &go;
                let ready = &ready;
                let woke = &woke;
                scope_2__.fork(move || -> Result<_, std::convert::Infallible> {
                    let _ = ready.fetch_add(1, rt::sync::Ordering::AcqRel);
                    if go.wait_timeout(2_000_000_000) {
                        let _ = woke.fetch_add(1, rt::sync::Ordering::AcqRel);
                    };
                    Ok(())
                })
            };
            let b = {
                let go = &go;
                let ready = &ready;
                let woke = &woke;
                scope_2__.fork(move || -> Result<_, std::convert::Infallible> {
                    let _ = ready.fetch_add(1, rt::sync::Ordering::AcqRel);
                    if go.wait_timeout(2_000_000_000) {
                        let _ = woke.fetch_add(1, rt::sync::Ordering::AcqRel);
                    };
                    Ok(())
                })
            };
            let c = {
                let go = &go;
                let ready = &ready;
                let woke = &woke;
                scope_2__.fork(move || -> Result<_, std::convert::Infallible> {
                    let _ = ready.fetch_add(1, rt::sync::Ordering::AcqRel);
                    if go.wait_timeout(2_000_000_000) {
                        let _ = woke.fetch_add(1, rt::sync::Ordering::AcqRel);
                    };
                    Ok(())
                })
            };
            if os::fibers_active() {
                rt::tasks::fiber_yield();
            } else {
                let spin_gate = WaitFlag::new();
                for _ in 0..200u64 {
                    if ready.load(rt::sync::Ordering::Acquire) == 3 {
                        break;
                    }
                    let _ = spin_gate.wait_timeout(1_000_000);
                }
                WaitFlag::close(spin_gate);
            }
            go.notify_all();
            let _ = a.join();
            let _ = b.join();
            let _ = c.join();
        });
        let _ = Atomic::<u32>::into_inner(ready);
        let n: u32 = Atomic::<u32>::into_inner(woke);
        WaitFlag::close(go);
        assert_eq!(n, 3);
        Ok(())
    });
}

#[test]
fn waitflag_spurious_wake_all_u32_wake_one_u32_storms_do_not_cause_premature_false_return_before_deadline()
 {
    rt::testing::check(|| {
        let f = WaitFlag::new();
        let f_addr = &f.state;
        let stop = Atomic::<u32>::new(0);
        let stop_addr = &stop;
        let wakes = Atomic::<u64>::new(0);
        let wakes_addr = &wakes;
        let mut got_false: bool = false;
        let mut elapsed: u64 = 0;
        rt::tasks::scope(|scope_4__| {
            let spammer = scope_4__.fork(move || -> Result<_, std::convert::Infallible> {
                while stop_addr.load(rt::sync::Ordering::Acquire) == 0 {
                    os::wake_one(f_addr);
                    os::wake_all(f_addr);
                    let _ = wakes_addr.fetch_add(1, rt::sync::Ordering::Relaxed);
                }
                Ok(())
            });
            let t0: u64 = os::monotonic_ns();
            got_false = !f.wait_timeout(35_000_000);
            elapsed = os::monotonic_ns() - t0;
            stop.store(1, rt::sync::Ordering::Release);
            let _ = spammer.join();
        });
        let fired: u64 = Atomic::<u64>::into_inner(wakes);
        let _ = Atomic::<u32>::into_inner(stop);
        WaitFlag::close(f);
        assert!(got_false);
        assert!(fired > 0);
        assert!(elapsed >= 25_000_000 && elapsed < 1_000_000_000);
        Ok(())
    });
}

#[test]
fn waitflag_spurious_wakeups_followed_by_concurrent_notify_all_and_u64_max_timeout_deliver_release_payload()
 {
    rt::testing::check(|| {
        let f = WaitFlag::new();
        let f_addr = &f.state;
        let payload = Atomic::<u64>::new(0);
        let payload_addr = &payload;
        let ready = Atomic::<u32>::new(0);
        let woke_ok = Atomic::<u32>::new(0);
        rt::tasks::scope(|scope_6__| {
            let w1 = {
                let f = &f;
                let ready = &ready;
                let woke_ok = &woke_ok;
                scope_6__.fork(move || -> Result<_, std::convert::Infallible> {
                    let _ = ready.fetch_add(1, rt::sync::Ordering::AcqRel);
                    if f.wait_timeout(u64::MAX)
                        && payload_addr.load(rt::sync::Ordering::Relaxed) == 0xCAFE_BABE
                    {
                        let _ = woke_ok.fetch_add(1, rt::sync::Ordering::AcqRel);
                    };
                    Ok(())
                })
            };
            let w2 = {
                let f = &f;
                let ready = &ready;
                let woke_ok = &woke_ok;
                scope_6__.fork(move || -> Result<_, std::convert::Infallible> {
                    let _ = ready.fetch_add(1, rt::sync::Ordering::AcqRel);
                    if f.wait_timeout(2_000_000_000)
                        && payload_addr.load(rt::sync::Ordering::Relaxed) == 0xCAFE_BABE
                    {
                        let _ = woke_ok.fetch_add(1, rt::sync::Ordering::AcqRel);
                    };
                    Ok(())
                })
            };
            let w3 = {
                let f = &f;
                let ready = &ready;
                let woke_ok = &woke_ok;
                scope_6__.fork(move || -> Result<_, std::convert::Infallible> {
                    let _ = ready.fetch_add(1, rt::sync::Ordering::AcqRel);
                    if f.wait_timeout(u64::MAX)
                        && payload_addr.load(rt::sync::Ordering::Relaxed) == 0xCAFE_BABE
                    {
                        let _ = woke_ok.fetch_add(1, rt::sync::Ordering::AcqRel);
                    };
                    Ok(())
                })
            };
            let w4 = {
                let f = &f;
                let ready = &ready;
                let woke_ok = &woke_ok;
                scope_6__.fork(move || -> Result<_, std::convert::Infallible> {
                    let _ = ready.fetch_add(1, rt::sync::Ordering::AcqRel);
                    if f.wait_timeout(2_000_000_000)
                        && payload_addr.load(rt::sync::Ordering::Relaxed) == 0xCAFE_BABE
                    {
                        let _ = woke_ok.fetch_add(1, rt::sync::Ordering::AcqRel);
                    };
                    Ok(())
                })
            };
            if os::fibers_active() {
                rt::tasks::fiber_yield();
                payload.store(0xCAFE_BABE, rt::sync::Ordering::Relaxed);
                f.notify_all();
            } else {
                let gate = WaitFlag::new();
                for _ in 0u64..200 {
                    if ready.load(rt::sync::Ordering::Acquire) == 4 {
                        break;
                    }
                    let _ = gate.wait_timeout(1_000_000);
                }
                // Fire spurious wakes before setting state/payload.
                for _ in 0u64..32 {
                    os::wake_all(f_addr);
                }
                let _ = gate.wait_timeout(5_000_000);
                WaitFlag::close(gate);
                // Publish payload before racing 3 concurrent notify_all callers.
                payload.store(0xCAFE_BABE, rt::sync::Ordering::Relaxed);
                let n1 = {
                    let f = &f;
                    scope_6__.fork(move || -> Result<_, std::convert::Infallible> {
                        {
                            f.notify_all();
                            Ok(())
                        }
                    })
                };
                let n2 = {
                    let f = &f;
                    scope_6__.fork(move || -> Result<_, std::convert::Infallible> {
                        {
                            f.notify_all();
                            Ok(())
                        }
                    })
                };
                f.notify_all();
                let _ = n1.join();
                let _ = n2.join();
            }
            let _ = w1.join();
            let _ = w2.join();
            let _ = w3.join();
            let _ = w4.join();
        });
        let _ = Atomic::<u64>::into_inner(payload);
        let _ = Atomic::<u32>::into_inner(ready);
        let ok_n: u32 = Atomic::<u32>::into_inner(woke_ok);
        WaitFlag::close(f);
        assert_eq!(ok_n, 4);
        Ok(())
    });
}

#[test]
fn waitflag_spurious_wake_all_u32_waits_for_real_notify_all_native_fast_path_and_max_u64_immediate_set()
 {
    rt::testing::check(|| {
        if os::steps() == 0 {
            assert!(!os::fibers_active());
        }
        let f = WaitFlag::new();
        let f_addr = &f.state;
        let max_f = WaitFlag::new();
        let notify_ns = Atomic::<u64>::new(0);
        let notify_ns_addr = &notify_ns;
        let mut woke: bool = false;
        let mut max_ok: bool = false;
        let mut after_ns: u64 = 0;
        let fibers: bool = os::fibers_active();
        rt::tasks::scope(|scope_9__| {
            let p_max = {
                let max_f = &max_f;
                scope_9__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        max_f.notify_all();
                        Ok(())
                    }
                })
            };
            max_ok = max_f.wait_timeout(0xffff_ffff_ffff_ffff);
            let _ = p_max.join();
            if !fibers {
                let peer = {
                    let f = &f;
                    scope_9__.fork(move || -> Result<_, std::convert::Infallible> {
                        let gate = WaitFlag::new();
                        let _ = gate.wait_timeout(5_000_000);
                        assert_eq!(f_addr.load(rt::sync::Ordering::Acquire), 0);
                        os::wake_all(f_addr);
                        let _ = gate.wait_timeout(15_000_000);
                        assert_eq!(f_addr.load(rt::sync::Ordering::Acquire), 0);
                        WaitFlag::close(gate);
                        notify_ns_addr.store(os::monotonic_ns(), rt::sync::Ordering::Release);
                        f.notify_all();
                        Ok(())
                    })
                };
                woke = f.wait_timeout(2_000_000_000);
                after_ns = os::monotonic_ns();
                let _ = peer.join();
            }
        });
        let notified_at: u64 = Atomic::<u64>::into_inner(notify_ns);
        WaitFlag::close(max_f);
        WaitFlag::close(f);
        assert!(max_ok);
        if !fibers {
            assert!(woke);
            assert!(after_ns >= notified_at);
        };
        Ok(())
    });
}

#[test]
fn waitflag_vm_timed_wait_wakes_promptly_on_notify_all_ignores_spurious_wakes_and_matches_fibers_active()
 {
    fn run(seed: u64) -> TestResult {
        if !os::fibers_active() {
            return Ok(());
        }
        rt::tasks::fiber_seed(seed);
        assert!(false == os::fibers_active());
        {
            let _layer_14 = rt::tasks::deterministic();

            // Already-set and unset 0 ms fast paths without advancing virtual time.
            let fast = WaitFlag::new();
            let t_fast: u64 = rt::tasks::fiber_now();
            assert!(!fast.wait_timeout(0));
            fast.notify_all();
            assert!(fast.wait_timeout(0));
            assert_eq!(rt::tasks::fiber_now(), t_fast);
            WaitFlag::close(fast);
            // Long 2000 ms timeout woken by sibling after 20 ms finishes well before 500 ms.
            let done = WaitFlag::new();
            let t0: u64 = rt::tasks::fiber_now();
            let (ok, dt) = rt::tasks::scope(|scope_10__| {
                let w = {
                    let done = &done;
                    scope_10__.fork(move || -> Result<_, std::convert::Infallible> {
                        rt::tasks::fiber_sleep(20_000_000);
                        done.notify_all();
                        Ok(())
                    })
                };
                let got: bool = done.wait_timeout(2_000_000_000);
                let elapsed: u64 = rt::tasks::fiber_now() - t0;
                let _ = w.join();
                (got, elapsed)
            });
            WaitFlag::close(done);
            assert!(ok && dt >= 20_000_000 && dt < 500_000_000);
            // Immediate notify after yield wakes at 0 elapsed virtual time.
            let yflag = WaitFlag::new();
            let ty: u64 = rt::tasks::fiber_now();
            let (yok, ydt) = rt::tasks::scope(|scope_11__| {
                let w = {
                    let yflag = &yflag;
                    scope_11__.fork(move || -> Result<_, std::convert::Infallible> {
                        rt::tasks::fiber_yield();
                        yflag.notify_all();
                        Ok(())
                    })
                };
                let got: bool = yflag.wait_timeout(2_000_000_000);
                let elapsed: u64 = rt::tasks::fiber_now() - ty;
                let _ = w.join();
                (got, elapsed)
            });
            WaitFlag::close(yflag);
            assert!(yok && ydt < 500_000_000);
            // Spurious wake at 10 ms does not terminate wait early before notify at 30 ms.
            let sp = WaitFlag::new();
            let sp_addr = &sp.state;
            let ts: u64 = rt::tasks::fiber_now();
            let (sp_ok, sp_dt) = rt::tasks::scope(|scope_12__| {
                let w = {
                    let sp = &sp;
                    scope_12__.fork(move || -> Result<_, std::convert::Infallible> {
                        rt::tasks::fiber_sleep(10_000_000);
                        os::wake_all(sp_addr);
                        rt::tasks::fiber_sleep(20_000_000);
                        sp.notify_all();
                        Ok(())
                    })
                };
                let got: bool = sp.wait_timeout(2_000_000_000);
                let elapsed: u64 = rt::tasks::fiber_now() - ts;
                let _ = w.join();
                (got, elapsed)
            });
            WaitFlag::close(sp);
            assert!(sp_ok && sp_dt >= 30_000_000 && sp_dt < 500_000_000);
            // Spurious wake at 10 ms with no notify still waits until the 30 ms timeout.
            let sp_to = WaitFlag::new();
            let sp_to_addr = &sp_to.state;
            let tt: u64 = rt::tasks::fiber_now();
            let (to_ok, to_dt) = rt::tasks::scope(|scope_13__| {
                let w = scope_13__.fork(move || -> Result<_, std::convert::Infallible> {
                    rt::tasks::fiber_sleep(10_000_000);
                    os::wake_all(sp_to_addr);
                    Ok(())
                });
                let got: bool = sp_to.wait_timeout(30_000_000);
                let elapsed: u64 = rt::tasks::fiber_now() - tt;
                let _ = w.join();
                (got, elapsed)
            });
            WaitFlag::close(sp_to);
            assert!(!to_ok && to_dt >= 30_000_000);
            // Advance virtual time past the disarmed 2000 ms timers after WaitFlag.close to verify
            // each exits cleanly without touching a closed flag's wake word.
            rt::tasks::fiber_sleep(2_200_000_000);
            Ok(())
        }
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

/// Naps for about `ns` nanoseconds (virtual time under VM fibers).
pub(crate) fn wf_nap(ns: u64) {
    let gate = WaitFlag::new();
    let _ = gate.wait_timeout(ns);
    WaitFlag::close(gate);
}

/// `f.wait_cancel(.None)` as an `@export` frame runs it: re-checking its scope in short slices.
pub(crate) fn wf_wait_exported(f: &WaitFlag) -> bool {
    let depth: u64 = os::tls_get(TLS_EXPORT_DEPTH);
    os::tls_set(TLS_EXPORT_DEPTH, 1);
    let end_15__ = { f.wait_cancel(None) };
    os::tls_set(TLS_EXPORT_DEPTH, depth);
    end_15__
}

/// Parks one task on `f` and cancels its scope about 20 ms later. Answers the nanoseconds from the
/// cancel to the wait's `false` (`None` if the task never started, or ended before or with `true`),
/// and whether the cancel bumped the `wake` word of a flag some waiter armed. Only a linked wait node
/// makes that bump: a wait that polls its scope leaves the word alone.
pub(crate) fn wf_cancel_round(
    f: &WaitFlag,
    exported: bool,
    timeout_ns: Option<u64>,
) -> (Option<u64>, bool) {
    let ready = WaitFlag::new();
    let (was_ready, took, bumped) = rt::tasks::scope(|scope_16__| {
        let tok = rt::tasks::scope_token();
        let waiter = {
            let ready = &ready;
            scope_16__.fork(move || -> Result<_, std::convert::Infallible> {
                ready.notify_all();
                let got: bool = if exported {
                    wf_wait_exported(f)
                } else {
                    f.wait_cancel(timeout_ns)
                };
                Ok((got, os::monotonic_ns()))
            })
        };
        let was_ready: bool = ready.wait_timeout(2_000_000_000);
        wf_nap(20_000_000);
        let armed_wake: bool =
            (f.state.load(rt::sync::Ordering::Acquire) & WAIT_FLAG_HAS_WAKE) != 0;
        let armed_line: bool = f.line.load(rt::sync::Ordering::Acquire) != 0;
        let armed_seq: u32 = f.wake.load(rt::sync::Ordering::Acquire);
        let cancelled_at: u64 = os::monotonic_ns();
        tok.cancel();
        let took: Option<u64> = match waiter.join() {
            Ok(v) => {
                if !v.0 && v.1 >= cancelled_at {
                    Some(v.1 - cancelled_at)
                } else {
                    None
                }
            }
            Err(_) => None,
        };
        // Native armed waits link onto f.line and wake only the cancelled waiter (f.wake stays quiet).
        let linked_ok: bool = if armed_line {
            f.wake.load(rt::sync::Ordering::Acquire) == armed_seq
        } else {
            armed_wake && f.wake.load(rt::sync::Ordering::Acquire) != armed_seq
        };
        (was_ready, took, linked_ok)
    });
    WaitFlag::close(ready);
    let delay: Option<u64> = if was_ready { took } else { None };
    (delay, bumped)
}

/// `f.wait_cancel(.None)` inside a `defer`, which masks a native scope's cancellation.
pub(crate) fn wf_wait_in_defer(f: &WaitFlag) -> bool {
    let mut got: bool = false;
    {
        {}
        got = f.wait_cancel(None);
    }
    got
}

/// Waits in a `defer` once a sibling has cancelled the scope. Answers whether the wait was still
/// parked 20 ms after the cancel, and whether the sibling's notify then ended it with `true`.
pub(crate) fn wf_masked_round() -> (bool, bool) {
    let f = WaitFlag::new();
    let cancelled = WaitFlag::new();
    let done = WaitFlag::new();
    let (held, got): (bool, bool) = rt::tasks::scope(|scope_18__| {
        let tok = rt::tasks::scope_token();
        let sibling = {
            let cancelled = &cancelled;
            let done = &done;
            let f = &f;
            scope_18__.fork(move || -> Result<_, std::convert::Infallible> {
                tok.cancel();
                cancelled.notify_all();
                let held: bool = !done.wait_timeout(20_000_000);
                f.notify_all();
                Ok(held)
            })
        };
        let was_cancelled: bool = cancelled.wait_timeout(2_000_000_000);
        let got: bool = wf_wait_in_defer(&f);
        done.notify_all();
        let held: bool = match sibling.join() {
            Ok(v) => v,
            Err(_) => false,
        };
        (was_cancelled && held, got)
    });
    WaitFlag::close(done);
    WaitFlag::close(cancelled);
    WaitFlag::close(f);
    (held, got)
}

#[test]
fn waitflag_wait_cancel_a_set_flag_answers_true_a_zero_timeout_or_a_cancelled_scope_false() {
    rt::testing::check(|| {
        let f = WaitFlag::new();
        assert!(!f.wait_cancel(Some(0)));
        {
            let (unbounded, timed, took, was_set, armed, set_wins): (
                bool,
                bool,
                u64,
                bool,
                bool,
                bool,
            ) = rt::tasks::scope(|scope_19__| {
                rt::tasks::scope_token().cancel();
                let t0: u64 = os::monotonic_ns();
                let unbounded: bool = f.wait_cancel(None);
                let timed: bool = f.wait_cancel(Some(2_000_000_000));
                let took: u64 = os::monotonic_ns() - t0;
                let was_set: bool = f.is_set();
                let armed: bool =
                    (f.state.load(rt::sync::Ordering::Acquire) & WAIT_FLAG_HAS_WAKE) != 0;
                // A set flag wins over the cancelled scope.
                f.notify_all();
                let set_wins: bool = f.wait_cancel(None);
                (unbounded, timed, took, was_set, armed, set_wins)
            });
            assert!(!unbounded && !timed);
            assert!(took < 100_000_000);
            assert!(!was_set);
            // Neither wait got as far as arming `wake`.
            assert!(!armed);
            assert!(set_wins);
        }
        assert!(f.wait_cancel(Some(0)));
        assert!(f.wait_cancel(None));
        WaitFlag::close(f);
        Ok(())
    });
}

#[test]
fn waitflag_wait_cancel_a_live_scope_honors_the_timeout_and_wakes_on_notify_all() {
    rt::testing::check(|| {
        let f = WaitFlag::new();
        {
            let (early, elapsed, woke, woke_dt): (bool, u64, bool, u64) =
                rt::tasks::scope(|scope_20__| {
                    let t0: u64 = os::monotonic_ns();
                    let early: bool = f.wait_cancel(Some(25_000_000));
                    let elapsed: u64 = os::monotonic_ns() - t0;
                    let t = {
                        let f = &f;
                        scope_20__.fork(move || -> Result<_, std::convert::Infallible> {
                            wf_nap(10_000_000);
                            f.notify_all();
                            Ok(())
                        })
                    };
                    let woke: bool = f.wait_cancel(Some(2_000_000_000));
                    let woke_dt: u64 = os::monotonic_ns() - t0;
                    let _ = t.join();
                    (early, elapsed, woke, woke_dt)
                });
            assert!(!early);
            assert!(elapsed >= 20_000_000 && elapsed < 500_000_000);
            assert!(woke);
            assert!(woke_dt < 1_000_000_000);
        }
        WaitFlag::close(f);
        Ok(())
    });
}

/// One waiter outside the cancelled scope and one inside it share a flag, each waiting at most
/// `timeout_ns`: only the inner one ends on the cancel, and the outer one still gets its notify.
pub(crate) fn wf_shared_flag_round(timeout_ns: Option<u64>) {
    let f = WaitFlag::new();
    let b_ready = WaitFlag::new();
    let b_done = WaitFlag::new();
    let (ready_seen, cancel_ok, still_unset, b_parked, b_got, b_finished): (
        bool,
        bool,
        bool,
        bool,
        bool,
        bool,
    ) = rt::tasks::scope(|scope_21__| {
        let b = {
            let b_done = &b_done;
            let b_ready = &b_ready;
            let f = &f;
            scope_21__.fork(move || -> Result<_, std::convert::Infallible> {
                b_ready.notify_all();
                let got: bool = f.wait_cancel(timeout_ns);
                b_done.notify_all();
                Ok(got)
            })
        };
        let ready_seen: bool = b_ready.wait_timeout(2_000_000_000);
        let (took, bumped) = wf_cancel_round(&f, false, timeout_ns);
        let cancel_ok: bool = bumped && matches!(took, Some(ns) if ns < 100_000_000);
        let still_unset: bool = !f.is_set();
        let b_parked: bool = !b_done.wait_timeout(20_000_000);
        f.notify_all();
        let b_got: bool = match b.join() {
            Ok(v) => v,
            Err(_) => false,
        };
        let b_finished: bool = b_done.is_set();
        (
            ready_seen,
            cancel_ok,
            still_unset,
            b_parked,
            b_got,
            b_finished,
        )
    });
    assert!(ready_seen);
    assert!(cancel_ok);
    assert!(still_unset);
    assert!(b_parked);
    assert!(b_got && b_finished);
    WaitFlag::close(b_done);
    WaitFlag::close(b_ready);
    WaitFlag::close(f);
}

#[test]
fn waitflag_wait_cancel_vm_fibers_wake_at_the_cancel_keep_other_waiters_parked_and_honor_the_virtual_timeout()
 {
    fn run(seed: u64) -> TestResult {
        if !os::fibers_active() {
            return Ok(());
        }
        rt::tasks::fiber_seed(seed);
        {
            let _layer_23 = rt::tasks::deterministic();

            wf_shared_flag_round(None);
            let f = WaitFlag::new();
            let t0: u64 = rt::tasks::fiber_now();
            assert!(!f.wait_cancel(Some(30_000_000)));
            assert!(rt::tasks::fiber_now() - t0 >= 30_000_000);
            let t1: u64 = rt::tasks::fiber_now();
            let woke: bool = rt::tasks::scope(|scope_22__| {
                let w = {
                    let f = &f;
                    scope_22__.fork(move || -> Result<_, std::convert::Infallible> {
                        rt::tasks::fiber_sleep(20_000_000);
                        f.notify_all();
                        Ok(())
                    })
                };
                let woke: bool = f.wait_cancel(Some(2_000_000_000));
                let _ = w.join();
                woke
            });
            assert!(woke);
            assert!(rt::tasks::fiber_now() - t1 < 500_000_000);
            WaitFlag::close(f);
            // Run past the disarmed timers so each exits without touching a closed flag's words.
            rt::tasks::fiber_sleep(2_200_000_000);
            Ok(())
        }
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

/// Naps until a `wait_cancel` waiter has armed `f.wake`, for about 1 s at most.
pub(crate) fn wf_await_armed(f: &WaitFlag) -> bool {
    for _ in 0u64..1000 {
        if (f.state.load(rt::sync::Ordering::Acquire) & (WAIT_FLAG_HAS_WAKE | WAIT_FLAG_HAS_LINE))
            != 0
        {
            return true;
        }
        wf_nap(1_000_000);
    }
    false
}

#[test]
fn waitflag_wait_flag_wake_seq_keeps_is_set_false_and_notify_all_sets_both_bits_cleanly() {
    rt::testing::check(|| {
        let f = WaitFlag::new();
        assert_eq!(wait_flag_wake_seq(&f), 0);
        assert_eq!(wait_flag_wake_seq(&f), 0);
        assert!(!f.is_set());
        f.notify_all();
        f.notify_all();
        assert!(f.is_set());
        assert_eq!(
            f.state.load(rt::sync::Ordering::Acquire),
            (WAIT_FLAG_SET | WAIT_FLAG_HAS_WAKE)
        );
        assert_eq!(f.wake.load(rt::sync::Ordering::Acquire), 1);
        WaitFlag::close(f);
        // With no cancellable waiter, a notify leaves `wake` alone.
        let g = WaitFlag::new();
        g.notify_all();
        assert_eq!(g.state.load(rt::sync::Ordering::Acquire), WAIT_FLAG_SET);
        assert_eq!(g.wake.load(rt::sync::Ordering::Acquire), 0);
        WaitFlag::close(g);
        Ok(())
    });
}

#[test]
fn waitflag_wait_timeout_does_not_exit_early_when_wait_flag_has_wake_flips_state_0_to_2() {
    rt::testing::check(|| {
        let f = WaitFlag::new();
        let _ = wait_flag_wake_seq(&f);
        assert!(!f.wait_timeout(1_000_000));
        f.notify_all();
        assert!(f.wait_timeout(1_000_000));
        WaitFlag::close(f);
        if !os::fibers_active() && rt::tasks::width() < 2 {
            return Ok(());
        }
        let g = WaitFlag::new();
        let g_addr = &g.state;
        {
            let (woke, took): (bool, u64) = rt::tasks::scope(|scope_25__| {
                let t = {
                    let g = &g;
                    scope_25__.fork(move || -> Result<_, std::convert::Infallible> {
                        wf_nap(10_000_000);
                        // The wake makes the parked waiter look at the flipped word.
                        let _ = wait_flag_wake_seq(g);
                        os::wake_all(g_addr);
                        wf_nap(10_000_000);
                        g.notify_all();
                        Ok(())
                    })
                };
                let t0: u64 = os::monotonic_ns();
                let woke: bool = g.wait_timeout(2_000_000_000);
                let took: u64 = os::monotonic_ns() - t0;
                let _ = t.join();
                (woke, took)
            });
            assert!(woke);
            assert!(took < 1_500_000_000);
        }
        WaitFlag::close(g);
        Ok(())
    });
}
