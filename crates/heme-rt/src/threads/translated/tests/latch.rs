use crate::threads::translated::os;
use crate::threads::translated::tests::shim::{rt, *};
use crate::threads::translated::*;

pub(crate) fn latch_t_assert_ps<T: Portable + Shareable>(_x: &T) {}

pub(crate) fn latch_t_shared_count_down(sh: &Shared<Latch>) {
    let owned = sh.share();
    owned.with(|l: &Latch| l.count_down());
    Shared::<Latch>::release(owned);
}

pub(crate) fn latch_t_sleep_ms(ms: u64) {
    let gate = WaitFlag::new();
    let _ = gate.wait_timeout(ms * 1_000_000);
}

#[test]
fn latch_count_0_saturation_past_0_zero_heap_allocs_portable_shareable_and_shared() {
    rt::testing::check(|| {
        let allocs_before: u64 = heap_allocs();
        let z = Latch::new(0);
        assert_eq!(heap_allocs(), allocs_before);
        latch_t_assert_ps::<Latch>(&z);
        assert_eq!(z.count(), 0);
        assert!(z.try_wait());
        z.wait();
        assert!(z.wait_timeout(rt::Duration { ns: 0 * 1_000_000 }));
        assert!(z.wait_timeout(rt::Duration {
            ns: -10 * 1_000_000
        }));
        z.count_down();
        z.count_down_by(0);
        z.count_down_by(u64::MAX);
        z.arrive_and_wait();
        assert!(z.count() == 0 && z.try_wait());
        // count_down_by saturates cleanly at 0.
        let l = Latch::new(5);
        assert!(l.count() == 5 && !l.try_wait());
        l.count_down_by(0);
        assert!(l.count() == 5 && !l.try_wait());
        l.count_down();
        assert!(l.count() == 4 && !l.try_wait());
        l.count_down_by(100);
        assert!(l.count() == 0 && l.try_wait());
        l.count_down();
        l.count_down_by(u64::MAX);
        assert!(l.count() == 0 && l.try_wait());
        let big = Latch::new(10);
        big.count_down_by(u64::MAX);
        assert!(big.count() == 0 && big.try_wait());
        // Zero/negative timeout while count > 0.
        let pending = Latch::new(1);
        assert!(!pending.wait_timeout(rt::Duration { ns: 0 * 1_000_000 }));
        assert!(!pending.wait_timeout(rt::Duration { ns: -5 * 1_000_000 }));
        pending.count_down();
        assert!(pending.wait_timeout(rt::Duration { ns: 0 * 1_000_000 }));
        assert!(pending.wait_timeout(rt::Duration { ns: -5 * 1_000_000 }));
        // Shared<Latch>.
        let sh = Shared::<Latch>::new(Latch::new(1));
        latch_t_shared_count_down(&sh);
        let unwrapped = Shared::<Latch>::try_unwrap(sh);
        assert!(
            (match unwrapped {
                Ok(inner) => inner.try_wait(),
                Err(err) => {
                    Shared::<Latch>::release(err);
                    false
                }
            })
        );
        Ok(())
    });
}

#[test]
fn latch_timeout_expires_and_wait_timeout_wakes_promptly_with_payload_visibility() {
    rt::testing::check(|| {
        let l = Latch::new(2);
        let t0: u64 = os::monotonic_ns();
        assert!(!l.wait_timeout(rt::Duration { ns: 25 * 1_000_000 }));
        let elapsed: u64 = os::monotonic_ns() - t0;
        assert!(elapsed >= 20_000_000 && elapsed < 1_000_000_000);
        let p1 = Atomic::<u64>::new(0);
        let p2 = Atomic::<u64>::new(0);
        let mut woke_ok: bool = false;
        rt::tasks::scope(|scope_1__| {
            let a = {
                let l = &l;
                let p1 = &p1;
                scope_1__.fork(move || -> Result<_, std::convert::Infallible> {
                    latch_t_sleep_ms(5);
                    p1.store(101, rt::sync::Ordering::Relaxed);
                    l.count_down();
                    Ok(())
                })
            };
            let b = {
                let l = &l;
                let p2 = &p2;
                scope_1__.fork(move || -> Result<_, std::convert::Infallible> {
                    latch_t_sleep_ms(12);
                    p2.store(202, rt::sync::Ordering::Relaxed);
                    l.count_down();
                    Ok(())
                })
            };
            woke_ok = l.wait_timeout(rt::time::seconds(2));
            let _ = a.join();
            let _ = b.join();
        });
        assert!(woke_ok && l.count() == 0);
        assert!(
            p1.load(rt::sync::Ordering::Relaxed) == 101
                && p2.load(rt::sync::Ordering::Relaxed) == 202
        );
        Ok(())
    });
}

