use crate::threads::translated::os;
use crate::threads::translated::tests::shim::{rt, *};
use crate::threads::translated::*;

pub(crate) fn barrier_t_assert_ps<T: Portable + Shareable>(_x: &T) {}

pub(crate) fn barrier_t_zero_trap_body() {
    let zero: u64 = 0;
    let _ = Barrier::new(zero);
}

pub(crate) fn barrier_t_round_worker(
    b: &Barrier,
    id: u64,
    n: u64,
    rounds: u64,
    marks: &Vec<Atomic<u64>>,
    leaders: &Vec<Atomic<u32>>,
    bad: &Atomic<u32>,
) {
    let mv = marks;
    let lv = leaders;
    for r in 0u64..rounds {
        mv[(r * n + id) as usize].store(r + 1, rt::sync::Ordering::Relaxed);
        let is_leader: bool = b.wait();
        if is_leader {
            let _ = lv[r as usize].fetch_add(1, rt::sync::Ordering::AcqRel);
        }
        for j in 0u64..n {
            if mv[(r * n + j) as usize].load(rt::sync::Ordering::Relaxed) != r + 1 {
                bad.store(1, rt::sync::Ordering::Release);
            }
        }
    }
}

pub(crate) fn barrier_t_shared_wait(
    sh: &Shared<Barrier>,
    total_leaders: &Atomic<u32>,
    rounds: u64,
) {
    let owned = sh.share();
    for _ in 0u64..rounds {
        let won: bool = owned.with(|b: &Barrier| b.wait());
        if won {
            let _ = total_leaders.fetch_add(1, rt::sync::Ordering::AcqRel);
        }
    }
    Shared::<Barrier>::release(owned);
}

#[test]
fn barrier_single_party_parties_zero_heap_allocs_portable_shareable_and_shared() {
    rt::testing::check(|| {
        let allocs_before: u64 = heap_allocs();
        let b = Barrier::new(1);
        assert_eq!(heap_allocs(), allocs_before);
        barrier_t_assert_ps::<Barrier>(&b);
        assert_eq!(b.parties(), 1);
        for _ in 0u64..5 {
            assert!(b.wait());
        }
        let b4 = Barrier::new(4);
        assert_eq!(b4.parties(), 4);
        let sh = Shared::<Barrier>::new(Barrier::new(1));
        assert!(sh.with(|inner: &Barrier| inner.parties() == 1 && inner.wait()));
        let unwrapped = Shared::<Barrier>::try_unwrap(sh);
        assert!(
            (match unwrapped {
                Ok(inner) => inner.parties() == 1,
                Err(err) => {
                    Shared::<Barrier>::release(err);
                    false
                }
            })
        );
        Ok(())
    });
}

#[test]
fn barrier_new_0_traps_via_requires_precondition() {
    rt::testing::check(|| {
        rt::test::expect_exit(101, barrier_t_zero_trap_body);
        Ok(())
    });
}

#[test]
fn barrier_unique_leader_and_phase_visibility_across_40_consecutive_rounds_pooltasks() {
    rt::testing::check(|| {
        let n: u64 = 4;
        let rounds: u64 = if os::fibers_active() { 15 } else { 40 };
        let b = Barrier::new(n);
        let marks: Vec<Atomic<u64>> = rt::zeroed_atomic_u64(rounds * n);
        let leaders: Vec<Atomic<u32>> = rt::zeroed_atomic_u32(rounds);
        let bad = Atomic::<u32>::new(0);
        rt::tasks::scope(|scope_5__| {
            let t0 = {
                let b = &b;
                let bad = &bad;
                let leaders = &leaders;
                let marks = &marks;
                scope_5__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        barrier_t_round_worker(b, 0, n, rounds, marks, leaders, bad);
                        Ok(())
                    }
                })
            };
            let t1 = {
                let b = &b;
                let bad = &bad;
                let leaders = &leaders;
                let marks = &marks;
                scope_5__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        barrier_t_round_worker(b, 1, n, rounds, marks, leaders, bad);
                        Ok(())
                    }
                })
            };
            let t2 = {
                let b = &b;
                let bad = &bad;
                let leaders = &leaders;
                let marks = &marks;
                scope_5__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        barrier_t_round_worker(b, 2, n, rounds, marks, leaders, bad);
                        Ok(())
                    }
                })
            };
            let t3 = {
                let b = &b;
                let bad = &bad;
                let leaders = &leaders;
                let marks = &marks;
                scope_5__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        barrier_t_round_worker(b, 3, n, rounds, marks, leaders, bad);
                        Ok(())
                    }
                })
            };
            let _ = t0.join();
            let _ = t1.join();
            let _ = t2.join();
            let _ = t3.join();
        });
        assert_eq!(bad.load(rt::sync::Ordering::Acquire), 0);
        let lv = &leaders[..];
        for r in 0u64..rounds {
            assert_eq!(lv[r as usize].load(rt::sync::Ordering::Acquire), 1);
        }
        Ok(())
    });
}

