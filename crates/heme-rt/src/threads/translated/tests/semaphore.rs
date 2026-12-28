use crate::threads::translated::os;
use crate::threads::translated::tests::shim::{rt, *};
use crate::threads::translated::*;

pub(crate) fn sem_t_assert_ps<T: Portable + Shareable>(_x: &T) {}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SemTBoom {
    pub code: u64,
}

pub(crate) fn sem_t_with_early_return(s: &Semaphore) -> u64 {
    rt::sure(s.with_permit(2, || -> Result<_, std::convert::Infallible> {
        if s.available_permits() == 1 {
            return Ok(99);
        }
        Ok(0)
    }))
}

pub trait SemTGate: Send + Sync {
    fn tag(&self) -> u64 {
        rt::service::undefined("SemTGate.tag")
    }
}
pub static SEM_TGATE: rt::service::Service<dyn SemTGate> = rt::service::Service::new();
pub mod sem_tgate {
    use super::*;
    pub fn tag() -> u64 {
        match SEM_TGATE.active() {
            Some(layer) => layer.tag(),
            None => SEM_TGATE.required("SemTGate").tag(),
        }
    }
}

pub struct SemTGateLayer;
impl SemTGateLayer {
    pub fn provide() -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self);
        SEM_TGATE.provide(layer)
    }
}
impl SemTGate for SemTGateLayer {
    fn tag(&self) -> u64 {
        7
    }
}

pub(crate) fn sem_t_needs_helper(s: &Semaphore) -> u64 {
    rt::sure(s.with_permit(1, || -> Result<_, std::convert::Infallible> {
        if s.available_permits() == 2 {
            Ok(sem_tgate::tag())
        } else {
            Ok(0)
        }
    }))
}

pub(crate) fn sem_t_shared_acquire_release(sh: &Shared<Semaphore>, n: u64, count: &Atomic<u64>) {
    sh.with(|s: &Semaphore| {
        s.acquire(n);
        let _ = count.fetch_add(1, rt::sync::Ordering::AcqRel);
        s.release(n);
    });
}

pub(crate) fn sem_t_shared_release_only(sh: &Shared<Semaphore>, n: u64) {
    let owned = sh.share();
    owned.with(|s: &Semaphore| s.release(n));
    Shared::<Semaphore>::release(owned);
}

pub(crate) fn sem_t_with_permit_avail(s: &Semaphore) -> u64 {
    rt::sure(s.with_permit(2, || -> Result<_, std::convert::Infallible> {
        Ok(s.available_permits())
    }))
}

pub(crate) fn sem_t_shared_with_permit(sh: &Shared<Semaphore>) -> u64 {
    sh.with(|s: &Semaphore| sem_t_with_permit_avail(s))
}

pub(crate) fn sem_t_wait_until_ge(counter: &Atomic<u32>, want: u32) {
    let gate = WaitFlag::new();
    for _ in 0u64..500 {
        if counter.load(rt::sync::Ordering::Acquire) >= want {
            break;
        }
        let _ = gate.wait_timeout(1_000_000);
    }
}

pub(crate) fn sem_t_sleep_ms(ms: u64) {
    let gate = WaitFlag::new();
    let _ = gate.wait_timeout(ms * 1_000_000);
}

pub(crate) fn sem_t_overflow_trap_body() {
    let s = Semaphore::new(1);
    s.release(u64::MAX);
}

#[test]
fn semaphore_basics_weighted_permits_n_0_u64_max_zero_heap_allocs_and_shared() {
    rt::testing::check(|| {
        let allocs_before: u64 = heap_allocs();
        let s = Semaphore::new(3);
        assert_eq!(heap_allocs(), allocs_before);
        sem_t_assert_ps::<Semaphore>(&s);
        assert_eq!(s.available_permits(), 3);
        assert!(s.try_acquire(0));
        assert_eq!(s.available_permits(), 3);
        assert!(s.try_acquire_one());
        assert_eq!(s.available_permits(), 2);
        assert!(!s.try_acquire(3));
        assert!(!s.try_acquire(u64::MAX));
        assert_eq!(s.available_permits(), 2);
        assert!(s.try_acquire(2));
        assert_eq!(s.available_permits(), 0);
        assert!(!s.try_acquire_one());
        // n == 0 succeeds immediately even when empty and with zero or negative timeout.
        assert!(s.try_acquire(0));
        s.acquire(0);
        assert!(s.acquire_timeout(0, rt::Duration { ns: 0 * 1_000_000 }));
        assert!(s.acquire_timeout(
            0,
            rt::Duration {
                ns: -50 * 1_000_000
            }
        ));
        assert!(!s.acquire_timeout(1, rt::Duration { ns: 0 * 1_000_000 }));
        assert!(!s.acquire_timeout(
            1,
            rt::Duration {
                ns: -50 * 1_000_000
            }
        ));
        s.release(0);
        assert_eq!(s.available_permits(), 0);
        s.release(u64::MAX);
        assert_eq!(s.available_permits(), u64::MAX);
        s.release(0);
        assert_eq!(s.available_permits(), u64::MAX);
        assert!(s.try_acquire(u64::MAX));
        assert_eq!(s.available_permits(), 0);
        // Shared<Semaphore> support.
        let sh = Shared::<Semaphore>::new(Semaphore::new(5));
        let sh2 = sh.share();
        assert_eq!(sem_t_shared_with_permit(&sh2), 3);
        Shared::<Semaphore>::release(sh2);
        let unwrapped = Shared::<Semaphore>::try_unwrap(sh);
        assert!(
            (match unwrapped {
                Ok(inner) => inner.available_permits() == 5,
                Err(err) => {
                    Shared::<Semaphore>::release(err);
                    false
                }
            })
        );
        Ok(())
    });
}