#[test]
fn latch_wakes_all_concurrent_waiters_and_supports_shared_latch_across_pooltasks() {
    rt::testing::check(|| {
        let go = Latch::new(3);
        let woke = Atomic::<u32>::new(0);
        let sh = Shared::<Latch>::new(Latch::new(2));
        rt::tasks::scope(|scope_2__| {
            let w0 = {
                let go = &go;
                let woke = &woke;
                scope_2__.fork(move || -> Result<_, std::convert::Infallible> {
                    go.wait();
                    let _ = woke.fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(())
                })
            };
            let w1 = {
                let go = &go;
                let woke = &woke;
                scope_2__.fork(move || -> Result<_, std::convert::Infallible> {
                    go.wait();
                    let _ = woke.fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(())
                })
            };
            let w2 = {
                let go = &go;
                let woke = &woke;
                scope_2__.fork(move || -> Result<_, std::convert::Infallible> {
                    go.wait();
                    let _ = woke.fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(())
                })
            };
            let w3 = {
                let go = &go;
                let woke = &woke;
                scope_2__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        if go.wait_timeout(rt::time::seconds(2)) {
                            let _ = woke.fetch_add(1, rt::sync::Ordering::AcqRel);
                        };
                        Ok(())
                    }
                })
            };
            let s0 = {
                let sh = &sh;
                scope_2__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        latch_t_shared_count_down(sh);
                        Ok(())
                    }
                })
            };
            let s1 = {
                let sh = &sh;
                scope_2__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        latch_t_shared_count_down(sh);
                        Ok(())
                    }
                })
            };
            latch_t_sleep_ms(5);
            go.count_down_by(2);
            latch_t_sleep_ms(5);
            assert_eq!(woke.load(rt::sync::Ordering::Acquire), 0);
            go.count_down();
            let _ = w0.join();
            let _ = w1.join();
            let _ = w2.join();
            let _ = w3.join();
            let _ = s0.join();
            let _ = s1.join();
        });
        assert_eq!(woke.load(rt::sync::Ordering::Acquire), 4);
        assert!(sh.with(|l: &Latch| {
            l.wait();
            l.try_wait()
        }));
        Shared::<Latch>::release(sh);
        Ok(())
    });
}

pub(crate) fn latch_t_arrive_worker(
    l: &Latch,
    slots: &Vec<Atomic<u64>>,
    idx: u64,
    n: u64,
    bad: &Atomic<u32>,
) {
    let view_s = slots;
    view_s[idx as usize].store(idx + 1, rt::sync::Ordering::Relaxed);
    l.arrive_and_wait();
    for j in 0u64..n {
        if view_s[j as usize].load(rt::sync::Ordering::Relaxed) != j + 1 {
            bad.store(1, rt::sync::Ordering::Release);
        }
    }
}

#[test]
fn latch_arrive_and_wait_synchronizes_all_4_parties_under_pooltasks() {
    rt::testing::check(|| {
        if !os::fibers_active() && rt::tasks::width() < 2 {
            return Ok(());
        }
        let n: u64 = 4;
        let l = Latch::new(n);
        let slots: Vec<Atomic<u64>> = rt::zeroed_atomic_u64(n);
        let bad = Atomic::<u32>::new(0);
        rt::tasks::scope(|scope_4__| {
            let t0 = {
                let bad = &bad;
                let l = &l;
                let slots = &slots;
                scope_4__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        latch_t_arrive_worker(l, slots, 0, n, bad);
                        Ok(())
                    }
                })
            };
            let t1 = {
                let bad = &bad;
                let l = &l;
                let slots = &slots;
                scope_4__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        latch_t_arrive_worker(l, slots, 1, n, bad);
                        Ok(())
                    }
                })
            };
            let t2 = {
                let bad = &bad;
                let l = &l;
                let slots = &slots;
                scope_4__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        latch_t_arrive_worker(l, slots, 2, n, bad);
                        Ok(())
                    }
                })
            };
            let t3 = {
                let bad = &bad;
                let l = &l;
                let slots = &slots;
                scope_4__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        latch_t_arrive_worker(l, slots, 3, n, bad);
                        Ok(())
                    }
                })
            };
            let _ = t0.join();
            let _ = t1.join();
            let _ = t2.join();
            let _ = t3.join();
        });
        assert!(l.count() == 0 && bad.load(rt::sync::Ordering::Acquire) == 0);
        Ok(())
    });
}