#[test]
fn barrier_rapid_100_round_aba_reuse_stress_and_shared_barrier_under_pooltasks() {
    rt::testing::check(|| {
        if !os::fibers_active() && rt::tasks::width() < 2 {
            return Ok(());
        }
        let n: u64 = 3;
        let rounds: u64 = if os::fibers_active() { 15 } else { 100 };
        let sh = Shared::<Barrier>::new(Barrier::new(n));
        let total_leaders = Atomic::<u32>::new(0);
        rt::tasks::scope(|scope_7__| {
            let t0 = {
                let sh = &sh;
                let total_leaders = &total_leaders;
                scope_7__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        barrier_t_shared_wait(sh, total_leaders, rounds);
                        Ok(())
                    }
                })
            };
            let t1 = {
                let sh = &sh;
                let total_leaders = &total_leaders;
                scope_7__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        barrier_t_shared_wait(sh, total_leaders, rounds);
                        Ok(())
                    }
                })
            };
            let t2 = {
                let sh = &sh;
                let total_leaders = &total_leaders;
                scope_7__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        barrier_t_shared_wait(sh, total_leaders, rounds);
                        Ok(())
                    }
                })
            };
            let _ = t0.join();
            let _ = t1.join();
            let _ = t2.join();
        });
        Shared::<Barrier>::release(sh);
        assert_eq!(
            total_leaders.load(rt::sync::Ordering::Acquire),
            rounds as u32
        );
        Ok(())
    });
}

#[test]
fn barrier_oversubscribed_2_n_concurrent_callers_form_two_clean_generations() {
    rt::testing::check(|| {
        let b = Barrier::new(2);
        let leaders = Atomic::<u32>::new(0);
        let finished = Atomic::<u32>::new(0);
        rt::tasks::scope(|scope_8__| {
            let a = {
                let b = &b;
                let finished = &finished;
                let leaders = &leaders;
                scope_8__.fork(move || -> Result<_, std::convert::Infallible> {
                    if b.wait() {
                        let _ = leaders.fetch_add(1, rt::sync::Ordering::AcqRel);
                    }
                    let _ = finished.fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(())
                })
            };
            let c = {
                let b = &b;
                let finished = &finished;
                let leaders = &leaders;
                scope_8__.fork(move || -> Result<_, std::convert::Infallible> {
                    if b.wait() {
                        let _ = leaders.fetch_add(1, rt::sync::Ordering::AcqRel);
                    }
                    let _ = finished.fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(())
                })
            };
            let d = {
                let b = &b;
                let finished = &finished;
                let leaders = &leaders;
                scope_8__.fork(move || -> Result<_, std::convert::Infallible> {
                    if b.wait() {
                        let _ = leaders.fetch_add(1, rt::sync::Ordering::AcqRel);
                    }
                    let _ = finished.fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(())
                })
            };
            let e = {
                let b = &b;
                let finished = &finished;
                let leaders = &leaders;
                scope_8__.fork(move || -> Result<_, std::convert::Infallible> {
                    if b.wait() {
                        let _ = leaders.fetch_add(1, rt::sync::Ordering::AcqRel);
                    }
                    let _ = finished.fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(())
                })
            };
            let _ = a.join();
            let _ = c.join();
            let _ = d.join();
            let _ = e.join();
        });
        assert_eq!(finished.load(rt::sync::Ordering::Acquire), 4);
        assert_eq!(leaders.load(rt::sync::Ordering::Acquire), 2);
        Ok(())
    });
}