#[test]
fn semaphore_with_permit_and_try_with_permit_release_on_normal_exit_fail_return_and_needs() {
    rt::testing::check(|| {
        let s = Semaphore::new(3);
        // Infallible closure and needs-using closure.
        let v: u64 = rt::sure(s.with_permit(2, || -> Result<_, std::convert::Infallible> {
            if s.available_permits() == 1 {
                Ok(42)
            } else {
                Ok(0)
            }
        }));
        assert!(v == 42 && s.available_permits() == 3);
        assert!(
            {
                let _layer_3 = SemTGateLayer::provide();

                sem_t_needs_helper(&s)
            } == 7
                && s.available_permits() == 3
        );
        assert!(sem_t_with_early_return(&s) == 99 && s.available_permits() == 3);
        // Zero permits.
        let z: u64 =
            rt::sure(s.with_permit(0, || -> Result<_, std::convert::Infallible> { Ok(11) }));
        assert!(z == 11 && s.available_permits() == 3);
        // Failing closure releases permits via defer.
        let code: u64 = match s.with_permit(3, || -> Result<_, SemTBoom> {
            if s.available_permits() == 0 {
                return Err(SemTBoom { code: 55 });
            }
            Ok(0)
        }) {
            Ok(v) => v,
            Err(SemTBoom { code }) => code,
        };
        assert!(code == 55 && s.available_permits() == 3);
        // try_with_permit.
        let miss: Option<u64> =
            rt::sure(s.try_with_permit(4, || -> Result<_, std::convert::Infallible> { Ok(1) }));
        assert!(matches!(miss, None) && s.available_permits() == 3);
        let hit: Option<u64> = rt::sure(
            s.try_with_permit(2, || -> Result<_, std::convert::Infallible> {
                Ok(s.available_permits())
            }),
        );
        assert!(
            (match hit {
                Some(rem) => rem == 1,
                None => false,
            })
        );
        assert_eq!(s.available_permits(), 3);
        let fail_hit: u64 = match 'try_4: {
            let _ = match s
                .try_with_permit(2, || -> Result<(), SemTBoom> { Err(SemTBoom { code: 88 }) })
            {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(SemTBoom { code }) => code,
        };
        assert!(fail_hit == 88 && s.available_permits() == 3);
        Ok(())
    });
}

#[test]
fn semaphore_release_overflow_traps_without_wrapping() {
    rt::testing::check(|| {
        rt::test::expect_exit(101, sem_t_overflow_trap_body);
        Ok(())
    });
}

#[test]
fn semaphore_acquire_timeout_expires_near_deadline_and_wakes_promptly_on_release() {
    rt::testing::check(|| {
        let s = Semaphore::new(0);
        let t0: u64 = os::monotonic_ns();
        let got: bool = s.acquire_timeout(1, rt::Duration { ns: 25 * 1_000_000 });
        let elapsed: u64 = os::monotonic_ns() - t0;
        assert!(!got);
        assert!(elapsed >= 20_000_000 && elapsed < 1_000_000_000);
        // Spurious wake storm does not cause premature timeout return.
        let seq_addr = &s.seq;
        let stop = Atomic::<u32>::new(0);
        let mut storm_got: bool = true;
        let mut storm_elapsed: u64 = 0;
        rt::tasks::scope(|scope_5__| {
            let spam = {
                let stop = &stop;
                scope_5__.fork(move || -> Result<_, std::convert::Infallible> {
                    while stop.load(rt::sync::Ordering::Acquire) == 0 {
                        os::wake_all(seq_addr);
                    }
                    Ok(())
                })
            };
            let ts: u64 = os::monotonic_ns();
            storm_got = s.acquire_timeout(u64::MAX, rt::Duration { ns: 30 * 1_000_000 });
            storm_elapsed = os::monotonic_ns() - ts;
            stop.store(1, rt::sync::Ordering::Release);
            let _ = spam.join();
        });
        assert!(!storm_got && storm_elapsed >= 20_000_000);
        // Prompt wakeup on release with i64.MAX timeout and payload visibility.
        let payload = Atomic::<u64>::new(0);
        let mut woke_ok: bool = false;
        let sh = Shared::<Semaphore>::new(Semaphore::new(0));
        rt::tasks::scope(|scope_7__| {
            let t = {
                let payload = &payload;
                let sh = &sh;
                scope_7__.fork(move || -> Result<_, std::convert::Infallible> {
                    sem_t_sleep_ms(10);
                    payload.store(0x1234_5678, rt::sync::Ordering::Relaxed);
                    sem_t_shared_release_only(sh, 1);
                    Ok(())
                })
            };
            woke_ok = sh.with(|sem: &Semaphore| sem.acquire_timeout(1, Duration { ns: i64::MAX }));
            let _ = t.join();
        });
        Shared::<Semaphore>::release(sh);
        assert!(woke_ok && payload.load(rt::sync::Ordering::Relaxed) == 0x1234_5678);
        Ok(())
    });
}