#[test]
fn latch_vm_fibers_wake_promptly_honor_virtual_timeout_and_arrive_and_wait() {
    fn run(seed: u64) -> TestResult {
        if !os::fibers_active() {
            return Ok(());
        }
        rt::tasks::fiber_seed(seed);
        {
            let _layer_7 = rt::tasks::deterministic();

            let l_to = Latch::new(1);
            let t0: u64 = rt::tasks::fiber_now();
            assert!(!l_to.wait_timeout(rt::Duration { ns: 35 * 1_000_000 }));
            assert!(rt::tasks::fiber_now() - t0 >= 35_000_000);
            let l = Latch::new(2);
            let t1: u64 = rt::tasks::fiber_now();
            let (ok, dt) = rt::tasks::scope(|scope_5__| {
                let a = {
                    let l = &l;
                    scope_5__.fork(move || -> Result<_, std::convert::Infallible> {
                        rt::tasks::fiber_sleep(10_000_000);
                        l.count_down();
                        Ok(())
                    })
                };
                let b = {
                    let l = &l;
                    scope_5__.fork(move || -> Result<_, std::convert::Infallible> {
                        rt::tasks::fiber_sleep(20_000_000);
                        l.count_down();
                        Ok(())
                    })
                };
                let got: bool = l.wait_timeout(rt::time::seconds(2));
                let elapsed: u64 = rt::tasks::fiber_now() - t1;
                let _ = a.join();
                let _ = b.join();
                (got, elapsed)
            });
            assert!(ok && dt >= 20_000_000 && dt < 500_000_000);
            let aw = Latch::new(3);
            let s0 = Atomic::<u64>::new(0);
            let s1 = Atomic::<u64>::new(0);
            let s2 = Atomic::<u64>::new(0);
            let bad = Atomic::<u32>::new(0);
            rt::tasks::scope(|scope_6__| {
                let a = {
                    let aw = &aw;
                    let bad = &bad;
                    let s0 = &s0;
                    let s1 = &s1;
                    let s2 = &s2;
                    scope_6__.fork(move || -> Result<_, std::convert::Infallible> {
                        s0.store(1, rt::sync::Ordering::Relaxed);
                        aw.arrive_and_wait();
                        if s1.load(rt::sync::Ordering::Relaxed) != 2
                            || s2.load(rt::sync::Ordering::Relaxed) != 3
                        {
                            bad.store(1, rt::sync::Ordering::Release);
                        };
                        Ok(())
                    })
                };
                let b = {
                    let aw = &aw;
                    let bad = &bad;
                    let s0 = &s0;
                    let s1 = &s1;
                    let s2 = &s2;
                    scope_6__.fork(move || -> Result<_, std::convert::Infallible> {
                        s1.store(2, rt::sync::Ordering::Relaxed);
                        aw.arrive_and_wait();
                        if s0.load(rt::sync::Ordering::Relaxed) != 1
                            || s2.load(rt::sync::Ordering::Relaxed) != 3
                        {
                            bad.store(1, rt::sync::Ordering::Release);
                        };
                        Ok(())
                    })
                };
                s2.store(3, rt::sync::Ordering::Relaxed);
                aw.arrive_and_wait();
                if s0.load(rt::sync::Ordering::Relaxed) != 1
                    || s1.load(rt::sync::Ordering::Relaxed) != 2
                {
                    bad.store(1, rt::sync::Ordering::Release);
                }
                let _ = a.join();
                let _ = b.join();
            });
            assert_eq!(bad.load(rt::sync::Ordering::Acquire), 0);
            Ok(())
        }
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

pub(crate) fn latch_t_poison_now(l: &Latch) {
    let pa = &l.poison;
    let oa = &l.poison_owner;
    let da = &l.done.state;
    let wa = &l.done.wake;
    mutex_poison_at(pa, oa);
    let _ = da.fetch_add(1, rt::sync::Ordering::AcqRel);
    os::wake_all(da);
    let _ = wa.fetch_add(1, rt::sync::Ordering::AcqRel);
    os::wake_all(wa);
}

pub(crate) fn latch_t_interrupted_pub_child(timed: bool, flag_set: bool) {
    let l = Latch::new(1);
    rt::tasks::scope(|scope_8__| {
        let w = {
            let l = &l;
            scope_8__.fork(move || -> Result<_, std::convert::Infallible> {
                if timed {
                    let _ = l.wait_timeout(rt::time::seconds(10));
                    Ok(())
                } else {
                    l.wait();
                    Ok(())
                }
            })
        };
        latch_t_sleep_ms(20);
        // Simulate a trap between `remaining` CAS `1 -> 0` and `done.notify_all()`:
        // `remaining` is 0 while `done` is still unset, then `@__blood_mutex_unwind` poisons
        // `l` and bumps/wakes `done.state`. With `flag_set` the trap lands inside
        // `done.notify_all()`, after it set the flag but before it woke `w`, so the bump moves
        // the word `1 -> 2`. A waiter that parks again outlives the trap child's 5 s alarm.
        l.remaining.store(0, rt::sync::Ordering::Release);
        if flag_set {
            l.done
                .state
                .store(WAIT_FLAG_SET, rt::sync::Ordering::Release);
        }
        latch_t_poison_now(&l);
        let _ = w.join();
        rt::raw::sys::proc_sys::_exit(0);
    });
}

pub(crate) fn latch_t_poisoned_after_notify_child(timed: bool) {
    let l = Latch::new(1);
    l.done.notify_all();
    latch_t_poison_now(&l);
    assert!(
        l.done.state.load(rt::sync::Ordering::Acquire) == 2
            && l.done.wake.load(rt::sync::Ordering::Acquire) == 1
    );
    if timed {
        let _ = l.wait_timeout(rt::time::seconds(10));
    } else {
        latch_wait_slow(&l);
    }
}

pub(crate) fn latch_t_poisoned_op_child(op: u64) {
    let l = Latch::new(1);
    latch_t_poison_now(&l);
    if op == 0 {
        let _ = l.count();
    } else if op == 1 {
        let _ = l.try_wait();
    } else if op == 2 {
        l.count_down();
    } else if op == 3 {
        l.count_down_by(0);
    } else if op == 4 {
        l.wait();
    } else {
        let _ = l.wait_timeout(rt::Duration { ns: 0 * 1_000_000 });
    }
}

#[test]
fn latch_interrupted_count_down_unwind_repair_wakes_parked_waiters_and_poisons_subsequent_ops() {
    rt::testing::check(|| {
        if os::steps() == 0 {
            let saved_depth: u64 = os::tls_get(TLS_EXPORT_DEPTH);
            let saved_head: u64 = os::tls_get(TLS_HELD_MUTEX);
            {
                os::tls_set(TLS_EXPORT_DEPTH, 1);
                let l = Latch::new(2);
                l.count_down();
                assert_eq!(os::tls_get(TLS_HELD_MUTEX), saved_head);
                l.count_down();
                assert_eq!(os::tls_get(TLS_HELD_MUTEX), saved_head);
                l.wait();
                // The unwind node names both wake words, `done.state` and `done.wake`.
                let node = mutex_unwind_blank();
                let node_a: Node = t::node(&node);
                let da = &l.done.state;
                let wa = &l.done.wake;
                let tok: u64 = sync_unwind_link_waking2(
                    node_a,
                    &l.poison,
                    &l.poison_owner,
                    da,
                    os::address(wa),
                    1,
                );
                assert!(tok == saved_head && os::tls_get(TLS_HELD_MUTEX) == node_a.addr());
                assert_eq!(
                    node_a.wake_a().load(rt::sync::Ordering::Acquire),
                    os::address(da)
                );
                assert_eq!(
                    node_a.wake_b().load(rt::sync::Ordering::Acquire),
                    os::address(wa)
                );
                mutex_unwind_leave(tok);
                assert_eq!(os::tls_get(TLS_HELD_MUTEX), saved_head);
            }
            {
                os::tls_set(TLS_HELD_MUTEX, saved_head);
                os::tls_set(TLS_EXPORT_DEPTH, saved_depth);
            }
        }
        {
            for &timed in [false, true].iter() {
                rt::testing::expect_trap_msg("std.sync.mutex_trap_unrecoverable", || {
                    latch_t_interrupted_pub_child(timed, false)
                });
                rt::testing::expect_trap_msg("std.sync.mutex_trap_unrecoverable", || {
                    latch_t_interrupted_pub_child(timed, true)
                });
                rt::testing::expect_trap_msg("std.sync.mutex_trap_unrecoverable", || {
                    latch_t_poisoned_after_notify_child(timed)
                });
            }
            for op in 0u64..6 {
                rt::testing::expect_trap_msg("std.sync.mutex_trap_unrecoverable", || {
                    latch_t_poisoned_op_child(op)
                });
            }
            Ok(())
        }
    });
}