pub(crate) fn barrier_t_vm_worker(
    b: &Barrier,
    mine: &Atomic<u64>,
    o1: &Atomic<u64>,
    o2: &Atomic<u64>,
    leader_bits: &Atomic<u64>,
    bad: &Atomic<u32>,
) {
    for r in 0u64..20 {
        let step: u64 = r + 1;
        mine.store(step, rt::sync::Ordering::Relaxed);
        if b.wait() {
            let _ = leader_bits.fetch_add(1u64 << (r * 3), rt::sync::Ordering::AcqRel);
        }
        if o1.load(rt::sync::Ordering::Relaxed) < step
            || o2.load(rt::sync::Ordering::Relaxed) < step
        {
            bad.store(1, rt::sync::Ordering::Release);
        }
    }
}

#[test]
fn barrier_vm_fibers_preserve_unique_leader_across_20_rounds_and_overlapping_generations() {
    fn run(seed: u64) -> TestResult {
        if !os::fibers_active() {
            return Ok(());
        }
        rt::tasks::fiber_seed(seed);
        {
            let _layer_13 = rt::tasks::deterministic();

            let b = Barrier::new(3);
            let s0 = Atomic::<u64>::new(0);
            let s1 = Atomic::<u64>::new(0);
            let s2 = Atomic::<u64>::new(0);
            let leader_bits = Atomic::<u64>::new(0);
            let bad = Atomic::<u32>::new(0);
            rt::tasks::scope(|scope_10__| {
                let t0 = {
                    let b = &b;
                    let bad = &bad;
                    let leader_bits = &leader_bits;
                    let s0 = &s0;
                    let s1 = &s1;
                    let s2 = &s2;
                    scope_10__.fork(move || -> Result<_, std::convert::Infallible> {
                        {
                            barrier_t_vm_worker(b, s0, s1, s2, leader_bits, bad);
                            Ok(())
                        }
                    })
                };
                let t1 = {
                    let b = &b;
                    let bad = &bad;
                    let leader_bits = &leader_bits;
                    let s0 = &s0;
                    let s1 = &s1;
                    let s2 = &s2;
                    scope_10__.fork(move || -> Result<_, std::convert::Infallible> {
                        {
                            barrier_t_vm_worker(b, s1, s0, s2, leader_bits, bad);
                            Ok(())
                        }
                    })
                };
                barrier_t_vm_worker(&b, &s2, &s0, &s1, &leader_bits, &bad);
                let _ = t0.join();
                let _ = t1.join();
            });
            assert_eq!(bad.load(rt::sync::Ordering::Acquire), 0);
            let bits: u64 = leader_bits.load(rt::sync::Ordering::Acquire);
            for r in 0u64..20 {
                assert_eq!(((bits >> (r * 3)) & 7), 1);
            }
            // 4 overlapping fibers on a 2-party barrier.
            let b2 = Barrier::new(2);
            let l2 = Atomic::<u32>::new(0);
            rt::tasks::scope(|scope_12__| {
                let a = {
                    let b2 = &b2;
                    let l2 = &l2;
                    scope_12__.fork(move || -> Result<_, std::convert::Infallible> {
                        {
                            if b2.wait() {
                                let _ = l2.fetch_add(1, rt::sync::Ordering::AcqRel);
                            };
                            Ok(())
                        }
                    })
                };
                let c = {
                    let b2 = &b2;
                    let l2 = &l2;
                    scope_12__.fork(move || -> Result<_, std::convert::Infallible> {
                        {
                            if b2.wait() {
                                let _ = l2.fetch_add(1, rt::sync::Ordering::AcqRel);
                            };
                            Ok(())
                        }
                    })
                };
                let d = {
                    let b2 = &b2;
                    let l2 = &l2;
                    scope_12__.fork(move || -> Result<_, std::convert::Infallible> {
                        {
                            if b2.wait() {
                                let _ = l2.fetch_add(1, rt::sync::Ordering::AcqRel);
                            };
                            Ok(())
                        }
                    })
                };
                if b2.wait() {
                    let _ = l2.fetch_add(1, rt::sync::Ordering::AcqRel);
                }
                let _ = a.join();
                let _ = c.join();
                let _ = d.join();
            });
            assert_eq!(l2.load(rt::sync::Ordering::Acquire), 2);
            Ok(())
        }
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

pub(crate) fn barrier_t_poison_now(b: &Barrier) {
    let pa = &b.poison;
    let oa = &b.poison_owner;
    let wa = &b.wake;
    mutex_poison_at(pa, oa);
    let _ = wa.fetch_add(1, rt::sync::Ordering::AcqRel);
    os::wake_all(wa);
}

pub(crate) fn barrier_t_sleep_ms(ms: u64) {
    let gate = WaitFlag::new();
    let _ = gate.wait_timeout(ms * 1_000_000);
}

pub(crate) fn barrier_t_wait_arrived(b: &Barrier, want: u64) {
    let gate = WaitFlag::new();
    for _ in 0u64..500 {
        if b.arrived.load(rt::sync::Ordering::Acquire) >= want {
            break;
        }
        let _ = gate.wait_timeout(1_000_000);
    }
}

pub(crate) fn barrier_t_poisoned_peers_child(overlap: bool) {
    // 2-party barrier: 1 follower in gen 0, plus (when `overlap` is true) 2 overlapping callers in
    // gen 1 (follower + gen-1 leader waiting on `gen >= 1`). Simulating a gen-0 leader trap after
    // claiming slot 1 must wake and trap parked peers across both generations.
    let b = Barrier::new(2);
    rt::tasks::scope(|scope_15__| {
        let f0 = {
            let b = &b;
            scope_15__.fork(move || -> Result<_, std::convert::Infallible> {
                let _ = b.wait();
                Ok(())
            })
        };
        barrier_t_wait_arrived(&b, 1);
        // Simulate gen-0 leader claiming slot 1 and trapping before publishing `gen = 1`.
        let _ = b.arrived.fetch_add(1, rt::sync::Ordering::AcqRel);
        if overlap {
            let f1 = {
                let b = &b;
                scope_15__.fork(move || -> Result<_, std::convert::Infallible> {
                    let _ = b.wait();
                    Ok(())
                })
            };
            let f2 = {
                let b = &b;
                scope_15__.fork(move || -> Result<_, std::convert::Infallible> {
                    let _ = b.wait();
                    Ok(())
                })
            };
            barrier_t_wait_arrived(&b, 4);
            barrier_t_sleep_ms(20);
            barrier_t_poison_now(&b);
            let _ = f0.join();
            let _ = f1.join();
            let _ = f2.join();
        } else {
            barrier_t_sleep_ms(20);
            barrier_t_poison_now(&b);
            let _ = f0.join();
        }
        rt::raw::sys::proc_sys::_exit(0);
    });
}

pub(crate) fn barrier_t_poisoned_after_child() {
    let b = Barrier::new(2);
    barrier_t_poison_now(&b);
    let _ = b.wait();
}

#[test]
fn barrier_bounded_park_slice_prevents_infinite_sleep_across_simulated_2_32_wake_wrap() {
    rt::testing::check(|| {
        let b = Barrier::new(2);
        // Position barrier at generation 2^32 - 1 with `wake = u32.MAX`, then advance one round so
        // `wake` wraps cleanly to `0` while `gen == 2^32`.
        let base_gen: u64 = 0xFFFF_FFFF;
        b.gen_.store(base_gen, rt::sync::Ordering::Release);
        b.arrived.store(base_gen * 2, rt::sync::Ordering::Release);
        b.wake.store(0xFFFF_FFFF, rt::sync::Ordering::Release);
        let leaders = Atomic::<u32>::new(0);
        rt::tasks::scope(|scope_16__| {
            let t = {
                let b = &b;
                let leaders = &leaders;
                scope_16__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        if b.wait() {
                            let _ = leaders.fetch_add(1, rt::sync::Ordering::AcqRel);
                        };
                        Ok(())
                    }
                })
            };
            if b.wait() {
                let _ = leaders.fetch_add(1, rt::sync::Ordering::AcqRel);
            }
            let _ = t.join();
        });
        assert_eq!(leaders.load(rt::sync::Ordering::Acquire), 1);
        assert_eq!(b.gen_.load(rt::sync::Ordering::Acquire), 0x1_0000_0000);
        assert_eq!(b.wake.load(rt::sync::Ordering::Acquire), 0);
        // Even when a waiter's expected `wake` matches the wrapped value `0`, `barrier_park_once`
        // returns within the bounded slice so the loop re-checks `b.gen >= target_gen`.
        if !os::fibers_active() {
            let t0: u64 = os::monotonic_ns();
            barrier_park_once(&b.wake, 0, false);
            let dt: u64 = os::monotonic_ns() - t0;
            assert!(dt >= 25_000_000 && dt < 2_000_000_000);
        };
        Ok(())
    });
}