#[test]
fn semaphore_weighted_waiter_does_not_strand_unit_waiter_and_batch_release_wakes_all() {
    rt::testing::check(|| {
        let s = Semaphore::new(0);
        let ready = Atomic::<u32>::new(0);
        let unit_done = WaitFlag::new();
        let big_done = Atomic::<u32>::new(0);
        rt::tasks::scope(|scope_8__| {
            let big = {
                let big_done = &big_done;
                let ready = &ready;
                let s = &s;
                scope_8__.fork(move || -> Result<_, std::convert::Infallible> {
                    let _ = ready.fetch_add(1, rt::sync::Ordering::AcqRel);
                    s.acquire(5);
                    big_done.store(1, rt::sync::Ordering::Release);
                    Ok(())
                })
            };
            let small = {
                let ready = &ready;
                let s = &s;
                let unit_done = &unit_done;
                scope_8__.fork(move || -> Result<_, std::convert::Infallible> {
                    let _ = ready.fetch_add(1, rt::sync::Ordering::AcqRel);
                    s.acquire(1);
                    unit_done.notify_all();
                    Ok(())
                })
            };
            sem_t_wait_until_ge(&ready, 2);
            // Releasing 1 while a 5-permit waiter is parked must wake the 1-permit waiter.
            s.release(1);
            assert!(unit_done.wait_timeout(2_000_000_000));
            assert_eq!(big_done.load(rt::sync::Ordering::Acquire), 0);
            s.release(5);
            let _ = small.join();
            let _ = big.join();
        });
        assert!(big_done.load(rt::sync::Ordering::Acquire) == 1 && s.available_permits() == 0);
        // Concurrently arriving weighted waiter must not steal a wake from a parked unit waiter.
        let race_trials: u64 = if os::fibers_active() { 8 } else { 32 };
        {
            for _ in 0u64..race_trials {
                let rs = Semaphore::new(0);
                let small_ready = Atomic::<u32>::new(0);
                let small_done = WaitFlag::new();
                rt::tasks::scope(|scope_10__| {
                    let small = {
                        let rs = &rs;
                        let small_done = &small_done;
                        let small_ready = &small_ready;
                        scope_10__.fork(move || -> Result<_, std::convert::Infallible> {
                            small_ready.store(1, rt::sync::Ordering::Release);
                            rs.acquire(1);
                            small_done.notify_all();
                            Ok(())
                        })
                    };
                    sem_t_wait_until_ge(&small_ready, 1);
                    let big = {
                        let rs = &rs;
                        scope_10__.fork(move || -> Result<_, std::convert::Infallible> {
                            {
                                rs.acquire(5);
                                Ok(())
                            }
                        })
                    };
                    rs.release(1);
                    assert!(small_done.wait_timeout(2_000_000_000));
                    rs.release(5);
                    let _ = small.join();
                    let _ = big.join();
                });
                assert_eq!(rs.available_permits(), 0);
            }
        }
        // Large batch release wakes all 6 parked unit waiters under PoolTasks (needs width >= 2 natively).
        if !os::fibers_active() && rt::tasks::width() < 2 {
            return Ok(());
        }
        let batch = Semaphore::new(0);
        let woke = Atomic::<u32>::new(0);
        rt::tasks::scope(|scope_11__| {
            let a = {
                let batch = &batch;
                let woke = &woke;
                scope_11__.fork(move || -> Result<_, std::convert::Infallible> {
                    batch.acquire(1);
                    let _ = woke.fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(())
                })
            };
            let b = {
                let batch = &batch;
                let woke = &woke;
                scope_11__.fork(move || -> Result<_, std::convert::Infallible> {
                    batch.acquire(1);
                    let _ = woke.fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(())
                })
            };
            let c = {
                let batch = &batch;
                let woke = &woke;
                scope_11__.fork(move || -> Result<_, std::convert::Infallible> {
                    batch.acquire(1);
                    let _ = woke.fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(())
                })
            };
            let d = {
                let batch = &batch;
                let woke = &woke;
                scope_11__.fork(move || -> Result<_, std::convert::Infallible> {
                    batch.acquire(1);
                    let _ = woke.fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(())
                })
            };
            let e = {
                let batch = &batch;
                let woke = &woke;
                scope_11__.fork(move || -> Result<_, std::convert::Infallible> {
                    batch.acquire(1);
                    let _ = woke.fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(())
                })
            };
            let f = {
                let batch = &batch;
                let woke = &woke;
                scope_11__.fork(move || -> Result<_, std::convert::Infallible> {
                    batch.acquire(1);
                    let _ = woke.fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(())
                })
            };
            sem_t_sleep_ms(10);
            batch.release(6);
            let _ = a.join();
            let _ = b.join();
            let _ = c.join();
            let _ = d.join();
            let _ = e.join();
            let _ = f.join();
        });
        assert!(woke.load(rt::sync::Ordering::Acquire) == 6 && batch.available_permits() == 0);
        Ok(())
    });
}

pub(crate) fn sem_t_stress_worker(
    s: &Semaphore,
    in_flight: &Atomic<u64>,
    violation: &Atomic<u32>,
    cap: u64,
    weight: u64,
    iters: u64,
) {
    for i in 0u64..iters {
        if (i & 3) == 0 {
            while !s.acquire_timeout(weight, rt::Duration { ns: 5 * 1_000_000 }) {}
        } else {
            s.acquire(weight);
        }
        let now: u64 = in_flight.fetch_add(weight, rt::sync::Ordering::AcqRel) + weight;
        if now > cap {
            violation.store(1, rt::sync::Ordering::Release);
        }
        rt::tasks::fiber_yield();
        let _ = in_flight.fetch_sub(weight, rt::sync::Ordering::AcqRel);
        s.release(weight);
    }
}

#[test]
fn semaphore_multi_threaded_lost_wake_and_concurrency_cap_stress_pooltasks_shared() {
    rt::testing::check(|| {
        let cap: u64 = 3;
        let s = Semaphore::new(cap);
        let in_flight = Atomic::<u64>::new(0);
        let violation = Atomic::<u32>::new(0);
        let iters: u64 = if os::fibers_active() { 25 } else { 400 };
        rt::tasks::scope(|scope_14__| {
            let t0 = {
                let in_flight = &in_flight;
                let s = &s;
                let violation = &violation;
                scope_14__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        sem_t_stress_worker(s, in_flight, violation, cap, 1, iters);
                        Ok(())
                    }
                })
            };
            let t1 = {
                let in_flight = &in_flight;
                let s = &s;
                let violation = &violation;
                scope_14__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        sem_t_stress_worker(s, in_flight, violation, cap, 1, iters);
                        Ok(())
                    }
                })
            };
            let t2 = {
                let in_flight = &in_flight;
                let s = &s;
                let violation = &violation;
                scope_14__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        sem_t_stress_worker(s, in_flight, violation, cap, 2, iters);
                        Ok(())
                    }
                })
            };
            let t3 = {
                let in_flight = &in_flight;
                let s = &s;
                let violation = &violation;
                scope_14__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        sem_t_stress_worker(s, in_flight, violation, cap, 2, iters);
                        Ok(())
                    }
                })
            };
            let t4 = {
                let in_flight = &in_flight;
                let s = &s;
                let violation = &violation;
                scope_14__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        sem_t_stress_worker(s, in_flight, violation, cap, 3, iters);
                        Ok(())
                    }
                })
            };
            let _ = t0.join();
            let _ = t1.join();
            let _ = t2.join();
            let _ = t3.join();
            let _ = t4.join();
        });
        assert_eq!(violation.load(rt::sync::Ordering::Acquire), 0);
        assert_eq!(in_flight.load(rt::sync::Ordering::Acquire), 0);
        assert_eq!(s.available_permits(), cap);
        // Shared<Semaphore> borrowed via helper across PoolTasks forks.
        let sh = Shared::<Semaphore>::new(Semaphore::new(1));
        let done = Atomic::<u64>::new(0);
        rt::tasks::scope(|scope_15__| {
            let a = {
                let done = &done;
                let sh = &sh;
                scope_15__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        sem_t_shared_acquire_release(sh, 1, done);
                        Ok(())
                    }
                })
            };
            let b = {
                let done = &done;
                let sh = &sh;
                scope_15__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        sem_t_shared_acquire_release(sh, 1, done);
                        Ok(())
                    }
                })
            };
            let c = {
                let done = &done;
                let sh = &sh;
                scope_15__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        sem_t_shared_acquire_release(sh, 1, done);
                        Ok(())
                    }
                })
            };
            let _ = a.join();
            let _ = b.join();
            let _ = c.join();
        });
        assert_eq!(done.load(rt::sync::Ordering::Acquire), 3);
        Shared::<Semaphore>::release(sh);
        Ok(())
    });
}