#[test]
fn barrier_leader_unwind_repair_wakes_parked_peer_and_poisons_subsequent_waits() {
    rt::testing::check(|| {
        rt::testing::expect_trap_msg("std.sync.mutex_trap_unrecoverable", || {
            barrier_t_poisoned_peers_child(false)
        });
        rt::testing::expect_trap_msg("std.sync.mutex_trap_unrecoverable", || {
            barrier_t_poisoned_peers_child(true)
        });
        rt::testing::expect_trap_msg("std.sync.mutex_trap_unrecoverable", || {
            barrier_t_poisoned_after_child()
        });
        Ok(())
    });
}

#[test]
#[ignore = "a scope inside of an export waits for the recovery"]
fn barrier_normal_rounds_inside_export_depth_leave_tls_held_mutex_clean() {
    rt::testing::check(|| {
        if os::fibers_active() || os::steps() != 0 {
            return Ok(());
        }
        let saved_depth: u64 = os::tls_get(TLS_EXPORT_DEPTH);
        let saved_head: u64 = os::tls_get(TLS_HELD_MUTEX);
        let end_17__ = {
            os::tls_set(TLS_EXPORT_DEPTH, 1);
            let b = Barrier::new(2);
            rt::tasks::scope(|scope_18__| {
                let f = {
                    let b = &b;
                    scope_18__.fork(move || -> Result<_, std::convert::Infallible> {
                        for _ in 0u64..8 {
                            let _ = b.wait();
                        }
                        Ok(())
                    })
                };
                for _ in 0u64..8 {
                    let _ = b.wait();
                    assert_eq!(os::tls_get(TLS_HELD_MUTEX), saved_head);
                }
                let _ = f.join();
            });
            Ok(())
        };
        {
            os::tls_set(TLS_HELD_MUTEX, saved_head);
            os::tls_set(TLS_EXPORT_DEPTH, saved_depth);
        }
        end_17__
    });
}