#[test]
fn semaphore_vm_fibers_wake_promptly_on_weighted_release_and_honor_virtual_timeout() {
    fn run(seed: u64) -> TestResult {
        if !os::fibers_active() {
            return Ok(());
        }
        rt::tasks::fiber_seed(seed);
        {
            let _layer_19 = rt::tasks::deterministic();

            // Timeout expires at virtual deadline.
            let s_to = Semaphore::new(0);
            let t0: u64 = rt::tasks::fiber_now();
            assert!(!s_to.acquire_timeout(2, rt::Duration { ns: 40 * 1_000_000 }));
            assert!(rt::tasks::fiber_now() - t0 >= 40_000_000);
            // Prompt wake on weighted release across fibers.
            let s = Semaphore::new(0);
            let t1: u64 = rt::tasks::fiber_now();
            let (ok_big, ok_small, dt) = rt::tasks::scope(|scope_16__| {
                let rel = {
                    let s = &s;
                    scope_16__.fork(move || -> Result<_, std::convert::Infallible> {
                        rt::tasks::fiber_sleep(10_000_000);
                        s.release(1);
                        rt::tasks::fiber_sleep(10_000_000);
                        s.release(3);
                        Ok(())
                    })
                };
                let sm = {
                    let s = &s;
                    scope_16__.fork(move || -> Result<_, std::convert::Infallible> {
                        let _ = s.acquire_timeout(
                            1,
                            rt::Duration {
                                ns: 2000 * 1_000_000,
                            },
                        );
                        Ok(())
                    })
                };
                let got_big: bool = s.acquire_timeout(
                    3,
                    rt::Duration {
                        ns: 2000 * 1_000_000,
                    },
                );
                let elapsed: u64 = rt::tasks::fiber_now() - t1;
                let _ = sm.join();
                let _ = rel.join();
                (got_big, s.available_permits() == 0, elapsed)
            });
            assert!(ok_big && ok_small && dt >= 20_000_000 && dt < 500_000_000);
            // Spurious wake does not terminate acquire_timeout early before release.
            let sp = Semaphore::new(0);
            let sp_addr = &sp.seq;
            let ts: u64 = rt::tasks::fiber_now();
            let (sp_ok, sp_dt) = rt::tasks::scope(|scope_17__| {
                let w = {
                    let sp = &sp;
                    scope_17__.fork(move || -> Result<_, std::convert::Infallible> {
                        rt::tasks::fiber_sleep(10_000_000);
                        os::wake_all(sp_addr);
                        rt::tasks::fiber_sleep(20_000_000);
                        sp.release(2);
                        Ok(())
                    })
                };
                let got: bool = sp.acquire_timeout(
                    2,
                    rt::Duration {
                        ns: 2000 * 1_000_000,
                    },
                );
                let elapsed: u64 = rt::tasks::fiber_now() - ts;
                let _ = w.join();
                (got, elapsed)
            });
            assert!(sp_ok && sp_dt >= 30_000_000 && sp_dt < 500_000_000);
            // Untimed acquire across VM fibers.
            let su = Semaphore::new(0);
            rt::tasks::scope(|scope_18__| {
                let w = {
                    let su = &su;
                    scope_18__.fork(move || -> Result<_, std::convert::Infallible> {
                        rt::tasks::fiber_yield();
                        su.release(2);
                        Ok(())
                    })
                };
                su.acquire(2);
                let _ = w.join();
            });
            assert_eq!(su.available_permits(), 0);
            Ok(())
        }
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

#[test]
fn semaphore_vm_fibers_arm_a_single_timer_for_long_timeouts_and_zero_timers_for_unbounded_waits() {
    fn run(seed: u64) -> TestResult {
        if !os::fibers_active() {
            return Ok(());
        }
        rt::tasks::fiber_seed(seed);
        {
            let _layer_22 = rt::tasks::deterministic();

            // A 1-hour virtual timeout for u64.MAX must arm only a single timer fiber (not 72,000
            // 50 ms slices), completing cleanly without exhausting the VM fiber budget.
            let s_hr = Semaphore::new(0x8000_0000);
            let t_hr: u64 = rt::tasks::fiber_now();
            assert!(!s_hr.acquire_timeout(u64::MAX, rt::time::nanos(3_600_000_000_000)));
            assert!(rt::tasks::fiber_now() - t_hr >= 3_600_000_000_000);
            assert_eq!(s_hr.available_permits(), 0x8000_0000);
            // Zero and negative timeouts return immediately without arming a timer or advancing virtual time.
            let s_z = Semaphore::new(2);
            let t_z: u64 = rt::tasks::fiber_now();
            assert!(!s_z.acquire_timeout(3, rt::time::nanos(0)));
            assert!(!s_z.acquire_timeout(3, Duration { ns: -5 }));
            assert!(s_z.acquire_timeout(2, rt::time::nanos(0)));
            assert_eq!(rt::tasks::fiber_now(), t_z);
            // Under VM fibers, unbounded `sem_park_once` parks with `.None` (0 timers) and does not
            // return early after the 50 ms native wrap slice; it waits until explicitly woken.
            let spk = Semaphore::new(0);
            let spk_addr = &spk.seq;
            let t_pk: u64 = rt::tasks::fiber_now();
            rt::tasks::scope(|scope_20__| {
                let w = {
                    let spk = &spk;
                    scope_20__.fork(move || -> Result<_, std::convert::Infallible> {
                        rt::tasks::fiber_sleep(3_600_000_000_000);
                        let _ = spk.seq.fetch_add(1, rt::sync::Ordering::SeqCst);
                        os::wake_all(spk_addr);
                        Ok(())
                    })
                };
                sem_park_once(spk_addr, 0, true);
                assert!(rt::tasks::fiber_now() - t_pk >= 3_600_000_000_000);
                let _ = w.join();
            });
            // Unbounded `acquire` waiting across 1 virtual hour spawns 0 timer fibers and wakes on release.
            let su = Semaphore::new(0);
            let t_u: u64 = rt::tasks::fiber_now();
            rt::tasks::scope(|scope_21__| {
                let rel = {
                    let su = &su;
                    scope_21__.fork(move || -> Result<_, std::convert::Infallible> {
                        rt::tasks::fiber_sleep(3_600_000_000_000);
                        su.release(4);
                        Ok(())
                    })
                };
                su.acquire(4);
                assert!(rt::tasks::fiber_now() - t_u >= 3_600_000_000_000);
                let _ = rel.join();
            });
            assert_eq!(su.available_permits(), 0);
            Ok(())
        }
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

pub(crate) fn sem_t_hold_permit(s: &Semaphore, entered: &WaitFlag, done: &WaitFlag) {
    let _ = rt::sure(s.with_permit(1, || -> Result<_, std::convert::Infallible> {
        entered.notify_all();
        assert!(done.wait_timeout(2_000_000_000));
        Ok(1)
    }));
}

#[test]
fn semaphore_nonblocking_try_acquire_try_with_permit_and_zero_timeout_never_block_or_fail_spuriously()
 {
    rt::testing::check(|| {
        let s = Semaphore::new(5);
        assert!(s.try_acquire(0));
        assert!(s.acquire_timeout(0, rt::time::nanos(0)));
        assert!(s.acquire_timeout(0, Duration { ns: -1 }));
        assert!(!s.try_acquire(6));
        assert!(!s.acquire_timeout(6, rt::time::nanos(0)));
        assert!(matches!(
            rt::sure(s.try_with_permit(6, || -> Result<_, std::convert::Infallible> { Ok(1) })),
            None
        ));
        assert_eq!(s.available_permits(), 5);
        // Repeated nonblocking calls must always succeed when permits >= n.
        for _ in 0u64..16 {
            assert!(s.try_acquire_one());
            assert!(s.acquire_timeout(2, rt::time::nanos(0)));
            let got: Option<u64> = rt::sure(s.try_with_permit(
                2,
                || -> Result<_, std::convert::Infallible> {
                    assert!(!s.try_acquire_one());
                    assert!(!s.acquire_timeout(1, rt::time::nanos(0)));
                    assert!(matches!(
                        rt::sure(
                            s.try_with_permit(1, || -> Result<_, std::convert::Infallible> {
                                Ok(9)
                            })
                        ),
                        None
                    ));
                    Ok(42)
                },
            ));
            assert!(matches!(got, Some(42)));
            s.release(3);
        }
        assert_eq!(s.available_permits(), 5);
        // Huge boundary: u64.MAX - 1 permits cannot satisfy u64.MAX, can satisfy u64.MAX - 1.
        let big = Semaphore::new(u64::MAX - 1);
        assert!(!big.try_acquire(u64::MAX));
        assert!(!big.acquire_timeout(u64::MAX, rt::time::nanos(0)));
        assert!(big.try_acquire(u64::MAX - 1));
        assert_eq!(big.available_permits(), 0);
        // Nonblocking callers succeed concurrently while another thread holds a `with_permit` guard.
        if !os::fibers_active() {
            let conc = Semaphore::new(2);
            let entered = WaitFlag::new();
            let done = WaitFlag::new();
            rt::tasks::scope(|scope_24__| {
                let holder = {
                    let conc = &conc;
                    let done = &done;
                    let entered = &entered;
                    scope_24__.fork(move || -> Result<_, std::convert::Infallible> {
                        {
                            sem_t_hold_permit(conc, entered, done);
                            Ok(())
                        }
                    })
                };
                assert!(entered.wait_timeout(2_000_000_000));
                assert!(!conc.try_acquire(2));
                assert!(conc.acquire_timeout(1, rt::time::nanos(0)));
                assert!(!conc.try_acquire(1));
                conc.release(1);
                let r = rt::sure(
                    conc.try_with_permit(1, || -> Result<_, std::convert::Infallible> { Ok(7) }),
                );
                assert!(matches!(r, Some(7)));
                done.notify_all();
                let _ = holder.join();
            });
            assert_eq!(conc.available_permits(), 2);
        };
        Ok(())
    });
}

pub(crate) fn sem_t_replay_unwind_head(expected_head: u64) -> u64 {
    let cur: u64 = os::tls_get(TLS_HELD_MUTEX);
    assert!(cur != 0 && cur == expected_head);
    let prev: u64 =
        t::word::<u64>(cur.wrapping_add(MUTEX_NODE_PREV)).load(rt::sync::Ordering::Acquire);
    let sa = t::word::<u64>(cur.wrapping_add(MUTEX_NODE_STATE)).load(rt::sync::Ordering::Acquire);
    let oa = t::word::<u64>(cur.wrapping_add(MUTEX_NODE_OWNER)).load(rt::sync::Ordering::Acquire);
    let wa: u64 =
        t::word::<u64>(cur.wrapping_add(MUTEX_NODE_WAKE_A)).load(rt::sync::Ordering::Acquire);
    let wb: u64 =
        t::word::<u64>(cur.wrapping_add(MUTEX_NODE_WAKE_B)).load(rt::sync::Ordering::Acquire);
    mutex_poison_at(t::word::<u32>(sa), t::word::<u64>(oa));
    if wa != 0 {
        let _ = t::word::<u32>(wa).fetch_add(1, rt::sync::Ordering::AcqRel);
        os::wake_all(t::word::<u32>(wa));
    }
    if wb != 0 {
        let _ = t::word::<u32>(wb).fetch_add(1, rt::sync::Ordering::AcqRel);
        os::wake_all(t::word::<u32>(wb));
    }
    os::tls_set(TLS_HELD_MUTEX, prev);
    cur
}

pub(crate) fn sem_t_poison_now(s: &Semaphore) {
    let pa = &s.poison;
    let oa = &s.poison_owner;
    let sa = &s.seq;
    mutex_poison_at(pa, oa);
    let _ = sa.fetch_add(1, rt::sync::Ordering::AcqRel);
    os::wake_all(sa);
}

pub(crate) fn sem_t_poisoned_peer_body(s: &Semaphore, timed: bool, saved_head: u64) -> u64 {
    // Verify the live unwind node linked by `with_permit` / `try_with_permit` before introducing
    // linear `peer`, then replay `@__blood_mutex_unwind` and bypass skipped `defer`s via `_exit`
    // only if the peer somehow failed to trap.
    let head: u64 = os::tls_get(TLS_HELD_MUTEX);
    assert!(head != saved_head);
    assert_eq!(
        t::word::<u64>(head.wrapping_add(MUTEX_NODE_STATE)).load(rt::sync::Ordering::Acquire),
        os::address(&s.poison)
    );
    assert_eq!(
        t::word::<u64>(head.wrapping_add(MUTEX_NODE_OWNER)).load(rt::sync::Ordering::Acquire),
        os::address(&s.poison_owner)
    );
    assert_eq!(
        t::word::<u64>(head.wrapping_add(MUTEX_NODE_WAKE_A)).load(rt::sync::Ordering::Acquire),
        os::address(&s.seq)
    );
    assert_eq!(
        t::word::<u64>(head.wrapping_add(MUTEX_NODE_WAKE_B)).load(rt::sync::Ordering::Acquire),
        0
    );
    rt::tasks::scope(|scope_25__| {
        let peer = scope_25__.fork(move || -> Result<_, std::convert::Infallible> {
            if timed {
                let _ = s.acquire_timeout(1, rt::time::seconds(10));
                Ok(())
            } else {
                s.acquire(1);
                Ok(())
            }
        });
        sem_t_sleep_ms(30);
        let _ = sem_t_replay_unwind_head(head);
        let _ = peer.join();
        rt::raw::sys::proc_sys::_exit(0);
    });
    0
}

pub(crate) fn sem_t_poison_aba_child() {
    // Waiter observed `expected = 0` before pausing across `2^32 - 1` `seq` bumps, then a
    // trapping `with_permit` poisons `s` and bumps `seq` `0xFFFF_FFFF -> 0` back onto `expected`.
    // The bounded native park slice must wake and let the retry trap instead of sleeping forever.
    let s = Semaphore::new(0);
    let expected: u32 = 0;
    s.seq.store(0xFFFF_FFFF, rt::sync::Ordering::Release);
    sem_t_poison_now(&s);
    assert_eq!(s.seq.load(rt::sync::Ordering::Acquire), expected);
    let t0: u64 = os::monotonic_ns();
    sem_park_once(&s.seq, expected, false);
    let dt: u64 = os::monotonic_ns() - t0;
    assert!(dt >= 25_000_000 && dt < 2_000_000_000);
    s.acquire(5);
}

pub(crate) fn sem_t_poisoned_peer_child(timed: bool, use_try_with: bool) {
    let s = Semaphore::new(1);
    let saved_depth: u64 = os::tls_get(TLS_EXPORT_DEPTH);
    let saved_head: u64 = os::tls_get(TLS_HELD_MUTEX);
    {
        os::tls_set(TLS_EXPORT_DEPTH, 1);
        if use_try_with {
            let _ = rt::sure(
                s.try_with_permit(1, || -> Result<_, std::convert::Infallible> {
                    Ok(sem_t_poisoned_peer_body(&s, timed, saved_head))
                }),
            );
        } else {
            let _ = rt::sure(s.with_permit(1, || -> Result<_, std::convert::Infallible> {
                Ok(sem_t_poisoned_peer_body(&s, timed, saved_head))
            }));
        }
    }
    {
        os::tls_set(TLS_HELD_MUTEX, saved_head);
        os::tls_set(TLS_EXPORT_DEPTH, saved_depth);
    }
}

pub(crate) fn sem_t_poisoned_op_child(op: u64) {
    let s = Semaphore::new(2);
    sem_t_poison_now(&s);
    if op == 0 {
        let _ = s.available_permits();
    } else if op == 1 {
        let _ = s.try_acquire(1);
    } else if op == 2 {
        let _ = s.try_acquire(0);
    } else if op == 3 {
        s.acquire(0);
    } else if op == 4 {
        let _ = s.acquire_timeout(0, rt::Duration { ns: 1 * 1_000_000 });
    } else if op == 5 {
        s.release(1);
    } else if op == 6 {
        s.release(0);
    } else if op == 7 {
        let _ = rt::sure(s.with_permit(0, || -> Result<_, std::convert::Infallible> { Ok(1) }));
    } else if op == 8 {
        let _ = rt::sure(s.try_with_permit(0, || -> Result<_, std::convert::Infallible> { Ok(1) }));
    } else if op == 9 {
        let _ = s.acquire_timeout(1, rt::time::nanos(0));
    } else {
        let _ = s.acquire_timeout(1, rt::Duration { ns: 10 * 1_000_000 });
    }
}

#[test]
fn semaphore_seq_wraps_via_fetch_add_and_native_park_slice_bounds_simulated_2_32_wrap() {
    rt::testing::check(|| {
        let s = Semaphore::new(0);
        // With 0 waiters, `release` does not bump `seq`.
        s.release(1);
        assert_eq!(s.seq.load(rt::sync::Ordering::Acquire), 0);
        assert!(s.try_acquire(1));
        // Position `seq` at `u32.MAX` with a parked waiter; `release` wraps `seq` to `0` via
        // `fetch_add` and wakes the waiter immediately.
        s.seq.store(0xFFFF_FFFF, rt::sync::Ordering::Release);
        rt::tasks::scope(|scope_27__| {
            let w = {
                let s = &s;
                scope_27__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        s.acquire(1);
                        Ok(())
                    }
                })
            };
            for _ in 0u64..1000 {
                if s.waiters.load(rt::sync::Ordering::Acquire) >= 1 {
                    break;
                }
                sem_t_sleep_ms(1);
            }
            assert!(s.waiters.load(rt::sync::Ordering::Acquire) >= 1);
            s.release(1);
            let _ = w.join();
        });
        assert_eq!(s.available_permits(), 0);
        assert_eq!(s.seq.load(rt::sync::Ordering::Acquire), 0);
        // Natively, `sem_park_once` returns within the bounded slice even when `expected` matches
        // `*seq_addr` (simulating an exact `2^32` wrap while suspended before parking).
        if !os::fibers_active() {
            let sa = &s.seq;
            let t0: u64 = os::monotonic_ns();
            sem_park_once(sa, 0, false);
            let dt: u64 = os::monotonic_ns() - t0;
            assert!(dt >= 25_000_000 && dt < 2_000_000_000);
        };
        Ok(())
    });
}

#[test]
#[ignore = "a scope inside of an export waits for the recovery"]
fn semaphore_with_permit_and_try_with_permit_link_unwind_nodes_lifo_and_clean_up_on_exit() {
    rt::testing::check(|| {
        if os::fibers_active() || os::steps() != 0 {
            return Ok(());
        }
        let s = Semaphore::new(3);
        let saved_depth: u64 = os::tls_get(TLS_EXPORT_DEPTH);
        let saved_head: u64 = os::tls_get(TLS_HELD_MUTEX);
        let end_29__ = {
            os::tls_set(TLS_EXPORT_DEPTH, 1);
            // Raw operations, n == 0, and missed try_with_permit leave TLS_HELD_MUTEX untouched.
            assert!(s.try_acquire(1));
            assert_eq!(os::tls_get(TLS_HELD_MUTEX), saved_head);
            s.release(1);
            assert_eq!(os::tls_get(TLS_HELD_MUTEX), saved_head);
            s.acquire(1);
            assert_eq!(os::tls_get(TLS_HELD_MUTEX), saved_head);
            s.release(1);
            assert_eq!(os::tls_get(TLS_HELD_MUTEX), saved_head);
            let z_head: u64 =
                rt::sure(s.with_permit(0, || -> Result<_, std::convert::Infallible> {
                    Ok(os::tls_get(TLS_HELD_MUTEX))
                }));
            assert_eq!(z_head, saved_head);
            assert!(matches!(
                rt::sure(s.try_with_permit(4, || -> Result<_, std::convert::Infallible> { Ok(1) })),
                None
            ));
            assert_eq!(os::tls_get(TLS_HELD_MUTEX), saved_head);
            // Nested with_permit links two distinct nodes in LIFO order and restores both.
            let (h_out, h_in, h_in_prev) =
                rt::sure(s.with_permit(1, || -> Result<_, std::convert::Infallible> {
                    let outer: u64 = os::tls_get(TLS_HELD_MUTEX);
                    let (inner, prev) =
                        rt::sure(s.with_permit(1, || -> Result<_, std::convert::Infallible> {
                            let cur: u64 = os::tls_get(TLS_HELD_MUTEX);
                            Ok((
                                cur,
                                t::word::<u64>(cur.wrapping_add(MUTEX_NODE_PREV))
                                    .load(rt::sync::Ordering::Acquire),
                            ))
                        }));
                    assert_eq!(os::tls_get(TLS_HELD_MUTEX), outer);
                    Ok((outer, inner, prev))
                }));
            assert!(h_out != saved_head && h_in != h_out && h_in_prev == h_out);
            assert_eq!(os::tls_get(TLS_HELD_MUTEX), saved_head);
            assert_eq!(s.available_permits(), 3);
            // Failing callback pops its unwind node without poisoning.
            let caught: u64 = match 'try_30: {
                let _ = match s.try_with_permit(2, || -> Result<(), SemTBoom> {
                    assert!(os::tls_get(TLS_HELD_MUTEX) != saved_head);
                    Err(SemTBoom { code: 9 })
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_30 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(SemTBoom { code }) => code,
            };
            assert!(
                caught == 9
                    && os::tls_get(TLS_HELD_MUTEX) == saved_head
                    && s.available_permits() == 3
            );
            // Slow-path `with_permit` (waits before acquiring) keeps node linked inside body and pops after.
            let empty = Semaphore::new(0);
            rt::tasks::scope(|scope_31__| {
                let rel = {
                    let empty = &empty;
                    scope_31__.fork(move || -> Result<_, std::convert::Infallible> {
                        sem_t_sleep_ms(10);
                        empty.release(1);
                        Ok(())
                    })
                };
                let slow_h: u64 = rt::sure(
                    empty.with_permit(1, || -> Result<_, std::convert::Infallible> {
                        Ok(os::tls_get(TLS_HELD_MUTEX))
                    }),
                );
                assert!(slow_h != saved_head);
                let _ = rel.join();
            });
            assert!(os::tls_get(TLS_HELD_MUTEX) == saved_head && empty.available_permits() == 1);
            Ok(())
        };
        {
            os::tls_set(TLS_HELD_MUTEX, saved_head);
            os::tls_set(TLS_EXPORT_DEPTH, saved_depth);
        }
        end_29__
    });
}

#[test]
#[ignore = "a scope inside of an export waits for the recovery"]
fn semaphore_unwind_repair_wakes_parked_waiters_and_poisons_all_subsequent_operations() {
    rt::testing::check(|| {
        rt::testing::expect_trap_msg("std.sync.mutex_trap_unrecoverable", || {
            sem_t_poisoned_peer_child(false, false)
        });
        rt::testing::expect_trap_msg("std.sync.mutex_trap_unrecoverable", || {
            sem_t_poisoned_peer_child(true, false)
        });
        rt::testing::expect_trap_msg("std.sync.mutex_trap_unrecoverable", || {
            sem_t_poisoned_peer_child(false, true)
        });
        rt::testing::expect_trap_msg("std.sync.mutex_trap_unrecoverable", || {
            sem_t_poisoned_peer_child(true, true)
        });
        rt::testing::expect_trap_msg("std.sync.mutex_trap_unrecoverable", || {
            sem_t_poison_aba_child()
        });
        for op in 0u64..11 {
            rt::testing::expect_trap_msg("std.sync.mutex_trap_unrecoverable", || {
                sem_t_poisoned_op_child(op)
            });
        }
        Ok(())
    });
}

#[test]
fn semaphore_timed_wait_budget_terminates_on_stalled_zero_and_backward_clocks() {
    rt::testing::check(|| {
        // Normal advancing clock clamps to SEM_WRAP_SLICE_NS (50 ms) and charges exact elapsed time.
        let b0 = sync_wait_budget_start(120_000_000, 1_000);
        let (b1, step1, nap1) = sem_wait_next_step(b0, 1_000, 0);
        assert!(step1 == SEM_WRAP_SLICE_NS && nap1 == 0);
        let (b2, step2, nap2) = sem_wait_next_step(b1, 50_001_000, step1);
        assert!(step2 == SEM_WRAP_SLICE_NS && nap2 == 0);
        let (b3, step3, nap3) = sem_wait_next_step(b2, 100_001_000, step2);
        assert!(step3 == 20_000_000 && nap3 == 0);
        let (_, step4, nap4) = sem_wait_next_step(b3, 120_001_000, step3);
        assert!(step4 == 0 && nap4 == 0);
        // Stalled clock drains 120 ms in three completed slices (50, 50, 20 ms) and stops.
        let st0 = sync_wait_budget_start(120_000_000, 5_000);
        let (st1, ss1, _) = sem_wait_next_step(st0, 5_000, 0);
        assert_eq!(ss1, 50_000_000);
        let (st2, ss2, _) = sem_wait_next_step(st1, 5_000, ss1);
        assert_eq!(ss2, 50_000_000);
        // Backward clock reading and later catch-up to already-charged time neither grow nor
        // double-charge the remaining budget.
        let (st3, ss3, _) = sem_wait_next_step(st2, 100, ss2);
        assert_eq!(ss3, 20_000_000);
        let (st4, ss4, _) = sem_wait_next_step(st3, 100_005_000, 0);
        assert_eq!(ss4, 20_000_000);
        let (_, ss5, _) = sem_wait_next_step(st4, 100_005_000, ss4);
        assert_eq!(ss5, 0);
        // Zero baseline stays sleep-only: a transient 0 -> T recovery does not drain on a prompt wake.
        let z0 = sync_wait_budget_start(60_000_000, 0);
        let (z1, zs1, _) = sem_wait_next_step(z0, 1_000_000_000, 0);
        assert!(zs1 == 50_000_000 && sync_wait_budget_rem(z1) == 60_000_000);
        let (z2, zs2, _) = sem_wait_next_step(z1, 0, zs1);
        assert_eq!(zs2, 10_000_000);
        let (_, zs3, _) = sem_wait_next_step(z2, 0, zs2);
        assert_eq!(zs3, 0);
        // Continuous zero-sleep wake storm on a stalled clock triggers the first bounded nap on the
        // 64th consecutive zero-sleep return and terminates.
        let nap_cap = WAIT_FALLBACK_INIT_NS;
        let mut cur = sync_wait_budget_start(nap_cap * 2 + 50_000, 9_000);
        let mut naps: u64 = 0;
        let mut first_nap_at: u64 = 0;
        let mut iters: u64 = 0;
        let mut slept: u64 = 0;
        while iters < 500 {
            let (next, step, nap) = sem_wait_next_step(cur, 9_000, slept);
            cur = next;
            if step == 0 {
                break;
            }
            iters += 1;
            if nap != 0 {
                if first_nap_at == 0 {
                    first_nap_at = iters;
                }
                naps += 1;
                slept = nap;
            } else {
                slept = 0;
            }
        }
        assert!(sync_wait_budget_rem(cur) == 0 && naps == 3 && first_nap_at == 64);
        // Overflow boundary at std.u64.MAX does not trap.
        let mx = sync_wait_budget_start(u64::MAX, u64::MAX);
        let (mx1, mxs1, _) = sem_wait_next_step(mx, 0, 0);
        assert_eq!(mxs1, SEM_WRAP_SLICE_NS);
        let (mx2, mxs2, _) = sem_wait_next_step(mx1, 0, u64::MAX);
        assert!(mxs2 == 0 && sync_wait_budget_rem(mx2) == 0);
        Ok(())
    });
}