#[test]
fn barrier_vm_fibers_park_unbounded_without_recurring_synthetic_timers() {
    fn run(seed: u64) -> TestResult {
        if !os::fibers_active() {
            return Ok(());
        }
        rt::tasks::fiber_seed(seed);
        {
            let _layer_23 = rt::tasks::deterministic();

            // Waiting 1 virtual hour for the peer must spawn 0 timer fibers (not 72,000 50 ms slices).
            let b = Barrier::new(2);
            let t0: u64 = rt::tasks::fiber_now();
            let leaders = Atomic::<u32>::new(0);
            rt::tasks::scope(|scope_21__| {
                let late = {
                    let b = &b;
                    let leaders = &leaders;
                    scope_21__.fork(move || -> Result<_, std::convert::Infallible> {
                        rt::tasks::fiber_sleep(3_600_000_000_000);
                        if b.wait() {
                            let _ = leaders.fetch_add(1, rt::sync::Ordering::AcqRel);
                        };
                        Ok(())
                    })
                };
                if b.wait() {
                    let _ = leaders.fetch_add(1, rt::sync::Ordering::AcqRel);
                }
                let _ = late.join();
            });
            assert_eq!(leaders.load(rt::sync::Ordering::Acquire), 1);
            assert!(rt::tasks::fiber_now() - t0 >= 3_600_000_000_000);
            // `barrier_park_once` with `fibers == true` stays parked past 50 ms until woken.
            let bp = Barrier::new(2);
            let wa = &bp.wake;
            let t1: u64 = rt::tasks::fiber_now();
            rt::tasks::scope(|scope_22__| {
                let w = {
                    let bp = &bp;
                    scope_22__.fork(move || -> Result<_, std::convert::Infallible> {
                        rt::tasks::fiber_sleep(500_000_000);
                        let _ = bp.wake.fetch_add(1, rt::sync::Ordering::SeqCst);
                        os::wake_all(wa);
                        Ok(())
                    })
                };
                barrier_park_once(wa, 0, true);
                assert!(rt::tasks::fiber_now() - t1 >= 500_000_000);
                let _ = w.join();
            });
            Ok(())
        }
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}
