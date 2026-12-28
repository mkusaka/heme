use crate::threads::translated::os;
#[allow(unused_imports)]
use crate::threads::translated::tests::shim3::{cgroup_fifo_sys, rt, *};
use crate::threads::translated::*;
use crate::threads::translated::{BlockKind, BlockToken};

/// The wave's worker: each thread maps its share with nothing shared between them.
pub(crate) fn wave_square(x: u64) -> u64 {
    x * x
}

/// `n` items `0..n`: the input every wave below maps.
pub(crate) fn wave_items(n: u64) -> Vec<u64> {
    let mut v: Vec<u64> = Vec::new();
    for i in 0u64..n {
        v.push(i);
    }
    v
}

pub(crate) fn wave(items: &[u64]) -> Vec<u64> {
    {
        let off__ = os::on_pool();
        rt::tasks::par_map(items, |&x| wave_square(x))
    }
}

/// A 2-item wave forks both runs and may spawn one worker for each: the caller is never credited
/// with running a forked job itself, since it could park somewhere other than `pool_wait` (#210).
#[test]
fn par_map_0_1_item_waves_spawn_zero_workers_and_a_2_item_wave_spawns_at_most_two_workers() {
    rt::testing::check(|| {
        let none: Vec<u64> = Vec::new();
        let empty: Vec<u64> = wave(&none);
        assert!(empty.is_empty() && pool_state() == POOL_IDLE);
        let one: Vec<u64> = vec![7];
        let out: Vec<u64> = wave(&one);
        assert!(out.len() == 1 && out[0] == 49 && pool_state() == POOL_IDLE);
        let two: Vec<u64> = vec![3, 5];
        let out2: Vec<u64> = wave(&two);
        assert!(out2.len() == 2 && out2[0] == 9 && out2[1] == 25);
        if rt::tasks::width() >= 2 {
            let sp2: u64 = pool_at(POOL_SPAWNED_OFF)
                .r64()
                .load(rt::sync::Ordering::Acquire);
            assert!(sp2 >= 2 && sp2 <= 3);
        };
        Ok(())
    });
}

pub(crate) fn cold_barrier_leaf(arrived: &Atomic<u32>, gate: &WaitFlag) {
    let prev: u32 = arrived.fetch_add(1, rt::sync::Ordering::AcqRel);
    if prev + 1 == 4 {
        gate.notify_all();
        return;
    }
    let _ = gate.wait_timeout(5_000_000_000);
}

pub(crate) fn cold_barrier_branch(arrived: &Atomic<u32>, gate: &WaitFlag) {
    rt::tasks::scope(|scope_2__| {
        let a = scope_2__.fork(move || -> Result<_, std::convert::Infallible> {
            {
                cold_barrier_leaf(arrived, gate);
                Ok(())
            }
        });
        let b = scope_2__.fork(move || -> Result<_, std::convert::Infallible> {
            {
                cold_barrier_leaf(arrived, gate);
                Ok(())
            }
        });
        let _ = a.join();
        let _ = b.join();
    });
}

/// Regression: cold (unwarmed) nested 4-leaf `PoolTasks` barrier must spawn enough detached workers
/// rather than deadlocking at `POOL_SPAWNED_OFF <= 2` (runs before any 64-item `par_map` warmup).
#[test]
fn pooltasks_cold_nested_4_leaf_scope_barrier_spawns_workers_instead_of_deadlocking() {
    rt::testing::check(|| {
        if rt::tasks::width() < 4 {
            return Ok(());
        }
        let before_sp: u64 = pool_at(POOL_SPAWNED_OFF)
            .r64()
            .load(rt::sync::Ordering::Acquire);
        assert!(before_sp <= 2);
        let arrived = Atomic::<u32>::new(0);
        let gate = WaitFlag::new();
        {
            let off__ = os::on_pool();
            rt::tasks::scope(|scope_3__| {
                let left = {
                    let arrived = &arrived;
                    let gate = &gate;
                    scope_3__.fork(move || -> Result<_, std::convert::Infallible> {
                        {
                            cold_barrier_branch(arrived, gate);
                            Ok(())
                        }
                    })
                };
                let right = {
                    let arrived = &arrived;
                    let gate = &gate;
                    scope_3__.fork(move || -> Result<_, std::convert::Infallible> {
                        {
                            cold_barrier_branch(arrived, gate);
                            Ok(())
                        }
                    })
                };
                let _ = left.join();
                let _ = right.join();
            });
        }
        let got: u32 = Atomic::<u32>::into_inner(arrived);
        WaitFlag::close(gate);
        assert_eq!(got, 4);
        Ok(())
    });
}

/// A hundred waves in a row: each scope's exit waits for every run, so no wave reads the one
/// before it.
#[test]
fn par_map_a_hundred_waves_of_64_items_map_every_item_once_in_order() {
    rt::testing::check(|| {
        let items = wave_items(64);
        let started: u64 = os::monotonic_ns();
        let mut acc: u64 = 0;
        for _ in 0u64..100 {
            let outs: Vec<u64> = wave(&items);
            assert_eq!(outs.len() as u64, 64);
            for i in 0u64..64 {
                assert_eq!(outs[i as usize], i * i);
            }
            acc = acc + outs[63];
        }
        assert_eq!(acc, 396900);
        assert!(os::monotonic_ns() - started < 5000000000);
        Ok(())
    });
}

/// Windows `WaitOnAddress` millisecond slice clamping rounds sub-millisecond waits up to 1 ms
/// and caps large waits at `0x7FFF_FFFF` (never `0` and never `INFINITE`).
#[test]
fn win_wait_chunk_ms_rounds_up_and_clamps_to_1_0x7fff_ffff_without_overflow() {
    rt::testing::check(|| {
        assert_eq!(win_wait_chunk_ms(1), 1);
        assert_eq!(win_wait_chunk_ms(999_999), 1);
        assert_eq!(win_wait_chunk_ms(1_000_000), 1);
        assert_eq!(win_wait_chunk_ms(1_000_001), 2);
        assert_eq!(win_wait_chunk_ms(5_000_000_000), 5000);
        assert_eq!(win_wait_chunk_ms(WIN_WAIT_MAX_NS), WIN_WAIT_MAX_MS);
        assert_eq!(win_wait_chunk_ms(0xFFFF_FFFF_FFFF_FFFF), WIN_WAIT_MAX_MS);
        Ok(())
    });
}

/// The pool starts once per process, sized from the CPUs it may run on (at most `POOL_SLOTS`), the
/// starting thread in slot 0; the header words it publishes survive a second wave.
#[test]
fn the_pool_starts_once_sized_from_the_cpus_this_process_may_use_and_keeps_its_header() {
    rt::testing::check(|| {
        let items = wave_items(8);
        let first: Vec<u64> = wave(&items);
        assert!(first.len() == 8 && first[7] == 49);
        let width = rt::tasks::width();
        let cpus = cpu_count();
        let limit = os::root(ROOT_POOL_LIMIT).load(rt::sync::Ordering::Acquire);
        let max_width = pool_base_want(cpus, limit).min(pool_carrier_cap(cpus));
        assert!(width >= 1 && width <= max_width);
        if pool_state() == POOL_RUNNING {
            let me: u64 = rt::os::current_pid() as u64;
            assert_eq!(
                pool_at(POOL_PID_OFF)
                    .r64()
                    .load(rt::sync::Ordering::Acquire),
                me
            );
            assert_eq!(pool_ld(pool_at(POOL_BASE_TARGET_OFF)), max_width);
        }
        let second: Vec<u64> = wave(&items);
        let width2 = rt::tasks::width();
        assert!(second.len() == 8 && second[7] == 49 && width2 >= 1 && width2 <= max_width);
        Ok(())
    });
}

#[test]
fn par_map_a_wave_wider_than_the_cpus_the_host_grants_still_maps_every_item() {
    rt::testing::check(|| {
        let items = wave_items(4096);
        let outs: Vec<u64> = wave(&items);
        assert_eq!(outs.len() as u64, 4096);
        for i in 0u64..4096 {
            assert_eq!(outs[i as usize], i * i);
        }
        Ok(())
    });
}

/// Varying wave widths: partial and full waves back to back, so no deque keeps a stale job.
#[test]
fn par_map_mixed_wave_sizes_2_3_1_64_2_128_map_every_item_once_in_order() {
    rt::testing::check(|| {
        let widths: Vec<u64> = vec![2, 3, 1, 64, 2, 128, 5, 33];
        for &w in widths.iter() {
            let items = wave_items(w);
            let outs: Vec<u64> = wave(&items);
            assert_eq!(outs.len() as u64, w);
            for i in 0u64..w {
                assert_eq!(outs[i as usize], i * i);
            }
        }
        Ok(())
    });
}

/// The CPU count is asked once per process and kept in the pool's page.
#[test]
fn cpu_count_asked_once_kept_and_at_least_one() {
    rt::testing::check(|| {
        let n: u64 = cpu_count();
        assert!(n >= 1 && cpu_count() == n && rt::os::cpu_count() == n);
        Ok(())
    });
}

/// Single-child fork and join on the calling thread's deque (`b == t` when empty), racing owner pop
/// against active thieves' `Relaxed` empty-victim pre-check and `AcqRel` `pool_done`.
pub(crate) fn dekker_single_fork(x: u64) -> u64 {
    {
        let off__ = os::on_pool();
        rt::tasks::scope(|scope_9__| {
            let t =
                scope_9__.fork(move || -> Result<_, std::convert::Infallible> { Ok(x * 3 + 1) });
            match t.join() {
                Ok(v) => v,
                Err(_) => 0,
            }
        })
    }
}

/// Per-worker churn: rapid 1-task fork/join cycles plus a 2-arm `all` fork (`b > t` Dekker wake
/// handshake against peers transitioning through `pool_park`), each arm nesting another 1-task fork.
pub(crate) fn dekker_worker_churn(seed: u64) -> u64 {
    let mut acc: u64 = 0;
    for k in 0u64..12 {
        acc += dekker_single_fork(seed + k);
    }
    let (a, b) = {
        let off__ = os::on_pool();
        rt::tasks::scope(|scope_11__| {
            let one = scope_11__.fork(move || -> Result<_, std::convert::Infallible> {
                Ok(dekker_single_fork(seed + 100))
            });
            let two = scope_11__.fork(move || -> Result<_, std::convert::Infallible> {
                Ok(dekker_single_fork(seed + 200))
            });
            (rt::sure(one.join()), rt::sure(two.join()))
        })
    };
    acc + a + b
}

pub(crate) fn dekker_worker_want(seed: u64) -> u64 {
    let mut acc: u64 = 0;
    for k in 0u64..12 {
        acc += (seed + k) * 3 + 1;
    }
    acc + ((seed + 100) * 3 + 1) + ((seed + 200) * 3 + 1)
}

/// Hammers rapid 1-task `fork`/`join` (`b == t` owner-pop vs thief-steal + `AcqRel` `pool_done`) and
/// 2-arm / full-width waves (`b > t` push-side `SeqCst` fence vs `pool_park`'s `SeqCst` fence) across
/// staggered idle pauses sweeping `0..160` yields (`SPIN_SCANS`..`SPIN_YIELDS` and full park/unpark)
/// with zero lost wakeups or deadlocks.
#[test]
fn pool_dekker_park_wake_fence_and_rapid_1_task_fork_join_stress_across_all_workers() {
    rt::testing::check(|| {
        let w = rt::tasks::width();
        let fan = if w < 2 { 4 } else { w * 2 };
        let mut seeds: Vec<u64> = Vec::with_capacity(fan as usize);
        for i in 0..fan {
            seeds.push(i + 1);
        }
        let mut total: u64 = 0;
        let mut want_total: u64 = 0;
        for round in 0u64..72 {
            let pause = (round % 6) * 32;
            for _ in 0..pause {
                os::yield_now();
            }
            if pause == 160 && w > 1 {
                for _ in 0u64..256 {
                    if pool_ld(pool_at(POOL_PARKED_OFF)) != 0 {
                        break;
                    }
                    os::yield_now();
                }
            }
            let solo = dekker_single_fork(round);
            assert_eq!(solo, round * 3 + 1);
            let (lhs, rhs) = {
                let off__ = os::on_pool();
                rt::tasks::scope(|scope_17__| {
                    let one = scope_17__.fork(move || -> Result<_, std::convert::Infallible> {
                        Ok(dekker_single_fork(round + 10))
                    });
                    let two = scope_17__.fork(move || -> Result<_, std::convert::Infallible> {
                        Ok(dekker_single_fork(round + 20))
                    });
                    (rt::sure(one.join()), rt::sure(two.join()))
                })
            };
            assert!(lhs == (round + 10) * 3 + 1 && rhs == (round + 20) * 3 + 1);
            let outs: Vec<u64> = {
                let off__ = os::on_pool();
                rt::tasks::par_map(&seeds, |&x| dekker_worker_churn(x))
            };
            assert_eq!(outs.len() as u64, fan);
            for i in 0..fan {
                let want = dekker_worker_want(i + 1);
                assert_eq!(outs[i as usize], want);
                total += outs[i as usize];
                want_total += want;
            }
        }
        assert!(total == want_total && total > 0);
        Ok(())
    });
}

/// Regression for P1-8: a single-child fork (`b == t`) must still issue the Dekker `SeqCst` fence
/// and wake a parked worker so a parent blocking on `Channel.recv()` before `join()` never
/// deadlocks when every worker in the pool has gone to sleep.
#[test]
fn pool_wakes_a_parked_worker_on_1_child_fork_before_channel_recv() {
    rt::testing::check(|| {
        let w = rt::tasks::width();
        for round in 0u64..16 {
            let sp: u64 = if w >= 2 {
                pool_at(POOL_SPAWNED_OFF)
                    .r64()
                    .load(rt::sync::Ordering::Acquire)
            } else {
                0
            };
            let all_workers: u64 = if sp >= 2 && sp < 64 {
                ((1u64 << sp) - 1) ^ 1
            } else {
                0
            };
            if all_workers != 0 {
                for _ in 0u64..4096 {
                    if (pool_ld(pool_at(POOL_PARKED_OFF)) & all_workers) == all_workers {
                        break;
                    }
                    os::yield_now();
                }
            }
            let want: u64 = 42 + round;
            let ch = rt::Channel::<u64>::unbounded();
            let got: u64 = {
                let off__ = os::on_pool();
                rt::tasks::scope(|scope_21__| {
                    let t = {
                        let ch = &ch;
                        scope_21__.fork(move || -> Result<_, std::convert::Infallible> {
                            let _ = ch.send(want);
                            Ok(0u64)
                        })
                    };
                    let v: u64 = match ch.recv() {
                        Ok(v) => v,
                        Err(ChannelClosed {}) => 0,
                    };
                    let _ = t.join();
                    v
                })
            };
            assert_eq!(rt::Channel::<u64>::into_vec(ch).len() as u64, 0);
            assert_eq!(got, want);
        }
        Ok(())
    });
}

#[test]
fn timed_wait_helpers_linux_sys_futex_numbers_and_darwin_wait_chunk_clamping() {
    rt::testing::check(|| {
        assert_eq!(linux_futex_nr(CpuArch::X86_64), 202);
        assert_eq!(linux_futex_nr(CpuArch::Aarch64), 98);
        assert_eq!(native_wait_chunk_ns(1, 1), 1);
        assert_eq!(native_wait_chunk_ns(1, 999), 999);
        assert_eq!(native_wait_chunk_ns(1, 1_000_000_000), 1_000_000_000);
        assert_eq!(
            native_wait_chunk_ns(1, 5_000_000_000_000),
            5_000_000_000_000
        );
        assert_eq!(
            native_wait_chunk_ns(1, DARWIN_WAIT_MAX_NS),
            DARWIN_WAIT_MAX_NS
        );
        assert_eq!(
            native_wait_chunk_ns(1, DARWIN_WAIT_MAX_NS + 1),
            DARWIN_WAIT_MAX_NS
        );
        assert_eq!(native_wait_chunk_ns(1, u64::MAX), DARWIN_WAIT_MAX_NS);
        // P2-1: hot pool header words, Chase-Lev owner/thief deque halves, injector, and blocking-pool lines
        // sit on 128-byte Apple Silicon cache-line boundaries inside the pool page.
        assert!((POOL_PARKED_OFF & 127) == 0 && POOL_PARKED_OFF >= 128);
        assert!((POOL_TIDS_OFF & 127) == 0 && (POOL_DEQUES_OFF & 127) == 0);
        assert!(DQ_TOP == 128 && DQ_WAKE == 136 && DQ_BYTES == 256);
        assert!(
            INJ_LOCK_OFF >= POOL_DEQUES_OFF + POOL_SLOTS * DQ_BYTES && (INJ_LOCK_OFF & 127) == 0
        );
        assert!(BLK_LOCK_OFF == INJ_LOCK_OFF + 128 && (BLK_LOCK_OFF & 127) == 0);
        assert!(BLK_GEN_OFF == BLK_SPAWN_FAIL_OFF + 8 && BLK_GEN_OFF + 8 <= BLK_WAITERS_OFF);
        assert!(BLK_WAITERS_OFF == BLK_LOCK_OFF + 128 && (BLK_WAITERS_OFF & 127) == 0);
        assert!(INJ_EXT_WAITERS_OFF == BLK_WAITERS_OFF + 128 && (INJ_EXT_WAITERS_OFF & 127) == 0);
        assert!(
            INJ_WAIT_WAKE_OFF == INJ_EXT_WAITERS_OFF + 4
                && INJ_WAIT_WAKE_OFF + 4 <= POOL_EXEC_LIVES_OFF
        );
        assert!(BLK_NODE_GEN == 32 && (BLK_NODE_ENV & 15) == 0);
        assert!(POOL_EXEC_LIVES_OFF >= BLK_DONE_WAKE_OFF + 4 && (POOL_EXEC_LIVES_OFF & 127) == 0);
        assert!(POOL_EXEC_LIVES_OFF + POOL_SLOTS * POOL_EXEC_STRIDE <= POOL_PAGE_BYTES);
        Ok(())
    });
}

#[test]
fn offpooltasks_always_runs_on_a_separate_os_thread_even_on_1_core_and_respects_idle_hard_caps() {
    rt::testing::check(|| {
        let caller_tid: u64 = os::pool_tid();
        let child_tid: u64 = {
            let off__ = os::off_pool();
            rt::tasks::scope(|scope_22__| {
                let t = scope_22__
                    .fork(move || -> Result<_, std::convert::Infallible> { Ok(os::pool_tid()) });
                match t.join() {
                    Ok(v) => v,
                    Err(_) => 0,
                }
            })
        };
        assert!(child_tid != 0 && child_tid != caller_tid);
        let (total, idle, queued) = blocking_counts();
        assert!(
            total >= 1 && total <= BLOCKING_DEFAULT_CAP && idle <= BLOCKING_MAX_IDLE && queued == 0
        );
        Ok(())
    });
}

#[test]
fn offpooltasks_non_stealing_join_never_runs_sibling_blocking_jobs_on_the_waiting_caller_thread() {
    rt::testing::check(|| {
        let caller_tid: u64 = os::pool_tid();
        let ran_on_caller = Atomic::<u32>::new(0);
        let started = Atomic::<u32>::new(0);
        let release = WaitFlag::new();
        {
            let off__ = os::off_pool();
            rt::tasks::scope(|scope_23__| {
                let a = {
                    let ran_on_caller = &ran_on_caller;
                    let release = &release;
                    let started = &started;
                    scope_23__.fork(move || -> Result<_, std::convert::Infallible> {
                        if os::pool_tid() == caller_tid {
                            let _ = ran_on_caller.fetch_add(1, rt::sync::Ordering::AcqRel);
                        }
                        let _ = started.fetch_add(1, rt::sync::Ordering::AcqRel);
                        let _ = release.wait_timeout(2_000_000_000);
                        Ok(())
                    })
                };
                let b = {
                    let ran_on_caller = &ran_on_caller;
                    let release = &release;
                    let started = &started;
                    scope_23__.fork(move || -> Result<_, std::convert::Infallible> {
                        if os::pool_tid() == caller_tid {
                            let _ = ran_on_caller.fetch_add(1, rt::sync::Ordering::AcqRel);
                        }
                        let _ = started.fetch_add(1, rt::sync::Ordering::AcqRel);
                        let _ = release.wait_timeout(2_000_000_000);
                        Ok(())
                    })
                };
                let c = {
                    let ran_on_caller = &ran_on_caller;
                    let release = &release;
                    let started = &started;
                    scope_23__.fork(move || -> Result<_, std::convert::Infallible> {
                        if os::pool_tid() == caller_tid {
                            let _ = ran_on_caller.fetch_add(1, rt::sync::Ordering::AcqRel);
                        }
                        let _ = started.fetch_add(1, rt::sync::Ordering::AcqRel);
                        let _ = release.wait_timeout(2_000_000_000);
                        Ok(())
                    })
                };
                // Wait until all 3 blocking workers are simultaneously running off main before releasing.
                let g = WaitFlag::new();
                for _ in 0..400u64 {
                    if started.load(rt::sync::Ordering::Acquire) == 3 {
                        break;
                    }
                    let _ = g.wait_timeout(1_000_000);
                }
                WaitFlag::close(g);
                assert_eq!(started.load(rt::sync::Ordering::Acquire), 3);
                release.notify_all();
                let _ = a.join();
                let _ = b.join();
                let _ = c.join();
            });
        }
        let bad: u32 = Atomic::<u32>::into_inner(ran_on_caller);
        let got: u32 = Atomic::<u32>::into_inner(started);
        WaitFlag::close(release);
        assert!(got == 3 && bad == 0);
        Ok(())
    });
}

pub(crate) fn run_pool_from_blocking(
    both_entered: &Atomic<u32>,
    distinct_tids: &Atomic<u32>,
) -> bool {
    let blocker_tid: u64 = os::pool_tid();
    let items = wave_items(64);
    let sq: Vec<u64> = {
        let off__ = os::on_pool();
        rt::tasks::par_map(&items, |&x| wave_square(x))
    };
    let map_ok: bool = sq.len() == 64 && sq[63] == 3969;
    // Two-way barrier inside PoolTasks invoked from this off-pool blocking thread:
    // would deadlock if pool_fork serialized back onto blocker_tid.
    let ch1 = rt::Channel::<u64>::unbounded();
    let ch2 = rt::Channel::<u64>::unbounded();
    {
        let off__ = os::on_pool();
        rt::tasks::scope(|scope_25__| {
            let a = {
                let ch1 = &ch1;
                let ch2 = &ch2;
                scope_25__.fork(move || -> Result<_, std::convert::Infallible> {
                    if os::pool_tid() != blocker_tid {
                        let _ = distinct_tids.fetch_add(1, rt::sync::Ordering::AcqRel);
                    }
                    let _ = both_entered.fetch_add(1, rt::sync::Ordering::AcqRel);
                    let _ = ch1.send(1);
                    let _ = match ch2.recv() {
                        Ok(v) => v,
                        Err(ChannelClosed {}) => 0,
                    };
                    Ok(())
                })
            };
            let b = {
                let ch1 = &ch1;
                let ch2 = &ch2;
                scope_25__.fork(move || -> Result<_, std::convert::Infallible> {
                    if os::pool_tid() != blocker_tid {
                        let _ = distinct_tids.fetch_add(1, rt::sync::Ordering::AcqRel);
                    }
                    let _ = both_entered.fetch_add(1, rt::sync::Ordering::AcqRel);
                    let _ = ch2.send(2);
                    let _ = match ch1.recv() {
                        Ok(v) => v,
                        Err(ChannelClosed {}) => 0,
                    };
                    Ok(())
                })
            };
            let _ = a.join();
            let _ = b.join();
        });
    }
    let _ = rt::Channel::<u64>::into_vec(ch1);
    let _ = rt::Channel::<u64>::into_vec(ch2);
    map_ok
}

#[test]
fn pooltasks_called_from_an_offpooltasks_worker_executes_in_parallel_via_injector_instead_of_serializing()
 {
    rt::testing::check(|| {
        let w: u64 = rt::tasks::width();
        if w < 2 {
            return Ok(());
        }
        let both_entered = Atomic::<u32>::new(0);
        let distinct_tids = Atomic::<u32>::new(0);
        let ok: bool = {
            let off__ = os::off_pool();
            rt::tasks::scope(|scope_26__| {
                let t = {
                    let both_entered = &both_entered;
                    let distinct_tids = &distinct_tids;
                    scope_26__.fork(move || -> Result<_, std::convert::Infallible> {
                        Ok(run_pool_from_blocking(both_entered, distinct_tids))
                    })
                };
                match t.join() {
                    Ok(v) => v,
                    Err(_) => false,
                }
            })
        };
        let entered: u32 = Atomic::<u32>::into_inner(both_entered);
        let off: u32 = Atomic::<u32>::into_inner(distinct_tids);
        assert!(ok && entered == 2 && off >= 1);
        Ok(())
    });
}

/// Sleeps about `ms` milliseconds on a private flag nobody sets.
pub(crate) fn nap_ms(ms: u64) {
    let g = WaitFlag::new();
    let _ = g.wait_timeout(ms * 1_000_000);
    WaitFlag::close(g);
}

/// A `OffPoolTasks` job that waits until `want` jobs run at once (so every thread of a full pool is
/// taken), then joins one child of its own.
pub(crate) fn blocking_child_join(started: &Atomic<u32>, want: u32) -> u64 {
    let _ = started.fetch_add(1, rt::sync::Ordering::AcqRel);
    for _ in 0..5000u64 {
        if started.load(rt::sync::Ordering::Acquire) >= want {
            break;
        }
        nap_ms(1);
    }
    {
        let off__ = os::off_pool();
        rt::tasks::scope(|scope_28__| {
            let c = scope_28__.fork(move || -> Result<_, std::convert::Infallible> { Ok(7u64) });
            match c.join() {
                Ok(v) => v,
                Err(_) => 0,
            }
        })
    }
}

/// `n` nested scopes of one `OffPoolTasks` job each, all forked before any is joined.
pub(crate) fn blocking_fan(n: u64, started: &Atomic<u32>) -> u64 {
    if n == 0 {
        return 0;
    }
    {
        let off__ = os::off_pool();
        rt::tasks::scope(|scope_29__| {
            let t = scope_29__.fork(move || -> Result<_, std::convert::Infallible> {
                Ok(blocking_child_join(started, BLOCKING_DEFAULT_CAP as u32))
            });
            let rest = blocking_fan(n - 1, started);
            rest + (match t.join() {
                Ok(v) => v,
                Err(_) => 0,
            })
        })
    }
}

/// `BLOCKING_DEFAULT_CAP` jobs hold every thread of the blocking pool, then each joins a child of its
/// own, which can only queue: before the fix every job parked in `blocking_wait` for a child no
/// thread would ever pop. A starved waiter now runs its own queued child itself.
#[test]
fn offpooltasks_jobs_holding_every_thread_at_the_hard_cap_each_join_a_child_of_their_own() {
    rt::testing::check(|| {
        let started = Atomic::<u32>::new(0);
        let sum: u64 = blocking_fan(BLOCKING_DEFAULT_CAP, &started);
        let n: u32 = Atomic::<u32>::into_inner(started);
        assert!(n == BLOCKING_DEFAULT_CAP as u32 && sum == 7 * BLOCKING_DEFAULT_CAP);
        let (total, _, queued) = blocking_counts();
        assert!(total <= BLOCKING_DEFAULT_CAP && queued == 0);
        Ok(())
    });
}

/// An off-pool `pool_wait` on `live` until fewer than `cap` children remain.
pub(crate) fn ext_wait(live: u64, cap: u64) -> u64 {
    pool_wait(live, 0, cap);
    cap
}

/// Three off-pool threads (`OffPoolTasks` workers) wait on one live word for 3, 2 and 1 children
/// to remain, and the children end one by one: each waiter wakes when its own wait is over. Before
/// the fix the waiters shared one tag on the live word and the first to leave cleared it, so a
/// waiter still parked could miss every later wake.
#[test]
fn off_pool_waiters_sharing_one_live_word_each_wake_when_their_own_wait_is_over() {
    rt::testing::check(|| {
        for round in 0..48u64 {
            let live: u64 = os::rt_alloc(8);
            assert!(live != 0);
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            unsafe { Word::at(live) }
                .r64()
                .store(3, rt::sync::Ordering::SeqCst);
            let woke: u64 = {
                let off__ = os::off_pool();
                rt::tasks::scope(|scope_31__| {
                    let a = scope_31__.fork(move || -> Result<_, std::convert::Infallible> {
                        Ok(ext_wait(live, 3))
                    });
                    let b = scope_31__.fork(move || -> Result<_, std::convert::Infallible> {
                        Ok(ext_wait(live, 2))
                    });
                    let c = scope_31__.fork(move || -> Result<_, std::convert::Infallible> {
                        Ok(ext_wait(live, 1))
                    });
                    for k in 0..3u64 {
                        for _ in 0..(round % 4) * 200 {
                            if pool_at(INJ_EXT_WAITERS_OFF)
                                .r32()
                                .load(rt::sync::Ordering::SeqCst)
                                >= (3 - k) as u32
                            {
                                break;
                            }
                            os::yield_now();
                        }
                        pool_done(live);
                    }
                    let ra = match a.join() {
                        Ok(v) => v,
                        Err(_) => 0,
                    };
                    let rb = match b.join() {
                        Ok(v) => v,
                        Err(_) => 0,
                    };
                    let rc = match c.join() {
                        Ok(v) => v,
                        Err(_) => 0,
                    };
                    ra + rb + rc
                })
            };
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            assert!(
                woke == 6
                    && unsafe { Word::at(live) }
                        .r64()
                        .load(rt::sync::Ordering::SeqCst)
                        == 0
            );
            os::rt_free(live);
        }
        assert_eq!(
            pool_at(INJ_EXT_WAITERS_OFF)
                .r32()
                .load(rt::sync::Ordering::SeqCst),
            0
        );
        Ok(())
    });
}

/// A child's end broadcasts to off-pool waiters through their count alone, with no tag on the live
/// word for a leaving waiter to clear, and stays quiet when none waits.
#[test]
fn pool_done_wakes_off_pool_waiters_by_their_count_never_by_a_tag_on_the_live_word() {
    rt::testing::check(|| {
        if rt::tasks::width() < 2 {
            return Ok(());
        }
        let live: u64 = os::rt_alloc(8);
        assert!(live != 0);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(live) }
            .r64()
            .store(2, rt::sync::Ordering::SeqCst);
        let before: u32 = pool_at(INJ_EXT_WAITERS_OFF)
            .r32()
            .load(rt::sync::Ordering::SeqCst);
        let w0: u32 = pool_at(INJ_WAIT_WAKE_OFF)
            .r32()
            .load(rt::sync::Ordering::SeqCst);
        let _ = pool_at(INJ_EXT_WAITERS_OFF)
            .r32()
            .fetch_add(1, rt::sync::Ordering::SeqCst);
        pool_done(live);
        let w1: u32 = pool_at(INJ_WAIT_WAKE_OFF)
            .r32()
            .load(rt::sync::Ordering::SeqCst);
        let _ = pool_at(INJ_EXT_WAITERS_OFF)
            .r32()
            .fetch_add(0xFFFF_FFFF, rt::sync::Ordering::SeqCst);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        let v: u64 = unsafe { Word::at(live) }
            .r64()
            .load(rt::sync::Ordering::SeqCst);
        os::rt_free(live);
        assert!(before == 0 && w1 != w0 && v == 1);
        Ok(())
    });
}

#[test]
fn pool_done_wake_filtered_broadcasts_inj_wait_wake_off_once_when_a_tagged_slot_is_also_woken() {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(unwind_zero_buf(POOL_PAGE_BYTES)) };
        assert!(!page.is_none());
        let end_34__ = {
            let d0: Dq = page_deque_at(page, 0);
            let live: u64 = 0x1000;
            let cell_a: u64 = 0x2000;
            let cell_b: u64 = 0x3000;
            let tag0: u64 = 1u64 << LIVE_TAG_SHIFT;
            pool_wait_meta_set(d0, live, cell_a, 1);
            page.w32(INJ_EXT_WAITERS_OFF)
                .store(1, rt::sync::Ordering::SeqCst);
            page.w32(INJ_WAIT_WAKE_OFF)
                .store(0, rt::sync::Ordering::SeqCst);
            // Matching tagged completion wakes slot 0 via `pool_wake_at`, which already broadcasts once.
            pool_done_wake_filtered(page, 1 | tag0, live, cell_a);
            assert_eq!(d0.w32(DQ_WAKE).load(rt::sync::Ordering::Acquire), 1);
            assert_eq!(
                page.w32(INJ_WAIT_WAKE_OFF)
                    .load(rt::sync::Ordering::Acquire),
                1
            );
            // Filtered-out sibling (rem == 1, cell_b != cell_a) skips slot 0 but still broadcasts once to
            // parked external waiters (which may be waiting on cell_b).
            pool_done_wake_filtered(page, 2 | tag0, live, cell_b);
            assert_eq!(d0.w32(DQ_WAKE).load(rt::sync::Ordering::Acquire), 1);
            assert_eq!(
                page.w32(INJ_WAIT_WAKE_OFF)
                    .load(rt::sync::Ordering::Acquire),
                2
            );
            // Untagged completion (tag == 0) still broadcasts once.
            pool_done_wake_filtered(page, 1, live, cell_a);
            assert_eq!(d0.w32(DQ_WAKE).load(rt::sync::Ordering::Acquire), 1);
            assert_eq!(
                page.w32(INJ_WAIT_WAKE_OFF)
                    .load(rt::sync::Ordering::Acquire),
                3
            );
            Ok(())
        };
        os::rt_free(page.addr());
        end_34__
    });
}

/// A waiter as deep in stolen jobs as `pool_help` allows may run only its own deque, so it parks
/// without its parked bit: before the fix it marked itself parked (drawing the wakes new work meant
/// for others) and, with any other thread's job in sight, spun without sleeping.
#[test]
fn a_waiter_at_the_help_depth_limit_parks_unmarked_until_its_own_child_ends() {
    rt::testing::check(|| {
        if rt::tasks::width() < 2 {
            return Ok(());
        }
        let me: u64 = pool_slot();
        if me >= POOL_MAX_SLOTS {
            return Ok(());
        }
        // SAFETY: both names are for the same words, and the second record is not larger.
        let d: Dq = page_deque_at(unsafe { Page::at(pool_at(0).addr()) }, me);
        let live: u64 = os::rt_alloc(8);
        assert!(live != 0);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(live) }
            .r64()
            .store(1, rt::sync::Ordering::SeqCst);
        let saved: u64 = d.w64(DQ_HELP).get();
        d.w64(DQ_HELP).set(HELP_DEPTH_MAX);
        let marked = Atomic::<u32>::new(0);
        {
            let off__ = os::off_pool();
            rt::tasks::scope(|scope_35__| {
                let t = {
                    let marked = &marked;
                    scope_35__.fork(move || -> Result<_, std::convert::Infallible> {
                        for _ in 0..2000u64 {
                            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                            if (unsafe { Word::at(live) }
                                .r64()
                                .load(rt::sync::Ordering::SeqCst)
                                & LIVE_TAG_MASK)
                                != 0
                            {
                                break;
                            }
                            nap_ms(1);
                        }
                        nap_ms(5);
                        if (pool_at(POOL_PARKED_OFF)
                            .r64()
                            .load(rt::sync::Ordering::SeqCst)
                            & (1u64 << me))
                            != 0
                        {
                            let _ = marked.fetch_add(1, rt::sync::Ordering::AcqRel);
                        }
                        pool_done(live);
                        Ok(())
                    })
                };
                while !pool_waited(live, 0, 1) {
                    // SAFETY: both names are for the same words, and the second record is not larger.
                    let _ = pool_park_on(
                        unsafe { Page::at(pool_at(0).addr()) },
                        me,
                        live,
                        0,
                        1,
                        WaitHelp::WidenWhenFull,
                    );
                }
                let _ = t.join();
            });
        }
        d.w64(DQ_HELP).set(saved);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        let v: u64 = unsafe { Word::at(live) }
            .r64()
            .load(rt::sync::Ordering::SeqCst);
        os::rt_free(live);
        assert!(Atomic::<u32>::into_inner(marked) == 0 && (v & LIVE_COUNT) == 0);
        Ok(())
    });
}

/// Audit #3 P0-2: deep-parked pool workers (`DQ_HELP >= HELP_DEPTH_MAX`) must set their bit in
/// `POOL_DEEP_PARKED_OFF` (keeping `POOL_PARKED_OFF` clear so unrelated work wakes skip them), and
/// `pool_done` must clear `POOL_DEEP_PARKED_OFF` before waking the waiter; `OffPoolTasks` workers
/// must carry `BLK_WORKER_BIT` in `TLS_FLAGS` without colliding with arena/san bits.
#[test]
fn audit_3_p0_2_pool_park_sets_pool_deep_parked_off_and_offpooltasks_workers_set_blk_worker_bit() {
    rt::testing::check(|| {
        assert!(
            POOL_PARKED_OFF >= POOL_RETIRED_RING_OFF + POOL_RETIRED_SLOTS * 8
                && POOL_DEEP_PARKED_OFF == POOL_PARKED_OFF + 128
                && POOL_P_MASK_OFF == POOL_DEEP_PARKED_OFF + 128
                && POOL_SEARCHING_OFF == POOL_P_MASK_OFF + 128
                && POOL_SEARCHING_OFF + 8 <= POOL_PAGE_BYTES
                && DQ_SEARCHING + 8 <= DQ_TOP
        );
        assert_eq!((BLK_WORKER_BIT & POOL_WORKER_BIT), 0);
        assert_eq!((BLK_WORKER_BIT & POOL_ARENA_CAP_MASK), 0);
        assert_eq!(
            (BLK_WORKER_BIT
                & (CACHE_SAN_INIT | CACHE_SAN_ACTIVE | CACHE_NOCACHE_ON | POOL_WORKER_BIT)),
            0
        );
        // Main/caller thread must not have BLK_WORKER_BIT set.
        assert_eq!((os::tls_get(TLS_FLAGS) & BLK_WORKER_BIT), 0);
        // OffPoolTasks worker must run with BLK_WORKER_BIT set (and preserve it across pool_arena_cap_set).
        let seen_blk = {
            let off__ = os::off_pool();
            rt::tasks::scope(|scope_38__| {
                let t = scope_38__.fork(move || -> Result<_, std::convert::Infallible> {
                    let f0: u64 = os::tls_get(TLS_FLAGS);
                    let saved_cap: u64 = pool_arena_cap_get();
                    pool_arena_cap_set(65536);
                    let f1: u64 = os::tls_get(TLS_FLAGS);
                    pool_arena_cap_set(saved_cap);
                    let _ = os::rt_sanitize_flags();
                    let f2: u64 = os::tls_get(TLS_FLAGS);
                    Ok(((f0 & BLK_WORKER_BIT) != 0)
                        && ((f1 & BLK_WORKER_BIT) != 0)
                        && ((f2 & BLK_WORKER_BIT) != 0))
                });
                match t.join() {
                    Ok(v) => v,
                    Err(_) => false,
                }
            })
        };
        assert!(seen_blk);
        // Deep-parked pool waiter sets POOL_DEEP_PARKED_OFF (not POOL_PARKED_OFF) and clears it on wake.
        if rt::tasks::width() < 2 {
            return Ok(());
        }
        let me: u64 = pool_slot();
        if me >= POOL_MAX_SLOTS {
            return Ok(());
        }
        // SAFETY: both names are for the same words, and the second record is not larger.
        let d: Dq = page_deque_at(unsafe { Page::at(pool_at(0).addr()) }, me);
        let live: u64 = os::rt_alloc(8);
        assert!(live != 0);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(live) }
            .r64()
            .store(1, rt::sync::Ordering::SeqCst);
        let saved: u64 = d.w64(DQ_HELP).get();
        d.w64(DQ_HELP).set(HELP_DEPTH_MAX);
        let saw_deep = Atomic::<u32>::new(0);
        let saw_norm = Atomic::<u32>::new(0);
        let cleared_on_done = Atomic::<u32>::new(0);
        {
            let off__ = os::off_pool();
            rt::tasks::scope(|scope_39__| {
                let t = {
                    let cleared_on_done = &cleared_on_done;
                    let saw_deep = &saw_deep;
                    let saw_norm = &saw_norm;
                    scope_39__.fork(move || -> Result<_, std::convert::Infallible> {
                        let bit: u64 = 1u64 << me;
                        for _ in 0..2000u64 {
                            if (pool_at(POOL_DEEP_PARKED_OFF)
                                .r64()
                                .load(rt::sync::Ordering::SeqCst)
                                & bit)
                                != 0
                            {
                                let _ = saw_deep.fetch_add(1, rt::sync::Ordering::AcqRel);
                                break;
                            }
                            nap_ms(1);
                        }
                        if (pool_at(POOL_PARKED_OFF)
                            .r64()
                            .load(rt::sync::Ordering::SeqCst)
                            & bit)
                            != 0
                        {
                            let _ = saw_norm.fetch_add(1, rt::sync::Ordering::AcqRel);
                        }
                        pool_done(live);
                        if (pool_at(POOL_DEEP_PARKED_OFF)
                            .r64()
                            .load(rt::sync::Ordering::SeqCst)
                            & bit)
                            == 0
                        {
                            let _ = cleared_on_done.fetch_add(1, rt::sync::Ordering::AcqRel);
                        };
                        Ok(())
                    })
                };
                while !pool_waited(live, 0, 1) {
                    // SAFETY: both names are for the same words, and the second record is not larger.
                    let _ = pool_park_on(
                        unsafe { Page::at(pool_at(0).addr()) },
                        me,
                        live,
                        0,
                        1,
                        WaitHelp::WidenWhenFull,
                    );
                }
                let _ = t.join();
            });
        }
        d.w64(DQ_HELP).set(saved);
        let after_deep: u64 = pool_at(POOL_DEEP_PARKED_OFF)
            .r64()
            .load(rt::sync::Ordering::SeqCst)
            & (1u64 << me);
        os::rt_free(live);
        assert_eq!(Atomic::<u32>::into_inner(saw_deep), 1);
        assert_eq!(Atomic::<u32>::into_inner(saw_norm), 0);
        assert_eq!(Atomic::<u32>::into_inner(cleared_on_done), 1);
        assert_eq!(after_deep, 0);
        Ok(())
    });
}

/// Allocates a zeroed heap block of `bytes` bytes (8-byte multiple) for isolated `scope_unwind` tests.
pub(crate) fn unwind_zero_buf(bytes: u64) -> u64 {
    let p: u64 = os::rt_alloc(bytes);
    assert!(p != 0);
    for i in 0u64..(bytes >> 3u64) {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(p + (i << 3u64)) }.r64().set(0);
    }
    p
}

#[test]
fn p0_3_p1_4_offpooltasks_rapid_seqcst_dekker_park_wake_stress_and_blocking_abort_spawn_failure_cleanup()
 {
    rt::testing::check(|| {
        // 1. Rapid OffPoolTasks fork/join rounds stressing the SeqCst Dekker barrier on BLK_WAITERS_OFF.
        let mut acc: u64 = 0;
        for r in 0u64..96 {
            let got: u64 = {
                let off__ = os::off_pool();
                rt::tasks::scope(|scope_44__| {
                    let a = scope_44__
                        .fork(move || -> Result<_, std::convert::Infallible> { Ok(r * 2 + 1) });
                    let b = scope_44__
                        .fork(move || -> Result<_, std::convert::Infallible> { Ok(r * 2 + 2) });
                    let va = match a.join() {
                        Ok(v) => v,
                        Err(_) => 0,
                    };
                    let vb = match b.join() {
                        Ok(v) => v,
                        Err(_) => 0,
                    };
                    va + vb
                })
            };
            assert_eq!(got, r * 4 + 3);
            acc += got;
        }
        assert!(acc > 0);
        mutex_lock_at(pool_at(BLK_LOCK_OFF).r32(), pool_at(BLK_OWNER_OFF).r64());
        let stamped_gen: u64 = pool_ld(pool_at(BLK_GEN_OFF));
        mutex_unlock_at(pool_at(BLK_LOCK_OFF).r32(), pool_at(BLK_OWNER_OFF).r64());
        assert!(stamped_gen >= 192);
        // 2. P1-4 `blocking_abort_spawn_at` cleanup across `rem_total == 0`, `rem_total > 0` (busy workers),
        //    idle-worker wake fallback, concurrent `BLOCKING_DEFAULT_CAP` sibling starvation signal, and slab-reuse ABA.
        let node_bytes: u64 = BLK_NODE_ENV + JOB_INLINE;
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(unwind_zero_buf(POOL_PAGE_BYTES)) };
        let live: u64 = unwind_zero_buf(8);
        let end_45__ = {
            // 2a. `total: 1 -> 0`, `idle == 0`: unlinks & frees `n1`, returns `false`.
            let n1: u64 = unwind_zero_buf(node_bytes);
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            unsafe { Word::at(n1 + BLK_NODE_LIVE) }.r64().set(live);
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            unsafe { Word::at(n1 + BLK_NODE_GEN) }.r64().set(1);
            pool_st(page.word(BLK_HEAD_OFF), n1);
            pool_st(page.word(BLK_TAIL_OFF), n1);
            pool_st(page.word(BLK_QUEUED_OFF), 1);
            pool_st(page.word(BLK_TOTAL_OFF), 1);
            pool_st(page.word(BLK_IDLE_OFF), 0);
            // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
            assert!(!blocking_abort_spawn_at(
                page,
                unsafe { BlkNode::at(n1) },
                1
            ));
            assert!(
                pool_ld(page.word(BLK_TOTAL_OFF)) == 0
                    && pool_ld(page.word(BLK_QUEUED_OFF)) == 0
                    && pool_ld(page.word(BLK_HEAD_OFF)) == 0
            );
            // 2b. `total: 4 -> 3` (`rem_total == 3 > 0`, 3 busy workers, `idle == 0`): MUST unlink & free `n2` (never strand!).
            let n2: u64 = unwind_zero_buf(node_bytes);
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            unsafe { Word::at(n2 + BLK_NODE_LIVE) }.r64().set(live);
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            unsafe { Word::at(n2 + BLK_NODE_GEN) }.r64().set(2);
            pool_st(page.word(BLK_HEAD_OFF), n2);
            pool_st(page.word(BLK_TAIL_OFF), n2);
            pool_st(page.word(BLK_QUEUED_OFF), 1);
            pool_st(page.word(BLK_TOTAL_OFF), 4);
            pool_st(page.word(BLK_IDLE_OFF), 0);
            // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
            assert!(!blocking_abort_spawn_at(
                page,
                unsafe { BlkNode::at(n2) },
                2
            ));
            assert!(
                pool_ld(page.word(BLK_TOTAL_OFF)) == 3
                    && pool_ld(page.word(BLK_QUEUED_OFF)) == 0
                    && pool_ld(page.word(BLK_HEAD_OFF)) == 0
            );
            // 2c. `total: 3 -> 2` where an existing worker went idle (`idle == 1 >= queued == 1`): wakes idle worker & keeps `n3`.
            let n3: u64 = unwind_zero_buf(node_bytes);
            let end_46__ = {
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(n3 + BLK_NODE_LIVE) }.r64().set(live);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(n3 + BLK_NODE_GEN) }.r64().set(3);
                pool_st(page.word(BLK_HEAD_OFF), n3);
                pool_st(page.word(BLK_TAIL_OFF), n3);
                pool_st(page.word(BLK_QUEUED_OFF), 1);
                pool_st(page.word(BLK_TOTAL_OFF), 3);
                pool_st(page.word(BLK_IDLE_OFF), 1);
                let wake0: u32 = page.w32(BLK_WAKE_OFF).load(rt::sync::Ordering::Acquire);
                // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
                assert!(blocking_abort_spawn_at(page, unsafe { BlkNode::at(n3) }, 3));
                assert_eq!(
                    page.w32(BLK_WAKE_OFF).load(rt::sync::Ordering::Acquire),
                    wake0 + 1
                );
                assert!(
                    pool_ld(page.word(BLK_HEAD_OFF)) == n3
                        && pool_ld(page.word(BLK_QUEUED_OFF)) == 1
                );
                // 2d. `total: 64 -> 63` while concurrent sibling `n_sib` queued at cap: unlinks `n4`, marks `BLK_SPAWN_FAIL_OFF == 1`
                //     and wakes waiters so `blocking_starved_at_locked(page)` stays `true` for `n_sib`!
                let n4: u64 = unwind_zero_buf(node_bytes);
                let n_sib: u64 = unwind_zero_buf(node_bytes);
                let end_47__ = {
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    unsafe { Word::at(n4 + BLK_NODE_NEXT) }.r64().set(n_sib);
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    unsafe { Word::at(n4 + BLK_NODE_LIVE) }.r64().set(live);
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    unsafe { Word::at(n4 + BLK_NODE_GEN) }.r64().set(4);
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    unsafe { Word::at(n_sib + BLK_NODE_NEXT) }.r64().set(0);
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    unsafe { Word::at(n_sib + BLK_NODE_LIVE) }.r64().set(live);
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    unsafe { Word::at(n_sib + BLK_NODE_GEN) }.r64().set(5);
                    pool_st(page.word(BLK_HEAD_OFF), n4);
                    pool_st(page.word(BLK_TAIL_OFF), n_sib);
                    pool_st(page.word(BLK_QUEUED_OFF), 2);
                    pool_st(page.word(BLK_TOTAL_OFF), BLOCKING_DEFAULT_CAP);
                    pool_st(page.word(BLK_IDLE_OFF), 0);
                    page.w32(BLK_WAITERS_OFF)
                        .store(1, rt::sync::Ordering::SeqCst);
                    let done0: u32 = page.w32(BLK_DONE_WAKE_OFF).load(rt::sync::Ordering::SeqCst);
                    // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
                    assert!(!blocking_abort_spawn_at(
                        page,
                        unsafe { BlkNode::at(n4) },
                        4
                    ));
                    assert_eq!(pool_ld(page.word(BLK_TOTAL_OFF)), BLOCKING_DEFAULT_CAP - 1);
                    assert!(
                        pool_ld(page.word(BLK_HEAD_OFF)) == n_sib
                            && pool_ld(page.word(BLK_QUEUED_OFF)) == 1
                    );
                    assert!(
                        pool_ld(page.word(BLK_SPAWN_FAIL_OFF)) == 1
                            && blocking_starved_at_locked(page)
                    );
                    assert_eq!(
                        page.w32(BLK_DONE_WAKE_OFF).load(rt::sync::Ordering::SeqCst),
                        done0 + 1
                    );
                    // 2e. ABA regression: `n_reuse` was popped/freed (`gen = 10`) and recycled for a newer job (`gen = 11`,
                    //     `live_j2`) before the stale failed spawn calls `blocking_abort_spawn_at(page, n_reuse, 10)`.
                    //     Must return `true`, leave `n_reuse` queued/unfreed, mark `BLK_SPAWN_FAIL_OFF == 1`, and wake waiters;
                    //     a subsequent abort with matching `gen = 11` then unlinks and frees `n_reuse`.
                    let live_j2: u64 = unwind_zero_buf(8);
                    let end_48__ = {
                        let n_reuse: u64 = unwind_zero_buf(node_bytes);
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(n_reuse + BLK_NODE_NEXT) }.r64().set(0);
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(n_reuse + BLK_NODE_LIVE) }
                            .r64()
                            .set(live_j2);
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(n_reuse + BLK_NODE_GEN) }.r64().set(11);
                        pool_st(page.word(BLK_HEAD_OFF), n_reuse);
                        pool_st(page.word(BLK_TAIL_OFF), n_reuse);
                        pool_st(page.word(BLK_QUEUED_OFF), 1);
                        pool_st(page.word(BLK_TOTAL_OFF), 2);
                        pool_st(page.word(BLK_IDLE_OFF), 0);
                        pool_st(page.word(BLK_SPAWN_FAIL_OFF), 0);
                        let done1: u32 =
                            page.w32(BLK_DONE_WAKE_OFF).load(rt::sync::Ordering::SeqCst);
                        // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
                        assert!(blocking_abort_spawn_at(
                            page,
                            unsafe { BlkNode::at(n_reuse) },
                            10
                        ));
                        assert!(
                            pool_ld(page.word(BLK_TOTAL_OFF)) == 1
                                && pool_ld(page.word(BLK_QUEUED_OFF)) == 1
                        );
                        assert!(
                            pool_ld(page.word(BLK_HEAD_OFF)) == n_reuse
                                && pool_ld(page.word(BLK_TAIL_OFF)) == n_reuse
                        );
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        assert!(
                            unsafe { Word::at(n_reuse + BLK_NODE_LIVE) }.r64().get() == live_j2
                                && unsafe { Word::at(n_reuse + BLK_NODE_GEN) }.r64().get() == 11
                        );
                        assert!(
                            pool_ld(page.word(BLK_SPAWN_FAIL_OFF)) == 1
                                && blocking_starved_at_locked(page)
                        );
                        assert_eq!(
                            page.w32(BLK_DONE_WAKE_OFF).load(rt::sync::Ordering::SeqCst),
                            done1 + 1
                        );
                        // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
                        assert!(!blocking_abort_spawn_at(
                            page,
                            unsafe { BlkNode::at(n_reuse) },
                            11
                        ));
                        assert!(
                            pool_ld(page.word(BLK_TOTAL_OFF)) == 0
                                && pool_ld(page.word(BLK_QUEUED_OFF)) == 0
                        );
                        assert!(
                            pool_ld(page.word(BLK_HEAD_OFF)) == 0
                                && pool_ld(page.word(BLK_TAIL_OFF)) == 0
                        );
                        Ok(())
                    };
                    os::rt_free(live_j2);
                    end_48__
                };
                os::rt_free(n_sib);
                end_47__
            };
            os::rt_free(n3);
            end_46__
        };
        {
            os::rt_free(live);
            os::rt_free(page.addr());
        }
        end_45__
    });
}

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(crate) struct A17JmpBuf {
    pub words: [u64; 32],
}

/// Whether `slot` is genuinely free capacity: idle in its worker loop, not deep-parked (a worker
/// at `HELP_DEPTH_MAX` only drains its own deque and cannot be woken to steal), and not parked
/// inside `pool_wait` on a scope.
#[test]
fn pool_worker_available_never_counts_a_deep_parked_waiting_or_busy_worker_as_free() {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(unwind_zero_buf(POOL_PAGE_BYTES)) };
        assert!(!page.is_none());
        let end_49__ = {
            let d: Dq = page_deque_at(page, 1);
            d.w64(DQ_BUSY).store(DQ_IDLE, rt::sync::Ordering::Relaxed);
            assert!(pool_worker_available(page, 1));
            pool_st(page.word(POOL_DEEP_PARKED_OFF), 1u64 << 1u64);
            assert!(!pool_worker_available(page, 1));
            pool_st(page.word(POOL_DEEP_PARKED_OFF), 0);
            d.w64(DQ_BUSY)
                .store(DQ_WAITING, rt::sync::Ordering::Relaxed);
            assert!(!pool_worker_available(page, 1));
            d.w64(DQ_BUSY).store(DQ_IDLE, rt::sync::Ordering::Relaxed);
            d.w64(DQ_WAIT_LIVE)
                .store(0x1000, rt::sync::Ordering::Relaxed);
            assert!(!pool_worker_available(page, 1));
            Ok(())
        };
        os::rt_free(page.addr());
        end_49__
    });
}

/// Resets the (inherited) pool page to `POOL_IDLE` and starts it again: a forked child inherits the
/// page's words but none of the parent's worker threads, so the under-spawn scenario must begin on a
/// pool whose slots and deques it owns.
pub(crate) fn under_spawn_fresh_pool() -> u64 {
    let page: Page = pool_page();
    if !page.is_none() {
        pool_at(POOL_STATE_OFF)
            .r32()
            .store(POOL_IDLE, rt::sync::Ordering::SeqCst);
        pool_st(pool_at(POOL_WIDTH_OFF), 0);
        pool_at(POOL_SPAWNED_OFF)
            .r64()
            .store(1, rt::sync::Ordering::Release);
        pool_st(pool_at(POOL_PARKED_OFF), 0);
        pool_st(pool_at(POOL_DEEP_PARKED_OFF), 0);
        pool_st(pool_at(POOL_DEAD_OFF), 0);
        pool_st(pool_at(POOL_RESPAWNS_OFF), 0);
        pool_at(POOL_RETIRING_OFF)
            .r64()
            .store(0, rt::sync::Ordering::Relaxed);
        pool_st(pool_at(POOL_RESPAWN_PENDING_W_OFF), 0);
        pool_st(pool_at(POOL_SLOT0_ACTIVE_OFF), 0);
        pool_st(pool_at(POOL_EXT_ACTIVE_OFF), 0);
        pool_at(POOL_SPAWN_LOCK_OFF)
            .r32()
            .store(0, rt::sync::Ordering::Relaxed);
        pool_st(pool_at(POOL_SPAWN_OWNER_OFF), 0);
        pool_at(INJ_HEAD_OFF)
            .r64()
            .store(0, rt::sync::Ordering::Release);
        pool_at(INJ_TAIL_OFF)
            .r64()
            .store(0, rt::sync::Ordering::Release);
        pool_at(INJ_EXT_WAITERS_OFF)
            .r32()
            .store(0, rt::sync::Ordering::SeqCst);
        // SAFETY: both names are for the same words, and the second record is not larger.
        for s in 0u64..pool_alloc_slots(unsafe { Page::at(pool_at(0).addr()) }) {
            // SAFETY: both names are for the same words, and the second record is not larger.
            let d: Dq = page_deque_at(unsafe { Page::at(pool_at(0).addr()) }, s);
            pool_st(d.word(DQ_BOTTOM), 0);
            pool_st(d.word(DQ_TOP), 0);
            d.w64(DQ_HELP).set(0);
            pool_st(d.word(DQ_BUSY), 0);
            pool_st(d.word(DQ_WAIT_LIVE), 0);
        }
    }
    pool_start()
}

/// A job that parks exactly like a worker at the help-depth limit: `DQ_HELP == HELP_DEPTH_MAX`
/// (so it deep-parks, drawing no `POOL_PARKED_OFF` bit that new work could wake) and `DQ_BUSY`
/// left idle, the state `pool_wait`'s `top == false` path used to leave behind. It waits on
/// `live` until the test releases it.
pub(crate) fn under_spawn_deep_waiter(live: u64) {
    let me: u64 = pool_slot();
    if me == 0 || me >= POOL_MAX_SLOTS {
        return;
    }
    // SAFETY: both names are for the same words, and the second record is not larger.
    let d: Dq = page_deque_at(unsafe { Page::at(pool_at(0).addr()) }, me);
    d.w64(DQ_HELP).set(HELP_DEPTH_MAX);
    d.w64(DQ_BUSY).store(DQ_IDLE, rt::sync::Ordering::SeqCst);
    pool_wait_with(live, 0, 1, WaitHelp::WidenWhenFull);
    d.w64(DQ_HELP).set(0);
}

pub(crate) fn under_spawn_ready(live: u64) -> bool {
    if pool_at(POOL_SPAWNED_OFF)
        .r64()
        .load(rt::sync::Ordering::Acquire)
        < 2
    {
        return false;
    }
    // SAFETY: both names are for the same words, and the second record is not larger.
    let d: Dq = page_deque_at(unsafe { Page::at(pool_at(0).addr()) }, 1);
    let wl: u64 = d.w64(DQ_WAIT_LIVE).load(rt::sync::Ordering::Acquire);
    let busy: u64 = d.w64(DQ_BUSY).load(rt::sync::Ordering::Acquire);
    wl == live && busy != DQ_RUNNING && busy != DQ_CLAIMING
}

/// The whole under-spawn deadlock, played in a forked child: slot 1 runs a job that deep-parks
/// inside `pool_wait`; the owner (slot 0) forks one more job and then blocks on `Channel.recv`.
/// `pool_fork` credited the owner with running that job itself (`caller_can_run_one`), so the
/// only other worker is the unwakeable deep waiter: without the fix the channel never gets its
/// send and the child is killed by `alarm`. With the fix `pool_block_hint` before the park sees
/// no genuinely free worker and spawns one, and the owner receives.
pub(crate) fn under_spawn_scenario() -> i32 {
    let width: u64 = under_spawn_fresh_pool();
    if width < 3 {
        return 77;
    }
    let live: u64 = os::rt_alloc(8);
    if live == 0 {
        return 93;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(live) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    let ch = rt::Channel::<u64>::unbounded();
    let ready = Atomic::<u32>::new(0);
    let code: u64 = {
        let off__ = os::on_pool();
        rt::tasks::scope(|scope_51__| {
            let waiter = scope_51__.fork(move || -> Result<_, std::convert::Infallible> {
                {
                    under_spawn_deep_waiter(live);
                    Ok(())
                }
            });
            let t0: u64 = os::monotonic_ns();
            let is_ready: bool = loop {
                if under_spawn_ready(live) {
                    break true;
                }
                if os::monotonic_ns() - t0 > 5_000_000_000 {
                    break false;
                }
                os::yield_now();
            };
            let _ = ready.store(if is_ready { 1 } else { 0 }, rt::sync::Ordering::SeqCst);
            let sender = {
                let ch = &ch;
                scope_51__.fork(move || -> Result<_, std::convert::Infallible> {
                    let _ = ch.send(7);
                    Ok(0u64)
                })
            };
            let got: u64 = if is_ready {
                match ch.recv() {
                    Ok(v) => v,
                    Err(ChannelClosed {}) => 0,
                }
            } else {
                0
            };
            pool_done(live);
            let _ = waiter.join();
            let _ = sender.join();
            got
        })
    };
    let seen: u32 = Atomic::<u32>::into_inner(ready);
    let _ = rt::Channel::<u64>::into_vec(ch);
    os::rt_free(live);
    if seen != 1 {
        90
    } else if code == 7 {
        0
    } else {
        91
    }
}

#[test]
fn pooltasks_an_owner_blocking_on_a_channel_never_strands_its_job_behind_a_deep_parked_waiter() {
    rt::testing::check(|| {
        let pid: i32 = a17_wait_unwind_child::fork();
        assert!(pid >= 0);
        if pid == 0 {
            let _ = a17_wait_unwind_child::alarm(20);
            let code: i32 = under_spawn_scenario();
            rt::raw::sys::proc_sys::_exit(code);
        }
        let mut st = SpawnStatus { value: 0 };
        loop {
            let got: Attempt<i32> = match 'try_54: {
                Ok(Attempt::Done(
                    match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_54 Err(e),
                    },
                ))
            } {
                Ok(v) => v,
                Err(Errno { code }) => rt::os::interrupted::<i32>(code),
            };
            if matches!(rt::os::settle(got)?, Some(_)) {
                break;
            }
        }
        let exited: bool = (st.value & 127) == 0;
        let code: i32 = (st.value >> 8) & 255;
        assert!(exited && (code == 0 || code == 77));
        Ok(())
    });
}

/// Job `a` of the cold-strand scenario: holds `m` until job `b` sets `done`, recording whether it
/// did (`1`) or the wait timed out (`2`).
pub(crate) fn cold_strand_holder(m: &Mutex<u64>, running: &WaitFlag, done: &WaitFlag) {
    let _ = rt::sure(m.with(|v| -> Result<_, std::convert::Infallible> {
        running.notify_all();
        *v = if done.wait_timeout(2_000_000_000) {
            1
        } else {
            2
        };
        Ok(*v)
    }));
}

/// Cold-pool slot-0 stranding, played in a forked child on a fresh pool: slot 1
/// runs job `a`, which holds a `Mutex` until job `b` sets a `WaitFlag`; the owner (slot 0) forks
/// `b`, then parks on that flag and on the mutex, never in `pool_wait`. Crediting the owner with
/// running `b` itself left `b` queued behind the parked owner until both waits timed out.
pub(crate) fn cold_strand_scenario() -> i32 {
    let width: u64 = under_spawn_fresh_pool();
    if width < 3 {
        return 77;
    }
    let m = Mutex::<u64>::new(0);
    let running = WaitFlag::new();
    let done = WaitFlag::new();
    let code: i32 = {
        let off__ = os::on_pool();
        rt::tasks::scope(|scope_55__| {
            let a = {
                let done = &done;
                let m = &m;
                let running = &running;
                scope_55__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        cold_strand_holder(m, running, done);
                        Ok(())
                    }
                })
            };
            let started: bool = running.wait_timeout(5_000_000_000);
            let b = {
                let done = &done;
                scope_55__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        done.notify_all();
                        Ok(())
                    }
                })
            };
            let flagged: bool = done.wait_timeout(1_000_000_000);
            let seen: u64 = rt::sure(m.with(|v| -> Result<_, std::convert::Infallible> { Ok(*v) }));
            let _ = a.join();
            let _ = b.join();
            if !started {
                90
            } else if !flagged {
                91
            } else if seen != 1 {
                92
            } else {
                0
            }
        })
    };
    WaitFlag::close(running);
    WaitFlag::close(done);
    let _ = Mutex::<u64>::into_inner(m);
    code
}

#[test]
fn pooltasks_a_cold_pool_fork_still_runs_while_the_owner_parks_on_a_waitflag_and_a_mutex() {
    rt::testing::check(|| {
        let pid: i32 = a17_wait_unwind_child::fork();
        assert!(pid >= 0);
        if pid == 0 {
            let _ = a17_wait_unwind_child::alarm(20);
            let code: i32 = cold_strand_scenario();
            rt::raw::sys::proc_sys::_exit(code);
        }
        let mut st = SpawnStatus { value: 0 };
        loop {
            let got: Attempt<i32> = match 'try_57: {
                Ok(Attempt::Done(
                    match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_57 Err(e),
                    },
                ))
            } {
                Ok(v) => v,
                Err(Errno { code }) => rt::os::interrupted::<i32>(code),
            };
            if matches!(rt::os::settle(got)?, Some(_)) {
                break;
            }
        }
        let exited: bool = (st.value & 127) == 0;
        let code: i32 = (st.value >> 8) & 255;
        assert!(exited && (code == 0 || code == 77));
        Ok(())
    });
}

/// `pool_fork` copies an inline packet into its job slot via 8-byte atomic stores matching
/// `pool_read`: whole words for the prefix, then the `pay & 7` tail bytes packed into a zero-padded
/// `u64` written in one aligned relaxed `atomic_store_at<u64>`. The source here ends at a `PROT_NONE`
/// guard page, so any over-read past `env + pay` faults, and full words past `ceil(pay / 8) * 8` stay untouched.
#[test]
fn pool_inline_packet_copy_reads_exactly_pay_bytes_1_3_5_7_13_39_and_nothing_past_either_end() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") && !cfg!(target_os = "macos") {
            return Ok(());
        }
        let span: u64 = 65_536;
        let base: u64 = rt::raw::rt::rt_sys::mmap(
            0,
            span * 2,
            rt::rt::PROT_READ | rt::rt::PROT_WRITE,
            rt::rt::MAP_PRIVATE | rt::rt::MAP_ANON,
            -1,
            0,
        );
        assert!(base != 0xFFFF_FFFF_FFFF_FFFF);
        let guarded: i32 = rt::raw::rt::rt_sys::mprotect(base + span, span, rt::rt::PROT_NONE);
        assert_eq!(guarded, 0);
        // SAFETY: the number is a slot of a ring.
        let dst: Slot = unsafe { Slot::at(os::rt_alloc(64)) };
        assert!(!dst.is_none());
        let end_58__ = {
            let end_59__ = {
                for &pay in [1u64, 3u64, 5u64, 7u64, 13u64, 39u64].iter() {
                    for i in 0u64..64 {
                        // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
                        unsafe { os::set_byte(dst.addr(), i, 0xAA) };
                    }
                    let src: u64 = base + span - pay;
                    for i in 0u64..pay {
                        // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
                        unsafe { os::set_byte(src, i, (0x40 + i) as u8) };
                    }
                    pool_copy_inline_env(dst, src, pay);
                    for i in 0u64..JOB_ENV {
                        // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
                        assert_eq!(unsafe { os::byte_at(dst.addr(), i) }, 0xAA);
                    }
                    for i in 0u64..pay {
                        // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
                        assert_eq!(unsafe { os::byte_at(dst.addr(), JOB_ENV + i) }, unsafe {
                            os::byte_at(src, i)
                        });
                    }
                    let rounded: u64 = (pay + 7) & 0xFFFF_FFFF_FFFF_FFF8;
                    for i in pay..rounded {
                        // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
                        assert_eq!(unsafe { os::byte_at(dst.addr(), JOB_ENV + i) }, 0);
                    }
                    for i in rounded..(64 - JOB_ENV) {
                        // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
                        assert_eq!(unsafe { os::byte_at(dst.addr(), JOB_ENV + i) }, 0xAA);
                    }
                    pool_st(dst.word(JOB_CODE), 0x1111);
                    pool_st(dst.word(JOB_LIVE), 0x2222);
                    pool_st(dst.word(JOB_PAY), job_pack_pay(pay, 7));
                    let job: PoolJob = pool_read(dst);
                    assert!(job.pay == pay && job.tag == 7);
                    if pay <= 8 {
                        assert!(job.e1 == 0 && job.e2 == 0 && job.e3 == 0 && job.e4 == 0);
                    } else if pay <= 16 {
                        assert!(job.e2 == 0 && job.e3 == 0 && job.e4 == 0);
                    }
                }
                // Zero-byte and heap-spilled (> JOB_INLINE) jobs never load trailing poisoned words.
                for i in 0u64..64 {
                    // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
                    unsafe { os::set_byte(dst.addr(), i, 0xAA) };
                }
                pool_st(dst.word(JOB_CODE), 1);
                pool_st(dst.word(JOB_LIVE), 2);
                pool_st(dst.word(JOB_PAY), job_pack_pay(0, 0));
                let zj: PoolJob = pool_read(dst);
                assert!(zj.e0 == 0 && zj.e1 == 0 && zj.e2 == 0 && zj.e3 == 0 && zj.e4 == 0);
                pool_st(dst.word(JOB_ENV), 0xDEAD_BEEF);
                pool_st(dst.word(JOB_PAY), job_pack_pay(64, 3));
                let sj: PoolJob = pool_read(dst);
                assert!(
                    sj.e0 == 0xDEAD_BEEF && sj.e1 == 0 && sj.e2 == 0 && sj.e3 == 0 && sj.e4 == 0
                );
                Ok(())
            };
            let _ = rt::raw::rt::rt_sys::munmap(base, span * 2);
            end_59__
        };
        os::rt_free(dst.addr());
        end_58__
    });
}

pub(crate) const HINT_PROBE_VALUE_MASK: u64 = 0xFFFFF;

pub(crate) const HINT_PROBE_SLOTTED: u64 = 1u64 << 20u64;

pub(crate) const HINT_PROBE_BAD: u64 = 1u64 << 21u64;

/// A job's own [[pool_slot]] answer, checked against the hint it leaves: `x | HINT_PROBE_SLOTTED`
/// when the thread owns a slot (`slot < POOL_SLOTS`) and its hint agrees, `x` when the thread has
/// no slot, and `x | HINT_PROBE_BAD` on any disagreement.
pub(crate) fn pool_slot_hint_probe(x: u64) -> u64 {
    let slot: u64 = pool_slot();
    if slot >= POOL_MAX_SLOTS {
        if (x & 31) == 0 {
            os::yield_now();
        }
        return x;
    }
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let page: Page =
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) };
    let agrees: bool = pool_slot() == slot
        && os::tls_get(TLS_POOL_SLOT_HINT) == slot + 1
        && os::tls_get(TLS_POOL_SLOT_PAGE) == page.addr();
    if agrees {
        x | HINT_PROBE_SLOTTED
    } else {
        x | HINT_PROBE_BAD
    }
}

/// [[pool_slot]] answers from its per-thread hint once it has found the slot, and believes the hint
/// only while the page, the active slots and the slot's owner still agree: a hint naming another
/// thread's slot, an inactive slot (`>= active`) even if it holds this thread's tid, a slot past
/// `POOL_SLOTS`, or another page falls back to the scan and is repaired. A thread with no slot
/// answers none every time and keeps no hint.
#[test]
fn pool_slot_hint_hits_repeat_an_inactive_or_wrong_slot_or_page_falls_back_to_the_scan_a_slotless_thread_caches_nothing()
 {
    rt::testing::check(|| {
        assert!(
            TLS_POOL_SLOT_PAGE == TLS_CANCEL_HUB + 8
                && TLS_POOL_SLOT_HINT == TLS_POOL_SLOT_PAGE + 8
                && TLS_POOL_SLOT_HINT + 8 <= 256
        );
        let width: u64 = rt::tasks::width();
        if width < 2 {
            return Ok(());
        }
        // SAFETY: both names are for the same words, and the second record is not larger.
        let _ = pool_ensure_first_worker_on(unsafe { Page::at(pool_at(0).addr()) });
        // SAFETY: both names are for the same words, and the second record is not larger.
        let page: Page = unsafe { Page::at(pool_at(0).addr()) };
        let me: u64 = pool_slot();
        if me < POOL_MAX_SLOTS {
            assert!(
                os::tls_get(TLS_POOL_SLOT_PAGE) == page.addr()
                    && os::tls_get(TLS_POOL_SLOT_HINT) == me + 1
            );
            for _ in 0..1000u64 {
                assert_eq!(pool_slot(), me);
            }
            let other: u64 = if me == 0 { 1 } else { 0 };
            assert!(pool_ld(page.word(POOL_TIDS_OFF + (other << 3u64))) != os::pool_tid());
            os::tls_set(TLS_POOL_SLOT_HINT, other + 1);
            assert!(pool_slot() == me && os::tls_get(TLS_POOL_SLOT_HINT) == me + 1);
            let active: u64 = pool_active_slots(page);
            if active < POOL_SLOTS {
                let inactive: u64 = POOL_SLOTS - 1;
                let prev_tid: u64 = pool_ld(page.word(POOL_TIDS_OFF + (inactive << 3u64)));
                pool_st(
                    page.word(POOL_TIDS_OFF + (inactive << 3u64)),
                    os::pool_tid(),
                );
                os::tls_set(TLS_POOL_SLOT_PAGE, page.addr());
                os::tls_set(TLS_POOL_SLOT_HINT, inactive + 1);
                let got_active: u64 = pool_slot();
                let repaired_hint: u64 = os::tls_get(TLS_POOL_SLOT_HINT);
                pool_st(page.word(POOL_TIDS_OFF + (inactive << 3u64)), prev_tid);
                assert!(got_active == me && repaired_hint == me + 1);
            }
            os::tls_set(TLS_POOL_SLOT_HINT, POOL_MAX_SLOTS + 1);
            assert!(pool_slot() == me && os::tls_get(TLS_POOL_SLOT_HINT) == me + 1);
            os::tls_set(TLS_POOL_SLOT_PAGE, page.addr() ^ 0x1000);
            assert!(
                pool_slot() == me
                    && os::tls_get(TLS_POOL_SLOT_PAGE) == page.addr()
                    && os::tls_get(TLS_POOL_SLOT_HINT) == me + 1
            );
        }
        let items: Vec<u64> = wave_items(512);
        let out: Vec<u64> = {
            let off__ = os::on_pool();
            rt::tasks::par_map(&items, |&x| pool_slot_hint_probe(x))
        };
        assert_eq!(out.len() as u64, 512);
        let mut slotted: u64 = 0;
        for i in 0..512u64 {
            let v: u64 = out[i as usize];
            assert!((v & HINT_PROBE_BAD) == 0 && (v & HINT_PROBE_VALUE_MASK) == i);
            if (v & HINT_PROBE_SLOTTED) != 0 {
                slotted += 1;
            }
        }
        assert!((width <= 1 || slotted >= 1));
        let slotless: bool = {
            let off__ = os::off_pool();
            rt::tasks::scope(|scope_70__| {
                let t = scope_70__.fork(move || -> Result<_, std::convert::Infallible> {
                    let first: u64 = pool_slot();
                    let again: u64 = pool_slot();
                    Ok(first >= POOL_MAX_SLOTS
                        && again >= POOL_MAX_SLOTS
                        && os::tls_get(TLS_POOL_SLOT_HINT) == 0)
                });
                match t.join() {
                    Ok(v) => v,
                    Err(_) => false,
                }
            })
        };
        assert!(slotless);
        Ok(())
    });
}

/// The pool rebuilt in place, at the same page address a remap could hand back, must not answer from
/// the old pool's hint. The old pool gave this thread slot 1; the reset zeroes slot 1, and even if
/// inactive slot 1 (`>= active`) holds `me` with the hint pointing at it, `pool_slot` rejects the
/// inactive hint. Once a new worker owns slot 1 the hint names another thread's slot. Either way
/// the scan answers slot 0, and once slot 0 is taken from it the thread answers none. Played in a
/// forked child, which may reset its inherited pool.
pub(crate) fn pool_slot_rebuild_scenario() -> i32 {
    if (os::tls_get(TLS_FLAGS) & POOL_WORKER_BIT) != 0 {
        return 77;
    }
    if rt::tasks::width() < 2 {
        return 77;
    }
    // SAFETY: both names are for the same words, and the second record is not larger.
    let page: Page = unsafe { Page::at(pool_at(0).addr()) };
    let me: u64 = os::pool_tid();
    pool_st(page.word(POOL_TIDS_OFF + 8), me);
    os::tls_set(TLS_POOL_SLOT_PAGE, page.addr());
    os::tls_set(TLS_POOL_SLOT_HINT, 2);
    if under_spawn_fresh_pool() < 2 {
        return 77;
    }
    if pool_at(0).addr() != page.addr() {
        return 80;
    }
    if pool_ld(page.word(POOL_TIDS_OFF + 8)) != 0 {
        return 81;
    }
    if pool_active_slots(page) != 1 {
        return 88;
    }
    // Inactive slot 1 (`1 >= active == 1`) holds `me` while the TLS hint points right at it:
    // `pool_slot` must reject the inactive hint both when slot 0 owns `me` and when no active slot does.
    pool_st(page.word(POOL_TIDS_OFF + 8), me);
    os::tls_set(TLS_POOL_SLOT_PAGE, page.addr());
    os::tls_set(TLS_POOL_SLOT_HINT, 2);
    if pool_slot() != 0 || os::tls_get(TLS_POOL_SLOT_HINT) != 1 {
        return 82;
    }
    let flags0: u64 = os::tls_get(TLS_FLAGS);
    os::tls_set(TLS_FLAGS, flags0 | POOL_WORKER_BIT);
    pool_st(page.word(POOL_TIDS_OFF), 0);
    os::tls_set(TLS_POOL_SLOT_PAGE, page.addr());
    os::tls_set(TLS_POOL_SLOT_HINT, 2);
    let rejected_inactive: u64 = pool_slot();
    pool_st(page.word(POOL_TIDS_OFF + 8), 0);
    pool_st(page.word(POOL_TIDS_OFF), me);
    os::tls_set(TLS_FLAGS, flags0);
    if rejected_inactive < POOL_MAX_SLOTS {
        return 89;
    }
    if pool_slot() != 0 || os::tls_get(TLS_POOL_SLOT_HINT) != 1 {
        return 90;
    }
    // SAFETY: both names are for the same words, and the second record is not larger.
    if !pool_ensure_first_worker_on(unsafe { Page::at(pool_at(0).addr()) }) {
        return 83;
    }
    let t0: u64 = os::monotonic_ns();
    let owned: bool = loop {
        if page
            .w64(POOL_TIDS_OFF + 8)
            .load(rt::sync::Ordering::Acquire)
            != 0
        {
            break true;
        }
        if os::monotonic_ns() - t0 > 5_000_000_000 {
            break false;
        }
        os::yield_now();
    };
    if !owned {
        return 84;
    }
    os::tls_set(TLS_POOL_SLOT_HINT, 2);
    if pool_slot() != 0 || os::tls_get(TLS_POOL_SLOT_HINT) != 1 {
        return 85;
    }
    // Lose slot 0 while flagged a worker (so it is not claimed back): the hint still names slot 0,
    // which no longer names this thread, so the answer is none and the hint is left as it was.
    let flags: u64 = os::tls_get(TLS_FLAGS);
    os::tls_set(TLS_FLAGS, flags | POOL_WORKER_BIT);
    pool_st(page.word(POOL_TIDS_OFF), 0);
    let lost: u64 = pool_slot();
    let hint_after: u64 = os::tls_get(TLS_POOL_SLOT_HINT);
    pool_st(page.word(POOL_TIDS_OFF), me);
    os::tls_set(TLS_FLAGS, flags);
    if lost < POOL_MAX_SLOTS || hint_after != 1 {
        return 86;
    }
    if pool_slot() != 0 {
        return 87;
    }
    0
}

#[test]
fn pool_slot_hint_a_pool_rebuilt_at_the_same_address_never_answers_from_the_old_pool_s_hint() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") && !cfg!(target_os = "macos") {
            return Ok(());
        }
        {
            let pid: i32 = a17_wait_unwind_child::fork();
            assert!(pid >= 0);
            if pid == 0 {
                let _ = a17_wait_unwind_child::alarm(20);
                let code: i32 = pool_slot_rebuild_scenario();
                rt::raw::sys::proc_sys::_exit(code);
            }
            let mut st = SpawnStatus { value: 0 };
            loop {
                let got: Attempt<i32> = match 'try_73: {
                    Ok(Attempt::Done(
                        match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_73 Err(e),
                        },
                    ))
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => rt::os::interrupted::<i32>(code),
                };
                if matches!(rt::os::settle(got)?, Some(_)) {
                    break;
                }
            }
            let exited: bool = (st.value & 127) == 0;
            let code: i32 = (st.value >> 8) & 255;
            assert!(exited && (code == 0 || code == 77));
            Ok(())
        }
    });
}

/// Resets `ROOT_POOL_PAGE` and thread-local slot caches inside a forked child and latches `cpus`
/// and `BLOOD_THREADS` override `limit` (`0` = unset) before starting a fresh pool.
pub(crate) fn sync02_reset_pool(cpus: u64, limit: u64) {
    os::root(ROOT_POOL_PAGE).store(0, rt::sync::Ordering::SeqCst);
    os::tls_set(TLS_POOL_SLOT_PAGE, 0);
    os::tls_set(TLS_POOL_SLOT_HINT, 0);
    let _ = os::rt_sanitize_flags();
    pool_st(Word::stays(os::root(ROOT_POOL_CPUS)), cpus);
    pool_st(Word::stays(os::root(ROOT_POOL_LIMIT)), limit);
}

/// Resets `ROOT_POOL_PAGE` to a fresh zeroed page inside a forked child and starts a pool with
/// `cpus` available CPUs and `BLOOD_THREADS` override `limit` (`0` = unset) so neither compute
/// slots nor `OffPoolTasks` state inherit from the parent process.
pub(crate) fn sync02_fresh_pool_with(cpus: u64, limit: u64) -> u64 {
    sync02_reset_pool(cpus, limit);
    pool_start()
}

/// Resets `ROOT_POOL_PAGE` to a fresh zeroed page inside a forked child and starts a pool of exact
/// width `width` so neither compute slots nor `OffPoolTasks` state inherit from the parent process.
pub(crate) fn sync02_fresh_pool(width: u64) -> u64 {
    sync02_fresh_pool_with(width, width)
}

/// Starts this process's pool with `width` runnable tokens and exactly `width` carrier slots, so
/// once every slot has a thread its waiters steal as a fixed-size pool's do ([[pool_wait_local]]).
pub(crate) fn fixed_pool_start(width: u64) -> u64 {
    let _ = os::rt_sanitize_flags();
    pool_st(Word::stays(os::root(ROOT_POOL_CPUS)), width);
    pool_st(Word::stays(os::root(ROOT_POOL_LIMIT)), width);
    let got = pool_start();
    if pool_running() {
        pool_st(pool_at(POOL_WIDTH_OFF), width);
        pool_st(pool_at(POOL_BASE_CAP_OFF), width);
    }
    got
}

/// [[sync02_fresh_pool]] with exactly `width` carrier slots ([[fixed_pool_start]]).
pub(crate) fn sync02_fixed_pool(width: u64) -> u64 {
    os::root(ROOT_POOL_PAGE).store(0, rt::sync::Ordering::SeqCst);
    os::tls_set(TLS_POOL_SLOT_PAGE, 0);
    os::tls_set(TLS_POOL_SLOT_HINT, 0);
    fixed_pool_start(width)
}

pub(crate) fn sync02_run_child(mode: u64) -> Result<i32, Errno> {
    if !cfg!(target_os = "linux") && !cfg!(target_os = "macos") {
        return Ok(0);
    }
    assert_eq!(
        (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)),
        0
    );
    {
        let pid: i32 = a17_wait_unwind_child::fork();
        assert!(pid >= 0);
        if pid == 0 {
            let _ = a17_wait_unwind_child::alarm(20);
            let code: i32 = if mode == 0 {
                sync02_pick_and_forward_scenario()
            } else if mode <= 4 {
                sync02_wait_forward_scenario(mode - 1)
            } else if mode == 5 {
                sync02_inject_e2e_scenario()
            } else if mode == 6 {
                sync02_full_place_scenario()
            } else {
                sync02_grandchild_place_scenario()
            };
            a17_wait_unwind_child::exit_now(code);
        }
        let mut st = SpawnStatus { value: 0 };
        loop {
            let got: Attempt<i32> = match 'try_75: {
                Ok(Attempt::Done(
                    match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_75 Err(e),
                    },
                ))
            } {
                Ok(v) => v,
                Err(Errno { code }) => rt::os::interrupted::<i32>(code),
            };
            if matches!(rt::os::settle(got)?, Some(_)) {
                break;
            }
        }
        let exited: bool = (st.value & 127) == 0;
        assert!(exited);
        Ok((st.value >> 8) & 255)
    }
}

pub(crate) fn sync02_pick_and_forward_scenario() -> i32 {
    if (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)) != 0 {
        return 79;
    }
    if sync02_fresh_pool(4) != 4 {
        return 80;
    }
    // SAFETY: both names are for the same words, and the second record is not larger.
    if !pool_init_slot_on(unsafe { Page::at(pool_at(0).addr()) }, 1)
        || !pool_init_slot_on(unsafe { Page::at(pool_at(0).addr()) }, 2)
        || !pool_init_slot_on(unsafe { Page::at(pool_at(0).addr()) }, 3)
    {
        return 81;
    }
    // SAFETY: both names are for the same words, and the second record is not larger.
    let page: Page = unsafe { Page::at(pool_at(0).addr()) };
    let pk: u64 = page.word(POOL_PARKED_OFF).addr();
    // SAFETY: both names are for the same words, and the second record is not larger.
    let d0: Dq = page_deque_at(unsafe { Page::at(pool_at(0).addr()) }, 0);
    // SAFETY: both names are for the same words, and the second record is not larger.
    let d1: Dq = page_deque_at(unsafe { Page::at(pool_at(0).addr()) }, 1);
    // SAFETY: both names are for the same words, and the second record is not larger.
    let d2: Dq = page_deque_at(unsafe { Page::at(pool_at(0).addr()) }, 2);
    // SAFETY: both names are for the same words, and the second record is not larger.
    let d3: Dq = page_deque_at(unsafe { Page::at(pool_at(0).addr()) }, 3);
    let workers: u64 = 0xFFFF_FFFF_FFFF_FFFE;
    pool_st(page.word(POOL_WIDTH_OFF), 4);
    page.w64(POOL_SPAWNED_OFF)
        .store(4, rt::sync::Ordering::Release);
    // 1. `pool_mark_bit` reports whether it flipped the bit.
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if !pool_mark_bit(unsafe { Word::at(pk) }, 1, true) {
        return 82;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if pool_mark_bit(unsafe { Word::at(pk) }, 1, true) {
        return 83;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if !pool_mark_bit(unsafe { Word::at(pk) }, 1, false) {
        return 84;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if pool_mark_bit(unsafe { Word::at(pk) }, 1, false) {
        return 85;
    }
    // 2. `pool_wake_parked_mask` prefers idle slot 3 over `DQ_RUNNING` slot 1, `DQ_WAITING` slot 2, and slot 0.
    d1.w64(DQ_BUSY)
        .store(DQ_RUNNING, rt::sync::Ordering::SeqCst);
    d1.w64(DQ_WAIT_LIVE)
        .store(0x1000, rt::sync::Ordering::SeqCst);
    d2.w64(DQ_BUSY)
        .store(DQ_WAITING, rt::sync::Ordering::SeqCst);
    d2.w64(DQ_WAIT_LIVE).store(0, rt::sync::Ordering::SeqCst);
    d3.w64(DQ_BUSY).store(DQ_IDLE, rt::sync::Ordering::SeqCst);
    d3.w64(DQ_WAIT_LIVE).store(0, rt::sync::Ordering::SeqCst);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(pk) }
        .r64()
        .store(0x0F, rt::sync::Ordering::SeqCst);
    // SAFETY: both names are for the same words, and the second record is not larger.
    if !pool_wake_parked_word_on(unsafe { Page::at(pool_at(0).addr()) }, 0, workers) {
        return 86;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if unsafe { Word::at(pk) }
        .r64()
        .load(rt::sync::Ordering::Acquire)
        != 0x07
    {
        return 87;
    }
    if d3.w32(DQ_WAKE).load(rt::sync::Ordering::Acquire) != 1 {
        return 88;
    }
    if d1.w32(DQ_WAKE).load(rt::sync::Ordering::Acquire) != 0 {
        return 89;
    }
    if d2.w32(DQ_WAKE).load(rt::sync::Ordering::Acquire) != 0 {
        return 90;
    }
    if d0.w32(DQ_WAKE).load(rt::sync::Ordering::Acquire) != 0 {
        return 91;
    }
    // 3. `DQ_IDLE` with `DQ_WAIT_LIVE != 0` is still treated as waiting, so idle slot 2 wins over slot 1.
    d1.w64(DQ_BUSY).store(DQ_IDLE, rt::sync::Ordering::SeqCst);
    d1.w64(DQ_WAIT_LIVE)
        .store(0x2000, rt::sync::Ordering::SeqCst);
    d2.w64(DQ_BUSY).store(DQ_IDLE, rt::sync::Ordering::SeqCst);
    d2.w64(DQ_WAIT_LIVE).store(0, rt::sync::Ordering::SeqCst);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(pk) }
        .r64()
        .store(0x06, rt::sync::Ordering::SeqCst);
    // SAFETY: both names are for the same words, and the second record is not larger.
    if !pool_wake_parked_word_on(unsafe { Page::at(pool_at(0).addr()) }, 0, workers) {
        return 92;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if unsafe { Word::at(pk) }
        .r64()
        .load(rt::sync::Ordering::Acquire)
        != 0x02
    {
        return 93;
    }
    if d2.w32(DQ_WAKE).load(rt::sync::Ordering::Acquire) != 1 {
        return 94;
    }
    if d1.w32(DQ_WAKE).load(rt::sync::Ordering::Acquire) != 0 {
        return 95;
    }
    // 4. When only scope waiters remain, fall back to the lowest waiting slot (slot 1).
    d1.w64(DQ_BUSY)
        .store(DQ_RUNNING, rt::sync::Ordering::SeqCst);
    d2.w64(DQ_BUSY)
        .store(DQ_WAITING, rt::sync::Ordering::SeqCst);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(pk) }
        .r64()
        .store(0x06, rt::sync::Ordering::SeqCst);
    // SAFETY: both names are for the same words, and the second record is not larger.
    if !pool_wake_parked_word_on(unsafe { Page::at(pool_at(0).addr()) }, 0, workers) {
        return 96;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if unsafe { Word::at(pk) }
        .r64()
        .load(rt::sync::Ordering::Acquire)
        != 0x04
    {
        return 97;
    }
    if d1.w32(DQ_WAKE).load(rt::sync::Ordering::Acquire) != 1 {
        return 98;
    }
    // 5. Empty mask returns `false`; `pool_wake_or_spawn` wakes idle slot 2 ahead of waiter slot 1.
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(pk) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    // SAFETY: both names are for the same words, and the second record is not larger.
    if pool_wake_parked_word_on(unsafe { Page::at(pool_at(0).addr()) }, 0, workers) {
        return 99;
    }
    d2.w64(DQ_BUSY).store(DQ_IDLE, rt::sync::Ordering::SeqCst);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(pk) }
        .r64()
        .store(0x06, rt::sync::Ordering::SeqCst);
    // SAFETY: both names are for the same words, and the second record is not larger.
    pool_wake_or_spawn_on(unsafe { Page::at(pool_at(0).addr()) }, 2, true);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if unsafe { Word::at(pk) }
        .r64()
        .load(rt::sync::Ordering::Acquire)
        != 0x02
    {
        return 100;
    }
    if d2.w32(DQ_WAKE).load(rt::sync::Ordering::Acquire) != 2 {
        return 101;
    }
    // 6. `pool_forward_wake`: silent when empty; prefers idle worker; falls back to waiter; wakes slot 0
    //    only for `JOB_ROOT_SLOT0_TAG` (never foreign tags); also handles deque work.
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(pk) }
        .r64()
        .store(0x04, rt::sync::Ordering::SeqCst);
    // SAFETY: both names are for the same words, and the second record is not larger.
    pool_forward_wake_on(unsafe { Page::at(pool_at(0).addr()) }, 1);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if unsafe { Word::at(pk) }
        .r64()
        .load(rt::sync::Ordering::Acquire)
        != 0x04
    {
        return 102;
    }
    if d2.w32(DQ_WAKE).load(rt::sync::Ordering::Acquire) != 2 {
        return 103;
    }
    // SAFETY: the number is a slot of a ring.
    let inj_ring: Slot = unsafe { Slot::at(unwind_zero_buf(INJ_SLOTS << 6u64)) };
    let end_76__ = 'defer_76: {
        pool_st(page.word(INJ_RING_OFF), inj_ring.addr());
        pool_st(inj_ring.word(JOB_CODE), 1);
        pool_st(inj_ring.word(JOB_LIVE), 0x3000);
        pool_st(inj_ring.word(JOB_PAY), job_pack_pay(0, 7));
        page.w64(INJ_HEAD_OFF).store(0, rt::sync::Ordering::Release);
        page.w64(INJ_TAIL_OFF).store(1, rt::sync::Ordering::Release);
        d2.w64(DQ_BUSY)
            .store(DQ_RUNNING, rt::sync::Ordering::SeqCst);
        d3.w64(DQ_BUSY).store(DQ_IDLE, rt::sync::Ordering::SeqCst);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(pk) }
            .r64()
            .store(0x0C, rt::sync::Ordering::SeqCst);
        // SAFETY: both names are for the same words, and the second record is not larger.
        pool_forward_wake_on(unsafe { Page::at(pool_at(0).addr()) }, 1);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        if unsafe { Word::at(pk) }
            .r64()
            .load(rt::sync::Ordering::Acquire)
            != 0x04
        {
            break 'defer_76 104;
        }
        if d3.w32(DQ_WAKE).load(rt::sync::Ordering::Acquire) != 2 {
            break 'defer_76 105;
        }
        // SAFETY: both names are for the same words, and the second record is not larger.
        pool_forward_wake_on(unsafe { Page::at(pool_at(0).addr()) }, 1);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        if unsafe { Word::at(pk) }
            .r64()
            .load(rt::sync::Ordering::Acquire)
            != 0
        {
            break 'defer_76 106;
        }
        if d2.w32(DQ_WAKE).load(rt::sync::Ordering::Acquire) != 3 {
            break 'defer_76 107;
        }
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(pk) }
            .r64()
            .store(1, rt::sync::Ordering::SeqCst);
        // SAFETY: both names are for the same words, and the second record is not larger.
        pool_forward_wake_on(unsafe { Page::at(pool_at(0).addr()) }, 1);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        if unsafe { Word::at(pk) }
            .r64()
            .load(rt::sync::Ordering::Acquire)
            != 1
        {
            break 'defer_76 108;
        }
        if d0.w32(DQ_WAKE).load(rt::sync::Ordering::Acquire) != 0 {
            break 'defer_76 109;
        }
        pool_st(inj_ring.word(JOB_PAY), job_pack_pay(0, JOB_ROOT_SLOT0_TAG));
        // SAFETY: both names are for the same words, and the second record is not larger.
        pool_forward_wake_on(unsafe { Page::at(pool_at(0).addr()) }, 1);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        if unsafe { Word::at(pk) }
            .r64()
            .load(rt::sync::Ordering::Acquire)
            != 0
        {
            break 'defer_76 110;
        }
        if d0.w32(DQ_WAKE).load(rt::sync::Ordering::Acquire) != 1 {
            break 'defer_76 111;
        }
        page.w64(INJ_TAIL_OFF).store(0, rt::sync::Ordering::Release);
        d3.w64(DQ_TOP).store(0, rt::sync::Ordering::Release);
        d3.w64(DQ_BOTTOM).store(1, rt::sync::Ordering::Release);
        d2.w64(DQ_BUSY).store(DQ_IDLE, rt::sync::Ordering::SeqCst);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(pk) }
            .r64()
            .store(0x04, rt::sync::Ordering::SeqCst);
        // SAFETY: both names are for the same words, and the second record is not larger.
        pool_forward_wake_on(unsafe { Page::at(pool_at(0).addr()) }, 1);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        if unsafe { Word::at(pk) }
            .r64()
            .load(rt::sync::Ordering::Acquire)
            != 0
        {
            break 'defer_76 112;
        }
        if d2.w32(DQ_WAKE).load(rt::sync::Ordering::Acquire) != 4 {
            break 'defer_76 113;
        }
        0
    };
    os::rt_free(inj_ring.addr());
    end_76__
}

/// Deterministic `pool_wait` wake-forwarding test on a real worker (slot 1) with synthetic parked
/// idle slot 2 (no OS thread, `INJ_RING_OFF == 0` so even a spurious wake's `pool_inj_take` is safe):
/// - `mode == 0`: normal `pool_park`, bit 1 cleared externally -> forwards wake to slot 2.
/// - `mode == 1`: tag-collided `pool_park_ext`, bit 1 cleared externally -> forwards wake to slot 2.
/// - `mode == 2`: normal `pool_park`, bit 1 left set (self-cleared) -> does not wake slot 2.
/// - `mode == 3`: deep-parked (`DQ_HELP == HELP_DEPTH_MAX`), deep bit cleared externally -> does not wake slot 2.
pub(crate) fn sync02_wait_forward_scenario(mode: u64) -> i32 {
    if (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)) != 0 {
        return 79;
    }
    if sync02_fixed_pool(2) != 2 {
        return 80;
    }
    // SAFETY: both names are for the same words, and the second record is not larger.
    if !pool_init_slot_on(unsafe { Page::at(pool_at(0).addr()) }, 2) {
        return 81;
    }
    // SAFETY: both names are for the same words, and the second record is not larger.
    let page: Page = unsafe { Page::at(pool_at(0).addr()) };
    // No rescue thread: a pass would hand the fake injector job below to synthetic slot 2 and race
    // the exact wake counts. A budget of exactly the carrier cap leaves no unit for one.
    page.w64(BLK_BUDGET_OFF)
        .store(2, rt::sync::Ordering::SeqCst);
    let pk: u64 = page.word(POOL_PARKED_OFF).addr();
    let dpk: u64 = page.word(POOL_DEEP_PARKED_OFF).addr();
    // SAFETY: both names are for the same words, and the second record is not larger.
    let d1: Dq = page_deque_at(unsafe { Page::at(pool_at(0).addr()) }, 1);
    // SAFETY: both names are for the same words, and the second record is not larger.
    let d2: Dq = page_deque_at(unsafe { Page::at(pool_at(0).addr()) }, 2);
    let live1: u64 = unwind_zero_buf(8);
    let end_77__ = {
        let init_live: u64 = if mode == 1 {
            (1u64 << LIVE_TAG_SHIFT) | 1
        } else {
            1
        };
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(live1) }
            .r64()
            .store(init_live, rt::sync::Ordering::SeqCst);
        let w1_exited = WaitFlag::new();
        let w1_hold = WaitFlag::new();
        let code: i32 = {
            let off__ = os::on_pool();
            rt::tasks::scope(|scope_78__| {
                let w1 = {
                    let w1_exited = &w1_exited;
                    let w1_hold = &w1_hold;
                    scope_78__.fork(move || -> Result<_, std::convert::Infallible> {
                        if pool_slot() != 1 {
                            w1_exited.notify_all();
                            Ok(1u64)
                        } else {
                            if mode == 3 {
                                let saved: u64 = d1.w64(DQ_HELP).get();
                                d1.w64(DQ_HELP).set(HELP_DEPTH_MAX);
                                pool_wait_with(live1, 0, 1, WaitHelp::WidenWhenFull);
                                d1.w64(DQ_HELP).set(saved);
                            } else {
                                pool_wait_with(live1, 0, 1, WaitHelp::WidenWhenFull);
                            }
                            w1_exited.notify_all();
                            // Poll for the same reason the parent does below: a park would hand off too.
                            let t1: u64 = os::monotonic_ns();
                            while !w1_hold.is_set()
                                && sub_sat_u64(os::monotonic_ns(), t1) < 5_000_000_000
                            {
                                os::yield_now();
                            }
                            Ok(0u64)
                        }
                    })
                };
                let t0: u64 = os::monotonic_ns();
                let parked_ok: bool = loop {
                    let sp: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
                    let wl: u64 = d1.w64(DQ_WAIT_LIVE).load(rt::sync::Ordering::Acquire);
                    let bit_ok: bool = if mode == 3 {
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        (unsafe { Word::at(dpk) }
                            .r64()
                            .load(rt::sync::Ordering::Acquire)
                            & 2)
                            != 0
                    } else {
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        (unsafe { Word::at(pk) }
                            .r64()
                            .load(rt::sync::Ordering::Acquire)
                            & 2)
                            != 0
                    };
                    let ext_ok: bool = mode != 1
                        || page
                            .w32(INJ_EXT_WAITERS_OFF)
                            .load(rt::sync::Ordering::Acquire)
                            >= 1;
                    if sp == 2 && wl == live1 && bit_ok && ext_ok {
                        break true;
                    }
                    if sub_sat_u64(os::monotonic_ns(), t0) > 5_000_000_000 {
                        break false;
                    }
                    os::yield_now();
                };
                let res: i32 = if !parked_ok {
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    unsafe { Word::at(live1) }
                        .r64()
                        .store(0, rt::sync::Ordering::SeqCst);
                    // SAFETY: both names are for the same words, and the second record is not larger.
                    pool_wake_at(unsafe { Page::at(pool_at(0).addr()) }, 1);
                    82
                } else {
                    d2.w64(DQ_BUSY).store(DQ_IDLE, rt::sync::Ordering::SeqCst);
                    d2.w64(DQ_WAIT_LIVE).store(0, rt::sync::Ordering::SeqCst);
                    d2.w32(DQ_WAKE).store(0, rt::sync::Ordering::SeqCst);
                    pool_st(page.word(POOL_WIDTH_OFF), 3);
                    page.w64(POOL_SPAWNED_OFF)
                        .store(3, rt::sync::Ordering::Release);
                    // Publish parked bit 2 and pending injector work before clearing `live1`: if slot 1
                    // paused between setting its parked bit and its post-mark recheck, seeing `live1 == 0`
                    // (or `INJ_TAIL_OFF == 1`) skips `park_u32` yet still observes both bit 2 and pending
                    // work when `pool_wait` exits. `INJ_RING_OFF` stays 0 on the fresh page, so even if
                    // slot 1 enters `pool_inj_take` before `live1 == 0`, it gets `none` without draining
                    // `INJ_HEAD_OFF`.
                    let cleared_ok: bool = if mode == 0 || mode == 1 {
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        pool_mark_bit(unsafe { Word::at(pk) }, 1, false)
                    } else if mode == 3 {
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        pool_mark_bit(unsafe { Word::at(dpk) }, 1, false)
                    } else {
                        true
                    };
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    let _ = pool_mark_bit(unsafe { Word::at(pk) }, 2, true);
                    page.w64(INJ_TAIL_OFF).store(1, rt::sync::Ordering::SeqCst);
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    unsafe { Word::at(live1) }
                        .r64()
                        .store(0, rt::sync::Ordering::SeqCst);
                    // SAFETY: both names are for the same words, and the second record is not larger.
                    pool_wake_at(unsafe { Page::at(pool_at(0).addr()) }, 1);
                    // Poll rather than park: a park would give this thread's token back and hand the
                    // synthetic injector job to slot 2 itself ([[enter_blocking]]).
                    let t1: u64 = os::monotonic_ns();
                    let exited: bool = loop {
                        if w1_exited.is_set() {
                            break true;
                        }
                        if sub_sat_u64(os::monotonic_ns(), t1) > 5_000_000_000 {
                            break false;
                        }
                        os::yield_now();
                    };
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    let bit2: u64 = unsafe { Word::at(pk) }
                        .r64()
                        .load(rt::sync::Ordering::SeqCst)
                        & 4;
                    let wake2: u32 = d2.w32(DQ_WAKE).load(rt::sync::Ordering::SeqCst);
                    page.w64(INJ_TAIL_OFF).store(0, rt::sync::Ordering::SeqCst);
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    let _ = pool_mark_bit(unsafe { Word::at(pk) }, 2, false);
                    pool_st(page.word(POOL_WIDTH_OFF), 2);
                    page.w64(POOL_SPAWNED_OFF)
                        .store(2, rt::sync::Ordering::Release);
                    let want_forward: bool = mode == 0 || mode == 1;
                    if !cleared_ok {
                        83
                    } else if !exited {
                        84
                    } else if want_forward && (bit2 != 0 || wake2 != 1) {
                        85
                    } else if !want_forward && (bit2 == 0 || wake2 != 0) {
                        86
                    } else {
                        0
                    }
                };
                w1_hold.notify_all();
                let w1_rc: u64 = match w1.join() {
                    Ok(v) => v,
                    Err(_) => 99,
                };
                if res != 0 {
                    res
                } else if w1_rc != 0 {
                    87
                } else {
                    0
                }
            })
        };
        WaitFlag::close(w1_exited);
        WaitFlag::close(w1_hold);
        code
    };
    os::rt_free(live1);
    end_77__
}

/// Two threads in all, the owner's and one carrier's. Whether the child blocked on the carrier met
/// its sibling, which only the owner is left to run.
pub(crate) fn sync02_full_place_scenario() -> i32 {
    if sync02_fixed_pool(2) != 2 {
        return 80;
    }
    let second = WaitFlag::new();
    let met: bool = {
        let off__ = os::on_pool();
        os::scope_places(2);
        rt::tasks::scope(|scope_82__| {
            let a = {
                let second = &second;
                scope_82__.fork(move || -> Result<_, std::convert::Infallible> {
                    Ok(second.wait_timeout(5_000_000_000))
                })
            };
            let b = {
                let second = &second;
                scope_82__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        second.notify_all();
                        Ok(())
                    }
                })
            };
            let c = scope_82__.fork(move || -> Result<_, std::convert::Infallible> { Ok(1u64) });
            let _ = c.join();
            let _ = b.join();
            rt::sure(a.join())
        })
    };
    WaitFlag::close(second);
    if met { 0 } else { 81 }
}

/// Waits until two children run, then for `flag`, which a child of its own sets.
pub(crate) fn sync02_ask_grandchild(running: &Atomic<u32>, flag: &WaitFlag) -> bool {
    while running.load(rt::sync::Ordering::Acquire) < 2 {
        nap_ms(1);
    }
    rt::tasks::scope(|scope_84__| {
        let set = scope_84__.fork(move || -> Result<_, std::convert::Infallible> {
            {
                flag.notify_all();
                Ok(())
            }
        });
        let met = flag.wait_timeout(5_000_000_000);
        let _ = set.join();
        met
    })
}

/// Three threads in all. Both carriers wait for a flag that a child of the first child sets, and only
/// the owner is left to run it, though it is neither the owner's own nor in its queue. Whether both
/// saw the flag.
pub(crate) fn sync02_grandchild_place_scenario() -> i32 {
    if sync02_fixed_pool(3) != 3 {
        return 82;
    }
    let running = Atomic::<u32>::new(0);
    let flag = WaitFlag::new();
    let met: bool = {
        let off__ = os::on_pool();
        os::scope_places(2);
        rt::tasks::scope(|scope_85__| {
            let a = {
                let flag = &flag;
                let running = &running;
                scope_85__.fork(move || -> Result<_, std::convert::Infallible> {
                    let _ = running.fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(sync02_ask_grandchild(running, flag))
                })
            };
            let b = {
                let flag = &flag;
                let running = &running;
                scope_85__.fork(move || -> Result<_, std::convert::Infallible> {
                    let _ = running.fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(flag.wait_timeout(5_000_000_000))
                })
            };
            let c = scope_85__.fork(move || -> Result<_, std::convert::Infallible> { Ok(1u64) });
            let _ = c.join();
            let met_a = rt::sure(a.join());
            rt::sure(b.join()) && met_a
        })
    };
    WaitFlag::close(flag);
    let _ = Atomic::<u32>::into_inner(running);
    if met { 0 } else { 83 }
}

/// Runs on a `OffPoolTasks` worker (foreign root tag >= 2): injects one `PoolTasks` job recording
/// the slot that executed it, then parks on `done` outside `pool_wait` before joining.
pub(crate) fn sync02_foreign_inject(runner: &Atomic<u32>, done: &WaitFlag) -> u64 {
    {
        let off__ = os::on_pool();
        rt::tasks::scope(|scope_86__| {
            let b = scope_86__.fork(move || -> Result<_, std::convert::Infallible> {
                let _ = runner.store(pool_slot() as u32, rt::sync::Ordering::SeqCst);
                done.notify_all();
                Ok(42u64)
            });
            let got: bool = done.wait_timeout(5_000_000_000);
            let _ = b.join();
            if got { 1 } else { 2 }
        })
    }
}

/// End-to-end 3-slot `PoolTasks` + `OffPoolTasks` regression for foreign-thread `pool_inject`:
/// (A) With slot 1 in `pool_wait` and slot 2 idle, a foreign `OffPoolTasks` thread injecting `B`
///     completes while the foreign thread parks on `WaitFlag` and a detached worker (never slot 0)
///     runs `B`. Exact mask-selection assertions live in `sync02_pick_and_forward_scenario` because
///     a live worker may legitimately be at its post-mark recheck when `B` is published.
/// (B) When both slot 1 and slot 2 are parked in `pool_wait`, the foreign thread injects `B`, and
///     slot 1's own `live1` completes so it exits `pool_wait` and immediately blocks on `b2_done`,
///     `B` still runs on a detached worker (never slot 0, never deadlocking).
pub(crate) fn sync02_inject_e2e_scenario() -> i32 {
    if (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)) != 0 {
        return 79;
    }
    if sync02_fixed_pool(3) != 3 {
        return 80;
    }
    // SAFETY: both names are for the same words, and the second record is not larger.
    let page: Page = unsafe { Page::at(pool_at(0).addr()) };
    let pk: u64 = page.word(POOL_PARKED_OFF).addr();
    // SAFETY: both names are for the same words, and the second record is not larger.
    let d1: Dq = page_deque_at(unsafe { Page::at(pool_at(0).addr()) }, 1);
    // SAFETY: both names are for the same words, and the second record is not larger.
    let d2: Dq = page_deque_at(unsafe { Page::at(pool_at(0).addr()) }, 2);
    let live1: u64 = unwind_zero_buf(8);
    let live2: u64 = unwind_zero_buf(8);
    let end_87__ = {
        let end_88__ = 'defer_88: {
            // Part A: slot 1 parked in `pool_wait(live1)`, slot 2 parked idle.
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            unsafe { Word::at(live1) }
                .r64()
                .store(1, rt::sync::Ordering::SeqCst);
            let w1_started = WaitFlag::new();
            let w1_go = WaitFlag::new();
            let w2_started = WaitFlag::new();
            let w2_go = WaitFlag::new();
            let b_done = WaitFlag::new();
            let b_runner = Atomic::<u32>::new(0);
            let s1_id = Atomic::<u32>::new(0);
            let s2_id = Atomic::<u32>::new(0);
            let rc_a: i32 = {
                let off__ = os::on_pool();
                rt::tasks::scope(|scope_89__| {
                    let w1 = {
                        let s1_id = &s1_id;
                        let w1_go = &w1_go;
                        let w1_started = &w1_started;
                        scope_89__.fork(move || -> Result<_, std::convert::Infallible> {
                            let _ = s1_id.store(pool_slot() as u32, rt::sync::Ordering::SeqCst);
                            w1_started.notify_all();
                            let _ = w1_go.wait_timeout(5_000_000_000);
                            pool_wait_with(live1, 0, 1, WaitHelp::WidenWhenFull);
                            Ok(0u64)
                        })
                    };
                    let _ = w1_started.wait_timeout(5_000_000_000);
                    let w2 = {
                        let s2_id = &s2_id;
                        let w2_go = &w2_go;
                        let w2_started = &w2_started;
                        scope_89__.fork(move || -> Result<_, std::convert::Infallible> {
                            let _ = s2_id.store(pool_slot() as u32, rt::sync::Ordering::SeqCst);
                            w2_started.notify_all();
                            let _ = w2_go.wait_timeout(5_000_000_000);
                            Ok(0u64)
                        })
                    };
                    let _ = w2_started.wait_timeout(5_000_000_000);
                    w2_go.notify_all();
                    w1_go.notify_all();
                    let _ = w2.join();
                    let t0: u64 = os::monotonic_ns();
                    let ready: bool = loop {
                        let sp: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        let m: u64 = unsafe { Word::at(pk) }
                            .r64()
                            .load(rt::sync::Ordering::Acquire);
                        let wl1: u64 = d1.w64(DQ_WAIT_LIVE).load(rt::sync::Ordering::Acquire);
                        if sp == 3 && (m & 6) == 6 && wl1 == live1 && pool_worker_available(page, 2)
                        {
                            break true;
                        }
                        if os::monotonic_ns() - t0 > 5_000_000_000 {
                            break false;
                        }
                        os::yield_now();
                    };
                    let f_ok: u64 = if !ready {
                        0
                    } else {
                        {
                            let off__ = os::off_pool();
                            rt::tasks::scope(|scope_91__| {
                                let f = {
                                    let b_done = &b_done;
                                    let b_runner = &b_runner;
                                    scope_91__.fork(
                                        move || -> Result<_, std::convert::Infallible> {
                                            Ok(sync02_foreign_inject(b_runner, b_done))
                                        },
                                    )
                                };
                                match f.join() {
                                    Ok(v) => v,
                                    Err(_) => 3,
                                }
                            })
                        }
                    };
                    pool_done(live1);
                    let w1_rc: u64 = match w1.join() {
                        Ok(v) => v,
                        Err(_) => 3,
                    };
                    if !ready {
                        81
                    } else if f_ok != 1 {
                        82
                    } else if w1_rc != 0 {
                        83
                    } else {
                        0
                    }
                })
            };
            let got_s1: u32 = Atomic::<u32>::into_inner(s1_id);
            let got_s2: u32 = Atomic::<u32>::into_inner(s2_id);
            let got_runner: u32 = Atomic::<u32>::into_inner(b_runner);
            WaitFlag::close(w1_started);
            WaitFlag::close(w1_go);
            WaitFlag::close(w2_started);
            WaitFlag::close(w2_go);
            WaitFlag::close(b_done);
            if rc_a != 0 {
                break 'defer_88 rc_a;
            }
            if got_s1 != 1 || got_s2 != 2 {
                break 'defer_88 84;
            }
            if got_runner != 1 && got_runner != 2 {
                break 'defer_88 85;
            }
            // Part B: both slot 1 and slot 2 parked in `pool_wait`; slot 1 exits right as `B` is injected
            // and blocks on `b2_done` outside `pool_wait`.
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            unsafe { Word::at(live1) }
                .r64()
                .store(1, rt::sync::Ordering::SeqCst);
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            unsafe { Word::at(live2) }
                .r64()
                .store(1, rt::sync::Ordering::SeqCst);
            let a_started = WaitFlag::new();
            let b_started = WaitFlag::new();
            let both_go = WaitFlag::new();
            let b2_done = WaitFlag::new();
            let b2_runner = Atomic::<u32>::new(0);
            let rc_b: i32 = {
                let off__ = os::on_pool();
                rt::tasks::scope(|scope_92__| {
                    let p1 = {
                        let a_started = &a_started;
                        let b2_done = &b2_done;
                        let both_go = &both_go;
                        scope_92__.fork(move || -> Result<_, std::convert::Infallible> {
                            a_started.notify_all();
                            let _ = both_go.wait_timeout(5_000_000_000);
                            pool_wait_with(live1, 0, 1, WaitHelp::WidenWhenFull);
                            if b2_done.wait_timeout(5_000_000_000) {
                                Ok(1u64)
                            } else {
                                Ok(2u64)
                            }
                        })
                    };
                    let _ = a_started.wait_timeout(5_000_000_000);
                    let p2 = {
                        let b2_done = &b2_done;
                        let b_started = &b_started;
                        let both_go = &both_go;
                        scope_92__.fork(move || -> Result<_, std::convert::Infallible> {
                            b_started.notify_all();
                            let _ = both_go.wait_timeout(5_000_000_000);
                            pool_wait_with(live2, 0, 1, WaitHelp::WidenWhenFull);
                            if b2_done.wait_timeout(5_000_000_000) {
                                Ok(1u64)
                            } else {
                                Ok(2u64)
                            }
                        })
                    };
                    let _ = b_started.wait_timeout(5_000_000_000);
                    both_go.notify_all();
                    let t0: u64 = os::monotonic_ns();
                    let ready: bool = loop {
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        let m: u64 = unsafe { Word::at(pk) }
                            .r64()
                            .load(rt::sync::Ordering::Acquire);
                        let wl1: u64 = d1.w64(DQ_WAIT_LIVE).load(rt::sync::Ordering::Acquire);
                        let wl2: u64 = d2.w64(DQ_WAIT_LIVE).load(rt::sync::Ordering::Acquire);
                        let both_tagged: bool =
                            (wl1 == live1 && wl2 == live2) || (wl1 == live2 && wl2 == live1);
                        if (m & 6) == 6 && both_tagged {
                            break true;
                        }
                        if os::monotonic_ns() - t0 > 5_000_000_000 {
                            break false;
                        }
                        os::yield_now();
                    };
                    let low_live: u64 = d1.w64(DQ_WAIT_LIVE).load(rt::sync::Ordering::Acquire);
                    let tail0: u64 = page.w64(INJ_TAIL_OFF).load(rt::sync::Ordering::Acquire);
                    let f_ok: u64 = if !ready {
                        0
                    } else {
                        {
                            let off__ = os::off_pool();
                            rt::tasks::scope(|scope_94__| {
                                let f = {
                                    let b2_done = &b2_done;
                                    let b2_runner = &b2_runner;
                                    scope_94__.fork(
                                        move || -> Result<_, std::convert::Infallible> {
                                            Ok(sync02_foreign_inject(b2_runner, b2_done))
                                        },
                                    )
                                };
                                let t1: u64 = os::monotonic_ns();
                                let injected: bool = loop {
                                    if page.w64(INJ_TAIL_OFF).load(rt::sync::Ordering::Acquire)
                                        != tail0
                                    {
                                        break true;
                                    }
                                    if os::monotonic_ns() - t1 > 5_000_000_000 {
                                        break false;
                                    }
                                    os::yield_now();
                                };
                                pool_done(low_live);
                                let joined: u64 = match f.join() {
                                    Ok(v) => v,
                                    Err(_) => 3,
                                };
                                if !injected { 4 } else { joined }
                            })
                        }
                    };
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    if (unsafe { Word::at(live1) }
                        .r64()
                        .load(rt::sync::Ordering::Acquire)
                        & LIVE_COUNT)
                        != 0
                    {
                        pool_done(live1);
                    }
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    if (unsafe { Word::at(live2) }
                        .r64()
                        .load(rt::sync::Ordering::Acquire)
                        & LIVE_COUNT)
                        != 0
                    {
                        pool_done(live2);
                    }
                    let p1_rc: u64 = match p1.join() {
                        Ok(v) => v,
                        Err(_) => 3,
                    };
                    let p2_rc: u64 = match p2.join() {
                        Ok(v) => v,
                        Err(_) => 3,
                    };
                    if !ready {
                        86
                    } else if f_ok == 4 {
                        90
                    } else if f_ok != 1 {
                        87
                    } else if p1_rc != 1 || p2_rc != 1 {
                        88
                    } else {
                        0
                    }
                })
            };
            let got_r2: u32 = Atomic::<u32>::into_inner(b2_runner);
            WaitFlag::close(a_started);
            WaitFlag::close(b_started);
            WaitFlag::close(both_go);
            WaitFlag::close(b2_done);
            if rc_b != 0 {
                break 'defer_88 rc_b;
            }
            if got_r2 != 1 && got_r2 != 2 {
                break 'defer_88 89;
            }
            0
        };
        os::rt_free(live2);
        end_88__
    };
    os::rt_free(live1);
    end_87__
}

/// Regression (SYNC-02): `pool_wake_parked_mask` prefers idle detached workers over `pool_wait`
/// waiters, and `pool_forward_wake` forwards wakes only when stealable work remains (never waking
/// slot 0 for foreign-tag jobs).
#[test]
fn sync_02_pool_wake_parked_mask_prefers_idle_workers_and_pool_forward_wake_respects_work_and_root_tags()
 {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") && !cfg!(target_os = "macos") {
            return Ok(());
        }
        assert_eq!(sync02_run_child(0)?, 0);
        Ok(())
    });
}

/// Regression (SYNC-02): leaving `pool_wait` via `pool_waited` after an external `POOL_PARKED_OFF`
/// clear (both `pool_park` and tag-collided `pool_park_ext`) forwards a wake to a parked idle
/// worker while self-cleared and deep-parked exits do not.
#[test]
fn sync_02_pool_wait_forwards_externally_cleared_wake_on_exit_without_waking_on_self_clear_or_deep_park()
 {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") && !cfg!(target_os = "macos") {
            return Ok(());
        }
        for mode in 1u64..5 {
            assert_eq!(sync02_run_child(mode)?, 0);
        }
        Ok(())
    });
}

/// A fork waiting for a `max_concurrency` place runs its scope's queued child when no thread is left
/// to: the pool's only carrier holds the first child, which ends once the second has run.
#[test]
fn a_fork_waiting_for_a_place_runs_a_queued_child_itself_once_the_only_carrier_is_blocked() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") && !cfg!(target_os = "macos") {
            return Ok(());
        }
        assert_eq!(sync02_run_child(6)?, 0);
        Ok(())
    });
}

#[test]
fn a_fork_waiting_for_a_place_runs_another_scope_s_job_once_every_carrier_waits_for_it() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") && !cfg!(target_os = "macos") {
            return Ok(());
        }
        assert_eq!(sync02_run_child(7)?, 0);
        Ok(())
    });
}

/// How long an owner parked for a place sleeps once a child ends, at most three seconds.
pub(crate) fn place_wake_ns() -> u64 {
    let live: u64 = os::rt_alloc(8);
    if live == 0 {
        return 0xFFFF_FFFF_FFFF_FFFF;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(live) }
        .r64()
        .store(2 | LIVE_PLACE_BIT, rt::sync::Ordering::SeqCst);
    let parks = WaitFlag::new();
    let slept: u64 = {
        let off__ = os::off_pool();
        rt::tasks::scope(|scope_97__| {
            let owner = {
                let parks = &parks;
                scope_97__.fork(move || -> Result<_, std::convert::Infallible> {
                    parks.notify_all();
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    park_u32_timeout(unsafe { Word::at(live) }.r32(), 2u32, 3_000_000_000u64, 0);
                    Ok(os::monotonic_ns())
                })
            };
            let parked = parks.wait_timeout(3_000_000_000);
            nap_ms(20);
            let t0 = os::monotonic_ns();
            pool_done(live);
            let t1 = rt::sure(owner.join());
            if parked && t1 > t0 {
                t1 - t0
            } else {
                0xFFFF_FFFF_FFFF_FFFF
            }
        })
    };
    WaitFlag::close(parks);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    let left: u64 = unsafe { Word::at(live) }
        .r64()
        .load(rt::sync::Ordering::SeqCst);
    os::rt_free(live);
    if left == 1 | LIVE_PLACE_BIT {
        slept
    } else {
        0xFFFF_FFFF_FFFF_FFFF
    }
}

/// The owner parks a slice at a time, so a wake that never came would only show as a slow program.
/// Without one it sleeps a second or more here. A few rounds allow for a busy machine.
#[test]
fn a_child_that_ends_wakes_an_owner_parked_for_a_place() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") && !cfg!(target_os = "macos") {
            return Ok(());
        }
        let woken: bool = 'find_98: {
            for _ in 0u64..5 {
                if place_wake_ns() < 500_000_000 {
                    break 'find_98 true;
                }
            }
            false
        };
        assert!(woken);
        Ok(())
    });
}

/// Regression (SYNC-02): on a 3-slot pool, a foreign `OffPoolTasks` thread injecting a `PoolTasks`
/// job completes on a detached worker (never slot 0) both with an idle worker present and when the
/// lower parked waiter exits `pool_wait` and immediately blocks on `WaitFlag`.
#[test]
fn sync_02_foreign_pool_inject_on_3_slot_pool_wakes_idle_worker_and_survives_finishing_waiter() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") && !cfg!(target_os = "macos") {
            return Ok(());
        }
        assert_eq!(sync02_run_child(5)?, 0);
        Ok(())
    });
}

/// Runs inside a forked child with `ROOT_POOL_PAGE` cleared to 0: verifies `pool_done_at(0)`,
/// `pool_done`, oversized `pool_fork` fallback, already-satisfied `pool_wait`, and
/// `pool_block_hint` never map a pool page, then verifies `pool_done` still wakes both a tagged
/// slot and an off-pool waiter once a pool page is published.
pub(crate) fn pool_done_unmapped_scenario(live: u64, cell: u64) -> i32 {
    if (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)) != 0 {
        return 79;
    }
    os::root(ROOT_POOL_PAGE).store(0, rt::sync::Ordering::SeqCst);
    os::tls_set(TLS_POOL_SLOT_PAGE, 0);
    os::tls_set(TLS_POOL_SLOT_HINT, 0);
    if os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire) != 0 {
        return 80;
    }
    if pool_state() != POOL_IDLE {
        return 81;
    }
    // 1. Explicit `pool_done_at(0)` and `pool_done` decrement without mapping `ROOT_POOL_PAGE`.
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(live) }
        .r64()
        .store(2, rt::sync::Ordering::SeqCst);
    pool_done_at(Page::NONE, live);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if unsafe { Word::at(live) }
        .r64()
        .load(rt::sync::Ordering::SeqCst)
        != 1
    {
        return 82;
    }
    if os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire) != 0 {
        return 83;
    }
    pool_done(live);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if (unsafe { Word::at(live) }
        .r64()
        .load(rt::sync::Ordering::SeqCst)
        & LIVE_COUNT)
        != 0
    {
        return 84;
    }
    if os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire) != 0 {
        return 85;
    }
    // 2. A tagged waiter word still drops its count cleanly without dereferencing or mapping page 0.
    let tag: u64 = 1u64 << LIVE_TAG_SHIFT;
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(live) }
        .r64()
        .store(tag | 1, rt::sync::Ordering::SeqCst);
    pool_done(live);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if unsafe { Word::at(live) }
        .r64()
        .load(rt::sync::Ordering::SeqCst)
        != tag
    {
        return 86;
    }
    if os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire) != 0 {
        return 87;
    }
    // 3. Inline fallback when `pool_fork` rejects before mapping (`pay > JOB_PAY_BYTES_MASK`).
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(live) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    if pool_fork(live, 0, 0, JOB_PAY_BYTES_MASK + 1) {
        return 88;
    }
    pool_done(live);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if (unsafe { Word::at(live) }
        .r64()
        .load(rt::sync::Ordering::SeqCst)
        & LIVE_COUNT)
        != 0
    {
        return 89;
    }
    if os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire) != 0 {
        return 90;
    }
    // 4. Already-satisfied `pool_wait` (count and done-bit cell) and `pool_block_hint` stay unmapped.
    pool_wait(live, 0, 1);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(live) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    pool_wait(live, 0, 2);
    // SAFETY: the record is on a list of the table of scopes, whose lock this thread holds, or it is the word of a task that the caller joins.
    unsafe { Word::at(cell) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    pool_wait(live, cell, 1);
    pool_block_hint();
    if os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire) != 0 {
        return 91;
    }
    // 5. Once a pool page is published, `pool_done` wakes tagged-slot and off-pool waiters.
    if sync02_fresh_pool(2) != 2 {
        return 92;
    }
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let page: Page =
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) };
    if page.is_none() {
        return 93;
    }
    let w0: u32 = page_deque_at(page, 0)
        .w32(DQ_WAKE)
        .load(rt::sync::Ordering::SeqCst);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(live) }
        .r64()
        .store(tag | 1, rt::sync::Ordering::SeqCst);
    pool_done(live);
    let w1: u32 = page_deque_at(page, 0)
        .w32(DQ_WAKE)
        .load(rt::sync::Ordering::SeqCst);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if (unsafe { Word::at(live) }
        .r64()
        .load(rt::sync::Ordering::SeqCst)
        & LIVE_COUNT)
        != 0
        || w1 == w0
    {
        return 94;
    }
    let ew0: u32 = page.w32(INJ_WAIT_WAKE_OFF).load(rt::sync::Ordering::SeqCst);
    let _ = page
        .w32(INJ_EXT_WAITERS_OFF)
        .fetch_add(1, rt::sync::Ordering::SeqCst);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(live) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    pool_done(live);
    let ew1: u32 = page.w32(INJ_WAIT_WAKE_OFF).load(rt::sync::Ordering::SeqCst);
    let _ = page
        .w32(INJ_EXT_WAITERS_OFF)
        .fetch_add(0xFFFF_FFFF, rt::sync::Ordering::SeqCst);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if unsafe { Word::at(live) }
        .r64()
        .load(rt::sync::Ordering::SeqCst)
        != 0
        || ew1 == ew0
    {
        return 95;
    }
    0
}

pub(crate) fn pool_done_unmapped_run_child(live: u64, cell: u64) -> Result<i32, Errno> {
    if !cfg!(target_os = "linux") && !cfg!(target_os = "macos") {
        return Ok(0);
    }
    if (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)) != 0 {
        return Ok(76);
    }
    {
        let pid: i32 = a17_wait_unwind_child::fork();
        if pid < 0 {
            return Ok(77);
        }
        if pid == 0 {
            let _ = a17_wait_unwind_child::alarm(20);
            a17_wait_unwind_child::exit_now(pool_done_unmapped_scenario(live, cell));
        }
        let mut st = SpawnStatus { value: 0 };
        loop {
            let got: Attempt<i32> = match 'try_101: {
                Ok(Attempt::Done(
                    match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_101 Err(e),
                    },
                ))
            } {
                Ok(v) => v,
                Err(Errno { code }) => rt::os::interrupted::<i32>(code),
            };
            if matches!(rt::os::settle(got)?, Some(_)) {
                break;
            }
        }
        if (st.value & 127) != 0 {
            return Ok(78);
        }
        Ok((st.value >> 8) & 255)
    }
}

/// Regression: `pool_done` reads the published `ROOT_POOL_PAGE` instead of calling `pool_at(0)`,
/// so inline completions when no pool page is mapped (Wasm or native pool-page allocation failure)
/// decrement `live` without mapping or trapping, while initialized-pool completions still wake.
#[test]
fn pool_done_reads_published_pool_page_without_mapping_when_root_pool_page_is_zero() {
    rt::testing::check(|| {
        let live: u64 = os::rt_alloc(8);
        let cell: u64 = os::rt_alloc(8);
        if live == 0 || cell == 0 {
            if live != 0 {
                os::rt_free(live);
            }
            if cell != 0 {
                os::rt_free(cell);
            }
            assert!(false);
        }
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(live) }
            .r64()
            .store(2, rt::sync::Ordering::SeqCst);
        pool_done_at(Page::NONE, live);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        let after_zero: u64 = unsafe { Word::at(live) }
            .r64()
            .load(rt::sync::Ordering::SeqCst);
        let child_rc: i32 = if cfg!(target_os = "linux") || cfg!(target_os = "macos") {
            match pool_done_unmapped_run_child(live, cell) {
                Ok(v) => v,
                Err(Errno { .. }) => -1,
            }
        } else {
            0
        };
        os::rt_free(cell);
        os::rt_free(live);
        assert!(after_zero == 1 && child_rc == 0);
        Ok(())
    });
}

pub(crate) fn host_zero_buf(bytes: u64) -> u64 {
    let p: u64 = os::rt_alloc_host(bytes);
    assert!(p != 0);
    for i in 0u64..(bytes >> 3u64) {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(p + (i << 3u64)) }.r64().set(0);
    }
    p
}

#[test]
fn pool_wait_published_blocks_until_pool_spawned_off_publishes_slot_without_marking_pool_parked_off()
 {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(unwind_zero_buf(POOL_PAGE_BYTES)) };
        let flags: u64 = unwind_zero_buf(16); // [0]=observed_seq_plus_1, [8]=passed
        let end_103__ = {
            // Immediate exit boundaries: synthetic zero `POOL_SPAWNED_OFF`, already published, and shrunk width.
            page.w64(POOL_WIDTH_OFF)
                .store(3, rt::sync::Ordering::SeqCst);
            page.w64(POOL_SPAWNED_OFF)
                .store(0, rt::sync::Ordering::SeqCst);
            pool_wait_published(page, 2);
            page.w64(POOL_SPAWNED_OFF)
                .store(3, rt::sync::Ordering::SeqCst);
            pool_wait_published(page, 2);
            page.w64(POOL_WIDTH_OFF)
                .store(2, rt::sync::Ordering::SeqCst);
            page.w64(POOL_SPAWNED_OFF)
                .store(2, rt::sync::Ordering::SeqCst);
            pool_wait_published(page, 2);
            assert_eq!(
                page.w64(POOL_PARKED_OFF).load(rt::sync::Ordering::SeqCst),
                0
            );
            // Delayed publication across a real OS thread (works even at BLOOD_THREADS=1).
            page.w64(POOL_WIDTH_OFF)
                .store(3, rt::sync::Ordering::SeqCst);
            page.w64(POOL_SPAWNED_OFF)
                .store(2, rt::sync::Ordering::SeqCst);
            page_deque_at(page, 2)
                .w32(DQ_WAKE)
                .store(0, rt::sync::Ordering::SeqCst);
            let mut saw_init: bool = false;
            let mut early_1: bool = false;
            let mut parked_1: u64 = 0;
            let mut saw_wake: bool = false;
            let mut early_2: bool = false;
            let mut parked_2: u64 = 0;
            let mut pub_ok: bool = false;
            {
                let off__ = os::off_pool();
                rt::tasks::scope(|scope_104__| {
                    let t = scope_104__.fork(move || -> Result<_, std::convert::Infallible> {
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        pool_wait_published_with(page, 2, unsafe { Word::at(flags) });
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(flags + 8) }
                            .r64()
                            .store(1, rt::sync::Ordering::SeqCst);
                        Ok(())
                    });
                    // Wait boundedly until worker observes seq 0 (`flags == 1`) or exits early.
                    let deadline_1: u64 = os::monotonic_ns() + 5_000_000_000;
                    while os::monotonic_ns() < deadline_1 {
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        if unsafe { Word::at(flags) }
                            .r64()
                            .load(rt::sync::Ordering::Acquire)
                            >= 1
                        {
                            saw_init = true;
                            break;
                        }
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        if unsafe { Word::at(flags + 8) }
                            .r64()
                            .load(rt::sync::Ordering::Acquire)
                            != 0
                        {
                            break;
                        }
                        nap_ms(1);
                    }
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    early_1 = unsafe { Word::at(flags + 8) }
                        .r64()
                        .load(rt::sync::Ordering::Acquire)
                        != 0;
                    parked_1 = page.w64(POOL_PARKED_OFF).load(rt::sync::Ordering::SeqCst) & 4;
                    if saw_init && !early_1 {
                        // Deliberate `DQ_WAKE` while still unpublished must advance seq 0 -> 1 without exiting.
                        pool_wake_at(page, 2);
                        let deadline_2: u64 = os::monotonic_ns() + 5_000_000_000;
                        while os::monotonic_ns() < deadline_2 {
                            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                            if unsafe { Word::at(flags) }
                                .r64()
                                .load(rt::sync::Ordering::Acquire)
                                >= 2
                            {
                                saw_wake = true;
                                break;
                            }
                            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                            if unsafe { Word::at(flags + 8) }
                                .r64()
                                .load(rt::sync::Ordering::Acquire)
                                != 0
                            {
                                break;
                            }
                            nap_ms(1);
                        }
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        early_2 = unsafe { Word::at(flags + 8) }
                            .r64()
                            .load(rt::sync::Ordering::Acquire)
                            != 0;
                        parked_2 = page.w64(POOL_PARKED_OFF).load(rt::sync::Ordering::SeqCst) & 4;
                    }
                    // Publish & wake via production helper; wait boundedly, then fall back to an independent
                    // wake before joining so a regression in `pool_publish_slot_on` fails instead of hanging.
                    pool_publish_slot_on(page, 2);
                    let deadline_3: u64 = os::monotonic_ns() + 5_000_000_000;
                    while os::monotonic_ns() < deadline_3 {
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        if unsafe { Word::at(flags + 8) }
                            .r64()
                            .load(rt::sync::Ordering::Acquire)
                            != 0
                        {
                            pub_ok = true;
                            break;
                        }
                        nap_ms(1);
                    }
                    if !pub_ok {
                        page.w64(POOL_SPAWNED_OFF)
                            .store(3, rt::sync::Ordering::SeqCst);
                        let w_a: u64 = page_deque_at(page, 2).word(DQ_WAKE).addr();
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        let _ = unsafe { Word::at(w_a) }
                            .r32()
                            .fetch_add(1, rt::sync::Ordering::SeqCst);
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        os::wake_all(unsafe { Word::at(w_a) }.r32());
                    }
                    let _ = t.join();
                });
            }
            assert!(saw_init && !early_1 && parked_1 == 0);
            assert!(saw_wake && !early_2 && parked_2 == 0);
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            assert!(
                pub_ok
                    && unsafe { Word::at(flags + 8) }
                        .r64()
                        .load(rt::sync::Ordering::Acquire)
                        == 1
            );
            assert_eq!(
                page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire),
                3
            );
            assert_eq!(
                (page.w64(POOL_PARKED_OFF).load(rt::sync::Ordering::SeqCst) & 4),
                0
            );
            Ok(())
        };
        {
            os::rt_free(page.addr());
            os::rt_free(flags);
        }
        end_103__
    });
}

/// Writes `job` into the 64-byte job slot `s` counted on `live`, the way [[pool_fork]] does.
pub(crate) fn p3_put_job(s: Slot, live: u64, job: impl FnMut()) {
    let (code, env, pay) = os::parts(Box::leak(Box::new(job)));
    assert!(code != 0);
    if pay > JOB_INLINE {
        let spill: u64 = os::rt_alloc(pay);
        assert!(spill != 0);
        // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
        unsafe { os::copy(spill, 0, env, 0, pay) };
        pool_st(s.word(JOB_ENV), spill);
    } else {
        pool_copy_inline_env(s, env, pay);
    }
    pool_st(s.word(JOB_CODE), code);
    pool_st(s.word(JOB_LIVE), live);
    pool_st(s.word(JOB_PAY), job_pack_pay(pay, 0));
}

pub(crate) fn p3_ioslot_word(page: Page, off: u64) -> u64 {
    page.w64(off).load(rt::sync::Ordering::Acquire)
}

#[test]
fn ioslot_fairness_line_sits_on_its_own_128_byte_line_past_slot_0_s_counter_and_inside_the_pool_page()
 {
    rt::testing::check(|| {
        assert_eq!(POOL_IOSLOT_OFF % 128, 0);
        assert!(POOL_IOSLOT_OFF >= POOL_SLOT0_ACTIVE_OFF + 128);
        assert!(POOL_SLOT0_ACTIVE_OFF >= POOL_EXEC_LIVES_OFF + POOL_SLOTS * POOL_EXEC_STRIDE);
        assert!(
            POOL_IOSLOT_OFF > BLK_DONE_WAKE_OFF + 4 && POOL_IOSLOT_OFF > INJ_EXT_WAITERS_OFF + 4
        );
        assert!(POOL_IOSLOT_OFF + 128 <= POOL_PAGE_BYTES);
        assert_eq!(POOL_IOSLOT_BIND_OFF, POOL_IOSLOT_OFF);
        assert_eq!(POOL_IOSLOT_READY_OFF, POOL_IOSLOT_OFF + 8);
        assert_eq!(POOL_IOSLOT_PARKED_OFF, POOL_IOSLOT_OFF + 16);
        assert!(POOL_IOSLOT_PARKED_OFF + 8 <= POOL_IOSLOT_OFF + 128);
        assert_eq!(POOL_SLOTS, 64);
        Ok(())
    });
}

#[test]
fn ioslot_bind_ready_and_parked_bits_set_and_clear_per_slot_and_should_yield_tests_only_ready_for_me()
 {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(unwind_zero_buf(POOL_PAGE_BYTES)) };
        let end_108__ = {
            for s in 0u64..POOL_SLOTS {
                assert!(!pool_ioslot_should_yield_on(page, s));
            }
            assert!(!pool_ioslot_should_yield_on(Page::NONE, 3));
            // Ready and parked refuse an unbound slot.
            assert!(
                !pool_ioslot_set_ready_on(page, 3, true)
                    && !pool_ioslot_set_parked_on(page, 3, true)
            );
            assert!(
                p3_ioslot_word(page, POOL_IOSLOT_READY_OFF) == 0
                    && p3_ioslot_word(page, POOL_IOSLOT_PARKED_OFF) == 0
            );
            assert!(
                pool_ioslot_set_bind_on(page, 3, true) && !pool_ioslot_set_bind_on(page, 3, true)
            );
            assert_eq!(p3_ioslot_word(page, POOL_IOSLOT_BIND_OFF), 8);
            assert!(!pool_ioslot_should_yield_on(page, 3));
            assert!(
                pool_ioslot_set_ready_on(page, 3, true) && !pool_ioslot_set_ready_on(page, 3, true)
            );
            assert!(pool_ioslot_should_yield_on(page, 3));
            for s in 0u64..POOL_SLOTS {
                if s != 3 {
                    assert!(!pool_ioslot_should_yield_on(page, s));
                }
            }
            assert!(
                !pool_ioslot_should_yield_on(page, 64)
                    && !pool_ioslot_should_yield_on(page, 0xFFFF_FFFF_FFFF_FFFF)
            );
            assert!(pool_ioslot_set_parked_on(page, 3, true));
            assert_eq!(p3_ioslot_word(page, POOL_IOSLOT_PARKED_OFF), 8);
            assert!(
                pool_ioslot_set_ready_on(page, 3, false)
                    && !pool_ioslot_set_ready_on(page, 3, false)
            );
            assert!(!pool_ioslot_should_yield_on(page, 3));
            assert!(
                pool_ioslot_set_parked_on(page, 3, false)
                    && p3_ioslot_word(page, POOL_IOSLOT_PARKED_OFF) == 0
            );
            // Slot 63's bit: the top bit, no shift past the word.
            assert!(
                pool_ioslot_set_bind_on(page, 63, true) && pool_ioslot_set_ready_on(page, 63, true)
            );
            assert!(
                pool_ioslot_should_yield_on(page, 63) && !pool_ioslot_should_yield_on(page, 62)
            );
            assert_eq!(
                p3_ioslot_word(page, POOL_IOSLOT_READY_OFF),
                0x8000_0000_0000_0000
            );
            // Unbinding clears ready and parked with it; out-of-range slots are refused.
            assert!(pool_ioslot_set_parked_on(page, 63, true));
            assert!(pool_ioslot_set_bind_on(page, 63, false));
            assert!(!pool_ioslot_should_yield_on(page, 63));
            assert!(
                p3_ioslot_word(page, POOL_IOSLOT_READY_OFF) == 0
                    && p3_ioslot_word(page, POOL_IOSLOT_PARKED_OFF) == 0
            );
            assert!(
                !pool_ioslot_set_bind_on(page, 64, true)
                    && !pool_ioslot_set_ready_on(page, 64, true)
            );
            assert!(
                !pool_ioslot_set_parked_on(page, 64, true)
                    && !pool_ioslot_set_bind_on(Page::NONE, 1, true)
            );
            assert_eq!(p3_ioslot_word(page, POOL_IOSLOT_BIND_OFF), 8);
            // A slot re-initialized for a new worker never inherits a stale bind, ready or parked bit.
            assert!(
                pool_ioslot_set_ready_on(page, 3, true) && pool_ioslot_set_parked_on(page, 3, true)
            );
            assert!(
                pool_ioslot_set_bind_on(page, 5, true) && pool_ioslot_set_ready_on(page, 5, true)
            );
            let ring: u64 = unwind_zero_buf(RING_SLOTS << 6u64);
            let end_111__ = {
                page_deque_at(page, 3).w64(DQ_RING).set(ring);
                assert!(pool_init_slot_on(page, 3));
                assert!(
                    !pool_ioslot_should_yield_on(page, 3) && pool_ioslot_should_yield_on(page, 5)
                );
                assert_eq!(p3_ioslot_word(page, POOL_IOSLOT_BIND_OFF), 32);
                assert!(
                    p3_ioslot_word(page, POOL_IOSLOT_READY_OFF) == 32
                        && p3_ioslot_word(page, POOL_IOSLOT_PARKED_OFF) == 0
                );
                Ok(())
            };
            os::rt_free(ring);
            end_111__
        };
        os::rt_free(page.addr());
        end_108__
    });
}

#[test]
fn ioslot_ready_gates_steals_and_injected_jobs_before_any_claim_never_the_owner_s_own_pop() {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(unwind_zero_buf(POOL_PAGE_BYTES)) };
        let ring0: u64 = unwind_zero_buf(RING_SLOTS << 6u64);
        let ring1: u64 = unwind_zero_buf(RING_SLOTS << 6u64);
        // SAFETY: the number is a slot of a ring.
        let inj: Slot = unsafe { Slot::at(unwind_zero_buf(INJ_SLOTS << 6u64)) };
        let live: u64 = unwind_zero_buf(8);
        let end_112__ = {
            let d0: Dq = page_deque_at(page, 0);
            let d1: Dq = page_deque_at(page, 1);
            d0.w64(DQ_RING).set(ring0);
            d1.w64(DQ_RING).set(ring1);
            d0.w64(DQ_SEED).set(0x9E37);
            d1.w64(DQ_SEED).set((1u64 << 32u64) | 0x9E37);
            pool_st(page.word(POOL_WIDTH_OFF), 2);
            page.w64(POOL_SPAWNED_OFF)
                .store(2, rt::sync::Ordering::Release);
            page.w64(POOL_P_MASK_OFF)
                .store(3, rt::sync::Ordering::SeqCst);
            pool_st(page.word(INJ_RING_OFF), inj.addr());
            let hits = Atomic::<u32>::new(0);
            // One job on slot 1's deque, one in the injector, one on slot 0's own deque.
            // SAFETY: the number is a slot of a ring.
            p3_put_job(unsafe { Slot::at(ring1) }, live, {
                let hits_at = os::address32(&hits);
                move || {
                    // SAFETY: the counter outlives the jobs of this test.
                    let _ = unsafe { Word::at(hits_at) }
                        .r32()
                        .fetch_add(1, rt::sync::Ordering::AcqRel);
                }
            });
            d1.w64(DQ_BOTTOM).store(1, rt::sync::Ordering::Release);
            p3_put_job(inj, live, {
                let hits_at = os::address32(&hits);
                move || {
                    // SAFETY: the counter outlives the jobs of this test.
                    let _ = unsafe { Word::at(hits_at) }
                        .r32()
                        .fetch_add(1, rt::sync::Ordering::AcqRel);
                }
            });
            page.w64(INJ_TAIL_OFF).store(1, rt::sync::Ordering::Release);
            // SAFETY: the number is a slot of a ring.
            p3_put_job(unsafe { Slot::at(ring0) }, live, {
                let hits_at = os::address32(&hits);
                move || {
                    // SAFETY: the counter outlives the jobs of this test.
                    let _ = unsafe { Word::at(hits_at) }
                        .r32()
                        .fetch_add(1, rt::sync::Ordering::AcqRel);
                }
            });
            d0.w64(DQ_BOTTOM).store(1, rt::sync::Ordering::Release);
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            unsafe { Word::at(live) }
                .r64()
                .store(3, rt::sync::Ordering::SeqCst);
            assert!(
                pool_ioslot_set_bind_on(page, 0, true) && pool_ioslot_set_ready_on(page, 0, true)
            );
            // Gated: no seed step, no top move, no tombstone, no slot-0 claim, nothing run.
            assert!(!pool_steal_run_on(page, 0, d0, 0, 0, false));
            assert!(!pool_inj_run_on(page, 0, 0, 0, 0, 0, false));
            assert_eq!(d0.w64(DQ_SEED).get(), 0x9E37);
            assert_eq!(d1.w64(DQ_TOP).load(rt::sync::Ordering::Acquire), 0);
            assert!(pool_ld(inj.word(JOB_CODE)) != 0 && pool_ld(page.word(INJ_HEAD_OFF)) == 0);
            assert_eq!(pool_ld(page.word(POOL_SLOT0_ACTIVE_OFF)), 0);
            assert_eq!(hits.load(rt::sync::Ordering::Acquire), 0);
            // Off-pool waiters (`me == POOL_SLOTS`) and other slots are never gated by slot 0's bit.
            assert!(
                !pool_ioslot_should_yield_on(page, POOL_SLOTS)
                    && !pool_ioslot_should_yield_on(page, 1)
            );
            // The owner's own pop still runs while gated.
            assert!(pool_pop_run_on(page, 0, d0, false, false));
            assert_eq!(hits.load(rt::sync::Ordering::Acquire), 1);
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            assert_eq!(
                (unsafe { Word::at(live) }
                    .r64()
                    .load(rt::sync::Ordering::SeqCst)
                    & LIVE_COUNT),
                2
            );
            assert_eq!(pool_ld(page.word(POOL_SLOT0_ACTIVE_OFF)), 0);
            assert!(!pool_pop_run_on(page, 0, d0, false, false));
            // Cleared: the single-victim steal from slot 0 can only pick slot 1, and the injector runs.
            assert!(pool_ioslot_set_ready_on(page, 0, false));
            assert!(pool_steal_run_on(page, 0, d0, 0, 0, false));
            assert!(d0.w64(DQ_SEED).get() != 0x9E37);
            assert_eq!(d1.w64(DQ_TOP).load(rt::sync::Ordering::Acquire), 1);
            assert_eq!(hits.load(rt::sync::Ordering::Acquire), 2);
            assert!(pool_inj_run_on(page, 0, 0, 0, 0, 0, false));
            assert_eq!(pool_ld(page.word(INJ_HEAD_OFF)), 1);
            assert_eq!(hits.load(rt::sync::Ordering::Acquire), 3);
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            assert_eq!(
                (unsafe { Word::at(live) }
                    .r64()
                    .load(rt::sync::Ordering::SeqCst)
                    & LIVE_COUNT),
                0
            );
            assert_eq!(pool_ld(page.word(POOL_SLOT0_ACTIVE_OFF)), 0);
            assert_eq!(pool_ld(page_exec_live_at(page, 0, 0)), 0);
            // Empty everywhere: one attempt, no work, no claim left behind.
            assert!(
                !pool_steal_run_on(page, 0, d0, 0, 0, false)
                    && !pool_steal_run_on(page, 1, d1, 0, 0, false)
            );
            assert!(!pool_inj_run_on(page, 0, 0, 0, 1, 0, false));
            assert_eq!(pool_ld(page.word(POOL_SLOT0_ACTIVE_OFF)), 0);
            // A one-slot page never picks a victim.
            pool_st(page.word(POOL_WIDTH_OFF), 1);
            page.w64(POOL_SPAWNED_OFF)
                .store(1, rt::sync::Ordering::Release);
            let seed: u64 = d0.w64(DQ_SEED).get();
            assert!(!pool_steal_run_on(page, 0, d0, 0, 0, false) && d0.w64(DQ_SEED).get() == seed);
            Ok(())
        };
        {
            os::rt_free(page.addr());
            os::rt_free(ring0);
            os::rt_free(ring1);
            os::rt_free(inj.addr());
            os::rt_free(live);
        }
        end_112__
    });
}

#[test]
fn single_victim_steal_every_victim_is_reachable_and_the_thief_is_never_its_own_victim() {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(unwind_zero_buf(POOL_PAGE_BYTES)) };
        let end_113__ = {
            pool_st(page.word(POOL_WIDTH_OFF), 5);
            page.w64(POOL_SPAWNED_OFF)
                .store(5, rt::sync::Ordering::Release);
            page.w64(POOL_P_MASK_OFF)
                .store(31, rt::sync::Ordering::SeqCst);
            let mut rings: Vec<u64> = Vec::new();
            for s in 0u64..5 {
                let ring: u64 = unwind_zero_buf(RING_SLOTS << 6u64);
                rings.push(ring);
                page_deque_at(page, s).w64(DQ_RING).set(ring);
                page_deque_at(page, s)
                    .w64(DQ_SEED)
                    .set((s << 32u64) | 0x9E37);
            }
            let end_115__ = {
                let live: u64 = unwind_zero_buf(8);
                let end_116__ = {
                    let hits = Atomic::<u32>::new(0);
                    // For each thief, park one job on a single other slot and retry until the random pick lands on it.
                    for me in 0u64..5 {
                        for victim in 0u64..5 {
                            if victim != me {
                                let dv: Dq = page_deque_at(page, victim);
                                let b: u64 = pool_ld(dv.word(DQ_BOTTOM));
                                // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped, or 0, and a ring that was published is never given back.
                                p3_put_job(
                                    Slot::within(
                                        unsafe { Ring::at(rings[victim as usize]) }
                                            .part(((b & RING_MASK) << 6u64), Slot::BYTES),
                                    ),
                                    live,
                                    {
                                        let hits_at = os::address32(&hits);
                                        move || {
                                            // SAFETY: the counter outlives the jobs of this test.
                                            let _ = unsafe { Word::at(hits_at) }
                                                .r32()
                                                .fetch_add(1, rt::sync::Ordering::AcqRel);
                                        }
                                    },
                                );
                                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                                unsafe { Word::at(live) }
                                    .r64()
                                    .store(1, rt::sync::Ordering::SeqCst);
                                dv.w64(DQ_BOTTOM).store(b + 1, rt::sync::Ordering::Release);
                                let before: u32 = hits.load(rt::sync::Ordering::Acquire);
                                let _ = {
                                    let mut n: u64 = 1;
                                    loop {
                                        if pool_steal_run_on(
                                            page,
                                            me,
                                            page_deque_at(page, me),
                                            0,
                                            0,
                                            false,
                                        ) {
                                            break n;
                                        }
                                        assert!(n < 4096);
                                        {
                                            n = n + 1;
                                            continue;
                                        };
                                    }
                                };
                                assert_eq!(hits.load(rt::sync::Ordering::Acquire), before + 1);
                                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                                assert_eq!(
                                    unsafe { Word::at(live) }
                                        .r64()
                                        .load(rt::sync::Ordering::SeqCst),
                                    0
                                );
                            }
                        }
                        // The thief's own deque is never its victim: with only its own job queued, steals all miss.
                        let dm: Dq = page_deque_at(page, me);
                        let bm: u64 = pool_ld(dm.word(DQ_BOTTOM));
                        // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped, or 0, and a ring that was published is never given back.
                        p3_put_job(
                            Slot::within(
                                unsafe { Ring::at(rings[me as usize]) }
                                    .part(((bm & RING_MASK) << 6u64), Slot::BYTES),
                            ),
                            live,
                            {
                                let hits_at = os::address32(&hits);
                                move || {
                                    // SAFETY: the counter outlives the jobs of this test.
                                    let _ = unsafe { Word::at(hits_at) }
                                        .r32()
                                        .fetch_add(1, rt::sync::Ordering::AcqRel);
                                }
                            },
                        );
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(live) }
                            .r64()
                            .store(1, rt::sync::Ordering::SeqCst);
                        dm.w64(DQ_BOTTOM).store(bm + 1, rt::sync::Ordering::Release);
                        for _ in 0u64..64 {
                            assert!(!pool_steal_run_on(page, me, dm, 0, 0, false));
                        }
                        assert!(pool_pop_run_on(page, me, dm, false, false));
                    }
                    assert_eq!(hits.load(rt::sync::Ordering::Acquire), 25);
                    assert_eq!(pool_ld(page.word(POOL_SLOT0_ACTIVE_OFF)), 0);
                    // One attempt is one victim: with three slots, detached slot 1's next pick (from its seed) is
                    // empty while the other peer holds a job, so this attempt misses where a full-ring scan would
                    // have stolen it.
                    pool_st(page.word(POOL_WIDTH_OFF), 3);
                    page.w64(POOL_SPAWNED_OFF)
                        .store(3, rt::sync::Ordering::Release);
                    let d1: Dq = page_deque_at(page, 1);
                    let x0: u64 = d1.w64(DQ_SEED).get();
                    let x1: u64 = x0 ^ (x0 << 13u64);
                    let x2: u64 = x1 ^ (x1 >> 7u64);
                    let x3: u64 = x2 ^ (x2 << 17u64);
                    let picked: u64 = if x3 % 2 == 0 { 0 } else { 2 };
                    let other: u64 = 2 - picked;
                    let dv: Dq = page_deque_at(page, other);
                    let b: u64 = pool_ld(dv.word(DQ_BOTTOM));
                    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped, or 0, and a ring that was published is never given back.
                    p3_put_job(
                        Slot::within(
                            unsafe { Ring::at(rings[other as usize]) }
                                .part(((b & RING_MASK) << 6u64), Slot::BYTES),
                        ),
                        live,
                        {
                            let hits_at = os::address32(&hits);
                            move || {
                                // SAFETY: the counter outlives the jobs of this test.
                                let _ = unsafe { Word::at(hits_at) }
                                    .r32()
                                    .fetch_add(1, rt::sync::Ordering::AcqRel);
                            }
                        },
                    );
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    unsafe { Word::at(live) }
                        .r64()
                        .store(1, rt::sync::Ordering::SeqCst);
                    dv.w64(DQ_BOTTOM).store(b + 1, rt::sync::Ordering::Release);
                    let top0: u64 = dv.w64(DQ_TOP).load(rt::sync::Ordering::Acquire);
                    assert!(!pool_steal_run_on(page, 1, d1, 0, 0, false));
                    assert_eq!(d1.w64(DQ_SEED).get(), x3);
                    assert_eq!(dv.w64(DQ_TOP).load(rt::sync::Ordering::Acquire), top0);
                    assert_eq!(hits.load(rt::sync::Ordering::Acquire), 25);
                    // The pre-park recheck still sees it, so a thief that missed retries instead of sleeping.
                    assert!(pool_runnable_on(page, 1, d1, 0, 0, false));
                    let _ = {
                        let mut n: u64 = 1;
                        loop {
                            if pool_steal_run_on(page, 1, d1, 0, 0, false) {
                                break n;
                            }
                            assert!(n < 4096);
                            {
                                n = n + 1;
                                continue;
                            };
                        }
                    };
                    assert!(
                        hits.load(rt::sync::Ordering::Acquire) == 26
                            && !pool_runnable_on(page, 1, d1, 0, 0, false)
                    );
                    assert_eq!(pool_ld(page.word(POOL_SLOT0_ACTIVE_OFF)), 0);
                    Ok(())
                };
                os::rt_free(live);
                end_116__
            };
            for &r in (&rings).iter() {
                os::rt_free(r);
            }
            end_115__
        };
        os::rt_free(page.addr());
        end_113__
    });
}

#[test]
fn a_thread_newly_claiming_slot_0_never_inherits_the_previous_owner_s_ioslot_bits() {
    rt::testing::check(|| {
        if (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)) != 0 {
            return Ok(());
        }
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(unwind_zero_buf(POOL_PAGE_BYTES)) };
        let saved_page: u64 = os::tls_get(TLS_POOL_SLOT_PAGE);
        let saved_hint: u64 = os::tls_get(TLS_POOL_SLOT_HINT);
        let end_123__ = {
            pool_st(page.word(POOL_WIDTH_OFF), 2);
            page.w64(POOL_SPAWNED_OFF)
                .store(2, rt::sync::Ordering::Release);
            assert!(
                pool_ioslot_set_bind_on(page, 0, true) && pool_ioslot_set_ready_on(page, 0, true)
            );
            assert!(pool_ioslot_set_parked_on(page, 0, true));
            assert!(
                pool_ioslot_set_bind_on(page, 1, true) && pool_ioslot_set_ready_on(page, 1, true)
            );
            assert_eq!(pool_slot_on(page), 0);
            assert_eq!(pool_ld(page.word(POOL_TIDS_OFF)), os::pool_tid());
            assert!(!pool_ioslot_should_yield_on(page, 0) && pool_ioslot_should_yield_on(page, 1));
            assert!(
                p3_ioslot_word(page, POOL_IOSLOT_BIND_OFF) == 2
                    && p3_ioslot_word(page, POOL_IOSLOT_PARKED_OFF) == 0
            );
            // The owner finding its own slot again (hint or scan) leaves a fresh binding alone.
            assert!(
                pool_ioslot_set_bind_on(page, 0, true) && pool_ioslot_set_ready_on(page, 0, true)
            );
            assert!(pool_slot_on(page) == 0 && pool_ioslot_should_yield_on(page, 0));
            Ok(())
        };
        {
            os::tls_set(TLS_POOL_SLOT_PAGE, saved_page);
            os::tls_set(TLS_POOL_SLOT_HINT, saved_hint);
            os::rt_free(page.addr());
        }
        end_123__
    });
}

pub(crate) fn p3_nested(x: u64) -> u64 {
    let items: Vec<u64> = wave_items(8 + (x & 7));
    let outs: Vec<u64> = wave(&items);
    let mut acc: u64 = 0;
    for &v in (&outs).iter() {
        acc = acc + v;
    }
    acc + x
}

pub(crate) fn p3_nested_want(x: u64) -> u64 {
    let n: u64 = 8 + (x & 7);
    let mut acc: u64 = 0;
    for i in 0u64..n {
        acc = acc + i * i;
    }
    acc + x
}

/// Single-victim steal keeps nested fork/join live: every worker's own forks are stolen one random
/// victim at a time, and idle workers park and wake across many rounds without a lost wakeup.
#[test]
fn single_victim_steal_nested_par_map_rounds_across_all_workers_never_stall() {
    rt::testing::check(|| {
        let w: u64 = rt::tasks::width();
        let fan: u64 = if w < 2 { 4 } else { w * 3 };
        let items: Vec<u64> = wave_items(fan);
        for round in 0u64..48 {
            if round % 8 == 7 {
                for _ in 0u64..256 {
                    os::yield_now();
                }
            }
            let outs: Vec<u64> = {
                let off__ = os::on_pool();
                rt::tasks::par_map(&items, |&x| p3_nested(x))
            };
            assert_eq!(outs.len() as u64, fan);
            for i in 0u64..fan {
                assert_eq!(outs[i as usize], p3_nested_want(i));
            }
        }
        Ok(())
    });
}

/// A long-lived server: counts itself in (the last one in raises `ready`), then serves until `stop`.
pub(crate) fn h1_server(started: &Atomic<u32>, n: u32, ready: &WaitFlag, stop: &WaitFlag) {
    if started.fetch_add(1, rt::sync::Ordering::AcqRel) + 1 == n {
        ready.notify_all();
    }
    while !stop.wait_timeout(1_000_000) {}
}

/// Forks servers `k..n` from nested scopes, then parks the way a signal-waiting supervisor does:
/// whether every server came up while it was parked.
pub(crate) fn h1_supervise(
    k: u32,
    n: u32,
    started: &Atomic<u32>,
    ready: &WaitFlag,
    stop: &WaitFlag,
) -> bool {
    if k == n {
        let up = ready.wait_timeout(10_000_000_000);
        stop.notify_all();
        return up;
    }
    rt::tasks::scope(|scope_130__| {
        let s = scope_130__.fork(move || -> Result<_, std::convert::Infallible> {
            {
                h1_server(started, n, ready, stop);
                Ok(())
            }
        });
        let up = h1_supervise(k + 1, n, started, ready, stop);
        let _ = s.join();
        up
    })
}

/// `bnginx`'s shape: `width()` long-lived servers under a supervisor parked outside any join.
pub(crate) fn h1_supervisor_scenario() -> i32 {
    let width = {
        let off__ = os::on_pool();
        rt::tasks::width()
    };
    let n = width as u32;
    let started = Atomic::<u32>::new(0);
    let ready = WaitFlag::new();
    let stop = WaitFlag::new();
    let up = {
        let off__ = os::on_pool();
        h1_supervise(0, n, &started, &ready, &stop)
    };
    let got = Atomic::<u32>::into_inner(started);
    WaitFlag::close(ready);
    WaitFlag::close(stop);
    if up && got == n { 0 } else { 61 }
}

/// The pipeline writer: drains `total` items from `ch` and sums them.
pub(crate) fn h1_writer(ch: &Channel<u64>, total: u64) -> u64 {
    let mut sum = 0u64;
    for _ in 0u64..total {
        let v = match ch.recv() {
            Ok(v) => v,
            Err(ChannelClosed {}) => 0,
        };
        sum = sum + v;
    }
    sum
}

/// A pipeline worker: sends its `per` items into the bounded channel.
pub(crate) fn h1_worker(ch: &Channel<u64>, id: u64, per: u64) {
    for k in 0u64..per {
        let _ = ch.send(id * per + k + 1);
    }
}

/// `bzstd`'s shape: a persistent writer and four workers on a capacity-1 channel, the writer
/// forked first or last: whether the writer saw every item.
pub(crate) fn h1_pipeline(writer_first: bool) -> bool {
    let ch = rt::Channel::<u64>::new(1);
    let per = 64u64;
    let total = 4 * per;
    let sum = rt::tasks::scope(|scope_133__| {
        if writer_first {
            let w = {
                let ch = &ch;
                scope_133__.fork(move || -> Result<_, std::convert::Infallible> {
                    Ok(h1_writer(ch, total))
                })
            };
            let a = {
                let ch = &ch;
                scope_133__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        h1_worker(ch, 0, per);
                        Ok(())
                    }
                })
            };
            let b = {
                let ch = &ch;
                scope_133__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        h1_worker(ch, 1, per);
                        Ok(())
                    }
                })
            };
            let c = {
                let ch = &ch;
                scope_133__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        h1_worker(ch, 2, per);
                        Ok(())
                    }
                })
            };
            let d = {
                let ch = &ch;
                scope_133__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        h1_worker(ch, 3, per);
                        Ok(())
                    }
                })
            };
            let _ = a.join();
            let _ = b.join();
            let _ = c.join();
            let _ = d.join();
            rt::sure(w.join())
        } else {
            let a = {
                let ch = &ch;
                scope_133__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        h1_worker(ch, 0, per);
                        Ok(())
                    }
                })
            };
            let b = {
                let ch = &ch;
                scope_133__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        h1_worker(ch, 1, per);
                        Ok(())
                    }
                })
            };
            let c = {
                let ch = &ch;
                scope_133__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        h1_worker(ch, 2, per);
                        Ok(())
                    }
                })
            };
            let d = {
                let ch = &ch;
                scope_133__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        h1_worker(ch, 3, per);
                        Ok(())
                    }
                })
            };
            let w = {
                let ch = &ch;
                scope_133__.fork(move || -> Result<_, std::convert::Infallible> {
                    Ok(h1_writer(ch, total))
                })
            };
            let _ = a.join();
            let _ = b.join();
            let _ = c.join();
            let _ = d.join();
            rt::sure(w.join())
        }
    });
    rt::Channel::<u64>::release(ch);
    sum == total * (total + 1) / 2
}

pub(crate) fn h1_pipeline_scenario() -> i32 {
    let first = {
        let off__ = os::on_pool();
        h1_pipeline(true)
    };
    let last = {
        let off__ = os::on_pool();
        h1_pipeline(false)
    };
    if first && last { 0 } else { 62 }
}

/// One of `n` parties: arrives (the last one in opens `gate`), then waits for everyone.
pub(crate) fn h1_barrier_leaf(
    arrived: &Atomic<u32>,
    n: u32,
    gate: &WaitFlag,
    passed: &Atomic<u32>,
) {
    if arrived.fetch_add(1, rt::sync::Ordering::AcqRel) + 1 == n {
        gate.notify_all();
    }
    if gate.wait_timeout(10_000_000_000) {
        let _ = passed.fetch_add(1, rt::sync::Ordering::AcqRel);
    }
}

/// Forks parties `k..n` from nested scopes and joins them on the way out.
pub(crate) fn h1_barrier_fork(
    k: u32,
    n: u32,
    arrived: &Atomic<u32>,
    gate: &WaitFlag,
    passed: &Atomic<u32>,
) {
    if k == n {
        return;
    }
    rt::tasks::scope(|scope_134__| {
        let t = scope_134__.fork(move || -> Result<_, std::convert::Infallible> {
            {
                h1_barrier_leaf(arrived, n, gate, passed);
                Ok(())
            }
        });
        h1_barrier_fork(k + 1, n, arrived, gate, passed);
        let _ = t.join();
    });
}

/// A 16-party barrier on a pool far narrower than 16: every party passes.
pub(crate) fn h1_barrier_scenario() -> i32 {
    let arrived = Atomic::<u32>::new(0);
    let passed = Atomic::<u32>::new(0);
    let gate = WaitFlag::new();
    {
        let off__ = os::on_pool();
        h1_barrier_fork(0, 16, &arrived, &gate, &passed);
    }
    let got = Atomic::<u32>::into_inner(passed);
    let _ = Atomic::<u32>::into_inner(arrived);
    WaitFlag::close(gate);
    if got == 16 { 0 } else { 63 }
}

/// Forks and joins one child that waits on `flag`.
pub(crate) fn h1_nested_wait(flag: &WaitFlag) -> bool {
    rt::tasks::scope(|scope_135__| {
        let c = scope_135__.fork(move || -> Result<_, std::convert::Infallible> {
            Ok(flag.wait_timeout(10_000_000_000))
        });
        rt::sure(c.join())
    })
}

/// A joiner's own nested child parks on a flag that only an older sibling raises.
pub(crate) fn h1_nested_flag() -> bool {
    let flag = WaitFlag::new();
    let ok = rt::tasks::scope(|scope_136__| {
        let a = {
            let flag = &flag;
            scope_136__.fork(move || -> Result<_, std::convert::Infallible> {
                {
                    flag.notify_all();
                    Ok(())
                }
            })
        };
        let b = {
            let flag = &flag;
            scope_136__
                .fork(move || -> Result<_, std::convert::Infallible> { Ok(h1_nested_wait(flag)) })
        };
        let _ = a.join();
        rt::sure(b.join())
    });
    WaitFlag::close(flag);
    ok
}

/// Nested `par_map` waves and a nested fork that waits on an older sibling.
pub(crate) fn h1_nested_scenario() -> i32 {
    let items = wave_items(6);
    let outs: Vec<u64> = {
        let off__ = os::on_pool();
        rt::tasks::par_map(&items, |&x| p3_nested(x))
    };
    for i in 0u64..6 {
        if outs[i as usize] != p3_nested_want(i) {
            return 64;
        }
    }
    let flagged = {
        let off__ = os::on_pool();
        h1_nested_flag()
    };
    if flagged { 0 } else { 65 }
}

/// Takes `m` once its holder has it, and bumps it.
pub(crate) fn h1_lock_bump(m: &Mutex<u64>) -> u64 {
    while !m.is_locked() {
        os::yield_now();
    }
    rt::sure(m.with(|v| -> Result<_, std::convert::Infallible> {
        *v = *v + 1;
        Ok(*v)
    }))
}

/// Holds `m` until a message arrives on `ch`: what it got.
pub(crate) fn h1_lock_hold(m: &Mutex<u64>, ch: &Channel<u64>) -> u64 {
    rt::sure(m.with(|v| -> Result<_, std::convert::Infallible> {
        Ok(*v
            + (match ch.recv() {
                Ok(v) => v,
                Err(ChannelClosed {}) => 0,
            }))
    }))
}

/// A `OffPoolTasks` child that forks a pool job and waits for its message before joining it.
pub(crate) fn h1_blocking_child(ch: &Channel<u64>) -> u64 {
    {
        let off__ = os::on_pool();
        rt::tasks::scope(|scope_139__| {
            let t = scope_139__.fork(move || -> Result<_, std::convert::Infallible> {
                let _ = ch.send(7);
                Ok(())
            });
            let got = match ch.recv() {
                Ok(v) => v,
                Err(ChannelClosed {}) => 0,
            };
            let _ = t.join();
            got
        })
    }
}

/// Joins [[h1_blocking_child]] on `OffPoolTasks`.
pub(crate) fn h1_blocking_join(ch: &Channel<u64>) -> u64 {
    {
        let off__ = os::off_pool();
        rt::tasks::scope(|scope_140__| {
            let c = scope_140__
                .fork(move || -> Result<_, std::convert::Infallible> { Ok(h1_blocking_child(ch)) });
            rt::sure(c.join())
        })
    }
}

/// A child parked on a contended `Mutex` gives its token back, so the sibling queued behind it
/// runs and lets the lock holder go; a pool thread joining a `OffPoolTasks` child gives its
/// token back, so the child's own pool job runs.
pub(crate) fn h1_lock_scenario() -> i32 {
    let m = Mutex::<u64>::new(0);
    let ch = rt::Channel::<u64>::new(1);
    let locked = {
        let off__ = os::on_pool();
        rt::tasks::scope(|scope_141__| {
            let a = {
                let m = &m;
                scope_141__
                    .fork(move || -> Result<_, std::convert::Infallible> { Ok(h1_lock_bump(m)) })
            };
            let b = {
                let ch = &ch;
                scope_141__.fork(move || -> Result<_, std::convert::Infallible> {
                    let _ = ch.send(1);
                    Ok(())
                })
            };
            let got = h1_lock_hold(&m, &ch);
            let _ = b.join();
            let bumped = rt::sure(a.join());
            got == 1 && bumped == 1
        })
    };
    let joined = {
        let off__ = os::on_pool();
        rt::tasks::scope(|scope_142__| {
            let x = scope_142__.fork(move || -> Result<_, std::convert::Infallible> { Ok(1u64) });
            let got = h1_blocking_join(&ch);
            got + rt::sure(x.join()) == 8
        })
    };
    rt::Channel::<u64>::release(ch);
    let _ = Mutex::<u64>::into_inner(m);
    if !locked {
        66
    } else if !joined {
        67
    } else {
        0
    }
}

/// Runs H-1 scenario `mode` in a forked child on a fresh pool of `width` runnable tokens, under a
/// 30 s alarm: its exit code (0 is live). A host whose thread budget allows fewer than
/// [[H1_CARRIERS]] carrier slots passes without running it.
/// Carrier slots the H-1 scenarios need: the 16-party barrier's parties plus the parked caller.
pub const H1_CARRIERS: u64 = 17;

pub(crate) fn h1_run_child(mode: u64, width: u64) -> Result<i32, Errno> {
    if !cfg!(target_os = "linux") && !cfg!(target_os = "macos") {
        return Ok(0);
    }
    assert_eq!(
        (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)),
        0
    );
    {
        let pid: i32 = a17_wait_unwind_child::fork();
        assert!(pid >= 0);
        if pid == 0 {
            let _ = a17_wait_unwind_child::alarm(30);
            let code: i32 = if sync02_fresh_pool(width) != width {
                60
            } else if pool_ld(pool_at(POOL_WIDTH_OFF)) < H1_CARRIERS {
                0
            } else if mode == 0 {
                h1_supervisor_scenario()
            } else if mode == 1 {
                h1_pipeline_scenario()
            } else if mode == 2 {
                h1_barrier_scenario()
            } else if mode == 4 {
                h1_lock_scenario()
            } else {
                h1_nested_scenario()
            };
            a17_wait_unwind_child::exit_now(code);
        }
        let mut st = SpawnStatus { value: 0 };
        loop {
            let got: Attempt<i32> = match 'try_144: {
                Ok(Attempt::Done(
                    match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_144 Err(e),
                    },
                ))
            } {
                Ok(v) => v,
                Err(Errno { code }) => rt::os::interrupted::<i32>(code),
            };
            if matches!(rt::os::settle(got)?, Some(_)) {
                break;
            }
        }
        assert_eq!((st.value & 127), 0);
        Ok((st.value >> 8) & 255)
    }
}

#[test]
fn h_1_width_long_lived_servers_under_a_parked_supervisor_all_run_at_widths_1_2_and_4() {
    rt::testing::check(|| {
        for &w in [1u64, 2u64, 4u64].iter() {
            assert_eq!(h1_run_child(0, w)?, 0);
        }
        Ok(())
    });
}

#[test]
fn h_1_a_capacity_1_channel_pipeline_with_its_writer_forked_first_or_last_completes_at_width_1() {
    rt::testing::check(|| {
        assert_eq!(h1_run_child(1, 1)?, 0);
        Ok(())
    });
}

#[test]
fn h_1_a_16_party_barrier_passes_on_a_pool_of_width_2() {
    rt::testing::check(|| {
        assert_eq!(h1_run_child(2, 2)?, 0);
        Ok(())
    });
}

#[test]
fn h_1_nested_par_map_waves_and_nested_forks_finish_at_widths_1_and_2() {
    rt::testing::check(|| {
        for &w in [1u64, 2u64].iter() {
            assert_eq!(h1_run_child(3, w)?, 0);
        }
        Ok(())
    });
}

#[test]
fn h_1_a_contended_mutex_and_an_offpooltasks_join_give_their_token_back_at_width_1() {
    rt::testing::check(|| {
        assert_eq!(h1_run_child(4, 1)?, 0);
        Ok(())
    });
}

#[test]
fn a_pool_on_one_cpu_still_runs_forks_on_carriers_one_runnable_token_a_cap_above_it() {
    rt::testing::check(|| {
        assert_eq!(h1_run_child(1, 1)?, 0);
        assert!(total_os_threads_max(1) >= 1 && total_os_threads_max(1) <= 256);
        assert_eq!(pids_max_parse(b"max\n"), 0);
        assert_eq!(pids_max_parse(b"1024\n"), 1024);
        assert_eq!(pids_max_parse(b""), 0);
        Ok(())
    });
}

/// Regression: releasing a carrier's runnable token or retiring its slot re-runs the wake predicate,
/// so queued work cannot strand behind a parked carrier when the token count had hidden it.
#[test]
fn carrier_token_release_and_slot_retirement_re_run_the_wake_predicate_for_queued_work() {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(unwind_zero_buf(POOL_PAGE_BYTES)) };
        let end_147__ = {
            let d1: Dq = page_deque_at(page, 1);
            let w1: u64 = d1.word(DQ_WAKE).addr();
            pool_st(page.word(POOL_WIDTH_OFF), 2);
            pool_st(page.word(POOL_TARGET_OFF), 2);
            pool_st(page.word(POOL_SPAWNED_OFF), 2);
            page.w64(POOL_P_MASK_OFF)
                .store(1, rt::sync::Ordering::SeqCst);
            pool_st(page.word(POOL_PARKED_OFF), 2);
            pool_st(page.word(INJ_HEAD_OFF), 0);
            pool_st(page.word(INJ_TAIL_OFF), 1);
            assert!(pool_p_release_on(page, 0));
            assert!(!pool_slot_holds_p(page, 0));
            assert_eq!(pool_p_held_seqcst(page), 0);
            assert_eq!(
                (page.w64(POOL_PARKED_OFF).load(rt::sync::Ordering::SeqCst) & 2),
                0
            );
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            assert_eq!(
                unsafe { Word::at(w1) }
                    .r32()
                    .load(rt::sync::Ordering::SeqCst),
                1
            );
            // While work is queued anywhere on the pool, a live carrier must NOT retire (and a dirty
            // try_spawn flag still triggers pool_p_handoff on unlock even when returning false).
            pool_st(page.word(POOL_WIDTH_OFF), 3);
            pool_st(page.word(POOL_TARGET_OFF), 2);
            pool_st(page.word(POOL_SPAWNED_OFF), 3);
            pool_st(page.word(POOL_PARKED_OFF), 2);
            pool_st(page.word(INJ_HEAD_OFF), 0);
            pool_st(page.word(INJ_TAIL_OFF), 1);
            page.w32(POOL_SPAWN_DIRTY_OFF)
                .store(1, rt::sync::Ordering::SeqCst);
            assert!(!pool_carrier_retire_on(page, 2, 0xABCDFFFF));
            assert_eq!(
                page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::SeqCst),
                3
            );
            assert_eq!(
                page.w32(POOL_SPAWN_DIRTY_OFF)
                    .load(rt::sync::Ordering::SeqCst),
                0
            );
            assert_eq!(
                (page.w64(POOL_PARKED_OFF).load(rt::sync::Ordering::SeqCst) & 2),
                0
            );
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            assert_eq!(
                unsafe { Word::at(w1) }
                    .r32()
                    .load(rt::sync::Ordering::SeqCst),
                2
            );
            // Non-highest slot returns false, yet still honors POOL_SPAWN_DIRTY_OFF and wakes slot 1.
            pool_st(page.word(POOL_SPAWNED_OFF), 4);
            pool_st(page.word(POOL_WIDTH_OFF), 4);
            pool_st(page.word(POOL_PARKED_OFF), 2);
            page.w32(POOL_SPAWN_DIRTY_OFF)
                .store(1, rt::sync::Ordering::SeqCst);
            assert!(!pool_carrier_retire_on(page, 2, 0xABCDFFFF));
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            assert_eq!(
                unsafe { Word::at(w1) }
                    .r32()
                    .load(rt::sync::Ordering::SeqCst),
                3
            );
            // Above a POOL_DEAD_OFF hole leaving zero live detached workers below it, slot 2 stays alive.
            pool_st(page.word(INJ_TAIL_OFF), 0);
            pool_st(page.word(POOL_SPAWNED_OFF), 3);
            pool_st(page.word(POOL_WIDTH_OFF), 3);
            pool_st(page.word(POOL_DEAD_OFF), 2);
            assert!(!pool_carrier_retire_on(page, 2, 0xABCDFFFF));
            assert_eq!(
                page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::SeqCst),
                3
            );
            // Once slot 1 is alive and the pool is idle, slot 2 retires cleanly.
            pool_st(page.word(POOL_DEAD_OFF), 0);
            assert!(pool_carrier_retire_on(page, 2, 0xABCDFFFF));
            assert_eq!(
                page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::SeqCst),
                2
            );
            Ok(())
        };
        os::rt_free(page.addr());
        end_147__
    });
}

#[test]
fn par_map_retries_the_first_worker_after_backoff_without_a_separate_fork() {
    rt::testing::check(|| {
        rt::test::expect_clean(|| {
            assert_eq!(sync02_fixed_pool(2), 2);
            // SAFETY: both names are for the same words, and the second record is not larger.
            let page: Page = unsafe { Page::at(pool_at(0).addr()) };
            let items: [u64; 2] = [3, 5];
            pool_st(page.word(POOL_FAULT_SPAWN_OFF), 2);
            assert!(!pool_ensure_first_worker_on(page));
            assert_eq!(pool_ld(page.word(POOL_SPAWNED_OFF)), 1);
            assert_eq!(
                pool_ld(page.word(POOL_SPAWN_BACKOFF_OFF)),
                POOL_SPAWN_BACKOFF_MIN_NS
            );
            // Hold the deadline in the future, then expire it without sleeping.
            pool_st(page.word(POOL_SPAWN_RETRY_NS_OFF), u64::MAX);
            let serial = wave(&items);
            assert!(serial[0] == 9 && serial[1] == 25);
            assert_eq!(pool_ld(page.word(POOL_FAULT_SPAWN_OFF)), 1);
            pool_st(page.word(POOL_SPAWN_RETRY_NS_OFF), 1);
            assert_eq!(wave(&items)[0], 9);
            assert_eq!(pool_ld(page.word(POOL_FAULT_SPAWN_OFF)), 0);
            assert_eq!(
                pool_ld(page.word(POOL_SPAWN_BACKOFF_OFF)),
                2 * POOL_SPAWN_BACKOFF_MIN_NS
            );
            pool_st(page.word(POOL_SPAWN_RETRY_NS_OFF), 1);
            let recovered = {
                let off__ = os::on_pool();
                rt::tasks::par_map_dynamic(&items, 1, |&x| wave_square(x))
            };
            assert!(recovered[0] == 9 && recovered[1] == 25);
            assert_eq!(pool_ld(page.word(POOL_SPAWNED_OFF)), 2);
            assert_eq!(pool_ld(page.word(POOL_SPAWN_RETRY_NS_OFF)), 0);
            assert_eq!(rt::tasks::width(), 2);
        });
        Ok(())
    });
}

/// Regression: after a carrier spawn fails (EAGAIN/ENOMEM), shrinking clears
/// POOL_RESPAWN_PENDING_W_OFF, records the base cap/target with exponential backoff for recovery,
/// and wakes parked carriers and deep waiters without recursing into spawn.
#[test]
fn spawn_failure_rollback_clears_pending_respawn_backs_off_and_re_runs_wake_predicate() {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(unwind_zero_buf(POOL_PAGE_BYTES)) };
        let end_148__ = {
            let d1: Dq = page_deque_at(page, 1);
            let d2: Dq = page_deque_at(page, 2);
            pool_st(page.word(POOL_WIDTH_OFF), 4);
            pool_st(page.word(POOL_TARGET_OFF), 4);
            pool_st(page.word(POOL_SPAWNED_OFF), 2);
            pool_st(page.word(POOL_RESPAWN_PENDING_W_OFF), 4);
            mutex_lock_at(
                page.w32(POOL_SPAWN_LOCK_OFF),
                page.w64(POOL_SPAWN_OWNER_OFF),
            );
            pool_cap_shrink_locked(page, 2);
            let bo1: u64 = pool_ld(page.word(POOL_SPAWN_BACKOFF_OFF));
            pool_cap_shrink_locked(page, 2);
            let bo2: u64 = pool_ld(page.word(POOL_SPAWN_BACKOFF_OFF));
            mutex_unlock_at(
                page.w32(POOL_SPAWN_LOCK_OFF),
                page.w64(POOL_SPAWN_OWNER_OFF),
            );
            assert!(
                pool_ld(page.word(POOL_WIDTH_OFF)) == 2 && pool_ld(page.word(POOL_TARGET_OFF)) == 2
            );
            assert!(
                pool_ld(page.word(POOL_BASE_CAP_OFF)) == 4
                    && pool_ld(page.word(POOL_BASE_TARGET_OFF)) == 4
            );
            assert_eq!(pool_ld(page.word(POOL_RESPAWN_PENDING_W_OFF)), 0);
            assert!(bo1 == POOL_SPAWN_BACKOFF_MIN_NS && bo2 == POOL_SPAWN_BACKOFF_MIN_NS * 2);
            assert!(!pool_spawn_may_recover(page));
            page.w64(POOL_SPAWN_RETRY_NS_OFF)
                .store(1, rt::sync::Ordering::Release);
            assert!(pool_spawn_may_recover(page));
            page.w64(POOL_P_MASK_OFF)
                .store(0, rt::sync::Ordering::SeqCst);
            pool_st(page.word(POOL_PARKED_OFF), 2);
            pool_st(page.word(POOL_DEEP_PARKED_OFF), 4);
            pool_st(page.word(INJ_HEAD_OFF), 0);
            pool_st(page.word(INJ_TAIL_OFF), 1);
            pool_spawn_failed_rewake_on(page, JOB_ROOT_SLOT0_TAG);
            assert_eq!(
                (page.w64(POOL_PARKED_OFF).load(rt::sync::Ordering::SeqCst) & 2),
                0
            );
            assert_eq!(d1.w32(DQ_WAKE).load(rt::sync::Ordering::SeqCst), 1);
            assert_eq!(d2.w32(DQ_WAKE).load(rt::sync::Ordering::SeqCst), 1);
            Ok(())
        };
        os::rt_free(page.addr());
        end_148__
    });
}

/// Regression: reusing a retired carrier slot keeps its monotonic deque top and wraps its
/// generation instead of trapping on overflow.
#[test]
fn retired_carrier_slot_reuse_preserves_deque_top_and_advances_p_slot_generation() {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(unwind_zero_buf(POOL_PAGE_BYTES)) };
        let ring: u64 = unwind_zero_buf(RING_SLOTS << 6);
        let end_149__ = {
            let d: Dq = page_deque_at(page, 2);
            d.w64(DQ_RING).set(ring);
            pool_st(d.word(DQ_TOP), 7);
            pool_st(d.word(DQ_BOTTOM), 7);
            pool_p_retake(page, 2);
            d.w64(DQ_GEN)
                .store(0xFFFF_FFFF_FFFF_FFFF, rt::sync::Ordering::SeqCst);
            assert!(pool_init_slot_on(page, 2));
            assert_eq!(d.w64(DQ_TOP).load(rt::sync::Ordering::Acquire), 7);
            assert_eq!(d.w64(DQ_BOTTOM).load(rt::sync::Ordering::Acquire), 7);
            assert!(!pool_slot_holds_p(page, 2));
            assert_eq!(d.w64(DQ_GEN).load(rt::sync::Ordering::Acquire), 0);
            Ok(())
        };
        {
            os::rt_free(ring);
            os::rt_free(page.addr());
        }
        end_149__
    });
}

pub(crate) fn r5_child_exit(code: i32) {
    rt::raw::sys::proc_sys::_exit(code);
}

pub(crate) fn r5_zero_buf(bytes: u64) -> u64 {
    let p: u64 = os::rt_alloc(bytes);
    if p == 0 {
        r5_child_exit(99);
    }
    for i in 0u64..(bytes >> 3u64) {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(p + (i << 3u64)) }.r64().set(0);
    }
    p
}

#[test]
fn r6_p1_3_task_box_reap_tls_sweeps_all_24_settled_nodes_and_keeps_live_nodes_linked() {
    rt::testing::check(|| {
        let saved_ubh: u64 = os::tls_get(TLS_UNWIND_BOX_HEAD);
        let end_151__ = {
            os::tls_set(TLS_UNWIND_BOX_HEAD, 0);
            let live_a: u64 = host_zero_buf(32);
            let live_b: u64 = host_zero_buf(32);
            let end_152__ = {
                let mut head: u64 = 0;
                let mut keep_a: u64 = 0;
                let mut keep_b: u64 = 0;
                for i in 0u64..26 {
                    let n: u64 = host_zero_buf(BNODE_BYTES);
                    let c: u64 = if i == 0 {
                        keep_a = n;
                        live_a
                    } else if i == 13 {
                        keep_b = n;
                        live_b
                    } else {
                        0
                    };
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    unsafe { Word::at(n + BNODE_CELL) }
                        .r64()
                        .store(c, rt::sync::Ordering::Release);
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    unsafe { Word::at(n + BNODE_NEXT) }
                        .r64()
                        .store(head, rt::sync::Ordering::Relaxed);
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    unsafe { Word::at(n + BNODE_PREV) }
                        .r64()
                        .store(0, rt::sync::Ordering::Relaxed);
                    if head != 0 {
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(head + BNODE_PREV) }
                            .r64()
                            .store(n, rt::sync::Ordering::Relaxed);
                    }
                    head = n;
                }
                os::tls_set(TLS_UNWIND_BOX_HEAD, head);
                task_box_reap_tls();
                assert_eq!(os::tls_get(TLS_UNWIND_BOX_HEAD), keep_b);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                assert_eq!(
                    unsafe { Word::at(keep_b + BNODE_PREV) }
                        .r64()
                        .load(rt::sync::Ordering::Relaxed),
                    0
                );
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                assert_eq!(
                    unsafe { Word::at(keep_b + BNODE_NEXT) }
                        .r64()
                        .load(rt::sync::Ordering::Relaxed),
                    keep_a
                );
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                assert_eq!(
                    unsafe { Word::at(keep_a + BNODE_PREV) }
                        .r64()
                        .load(rt::sync::Ordering::Relaxed),
                    keep_b
                );
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                assert_eq!(
                    unsafe { Word::at(keep_a + BNODE_NEXT) }
                        .r64()
                        .load(rt::sync::Ordering::Relaxed),
                    0
                );
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(keep_a + BNODE_CELL) }
                    .r64()
                    .store(0, rt::sync::Ordering::Release);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(keep_b + BNODE_CELL) }
                    .r64()
                    .store(0, rt::sync::Ordering::Release);
                task_box_reap_tls();
                assert_eq!(os::tls_get(TLS_UNWIND_BOX_HEAD), 0);
                Ok(())
            };
            {
                os::rt_free_host(live_a);
                os::rt_free_host(live_b);
            }
            end_152__
        };
        os::tls_set(TLS_UNWIND_BOX_HEAD, saved_ubh);
        end_151__
    });
}

/// Regression (PR #2937 P0 #3): joining an earlier same-scope sibling `a` while a newer sibling `b`
/// blocks on `stop` released only after `a.join()` must never run `b` inline or deadlock at width 1,
/// for both inline and spilled (> 40 B) job environments.
pub(crate) fn pr2937_sibling_join_scenario() -> i32 {
    for round in 0u64..2 {
        let stop = WaitFlag::new();
        let big: (u64, u64, u64, u64, u64, u64) = (1, 2, 3, 4, 5, 6);
        let ok = {
            let off__ = os::on_pool();
            rt::tasks::scope(|scope_155__| {
                let a = if round == 0 {
                    scope_155__.fork(move || -> Result<_, std::convert::Infallible> { Ok(42u64) })
                } else {
                    scope_155__.fork(move || -> Result<_, std::convert::Infallible> {
                        Ok(big.0 + big.1 + big.2 + big.3 + big.4 + big.5)
                    })
                };
                let b = {
                    let stop = &stop;
                    scope_155__.fork(move || -> Result<_, std::convert::Infallible> {
                        let _ = big.0 + big.1 + big.2 + big.3 + big.4 + big.5;
                        Ok(stop.wait_timeout(10_000_000_000))
                    })
                };
                let av = rt::sure(a.join());
                stop.notify_all();
                let bv = rt::sure(b.join());
                av == (if round == 0 { 42 } else { 21 }) && bv
            })
        };
        WaitFlag::close(stop);
        if !ok {
            return if round == 0 { 71 } else { 72 };
        }
    }
    0
}

#[test]
fn pr_2937_p0_3_same_scope_sibling_join_never_deadlocks_at_width_1_inline_and_spilled() {
    rt::testing::check(|| {
        assert_eq!(
            (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)),
            0
        );
        {
            let pid: i32 = a17_wait_unwind_child::fork();
            assert!(pid >= 0);
            if pid == 0 {
                let _ = a17_wait_unwind_child::alarm(15);
                let code: i32 = if sync02_fresh_pool(1) != 1 {
                    70
                } else if !pool_running() || pool_ld(pool_at(POOL_WIDTH_OFF)) < 2 {
                    0
                } else {
                    pr2937_sibling_join_scenario()
                };
                a17_wait_unwind_child::exit_now(code);
            }
            let mut st = SpawnStatus { value: 0 };
            loop {
                let got: Attempt<i32> = match 'try_157: {
                    Ok(Attempt::Done(
                        match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_157 Err(e),
                        },
                    ))
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => rt::os::interrupted::<i32>(code),
                };
                if matches!(rt::os::settle(got)?, Some(_)) {
                    break;
                }
            }
            assert!((st.value & 127) == 0 && ((st.value >> 8) & 255) == 0);
            Ok(())
        }
    });
}

/// Regression (PR #2937 P0-1): at target 1, cap 2 with slot 1 already published (`pool_carriers_full`),
/// joining `a` while sibling `b` blocks on `ch` sent only after `a.join()` must never run `b` inline,
/// both when `a` is still queued and when `a` is already running on slot 1.
pub(crate) fn pr2937_sibling_join_saturated_child() -> i32 {
    if sync02_fresh_pool(1) != 1 {
        return 70;
    }
    if !pool_running() || pool_ld(pool_at(POOL_WIDTH_OFF)) < 2 {
        return 0;
    }
    // SAFETY: both names are for the same words, and the second record is not larger.
    let page: Page = unsafe { Page::at(pool_at(0).addr()) };
    page.w64(POOL_WIDTH_OFF)
        .store(2, rt::sync::Ordering::SeqCst);
    page.w64(POOL_BASE_CAP_OFF)
        .store(2, rt::sync::Ordering::SeqCst);
    page.w64(POOL_TARGET_OFF)
        .store(1, rt::sync::Ordering::SeqCst);
    page.w64(POOL_BASE_TARGET_OFF)
        .store(1, rt::sync::Ordering::SeqCst);
    if !pool_ensure_first_worker_on(page) {
        return 71;
    }
    if !pool_carriers_full(page) {
        return 72;
    }
    for round in 0u64..2 {
        let ch = rt::Channel::<u64>::new(1);
        let started = Atomic::<u64>::new(0);
        let ok = {
            let off__ = os::on_pool();
            rt::tasks::scope(|scope_159__| {
                let a = if round == 0 {
                    scope_159__.fork(move || -> Result<_, std::convert::Infallible> { Ok(42u64) })
                } else {
                    {
                        let started = &started;
                        scope_159__.fork(move || -> Result<_, std::convert::Infallible> {
                            let _ = started.store(1, rt::sync::Ordering::Release);
                            nap_ms(5);
                            Ok(42u64)
                        })
                    }
                };
                if round == 1 {
                    let _ = pool_p_release_on(page, 0);
                    let t0 = os::monotonic_ns();
                    while started.load(rt::sync::Ordering::Acquire) == 0
                        && sub_sat_u64(os::monotonic_ns(), t0) < 5_000_000_000
                    {
                        os::yield_now();
                    }
                }
                let b = {
                    let ch = &ch;
                    scope_159__.fork(move || -> Result<_, std::convert::Infallible> {
                        Ok(match ch.recv() {
                            Ok(v) => v,
                            Err(ChannelClosed {}) => 0,
                        })
                    })
                };
                let av = rt::sure(a.join());
                let _ = ch.send(99);
                let bv = rt::sure(b.join());
                av == 42 && bv == 99
            })
        };
        let _ = Atomic::<u64>::into_inner(started);
        rt::Channel::<u64>::release(ch);
        if !ok {
            return if round == 0 { 73 } else { 74 };
        }
    }
    0
}

#[test]
fn pr_2937_p0_1_same_scope_sibling_join_never_deadlocks_when_carriers_are_full_target_1_cap_2() {
    rt::testing::check(|| {
        assert_eq!(
            (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)),
            0
        );
        {
            let pid: i32 = a17_wait_unwind_child::fork();
            assert!(pid >= 0);
            if pid == 0 {
                let _ = a17_wait_unwind_child::alarm(15);
                a17_wait_unwind_child::exit_now(pr2937_sibling_join_saturated_child());
            }
            let mut st = SpawnStatus { value: 0 };
            loop {
                let got: Attempt<i32> = match 'try_162: {
                    Ok(Attempt::Done(
                        match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_162 Err(e),
                        },
                    ))
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => rt::os::interrupted::<i32>(code),
                };
                if matches!(rt::os::settle(got)?, Some(_)) {
                    break;
                }
            }
            assert!((st.value & 127) == 0 && ((st.value >> 8) & 255) == 0);
            Ok(())
        }
    });
}

/// Regression (PR #2937 P1 #8): exit_blocking rejects stale gen, non-running pool, replaced
/// ROOT_POOL_PAGE, and cross-thread tokens in an isolated child process.
pub(crate) fn pr2937_exit_blocking_child() -> i32 {
    if sync02_fresh_pool(2) != 2 {
        return 80;
    }
    let page1 = os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let d0 = page_deque_at(unsafe { Page::at(page1) }, 0);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    pool_p_retake(unsafe { Page::at(page1) }, 0);
    let tok = enter_blocking(BlockKind::Readiness);
    if !block_token_held(tok) || (tok.gen_ & 1) == 0 || tok.slot != 1 {
        return 81;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if tok.page_id
        != unsafe { Word::at(page1 + POOL_PAGE_GEN_OFF) }
            .r64()
            .load(rt::sync::Ordering::SeqCst)
    {
        return 81;
    }
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_p_held_seqcst(unsafe { Page::at(page1) }) != 0 {
        return 82;
    }
    // Cross-thread call must NOT retake slot 0's token.
    {
        let off__ = os::off_pool();
        rt::tasks::scope(|scope_163__| {
            let t = scope_163__.fork(move || -> Result<_, std::convert::Infallible> {
                {
                    exit_blocking(tok);
                    Ok(())
                }
            });
            let _ = t.join();
        });
    }
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_p_held_seqcst(unsafe { Page::at(page1) }) != 0 {
        return 83;
    }
    // Non-running state rejects token.
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(page1 + POOL_STATE_OFF) }
        .r32()
        .store(POOL_NONE, rt::sync::Ordering::SeqCst);
    exit_blocking(tok);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_p_held_seqcst(unsafe { Page::at(page1) }) != 0 {
        return 84;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(page1 + POOL_STATE_OFF) }
        .r32()
        .store(POOL_RUNNING, rt::sync::Ordering::SeqCst);
    // Stale generation rejects token: a forged future odd generation, and a retired interval.
    let g0 = d0.w64(DQ_BLK_GEN).load(rt::sync::Ordering::SeqCst);
    exit_blocking(BlockToken {
        page_id: tok.page_id,
        slot: tok.slot,
        gen_: tok.gen_ + 2,
    });
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_p_held_seqcst(unsafe { Page::at(page1) }) != 0 {
        return 85;
    }
    blk_gen_invalidate(d0);
    exit_blocking(tok);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_p_held_seqcst(unsafe { Page::at(page1) }) != 0 {
        return 85;
    }
    d0.w64(DQ_BLK_GEN).store(g0, rt::sync::Ordering::SeqCst);
    // Replaced ROOT_POOL_PAGE with matching DQ_GEN rejects token.
    if sync02_fresh_pool(2) != 2 {
        return 86;
    }
    let page2 = os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire);
    exit_blocking(tok);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_p_held_seqcst(unsafe { Page::at(page2) }) != 0 {
        return 87;
    }
    // Restore page1: dead slot rejects token; valid token retakes once and duplicate is idempotent.
    os::root(ROOT_POOL_PAGE).store(page1, rt::sync::Ordering::SeqCst);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let _ = pool_slot_remember(unsafe { Page::at(page1) }, 0);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    pool_st(unsafe { Word::at(page1 + POOL_DEAD_OFF) }, 1);
    exit_blocking(tok);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_p_held_seqcst(unsafe { Page::at(page1) }) != 0 {
        return 88;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    pool_st(unsafe { Word::at(page1 + POOL_DEAD_OFF) }, 0);
    exit_blocking(tok);
    exit_blocking(tok);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_p_held_seqcst(unsafe { Page::at(page1) }) != 1 {
        return 89;
    }
    // P1-3 ABA: after slot 0 releases P on join completion, a delayed duplicate exit_blocking(tok)
    // must NOT reacquire P; a second blocking interval produces a distinct token and ignores tok.
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    pool_slot0_give_on(unsafe { Page::at(page1) });
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_p_held_seqcst(unsafe { Page::at(page1) }) != 0 {
        return 90;
    }
    exit_blocking(tok);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_p_held_seqcst(unsafe { Page::at(page1) }) != 0 {
        return 91;
    }
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    pool_p_retake(unsafe { Page::at(page1) }, 0);
    let tok2 = enter_blocking(BlockKind::Readiness);
    if !block_token_held(tok2) || tok2.gen_ == tok.gen_ {
        return 92;
    }
    // Nested enter_blocking while P is not held returns no token without invalidating tok2.
    if block_token_held(enter_blocking(BlockKind::Readiness)) {
        return 93;
    }
    exit_blocking(tok);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_p_held_seqcst(unsafe { Page::at(page1) }) != 0 {
        return 94;
    }
    exit_blocking(tok2);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_p_held_seqcst(unsafe { Page::at(page1) }) != 1 {
        return 95;
    }
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    pool_slot0_give_on(unsafe { Page::at(page1) });
    exit_blocking(tok2);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_p_held_seqcst(unsafe { Page::at(page1) }) != 0 {
        return 96;
    }
    // P1-3: once inactive (even DQ_BLK_GEN), a forged token carrying any future generation,
    // including the very next odd value a fresh interval would issue, retakes no P.
    let bg = d0.w64(DQ_BLK_GEN).load(rt::sync::Ordering::SeqCst);
    if (bg & 1) != 0 {
        return 97;
    }
    exit_blocking(BlockToken {
        page_id: tok2.page_id,
        slot: 1,
        gen_: bg + 1,
    });
    exit_blocking(BlockToken {
        page_id: tok2.page_id,
        slot: 1,
        gen_: bg + 3,
    });
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_p_held_seqcst(unsafe { Page::at(page1) }) != 0 {
        return 98;
    }
    if d0.w64(DQ_BLK_GEN).load(rt::sync::Ordering::SeqCst) != bg {
        return 99;
    }
    0
}

#[test]
fn pr_2937_p1_8_exit_blocking_enforces_ownership_state_generation_and_page_identity() {
    rt::testing::check(|| {
        assert_eq!(
            (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)),
            0
        );
        {
            let pid: i32 = a17_wait_unwind_child::fork();
            assert!(pid >= 0);
            if pid == 0 {
                let _ = a17_wait_unwind_child::alarm(15);
                a17_wait_unwind_child::exit_now(pr2937_exit_blocking_child());
            }
            let mut st = SpawnStatus { value: 0 };
            loop {
                let got: Attempt<i32> = match 'try_165: {
                    Ok(Attempt::Done(
                        match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_165 Err(e),
                        },
                    ))
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => rt::os::interrupted::<i32>(code),
                };
                if matches!(rt::os::settle(got)?, Some(_)) {
                    break;
                }
            }
            assert!((st.value & 127) == 0 && ((st.value >> 8) & 255) == 0);
            Ok(())
        }
    });
}

/// Regression (PR #2937 P1 #1): queuing 128 CPU-bound tasks at width 1 does not spawn-storm
/// carriers up to POOL_SLOTS (POOL_BOOTING_OFF holds in-flight spawn reservations).
pub(crate) fn pr2937_no_spawn_storm_child() -> i32 {
    if sync02_fresh_pool(1) != 1 {
        return 90;
    }
    if !pool_running() || pool_ld(pool_at(POOL_WIDTH_OFF)) < 2 {
        return 0;
    }
    // SAFETY: both names are for the same words, and the second record is not larger.
    let page: Page = unsafe { Page::at(pool_at(0).addr()) };
    let live = r5_zero_buf(8);
    let gate = r5_zero_buf(8);
    let ran = r5_zero_buf(8);
    let total: u64 = 128;
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(live) }
        .r64()
        .store(total, rt::sync::Ordering::SeqCst);
    let (jcode, jenv, jpay) = os::parts(Box::leak(Box::new(move || {
        // Pure CPU spin (no park_point, so the worker keeps its single runnable token).
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        while unsafe { Word::at(gate) }
            .r64()
            .load(rt::sync::Ordering::Acquire)
            == 0
        {
            pool_spin_pause(0);
        }
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        let _ = unsafe { Word::at(ran) }
            .r64()
            .fetch_add(1, rt::sync::Ordering::AcqRel);
    })));
    if jcode == 0 {
        return 91;
    }
    let mut peak_sp: u64 = 0;
    for _ in 0u64..total {
        if !pool_fork(live, jcode, jenv, jpay) {
            return 92;
        }
        let sp = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
        if sp > peak_sp {
            peak_sp = sp;
        }
    }
    let sp_mid = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
    let q_peak = pool_queued(page, sp_mid);
    let _ = pool_p_release_on(page, 0);
    for _ in 0u64..16 {
        pool_p_handoff(page);
        let sp = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
        if sp > peak_sp {
            peak_sp = sp;
        }
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(gate) }
        .r64()
        .store(1, rt::sync::Ordering::Release);
    pool_wait(live, 0, 1);
    let _ = std::hint::black_box::<u64>(jenv);
    let sp_after = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
    if sp_after > peak_sp {
        peak_sp = sp_after;
    }
    if q_peak < 64 {
        return 93;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if unsafe { Word::at(ran) }
        .r64()
        .load(rt::sync::Ordering::Acquire)
        != total
    {
        return 94;
    }
    if peak_sp <= 4 { 0 } else { 95 }
}

#[test]
fn pr_2937_p1_1_width_1_cpu_burst_does_not_spawn_storm_carriers() {
    rt::testing::check(|| {
        assert_eq!(
            (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)),
            0
        );
        {
            let pid: i32 = a17_wait_unwind_child::fork();
            assert!(pid >= 0);
            if pid == 0 {
                let _ = a17_wait_unwind_child::alarm(15);
                a17_wait_unwind_child::exit_now(pr2937_no_spawn_storm_child());
            }
            let mut st = SpawnStatus { value: 0 };
            loop {
                let got: Attempt<i32> = match 'try_170: {
                    Ok(Attempt::Done(
                        match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_170 Err(e),
                        },
                    ))
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => rt::os::interrupted::<i32>(code),
                };
                if matches!(rt::os::settle(got)?, Some(_)) {
                    break;
                }
            }
            assert!((st.value & 127) == 0 && ((st.value >> 8) & 255) == 0);
            Ok(())
        }
    });
}

/// Records `cur` into the monotonic peak word at `peak_a` via a CAS loop.
pub(crate) fn retakep_record_peak(peak_a: u64, cur: u64) {
    loop {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        let prev: u64 = unsafe { Word::at(peak_a) }
            .r64()
            .load(rt::sync::Ordering::Acquire);
        if cur <= prev {
            return;
        }
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        if unsafe { Word::at(peak_a) }
            .r64()
            .compare_exchange(
                prev,
                cur,
                rt::sync::Ordering::AcqRel,
                rt::sync::Ordering::Acquire,
            )
            .1
        {
            return;
        }
    }
}

/// Terminates the isolated forked child immediately via `_exit` without freeing shared test state
/// that still-running worker threads may reference.
pub(crate) fn retakep_exit_now(code: i32) -> i32 {
    a17_wait_unwind_child::exit_now(code);
    code
}

/// Regression (#4562 P1): pure CPU-bound jobs held for `hold_ns` without blocking must keep their
/// runnable tokens and never overshoot `width` (`target`) active detached carriers.
pub(crate) fn retakep_cpu_bound_child(width: u64, total: u64, hold_ns: u64) -> i32 {
    if sync02_fresh_pool(width) != width {
        return 10;
    }
    if !pool_running() || pool_ld(pool_at(POOL_WIDTH_OFF)) < width + 2 {
        return 0;
    }
    // SAFETY: both names are for the same words, and the second record is not larger.
    let page: Page = unsafe { Page::at(pool_at(0).addr()) };
    // Shared words: [0]=live, [8]=active, [16]=peak, [24]=gate, [32]=ran, [40]=park_word (u32).
    // Freed explicitly only after `pool_wait` joins every published job; error/timeout paths exit
    // directly via `_exit` so a running worker can never observe a freed `st`.
    let st: u64 = r5_zero_buf(48);
    if st == 0 {
        return 11;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(st) }
        .r64()
        .store(total, rt::sync::Ordering::SeqCst);
    let (jcode, jenv, jpay) = os::parts(Box::leak(Box::new(move || {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        let cur: u64 = unsafe { Word::at(st + 8) }
            .r64()
            .fetch_add(1, rt::sync::Ordering::AcqRel)
            + 1;
        retakep_record_peak(st + 16, cur);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        while unsafe { Word::at(st + 24) }
            .r64()
            .load(rt::sync::Ordering::Acquire)
            == 0
        {
            pool_spin_pause(0);
        }
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        let _ = unsafe { Word::at(st + 8) }
            .r64()
            .fetch_sub(1, rt::sync::Ordering::AcqRel);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        let _ = unsafe { Word::at(st + 32) }
            .r64()
            .fetch_add(1, rt::sync::Ordering::AcqRel);
    })));
    if jcode == 0 {
        os::rt_free(st);
        return 12;
    }
    for _ in 0u64..total {
        if !pool_fork(st, jcode, jenv, jpay) {
            return retakep_exit_now(13);
        }
    }
    let _ = pool_p_release_on(page, 0);
    let wait0: u64 = os::monotonic_ns();
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    while unsafe { Word::at(st + 8) }
        .r64()
        .load(rt::sync::Ordering::Acquire)
        < width
    {
        if sub_sat_u64(os::monotonic_ns(), wait0) >= 2_000_000_000 {
            return retakep_exit_now(14);
        }
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        park_u32_timeout(unsafe { Word::at(st + 40) }.r32(), 0u32, 1_000_000u64, 0);
    }
    if pool_rescue_budget_ok(page) && !pool_rescue_alive(page) {
        let r0: u64 = os::monotonic_ns();
        while !pool_rescue_alive(page) && sub_sat_u64(os::monotonic_ns(), r0) < 2_000_000_000 {
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            park_u32_timeout(unsafe { Word::at(st + 40) }.r32(), 0u32, 1_000_000u64, 0);
        }
    }
    let hold0: u64 = os::monotonic_ns();
    while sub_sat_u64(os::monotonic_ns(), hold0) < hold_ns {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        park_u32_timeout(unsafe { Word::at(st + 40) }.r32(), 0u32, 5_000_000u64, 0);
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    let peak_gated: u64 = unsafe { Word::at(st + 16) }
        .r64()
        .load(rt::sync::Ordering::Acquire);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(st + 24) }
        .r64()
        .store(1, rt::sync::Ordering::Release);
    pool_wait(st, 0, 1);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    let ran: u64 = unsafe { Word::at(st + 32) }
        .r64()
        .load(rt::sync::Ordering::Acquire);
    let _ = std::hint::black_box::<u64>(jenv);
    os::rt_free(st);
    if ran != total {
        return 15;
    }
    // `POOL_SPAWNED_OFF` can legitimately exceed `width + 1` on a benign booting/park-wake race;
    // `peak_gated` enforces the runnable-token (`P`) cap.
    if peak_gated != width {
        return 20 + peak_gated as i32;
    }
    0
}

/// Companion check: while CPU-bound jobs stay capped at `width`, an explicit
/// `enter_blocking(.Syscall)` at width 1 hands off `P` synchronously to an already-queued job.
pub(crate) fn retakep_blocking_handoff_child() -> i32 {
    if sync02_fresh_pool(1) != 1 {
        return 70;
    }
    if !pool_running() || pool_ld(pool_at(POOL_WIDTH_OFF)) < 3 {
        return 0;
    }
    // SAFETY: both names are for the same words, and the second record is not larger.
    let page: Page = unsafe { Page::at(pool_at(0).addr()) };
    // Shared words: [0]=live, [8]=a_started, [16]=b_queued, [24]=b_done, [32]=park_a (u32), [40]=park_m (u32).
    // Freed explicitly only after `pool_wait` joins both jobs; failure paths exit via `_exit`.
    let st: u64 = r5_zero_buf(48);
    if st == 0 {
        return 71;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(st) }
        .r64()
        .store(2, rt::sync::Ordering::SeqCst);
    let (acode, aenv, apay) = os::parts(Box::leak(Box::new(move || {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(st + 8) }
            .r64()
            .store(1, rt::sync::Ordering::Release);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        while unsafe { Word::at(st + 16) }
            .r64()
            .load(rt::sync::Ordering::Acquire)
            == 0
        {
            pool_spin_pause(0);
        }
        let tok: BlockToken = enter_blocking(BlockKind::Syscall);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        while unsafe { Word::at(st + 24) }
            .r64()
            .load(rt::sync::Ordering::Acquire)
            == 0
        {
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            park_u32_timeout(unsafe { Word::at(st + 32) }.r32(), 0u32, 1_000_000u64, 0);
        }
        exit_blocking(tok);
    })));
    let (bcode, benv, bpay) = os::parts(Box::leak(Box::new(move || {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(st + 24) }
            .r64()
            .store(1, rt::sync::Ordering::Release);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        os::wake_all(unsafe { Word::at(st + 32) }.r32());
    })));
    if acode == 0 || bcode == 0 {
        os::rt_free(st);
        return 72;
    }
    if !pool_fork(st, acode, aenv, apay) {
        return retakep_exit_now(73);
    }
    let _ = pool_p_release_on(page, 0);
    let t0: u64 = os::monotonic_ns();
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    while unsafe { Word::at(st + 8) }
        .r64()
        .load(rt::sync::Ordering::Acquire)
        == 0
    {
        if sub_sat_u64(os::monotonic_ns(), t0) >= 2_000_000_000 {
            return retakep_exit_now(74);
        }
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        park_u32_timeout(unsafe { Word::at(st + 40) }.r32(), 0u32, 1_000_000u64, 0);
    }
    // Queue job B and drop slot 0's token while A still holds the sole `P`, then release A so
    // A's own `enter_blocking(.Syscall)` performs the handoff.
    if !pool_fork(st, bcode, benv, bpay) {
        return retakep_exit_now(75);
    }
    let _ = pool_p_release_on(page, 0);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(st + 16) }
        .r64()
        .store(1, rt::sync::Ordering::Release);
    let t1: u64 = os::monotonic_ns();
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    while unsafe { Word::at(st + 24) }
        .r64()
        .load(rt::sync::Ordering::Acquire)
        == 0
    {
        if sub_sat_u64(os::monotonic_ns(), t1) >= 2_000_000_000 {
            return retakep_exit_now(76);
        }
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        park_u32_timeout(unsafe { Word::at(st + 40) }.r32(), 0u32, 1_000_000u64, 0);
    }
    pool_wait(st, 0, 1);
    let _ = std::hint::black_box::<u64>(aenv);
    let _ = std::hint::black_box::<u64>(benv);
    os::rt_free(st);
    0
}

pub(crate) fn retakep_run_child(mode: i32) -> i32 {
    if mode == 1 {
        retakep_cpu_bound_child(1, 16, 60_000_000)
    } else if mode == 2 {
        retakep_cpu_bound_child(2, 12, 60_000_000)
    } else {
        retakep_blocking_handoff_child()
    }
}

#[test]
fn pr_4562_p1_sustained_cpu_bound_pooltasks_jobs_never_overshoot_pool_width_while_enter_blocking_still_hands_off_p()
 {
    rt::testing::check(|| {
        assert_eq!(
            (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)),
            0
        );
        for &mode in [1i32, 2i32, 3i32].iter() {
            {
                let pid: i32 = a17_wait_unwind_child::fork();
                assert!(pid >= 0);
                if pid == 0 {
                    let _ = a17_wait_unwind_child::alarm(15);
                    a17_wait_unwind_child::exit_now(retakep_run_child(mode));
                }
                let mut st = SpawnStatus { value: 0 };
                loop {
                    let got: Attempt<i32> = match 'try_183: {
                        Ok(Attempt::Done(
                            match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                                Ok(v) => v,
                                Err(e) => break 'try_183 Err(e),
                            },
                        ))
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => rt::os::interrupted::<i32>(code),
                    };
                    if matches!(rt::os::settle(got)?, Some(_)) {
                        break;
                    }
                }
                assert!((st.value & 127) == 0 && ((st.value >> 8) & 255) == 0);
            }
        }
        Ok(())
    });
}

/// Regression (PR #2937 P0-6, round 7 P0-4/P0-6, round 8 P0-2), isolated in its own child process:
/// when OffPoolTasks forks while shared budget is full and no idle blocking worker exists, the
/// fork is refused with `.Overloaded` (nothing queued, `live` untouched) so its producer runs it
/// while no blocking worker exists, or while the producer itself runs a blocking job (a busy worker
/// may be that producer). A producer outside any blocking job queues it behind the busy worker
/// instead, owing it a budget-deferred worker. A job queued behind a worker that then died before
/// taking it gets a deferred respawn whose retry waits out its backoff but is never suppressed:
/// once due, freeing budget + blocking_wake_capacity_at starts exactly that worker (bound to its
/// page), which runs the queued job and resets the backoff.
pub(crate) fn pr2937_deferred_blocking_child() -> i32 {
    let bpage: u64 = r5_zero_buf(POOL_PAGE_BYTES);
    os::root(ROOT_POOL_PAGE).store(bpage, rt::sync::Ordering::SeqCst);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(bpage + POOL_STATE_OFF) }
        .r32()
        .store(POOL_RUNNING, rt::sync::Ordering::SeqCst);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(bpage + BLK_BUDGET_OFF) }
        .r64()
        .store(2, rt::sync::Ordering::SeqCst);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(bpage + BLK_BUDGET_USED_OFF) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    let bl = r5_zero_buf(8);
    let bd = r5_zero_buf(8);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(bl) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    let (bc, be, bp) = os::parts(Box::leak(Box::new(move || {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        let _ = unsafe { Word::at(bd) }
            .r64()
            .fetch_add(1, rt::sync::Ordering::AcqRel);
    })));
    if !matches!(
        blocking_fork(bl, bc, be, bp),
        Err(BlockingForkError::Overloaded)
    ) {
        return 150;
    }
    if pr2937_ld(bpage + BLK_QUEUED_OFF) != 0
        || pr2937_ld(bpage + BLK_RESERVED_OFF) != 0
        || pr2937_ld(bl) != 1
    {
        return 151;
    }
    if pr2937_ld(bpage + BLK_SPAWN_DEFERRED_OFF) != 0 || pr2937_ld(bpage + BLK_BUDGET_USED_OFF) != 1
    {
        return 152;
    }
    // One busy worker is counted. From a thread running a blocking job (a worker: the busy one may
    // be this very producer) the fork is still refused.
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(bpage + BLK_TOTAL_OFF) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    let flags0: u64 = os::tls_get(TLS_FLAGS);
    os::tls_set(TLS_FLAGS, flags0 | BLK_WORKER_BIT);
    let nested = blocking_fork(bl, bc, be, bp);
    os::tls_set(TLS_FLAGS, flags0);
    if !matches!(nested, Err(BlockingForkError::Overloaded)) {
        return 153;
    }
    if pr2937_ld(bpage + BLK_QUEUED_OFF) != 0
        || pr2937_ld(bl) != 1
        || pr2937_ld(bpage + BLK_SPAWN_DEFERRED_OFF) != 0
    {
        return 154;
    }
    // From this producer, outside any blocking job, it queues behind that worker and is owed a
    // worker for when a unit frees; then the worker dies before taking it.
    if !matches!(blocking_fork(bl, bc, be, bp), Ok(_)) {
        return 155;
    }
    if pr2937_ld(bpage + BLK_QUEUED_OFF) != 1 || pr2937_ld(bpage + BLK_TOTAL_OFF) != 1 {
        return 159;
    }
    if pr2937_ld(bpage + BLK_SPAWN_DEFERRED_OFF) != 1 || pr2937_ld(bpage + BLK_SPAWN_FAIL_OFF) != 0
    {
        return 166;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    pool_lock_no_hint(unsafe { Word::at(bpage + BLK_LOCK_OFF) }, unsafe {
        Word::at(bpage + BLK_OWNER_OFF)
    });
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    pool_st(unsafe { Word::at(bpage + BLK_TOTAL_OFF) }, 0);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    blocking_spawn_fail_arm_locked(unsafe { Page::at(bpage) });
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    mutex_unlock_at(
        unsafe { Word::at(bpage + BLK_LOCK_OFF) }.r32(),
        unsafe { Word::at(bpage + BLK_OWNER_OFF) }.r64(),
    );
    if pr2937_ld(bpage + BLK_SPAWN_FAIL_OFF) != 1 || pr2937_ld(bpage + BLK_SPAWN_DEFERRED_OFF) != 1
    {
        return 160;
    }
    if pr2937_ld(bpage + BLK_SPAWN_BACKOFF_OFF) != POOL_SPAWN_BACKOFF_MIN_NS
        || pr2937_ld(bpage + BLK_SPAWN_RETRY_NS_OFF) == 0
    {
        return 161;
    }
    // Room exists but the retry is not due yet: nothing starts.
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(bpage + BLK_BUDGET_USED_OFF) }
        .r64()
        .store(0, rt::sync::Ordering::SeqCst);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(bpage + BLK_SPAWN_RETRY_NS_OFF) }
        .r64()
        .store(
            add_sat_u64(os::monotonic_ns(), 60_000_000_000),
            rt::sync::Ordering::SeqCst,
        );
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if blocking_spawn_due(unsafe { Page::at(bpage) })
        || blocking_spawn_retry_wait_ns(unsafe { Page::at(bpage) }) == 0
    {
        return 162;
    }
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    blocking_wake_capacity_at(unsafe { Page::at(bpage) });
    if pr2937_ld(bpage + BLK_TOTAL_OFF) != 0 || pr2937_ld(bpage + BLK_SPAWN_DEFERRED_OFF) != 1 {
        return 163;
    }
    // Due: the deferred worker starts and runs the queued job.
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(bpage + BLK_SPAWN_RETRY_NS_OFF) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if !blocking_spawn_due(unsafe { Page::at(bpage) }) {
        return 164;
    }
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    blocking_wake_capacity_at(unsafe { Page::at(bpage) });
    blocking_wait(bl, 0, 1);
    let _ = std::hint::black_box::<u64>(be);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if unsafe { Word::at(bd) }
        .r64()
        .load(rt::sync::Ordering::Acquire)
        != 1
    {
        return 156;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if unsafe { Word::at(bpage + BLK_SPAWN_DEFERRED_OFF) }
        .r64()
        .load(rt::sync::Ordering::Acquire)
        != 0
    {
        return 157;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if unsafe { Word::at(bpage + BLK_TOTAL_OFF) }
        .r64()
        .load(rt::sync::Ordering::Acquire)
        != 1
    {
        return 158;
    }
    if pr2937_ld(bpage + BLK_SPAWN_BACKOFF_OFF) != 0 {
        return 165;
    }
    0
}

#[test]
fn pr_2937_p0_6_deferred_blocking_spawn_starts_once_budget_frees() {
    rt::testing::check(|| {
        assert_eq!(
            (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)),
            0
        );
        {
            let pid: i32 = a17_wait_unwind_child::fork();
            assert!(pid >= 0);
            if pid == 0 {
                let _ = a17_wait_unwind_child::alarm(15);
                a17_wait_unwind_child::exit_now(pr2937_deferred_blocking_child());
            }
            let mut st = SpawnStatus { value: 0 };
            loop {
                let got: Attempt<i32> = match 'try_185: {
                    Ok(Attempt::Done(
                        match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_185 Err(e),
                        },
                    ))
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => rt::os::interrupted::<i32>(code),
                };
                if matches!(rt::os::settle(got)?, Some(_)) {
                    break;
                }
            }
            assert!((st.value & 127) == 0 && ((st.value >> 8) & 255) == 0);
            Ok(())
        }
    });
}

/// Sleeps the calling thread about `ms` milliseconds on a private futex word, entering no scheduler.
pub(crate) fn pr2937_sleep_ms(ms: u64) {
    let w: u64 = r5_zero_buf(8);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    park_u32_timeout(unsafe { Word::at(w) }.r32(), 0, ms * 1_000_000, 0);
}

/// Waits up to `ms` milliseconds for the `u64` at `a` to reach `want`, without entering the scheduler.
pub(crate) fn pr2937_await_u64(a: u64, want: u64, ms: u64) -> bool {
    for _ in 0..ms {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        if unsafe { Word::at(a) }
            .r64()
            .load(rt::sync::Ordering::Acquire)
            == want
        {
            return true;
        }
        pr2937_sleep_ms(1);
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(a) }
        .r64()
        .load(rt::sync::Ordering::Acquire)
        == want
}

/// Waits up to three seconds until a detached carrier of `page` is parked.
pub(crate) fn pr2937_await_parked(page: Page) -> bool {
    for _ in 0u64..3000 {
        if (pool_ld(page.word(POOL_PARKED_OFF)) & 0xFFFF_FFFF_FFFF_FFFE) != 0 {
            return true;
        }
        pr2937_sleep_ms(1);
    }
    false
}

/// Regression (PR #2937 net-new P0, P0-4/P0-7, P1-2): the rescue thread. It starts before the first
/// carrier of the live root pool, parks at 0% CPU, and a bare [[pool_rescue_wake]] (what every
/// passive progress flag now raises: a consumed spawn-dirty recheck, a backoff, a wake-only abort
/// that woke nobody) turns queued work B, which no thread was woken for, into a completed job.
/// It holds no unit of the thread budget, so stopping it gives none back.
pub(crate) fn pr2937_rescue_child() -> i32 {
    if sync02_fresh_pool(2) != 2 {
        return 160;
    }
    // SAFETY: both names are for the same words, and the second record is not larger.
    let page: Page = unsafe { Page::at(pool_at(0).addr()) };
    if !pool_running() || pool_ld(page.word(POOL_WIDTH_OFF)) < 2 {
        return 0;
    }
    // While the system refuses the rescue thread no carrier starts, and a fork runs its job itself.
    if pool_rescue_budget_ok(page) {
        page.w64(POOL_RESCUE_RETRY_NS_OFF)
            .store(u64::MAX, rt::sync::Ordering::SeqCst);
        if pool_ensure_first_worker_on(page) || rt::tasks::width() != 1 {
            return 158;
        }
        let ran_by = {
            let off__ = os::on_pool();
            rt::tasks::scope(|scope_188__| {
                let t = scope_188__
                    .fork(move || -> Result<_, std::convert::Infallible> { Ok(os::pool_tid()) });
                rt::sure(t.join())
            })
        };
        if ran_by != os::pool_tid() {
            return 159;
        }
        page.w64(POOL_RESCUE_RETRY_NS_OFF)
            .store(0, rt::sync::Ordering::SeqCst);
        page.w64(POOL_SPAWN_RETRY_NS_OFF)
            .store(1, rt::sync::Ordering::SeqCst);
    }
    if !pool_ensure_first_worker_on(page) {
        return 161;
    }
    // A host budget too tight for a rescue thread above every carrier runs without one
    // ([[pool_rescue_budget_ok]]): nothing here to check.
    if !pool_rescue_budget_ok(page) {
        return 0;
    }
    if !pr2937_await_u64(page.word(POOL_RESCUE_STATE_OFF).addr(), 2, 3000) {
        return 162;
    }
    // Let every carrier park, then queue B with no wake at all.
    if !pr2937_await_parked(page) {
        return 168;
    }
    let live = r5_zero_buf(8);
    let ran = r5_zero_buf(8);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(live) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    let (code, env, pay) = os::parts(Box::leak(Box::new(move || {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        let _ = unsafe { Word::at(ran) }
            .r64()
            .fetch_add(1, rt::sync::Ordering::SeqCst);
    })));
    if !pr2937_inject_quiet(page, live, code, env, pay) {
        return 163;
    }
    let _ = std::hint::black_box::<u64>(env);
    pool_rescue_wake(page);
    if !pr2937_await_u64(ran, 1, 5000) {
        return 164;
    }
    if !pr2937_await_u64(live, 0, 5000) {
        return 165;
    }
    let used0: u64 = pool_ld(page.word(BLK_BUDGET_USED_OFF));
    pool_rescue_stop(page);
    if !pr2937_await_u64(page.word(POOL_RESCUE_STATE_OFF).addr(), 0, 3000) {
        return 166;
    }
    if pool_retired_count_on(page) != 0 || pool_ld(page.word(BLK_BUDGET_USED_OFF)) != used0 {
        return 167;
    }
    0
}

#[test]
fn pr_2937_rescue_thread_completes_unwoken_queued_work_and_takes_no_unit_of_the_budget() {
    rt::testing::check(|| {
        assert_eq!(
            (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)),
            0
        );
        {
            let pid: i32 = a17_wait_unwind_child::fork();
            assert!(pid >= 0);
            if pid == 0 {
                let _ = a17_wait_unwind_child::alarm(15);
                a17_wait_unwind_child::exit_now(pr2937_rescue_child());
            }
            let mut st = SpawnStatus { value: 0 };
            loop {
                let got: Attempt<i32> = match 'try_190: {
                    Ok(Attempt::Done(
                        match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_190 Err(e),
                        },
                    ))
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => rt::os::interrupted::<i32>(code),
                };
                if matches!(rt::os::settle(got)?, Some(_)) {
                    break;
                }
            }
            assert!((st.value & 127) == 0 && ((st.value >> 8) & 255) == 0);
            Ok(())
        }
    });
}

/// Regression (PR #2937 P1-1): width = spawned = 2 with slot 1 dead and physical slot 2 unused. A
/// last-worker replacement whose thread creation fails transiently (`EAGAIN`, injected) arms a
/// backoff and a pending replacement instead of leaving the pool permanently degraded; once the
/// deadline passes the replacement is retried, succeeds (taking over dead slot 1, round 8: no
/// widening), clears the backoff and runs queued work.
pub(crate) fn pr2937_replace_eagain_child() -> i32 {
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let page: Page = unsafe { Page::at(r5_zero_buf(POOL_PAGE_BYTES)) };
    let inj: u64 = r5_zero_buf(INJ_SLOTS << 6);
    os::root(ROOT_POOL_PAGE).store(page.addr(), rt::sync::Ordering::SeqCst);
    page.w32(POOL_STATE_OFF)
        .store(POOL_RUNNING, rt::sync::Ordering::SeqCst);
    pool_st(page.word(INJ_RING_OFF), inj);
    if !pool_init_slot_on(page, 0) {
        return 180;
    }
    pool_st(page.word(POOL_TIDS_OFF), os::pool_tid());
    let _ = pool_slot_remember(page, 0);
    page.w64(POOL_WIDTH_OFF)
        .store(2, rt::sync::Ordering::SeqCst);
    page.w64(POOL_TARGET_OFF)
        .store(2, rt::sync::Ordering::SeqCst);
    page.w64(POOL_SPAWNED_OFF)
        .store(2, rt::sync::Ordering::SeqCst);
    pool_st(page.word(POOL_DEAD_OFF), 2);
    let live = r5_zero_buf(8);
    let ran = r5_zero_buf(8);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(live) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    let (code, env, pay) = os::parts(Box::leak(Box::new(move || {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        let _ = unsafe { Word::at(ran) }
            .r64()
            .fetch_add(1, rt::sync::Ordering::SeqCst);
    })));
    if !pr2937_inject_quiet(page, live, code, env, pay) {
        return 181;
    }
    if page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire) != 2 {
        return 182;
    }
    if !pool_any_work_on(page) {
        return 198;
    }
    if pool_has_live_worker_on(page, 2) {
        return 199;
    }
    // Transient EAGAIN on the replacement past the cap.
    page.w64(POOL_FAULT_SPAWN_OFF)
        .store(1, rt::sync::Ordering::SeqCst);
    if pool_try_spawn_replacement_at(page, Env::NONE) {
        return 183;
    }
    if page
        .w64(POOL_FAULT_SPAWN_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0
    {
        return 184;
    }
    if page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire) != 2 {
        return 185;
    }
    if page.w64(POOL_WIDTH_OFF).load(rt::sync::Ordering::Acquire) != 2 {
        return 186;
    }
    if page
        .w64(POOL_REPLACE_PENDING_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 1
    {
        return 187;
    }
    if page
        .w64(POOL_SPAWN_RETRY_NS_OFF)
        .load(rt::sync::Ordering::SeqCst)
        == 0
    {
        return 188;
    }
    if page.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire) != POOL_RUNNING {
        return 189;
    }
    // Before the deadline nothing retries; the fallback wait slice is bounded, never indefinite.
    if pool_replace_due(page) {
        return 190;
    }
    if pool_retry_slice_ns_on(page) == 0 {
        return 191;
    }
    // Deadline passed: the first-worker path retries exactly that replacement.
    page.w64(POOL_SPAWN_RETRY_NS_OFF)
        .store(1, rt::sync::Ordering::SeqCst);
    if !pool_spawn_may_recover(page) {
        return 192;
    }
    if !pool_ensure_first_worker_on(page) {
        return 193;
    }
    if page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire) != 2
        || (pool_ld(page.word(POOL_DEAD_OFF)) & 2) != 0
    {
        return 194;
    }
    if page
        .w64(POOL_REPLACE_PENDING_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0
    {
        return 195;
    }
    if page
        .w64(POOL_SPAWN_RETRY_NS_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0
    {
        return 196;
    }
    if !pr2937_await_u64(ran, 1, 5000) {
        return 197;
    }
    let _ = std::hint::black_box::<u64>(env);
    0
}

#[test]
fn pr_2937_p1_1_a_transiently_failed_last_worker_replacement_backs_off_and_is_retried() {
    rt::testing::check(|| {
        assert_eq!(
            (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)),
            0
        );
        {
            let pid: i32 = a17_wait_unwind_child::fork();
            assert!(pid >= 0);
            if pid == 0 {
                let _ = a17_wait_unwind_child::alarm(15);
                a17_wait_unwind_child::exit_now(pr2937_replace_eagain_child());
            }
            let mut st = SpawnStatus { value: 0 };
            loop {
                let got: Attempt<i32> = match 'try_192: {
                    Ok(Attempt::Done(
                        match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_192 Err(e),
                        },
                    ))
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => rt::os::interrupted::<i32>(code),
                };
                if matches!(rt::os::settle(got)?, Some(_)) {
                    break;
                }
            }
            assert!((st.value & 127) == 0 && ((st.value >> 8) & 255) == 0);
            Ok(())
        }
    });
}

/// Pushes onto deque `d` (its owner's side) a stamped job counted on `live` that bumps `ctr`,
/// exactly as [[pool_fork]] does, and answers the outcome-cell word a joiner matches it by.
pub(crate) fn pr2937_push_stamped(d: Dq, live: u64, ctr: u64) -> u64 {
    let b: u64 = pool_ld(d.word(DQ_BOTTOM));
    let s: u64 = d.w64(DQ_RING).get() + ((b & RING_MASK) << 6);
    let st_a: u64 = dq_stamp_addr(d, b).addr();
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(st_a) }
        .r64()
        .store(STAMP_WRITING, rt::sync::Ordering::SeqCst);
    // SAFETY: the number is a slot of a ring.
    p3_put_job(unsafe { Slot::at(s) }, live, move || {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        let _ = unsafe { Word::at(ctr) }
            .r64()
            .fetch_add(1, rt::sync::Ordering::SeqCst);
    });
    let n: u64 = dq_next_push_seq(d);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(st_a) }
        .r64()
        .store(n, rt::sync::Ordering::Release);
    d.w64(DQ_BOTTOM).store(b + 1, rt::sync::Ordering::Release);
    // SAFETY: the number is a slot of a ring. a word of the test, or of a pool that the test made, and the test keeps it.
    dq_read_stamped(unsafe { Slot::at(s) }, unsafe { Word::at(st_a) }).2
}

/// Appends an inline job to `page`'s injector exactly as [[pool_inject_on]] lays it out, but with
/// no wake, spawn or inline fallback: the job waits until something else takes it.
pub(crate) fn pr2937_inject_quiet(page: Page, live: u64, code: u64, env: u64, pay: u64) -> bool {
    if pay > JOB_INLINE {
        return false;
    }
    mutex_lock_at(page.w32(INJ_LOCK_OFF), page.w64(INJ_OWNER_OFF));
    let mut ring: u64 = pool_ld(page.word(INJ_RING_OFF));
    if ring == 0 {
        ring = os::block_fresh(INJ_SLOTS << 6, 64);
        if ring != 0 {
            for wi in 0u64..(INJ_SLOTS << 3) {
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                pool_st(unsafe { Word::at(ring + (wi << 3)) }, 0);
            }
            pool_st(page.word(INJ_RING_OFF), ring);
        }
    }
    let t: u64 = pool_ld(page.word(INJ_TAIL_OFF));
    let ok: bool = ring != 0 && t - pool_ld(page.word(INJ_HEAD_OFF)) < INJ_SLOTS;
    if ok {
        // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
        let s: Slot = inj_slot(unsafe { Inj::at(ring) }, t);
        for i in 0u64..5 {
            pool_st(s.word(JOB_ENV + (i << 3)), 0);
        }
        if pay > 0 {
            // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
            unsafe { os::copy(s.addr(), JOB_ENV, env, 0, pay) };
        }
        pool_st(s.word(JOB_CODE), code);
        pool_st(s.word(JOB_LIVE), live);
        pool_st(s.word(JOB_PAY), job_pack_pay(pay, 0));
        page.w64(INJ_TAIL_OFF)
            .store(t + 1, rt::sync::Ordering::Release);
    }
    mutex_unlock_at(page.w32(INJ_LOCK_OFF), page.w64(INJ_OWNER_OFF));
    ok
}

/// The injector's view of a job bumping `ctr`: queues it quietly and answers its outcome-cell word.
pub(crate) fn pr2937_inject_ctr(page: Page, live: u64, ctr: u64) -> u64 {
    let (code, env, pay) = os::parts(Box::leak(Box::new(move || {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        let _ = unsafe { Word::at(ctr) }
            .r64()
            .fetch_add(1, rt::sync::Ordering::SeqCst);
    })));
    assert!(pr2937_inject_quiet(page, live, code, env, pay));
    let _ = std::hint::black_box::<u64>(env);
    if pay >= 8 {
        // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
        unsafe { Word::at(env) }.r64().get()
    } else {
        0
    }
}

pub(crate) fn pr2937_ld(a: u64) -> u64 {
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(a) }
        .r64()
        .load(rt::sync::Ordering::SeqCst)
}

/// Regression (PR #2937 P0-1): a joiner claims its exact boxed task `(live, cell)` from the
/// interior of its own deque, a peer's deque, and the injector (`top = a, b, bottom = c` while
/// joining `b`), exactly once, never running a sibling; the claim leaves a tombstone pops and
/// steals drop without running; and a stale claimer loses to a re-stamped slot (ABA-free).
pub(crate) fn pr2937_interior_claim_child() -> i32 {
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let page: Page = unsafe { Page::at(r5_zero_buf(POOL_PAGE_BYTES)) };
    let inj: u64 = r5_zero_buf(INJ_SLOTS << 6);
    pool_st(page.word(INJ_RING_OFF), inj);
    page.w32(POOL_STATE_OFF)
        .store(POOL_RUNNING, rt::sync::Ordering::SeqCst);
    pool_st(page.word(POOL_WIDTH_OFF), 3);
    pool_st(page.word(POOL_TARGET_OFF), 3);
    pool_st(page.word(POOL_SPAWNED_OFF), 3);
    for slot in 0u64..3 {
        if !pool_init_slot_on(page, slot) {
            return 200;
        }
    }
    page.w64(POOL_P_MASK_OFF)
        .store(7, rt::sync::Ordering::SeqCst);
    let d1 = page_deque_at(page, 1);
    let d2 = page_deque_at(page, 2);
    let live = r5_zero_buf(8);
    let ca = r5_zero_buf(8);
    let cb = r5_zero_buf(8);
    let cc = r5_zero_buf(8);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(live) }
        .r64()
        .store(100, rt::sync::Ordering::SeqCst);
    // 1. Own deque (slot 1 joins b between its own a and c).
    let ka = pr2937_push_stamped(d1, live, ca);
    let kb = pr2937_push_stamped(d1, live, cb);
    let kc = pr2937_push_stamped(d1, live, cc);
    if ka == 0 || kb == 0 || kc == 0 || ka == kb || kb == kc || ka == kc {
        return 201;
    }
    if pool_deques_top_hold_on(page, live, kb, 0) {
        return 202;
    }
    if !pool_deques_interior_hold_on(page, live, kb, 0) {
        return 203;
    }
    if !pool_runnable_on(page, 1, d1, live, kb, true) {
        return 204;
    }
    if !pool_help_interior_on(page, 1, d1, live, kb, false) {
        return 205;
    }
    if pr2937_ld(cb) != 1 || pr2937_ld(ca) != 0 || pr2937_ld(cc) != 0 {
        return 206;
    }
    if pool_help_interior_on(page, 1, d1, live, kb, false) {
        return 207;
    }
    if pool_deques_interior_hold_on(page, live, kb, 0) {
        return 208;
    }
    if !pool_pop_run_on(page, 1, d1, false, false) || pr2937_ld(cc) != 1 {
        return 209;
    }
    if !pool_pop_run_on(page, 1, d1, false, false) || pr2937_ld(cb) != 1 {
        return 210;
    }
    if !pool_pop_run_on(page, 1, d1, false, false) || pr2937_ld(ca) != 1 {
        return 211;
    }
    if pool_pop_run_on(page, 1, d1, false, false) {
        return 212;
    }
    for i in 0u64..3 {
        if pr2937_ld(dq_stamp_addr(d1, i).addr()) != 0 {
            return 213;
        }
    }
    // 2. Peer deque (slot 2 joins b queued on slot 1); thieves then drop b's tombstone.
    for &c in [ca, cb, cc].iter() {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(c) }
            .r64()
            .store(0, rt::sync::Ordering::SeqCst);
    }
    let pa = pr2937_push_stamped(d1, live, ca);
    let pb = pr2937_push_stamped(d1, live, cb);
    let pc = pr2937_push_stamped(d1, live, cc);
    if !pool_help_interior_on(page, 2, d2, live, pb, false) {
        return 214;
    }
    if pr2937_ld(cb) != 1 || pr2937_ld(ca) != 0 || pr2937_ld(cc) != 0 {
        return 215;
    }
    let j1: PoolJob = pool_steal_take_on(d1);
    if j1.code == 0 || j1.e0 != pa {
        return 216;
    }
    let j2: PoolJob = pool_steal_take_on(d1);
    if j2.code == 0 || j2.e0 != pc {
        return 217;
    }
    if pool_steal_take_on(d1).code != 0 {
        return 218;
    }
    if pr2937_ld(cb) != 1 {
        return 219;
    }
    // 3. Injector interior (slot 2 joins b between a and c in the injector).
    for &c in [ca, cb, cc].iter() {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(c) }
            .r64()
            .store(0, rt::sync::Ordering::SeqCst);
    }
    let _ = pr2937_inject_ctr(page, live, ca);
    let ib = pr2937_inject_ctr(page, live, cb);
    let _ = pr2937_inject_ctr(page, live, cc);
    if ib == 0 {
        return 220;
    }
    if !pool_help_on(page, 2, false, live, ib, WaitHelp::WidenWhenFull) {
        return 221;
    }
    if pr2937_ld(cb) != 1 || pr2937_ld(ca) != 0 || pr2937_ld(cc) != 0 {
        return 222;
    }
    // 4. ABA: a claimer holding a stale stamp loses once the owner re-stamped the slot.
    let b0: u64 = pool_ld(d1.word(DQ_BOTTOM));
    let _ = pr2937_push_stamped(d1, live, ca);
    let st_a: u64 = dq_stamp_addr(d1, b0).addr();
    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped, or 0, and a ring that was published is never given back. a word of the test, or of a pool that the test made, and the test keeps it.
    let (_, stale, _) = dq_read_stamped(
        Slot::within(
            unsafe { Ring::at(d1.w64(DQ_RING).get()) }.part(((b0 & RING_MASK) << 6), Slot::BYTES),
        ),
        unsafe { Word::at(st_a) },
    );
    if stale == 0 || (stale & (STAMP_CLAIMED | STAMP_WRITING)) != 0 {
        return 223;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(st_a) }
        .r64()
        .store(stale + 1000, rt::sync::Ordering::SeqCst);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if dq_claim_stamp(unsafe { Word::at(st_a) }, stale) {
        return 224;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if !dq_claim_stamp(unsafe { Word::at(st_a) }, stale + 1000)
        || dq_claim_stamp(unsafe { Word::at(st_a) }, stale + 1000)
    {
        return 225;
    }
    if !pool_pop_run_on(page, 1, d1, false, false) || pr2937_ld(ca) != 0 {
        return 226;
    }
    0
}

#[test]
fn pr_2937_p0_1_interior_claim_of_an_exact_boxed_task_across_own_deque_peer_deque_and_injector() {
    rt::testing::check(|| {
        assert_eq!(
            (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)),
            0
        );
        {
            let pid: i32 = a17_wait_unwind_child::fork();
            assert!(pid >= 0);
            if pid == 0 {
                let _ = a17_wait_unwind_child::alarm(15);
                a17_wait_unwind_child::exit_now(pr2937_interior_claim_child());
            }
            let mut st = SpawnStatus { value: 0 };
            loop {
                let got: Attempt<i32> = match 'try_200: {
                    Ok(Attempt::Done(
                        match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_200 Err(e),
                        },
                    ))
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => rt::os::interrupted::<i32>(code),
                };
                if matches!(rt::os::settle(got)?, Some(_)) {
                    break;
                }
            }
            assert!((st.value & 127) == 0 && ((st.value >> 8) & 255) == 0);
            Ok(())
        }
    });
}

/// Regression (PR #2937 P0-1): at cap 2 / target 1, slot 0 joins an outer boxed task running on
/// slot 1, which opens a nested scope with three independent CPU jobs `a, b, c` and joins `b`
/// first (its deque: `top = a, b, bottom = c`). Slot 1 claims `b` from its own deque interior, so
/// neither waiter parks forever (the alarm turns a deadlock into a failure).
pub(crate) fn pr2937_nested_interior_child() -> i32 {
    if sync02_fresh_pool(1) != 1 {
        return 230;
    }
    if !pool_running() || pool_ld(pool_at(POOL_WIDTH_OFF)) < 2 {
        return 0;
    }
    // SAFETY: both names are for the same words, and the second record is not larger.
    let page: Page = unsafe { Page::at(pool_at(0).addr()) };
    page.w64(POOL_WIDTH_OFF)
        .store(2, rt::sync::Ordering::SeqCst);
    page.w64(POOL_BASE_CAP_OFF)
        .store(2, rt::sync::Ordering::SeqCst);
    page.w64(POOL_TARGET_OFF)
        .store(1, rt::sync::Ordering::SeqCst);
    page.w64(POOL_BASE_TARGET_OFF)
        .store(1, rt::sync::Ordering::SeqCst);
    if !pool_ensure_first_worker_on(page) {
        return 231;
    }
    let started = r5_zero_buf(8);
    let total = {
        let off__ = os::on_pool();
        rt::tasks::scope(|scope_201__| {
            let outer = scope_201__.fork(move || -> Result<_, std::convert::Infallible> {
                Ok(pr2937_nested_abc(started))
            });
            let _ = pool_p_release_on(page, 0);
            let t0 = os::monotonic_ns();
            while pr2937_ld(started) == 0 && sub_sat_u64(os::monotonic_ns(), t0) < 5_000_000_000 {
                os::yield_now();
            }
            rt::sure(outer.join())
        })
    };
    if total != 123 {
        return 232;
    }
    0
}

/// The outer task of [[pr2937_nested_interior_child]]: flags `started`, then forks `a, b, c` in
/// a nested scope and joins `b` first. `123` when all three ran exactly once.
pub(crate) fn pr2937_nested_abc(started: u64) -> u64 {
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(started) }
        .r64()
        .store(1, rt::sync::Ordering::Release);
    rt::tasks::scope(|scope_203__| {
        let a = scope_203__.fork(move || -> Result<_, std::convert::Infallible> {
            nap_ms(1);
            Ok(1u64)
        });
        let b = scope_203__.fork(move || -> Result<_, std::convert::Infallible> { Ok(2u64) });
        let c = scope_203__.fork(move || -> Result<_, std::convert::Infallible> { Ok(3u64) });
        let bv = rt::sure(b.join());
        let av = rt::sure(a.join());
        let cv = rt::sure(c.join());
        av * 100 + bv * 10 + cv
    })
}

#[test]
fn pr_2937_p0_1_nested_a_b_c_joining_b_first_never_deadlocks_at_cap_2() {
    rt::testing::check(|| {
        assert_eq!(
            (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)),
            0
        );
        {
            let pid: i32 = a17_wait_unwind_child::fork();
            assert!(pid >= 0);
            if pid == 0 {
                let _ = a17_wait_unwind_child::alarm(15);
                a17_wait_unwind_child::exit_now(pr2937_nested_interior_child());
            }
            let mut st = SpawnStatus { value: 0 };
            loop {
                let got: Attempt<i32> = match 'try_205: {
                    Ok(Attempt::Done(
                        match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_205 Err(e),
                        },
                    ))
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => rt::os::interrupted::<i32>(code),
                };
                if matches!(rt::os::settle(got)?, Some(_)) {
                    break;
                }
            }
            assert!((st.value & 127) == 0 && ((st.value >> 8) & 255) == 0);
            Ok(())
        }
    });
}

/// A synthetic running page with `width` initialized slots and an injector ring.
pub(crate) fn pr2937_r4_page(width: u64) -> u64 {
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let page: Page = unsafe { Page::at(r5_zero_buf(POOL_PAGE_BYTES)) };
    let inj: u64 = r5_zero_buf(INJ_SLOTS << 6);
    pool_st(page.word(INJ_RING_OFF), inj);
    page.w32(POOL_STATE_OFF)
        .store(POOL_RUNNING, rt::sync::Ordering::SeqCst);
    pool_st(page.word(POOL_WIDTH_OFF), width);
    pool_st(page.word(POOL_TARGET_OFF), width);
    pool_st(page.word(POOL_SPAWNED_OFF), width);
    for slot in 0..width {
        if !pool_init_slot_on(page, slot) {
            r5_child_exit(299);
        }
    }
    page.addr()
}

/// Regression (PR #2937 round 4 P1-4): width = spawned = 2, budget 2, slot 1 dead with work queued.
/// A last-worker replacement refused for want of a budget unit (still charged to the aborted
/// worker until its join) stays pending behind a backoff; the release that frees the unit makes it
/// due at once, and the next first-worker check makes it (taking over dead slot 1) and runs the job.
pub(crate) fn pr2937_r4_replace_budget_child() -> i32 {
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let page: Page = unsafe { Page::at(r5_zero_buf(POOL_PAGE_BYTES)) };
    let inj: u64 = r5_zero_buf(INJ_SLOTS << 6);
    os::root(ROOT_POOL_PAGE).store(page.addr(), rt::sync::Ordering::SeqCst);
    page.w32(POOL_STATE_OFF)
        .store(POOL_RUNNING, rt::sync::Ordering::SeqCst);
    pool_st(page.word(INJ_RING_OFF), inj);
    if !pool_init_slot_on(page, 0) {
        return 380;
    }
    pool_st(page.word(POOL_TIDS_OFF), os::pool_tid());
    let _ = pool_slot_remember(page, 0);
    page.w64(POOL_WIDTH_OFF)
        .store(2, rt::sync::Ordering::SeqCst);
    page.w64(POOL_TARGET_OFF)
        .store(2, rt::sync::Ordering::SeqCst);
    page.w64(POOL_SPAWNED_OFF)
        .store(2, rt::sync::Ordering::SeqCst);
    pool_st(page.word(POOL_DEAD_OFF), 2);
    page.w64(BLK_BUDGET_OFF)
        .store(2, rt::sync::Ordering::SeqCst);
    page.w64(BLK_BUDGET_USED_OFF)
        .store(1, rt::sync::Ordering::SeqCst);
    let live = r5_zero_buf(8);
    let ran = r5_zero_buf(8);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(live) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    let (code, env, pay) = os::parts(Box::leak(Box::new(move || {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        let _ = unsafe { Word::at(ran) }
            .r64()
            .fetch_add(1, rt::sync::Ordering::SeqCst);
    })));
    if !pr2937_inject_quiet(page, live, code, env, pay) {
        return 381;
    }
    if pool_try_spawn_replacement_at(page, Env::NONE) {
        return 382;
    }
    if pr2937_ld(page.word(POOL_REPLACE_PENDING_OFF).addr()) != 1
        || pr2937_ld(page.word(POOL_SPAWN_RETRY_NS_OFF).addr()) == 0
    {
        return 383;
    }
    if pr2937_ld(page.word(POOL_SPAWNED_OFF).addr()) != 2 {
        return 384;
    }
    // The aborted worker is reaped: its unit comes back and the replacement is due at once.
    pool_budget_release(page, 1);
    if !pool_replace_due(page) {
        return 385;
    }
    if !pool_ensure_first_worker_on(page) {
        return 386;
    }
    if pr2937_ld(page.word(POOL_SPAWNED_OFF).addr()) != 2
        || (pr2937_ld(page.word(POOL_DEAD_OFF).addr()) & 2) != 0
    {
        return 387;
    }
    if pr2937_ld(page.word(POOL_REPLACE_PENDING_OFF).addr()) != 0 {
        return 389;
    }
    if !pr2937_await_u64(ran, 1, 5000) {
        return 388;
    }
    let _ = std::hint::black_box::<u64>(env);
    0
}

#[test]
fn pr_2937_round_4_p1_4_a_replacement_refused_for_budget_is_retried_once_the_unit_comes_back() {
    rt::testing::check(|| {
        assert_eq!(
            (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)),
            0
        );
        {
            let pid: i32 = a17_wait_unwind_child::fork();
            assert!(pid >= 0);
            if pid == 0 {
                let _ = a17_wait_unwind_child::alarm(15);
                a17_wait_unwind_child::exit_now(pr2937_r4_replace_budget_child());
            }
            let mut st = SpawnStatus { value: 0 };
            loop {
                let got: Attempt<i32> = match 'try_208: {
                    Ok(Attempt::Done(
                        match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_208 Err(e),
                        },
                    ))
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => rt::os::interrupted::<i32>(code),
                };
                if matches!(rt::os::settle(got)?, Some(_)) {
                    break;
                }
            }
            assert!((st.value & 127) == 0 && ((st.value >> 8) & 255) == 0);
            Ok(())
        }
    });
}

/// Regression (PR #2937 round 4 P0-3, P0-6) on a live pool. P0-3: the rescue thread parks, a
/// spawn-retry deadline is armed, then work is queued with no wake at all; the rescue thread,
/// sleeping only until that deadline, still hands it to a carrier. P0-6: a reservation on a full
/// budget takes over a retired thread's unit with `BLK_BUDGET_USED_OFF` unchanged throughout.
pub(crate) fn pr2937_r4_rescue_child() -> i32 {
    if sync02_fresh_pool(2) != 2 {
        return 390;
    }
    // SAFETY: both names are for the same words, and the second record is not larger.
    let page: Page = unsafe { Page::at(pool_at(0).addr()) };
    if !pool_running() || pool_ld(page.word(POOL_WIDTH_OFF)) < 2 {
        return 0;
    }
    if !pool_ensure_first_worker_on(page) {
        return 391;
    }
    // A host budget too tight for a rescue thread above every carrier runs without one
    // ([[pool_rescue_budget_ok]]): nothing here to check.
    if !pool_rescue_budget_ok(page) {
        return 0;
    }
    if !pr2937_await_u64(page.word(POOL_RESCUE_STATE_OFF).addr(), 2, 3000) {
        return 392;
    }
    if !pr2937_await_parked(page) {
        return 402;
    }
    // Arm a 400 ms deadline (the arm itself asks for a pass, after which the rescue thread
    // re-parks until the deadline), then queue B unwoken well before it.
    page.w64(POOL_SPAWN_BACKOFF_OFF)
        .store(200_000_000, rt::sync::Ordering::SeqCst);
    mutex_lock_at(
        page.w32(POOL_SPAWN_LOCK_OFF),
        page.w64(POOL_SPAWN_OWNER_OFF),
    );
    pool_spawn_backoff_arm_locked(page);
    mutex_unlock_at(
        page.w32(POOL_SPAWN_LOCK_OFF),
        page.w64(POOL_SPAWN_OWNER_OFF),
    );
    pr2937_sleep_ms(50);
    let live = r5_zero_buf(8);
    let ran = r5_zero_buf(8);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(live) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    let (code, env, pay) = os::parts(Box::leak(Box::new(move || {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        let _ = unsafe { Word::at(ran) }
            .r64()
            .fetch_add(1, rt::sync::Ordering::SeqCst);
    })));
    if !pr2937_inject_quiet(page, live, code, env, pay) {
        return 393;
    }
    let _ = std::hint::black_box::<u64>(env);
    if !pr2937_await_u64(ran, 1, 5000) {
        return 394;
    }
    if !pr2937_await_u64(live, 0, 5000) {
        return 395;
    }
    // P0-6: with the rescue thread stopped, narrow the pool so that its carrier retires (it hands its
    // handle to the retired ring), fill the budget, and reserve: the retired unit transfers, with no dip
    // in the used count.
    pool_rescue_stop(page);
    if !pr2937_await_u64(page.word(POOL_RESCUE_STATE_OFF).addr(), 0, 3000) {
        return 396;
    }
    page.w64(POOL_WIDTH_OFF)
        .store(1, rt::sync::Ordering::SeqCst);
    // Woken again every round: the carrier may have read the old width and park only after a wake.
    for _ in 0u64..300 {
        let _ = unwind_wake_all_any(page, 2, POOL_MAX_SLOTS);
        if pr2937_await_u64(page.word(POOL_RETIRED_COUNT_OFF).addr(), 1, 10) {
            break;
        }
    }
    if pr2937_ld(page.word(POOL_RETIRED_COUNT_OFF).addr()) != 1 {
        return 397;
    }
    let used0: u64 = pr2937_ld(page.word(BLK_BUDGET_USED_OFF).addr());
    page.w64(BLK_BUDGET_OFF)
        .store(used0 + 1, rt::sync::Ordering::SeqCst);
    if !shared_budget_try_reserve(page) {
        return 398;
    }
    if pr2937_ld(page.word(BLK_BUDGET_USED_OFF).addr()) != used0 || pool_retired_count_on(page) != 0
    {
        return 399;
    }
    if shared_budget_try_reserve(page) {
        return 400;
    }
    pool_budget_release(page, 1);
    if pr2937_ld(page.word(BLK_BUDGET_USED_OFF).addr()) != used0 - 1 {
        return 401;
    }
    0
}

#[test]
fn pr_2937_round_4_p0_3_p0_6_rescue_keeps_an_armed_deadline_for_unwoken_work_reaping_transfers_units()
 {
    rt::testing::check(|| {
        assert_eq!(
            (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)),
            0
        );
        {
            let pid: i32 = a17_wait_unwind_child::fork();
            assert!(pid >= 0);
            if pid == 0 {
                let _ = a17_wait_unwind_child::alarm(15);
                a17_wait_unwind_child::exit_now(pr2937_r4_rescue_child());
            }
            let mut st = SpawnStatus { value: 0 };
            loop {
                let got: Attempt<i32> = match 'try_211: {
                    Ok(Attempt::Done(
                        match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_211 Err(e),
                        },
                    ))
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => rt::os::interrupted::<i32>(code),
                };
                if matches!(rt::os::settle(got)?, Some(_)) {
                    break;
                }
            }
            assert!((st.value & 127) == 0 && ((st.value >> 8) & 255) == 0);
            Ok(())
        }
    });
}

#[test]
fn pr_2937_round_4_p1_2_competing_cgroup_mounts_take_the_smallest_finite_limit_unresolved_paths_fall_back()
 {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        {
            rt::fs_ops::ensure_parent("/tmp/blood-rt-cgroup-r4/leafmnt/pids.max")?;
            rt::fs_ops::write_atomic("/tmp/blood-rt-cgroup-r4/leafmnt/pids.max", b"max\n")?;
            rt::fs_ops::ensure_parent("/tmp/blood-rt-cgroup-r4/rootmnt/team/leaf/pids.max")?;
            rt::fs_ops::write_atomic(
                "/tmp/blood-rt-cgroup-r4/rootmnt/team/leaf/pids.max",
                b"max\n",
            )?;
            rt::fs_ops::write_atomic("/tmp/blood-rt-cgroup-r4/rootmnt/team/pids.max", b"12\n")?;
        }
        // The unlimited subtree mount comes first; the full hierarchy (finite at /team) second.
        let mi: &[u8] = b"30 25 0:26 /team/leaf /tmp/blood-rt-cgroup-r4/leafmnt rw - cgroup2 cgroup2 rw\n31 25 0:26 / /tmp/blood-rt-cgroup-r4/rootmnt rw - cgroup2 cgroup2 rw\n";
        {
            {
                assert_eq!(cgroup_pids_for(mi, 2, b"/team/leaf"), 12);
                assert_eq!(
                    cgroup_member_limit(CG_OK, mi, b"0::/team/../leaf"),
                    CGROUP_PIDS_FALLBACK
                );
                assert_eq!(cgroup_member_limit(CG_OK, mi, b"2:memory:/a/../b"), 0);
                assert_eq!(
                    cgroup_member_limit(CG_ERROR, mi, b"0::/team/leaf"),
                    CGROUP_PIDS_FALLBACK
                );
                Ok(())
            }
        }
    });
}

/// Regression (PR #2937 rounds 6 and 7), on a live pool at OS-thread budgets 2 and 3 with one
/// carrier primed and idle: no rescue thread takes a unit a carrier needs; at budget 3 the remaining
/// unit runs a blocking job on its own thread while its producer waits for it; at budget 2 the fork
/// is refused with `.Overloaded` and its producer runs it inline instead of queueing it behind a
/// unit nobody gives back. A nested fork from the sole blocking worker whose job then waits on its
/// child is refused too and runs inline, never queued behind its own producer.
pub(crate) fn pr2937_r6_budget_child(budget: u64) -> i32 {
    if sync02_fixed_pool(budget) != budget {
        return 600;
    }
    // SAFETY: both names are for the same words, and the second record is not larger.
    let page: Page = unsafe { Page::at(pool_at(0).addr()) };
    if !pool_running() || pool_ld(page.word(POOL_WIDTH_OFF)) != budget {
        return 0;
    }
    page.w64(BLK_BUDGET_OFF)
        .store(budget, rt::sync::Ordering::SeqCst);
    if pool_rescue_budget_ok(page) {
        return 601;
    }
    if !pool_ensure_first_worker_on(page) {
        return 602;
    }
    for _ in 0u64..3000 {
        if (pool_ld(page.word(POOL_PARKED_OFF)) & 2) != 0 {
            break;
        }
        pr2937_sleep_ms(1);
    }
    if pr2937_ld(page.word(POOL_RESCUE_STATE_OFF).addr()) != 0
        || pr2937_ld(page.word(BLK_BUDGET_USED_OFF).addr()) != 1
    {
        return 603;
    }
    let live = r5_zero_buf(8);
    let ran = r5_zero_buf(8);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(live) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    let (code, env, pay) = os::parts(Box::leak(Box::new(move || {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        let _ = unsafe { Word::at(ran) }
            .r64()
            .fetch_add(1, rt::sync::Ordering::SeqCst);
    })));
    let forked = blocking_fork(live, code, env, pay);
    if budget >= 3 {
        if !matches!(forked, Ok(_)) {
            return 604;
        }
        // The producer waits for its child, which runs on the blocking worker the unit started.
        if !pr2937_await_u64(ran, 1, 5000) || !pr2937_await_u64(live, 0, 5000) {
            return 605;
        }
        if pr2937_ld(page.word(BLK_TOTAL_OFF).addr()) != 1 {
            return 606;
        }
    } else {
        if !matches!(forked, Err(BlockingForkError::Overloaded)) {
            return 607;
        }
        if pr2937_ld(ran) != 0
            || pr2937_ld(live) != 1
            || pr2937_ld(page.word(BLK_QUEUED_OFF).addr()) != 0
        {
            return 608;
        }
        if !blocking_run_inline(live, code, env, pay) {
            return 609;
        }
        if pr2937_ld(ran) != 1 || (pr2937_ld(live) & LIVE_COUNT) != 0 {
            return 610;
        }
    }
    let _ = std::hint::black_box::<u64>(env);
    // Nested: blocking job A forks B, then waits for B's signal (a channel receive) before
    // returning. At budget 3 A runs on the only blocking worker, so B finds no idle worker and no
    // unit: refused, it runs inline on A instead of queueing behind A forever. At budget 2 A itself
    // is refused and runs on its producer, and so does B.
    let la = r5_zero_buf(8);
    let lb = r5_zero_buf(8);
    let sent = r5_zero_buf(8);
    let got = r5_zero_buf(8);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(la) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(lb) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    let (bc, be, bp) = os::parts(Box::leak(Box::new(move || {
        unsafe { Word::at(sent) }
            .r64()
            .store(1, rt::sync::Ordering::SeqCst)
    })));
    let (ac, ae, ap) = os::parts(Box::leak(Box::new(move || {
        let fb = blocking_fork(lb, bc, be, bp);
        let inline_b: bool = matches!(fb, Err(BlockingForkError::Overloaded));
        if inline_b {
            let _ = blocking_run_inline(lb, bc, be, bp);
        }
        if pr2937_await_u64(sent, 1, 3000) {
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            unsafe { Word::at(got) }
                .r64()
                .store(if inline_b { 2 } else { 1 }, rt::sync::Ordering::SeqCst);
        }
    })));
    // At budget 3 the worker that ran the first job parks idle, so A is handed to it.
    if budget >= 3 && !pr2937_await_u64(page.word(BLK_IDLE_OFF).addr(), 1, 5000) {
        return 617;
    }
    let fa = blocking_fork(la, ac, ae, ap);
    if matches!(fa, Err(BlockingForkError::Overloaded)) {
        if budget >= 3 {
            return 611;
        }
        if !blocking_run_inline(la, ac, ae, ap) {
            return 612;
        }
    } else if !matches!(fa, Ok(_)) {
        return 613;
    }
    if !pr2937_await_u64(got, 2, 5000) {
        return 614;
    }
    if (pr2937_ld(la) & LIVE_COUNT) != 0 && !pr2937_await_u64(la, 0, 5000) {
        return 615;
    }
    if (pr2937_ld(lb) & LIVE_COUNT) != 0 || pr2937_ld(page.word(BLK_QUEUED_OFF).addr()) != 0 {
        return 616;
    }
    let _ = std::hint::black_box::<u64>(ae);
    let _ = std::hint::black_box::<u64>(be);
    0
}

#[test]
fn pr_2937_round_6_at_budgets_2_and_3_a_blocking_fork_always_has_an_executor() {
    rt::testing::check(|| {
        assert_eq!(
            (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)),
            0
        );
        for budget in 2u64..4 {
            {
                let pid: i32 = a17_wait_unwind_child::fork();
                assert!(pid >= 0);
                if pid == 0 {
                    let _ = a17_wait_unwind_child::alarm(15);
                    a17_wait_unwind_child::exit_now(pr2937_r6_budget_child(budget));
                }
                let mut st = SpawnStatus { value: 0 };
                loop {
                    let got: Attempt<i32> = match 'try_215: {
                        Ok(Attempt::Done(
                            match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                                Ok(v) => v,
                                Err(e) => break 'try_215 Err(e),
                            },
                        ))
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => rt::os::interrupted::<i32>(code),
                    };
                    if matches!(rt::os::settle(got)?, Some(_)) {
                        break;
                    }
                }
                assert!((st.value & 127) == 0 && ((st.value >> 8) & 255) == 0);
            }
        }
        Ok(())
    });
}

/// Whether `page`'s blocking lock is free.
pub(crate) fn rtb8_lock_free(page: Page) -> bool {
    page.w32(BLK_LOCK_OFF).load(rt::sync::Ordering::SeqCst) == 0
}

/// Regression (PR #2937 round 9 P0-3/P0-4): a dead slot taken over below the spawned count keeps the
/// booting mark its creator set and its carrier cleared (publication never sets it again); and with
/// every slot published, slot 2's carrier dead and the rescue thread asleep with no deadline, queued
/// work wakes the rescue thread, whose pass takes the dead slot over so its new carrier runs the job.
pub(crate) fn pr2937_r9_dead_slot_child() -> i32 {
    let q: u64 = pr2937_r4_page(4);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    mutex_lock_at(
        unsafe { Word::at(q + POOL_SPAWN_LOCK_OFF) }.r32(),
        unsafe { Word::at(q + POOL_SPAWN_OWNER_OFF) }.r64(),
    );
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    pool_st(unsafe { Word::at(q + POOL_BOOTING_OFF) }, 0);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    pool_publish_slot_on(unsafe { Page::at(q) }, 2);
    let boot_hole: u64 = pr2937_ld(q + POOL_BOOTING_OFF);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    pool_publish_slot_on(unsafe { Page::at(q) }, 4);
    let boot_fresh: u64 = pr2937_ld(q + POOL_BOOTING_OFF);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    mutex_unlock_at(
        unsafe { Word::at(q + POOL_SPAWN_LOCK_OFF) }.r32(),
        unsafe { Word::at(q + POOL_SPAWN_OWNER_OFF) }.r64(),
    );
    if boot_hole != 0 || boot_fresh != 16 || pr2937_ld(q + POOL_SPAWNED_OFF) != 5 {
        return 800;
    }
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let page: Page = unsafe { Page::at(pr2937_r4_page(4)) };
    os::root(ROOT_POOL_PAGE).store(page.addr(), rt::sync::Ordering::SeqCst);
    page.w64(POOL_RESCUE_STATE_OFF)
        .store(2, rt::sync::Ordering::SeqCst);
    pool_st(page_deque_at(page, 1).word(DQ_BUSY), DQ_RUNNING);
    pool_st(page_deque_at(page, 3).word(DQ_BUSY), DQ_RUNNING);
    let l2 = r5_zero_buf(8);
    let c2 = r5_zero_buf(8);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(l2) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    let _ = pr2937_push_stamped(page_deque_at(page, 2), l2, c2);
    // Every slot healthy and no deadline armed: nothing to ask of the rescue thread.
    let g0: u32 = page
        .w32(POOL_RESCUE_GEN_OFF)
        .load(rt::sync::Ordering::SeqCst);
    pool_wake_or_spawn_on(page, JOB_ROOT_SLOT0_TAG, true);
    if page
        .w32(POOL_RESCUE_NEEDED_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0
    {
        return 801;
    }
    if page
        .w32(POOL_RESCUE_GEN_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != g0
    {
        return 802;
    }
    // Slot 2's carrier died (reaped while idle): the same handoff now asks for a pass.
    page.w64(POOL_DEAD_OFF).store(4, rt::sync::Ordering::SeqCst);
    os::fence(rt::sync::Ordering::SeqCst);
    pool_wake_or_spawn_on(page, JOB_ROOT_SLOT0_TAG, true);
    if page
        .w32(POOL_RESCUE_NEEDED_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 1
    {
        return 803;
    }
    if page
        .w32(POOL_RESCUE_GEN_OFF)
        .load(rt::sync::Ordering::SeqCst)
        == g0
    {
        return 804;
    }
    pool_rescue_pass(page);
    if !pr2937_await_u64(c2, 1, 5000) || !pr2937_await_u64(l2, 0, 5000) {
        return 805;
    }
    if (pr2937_ld(page.word(POOL_DEAD_OFF).addr()) & 4) != 0
        || pr2937_ld(page.word(POOL_SPAWNED_OFF).addr()) != 4
    {
        return 806;
    }
    for _ in 0u64..5000 {
        if (pr2937_ld(page.word(POOL_BOOTING_OFF).addr()) & 4) == 0 {
            break;
        }
        pr2937_sleep_ms(1);
    }
    if (pr2937_ld(page.word(POOL_BOOTING_OFF).addr()) & 4) != 0 {
        return 807;
    }
    0
}

/// Regression (PR #2937 round 9 P0-5), on a page whose compute pool never started: a job queues at
/// the cap behind a worker still starting, and its producer waits on a channel for it before that
/// worker dies and arms the retry. The wait is sliced from the start, and the producer's own
/// handoff starts the retried worker while the only other worker stays busy.
pub(crate) fn pr2937_r9_starting_worker_child() -> i32 {
    os::root(ROOT_POOL_PAGE).store(0, rt::sync::Ordering::SeqCst);
    let page: Page = pool_page();
    if page.is_none() || pool_state() != POOL_IDLE {
        return 820;
    }
    page.w64(BLK_BUDGET_OFF)
        .store(8, rt::sync::Ordering::SeqCst);
    pool_st(page.word(BLK_CAP_OFF), 2);
    let lh = r5_zero_buf(8);
    let lj = r5_zero_buf(8);
    let started = r5_zero_buf(8);
    let parked = r5_zero_buf(8);
    let late = r5_zero_buf(8);
    let word = r5_zero_buf(8);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(lh) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(lj) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    // On the one real worker: once the producer waits, the starting worker dies before taking its
    // job; this one stays busy until the producer has heard from that job.
    let (hc, he, hp) = os::parts(Box::leak(Box::new(move || {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(started) }
            .r64()
            .store(1, rt::sync::Ordering::SeqCst);
        let _ = pr2937_await_u64(parked, 1, 5000);
        pr2937_sleep_ms(30);
        pool_lock_no_hint(page.word(BLK_LOCK_OFF), page.word(BLK_OWNER_OFF));
        pool_st(
            page.word(BLK_TOTAL_OFF),
            sub_sat_u64(pool_ld(page.word(BLK_TOTAL_OFF)), 1),
        );
        blocking_spawn_fail_arm_locked(page);
        mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
        if !pr2937_await_u64(word, 1, 5000) {
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            unsafe { Word::at(late) }
                .r64()
                .store(1, rt::sync::Ordering::SeqCst);
        }
    })));
    if !matches!(blocking_fork(lh, hc, he, hp), Ok(_)) {
        return 821;
    }
    if !pr2937_await_u64(started, 1, 5000) {
        return 822;
    }
    pool_lock_no_hint(page.word(BLK_LOCK_OFF), page.word(BLK_OWNER_OFF));
    pool_st(
        page.word(BLK_TOTAL_OFF),
        pool_ld(page.word(BLK_TOTAL_OFF)) + 1,
    );
    mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
    let (jc, je, jp) = os::parts(Box::leak(Box::new(move || {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(word) }
            .r32()
            .store(1, rt::sync::Ordering::SeqCst);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        os::wake_all(unsafe { Word::at(word) }.r32());
    })));
    if !matches!(blocking_fork(lj, jc, je, jp), Ok(_)) {
        return 823;
    }
    if pr2937_ld(page.word(BLK_QUEUED_OFF).addr()) != 1
        || pr2937_ld(page.word(BLK_SPAWN_DEFERRED_OFF).addr()) != 0
    {
        return 824;
    }
    if pool_host_wait_slice_ns() != POOL_SPAWN_BACKOFF_MIN_NS {
        return 825;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(parked) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    park_point(t::word::<u32>(word), 0, None, 0);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if unsafe { Word::at(word) }
        .r32()
        .load(rt::sync::Ordering::SeqCst)
        != 1
        || pr2937_ld(late) != 0
    {
        return 826;
    }
    if !pr2937_await_u64(lj, 0, 5000) || !pr2937_await_u64(lh, 0, 5000) {
        return 827;
    }
    if pool_state() != POOL_IDLE {
        return 828;
    }
    // An idle blocking pool slices nothing.
    if !pr2937_await_u64(
        page.word(BLK_IDLE_OFF).addr(),
        pr2937_ld(page.word(BLK_TOTAL_OFF).addr()),
        5000,
    ) {
        return 829;
    }
    if pool_host_wait_slice_ns() != 0 {
        return 830;
    }
    let _ = std::hint::black_box::<u64>(he);
    let _ = std::hint::black_box::<u64>(je);
    0
}

#[test]
fn pr_2937_round_9_recycled_slot_booting_dead_slot_rescue_wake_starting_worker_slices() {
    rt::testing::check(|| {
        assert_eq!(
            (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)),
            0
        );
        for mode in 0u64..2 {
            {
                let pid: i32 = a17_wait_unwind_child::fork();
                assert!(pid >= 0);
                if pid == 0 {
                    let _ = a17_wait_unwind_child::alarm(15);
                    let code: i32 = if mode == 0 {
                        pr2937_r9_dead_slot_child()
                    } else {
                        pr2937_r9_starting_worker_child()
                    };
                    a17_wait_unwind_child::exit_now(code);
                }
                let mut st = SpawnStatus { value: 0 };
                loop {
                    let got: Attempt<i32> = match 'try_219: {
                        Ok(Attempt::Done(
                            match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                                Ok(v) => v,
                                Err(e) => break 'try_219 Err(e),
                            },
                        ))
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => rt::os::interrupted::<i32>(code),
                    };
                    if matches!(rt::os::settle(got)?, Some(_)) {
                        break;
                    }
                }
                assert!((st.value & 127) == 0 && ((st.value >> 8) & 255) == 0);
            }
        }
        Ok(())
    });
}

/// Regression (PR #2937 round 10 P0-1): a dead slot a replacement took over below the spawned count
/// and charged, left behind by a trap that unwound past the failure cleanup (a guarded `rt_free`
/// after a failed create), is given back by the trap firewall: dead again, not booting, its budget
/// unit released exactly once and the replacement kept pending. One whose thread exists is its own.
pub(crate) fn pr2937_r10_hole_rollback_child() -> i32 {
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let page: Page = unsafe { Page::at(pr2937_r4_page(4)) };
    os::root(ROOT_POOL_PAGE).store(page.addr(), rt::sync::Ordering::SeqCst);
    page.w64(BLK_BUDGET_OFF)
        .store(8, rt::sync::Ordering::SeqCst);
    // Slot 2 as the replacement left it just before creating its thread.
    if !pool_budget_try_reserve_slot(page, 2)
        || pr2937_ld(page.word(BLK_BUDGET_USED_OFF).addr()) != 1
    {
        return 900;
    }
    pool_st(page.word(POOL_BOOTING_OFF), 4);
    pool_st(page.word(POOL_DEAD_OFF), 0);
    let rb: u64 = r5_zero_buf(64);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(rb + 8) }.r64().set(
        page_deque_at(page, 2)
            .w64(DQ_GEN)
            .load(rt::sync::Ordering::Acquire),
    );
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(rb + 16) }.r64().set(2);
    // Its thread exists: the slot stays the thread's.
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(rb) }.r64().set(1);
    // SAFETY: the caller keeps the record in its frame until this returns, or gives 0.
    pool_rollback_hole_body(page, unsafe { Env::at(rb) });
    if (pr2937_ld(page.word(POOL_BOOTING_OFF).addr()) & 4) == 0
        || (pr2937_ld(page.word(POOL_DEAD_OFF).addr()) & 4) != 0
    {
        return 901;
    }
    if (pr2937_ld(page.word(POOL_BUDGET_HELD_OFF).addr()) & 4) == 0
        || pr2937_ld(page.word(BLK_BUDGET_USED_OFF).addr()) != 1
    {
        return 902;
    }
    // No thread took it: given back.
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(rb) }.r64().set(0);
    // SAFETY: the caller keeps the record in its frame until this returns, or gives 0.
    pool_rollback_hole_body(page, unsafe { Env::at(rb) });
    if (pr2937_ld(page.word(POOL_BOOTING_OFF).addr()) & 4) != 0
        || (pr2937_ld(page.word(POOL_DEAD_OFF).addr()) & 4) == 0
    {
        return 903;
    }
    if (pr2937_ld(page.word(POOL_BUDGET_HELD_OFF).addr()) & 4) != 0
        || pr2937_ld(page.word(BLK_BUDGET_USED_OFF).addr()) != 0
    {
        return 904;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if pr2937_ld(page.word(POOL_REPLACE_PENDING_OFF).addr()) != 1
        || unsafe { Word::at(rb + 16) }.r64().get() != 0
    {
        return 905;
    }
    if page
        .w32(POOL_SPAWN_LOCK_OFF)
        .load(rt::sync::Ordering::SeqCst)
        != 0
    {
        return 906;
    }
    // Already given back (by the failure cleanup, say): nothing is released twice.
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(rb + 16) }.r64().set(2);
    // SAFETY: the caller keeps the record in its frame until this returns, or gives 0.
    pool_rollback_hole_body(page, unsafe { Env::at(rb) });
    if pr2937_ld(page.word(BLK_BUDGET_USED_OFF).addr()) != 0
        || (pr2937_ld(page.word(POOL_DEAD_OFF).addr()) & 4) == 0
    {
        return 907;
    }
    0
}

/// Regression (PR #2937 round 10 P0-2), synthetic, with no other worker busy at any point: a
/// blocking-only wait reads the blocking counts as one snapshot under the blocking lock. It is
/// sliced while a fork is between admission and queueing, while a worker is busy with nothing
/// queued, while the last starting worker still counts with its job queued, while that worker's
/// retirement and the retry it arms are in flight (the lock held), once the retry is armed, and
/// while an idle worker is woken for a queued job; never on an idle pool, nor for a queued job with
/// no worker and none owed.
pub(crate) fn pr2937_r10_blocking_slice_child() -> i32 {
    let bp: u64 = r5_zero_buf(POOL_PAGE_BYTES);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_wait_slice_ns_on(unsafe { Page::at(bp) }) != 0 {
        return 910;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    pool_st(unsafe { Word::at(bp + BLK_RESERVED_OFF) }, 1);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_wait_slice_ns_on(unsafe { Page::at(bp) }) != POOL_SPAWN_BACKOFF_MIN_NS {
        return 911;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    pool_st(unsafe { Word::at(bp + BLK_RESERVED_OFF) }, 0);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    pool_st(unsafe { Word::at(bp + BLK_TOTAL_OFF) }, 1);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_wait_slice_ns_on(unsafe { Page::at(bp) }) != POOL_SPAWN_BACKOFF_MIN_NS {
        return 912;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    pool_st(unsafe { Word::at(bp + BLK_QUEUED_OFF) }, 1);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_wait_slice_ns_on(unsafe { Page::at(bp) }) != POOL_SPAWN_BACKOFF_MIN_NS {
        return 913;
    }
    // The last worker retires before it arms the retry for the job still queued.
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    pool_lock_no_hint(unsafe { Word::at(bp + BLK_LOCK_OFF) }, unsafe {
        Word::at(bp + BLK_OWNER_OFF)
    });
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    pool_st(unsafe { Word::at(bp + BLK_TOTAL_OFF) }, 0);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_wait_slice_ns_on(unsafe { Page::at(bp) }) != POOL_SPAWN_BACKOFF_MIN_NS {
        return 914;
    }
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    blocking_spawn_fail_arm_locked(unsafe { Page::at(bp) });
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    mutex_unlock_at(
        unsafe { Word::at(bp + BLK_LOCK_OFF) }.r32(),
        unsafe { Word::at(bp + BLK_OWNER_OFF) }.r64(),
    );
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_wait_slice_ns_on(unsafe { Page::at(bp) }) == 0
        || !rtb8_lock_free(unsafe { Page::at(bp) })
    {
        return 915;
    }
    // No retry owed and no worker: only the job's starved joiner runs it.
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    pool_st(unsafe { Word::at(bp + BLK_SPAWN_DEFERRED_OFF) }, 0);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_wait_slice_ns_on(unsafe { Page::at(bp) }) != 0 {
        return 916;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    pool_st(unsafe { Word::at(bp + BLK_TOTAL_OFF) }, 1);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    pool_st(unsafe { Word::at(bp + BLK_IDLE_OFF) }, 1);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_wait_slice_ns_on(unsafe { Page::at(bp) }) == 0 {
        return 917;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    pool_st(unsafe { Word::at(bp + BLK_QUEUED_OFF) }, 0);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_wait_slice_ns_on(unsafe { Page::at(bp) }) != 0
        || !rtb8_lock_free(unsafe { Page::at(bp) })
    {
        return 918;
    }
    0
}

/// Regression (PR #2937 round 10 P1-7): a sliced timed park lasts its whole timeout by the
/// monotonic clock, never less, while spurious wakes cut every slice short.
pub(crate) fn pr2937_r10_timed_park_child() -> i32 {
    os::root(ROOT_POOL_PAGE).store(0, rt::sync::Ordering::SeqCst);
    let page: Page = pool_page();
    if page.is_none() || pool_state() != POOL_IDLE {
        return 920;
    }
    page.w64(BLK_BUDGET_OFF)
        .store(8, rt::sync::Ordering::SeqCst);
    let live = r5_zero_buf(8);
    let word = r5_zero_buf(8);
    let stop = r5_zero_buf(8);
    let started = r5_zero_buf(8);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(live) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    let (wc, we, wp) = os::parts(Box::leak(Box::new(move || {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(started) }
            .r64()
            .store(1, rt::sync::Ordering::SeqCst);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        while unsafe { Word::at(stop) }
            .r64()
            .load(rt::sync::Ordering::SeqCst)
            == 0
        {
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            os::wake_all(unsafe { Word::at(word) }.r32());
            pr2937_sleep_ms(2);
        }
    })));
    if !matches!(blocking_fork(live, wc, we, wp), Ok(_)) {
        return 921;
    }
    if !pr2937_await_u64(started, 1, 5000) {
        return 922;
    }
    // The busy worker slices the wait.
    let slice: u64 = pool_host_wait_slice_ns();
    if slice == 0 {
        return 923;
    }
    let t: u64 = slice * 6;
    let t0: u64 = os::monotonic_ns();
    park_point(t::word::<u32>(word), 0, Some(t), 0);
    let took: u64 = os::monotonic_ns() - t0;
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(stop) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    if !pr2937_await_u64(live, 0, 5000) {
        return 924;
    }
    if took < t || took > t + 1_000_000_000 {
        return 925;
    }
    let _ = std::hint::black_box::<u64>(we);
    0
}

#[test]
fn pr_2937_round_10_recycled_slot_trap_rollback_blocking_only_slice_snapshot_timed_park_deadline() {
    rt::testing::check(|| {
        assert_eq!(
            (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)),
            0
        );
        for mode in 0u64..3 {
            {
                let pid: i32 = a17_wait_unwind_child::fork();
                assert!(pid >= 0);
                if pid == 0 {
                    let _ = a17_wait_unwind_child::alarm(15);
                    let code: i32 = if mode == 0 {
                        pr2937_r10_hole_rollback_child()
                    } else if mode == 1 {
                        pr2937_r10_blocking_slice_child()
                    } else {
                        pr2937_r10_timed_park_child()
                    };
                    a17_wait_unwind_child::exit_now(code);
                }
                let mut st = SpawnStatus { value: 0 };
                loop {
                    let got: Attempt<i32> = match 'try_223: {
                        Ok(Attempt::Done(
                            match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                                Ok(v) => v,
                                Err(e) => break 'try_223 Err(e),
                            },
                        ))
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => rt::os::interrupted::<i32>(code),
                    };
                    if matches!(rt::os::settle(got)?, Some(_)) {
                        break;
                    }
                }
                assert!((st.value & 127) == 0 && ((st.value >> 8) & 255) == 0);
            }
        }
        Ok(())
    });
}

/// Regression (PR #2937 round 11): an inline blocking job whose node cannot be allocated comes back
/// `false` from behind the trap firewall with `live` untouched, for the caller to retire once.
#[test]
fn pr_2937_round_11_a_refused_inline_blocking_node_leaves_live_untouched() {
    rt::testing::check(|| {
        let live = r5_zero_buf(8);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(live) }
            .r64()
            .store(1, rt::sync::Ordering::SeqCst);
        assert!(!blocking_run_inline(live, 0, 0, 0xFFFF_FFFF_FFFF_FFFF) && pr2937_ld(live) == 1);
        Ok(())
    });
}

/// Regression (PR #2937 round 12): a blocking fork whose node cannot be allocated gives back its
/// admission and comes back `.OutOfMemory` with `live` untouched, for the caller to retire once
/// (a trap there takes the job off `live` itself before re-raising).
#[test]
fn pr_2937_round_12_a_refused_blocking_fork_node_leaves_live_untouched() {
    rt::testing::check(|| {
        let live = r5_zero_buf(8);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(live) }
            .r64()
            .store(1, rt::sync::Ordering::SeqCst);
        let oom: bool = match blocking_fork(live, 0, 0, 0xFFFF_FFFF_FFFF_FFFF) {
            Err(BlockingForkError::OutOfMemory) => true,
            _ => false,
        };
        assert!(oom && pr2937_ld(live) == 1);
        Ok(())
    });
}

/// Searcher throttle enforces `2 * searching < target`, rejects slot 0, makes re-entry idempotent,
/// and reports `(was_searching, was_last)` exactly on decrement back to zero.
#[test]
fn pool_search_throttle_bounds_active_searchers_to_half_target_and_tracks_last_searcher_edge() {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(r5_zero_buf(POOL_PAGE_BYTES)) };
        page.w64(POOL_WIDTH_OFF)
            .store(6, rt::sync::Ordering::Release);
        page.w64(POOL_TARGET_OFF)
            .store(4, rt::sync::Ordering::Release);
        assert!(!pool_search_try_enter_on(page, 0));
        assert!(pool_search_try_enter_on(page, 1));
        assert!(pool_search_try_enter_on(page, 1));
        assert!(pool_search_try_enter_on(page, 2));
        // `2 * 2 >= 4`: a third detached worker must be throttled.
        assert!(!pool_search_try_enter_on(page, 3));
        assert_eq!(pool_ld(page.word(POOL_SEARCHING_OFF)), 2);
        let (w0, l0) = pool_search_dec_on(page, 3);
        assert!(!w0 && !l0);
        let (w1, l1) = pool_search_dec_on(page, 1);
        assert!(w1 && !l1 && pool_ld(page.word(POOL_SEARCHING_OFF)) == 1);
        let (w2, l2) = pool_search_dec_on(page, 2);
        assert!(w2 && l2 && pool_ld(page.word(POOL_SEARCHING_OFF)) == 0);
        Ok(())
    });
}

/// Injector compaction skips scanning when `INJ_TOMBSTONES_OFF == 0`, preserves FIFO order across
/// single-job takes, and clears `INJ_TOMBSTONES_OFF` once the final job is drained.
#[test]
fn injector_compact_skip_preserves_order_and_clears_tombstones_on_final_drain() {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(r5_zero_buf(POOL_PAGE_BYTES)) };
        let inj_ring = r5_zero_buf(INJ_SLOTS << 6);
        pool_st(page.word(INJ_RING_OFF), inj_ring);
        let live_ok = r5_zero_buf(8);
        for k in 0u64..4 {
            // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
            let s = inj_slot(unsafe { Inj::at(inj_ring) }, k);
            pool_st(s.word(JOB_CODE), 101 + k);
            pool_st(s.word(JOB_LIVE), live_ok);
            pool_st(s.word(JOB_PAY), job_pack_pay(8, 0));
        }
        page.w64(INJ_TAIL_OFF).store(4, rt::sync::Ordering::Release);
        // With zero tombstones, compaction is an O(1) no-op returning tail = 4.
        // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
        assert_eq!(
            pool_inj_compact_locked(page, unsafe { Inj::at(inj_ring) }),
            4
        );
        assert_eq!(pool_inj_take_on(page, 0, 0, 0).code, 101);
        assert_eq!(pool_inj_take_on(page, 0, 0, 0).code, 102);
        assert_eq!(pool_inj_take_on(page, 0, 0, 0).code, 103);
        // Mark a synthetic tombstone and verify draining the final job clears `INJ_TOMBSTONES_OFF`.
        page.w64(INJ_TOMBSTONES_OFF)
            .store(1, rt::sync::Ordering::Release);
        assert_eq!(pool_inj_take_on(page, 0, 0, 0).code, 104);
        assert_eq!(pool_ld(page.word(INJ_TOMBSTONES_OFF)), 0);
        Ok(())
    });
}

#[test]
fn pool_yield_now_is_safe_off_pool_and_inside_pooltasks() {
    rt::testing::check(|| {
        pool_yield_now();
        let page: Page = pool_page();
        assert!(!page.is_none());
        {
            let off__ = os::on_pool();
            rt::tasks::scope(|scope_225__| {
                let before = pool_p_held_acq(page);
                pool_yield_now();
                let after = pool_p_held_acq(page);
                assert!(after == before && after <= pool_target_on(page) + 1);
            });
            Ok(())
        }
    });
}

/// Regression: `pool_search_try_enter_on` and `pool_search_leave_on` balance `POOL_SEARCHING_OFF`
/// and clear `DQ_SEARCHING` cleanly without touching `DQ_TOP`.
#[test]
fn pr_1b_v2_searcher_throttle_balances_pool_searching_off_and_dq_searching() {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(r5_zero_buf(POOL_PAGE_BYTES)) };
        page.w64(POOL_WIDTH_OFF)
            .store(4, rt::sync::Ordering::Release);
        page.w64(POOL_TARGET_OFF)
            .store(4, rt::sync::Ordering::Release);
        assert!(pool_search_try_enter_on(page, 1));
        assert!(!pool_search_leave_on(page, 1));
        assert_eq!(pool_ld(page.word(POOL_SEARCHING_OFF)), 0);
        assert_eq!(pool_ld(page_deque_at(page, 1).word(DQ_SEARCHING)), 0);
        Ok(())
    });
}

/// `pool_carrier_limit_on` reads the initialized pool's live slot ceiling (`POOL_WIDTH_OFF`
/// minus permanently dead detached slots) instead of recomputing host limits, returning `1` when
/// the page is null, uninitialized (`<= 1`), or all detached carriers are dead.
#[test]
fn pool_carrier_limit_on_reflects_frozen_pool_width_and_dead_slots() {
    rt::testing::check(|| {
        assert_eq!(pool_carrier_limit_on(Page::NONE), 1);
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(r5_zero_buf(POOL_PAGE_BYTES)) };
        assert_eq!(pool_carrier_limit_on(page), 1);
        page.w64(POOL_WIDTH_OFF)
            .store(1, rt::sync::Ordering::Release);
        assert_eq!(pool_carrier_limit_on(page), 1);
        // Frozen cap of 12 with 1 spawned slot (slot 0) and 11 spawnable detached slots -> 12.
        page.w64(POOL_WIDTH_OFF)
            .store(12, rt::sync::Ordering::Release);
        page.w64(POOL_SPAWNED_OFF)
            .store(1, rt::sync::Ordering::Release);
        assert_eq!(pool_carrier_limit_on(page), 12);
        // Mark 3 detached slots permanently dead -> 9 live slots remain.
        page.w64(POOL_DEAD_OFF).store(
            (1u64 << 1) | (1u64 << 3) | (1u64 << 5),
            rt::sync::Ordering::Release,
        );
        assert_eq!(pool_carrier_limit_on(page), 9);
        // If every slot up to POOL_WIDTH_OFF is spawned and all detached slots are dead -> 1.
        page.w64(POOL_WIDTH_OFF)
            .store(3, rt::sync::Ordering::Release);
        page.w64(POOL_SPAWNED_OFF)
            .store(3, rt::sync::Ordering::Release);
        page.w64(POOL_DEAD_OFF)
            .store((1u64 << 1) | (1u64 << 2), rt::sync::Ordering::Release);
        assert_eq!(pool_carrier_limit_on(page), 1);
        Ok(())
    });
}

/// Clotmon/telemetry tail lines stay 128-byte isolated inside `POOL_PAGE_BYTES`, `DQ_TICK` and
/// `DQ_SEARCHING` stay disjoint below `DQ_TOP`, completed counters stay monotonic across width
/// shrinks, and `pool_clotmon_sleep_ns` honors jittered epoch deadlines without doubling.
#[test]
fn clotmon_core_layout_completion_sum_and_jittered_epoch_sleep() {
    rt::testing::check(|| {
        assert!(
            POOL_SPIN_SUPPRESS_OFF == POOL_SEARCHING_OFF + 128
                && (POOL_SPIN_SUPPRESS_OFF & 127) == 0
        );
        assert!(
            POOL_CLOTMON_ARMED_OFF == POOL_SPIN_SUPPRESS_OFF + 128
                && (POOL_CLOTMON_ARMED_OFF & 127) == 0
        );
        assert_eq!(POOL_EXT_COMPLETED_OFF, POOL_CLOTMON_ARMED_OFF + 8);
        assert!(
            POOL_RESCUE_SNAP_OFF == POOL_EXT_COMPLETED_OFF + 8
                && POOL_RESCUE_SNAP_OFF + 8 <= POOL_SLOT_STATS_OFF
        );
        assert!(
            POOL_SLOT_STATS_OFF == POOL_CLOTMON_ARMED_OFF + 128 && (POOL_SLOT_STATS_OFF & 127) == 0
        );
        assert!(POOL_SLOT_STATS_OFF + POOL_SLOTS * POOL_SLOT_STATS_STRIDE <= POOL_PAGE_BYTES);
        assert!(DQ_TICK + 8 <= DQ_SEARCHING && DQ_SEARCHING + 8 <= DQ_TOP);
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(r5_zero_buf(POOL_PAGE_BYTES)) };
        page.w64(POOL_WIDTH_OFF)
            .store(4, rt::sync::Ordering::Release);
        page.w64(POOL_TARGET_OFF)
            .store(2, rt::sync::Ordering::Release);
        pool_stat_completed_inc(page, 0);
        pool_stat_completed_inc(page, 3);
        pool_stat_completed_inc(page, POOL_MAX_SLOTS);
        page.w64(POOL_WIDTH_OFF)
            .store(1, rt::sync::Ordering::Release);
        assert_eq!(pool_stats_completed_total(page), 3);
        // pool_init_slot_with succeeds on a fresh slot and again on reuse.
        assert!(pool_init_slot_with(page, 1, false));
        assert!(pool_init_slot_with(page, 1, false));
        // Unstarted/past next_ctl_ns backs off to 230 ms; jittered 207 ms epoch sleeps exactly 207 ms; disarmed sleeps 0.
        let mut cm = ClotmonState::new(ClotmonConfig::default(), 1);
        let t0 = cm.tick(
            10_000_000,
            &ClotmonObs {
                runnable_ps: 1,
                blocked_ps: 0,
                queued_tasks: 0,
                tasks_completed: 0,
                mem_pressure_bp: 0,
                mem_pressure_high: false,
                carrier_release_no_wake: false,
                eagain_no_rewake: false,
                mutex_contended: false,
                codel_min_wake_lag_ns: 0,
            },
        );
        assert_eq!(pool_clotmon_sleep_ns(10_000_000, &t0), 230_000_000);
        let t1 = cm.tick_with_snapshot(
            10_000_000,
            &ClotmonObs {
                runnable_ps: 1,
                blocked_ps: 0,
                queued_tasks: 0,
                tasks_completed: 0,
                mem_pressure_bp: 0,
                mem_pressure_high: false,
                carrier_release_no_wake: false,
                eagain_no_rewake: false,
                mutex_contended: false,
                codel_min_wake_lag_ns: 0,
            },
            &TelemetrySnapshot {
                now_ns: 10_000_000,
                logical_cpus: 4,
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
            },
        );
        let s1 = pool_clotmon_sleep_ns(10_000_000, &t1);
        assert!(s1 >= 207_000_000 && s1 <= 230_000_000);
        assert_eq!(
            pool_clotmon_sleep_ns(t1.next_ctl_ns + 5_000_000, &t1),
            230_000_000
        );
        let td = cm.tick(
            10_000_000,
            &ClotmonObs {
                runnable_ps: 0,
                blocked_ps: 0,
                queued_tasks: 0,
                tasks_completed: 0,
                mem_pressure_bp: 0,
                mem_pressure_high: false,
                carrier_release_no_wake: false,
                eagain_no_rewake: false,
                mutex_contended: false,
                codel_min_wake_lag_ns: 0,
            },
        );
        assert_eq!(pool_clotmon_sleep_ns(10_000_000, &td), 0);
        // Synthetic page (not ROOT_POOL_PAGE) is never nudged by pool_p_take / pool_p_retake.
        page.w32(POOL_CLOTMON_ARMED_OFF)
            .store(CLOTMON_STATE_DISARMED, rt::sync::Ordering::SeqCst);
        assert!(pool_p_take(page, 1));
        pool_p_retake(page, 2);
        assert_eq!(
            page.w32(POOL_RESCUE_GEN_OFF)
                .load(rt::sync::Ordering::SeqCst),
            0
        );
        Ok(())
    });
}

#[test]
fn pool_rescue_wake_parked_waiters_wakes_live_parked_and_deep_parked_slots_plus_injector_waiters() {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(r5_zero_buf(POOL_PAGE_BYTES)) };
        // Slot 0 parked (live), slot 1 deep-parked (live), slot 2 unparked, slot 3 parked+dead (live),
        // slot 4 parked idle carrier (DQ_WAIT_LIVE == 0, must stay asleep).
        pool_st(page_deque_at(page, 0).word(DQ_WAIT_LIVE), 0x1000);
        pool_st(page_deque_at(page, 1).word(DQ_WAIT_LIVE), 0x1000);
        pool_st(page_deque_at(page, 3).word(DQ_WAIT_LIVE), 0x1000);
        page.w64(POOL_PARKED_OFF).store(
            (1u64 << 0) | (1u64 << 3) | (1u64 << 4),
            rt::sync::Ordering::Release,
        );
        page.w64(POOL_DEEP_PARKED_OFF)
            .store(1u64 << 1, rt::sync::Ordering::Release);
        page.w64(POOL_DEAD_OFF)
            .store(1u64 << 3, rt::sync::Ordering::Release);
        pool_rescue_wake_parked_waiters(page);
        assert_eq!(
            page_deque_at(page, 0)
                .w32(DQ_WAKE)
                .load(rt::sync::Ordering::Acquire),
            1
        );
        assert_eq!(
            page_deque_at(page, 1)
                .w32(DQ_WAKE)
                .load(rt::sync::Ordering::Acquire),
            1
        );
        assert_eq!(
            page_deque_at(page, 2)
                .w32(DQ_WAKE)
                .load(rt::sync::Ordering::Acquire),
            0
        );
        assert_eq!(
            page_deque_at(page, 3)
                .w32(DQ_WAKE)
                .load(rt::sync::Ordering::Acquire),
            0
        );
        assert_eq!(
            page_deque_at(page, 4)
                .w32(DQ_WAKE)
                .load(rt::sync::Ordering::Acquire),
            0
        );
        assert_eq!(
            page.w32(INJ_WAIT_WAKE_OFF)
                .load(rt::sync::Ordering::Acquire),
            1
        );
        // `pool_rescue_minimal_loop` returns immediately when `POOL_RESCUE_STATE_OFF != 2`.
        page.w64(POOL_RESCUE_STATE_OFF)
            .store(0, rt::sync::Ordering::SeqCst);
        pool_rescue_minimal_loop(page);
        // Trap backoff doubles from 1 ms up to 100 ms and resets after >= 1 s trap-free.
        assert_eq!(
            pool_rescue_trap_backoff_ns(0, 0),
            POOL_RESCUE_BACKOFF_MIN_NS
        );
        assert_eq!(pool_rescue_trap_backoff_ns(1_000_000, 10_000), 2_000_000);
        assert_eq!(
            pool_rescue_trap_backoff_ns(64_000_000, 10_000),
            POOL_RESCUE_BACKOFF_MAX_NS
        );
        assert_eq!(
            pool_rescue_trap_backoff_ns(POOL_RESCUE_BACKOFF_MAX_NS, POOL_RESCUE_BACKOFF_RESET_NS),
            POOL_RESCUE_BACKOFF_MIN_NS
        );
        Ok(())
    });
}

#[test]
fn pool_cap_for_budget_reserves_rescue_headroom_for_budget_6_pids_max_260_keeps_clotmon_alive() {
    rt::testing::check(|| {
        // Tiny budgets (<= 5) preserve every slot for carriers.
        assert!(
            pool_cap_for_budget(1) == 1
                && pool_cap_for_budget(4) == 4
                && pool_cap_for_budget(5) == 5
        );
        // Container budgets (TasksMax=64 -> 16, pids.max=256 -> 64, pids.max=260 -> 65) reserve 2 units
        // so `pool_rescue_budget_ok` (`budget > cap + 1`) stays true instead of disabling Clotmon/SWEP.
        assert_eq!(pool_cap_for_budget(6), 4);
        assert_eq!(pool_cap_for_budget(16), 14);
        assert_eq!(pool_cap_for_budget(64), 62);
        assert_eq!(pool_cap_for_budget(65), 63);
        assert_eq!(pool_cap_for_budget(66), 64);
        assert_eq!(pool_cap_for_budget(256), 254);
        assert_eq!(pool_cap_for_budget(1000), 998);
        assert_eq!(pool_cap_for_budget(POOL_MAX_SLOTS + 2), POOL_MAX_SLOTS);
        assert_eq!(pool_cap_for_budget(10000), POOL_MAX_SLOTS);
        let bp: u64 = r5_zero_buf(POOL_PAGE_BYTES);
        for &budget in [6u64, 16u64, 64u64, 65u64, 66u64].iter() {
            let cap: u64 = pool_cap_for_budget(budget);
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            unsafe { Word::at(bp + BLK_BUDGET_OFF) }
                .r64()
                .store(budget, rt::sync::Ordering::SeqCst);
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            pool_st(unsafe { Word::at(bp + POOL_BASE_CAP_OFF) }, cap);
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            pool_st(unsafe { Word::at(bp + POOL_WIDTH_OFF) }, cap);
            // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
            assert!(pool_rescue_budget_ok(unsafe { Page::at(bp) }));
        }
        Ok(())
    });
}

#[test]
fn pool_done_may_skip_wake_filters_unrelated_cells_and_high_counts_while_waking_on_match_last_trap_or_odd_epoch()
 {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(unwind_zero_buf(POOL_PAGE_BYTES)) };
        assert!(!page.is_none());
        let end_227__ = {
            let d0 = page_deque_at(page, 0);
            let live: u64 = 0x1000_0000;
            let cell_a: u64 = 0x2000_0010;
            let cell_b: u64 = 0x2000_0020;
            let prev_3: u64 = 3 | (1u64 << LIVE_TAG_SHIFT);
            let prev_1: u64 = 1 | (1u64 << LIVE_TAG_SHIFT);
            let prev_trap: u64 = 3 | (1u64 << LIVE_TAG_SHIFT) | (1u64 << LIVE_TRAP_SHIFT);
            // Uninitialized zero epoch never skips.
            assert!(!pool_done_may_skip_wake(page, 0, prev_3, live, cell_b));
            // Boxed-task wait on cell_a: skip cell_b, wake on cell_a, unknown job_cell (0), final child, or trap.
            pool_wait_meta_set(d0, live, cell_a, 1);
            assert!(pool_done_may_skip_wake(page, 0, prev_3, live, cell_b));
            assert!(!pool_done_may_skip_wake(page, 0, prev_3, live, cell_a));
            assert!(!pool_done_may_skip_wake(page, 0, prev_3, live, 0));
            assert!(!pool_done_may_skip_wake(page, 0, prev_1, live, cell_b));
            assert!(!pool_done_may_skip_wake(page, 0, prev_trap, live, cell_b));
            assert!(!pool_done_may_skip_wake(page, 0, prev_3, live + 8, cell_b));
            // Odd (mid-update) epoch never skips.
            let even_seq: u64 = d0.w64(DQ_WAIT_SEQ).load(rt::sync::Ordering::Acquire);
            assert!(even_seq != 0 && (even_seq & 1) == 0);
            d0.w64(DQ_WAIT_SEQ)
                .store(even_seq + 1, rt::sync::Ordering::Release);
            assert!(!pool_done_may_skip_wake(page, 0, prev_3, live, cell_b));
            // Scope-count wait (cell == 0, cap == 2): skip when rem == 2 (prev == 3), wake when rem == 1 (prev == 2).
            pool_wait_meta_set(d0, live, 0, 2);
            assert!(pool_done_may_skip_wake(page, 0, prev_3, live, cell_b));
            assert!(!pool_done_may_skip_wake(
                page,
                0,
                2 | (1u64 << LIVE_TAG_SHIFT),
                live,
                cell_b
            ));
            assert!(!pool_done_may_skip_wake(page, 0, prev_trap, live, cell_b));
            // Clear resets fields and advances epoch monotonically (never back to 0).
            let before_clear: u64 = d0.w64(DQ_WAIT_SEQ).load(rt::sync::Ordering::Acquire);
            pool_wait_meta_clear(d0);
            let after_clear: u64 = d0.w64(DQ_WAIT_SEQ).load(rt::sync::Ordering::Acquire);
            assert!(after_clear > before_clear && (after_clear & 1) == 0);
            assert!(!pool_done_may_skip_wake(page, 0, prev_3, live, cell_b));
            Ok(())
        };
        os::rt_free(page.addr());
        end_227__
    });
}

#[test]
fn pool_run_on_exec_freezes_raw_inline_and_spilled_job_cell_words_before_filtering_pool_done_wakes()
{
    rt::testing::check(|| {
        // 1. pool_freeze_word_at preserves exact 64-bit values and tolerates partially initialized words.
        let scratch: u64 = os::rt_alloc(64);
        assert!(scratch != 0);
        let end_228__ = {
            // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
            unsafe { os::set_byte(scratch, 0, 0x5A) };
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            let _ = std::hint::black_box::<u64>(os::pool_freeze_word_at(
                unsafe { Word::at(scratch) }.r64(),
            ));
            let vals: [u64; 5] = [
                0,
                1,
                0x0123_4567_89AB_CDEF,
                0xDEAD_BEEF_CAFE_BABE,
                0xFFFF_FFFF_FFFF_FFFF,
            ];
            for &v in vals.iter() {
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(scratch) }
                    .r64()
                    .store(v, rt::sync::Ordering::Relaxed);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                assert_eq!(
                    os::pool_freeze_word_at(unsafe { Word::at(scratch) }.r64()),
                    v
                );
            }
            // 2. End-to-end pool_run_on_exec with a parked slot-0 waiter awaiting cell_a.
            // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
            let page: Page = unsafe { Page::at(unwind_zero_buf(POOL_PAGE_BYTES)) };
            assert!(!page.is_none());
            let end_230__ = {
                let live_buf: u64 = unwind_zero_buf(16);
                assert!(live_buf != 0);
                let end_231__ = {
                    // SAFETY: the number is a slot of a ring.
                    let slot_buf: Slot = unsafe { Slot::at(unwind_zero_buf(64)) };
                    assert!(!slot_buf.is_none());
                    let end_232__ = {
                        let d0: Dq = page_deque_at(page, 0);
                        let wake_a: u64 = d0.word(DQ_WAKE).addr();
                        let cell_a: u64 = 0x2000_0010;
                        let cell_b: u64 = 0x2000_0020;
                        let nop_code: u64 = os::parts(Box::leak(Box::new(move || {}))).0;
                        let tag0: u64 = 1u64 << LIVE_TAG_SHIFT;
                        pool_wait_meta_set(d0, live_buf, cell_a, 1);
                        // (a) Short inline packet (pay < 8): job_cell = 0 never skips wake.
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        let w0: u32 = unsafe { Word::at(wake_a) }
                            .r32()
                            .load(rt::sync::Ordering::Acquire);
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(live_buf) }
                            .r64()
                            .store(2 | tag0, rt::sync::Ordering::SeqCst);
                        pool_run_on_exec(
                            page,
                            PoolJob {
                                code: nop_code,
                                live: live_buf,
                                pay: 4,
                                tag: 0,
                                e0: cell_b,
                                e1: 0,
                                e2: 0,
                                e3: 0,
                                e4: 0,
                            },
                            1,
                            0,
                            0,
                            false,
                            false,
                            0,
                            false,
                            false,
                        );
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        let w1: u32 = unsafe { Word::at(wake_a) }
                            .r32()
                            .load(rt::sync::Ordering::Acquire);
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        assert!(
                            w1 == w0 + 1
                                && (unsafe { Word::at(live_buf) }
                                    .r64()
                                    .load(rt::sync::Ordering::Acquire)
                                    & LIVE_COUNT)
                                    == 1
                        );
                        // (b) Inline boxed packet with non-matching cell_b (rem = 1): skips wake.
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(live_buf) }
                            .r64()
                            .store(2 | tag0, rt::sync::Ordering::SeqCst);
                        pool_run_on_exec(
                            page,
                            PoolJob {
                                code: nop_code,
                                live: live_buf,
                                pay: 16,
                                tag: 0,
                                e0: cell_b,
                                e1: 0,
                                e2: 0,
                                e3: 0,
                                e4: 0,
                            },
                            1,
                            0,
                            0,
                            false,
                            false,
                            0,
                            false,
                            false,
                        );
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        let w2: u32 = unsafe { Word::at(wake_a) }
                            .r32()
                            .load(rt::sync::Ordering::Acquire);
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        assert!(
                            w2 == w1
                                && (unsafe { Word::at(live_buf) }
                                    .r64()
                                    .load(rt::sync::Ordering::Acquire)
                                    & LIVE_COUNT)
                                    == 1
                        );
                        // (c) Inline boxed packet with matching cell_a (rem = 1): wakes slot 0.
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(live_buf) }
                            .r64()
                            .store(2 | tag0, rt::sync::Ordering::SeqCst);
                        pool_run_on_exec(
                            page,
                            PoolJob {
                                code: nop_code,
                                live: live_buf,
                                pay: 16,
                                tag: 0,
                                e0: cell_a,
                                e1: 0,
                                e2: 0,
                                e3: 0,
                                e4: 0,
                            },
                            1,
                            0,
                            0,
                            false,
                            false,
                            0,
                            false,
                            false,
                        );
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        let w3: u32 = unsafe { Word::at(wake_a) }
                            .r32()
                            .load(rt::sync::Ordering::Acquire);
                        assert_eq!(w3, w2 + 1);
                        // (d) Spilled boxed packet (pay > JOB_INLINE) with non-matching cell_b: skips wake (freed by pool_run_on_exec).
                        let sp_b: u64 = os::rt_alloc(64);
                        assert!(sp_b != 0);
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(sp_b) }
                            .r64()
                            .store(cell_b, rt::sync::Ordering::Relaxed);
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(live_buf) }
                            .r64()
                            .store(2 | tag0, rt::sync::Ordering::SeqCst);
                        pool_run_on_exec(
                            page,
                            PoolJob {
                                code: nop_code,
                                live: live_buf,
                                pay: 64,
                                tag: 0,
                                e0: sp_b,
                                e1: 0,
                                e2: 0,
                                e3: 0,
                                e4: 0,
                            },
                            1,
                            0,
                            0,
                            false,
                            false,
                            0,
                            false,
                            false,
                        );
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        let w4: u32 = unsafe { Word::at(wake_a) }
                            .r32()
                            .load(rt::sync::Ordering::Acquire);
                        assert_eq!(w4, w3);
                        // (e) Spilled boxed packet with matching cell_a: wakes slot 0.
                        let sp_a: u64 = os::rt_alloc(64);
                        assert!(sp_a != 0);
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(sp_a) }
                            .r64()
                            .store(cell_a, rt::sync::Ordering::Relaxed);
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(live_buf) }
                            .r64()
                            .store(2 | tag0, rt::sync::Ordering::SeqCst);
                        pool_run_on_exec(
                            page,
                            PoolJob {
                                code: nop_code,
                                live: live_buf,
                                pay: 64,
                                tag: 0,
                                e0: sp_a,
                                e1: 0,
                                e2: 0,
                                e3: 0,
                                e4: 0,
                            },
                            1,
                            0,
                            0,
                            false,
                            false,
                            0,
                            false,
                            false,
                        );
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        let w5: u32 = unsafe { Word::at(wake_a) }
                            .r32()
                            .load(rt::sync::Ordering::Acquire);
                        assert_eq!(w5, w4 + 1);
                        // (f) Non-boxed spilled packet with unwritten padding bytes (1..7) crosses job_cell comparison
                        //     on rem == 1 (either skip or spurious wake is sound) and always wakes on rem == 0.
                        let sp_pad1: u64 = os::rt_alloc(64);
                        assert!(sp_pad1 != 0);
                        // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
                        unsafe { os::set_byte(sp_pad1, 0, 0x7E) };
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(live_buf) }
                            .r64()
                            .store(2 | tag0, rt::sync::Ordering::SeqCst);
                        pool_run_on_exec(
                            page,
                            PoolJob {
                                code: nop_code,
                                live: live_buf,
                                pay: 64,
                                tag: 0,
                                e0: sp_pad1,
                                e1: 0,
                                e2: 0,
                                e3: 0,
                                e4: 0,
                            },
                            1,
                            0,
                            0,
                            false,
                            false,
                            0,
                            false,
                            false,
                        );
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        let w5b: u32 = unsafe { Word::at(wake_a) }
                            .r32()
                            .load(rt::sync::Ordering::Acquire);
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        assert!(
                            (w5b == w5 || w5b == w5 + 1)
                                && (unsafe { Word::at(live_buf) }
                                    .r64()
                                    .load(rt::sync::Ordering::Acquire)
                                    & LIVE_COUNT)
                                    == 1
                        );
                        let sp_pad: u64 = os::rt_alloc(64);
                        assert!(sp_pad != 0);
                        // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
                        unsafe { os::set_byte(sp_pad, 0, 0x7F) };
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(live_buf) }
                            .r64()
                            .store(1 | tag0, rt::sync::Ordering::SeqCst);
                        pool_run_on_exec(
                            page,
                            PoolJob {
                                code: nop_code,
                                live: live_buf,
                                pay: 64,
                                tag: 0,
                                e0: sp_pad,
                                e1: 0,
                                e2: 0,
                                e3: 0,
                                e4: 0,
                            },
                            1,
                            0,
                            0,
                            false,
                            false,
                            0,
                            false,
                            false,
                        );
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        let w6: u32 = unsafe { Word::at(wake_a) }
                            .r32()
                            .load(rt::sync::Ordering::Acquire);
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        assert!(
                            w6 == w5b + 1
                                && (unsafe { Word::at(live_buf) }
                                    .r64()
                                    .load(rt::sync::Ordering::Acquire)
                                    & LIVE_COUNT)
                                    == 0
                        );
                        // (g) Non-boxed inline packet copied through pool_copy_inline_env + pool_read with unwritten bytes 1..7.
                        let raw_in: u64 = os::rt_alloc(16);
                        assert!(raw_in != 0);
                        let end_233__ = {
                            // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
                            unsafe { os::set_byte(raw_in, 0, 0x33) };
                            pool_copy_inline_env(slot_buf, raw_in, 16);
                            pool_st(slot_buf.word(JOB_CODE), nop_code);
                            pool_st(slot_buf.word(JOB_LIVE), live_buf);
                            pool_st(slot_buf.word(JOB_PAY), job_pack_pay(16, 0));
                            let _ = std::hint::black_box::<u8>(
                                if job_slot_has_cell(slot_buf, cell_a) {
                                    1
                                } else {
                                    0
                                },
                            );
                            let pad_job: PoolJob = pool_read(slot_buf);
                            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                            unsafe { Word::at(live_buf) }
                                .r64()
                                .store(1 | tag0, rt::sync::Ordering::SeqCst);
                            pool_run_on_exec(page, pad_job, 1, 0, 0, false, false, 0, false, false);
                            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                            let w7: u32 = unsafe { Word::at(wake_a) }
                                .r32()
                                .load(rt::sync::Ordering::Acquire);
                            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                            assert!(
                                w7 == w6 + 1
                                    && (unsafe { Word::at(live_buf) }
                                        .r64()
                                        .load(rt::sync::Ordering::Acquire)
                                        & LIVE_COUNT)
                                        == 0
                            );
                            pool_wait_meta_clear(d0);
                            Ok(())
                        };
                        os::rt_free(raw_in);
                        end_233__
                    };
                    os::rt_free(slot_buf.addr());
                    end_232__
                };
                os::rt_free(live_buf);
                end_231__
            };
            os::rt_free(page.addr());
            end_230__
        };
        os::rt_free(scratch);
        end_228__
    });
}

#[test]
fn pool_inj_take_batch_on_enforces_scope_meta_tombstone_slot0_claim_guards_and_tracks_migrated_exec_live()
 {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(unwind_zero_buf(POOL_PAGE_BYTES)) };
        let end_234__ = {
            let inj_ring = unwind_zero_buf(INJ_SLOTS << 6);
            let end_235__ = {
                pool_st(page.word(INJ_RING_OFF), inj_ring);
                let d1 = page_deque_at(page, 1);
                let d1_ring = unwind_zero_buf(RING_SLOTS << 6);
                let end_236__ = {
                    let d1_stamps = unwind_zero_buf(RING_SLOTS << 3);
                    let end_237__ = {
                        d1.w64(DQ_RING).set(d1_ring);
                        d1.w64(DQ_STAMPS).set(d1_stamps);
                        let live_a = unwind_zero_buf(8);
                        let end_238__ = {
                            let live_b = unwind_zero_buf(8);
                            let end_239__ = {
                                let live_meta = unwind_zero_buf(8);
                                let end_240__ = {
                                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                                    unsafe { Word::at(live_a) }
                                        .r64()
                                        .store(10, rt::sync::Ordering::Release);
                                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                                    unsafe { Word::at(live_b) }
                                        .r64()
                                        .store(10, rt::sync::Ordering::Release);
                                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                                    unsafe { Word::at(live_meta) }
                                        .r64()
                                        .store(LIVE_META_BIT | 1, rt::sync::Ordering::Release);
                                    // 1. 3 jobs of live_a followed by 1 job of live_b (plus 4 more live_a): stops at live_b.
                                    for k in 0u64..3 {
                                        // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
                                        let s = inj_slot(unsafe { Inj::at(inj_ring) }, k);
                                        pool_st(s.word(JOB_CODE), 100 + k);
                                        pool_st(s.word(JOB_LIVE), live_a);
                                        pool_st(s.word(JOB_PAY), job_pack_pay(8, 0));
                                    }
                                    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
                                    let sb = inj_slot(unsafe { Inj::at(inj_ring) }, 3);
                                    pool_st(sb.word(JOB_CODE), 200);
                                    pool_st(sb.word(JOB_LIVE), live_b);
                                    pool_st(sb.word(JOB_PAY), job_pack_pay(8, 0));
                                    for k in 4u64..8 {
                                        // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
                                        let s = inj_slot(unsafe { Inj::at(inj_ring) }, k);
                                        pool_st(s.word(JOB_CODE), 300 + k);
                                        pool_st(s.word(JOB_LIVE), live_a);
                                        pool_st(s.word(JOB_PAY), job_pack_pay(8, 0));
                                    }
                                    page.w64(INJ_TAIL_OFF).store(8, rt::sync::Ordering::Release);
                                    let (first, pushed) = pool_inj_take_batch_on(page, 0, 1);
                                    assert!(
                                        first.code == 100
                                            && pushed == 2
                                            && pool_ld(d1.word(DQ_BOTTOM)) == 2
                                    );
                                    // SAFETY: the number is a slot of a ring. the word holds only a ring that `pool_ring_alloc` mapped, or 0, and a ring that was published is never given back.
                                    let one = pool_read(unsafe { Slot::at(d1_ring) });
                                    let two = pool_read(Slot::within(
                                        // SAFETY: as above.
                                        unsafe { Ring::at(d1_ring) }.part(64, Slot::BYTES),
                                    ));
                                    assert_eq!((one.code, one.live), (101, live_a));
                                    assert_eq!((two.code, two.live), (102, live_a));
                                    assert_eq!(pool_inj_take_on(page, 0, 0, 0).code, 200);
                                    // 2. Empty tombstone stops batch migration without skipping past it.
                                    d1.w64(DQ_BOTTOM).set(0);
                                    d1.w64(DQ_TOP).set(0);
                                    pool_st(page.word(INJ_HEAD_OFF), 0);
                                    pool_st(page.word(INJ_TAIL_OFF), 5);
                                    pool_st(page.word(INJ_TOMBSTONES_OFF), 1);
                                    for k in 0u64..5 {
                                        // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
                                        let s = inj_slot(unsafe { Inj::at(inj_ring) }, k);
                                        pool_st(s.word(JOB_CODE), if k == 2 { 0 } else { 350 + k });
                                        pool_st(s.word(JOB_LIVE), live_a);
                                        pool_st(s.word(JOB_PAY), job_pack_pay(8, 0));
                                    }
                                    let (ft, pt_cnt) = pool_inj_take_batch_on(page, 0, 1);
                                    assert!(
                                        ft.code == 350
                                            && pt_cnt == 1
                                            && pool_ld(page.word(INJ_HEAD_OFF)) == 3
                                            && pool_ld(page.word(INJ_TOMBSTONES_OFF)) == 0
                                    );
                                    // 3. JOB_ROOT_SLOT0_TAG stays in injector while slot 0 has DQ_HELP != 0 or is deep-parked.
                                    d1.w64(DQ_BOTTOM).set(0);
                                    d1.w64(DQ_TOP).set(0);
                                    pool_st(page.word(INJ_HEAD_OFF), 0);
                                    pool_st(page.word(INJ_TAIL_OFF), 4);
                                    pool_st(page.word(INJ_TOMBSTONES_OFF), 0);
                                    for k in 0u64..4 {
                                        // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
                                        let s = inj_slot(unsafe { Inj::at(inj_ring) }, k);
                                        pool_st(s.word(JOB_CODE), 400 + k);
                                        pool_st(s.word(JOB_LIVE), live_a);
                                        pool_st(
                                            s.word(JOB_PAY),
                                            job_pack_pay(8, JOB_ROOT_SLOT0_TAG),
                                        );
                                    }
                                    pool_st(page_deque_at(page, 0).word(DQ_HELP), 1);
                                    let (fs, ps) = pool_inj_take_batch_on(page, 0, 1);
                                    assert!(fs.code == 400 && ps == 0);
                                    pool_st(page_deque_at(page, 0).word(DQ_HELP), 0);
                                    page.w64(POOL_DEEP_PARKED_OFF)
                                        .store(1, rt::sync::Ordering::SeqCst);
                                    let (fs2, ps2) = pool_inj_take_batch_on(page, 0, 1);
                                    assert!(fs2.code == 401 && ps2 == 0);
                                    page.w64(POOL_DEEP_PARKED_OFF)
                                        .store(0, rt::sync::Ordering::SeqCst);
                                    // When slot 0 is idle (DQ_HELP == 0, not deep-parked), JOB_ROOT_SLOT0_TAG migrates.
                                    d1.w64(DQ_BOTTOM).set(0);
                                    d1.w64(DQ_TOP).set(0);
                                    pool_st(page.word(INJ_HEAD_OFF), 0);
                                    pool_st(page.word(INJ_TAIL_OFF), 4);
                                    pool_st(page.word(INJ_TOMBSTONES_OFF), 0);
                                    for k in 0u64..4 {
                                        // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
                                        let s = inj_slot(unsafe { Inj::at(inj_ring) }, k);
                                        pool_st(s.word(JOB_CODE), 410 + k);
                                        pool_st(s.word(JOB_LIVE), live_a);
                                        pool_st(
                                            s.word(JOB_PAY),
                                            job_pack_pay(8, JOB_ROOT_SLOT0_TAG),
                                        );
                                    }
                                    let (fs3, ps3) = pool_inj_take_batch_on(page, 0, 1);
                                    assert!(fs3.code == 410 && ps3 == 2);
                                    // 4. LIVE_META_BIT scope is never batch-migrated (reset d1 empty so empty-deque guard cannot mask it).
                                    d1.w64(DQ_BOTTOM).set(0);
                                    d1.w64(DQ_TOP).set(0);
                                    pool_st(page.word(INJ_HEAD_OFF), 0);
                                    pool_st(page.word(INJ_TAIL_OFF), 4);
                                    pool_st(page.word(INJ_TOMBSTONES_OFF), 0);
                                    for k in 0u64..4 {
                                        // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
                                        let s = inj_slot(unsafe { Inj::at(inj_ring) }, k);
                                        pool_st(s.word(JOB_CODE), 500 + k);
                                        pool_st(s.word(JOB_LIVE), live_meta);
                                        pool_st(s.word(JOB_PAY), job_pack_pay(8, 0));
                                    }
                                    let (fm, pm) = pool_inj_take_batch_on(page, 0, 1);
                                    assert!(fm.code == 500 && pm == 0);
                                    // 5. `pool_inj_run_on` preserves `CLAIM_DENIED` when slot 1 holds no `P` bit.
                                    pool_st(page.word(INJ_HEAD_OFF), 0);
                                    pool_st(page.word(INJ_TAIL_OFF), 2);
                                    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
                                    pool_st(
                                        inj_slot(unsafe { Inj::at(inj_ring) }, 0).word(JOB_CODE),
                                        600,
                                    );
                                    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
                                    pool_st(
                                        inj_slot(unsafe { Inj::at(inj_ring) }, 0).word(JOB_LIVE),
                                        live_a,
                                    );
                                    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
                                    pool_st(
                                        inj_slot(unsafe { Inj::at(inj_ring) }, 0).word(JOB_PAY),
                                        job_pack_pay(8, 0),
                                    );
                                    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
                                    pool_st(
                                        inj_slot(unsafe { Inj::at(inj_ring) }, 1).word(JOB_CODE),
                                        601,
                                    );
                                    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
                                    pool_st(
                                        inj_slot(unsafe { Inj::at(inj_ring) }, 1).word(JOB_LIVE),
                                        live_a,
                                    );
                                    // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
                                    pool_st(
                                        inj_slot(unsafe { Inj::at(inj_ring) }, 1).word(JOB_PAY),
                                        job_pack_pay(8, 0),
                                    );
                                    d1.w64(DQ_BOTTOM).set(0);
                                    d1.w64(DQ_TOP).set(0);
                                    pool_st(d1.word(DQ_BUSY), DQ_WAITING);
                                    let _ = pool_mark_bit(page.word(POOL_P_MASK_OFF), 1, false);
                                    assert!(!pool_inj_run_on(page, 0, 0, 0, 1, 0, false));
                                    assert!(
                                        pool_ld(page.word(INJ_HEAD_OFF)) == 0
                                            && pool_ld(d1.word(DQ_BOTTOM)) == 0
                                            && pool_ld(d1.word(DQ_BUSY)) == DQ_WAITING
                                    );
                                    pool_st(d1.word(DQ_BUSY), DQ_IDLE);
                                    // 6. `pool_pop_run_on` on a migrated job (me = 1 holding P) records `page_exec_live_at[1, 0]` and bumps DQ_HELP.
                                    let _ = pool_mark_bit(page.word(POOL_P_MASK_OFF), 1, true);
                                    let seen_exec = unwind_zero_buf(8);
                                    let end_247__ = {
                                        let seen_help = unwind_zero_buf(8);
                                        let end_248__ = {
                                            let live_run = unwind_zero_buf(8);
                                            let end_249__ = {
                                                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                                                unsafe { Word::at(live_run) }
                                                    .r64()
                                                    .store(1, rt::sync::Ordering::Release);
                                                let (jcode, jenv, jpay) =
                                                    os::parts(Box::leak(Box::new(move || {
                                                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                                                        unsafe { Word::at(seen_exec) }.r64().store(
                                                            page_exec_live_at(page, 1, 0)
                                                                .r64()
                                                                .load(rt::sync::Ordering::Acquire),
                                                            rt::sync::Ordering::Release,
                                                        );
                                                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                                                        unsafe { Word::at(seen_help) }.r64().store(
                                                            pool_ld(d1.word(DQ_HELP)),
                                                            rt::sync::Ordering::Release,
                                                        );
                                                    })));
                                                let e0: u64 = if jpay > 0 {
                                                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                                                    unsafe { Word::at(jenv) }
                                                        .r64()
                                                        .load(rt::sync::Ordering::Relaxed)
                                                } else {
                                                    0
                                                };
                                                let e1: u64 = if jpay > 8 {
                                                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                                                    unsafe { Word::at(jenv + 8) }
                                                        .r64()
                                                        .load(rt::sync::Ordering::Relaxed)
                                                } else {
                                                    0
                                                };
                                                let e2: u64 = if jpay > 16 {
                                                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                                                    unsafe { Word::at(jenv + 16) }
                                                        .r64()
                                                        .load(rt::sync::Ordering::Relaxed)
                                                } else {
                                                    0
                                                };
                                                let e3: u64 = if jpay > 24 {
                                                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                                                    unsafe { Word::at(jenv + 24) }
                                                        .r64()
                                                        .load(rt::sync::Ordering::Relaxed)
                                                } else {
                                                    0
                                                };
                                                let e4: u64 = if jpay > 32 {
                                                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                                                    unsafe { Word::at(jenv + 32) }
                                                        .r64()
                                                        .load(rt::sync::Ordering::Relaxed)
                                                } else {
                                                    0
                                                };
                                                assert!(jpay <= JOB_INLINE);
                                                let mjob = PoolJob {
                                                    code: jcode,
                                                    live: live_run,
                                                    pay: jpay,
                                                    tag: 0,
                                                    e0,
                                                    e1,
                                                    e2,
                                                    e3,
                                                    e4,
                                                };
                                                // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
                                                pool_append_local_migrated(
                                                    d1,
                                                    unsafe { Inj::at(d1_ring) },
                                                    0,
                                                    mjob,
                                                    0,
                                                );
                                                d1.w64(DQ_BOTTOM)
                                                    .store(1, rt::sync::Ordering::Release);
                                                let _ = std::hint::black_box::<u64>(jenv);
                                                assert!(pool_pop_run_on(page, 1, d1, false, false));
                                                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                                                assert_eq!(
                                                    unsafe { Word::at(seen_exec) }
                                                        .r64()
                                                        .load(rt::sync::Ordering::Acquire),
                                                    live_run
                                                );
                                                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                                                assert_eq!(
                                                    unsafe { Word::at(seen_help) }
                                                        .r64()
                                                        .load(rt::sync::Ordering::Acquire),
                                                    1
                                                );
                                                assert_eq!(
                                                    page_exec_live_at(page, 1, 0)
                                                        .r64()
                                                        .load(rt::sync::Ordering::Acquire),
                                                    0
                                                );
                                                assert_eq!(pool_ld(d1.word(DQ_HELP)), 0);
                                                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                                                assert_eq!(
                                                    unsafe { Word::at(live_run) }
                                                        .r64()
                                                        .load(rt::sync::Ordering::Acquire),
                                                    0
                                                );
                                                // 7. Spilled (> JOB_INLINE) packet migration freezes mirror word cleanly (including genuinely
                                                //    uninitialized `rt_alloc` backing with only byte 0 written), preserves defined mirror cell,
                                                //    and wakes `INJ_WAIT_WAKE_OFF` once when an off-pool waiter is parked.
                                                let raw_ring = os::rt_alloc(INJ_SLOTS << 6);
                                                assert!(raw_ring != 0);
                                                let end_250__ = {
                                                    pool_st(page.word(INJ_RING_OFF), raw_ring);
                                                    d1.w64(DQ_BOTTOM).set(0);
                                                    d1.w64(DQ_TOP).set(0);
                                                    pool_st(page.word(INJ_HEAD_OFF), 0);
                                                    pool_st(page.word(INJ_TAIL_OFF), 4);
                                                    pool_st(page.word(INJ_TOMBSTONES_OFF), 0);
                                                    let sp0 = unwind_zero_buf(64);
                                                    let end_251__ = {
                                                        let sp1 = unwind_zero_buf(64);
                                                        let end_252__ = {
                                                            // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
                                                            let s0 = inj_slot(
                                                                unsafe { Inj::at(raw_ring) },
                                                                0,
                                                            );
                                                            pool_st(s0.word(JOB_CODE), 700);
                                                            pool_st(s0.word(JOB_LIVE), live_a);
                                                            pool_st(
                                                                s0.word(JOB_PAY),
                                                                job_pack_pay(8, 0),
                                                            );
                                                            pool_st(s0.word(JOB_ENV), 0);
                                                            // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
                                                            let s1 = inj_slot(
                                                                unsafe { Inj::at(raw_ring) },
                                                                1,
                                                            );
                                                            pool_st(s1.word(JOB_CODE), 701);
                                                            pool_st(s1.word(JOB_LIVE), live_a);
                                                            pool_st(
                                                                s1.word(JOB_PAY),
                                                                job_pack_pay(64, 0),
                                                            );
                                                            pool_st(s1.word(JOB_ENV), sp0);
                                                            pool_st(
                                                                s1.word(JOB_ENV + 8),
                                                                0xCAFE_BABE,
                                                            );
                                                            // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
                                                            let s2 = inj_slot(
                                                                unsafe { Inj::at(raw_ring) },
                                                                2,
                                                            );
                                                            pool_st(s2.word(JOB_CODE), 702);
                                                            pool_st(s2.word(JOB_LIVE), live_a);
                                                            pool_st(
                                                                s2.word(JOB_PAY),
                                                                job_pack_pay(64, 0),
                                                            );
                                                            pool_st(s2.word(JOB_ENV), sp1);
                                                            // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
                                                            unsafe {
                                                                os::set_byte(
                                                                    s2.addr(),
                                                                    JOB_ENV + 8,
                                                                    0x5A,
                                                                )
                                                            };
                                                            // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
                                                            let s3 = inj_slot(
                                                                unsafe { Inj::at(raw_ring) },
                                                                3,
                                                            );
                                                            pool_st(s3.word(JOB_CODE), 703);
                                                            pool_st(s3.word(JOB_LIVE), live_a);
                                                            pool_st(
                                                                s3.word(JOB_PAY),
                                                                job_pack_pay(8, 0),
                                                            );
                                                            pool_st(s3.word(JOB_ENV), 0);
                                                            let mig_before: u32 = page
                                                                .w32(INJ_WAIT_WAKE_OFF)
                                                                .load(rt::sync::Ordering::Acquire);
                                                            page.w32(INJ_EXT_WAITERS_OFF).store(
                                                                1,
                                                                rt::sync::Ordering::SeqCst,
                                                            );
                                                            let (fsp, psp) =
                                                                pool_inj_take_batch_on(page, 0, 1);
                                                            page.w32(INJ_EXT_WAITERS_OFF).store(
                                                                0,
                                                                rt::sync::Ordering::SeqCst,
                                                            );
                                                            assert!(fsp.code == 700 && psp == 2);
                                                            assert_eq!(
                                                                page.w32(INJ_WAIT_WAKE_OFF).load(
                                                                    rt::sync::Ordering::Acquire
                                                                ),
                                                                mig_before + 1
                                                            );
                                                            // SAFETY: the number is a slot of a ring.
                                                            assert!(job_slot_has_cell(
                                                                unsafe { Slot::at(d1_ring) },
                                                                0xCAFE_BABE
                                                            ));
                                                            pool_st(
                                                                page.word(INJ_RING_OFF),
                                                                inj_ring,
                                                            );
                                                            // 8. `pool_inj_run_on` executes first job, migrates 2 extras to d1[0..2], wakes `INJ_WAIT_WAKE_OFF`
                                                            //    for a parked off-pool waiter, and `pool_ext_help_deques_on` claims the exact interior job d1[1].
                                                            d1.w64(DQ_BOTTOM).set(0);
                                                            d1.w64(DQ_TOP).set(0);
                                                            pool_st(page.word(INJ_HEAD_OFF), 0);
                                                            pool_st(page.word(INJ_TAIL_OFF), 5);
                                                            pool_st(
                                                                page.word(INJ_TOMBSTONES_OFF),
                                                                0,
                                                            );
                                                            pool_st(page.word(POOL_WIDTH_OFF), 2);
                                                            pool_st(page.word(POOL_SPAWNED_OFF), 2);
                                                            let ran_cnt = unwind_zero_buf(8);
                                                            let end_253__ = {
                                                                let live_b3 = unwind_zero_buf(8);
                                                                let end_254__ = {
                                                                    let want_cell: u64 =
                                                                        0x1234_5678_9ABC_DEF0;
                                                                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                                                                    unsafe { Word::at(live_b3) }.r64().store(5, rt::sync::Ordering::Release);
                                                                    let (rcode, renv, rpay) =
                                                                        os::parts(Box::leak(
                                                                            Box::new(move || {
                                                                                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                                                                                let _ = unsafe { Word::at(ran_cnt) }.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                                                                            }),
                                                                        ));
                                                                    assert!(rpay <= JOB_INLINE);
                                                                    // Spilled packets executed by `pool_run_on` are freed by `pool_run_on` itself (`rt_free`).
                                                                    let sp_a = unwind_zero_buf(64);
                                                                    let end_255__ = {
                                                                        let sp_b =
                                                                            unwind_zero_buf(64);
                                                                        let mut sp_b_owned: bool =
                                                                            true;
                                                                        let end_256__ = {
                                                                            if rpay > 0 {
                                                                                // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
                                                                                unsafe {
                                                                                    os::copy(
                                                                                        sp_a, 0,
                                                                                        renv, 0,
                                                                                        rpay,
                                                                                    )
                                                                                };
                                                                                // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
                                                                                unsafe {
                                                                                    os::copy(
                                                                                        sp_b, 0,
                                                                                        renv, 0,
                                                                                        rpay,
                                                                                    )
                                                                                };
                                                                            }
                                                                            for k in 0u64..5 {
                                                                                // SAFETY: the word holds only a ring that `pool_ring_alloc` mapped for the injector, or 0, and one that was published is never given back.
                                                                                let sk = inj_slot(
                                                                                    unsafe {
                                                                                        Inj::at(inj_ring)
                                                                                    },
                                                                                    k,
                                                                                );
                                                                                pool_st(
                                                                                    sk.word(
                                                                                        JOB_CODE,
                                                                                    ),
                                                                                    rcode,
                                                                                );
                                                                                pool_st(
                                                                                    sk.word(
                                                                                        JOB_LIVE,
                                                                                    ),
                                                                                    live_b3,
                                                                                );
                                                                                if k == 1 {
                                                                                    pool_st(sk.word(JOB_PAY), job_pack_pay(64, 0));
                                                                                    pool_st(
                                                                                        sk.word(
                                                                                            JOB_ENV,
                                                                                        ),
                                                                                        sp_a,
                                                                                    );
                                                                                    pool_st(
                                                                                        sk.word(
                                                                                            JOB_ENV
                                                                                                + 8,
                                                                                        ),
                                                                                        0x99,
                                                                                    );
                                                                                } else if k == 2 {
                                                                                    pool_st(sk.word(JOB_PAY), job_pack_pay(64, 0));
                                                                                    pool_st(
                                                                                        sk.word(
                                                                                            JOB_ENV,
                                                                                        ),
                                                                                        sp_b,
                                                                                    );
                                                                                    pool_st(
                                                                                        sk.word(
                                                                                            JOB_ENV
                                                                                                + 8,
                                                                                        ),
                                                                                        want_cell,
                                                                                    );
                                                                                } else {
                                                                                    pool_st(sk.word(JOB_PAY), job_pack_pay(rpay, 0));
                                                                                    if rpay > 0 {
                                                                                        // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
                                                                                        unsafe {
                                                                                            os::copy(sk.addr(), JOB_ENV, renv, 0, rpay)
                                                                                        };
                                                                                    }
                                                                                }
                                                                            }
                                                                            let ext_before: u32 = page.w32(INJ_WAIT_WAKE_OFF).load(rt::sync::Ordering::Acquire);
                                                                            page.w32(INJ_EXT_WAITERS_OFF).store(1, rt::sync::Ordering::SeqCst);
                                                                            let _ = std::hint::black_box::<u64>(renv);
                                                                            assert!(
                                                                                pool_inj_run_on(
                                                                                    page, 0, 0, 0,
                                                                                    1, 0, true
                                                                                )
                                                                            );
                                                                            assert!(
                                                                                pool_ld(d1.word(
                                                                                    DQ_BOTTOM
                                                                                )) == 2
                                                                                    && pool_ld(
                                                                                        d1.word(
                                                                                            DQ_BUSY
                                                                                        )
                                                                                    ) == DQ_IDLE
                                                                            );
                                                                            // +1 from `pool_wake_migrated_on` and +1 from `pool_done_at_cell` when the first job completes.
                                                                            assert_eq!(page.w32(INJ_WAIT_WAKE_OFF).load(rt::sync::Ordering::Acquire), ext_before + 2);
                                                                            page.w32(INJ_EXT_WAITERS_OFF).store(0, rt::sync::Ordering::SeqCst);
                                                                            let claimed_b: bool = pool_ext_help_deques_on(page, live_b3, want_cell);
                                                                            if claimed_b {
                                                                                sp_b_owned = false;
                                                                            }
                                                                            assert!(claimed_b);
                                                                            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                                                                            assert_eq!(unsafe { Word::at(ran_cnt) }.r64().load(rt::sync::Ordering::Acquire), 2);
                                                                            Ok(())
                                                                        };
                                                                        if sp_b_owned {
                                                                            os::rt_free(sp_b);
                                                                        }
                                                                        end_256__
                                                                    };
                                                                    os::rt_free(sp_a);
                                                                    end_255__
                                                                };
                                                                os::rt_free(live_b3);
                                                                end_254__
                                                            };
                                                            os::rt_free(ran_cnt);
                                                            end_253__
                                                        };
                                                        os::rt_free(sp1);
                                                        end_252__
                                                    };
                                                    os::rt_free(sp0);
                                                    end_251__
                                                };
                                                os::rt_free(raw_ring);
                                                end_250__
                                            };
                                            os::rt_free(live_run);
                                            end_249__
                                        };
                                        os::rt_free(seen_help);
                                        end_248__
                                    };
                                    os::rt_free(seen_exec);
                                    end_247__
                                };
                                os::rt_free(live_meta);
                                end_240__
                            };
                            os::rt_free(live_b);
                            end_239__
                        };
                        os::rt_free(live_a);
                        end_238__
                    };
                    os::rt_free(d1_stamps);
                    end_237__
                };
                os::rt_free(d1_ring);
                end_236__
            };
            os::rt_free(inj_ring);
            end_235__
        };
        os::rt_free(page.addr());
        end_234__
    });
}

/// `pool_spawn_room_on` deducts the union of token holders, live booting slots, and live idle
/// detached carriers (`pool_worker_available`) so parked/waking carriers are reused instead of
/// triggering extra spawns, while excluding blocked, deep-parked, waiting, dead, and out-of-width
/// slots as well as slot 0 when it holds no token.
#[test]
fn pool_spawn_room_on_deducts_live_idle_and_waking_detached_carriers_without_double_counting() {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(unwind_zero_buf(POOL_PAGE_BYTES)) };
        let end_258__ = {
            page.w32(POOL_STATE_OFF)
                .store(POOL_RUNNING, rt::sync::Ordering::Release);
            pool_st(page.word(POOL_WIDTH_OFF), 8);
            pool_st(page.word(POOL_TARGET_OFF), 4);
            pool_st(page.word(POOL_SPAWNED_OFF), 4);
            let d1: Dq = page_deque_at(page, 1);
            // Slot 0 holds P; slots 1..3 are idle with neither POOL_BOOTING_OFF nor POOL_PARKED_OFF set
            // (modeling freshly woken carriers before their next pool_p_take): zero spawn room.
            page.w64(POOL_P_MASK_OFF)
                .store(1, rt::sync::Ordering::SeqCst);
            assert_eq!(pool_spawn_room_on(page, 4, 4, 8), 0);
            // Blocked (DQ_RUNNING after releasing P), deep-parked, and dead detached slots are excluded.
            d1.w64(DQ_BUSY)
                .store(DQ_RUNNING, rt::sync::Ordering::SeqCst);
            assert_eq!(pool_spawn_room_on(page, 4, 4, 8), 1);
            page.w64(POOL_DEEP_PARKED_OFF)
                .store(4, rt::sync::Ordering::SeqCst);
            assert_eq!(pool_spawn_room_on(page, 4, 4, 8), 2);
            page.w64(POOL_DEAD_OFF).store(8, rt::sync::Ordering::SeqCst);
            assert_eq!(pool_spawn_room_on(page, 4, 4, 8), 3);
            // A dead slot's stale booting bit is ignored; a slot waiting on a scope (DQ_WAIT_LIVE != 0)
            // is excluded even if DQ_BUSY reads DQ_IDLE.
            page.w64(POOL_BOOTING_OFF)
                .store(8, rt::sync::Ordering::SeqCst);
            assert_eq!(pool_spawn_room_on(page, 4, 4, 8), 3);
            d1.w64(DQ_WAIT_LIVE)
                .store(0x1000, rt::sync::Ordering::SeqCst);
            d1.w64(DQ_BUSY).store(DQ_IDLE, rt::sync::Ordering::SeqCst);
            assert_eq!(pool_spawn_room_on(page, 4, 4, 8), 3);
            d1.w64(DQ_WAIT_LIVE).store(0, rt::sync::Ordering::SeqCst);
            assert_eq!(pool_spawn_room_on(page, 4, 4, 8), 2);
            // An IoSlot-ready carrier yields instead of stealing/popping injector jobs, so it is excluded.
            page.w64(POOL_IOSLOT_READY_OFF)
                .store(2, rt::sync::Ordering::SeqCst);
            assert!(!pool_worker_available(page, 1));
            assert_eq!(pool_spawn_room_on(page, 4, 4, 8), 3);
            page.w64(POOL_IOSLOT_READY_OFF)
                .store(0, rt::sync::Ordering::SeqCst);
            assert!(pool_worker_available(page, 1));
            assert_eq!(pool_spawn_room_on(page, 4, 4, 8), 2);
            // Rescue dead-slot replacement honors the same idle-carrier headroom: with slot 3 dead,
            // slot 0 holding P, and slot 1 available (idle/waking), target = 2 has zero spawn room.
            // Queue 2 jobs (need = 1 with 1 available carrier) so only pool_spawn_room_on == 0 gates rescue;
            // blocking slot 1 opens room = 1 (note non-root page keeps pool_rescue_replace_dead side-effect free).
            page.w64(POOL_SPAWNED_OFF)
                .store(4, rt::sync::Ordering::SeqCst);
            page.w64(POOL_WIDTH_OFF)
                .store(4, rt::sync::Ordering::SeqCst);
            page.w64(POOL_TARGET_OFF)
                .store(2, rt::sync::Ordering::SeqCst);
            page.w64(INJ_TAIL_OFF).store(2, rt::sync::Ordering::SeqCst);
            assert_eq!(pool_need_spawn_on(page, 4), 1);
            assert_eq!(pool_spawn_room_on(page, 2, 4, 4), 0);
            pool_rescue_replace_dead(page);
            assert_eq!(pool_ld(page.word(POOL_RESPAWNS_OFF)), 0);
            d1.w64(DQ_BUSY)
                .store(DQ_RUNNING, rt::sync::Ordering::SeqCst);
            assert_eq!(pool_spawn_room_on(page, 2, 4, 4), 1);
            d1.w64(DQ_BUSY).store(DQ_IDLE, rt::sync::Ordering::SeqCst);
            page.w64(INJ_TAIL_OFF).store(0, rt::sync::Ordering::SeqCst);
            page.w64(POOL_WIDTH_OFF)
                .store(8, rt::sync::Ordering::SeqCst);
            page.w64(POOL_TARGET_OFF)
                .store(4, rt::sync::Ordering::SeqCst);
            // A carrier holding both its P bit and its POOL_BOOTING_OFF bit during handover is counted once.
            page.w64(POOL_P_MASK_OFF)
                .store(1 | 2, rt::sync::Ordering::SeqCst);
            page.w64(POOL_BOOTING_OFF)
                .store(2, rt::sync::Ordering::SeqCst);
            assert_eq!(pool_spawn_room_on(page, 4, 4, 8), 2);
            // Slots at or above `width` are excluded (exiting on shrink); slot 0 without P is never counted.
            page.w64(POOL_P_MASK_OFF)
                .store(1, rt::sync::Ordering::SeqCst);
            page.w64(POOL_BOOTING_OFF)
                .store(0, rt::sync::Ordering::SeqCst);
            page.w64(POOL_DEEP_PARKED_OFF)
                .store(0, rt::sync::Ordering::SeqCst);
            page.w64(POOL_DEAD_OFF).store(0, rt::sync::Ordering::SeqCst);
            assert_eq!(pool_spawn_room_on(page, 4, 4, 1), 3);
            assert_eq!(pool_spawn_room_on(page, 4, 4, 2), 2);
            page.w64(POOL_P_MASK_OFF)
                .store(0, rt::sync::Ordering::SeqCst);
            assert_eq!(pool_spawn_room_on(page, 1, 1, 8), 1);
            assert_eq!(pool_spawn_room_on(page, 2, 0, 8), 2);
            Ok(())
        };
        os::rt_free(page.addr());
        end_258__
    });
}

pub(crate) fn spawn_room_burst_scenario(width: u64) -> i32 {
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let page: Page =
        unsafe { Page::at(os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire)) };
    if page.is_none() {
        return 11;
    }
    let mut acc: u64 = 0;
    let mut peak_sp: u64 = 0;
    for wave in 0u64..12 {
        let wsum: u64 = {
            let off__ = os::on_pool();
            rt::tasks::scope(|scope_260__| {
                let mut jobs: Vec<rt::tasks::Task<'_, Result<u64, std::convert::Infallible>>> =
                    Vec::with_capacity(1500);
                for i in 0u64..1500 {
                    let v: u64 = wave.wrapping_mul(1500).wrapping_add(i) ^ 0x9E37_79B9_7F4A_7C15;
                    let job: rt::tasks::Task<'_, Result<u64, std::convert::Infallible>> =
                        scope_260__.fork(move || -> Result<_, std::convert::Infallible> {
                            Ok((v >> 13u64) ^ (v << 7u64))
                        });
                    jobs.push(job);
                    let sp_f: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
                    if sp_f > peak_sp {
                        peak_sp = sp_f;
                    }
                }
                let mut s: u64 = 0;
                for job in jobs {
                    s = s ^ rt::sure(job.join());
                    let sp_j: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
                    if sp_j > peak_sp {
                        peak_sp = sp_j;
                    }
                }
                s
            })
        };
        acc = acc ^ wsum;
        let sp_w: u64 = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::Acquire);
        if sp_w > peak_sp {
            peak_sp = sp_w;
        }
    }
    let _ = std::hint::black_box::<u64>(acc);
    // Slot 0 plus at most `width` detached carriers (+1 margin for a single transient transition).
    if peak_sp > width.wrapping_add(2) {
        return 12;
    }
    0
}

pub(crate) fn spawn_room_burst_run_child(width: u64) -> Result<i32, Errno> {
    if !cfg!(target_os = "linux") && !cfg!(target_os = "macos") {
        return Ok(0);
    }
    assert_eq!(
        (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)),
        0
    );
    {
        let pid: i32 = a17_wait_unwind_child::fork();
        assert!(pid >= 0);
        if pid == 0 {
            let _ = a17_wait_unwind_child::alarm(30);
            let code: i32 = if sync02_fresh_pool(width) != width {
                10
            } else {
                spawn_room_burst_scenario(width)
            };
            a17_wait_unwind_child::exit_now(code);
        }
        let mut st = SpawnStatus { value: 0 };
        loop {
            let got: Attempt<i32> = match 'try_264: {
                Ok(Attempt::Done(
                    match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_264 Err(e),
                    },
                ))
            } {
                Ok(v) => v,
                Err(Errno { code }) => rt::os::interrupted::<i32>(code),
            };
            if matches!(rt::os::settle(got)?, Some(_)) {
                break;
            }
        }
        assert_eq!((st.value & 127), 0);
        Ok((st.value >> 8) & 255)
    }
}

#[test]
fn cpu_bound_fork_join_bursts_do_not_spawn_carriers_past_the_pool_target() {
    rt::testing::check(|| {
        for &w in [1u64, 2u64, 4u64].iter() {
            assert_eq!(spawn_room_burst_run_child(w)?, 0);
        }
        Ok(())
    });
}

/// `dq_read_stamped` and `scope_take_pending_box_for` freeze raw first capture words (inline and
/// spilled mirror) through `FrozenCell` / `pool_freeze_word_at` before returning or branching.
#[test]
fn dq_read_stamped_and_scope_take_pending_box_for_freeze_raw_first_capture_words() {
    rt::testing::check(|| {
        // SAFETY: the number is a slot of a ring.
        let slot: Slot = unsafe { Slot::at(os::rt_alloc(64)) };
        let st_a: u64 = os::rt_alloc(8);
        let penv: u64 = os::rt_alloc(64);
        let pcell: u64 = os::rt_alloc(24);
        assert!(!slot.is_none() && st_a != 0 && penv != 0 && pcell != 0);
        let end_266__ = {
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            unsafe { Word::at(st_a) }
                .r64()
                .store(7, rt::sync::Ordering::Release);
            pool_st(slot.word(JOB_CODE), 42);
            pool_st(slot.word(JOB_LIVE), 0x1000);
            // Short packet (pay < 8): returns 0 without reading JOB_ENV as a cell word.
            pool_st(slot.word(JOB_PAY), job_pack_pay(4, 0));
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            let (_, st0, c0) = dq_read_stamped(slot, unsafe { Word::at(st_a) });
            assert!(st0 == 7 && c0 == 0);
            // Inline packet with partially initialized first word, then exact 64-bit round-trip.
            pool_st(slot.word(JOB_PAY), job_pack_pay(16, 0));
            // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
            unsafe { os::set_byte(slot.word(JOB_ENV).addr(), 0, 0x5A) };
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            let (_, st1, c1) = dq_read_stamped(slot, unsafe { Word::at(st_a) });
            let _ = std::hint::black_box::<u64>(if c1 == 0x1234 { 1 } else { 0 });
            assert_eq!(st1, 7);
            slot.w64(JOB_ENV)
                .store(0xDEAD_BEEF_CAFE_BABE, rt::sync::Ordering::Relaxed);
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            let (_, st2, c2) = dq_read_stamped(slot, unsafe { Word::at(st_a) });
            assert!(st2 == 7 && c2 == 0xDEAD_BEEF_CAFE_BABE);
            // Spilled packet with partially initialized mirror word at JOB_ENV + 8, then exact round-trip.
            pool_st(slot.word(JOB_PAY), job_pack_pay(64, 0));
            slot.w64(JOB_ENV)
                .store(0xBAD0_0000, rt::sync::Ordering::Relaxed);
            // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
            unsafe { os::set_byte(slot.word(JOB_ENV + 8).addr(), 0, 0x7E) };
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            let (_, st3, c3) = dq_read_stamped(slot, unsafe { Word::at(st_a) });
            let _ = std::hint::black_box::<u64>(if c3 == 0x5678 { 1 } else { 0 });
            assert_eq!(st3, 7);
            slot.w64(JOB_ENV + 8)
                .store(0x0123_4567_89AB_CDEF, rt::sync::Ordering::Relaxed);
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            let (_, st4, c4) = dq_read_stamped(slot, unsafe { Word::at(st_a) });
            assert!(st4 == 7 && c4 == 0x0123_4567_89AB_CDEF);
            // scope_take_pending_box_for with partially initialized env[0] (rejected deterministically via
            // cancel mismatch even if env[0] happened to equal pcell), then exact match.
            let saved_depth: u64 = os::tls_get(TLS_EXPORT_DEPTH);
            let saved_box: u64 = os::tls_get(TLS_PENDING_BOX);
            let saved_drop: u64 = os::tls_get(TLS_PENDING_DROP);
            let end_267__ = {
                let cancel: u64 = 0x3000;
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(pcell + 16) }.r64().set(0);
                // SAFETY: the source has at least as many bytes as the job says, and the target was made with room for them.
                unsafe { os::set_byte(penv, 0, 0xA5) };
                os::tls_set(TLS_EXPORT_DEPTH, 1);
                os::tls_set(TLS_PENDING_BOX, pcell);
                os::tls_set(TLS_PENDING_DROP, 0x777);
                assert!(scope_take_pending_box_for(cancel, penv, 16) == (0, 0));
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(penv) }.r64().set(pcell);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(pcell + 16) }.r64().set(cancel);
                assert!(scope_take_pending_box_for(cancel, penv, 16) == (pcell, 0x777));
                Ok(())
            };
            {
                os::tls_set(TLS_EXPORT_DEPTH, saved_depth);
                os::tls_set(TLS_PENDING_BOX, saved_box);
                os::tls_set(TLS_PENDING_DROP, saved_drop);
            }
            end_267__
        };
        {
            os::rt_free(pcell);
            os::rt_free(penv);
            os::rt_free(st_a);
            os::rt_free(slot.addr());
        }
        end_266__
    });
}

#[test]
fn multi_slot_wake_helpers_coalesce_inj_wait_wake_off_to_a_single_broadcast() {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(unwind_zero_buf(POOL_PAGE_BYTES)) };
        assert!(!page.is_none());
        let end_268__ = {
            page.w64(POOL_WIDTH_OFF)
                .store(4, rt::sync::Ordering::Release);
            page.w64(POOL_SPAWNED_OFF)
                .store(4, rt::sync::Ordering::Release);
            page.w32(INJ_EXT_WAITERS_OFF)
                .store(1, rt::sync::Ordering::SeqCst);
            page.w32(INJ_WAIT_WAKE_OFF)
                .store(0, rt::sync::Ordering::SeqCst);
            // 1. pool_wake_migrated_on with two deep-parked slots + parked slot 0 broadcasts once.
            page.w64(POOL_DEEP_PARKED_OFF)
                .store((1u64 << 1u64) | (1u64 << 2u64), rt::sync::Ordering::SeqCst);
            page.w64(POOL_PARKED_OFF)
                .store(1, rt::sync::Ordering::SeqCst);
            pool_wake_migrated_on(page, true);
            assert_eq!(
                page_deque_at(page, 0)
                    .w32(DQ_WAKE)
                    .load(rt::sync::Ordering::Acquire),
                1
            );
            assert_eq!(
                page_deque_at(page, 1)
                    .w32(DQ_WAKE)
                    .load(rt::sync::Ordering::Acquire),
                1
            );
            assert_eq!(
                page_deque_at(page, 2)
                    .w32(DQ_WAKE)
                    .load(rt::sync::Ordering::Acquire),
                1
            );
            assert_eq!(
                page.w32(INJ_WAIT_WAKE_OFF)
                    .load(rt::sync::Ordering::Acquire),
                1
            );
            // 2. pool_full_wake_deep_on with two deep-parked slots broadcasts once; empty mask skips it.
            pool_full_wake_deep_on(page);
            assert_eq!(
                page_deque_at(page, 1)
                    .w32(DQ_WAKE)
                    .load(rt::sync::Ordering::Acquire),
                2
            );
            assert_eq!(
                page_deque_at(page, 2)
                    .w32(DQ_WAKE)
                    .load(rt::sync::Ordering::Acquire),
                2
            );
            assert_eq!(
                page.w32(INJ_WAIT_WAKE_OFF)
                    .load(rt::sync::Ordering::Acquire),
                2
            );
            page.w64(POOL_DEEP_PARKED_OFF)
                .store(0, rt::sync::Ordering::SeqCst);
            pool_full_wake_deep_on(page);
            assert_eq!(
                page.w32(INJ_WAIT_WAKE_OFF)
                    .load(rt::sync::Ordering::Acquire),
                2
            );
            // 3. pool_wake_migrated_on with zero parked/deep slots still broadcasts once to external waiters.
            page.w64(POOL_PARKED_OFF)
                .store(0, rt::sync::Ordering::SeqCst);
            pool_wake_migrated_on(page, false);
            assert_eq!(
                page.w32(INJ_WAIT_WAKE_OFF)
                    .load(rt::sync::Ordering::Acquire),
                3
            );
            Ok(())
        };
        os::rt_free(page.addr());
        end_268__
    });
}

#[test]
fn pool_rollback_hole_body_recovers_a_dead_slot_trapped_before_pool_booting_off_is_set() {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(r5_zero_buf(POOL_PAGE_BYTES)) };
        let end_269__ = {
            page.w64(BLK_BUDGET_OFF)
                .store(8, rt::sync::Ordering::SeqCst);
            assert!(pool_budget_try_reserve_slot(page, 2));
            pool_st(page.word(POOL_DEAD_OFF), 4);
            pool_st(page.word(POOL_BOOTING_OFF), 0);
            let rb: u64 = r5_zero_buf(64);
            let end_270__ = {
                page_deque_at(page, 2)
                    .w64(DQ_GEN)
                    .store(1, rt::sync::Ordering::SeqCst);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(rb + 8) }.r64().set(1);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(rb + 16) }.r64().set(2);
                // SAFETY: the caller keeps the record in its frame until this returns, or gives 0.
                pool_rollback_hole_body(page, unsafe { Env::at(rb) });
                assert!((pr2937_ld(page.word(POOL_DEAD_OFF).addr()) & 4) != 0);
                assert_eq!((pr2937_ld(page.word(POOL_BOOTING_OFF).addr()) & 4), 0);
                assert_eq!(pr2937_ld(page.word(BLK_BUDGET_USED_OFF).addr()), 0);
                assert_eq!(pr2937_ld(page.word(POOL_REPLACE_PENDING_OFF).addr()), 1);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                assert_eq!(unsafe { Word::at(rb + 16) }.r64().get(), 0);
                // Stale generation (another takeover already bumped DQ_GEN) must leave the live slot intact.
                assert!(pool_budget_try_reserve_slot(page, 2));
                pool_st(page.word(POOL_DEAD_OFF), 0);
                pool_st(page.word(POOL_BOOTING_OFF), 4);
                page_deque_at(page, 2)
                    .w64(DQ_GEN)
                    .store(2, rt::sync::Ordering::SeqCst);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(rb + 8) }.r64().set(1);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(rb + 16) }.r64().set(2);
                // SAFETY: the caller keeps the record in its frame until this returns, or gives 0.
                pool_rollback_hole_body(page, unsafe { Env::at(rb) });
                assert_eq!((pr2937_ld(page.word(POOL_DEAD_OFF).addr()) & 4), 0);
                assert!((pr2937_ld(page.word(POOL_BOOTING_OFF).addr()) & 4) != 0);
                assert_eq!(pr2937_ld(page.word(BLK_BUDGET_USED_OFF).addr()), 1);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                assert_eq!(unsafe { Word::at(rb + 16) }.r64().get(), 0);
                Ok(())
            };
            os::rt_free(rb);
            end_270__
        };
        os::rt_free(page.addr());
        end_269__
    });
}

/// Wait (up to `2 s`) for `*addr == want`, returning `true` when observed.
pub(crate) fn spawn_nh_wait_u32(addr: u64, want: u32) -> bool {
    let t0: u64 = os::monotonic_ns();
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    while unsafe { Word::at(addr) }
        .r32()
        .load(rt::sync::Ordering::Acquire)
        != want
    {
        if sub_sat_u64(os::monotonic_ns(), t0) >= 2_000_000_000 {
            return false;
        }
        pool_spin_pause(0);
    }
    true
}

/// Regression: contending on `POOL_SPAWN_LOCK_OFF` (via `pool_fork` -> `pool_wake_or_spawn_on`)
/// or `SCOPE_META_LOCK_OFF` (via `scope_box_mark_cancelled_at`) must park hint-free without
/// releasing the waiter's `POOL_P_MASK_OFF` bit, bumping `DQ_BLK_GEN` odd, or flagging
/// `POOL_SPAWN_DIRTY_OFF` (which previously caused a self-amplifying carrier spawn cascade).
pub(crate) fn spawn_lock_no_hint_child() -> i32 {
    if sync02_fresh_pool(2) != 2 {
        return 0;
    }
    if !pool_running() || pool_ld(pool_at(POOL_WIDTH_OFF)) < 3 {
        return 0;
    }
    // SAFETY: both names are for the same words, and the second record is not larger.
    let page: Page = unsafe { Page::at(pool_at(0).addr()) };
    // Leave the budget no room for the rescue thread ([[pool_rescue_budget_ok]]), which could independently
    // flag POOL_SPAWN_DIRTY_OFF during phase 1.
    pool_st(
        page.word(BLK_BUDGET_OFF),
        pool_ld(page.word(POOL_BASE_CAP_OFF)).max(pool_ld(page.word(POOL_WIDTH_OFF))) + 1,
    );
    if !pool_ensure_first_worker_on(page) {
        return retakep_exit_now(70);
    }
    // Shared words: [0]=live_w, [8]=live_d, [16]=w_slot (slot+1), [24]=go_spawn, [32]=go_meta, [40]=meta_ready, [48]=meta_done, [56]=nap_word (u32, never woken).
    let st: u64 = r5_zero_buf(64);
    if st == 0 {
        return retakep_exit_now(71);
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(st) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(st + 8) }
        .r64()
        .store(1, rt::sync::Ordering::SeqCst);
    let (dcode, denv, dpay) = os::parts(Box::leak(Box::new(move || {})));
    let (wcode, wenv, wpay) = os::parts(Box::leak(Box::new(move || {
        let me: u64 = pool_slot_peek(page);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(st + 16) }
            .r64()
            .store(me + 1, rt::sync::Ordering::Release);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        while unsafe { Word::at(st + 24) }
            .r64()
            .load(rt::sync::Ordering::Acquire)
            == 0
        {
            pool_spin_pause(0);
        }
        // With slot 0's P released (held = 1 < target = 2) and spawned = 2 < width,
        // `pool_fork` enters `pool_wake_or_spawn_on(..., false)` and contends on POOL_SPAWN_LOCK_OFF.
        if !pool_fork(st + 8, dcode, denv, dpay) {
            pool_run_inline(st + 8, dcode, denv, dpay);
        }
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(st + 40) }
            .r64()
            .store(1, rt::sync::Ordering::Release);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        while unsafe { Word::at(st + 32) }
            .r64()
            .load(rt::sync::Ordering::Acquire)
            == 0
        {
            pool_spin_pause(0);
        }
        scope_box_mark_cancelled_at(page, 0x1000, 0x2000);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(st + 48) }
            .r64()
            .store(1, rt::sync::Ordering::Release);
    })));
    if dcode == 0 || wcode == 0 {
        os::rt_free(st);
        return retakep_exit_now(72);
    }
    if !pool_fork(st, wcode, wenv, wpay) {
        return retakep_exit_now(73);
    }
    let t0: u64 = os::monotonic_ns();
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    while unsafe { Word::at(st + 16) }
        .r64()
        .load(rt::sync::Ordering::Acquire)
        == 0
    {
        if sub_sat_u64(os::monotonic_ns(), t0) >= 2_000_000_000 {
            return retakep_exit_now(74);
        }
        pool_spin_pause(0);
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    let w_slot: u64 = unsafe { Word::at(st + 16) }
        .r64()
        .load(rt::sync::Ordering::Acquire)
        - 1;
    if w_slot == 0 || w_slot >= POOL_MAX_SLOTS {
        return retakep_exit_now(75);
    }
    let w_bit: u64 = 1u64 << w_slot;
    let bg_a: u64 = page_deque_at(page, w_slot).word(DQ_BLK_GEN).addr();
    // 1. Contend on POOL_SPAWN_LOCK_OFF with slot 0's P released so worker must try to spawn.
    mutex_lock_no_hint_at(
        page.w32(POOL_SPAWN_LOCK_OFF),
        page.w64(POOL_SPAWN_OWNER_OFF),
    );
    page.w32(POOL_SPAWN_DIRTY_OFF)
        .store(0, rt::sync::Ordering::SeqCst);
    let _ = pool_p_give(page, 0);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    let bg1: u64 = unsafe { Word::at(bg_a) }
        .r64()
        .load(rt::sync::Ordering::SeqCst);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(st + 24) }
        .r64()
        .store(1, rt::sync::Ordering::Release);
    let rc1: i32 = if !spawn_nh_wait_u32(page.word(POOL_SPAWN_LOCK_OFF).addr(), 2) {
        76
    } else {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        park_u32_timeout(unsafe { Word::at(st + 56) }.r32(), 0u32, 20_000_000u64, 0);
        if (page.w64(POOL_P_MASK_OFF).load(rt::sync::Ordering::SeqCst) & w_bit) == 0 {
            77
        } else if
        /* SAFETY: a word of the test, or of a pool that the test made, and the test keeps it. */
        unsafe { Word::at(bg_a) }
            .r64()
            .load(rt::sync::Ordering::SeqCst)
            != bg1
        {
            78
        } else if page
            .w32(POOL_SPAWN_DIRTY_OFF)
            .load(rt::sync::Ordering::SeqCst)
            != 0
        {
            79
        } else {
            0
        }
    };
    mutex_unlock_at(
        page.w32(POOL_SPAWN_LOCK_OFF),
        page.w64(POOL_SPAWN_OWNER_OFF),
    );
    if rc1 != 0 {
        return retakep_exit_now(rc1);
    }
    let t1: u64 = os::monotonic_ns();
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    while unsafe { Word::at(st + 40) }
        .r64()
        .load(rt::sync::Ordering::Acquire)
        == 0
    {
        if sub_sat_u64(os::monotonic_ns(), t1) >= 2_000_000_000 {
            return retakep_exit_now(80);
        }
        pool_spin_pause(0);
    }
    // Full generation comparison after acquisition catches any enter_blocking/exit_blocking pair (+2).
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if unsafe { Word::at(bg_a) }
        .r64()
        .load(rt::sync::Ordering::SeqCst)
        != bg1
    {
        return retakep_exit_now(84);
    }
    // 2. Contend on SCOPE_META_LOCK_OFF.
    mutex_lock_no_hint_at(
        page.w32(SCOPE_META_LOCK_OFF),
        page.w64(SCOPE_META_OWNER_OFF),
    );
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    let bg2: u64 = unsafe { Word::at(bg_a) }
        .r64()
        .load(rt::sync::Ordering::SeqCst);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(st + 32) }
        .r64()
        .store(1, rt::sync::Ordering::Release);
    let rc2: i32 = if !spawn_nh_wait_u32(page.word(SCOPE_META_LOCK_OFF).addr(), 2) {
        81
    } else {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        park_u32_timeout(unsafe { Word::at(st + 56) }.r32(), 0u32, 20_000_000u64, 0);
        if (page.w64(POOL_P_MASK_OFF).load(rt::sync::Ordering::SeqCst) & w_bit) == 0 {
            82
        } else if
        /* SAFETY: a word of the test, or of a pool that the test made, and the test keeps it. */
        unsafe { Word::at(bg_a) }
            .r64()
            .load(rt::sync::Ordering::SeqCst)
            != bg2
        {
            83
        } else {
            0
        }
    };
    mutex_unlock_at(
        page.w32(SCOPE_META_LOCK_OFF),
        page.w64(SCOPE_META_OWNER_OFF),
    );
    if rc2 != 0 {
        return retakep_exit_now(rc2);
    }
    let t2: u64 = os::monotonic_ns();
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    while unsafe { Word::at(st + 48) }
        .r64()
        .load(rt::sync::Ordering::Acquire)
        == 0
    {
        if sub_sat_u64(os::monotonic_ns(), t2) >= 2_000_000_000 {
            return retakep_exit_now(85);
        }
        pool_spin_pause(0);
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if unsafe { Word::at(bg_a) }
        .r64()
        .load(rt::sync::Ordering::SeqCst)
        != bg2
    {
        return retakep_exit_now(86);
    }
    pool_wait(st, 0, 1);
    pool_wait(st + 8, 0, 1);
    os::rt_free(st);
    0
}

#[test]
fn contended_pool_spawn_lock_and_scope_meta_lock_keep_waiter_p_token_and_do_not_flag_dirty() {
    rt::testing::check(|| {
        assert_eq!(
            (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)),
            0
        );
        {
            let pid: i32 = a17_wait_unwind_child::fork();
            assert!(pid >= 0);
            if pid == 0 {
                let _ = a17_wait_unwind_child::alarm(15);
                a17_wait_unwind_child::exit_now(spawn_lock_no_hint_child());
            }
            let mut st = SpawnStatus { value: 0 };
            loop {
                let got: Attempt<i32> = match 'try_278: {
                    Ok(Attempt::Done(
                        match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_278 Err(e),
                        },
                    ))
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => rt::os::interrupted::<i32>(code),
                };
                if matches!(rt::os::settle(got)?, Some(_)) {
                    break;
                }
            }
            assert!((st.value & 127) == 0 && ((st.value >> 8) & 255) == 0);
            Ok(())
        }
    });
}

#[test]
fn cpu_max_parse_keepalive_encoding_and_pool_apply_ctl_target_clamping() {
    rt::testing::check(|| {
        assert_eq!(cpu_max_parse(b"max 100000\n").0, 0);
        assert!(cpu_max_parse(b"200000 100000\n") == (200_000, 100_000));
        assert!(cpu_max_parse(b"  150000   100000  \n") == (150_000, 100_000));
        assert!(cpu_max_parse(b"50000\n") == (50_000, 100_000));
        assert_eq!(cpu_max_parse(b"0 100000\n").0, 0);
        assert_eq!(cpu_max_parse(b"100000 0\n").0, 0);
        assert_eq!(cpu_max_parse(b"100000 100000 extra\n").0, 0);
        assert_eq!(cpu_max_parse(b"50000\njunk").0, 0);
        assert_eq!(cpu_max_parse(b"maxx 100000\n").0, 0);
        assert_eq!(cpu_max_parse(b"").0, 0);
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(r5_zero_buf(POOL_PAGE_BYTES)) };
        let end_279__ = 'defer_279: {
            assert_eq!(pool_keepalive_ns_on(page), CARRIER_IDLE_NS);
            page.w64(POOL_KEEPALIVE_NS_OFF)
                .store(pool_keepalive_encode(0), rt::sync::Ordering::Release);
            assert_eq!(pool_keepalive_ns_on(page), CARRIER_IDLE_MIN_NS);
            page.w64(POOL_KEEPALIVE_NS_OFF)
                .store(pool_keepalive_encode(500_000), rt::sync::Ordering::Release);
            assert_eq!(pool_keepalive_ns_on(page), CARRIER_IDLE_MIN_NS);
            page.w64(POOL_KEEPALIVE_NS_OFF).store(
                pool_keepalive_encode(5_000_000),
                rt::sync::Ordering::Release,
            );
            assert_eq!(pool_keepalive_ns_on(page), 5_000_000);
            page.w64(POOL_KEEPALIVE_NS_OFF)
                .store(pool_keepalive_encode(u64::MAX), rt::sync::Ordering::Release);
            assert_eq!(pool_keepalive_ns_on(page), CARRIER_IDLE_NS);
            // Encoded 0 ns parks for at least CARRIER_IDLE_MIN_NS (no busy-spin or infinite park).
            page.w64(POOL_WIDTH_OFF)
                .store(8, rt::sync::Ordering::Release);
            page.w64(POOL_SPAWNED_OFF)
                .store(5, rt::sync::Ordering::Release);
            page.w64(POOL_BASE_TARGET_OFF)
                .store(2, rt::sync::Ordering::Release);
            page.w64(POOL_TARGET_OFF)
                .store(2, rt::sync::Ordering::Release);
            page.w64(POOL_KEEPALIVE_NS_OFF)
                .store(pool_keepalive_encode(0), rt::sync::Ordering::Release);
            let t0: u64 = os::monotonic_ns();
            assert!(pool_park_idle_on(page, 3));
            {
                assert!(sub_sat_u64(os::monotonic_ns(), t0) >= CARRIER_IDLE_MIN_NS);
            }
            // pool_apply_ctl_target_with shrinks and recovers within base_target without mutating base_target.
            page.w64(POOL_BASE_TARGET_OFF)
                .store(4, rt::sync::Ordering::Release);
            page.w64(POOL_TARGET_OFF)
                .store(2, rt::sync::Ordering::Release);
            assert!(!pool_apply_ctl_target_with(page, 1, 0, false));
            assert!(pool_target_on(page) == 1 && pool_ld(page.word(POOL_BASE_TARGET_OFF)) == 4);
            assert!(pool_apply_ctl_target_with(page, 8, 0, false));
            assert!(pool_target_on(page) == 4 && pool_ld(page.word(POOL_BASE_TARGET_OFF)) == 4);
            // Explicit limit caps target even below base_target.
            assert!(!pool_apply_ctl_target_with(page, 4, 2, false));
            assert_eq!(pool_target_on(page), 2);
            // An explicit limit stays whatever the CPU quota says, and comes back after a failed spawn cut it.
            assert!(!pool_apply_ctl_target_with(page, 1, 2, false));
            assert_eq!(pool_target_on(page), 2);
            page.w64(POOL_TARGET_OFF)
                .store(1, rt::sync::Ordering::Release);
            assert!(pool_apply_ctl_target_with(page, 1, 2, false));
            assert_eq!(pool_target_on(page), 2);
            // Active EAGAIN spawn backoff skips controller resize.
            page.w64(POOL_SPAWN_RETRY_NS_OFF)
                .store(123, rt::sync::Ordering::Release);
            assert!(!pool_apply_ctl_target_with(page, 1, 0, false));
            assert_eq!(pool_target_on(page), 2);
            // Quota narrowing at startup requires rescue-thread headroom (budget == 0 or budget > cap + 1)
            // so tiny budgets (e.g. pids.max=16 -> budget=4, cap=4) cannot strand target at 1 without Clotmon.
            assert!(pool_rescue_budget_has_room(0, 64));
            assert!(!pool_rescue_budget_has_room(4, 4) && !pool_rescue_budget_has_room(5, 5));
            assert!(
                pool_rescue_budget_has_room(6, 4)
                    && !pool_rescue_budget_has_room(u64::MAX, u64::MAX)
            );
            {
                assert_eq!(pool_initial_want(4, 0, 1, 4, pool_cap_for_budget(4)), 4);
                assert_eq!(pool_initial_want(4, 0, 1, 5, pool_cap_for_budget(5)), 4);
                assert_eq!(pool_initial_want(4, 0, 1, 6, pool_cap_for_budget(6)), 1);
                assert_eq!(pool_initial_want(4, 0, 2, 6, pool_cap_for_budget(6)), 2);
                assert_eq!(pool_initial_want(4, 0, 1, 0, 4), 1);
                assert_eq!(pool_initial_want(4, 3, 1, 6, pool_cap_for_budget(6)), 3);
            }
            // pool_start_init_body honors a pre-existing tighter BLK_BUDGET_OFF when deciding quota narrowing.
            {
                let sp: u64 = r5_zero_buf(POOL_PAGE_BYTES);
                let out_b: u64 = r5_zero_buf(32);
                {
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    unsafe { Word::at(sp + BLK_BUDGET_OFF) }
                        .r64()
                        .store(4, rt::sync::Ordering::Release);
                    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back. the caller keeps the record in its frame until this returns, or gives 0.
                    pool_start_init_body(unsafe { Page::at(sp) }, 4, 0, 1, 6, 4, unsafe {
                        Env::at(out_b)
                    });
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it. the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                    assert!(
                        unsafe { Word::at(out_b) }.r64().get() == 4
                            && pool_target_on(unsafe { Page::at(sp) }) == 4
                    );
                }
                {
                    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                    let r0: u64 = page_deque_at(unsafe { Page::at(sp) }, 0).w64(DQ_RING).get();
                    if r0 != 0 {
                        os::pool_ring_free(r0, RING_BLOCK_BYTES);
                    }
                    os::rt_free(out_b);
                    os::rt_free(sp);
                }
            }
            // Narrow-to-one probe predicate, cold-line layout, epoch sleep clamp, and synthetic-page guard.
            assert!(
                POOL_WIDTH_PROBE_OFF == POOL_KEEPALIVE_NS_OFF + 8
                    && POOL_WIDTH_PROBE_OFF + 4 <= POOL_SLOT_STATS_OFF
            );
            page.w64(POOL_BASE_TARGET_OFF)
                .store(0, rt::sync::Ordering::Release);
            page.w64(POOL_TARGET_OFF)
                .store(1, rt::sync::Ordering::Release);
            assert!(!pool_narrowed_to_one_with(page, 0));
            page.w64(POOL_BASE_TARGET_OFF)
                .store(1, rt::sync::Ordering::Release);
            assert!(!pool_narrowed_to_one_with(page, 0));
            page.w64(POOL_BASE_TARGET_OFF)
                .store(4, rt::sync::Ordering::Release);
            page.w64(POOL_TARGET_OFF)
                .store(2, rt::sync::Ordering::Release);
            assert!(!pool_narrowed_to_one_with(page, 0));
            page.w64(POOL_TARGET_OFF)
                .store(1, rt::sync::Ordering::Release);
            page.w64(POOL_WIDTH_OFF)
                .store(8, rt::sync::Ordering::Release);
            page.w64(POOL_SPAWNED_OFF)
                .store(1, rt::sync::Ordering::Release);
            page.w64(POOL_DEAD_OFF)
                .store(0, rt::sync::Ordering::Release);
            assert!(!pool_narrowed_to_one_with(page, 1));
            assert!(pool_narrowed_to_one_with(page, 0) && pool_narrowed_to_one_with(page, 4));
            // Synthetic non-root page is never flagged or woken by pool_width_nudge_narrow.
            page.w64(POOL_PAGE_GEN_OFF)
                .store(1, rt::sync::Ordering::Release);
            page.w32(POOL_WIDTH_PROBE_OFF)
                .store(0, rt::sync::Ordering::SeqCst);
            pool_width_nudge_narrow(page);
            assert_eq!(
                page.w32(POOL_WIDTH_PROBE_OFF)
                    .load(rt::sync::Ordering::SeqCst),
                0
            );
            // No live detached capacity disables narrow watch.
            page.w64(POOL_WIDTH_OFF)
                .store(2, rt::sync::Ordering::Release);
            page.w64(POOL_SPAWNED_OFF)
                .store(2, rt::sync::Ordering::Release);
            page.w64(POOL_DEAD_OFF)
                .store(2, rt::sync::Ordering::Release);
            assert!(!pool_narrowed_to_one_with(page, 0));
            assert_eq!(
                pool_clotmon_ctl_sleep_ns(100_000_000, 100_100_000),
                1_000_000
            );
            assert_eq!(
                pool_clotmon_ctl_sleep_ns(100_000_000, 250_000_000),
                150_000_000
            );
            assert_eq!(
                pool_clotmon_ctl_sleep_ns(100_000_000, 100_000_000),
                230_000_000
            );
            assert_eq!(
                pool_clotmon_ctl_sleep_ns(100_000_000, 900_000_000),
                230_000_000
            );
            // Isolated child: on a host with >= 2 CPUs, starting a pool narrowed to target=1 below
            // base_target=2 lets pool_width() launch the rescue/Clotmon thread without spawning a carrier.
            if cpu_count() >= 2 {
                {
                    let (st, _msg) = match rt::test::child_report(|| {
                        let p: u64 = r5_zero_buf(POOL_PAGE_BYTES);
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(p + POOL_PAGE_GEN_OFF) }
                            .r64()
                            .store(7, rt::sync::Ordering::Release);
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(p + POOL_STATE_OFF) }
                            .r32()
                            .store(POOL_RUNNING, rt::sync::Ordering::Release);
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(p + POOL_WIDTH_OFF) }
                            .r64()
                            .store(8, rt::sync::Ordering::Release);
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(p + POOL_BASE_CAP_OFF) }
                            .r64()
                            .store(8, rt::sync::Ordering::Release);
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(p + POOL_SPAWNED_OFF) }
                            .r64()
                            .store(1, rt::sync::Ordering::Release);
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(p + POOL_BASE_TARGET_OFF) }
                            .r64()
                            .store(2, rt::sync::Ordering::Release);
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(p + POOL_TARGET_OFF) }
                            .r64()
                            .store(1, rt::sync::Ordering::Release);
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        unsafe { Word::at(p + BLK_BUDGET_OFF) }
                            .r64()
                            .store(0, rt::sync::Ordering::Release);
                        os::root(ROOT_POOL_LIMIT).store(0, rt::sync::Ordering::Release);
                        os::root(ROOT_POOL_PAGE).store(p, rt::sync::Ordering::SeqCst);
                        assert_eq!(rt::tasks::width(), 1);
                        assert!(pr2937_await_u64(p + POOL_RESCUE_STATE_OFF, 2, 3000));
                        assert_eq!(pr2937_ld(p + POOL_SPAWNED_OFF), 1);
                        // Wait for Clotmon to finish its initial sample and disarm (and clear the probe flag).
                        for _ in 0u64..3000 {
                            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                            if unsafe { Word::at(p + POOL_CLOTMON_ARMED_OFF) }
                                .r32()
                                .load(rt::sync::Ordering::SeqCst)
                                == CLOTMON_STATE_DISARMED
                            {
                                break;
                            }
                            pr2937_sleep_ms(1);
                        }
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        assert_eq!(
                            unsafe { Word::at(p + POOL_CLOTMON_ARMED_OFF) }
                                .r32()
                                .load(rt::sync::Ordering::SeqCst),
                            CLOTMON_STATE_DISARMED
                        );
                        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                        assert_eq!(
                            unsafe { Word::at(p + POOL_WIDTH_PROBE_OFF) }
                                .r32()
                                .load(rt::sync::Ordering::SeqCst),
                            0
                        );
                        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                        pool_rescue_stop(unsafe { Page::at(p) });
                        assert!(pr2937_await_u64(p + POOL_RESCUE_STATE_OFF, 0, 3000));
                    }) {
                        Ok(v) => v,
                        Err(e) => break 'defer_279 Err(e.into()),
                    };
                    assert_eq!(st, 0);
                }
            };
            Ok(())
        };
        os::rt_free(page.addr());
        end_279__
    });
}

#[test]
fn pool_clotmon_ctl_snap_keeps_hybrid_host_baseline_aligned_with_logical_cpus_and_preserves_quotas()
{
    rt::testing::check(|| {
        let hybrid = pool_clotmon_ctl_snap(&TelemetrySnapshot {
            logical_cpus: 18,
            perf_cpus: 6,
            now_ns: 0,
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
        });
        assert_eq!(hybrid.perf_cpus, 0);
        let (hp, hc) = effective_entitlement(&hybrid);
        assert!(hp == 18 && hc == 18_000);
        let throttled = pool_clotmon_ctl_snap(&TelemetrySnapshot {
            logical_cpus: 4,
            perf_cpus: 4,
            quota_us: 200_000,
            period_us: 100_000,
            now_ns: 0,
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
        });
        let (tp, tc) = effective_entitlement(&throttled);
        assert!(tp == 2 && tc == 2_000);
        let js = pool_clotmon_ctl_snap(&TelemetrySnapshot {
            logical_cpus: 18,
            perf_cpus: 6,
            jobserver_ceiling: 4,
            now_ns: 0,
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
        });
        let (jp, _) = effective_entitlement(&js);
        assert_eq!(jp, 4);
        Ok(())
    });
}

pub(crate) fn pool_chunk_unmap(addr: u64) {
    if addr == 0 {
        return;
    }
    {
        let _ = os::os_unmap(addr, POOL_CHUNK_BYTES);
    }
}

#[test]
fn b1024_overflow_chunks_layout_bitmasks_multi_chunk_p_token_and_dead_slot_reuse() {
    rt::testing::check(|| {
        assert!(
            POOL_CHUNKS_ACTIVE_OFF >= POOL_SLOT_STATS_OFF + POOL_SLOTS * POOL_SLOT_STATS_STRIDE
        );
        assert_eq!((POOL_CHUNKS_ACTIVE_OFF & 127), 0);
        assert!(POOL_CHUNKS_OFF == POOL_CHUNKS_ACTIVE_OFF + 128 && (POOL_CHUNKS_OFF & 127) == 0);
        assert!(POOL_CHUNKS_OFF + POOL_MAX_CHUNKS * 8 <= POOL_PAGE_BYTES);
        assert_eq!((POOL_CHUNK_BYTES & 127), 0);
        assert_eq!(POOL_MAX_SLOTS, 4096);
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(unwind_zero_buf(POOL_PAGE_BYTES)) };
        let end_282__ = {
            page.w32(POOL_STATE_OFF)
                .store(POOL_RUNNING, rt::sync::Ordering::Release);
            pool_st(page.word(POOL_WIDTH_OFF), 200);
            pool_st(page.word(POOL_TARGET_OFF), 2);
            // Before overflow chunks exist, pool_active_slots clamps synthetic width to chunk 0 (64).
            assert!(pool_chunk_count(page) == 1 && pool_active_slots(page) == POOL_SLOTS);
            assert!(!pool_ioslot_set_bind_on(page, 65, true));
            assert!(!pool_p_take(page, 65));
            // Allocate up through slot 130 (chunks 1 and 2, contiguous).
            assert!(pool_chunk_ensure_locked(page, 130));
            assert!(pool_chunk_count(page) == 3 && pool_alloc_slots(page) == 192);
            assert!(
                (pool_chunk_at(page, 1).addr() & 127) == 0
                    && (pool_chunk_at(page, 2).addr() & 127) == 0
            );
            assert!(
                pool_slot_chunk_ready(page, 64)
                    && pool_slot_chunk_ready(page, 128)
                    && pool_slot_chunk_ready(page, 130)
            );
            assert!(!pool_slot_chunk_ready(page, 192));
            let end_283__ = {
                // Per-slot TIDs, IoSlot bits, and completion stats across chunks 0, 1, 2.
                pool_st(page_tid_at(page, 65), 0x1111);
                pool_st(page_tid_at(page, 130), 0x2222);
                assert!(
                    pool_ld(page_tid_at(page, 65)) == 0x1111
                        && pool_ld(page_tid_at(page, 130)) == 0x2222
                );
                assert!(
                    pool_ioslot_set_bind_on(page, 65, true)
                        && pool_ioslot_set_ready_on(page, 65, true)
                );
                assert!(
                    pool_ioslot_should_yield_on(page, 65) && !pool_ioslot_should_yield_on(page, 1)
                );
                pool_ioslot_reset_on(page, 65);
                assert!(!pool_ioslot_should_yield_on(page, 65));
                pool_stat_completed_inc(page, 1);
                pool_stat_completed_inc(page, 65);
                pool_stat_completed_inc(page, 130);
                assert_eq!(pool_stats_completed_total(page), 3);
                // Multi-chunk P-token take/retake/give enforces target = 2 across chunk boundary.
                assert!(pool_p_take(page, 1) && pool_p_take(page, 65));
                assert_eq!(pool_p_held_seqcst(page), 2);
                assert!(pool_slot_holds_p(page, 1) && pool_slot_holds_p(page, 65));
                assert!(!pool_p_take(page, 130) && !pool_slot_holds_p(page, 130));
                pool_p_retake(page, 130);
                assert!(pool_p_held_seqcst(page) == 3 && pool_p_over(page));
                assert!(pool_p_give(page, 130) && pool_p_give(page, 65) && pool_p_give(page, 1));
                assert_eq!(pool_p_held_seqcst(page), 0);
                // Dead-slot reuse, claim_hole_slot, and publish_slot_on on slot 65.
                page.w64(POOL_SPAWNED_OFF)
                    .store(131, rt::sync::Ordering::SeqCst);
                assert!(pool_slot_mark_bit(
                    page,
                    POOL_DEAD_OFF,
                    CH_DEAD_OFF,
                    65,
                    true
                ));
                assert!(pool_slot_dead(page, 65) && !pool_slot_dead(page, 1));
                assert_eq!(pool_dead_count_on(page, 131), 1);
                assert_eq!(pool_reusable_dead_slot_locked(page, 131), 65);
                assert!(pool_claim_hole_slot(page, 65, Env::NONE));
                assert!(!pool_slot_dead(page, 65) && pool_booting_count_on(page) == 1);
                assert!(pool_budget_release_slot(page, 65));
                assert!(pool_slot_mark_bit(
                    page,
                    POOL_BOOTING_OFF,
                    CH_BOOTING_OFF,
                    65,
                    false
                ));
                // Parked wake & unwind_wake_parked_detached across chunk 1.
                assert!(pool_slot_mark_bit(
                    page,
                    POOL_PARKED_OFF,
                    CH_PARKED_OFF,
                    65,
                    true
                ));
                assert!(pool_any_parked_detached_on(page));
                assert!(pool_wake_parked_only_on(page, 0));
                assert!(!pool_any_parked_detached_on(page));
                assert_eq!(
                    page_deque_at(page, 65)
                        .w32(DQ_WAKE)
                        .load(rt::sync::Ordering::Acquire),
                    1
                );
                assert!(pool_slot_mark_bit(
                    page,
                    POOL_PARKED_OFF,
                    CH_PARKED_OFF,
                    130,
                    true
                ));
                assert!(unwind_wake_parked_detached(page, 1));
                assert_eq!(
                    page_deque_at(page, 130)
                        .w32(DQ_WAKE)
                        .load(rt::sync::Ordering::Acquire),
                    1
                );
                // 16-bit LIVE_TAG round-trip for slot 4095 preserves count, trap, and meta bits.
                let tag_max: u64 = POOL_MAX_SLOTS << LIVE_TAG_SHIFT;
                let live_v: u64 = tag_max | LIVE_META_BIT | (7u64 << LIVE_TRAP_SHIFT) | 42;
                assert_eq!(((live_v & LIVE_TAG_MASK) >> LIVE_TAG_SHIFT), POOL_MAX_SLOTS);
                assert_eq!((live_v & LIVE_META_BIT), LIVE_META_BIT);
                assert_eq!(((live_v & LIVE_TRAP_MASK) >> LIVE_TRAP_SHIFT), 7);
                assert_eq!((live_v & LIVE_COUNT), 42);
                Ok(())
            };
            {
                let c1 = pool_chunk_at(page, 1);
                let c2 = pool_chunk_at(page, 2);
                pool_chunk_unmap(c1.addr());
                pool_chunk_unmap(c2.addr());
            }
            end_283__
        };
        os::rt_free(page.addr());
        end_282__
    });
}

#[test]
fn b1024_live_elastic_blocking_scales_past_64_concurrent_blocked_carriers() {
    rt::testing::check(|| {
        if pool_carrier_limit() < 97 {
            return Ok(());
        }
        let n: u64 = 96;
        let arrived = Atomic::<u64>::new(0);
        let woke_children = Atomic::<u64>::new(0);
        let release = WaitFlag::new();
        let end_284__ = {
            let (ok, sum): (bool, u64) = {
                let off__ = os::on_pool();
                rt::tasks::scope(|scope_285__| {
                    let mut jobs: Vec<rt::tasks::Task<'_, Result<u64, std::convert::Infallible>>> =
                        Vec::new();
                    for i in 0u64..n {
                        let t = {
                            let arrived = &arrived;
                            let release = &release;
                            let woke_children = &woke_children;
                            scope_285__.fork(move || -> Result<_, std::convert::Infallible> {
                                if arrived.fetch_add(1, rt::sync::Ordering::AcqRel) + 1 == n {
                                    release.notify_all();
                                }
                                if release.wait_timeout(5_000_000_000) {
                                    let _ = woke_children.fetch_add(1, rt::sync::Ordering::AcqRel);
                                }
                                Ok(i + 1)
                            })
                        };
                        jobs.push(t);
                    }
                    let done_ok: bool = release.wait_timeout(5_000_000_000);
                    let mut acc: u64 = 0;
                    for t in jobs {
                        acc += rt::sure(t.join());
                    }
                    (done_ok, acc)
                })
            };
            assert!(ok);
            assert_eq!(arrived.load(rt::sync::Ordering::Acquire), n);
            assert_eq!(woke_children.load(rt::sync::Ordering::Acquire), n);
            assert_eq!(sum, (n * (n + 1)) / 2);
            Ok(())
        };
        release.close();
        end_284__
    });
}

#[test]
fn b1024_pool_chunk_map_commit_produces_page_aligned_zeroed_chunks_and_adopts_partial_publication()
{
    rt::testing::check(|| {
        if os::steps() != 0 {
            return Ok(());
        }
        assert!(!pool_chunk_map_commit(Page::NONE, 1));
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(unwind_zero_buf(POOL_PAGE_BYTES)) };
        let end_288__ = {
            let end_289__ = {
                assert!(!pool_chunk_map_commit(page, 0));
                assert!(!pool_chunk_map_commit(page, POOL_MAX_CHUNKS));
                assert!(!pool_chunk_ensure_locked(page, POOL_MAX_SLOTS));
                assert_eq!(pool_chunk_count(page), 1);
                assert!(pool_chunk_ensure_locked(page, 65));
                let c1: u64 = pool_chunk_at(page, 1).addr();
                assert!(c1 != 0 && (c1 & 127) == 0 && (c1 & 4095) == 0);
                assert_eq!(pool_chunk_count(page), 2);
                for wi in 0u64..(POOL_CHUNK_BYTES >> 3u64) {
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    assert_eq!(pool_ld(unsafe { Word::at(c1 + (wi << 3u64)) }), 0);
                }
                // Idempotent when already published, and adopts an already-mapped slot if POOL_CHUNKS_ACTIVE_OFF lags.
                assert!(pool_chunk_ensure_locked(page, 65) && pool_chunk_at(page, 1).addr() == c1);
                page.w64(POOL_CHUNKS_ACTIVE_OFF)
                    .store(1, rt::sync::Ordering::SeqCst);
                assert!(pool_chunk_ensure_locked(page, 65));
                assert!(pool_chunk_at(page, 1).addr() == c1 && pool_chunk_count(page) == 2);
                Ok(())
            };
            pool_chunk_unmap(pool_chunk_at(page, 1).addr());
            end_289__
        };
        os::rt_free(page.addr());
        end_288__
    });
}

/// b2568 pool hook slot: layout, install on synthetic and live pages, pool_start preservation, and
/// zero-hook/straddle no-ops in an isolated child process.
pub(crate) fn b2568_pool_hook_child() -> i32 {
    os::root(ROOT_POOL_PAGE).store(0, rt::sync::Ordering::SeqCst);
    os::tls_set(TLS_POOL_SLOT_PAGE, 0);
    os::tls_set(TLS_POOL_SLOT_HINT, 0);
    // No pool page yet: enter_blocking must answer the empty token and leave ROOT_POOL_PAGE zero.
    let t0 = enter_blocking(BlockKind::Syscall);
    if t0.slot != 0 || t0.gen_ != 0 || t0.page_id != 0 {
        return 100;
    }
    if block_token_held(t0) {
        return 101;
    }
    if os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire) != 0 {
        return 102;
    }
    // Synthetic page with a zero hook slot: enter_blocking/exit_blocking are safe no-ops.
    let sp = r5_zero_buf(POOL_PAGE_BYTES);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(sp + POOL_STATE_OFF) }
        .r32()
        .store(POOL_RUNNING, rt::sync::Ordering::Release);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(sp + POOL_WIDTH_OFF) }
        .r64()
        .store(2, rt::sync::Ordering::Release);
    os::root(ROOT_POOL_PAGE).store(sp, rt::sync::Ordering::Release);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if unsafe { Word::at(sp + POOL_HOOK_OFF) }
        .r64()
        .load(rt::sync::Ordering::Acquire)
        != 0
    {
        return 103;
    }
    let et = enter_blocking(BlockKind::Readiness);
    if block_token_held(et) || et.slot != 0 || et.gen_ != 0 || et.page_id != 0 {
        return 104;
    }
    exit_blocking(BlockToken {
        page_id: 1,
        slot: 1,
        gen_: 1,
    });
    os::root(ROOT_POOL_PAGE).store(0, rt::sync::Ordering::Release);
    os::rt_free(sp);
    // pool_page installs the hook strictly before publishing ROOT_POOL_PAGE.
    let page: Page = pool_page();
    if page.is_none() {
        return 105;
    }
    let hook = page.w64(POOL_HOOK_OFF).load(rt::sync::Ordering::Acquire);
    if hook == 0 || hook != os::pool_hook_addr() {
        return 106;
    }
    // Straddle: an empty token issued before publication is ignored on the live page.
    exit_blocking(t0);
    // A real width-2 pool start preserves the hook slot and supports a held odd blocking round-trip.
    if sync02_fresh_pool(2) != 2 {
        return 107;
    }
    let live = os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire);
    if live == 0 {
        return 108;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if unsafe { Word::at(live + POOL_HOOK_OFF) }
        .r64()
        .load(rt::sync::Ordering::Acquire)
        != os::pool_hook_addr()
    {
        return 109;
    }
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    let d0 = page_deque_at(unsafe { Page::at(live) }, 0);
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    pool_p_retake(unsafe { Page::at(live) }, 0);
    let tok = enter_blocking(BlockKind::Readiness);
    if !block_token_held(tok) || (tok.gen_ & 1) == 0 || tok.slot != 1 {
        return 110;
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if tok.page_id
        != unsafe { Word::at(live + POOL_PAGE_GEN_OFF) }
            .r64()
            .load(rt::sync::Ordering::SeqCst)
    {
        return 111;
    }
    if (d0.w64(DQ_BLK_GEN).load(rt::sync::Ordering::SeqCst) & 1) == 0 {
        return 112;
    }
    exit_blocking(tok);
    if (d0.w64(DQ_BLK_GEN).load(rt::sync::Ordering::SeqCst) & 1) != 0 {
        return 113;
    }
    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
    if pool_p_held_seqcst(unsafe { Page::at(live) }) != 1 {
        return 114;
    }
    0
}

#[test]
fn b2568_pool_hook_off_layout_pool_page_install_pool_start_preservation_and_zero_hook_straddle_no_ops()
 {
    rt::testing::check(|| {
        if os::steps() != 0 {
            return Ok(());
        }
        assert_eq!(POOL_HOOK_OFF, 47104);
        assert_eq!((POOL_HOOK_OFF & 127), 0);
        assert!(POOL_HOOK_OFF >= POOL_UNWINDING_OFF + 128);
        assert!(POOL_HOOK_OFF + 8 <= POOL_PAGE_BYTES);
        {
            let pid: i32 = a17_wait_unwind_child::fork();
            assert!(pid >= 0);
            if pid == 0 {
                let _ = a17_wait_unwind_child::alarm(15);
                a17_wait_unwind_child::exit_now(b2568_pool_hook_child());
            }
            let mut st = SpawnStatus { value: 0 };
            loop {
                let got: Attempt<i32> = match 'try_292: {
                    Ok(Attempt::Done(
                        match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_292 Err(e),
                        },
                    ))
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => rt::os::interrupted::<i32>(code),
                };
                if matches!(rt::os::settle(got)?, Some(_)) {
                    break;
                }
            }
            assert!((st.value & 127) == 0 && ((st.value >> 8) & 255) == 0);
            Ok(())
        }
    });
}

#[test]
fn pool_exit_push_self_pushes_self_id_on_posix_creation_handle_on_windows_and_false_on_wasm() {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(r5_zero_buf(POOL_PAGE_BYTES)) };
        let end_293__ = {
            let os: u8 = target_os() as u8;
            if os < 2 {
                let me: u64 = os::tsys_self_id();
                assert!(pool_exit_push_self(page, 0x1234));
                assert_eq!(pool_retired_count_on(page), 1);
                assert_eq!(pool_retired_take(page), me);
                Ok(())
            } else if os == 2 {
                assert!(!pool_exit_push_self(page, 0));
                assert_eq!(pool_retired_count_on(page), 0);
                assert!(pool_exit_push_self(page, 0x1234));
                assert_eq!(pool_retired_count_on(page), 1);
                assert_eq!(pool_retired_take(page), 0x1234);
                Ok(())
            } else {
                assert!(!pool_exit_push_self(page, 0x1234));
                assert_eq!(pool_retired_count_on(page), 0);
                Ok(())
            }
        };
        os::rt_free(page.addr());
        end_293__
    });
}

#[test]
fn pool_preempt_scan_bind_wake_guard_and_flag_bits_satisfy_track_c4_invariants() {
    rt::testing::check(|| {
        assert_eq!(TLS_FLAG_PREEMPT_ACTIVE, (1u64 << 39u64));
        assert_eq!((TLS_FLAG_PREEMPT_ACTIVE & CACHE_PROF_LIVE_ON), 0);
        assert_eq!((TLS_FLAG_PREEMPT_ACTIVE & TLS_FLAG_EXT_512), 0);
        assert_eq!((TLS_FLAG_PREEMPT_ACTIVE & TLS_FLAG_UNWIND_LOCKS_MASK), 0);
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(r5_zero_buf(POOL_PAGE_BYTES)) };
        let end_294__ = {
            page.w64(POOL_SPAWNED_OFF)
                .store(3, rt::sync::Ordering::Release);
            page.w64(POOL_P_MASK_OFF)
                .store(7, rt::sync::Ordering::Release);
            let st0: Stats = pool_slot_stats_addr(page, 0);
            let st1: Stats = pool_slot_stats_addr(page, 1);
            let st2: Stats = pool_slot_stats_addr(page, 2);
            page_deque_at(page, 1)
                .w64(DQ_BLK_GEN)
                .store(1, rt::sync::Ordering::Release);
            // Pre-seed stale flag on blocked slot 1; scan must clear it immediately.
            st1.w64(ST_PREEMPT).store(1, rt::sync::Ordering::Release);
            pool_preempt_scan(page, 10_000_000, true);
            assert_eq!(st0.w64(ST_PREEMPT).load(rt::sync::Ordering::Acquire), 0);
            assert_eq!(st1.w64(ST_PREEMPT).load(rt::sync::Ordering::Acquire), 0);
            // Before quantum: still 0.
            pool_preempt_scan(page, 11_000_000, true);
            assert_eq!(st0.w64(ST_PREEMPT).load(rt::sync::Ordering::Acquire), 0);
            // After 2 ms quantum with unchanged ST_COMPLETED: slots 0 and 2 flagged, blocked slot 1 stays 0.
            pool_preempt_scan(page, 12_000_000, true);
            assert_eq!(st0.w64(ST_PREEMPT).load(rt::sync::Ordering::Acquire), 1);
            assert_eq!(st1.w64(ST_PREEMPT).load(rt::sync::Ordering::Acquire), 0);
            assert_eq!(st2.w64(ST_PREEMPT).load(rt::sync::Ordering::Acquire), 1);
            // Advancing ST_COMPLETED clears stale ST_PREEMPT even while backlog persists.
            st0.w64(ST_COMPLETED).store(1, rt::sync::Ordering::Relaxed);
            // Dropping P on slot 2 clears its stale ST_PREEMPT and timestamp.
            page.w64(POOL_P_MASK_OFF)
                .store(3, rt::sync::Ordering::Release);
            pool_preempt_scan(page, 12_500_000, true);
            assert_eq!(st0.w64(ST_PREEMPT).load(rt::sync::Ordering::Acquire), 0);
            assert_eq!(st2.w64(ST_PREEMPT).load(rt::sync::Ordering::Acquire), 0);
            assert_eq!(pool_ld(st2.word(ST_PREEMPT_SINCE_NS)), 0);
            // Re-flag slot 0, then verify idle drain clears flag and timestamp.
            pool_preempt_scan(page, 14_500_000, true);
            assert_eq!(st0.w64(ST_PREEMPT).load(rt::sync::Ordering::Acquire), 1);
            pool_preempt_scan(page, 15_000_000, false);
            assert_eq!(st0.w64(ST_PREEMPT).load(rt::sync::Ordering::Acquire), 0);
            assert_eq!(pool_ld(st0.word(ST_PREEMPT_SINCE_NS)), 0);
            // pool_need_wake_after_seqcst wakes Clotmon for DISARMED (2), ARMED_IDLE (3), and BACKOFF (4),
            // and stays silent for unstarted (0) and ARMED (1) when all runnable tokens are held.
            page.w64(POOL_TARGET_OFF)
                .store(2, rt::sync::Ordering::SeqCst);
            page.w64(POOL_P_MASK_OFF)
                .store(3, rt::sync::Ordering::SeqCst);
            page.w32(POOL_CLOTMON_ARMED_OFF)
                .store(0, rt::sync::Ordering::SeqCst);
            assert!(!pool_need_wake_after_seqcst(page));
            page.w32(POOL_CLOTMON_ARMED_OFF)
                .store(CLOTMON_STATE_ARMED, rt::sync::Ordering::SeqCst);
            assert!(!pool_need_wake_after_seqcst(page));
            page.w32(POOL_CLOTMON_ARMED_OFF)
                .store(CLOTMON_STATE_DISARMED, rt::sync::Ordering::SeqCst);
            assert!(pool_need_wake_after_seqcst(page));
            page.w32(POOL_CLOTMON_ARMED_OFF)
                .store(CLOTMON_STATE_ARMED_IDLE, rt::sync::Ordering::SeqCst);
            assert!(pool_need_wake_after_seqcst(page));
            page.w32(POOL_CLOTMON_ARMED_OFF)
                .store(CLOTMON_STATE_BACKOFF, rt::sync::Ordering::SeqCst);
            assert!(pool_need_wake_after_seqcst(page));
            // Passive tokens are rejected by block_token_held; pool_preempt_bind never caches synthetic pages.
            assert!(!block_token_held(BlockToken {
                page_id: 1,
                slot: 1 | BLK_TOKEN_PASSIVE_BIT,
                gen_: 1
            }));
            assert!(block_token_held(BlockToken {
                page_id: 1,
                slot: 1,
                gen_: 1
            }));
            if os::steps() == 0 {
                let saved_pp: u64 = os::tls_get(TLS_PREEMPT_PTR);
                let saved_root: u64 = os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire);
                {
                    os::tls_set(TLS_PREEMPT_PTR, 0x1234);
                    os::root(ROOT_POOL_PAGE).store(page.addr(), rt::sync::Ordering::Release);
                    // Even while installed as ROOT_POOL_PAGE, POOL_PAGE_GEN_OFF == 0 => synthetic => cleared to 0.
                    pool_preempt_bind(page, 0, false);
                    assert_eq!(os::tls_get(TLS_PREEMPT_PTR), 0);
                    // poll also skips a synthetic root page without clearing ST_PREEMPT.
                    st0.w64(ST_PREEMPT).store(1, rt::sync::Ordering::Release);
                    os::tls_set(TLS_PREEMPT_PTR, st0.word(ST_PREEMPT).addr());
                    pool_preempt_poll();
                    assert_eq!(st0.w64(ST_PREEMPT).load(rt::sync::Ordering::Acquire), 1);
                    st0.w64(ST_PREEMPT).store(0, rt::sync::Ordering::Release);
                }
                {
                    os::root(ROOT_POOL_PAGE).store(saved_root, rt::sync::Ordering::Release);
                    os::tls_set(TLS_PREEMPT_PTR, saved_pp);
                }
            };
            Ok(())
        };
        os::rt_free(page.addr());
        end_294__
    });
}

/// Runs a fresh root pool in a forked child with explicit `cpus` and `BLOOD_THREADS` (`limit`),
/// verifies the resolved `pool_start()` / `pool_width()`, and when `spin_n > 0` proves `spin_n`
/// non-yielding tasks run concurrently without lending their runnable token (which deadlocks if
/// `BLOOD_THREADS > cpus` were clamped back down to `cpus`).
pub(crate) fn blood_threads_width_child(cpus: u64, limit: u64, spin_n: u64) -> Result<i32, Errno> {
    if !cfg!(target_os = "linux") && !cfg!(target_os = "macos") {
        return Ok(0);
    }
    assert_eq!(
        (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)),
        0
    );
    {
        let pid: i32 = a17_wait_unwind_child::fork();
        assert!(pid >= 0);
        if pid == 0 {
            let _ = a17_wait_unwind_child::alarm(30);
            let got: u64 = sync02_fresh_pool_with(cpus, limit);
            let cap: u64 = pool_carrier_limit();
            let code: i32 = if limit != 0 {
                let expected: u64 = limit.min(cap);
                if got != expected || rt::tasks::width() != expected {
                    72
                } else if spin_n > 0 && cap >= spin_n && got >= spin_n {
                    let arrived = Atomic::<u64>::new(0);
                    {
                        let off__ = os::on_pool();
                        rt::tasks::scope(|scope_296__| {
                            let mut handles: Vec<
                                rt::tasks::Task<'_, Result<(), std::convert::Infallible>>,
                            > = Vec::new();
                            for _ in 1u64..spin_n {
                                handles.push({
                                    let arrived = &arrived;
                                    scope_296__.fork(
                                        move || -> Result<_, std::convert::Infallible> {
                                            let _ =
                                                arrived.fetch_add(1, rt::sync::Ordering::AcqRel);
                                            while arrived.load(rt::sync::Ordering::Acquire) < spin_n
                                            {
                                                pool_spin_pause(0);
                                            }
                                            Ok(())
                                        },
                                    )
                                });
                            }
                            let _ = arrived.fetch_add(1, rt::sync::Ordering::AcqRel);
                            while arrived.load(rt::sync::Ordering::Acquire) < spin_n {
                                pool_spin_pause(0);
                            }
                            for h in handles {
                                rt::sure(h.join());
                            }
                        });
                    }
                    if Atomic::<u64>::into_inner(arrived) == spin_n {
                        0
                    } else {
                        73
                    }
                } else {
                    0
                }
            } else {
                let max_w: u64 = cpus.min(cap);
                if got >= 1 && got <= max_w && rt::tasks::width() == got {
                    0
                } else {
                    74
                }
            };
            a17_wait_unwind_child::exit_now(code);
        }
        let mut st = SpawnStatus { value: 0 };
        loop {
            let got: Attempt<i32> = match 'try_302: {
                Ok(Attempt::Done(
                    match a17_wait_unwind_child::waitpid(pid, &mut st, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_302 Err(e),
                    },
                ))
            } {
                Ok(v) => v,
                Err(Errno { code }) => rt::os::interrupted::<i32>(code),
            };
            if matches!(rt::os::settle(got)?, Some(_)) {
                break;
            }
        }
        assert_eq!((st.value & 127), 0);
        Ok((st.value >> 8) & 255)
    }
}

#[test]
fn blood_threads_sets_pooltasks_width_above_cpu_count_up_to_carrier_limit_and_clamps_above_cap() {
    rt::testing::check(|| {
        assert_eq!(pool_base_want(3, 0), 3);
        assert_eq!(pool_base_want(10, 1), 1);
        assert_eq!(pool_base_want(10, 4), 4);
        assert_eq!(pool_base_want(3, 64), 64);
        assert_eq!(pool_base_want(3, POOL_MAX_SLOTS), POOL_MAX_SLOTS);
        assert_eq!(pool_base_want(3, POOL_MAX_SLOTS + 999), POOL_MAX_SLOTS);
        assert_eq!(pool_base_want(POOL_MAX_SLOTS + 99, 0), POOL_MAX_SLOTS);
        assert_eq!(pool_initial_want(3, 64, 1, 256, 254), 64);
        assert_eq!(pool_initial_want(1, 8, 1, 256, 254), 8);
        assert_eq!(pool_initial_want(3, 500, 1, 256, 254), 500);
        if os::steps() == 0 {
            let sp: u64 = r5_zero_buf(POOL_PAGE_BYTES);
            let out_b: u64 = r5_zero_buf(32);
            let end_303__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_303: {
                rt::Flow::Value({
                    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back. the caller keeps the record in its frame until this returns, or gives 0.
                    pool_start_init_body(unsafe { Page::at(sp) }, 3, 64, 1, 256, 254, unsafe {
                        Env::at(out_b)
                    });
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    assert_eq!(unsafe { Word::at(out_b) }.r64().get(), 64);
                    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back. a word of the test, or of a pool that the test made, and the test keeps it.
                    assert!(
                        pool_target_on(unsafe { Page::at(sp) }) == 64
                            && pool_ld(unsafe { Word::at(sp + POOL_BASE_TARGET_OFF) }) == 64
                    );
                    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                    assert!(!pool_apply_ctl_target_with(
                        unsafe { Page::at(sp) },
                        3,
                        64,
                        false
                    ));
                    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                    assert_eq!(pool_target_on(unsafe { Page::at(sp) }), 64);
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    unsafe { Word::at(sp + POOL_TARGET_OFF) }
                        .r64()
                        .store(1, rt::sync::Ordering::Release);
                    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                    assert!(pool_apply_ctl_target_with(
                        unsafe { Page::at(sp) },
                        3,
                        64,
                        false
                    ));
                    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                    assert_eq!(pool_target_on(unsafe { Page::at(sp) }), 64);
                    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                    let r_prev: u64 = page_deque_at(unsafe { Page::at(sp) }, 0).w64(DQ_RING).get();
                    if r_prev != 0 {
                        os::pool_ring_free(r_prev, RING_BLOCK_BYTES);
                    }
                    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                    page_deque_at(unsafe { Page::at(sp) }, 0)
                        .w64(DQ_RING)
                        .set(0);
                    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back. the caller keeps the record in its frame until this returns, or gives 0.
                    pool_start_init_body(unsafe { Page::at(sp) }, 3, 500, 1, 256, 254, unsafe {
                        Env::at(out_b)
                    });
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    assert_eq!(unsafe { Word::at(out_b) }.r64().get(), 254);
                    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back. a word of the test, or of a pool that the test made, and the test keeps it.
                    assert!(
                        pool_target_on(unsafe { Page::at(sp) }) == 254
                            && pool_ld(unsafe { Word::at(sp + POOL_BASE_TARGET_OFF) }) == 254
                    );
                    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                    let r_prev2: u64 = page_deque_at(unsafe { Page::at(sp) }, 0).w64(DQ_RING).get();
                    if r_prev2 != 0 {
                        os::pool_ring_free(r_prev2, RING_BLOCK_BYTES);
                    }
                    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                    page_deque_at(unsafe { Page::at(sp) }, 0)
                        .w64(DQ_RING)
                        .set(0);
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    unsafe { Word::at(sp + BLK_BUDGET_OFF) }
                        .r64()
                        .store(0, rt::sync::Ordering::Release);
                    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back. the caller keeps the record in its frame until this returns, or gives 0.
                    pool_start_init_body(unsafe { Page::at(sp) }, 3, 64, 1, 4, 4, unsafe {
                        Env::at(out_b)
                    });
                    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                    assert_eq!(unsafe { Word::at(out_b) }.r64().get(), 4);
                    // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back. a word of the test, or of a pool that the test made, and the test keeps it.
                    assert!(
                        pool_target_on(unsafe { Page::at(sp) }) == 4
                            && pool_ld(unsafe { Word::at(sp + POOL_BASE_TARGET_OFF) }) == 4
                    );
                    assert_eq!(
                        match blood_threads_width_child(10, 1, 0) {
                            Ok(v) => v,
                            Err(e) => break 'defer_303 rt::Flow::Return(Err(e.into())),
                        },
                        0
                    );
                    assert_eq!(
                        match blood_threads_width_child(10, 4, 0) {
                            Ok(v) => v,
                            Err(e) => break 'defer_303 rt::Flow::Return(Err(e.into())),
                        },
                        0
                    );
                    assert_eq!(
                        match blood_threads_width_child(3, 8, 8) {
                            Ok(v) => v,
                            Err(e) => break 'defer_303 rt::Flow::Return(Err(e.into())),
                        },
                        0
                    );
                    assert_eq!(
                        match blood_threads_width_child(3, 64, 0) {
                            Ok(v) => v,
                            Err(e) => break 'defer_303 rt::Flow::Return(Err(e.into())),
                        },
                        0
                    );
                    assert_eq!(
                        match blood_threads_width_child(3, POOL_MAX_SLOTS, 0) {
                            Ok(v) => v,
                            Err(e) => break 'defer_303 rt::Flow::Return(Err(e.into())),
                        },
                        0
                    );
                    assert_eq!(
                        match blood_threads_width_child(10, 0, 0) {
                            Ok(v) => v,
                            Err(e) => break 'defer_303 rt::Flow::Return(Err(e.into())),
                        },
                        0
                    );
                })
            };
            {
                // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                let r0: u64 = page_deque_at(unsafe { Page::at(sp) }, 0).w64(DQ_RING).get();
                if r0 != 0 {
                    os::pool_ring_free(r0, RING_BLOCK_BYTES);
                }
                os::rt_free(out_b);
                os::rt_free(sp);
            }
            match end_303__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        };
        Ok(())
    });
}

/// Measures VM step count for one `pool_spin_pause` call with its argument already materialized.
pub(crate) fn measure_spin_pause_steps(spins: u64) -> u64 {
    let s0 = os::steps();
    pool_spin_pause(spins);
    os::steps() - s0
}

/// Runs `pool_spin_pause` across zero, cap, above-cap, huge, and `u64.MAX` under a tight budget so
/// an uncapped loop traps `StepBudgetExceeded` on every backend.
pub(crate) fn spin_pause_capped_steps() -> (u64, u64, u64, u64, u64) {
    let _steps = rt::steps::StepBudget::new(2000);
    let a_zero = std::hint::black_box::<u64>(0);
    let a_cap = std::hint::black_box::<u64>(POOL_SPIN_PAUSE_MAX);
    let a_over = std::hint::black_box::<u64>(POOL_SPIN_PAUSE_MAX + 1);
    let a_big = std::hint::black_box::<u64>(1_000_000);
    let a_max = std::hint::black_box::<u64>(u64::MAX);
    let d_zero = measure_spin_pause_steps(a_zero);
    let d_cap = measure_spin_pause_steps(a_cap);
    let d_over = measure_spin_pause_steps(a_over);
    let d_big = measure_spin_pause_steps(a_big);
    let d_max = measure_spin_pause_steps(a_max);
    (d_zero, d_cap, d_over, d_big, d_max)
}

/// Budget large enough for `pool_spin_pause(0)` (2 hints) and a wrapped 0-hint call, but too small
/// for the capped 16-hint `pool_spin_pause(std.u64.MAX)` burst (catches wrap-to-zero on native).
pub(crate) fn spin_pause_zero_fits() {
    let _steps = rt::steps::StepBudget::new(80);
    pool_spin_pause(std::hint::black_box::<u64>(0));
}

#[test]
fn spin_loop_hint_pool_spin_pause_and_once_spin_or_park_advance_cleanly() {
    rt::testing::check(|| {
        os::spin_loop_hint();
        pool_spin_pause(0);
        pool_spin_pause(3);
        assert_eq!(once_spin_or_park(Word::NONE, 1, 0), 1);
        assert_eq!(
            once_spin_or_park(Word::NONE, 1, ONCE_SPIN_BEFORE_PARK - 1),
            ONCE_SPIN_BEFORE_PARK
        );
        Ok(())
    });
}

#[test]
#[ignore = "80 steps of Blood are not 80 instructions of a processor"]
fn pool_spin_pause_caps_step_count_above_pool_spin_pause_max() {
    rt::testing::check(|| {
        spin_pause_zero_fits();
        let (d_zero, d_cap, d_over, d_big, d_max) = spin_pause_capped_steps();
        if d_zero > 0 {
            assert!(d_cap > d_zero);
            assert!(d_over > d_zero);
            assert_eq!(d_big, d_over);
            assert_eq!(d_max, d_over);
        };
        Ok(())
    });
}

#[derive(Debug)]
pub(crate) enum CgroupFixtureAction {
    Ok(Str),
    OpenError,
    ReadErrorAfter(Str),
    EintrThenOk(Str),
}

#[derive(Debug)]
pub(crate) struct CgroupFixtureEntry {
    pub(crate) path: Str,
    pub(crate) action: CgroupFixtureAction,
}

#[derive(Debug)]
pub(crate) struct CgroupReadLog {
    pub(crate) entries: Vec<CgroupFixtureEntry>,
    pub(crate) cgroup_reads: u64,
    pub(crate) mountinfo_reads: u64,
    pub(crate) pids_max_reads: u64,
    pub(crate) cpu_max_reads: u64,
    pub(crate) other_reads: u64,
    pub(crate) opens: u64,
    pub(crate) closes: u64,
    pub(crate) first_wm_pids: u64,
    pub(crate) max_wm_pids: u64,
    pub(crate) first_wm_cpu: u64,
    pub(crate) max_wm_cpu: u64,
    pub(crate) max_overflow_segs: u64,
    pub(crate) max_cgroup_bytes: u64,
    pub(crate) max_mountinfo_bytes: u64,
}

pub(crate) fn cgroup_log_record(log: &mut CgroupReadLog, path: &[u8], wm: u64, ov: u64) {
    if ov > log.max_overflow_segs {
        log.max_overflow_segs = ov;
    }
    if path == b"/proc/self/cgroup" {
        log.cgroup_reads += 1;
    } else if path == b"/proc/self/mountinfo" {
        log.mountinfo_reads += 1;
    } else if rt::bytes::ends_with(path, b"/pids.max") {
        if log.pids_max_reads == 0 {
            log.first_wm_pids = wm;
        }
        log.pids_max_reads += 1;
        if wm > log.max_wm_pids {
            log.max_wm_pids = wm;
        }
    } else if rt::bytes::ends_with(path, b"/cpu.max") {
        if log.cpu_max_reads == 0 {
            log.first_wm_cpu = wm;
        }
        log.cpu_max_reads += 1;
        if wm > log.max_wm_cpu {
            log.max_wm_cpu = wm;
        }
    } else {
        log.other_reads += 1;
    }
}

pub(crate) fn cgroup_log_new(entries: Vec<CgroupFixtureEntry>) -> Shared<Mutex<CgroupReadLog>> {
    Shared::<Mutex<CgroupReadLog>>::new_mutex(CgroupReadLog {
        entries,
        cgroup_reads: 0,
        mountinfo_reads: 0,
        pids_max_reads: 0,
        cpu_max_reads: 0,
        other_reads: 0,
        opens: 0,
        closes: 0,
        first_wm_pids: 0,
        max_wm_pids: 0,
        first_wm_cpu: 0,
        max_wm_cpu: 0,
        max_overflow_segs: 0,
        max_cgroup_bytes: 0,
        max_mountinfo_bytes: 0,
    })
}

pub(crate) fn cgroup_ok_entry(path: &str, body: &str) -> CgroupFixtureEntry {
    CgroupFixtureEntry {
        path: rt::owned(&path),
        action: CgroupFixtureAction::Ok(rt::owned(&body)),
    }
}

pub(crate) fn cgroup_v2_only_entries() -> Vec<CgroupFixtureEntry> {
    vec![
        cgroup_ok_entry("/proc/self/cgroup", "0::/team/leaf\n"),
        cgroup_ok_entry(
            "/proc/self/mountinfo",
            "30 25 0:26 /team/leaf /cg/leafmnt rw - cgroup2 cgroup2 rw\n31 25 0:26 / /cg/rootmnt rw - cgroup2 cgroup2 rw\n",
        ),
        cgroup_ok_entry("/cg/leafmnt/pids.max", "max\n"),
        cgroup_ok_entry("/cg/leafmnt/cpu.max", "max 100000\n"),
        cgroup_ok_entry("/cg/rootmnt/team/leaf/pids.max", "max\n"),
        cgroup_ok_entry("/cg/rootmnt/team/pids.max", "40\n"),
        cgroup_ok_entry("/cg/rootmnt/team/leaf/cpu.max", "max 100000\n"),
        cgroup_ok_entry("/cg/rootmnt/team/cpu.max", "250000 100000\n"),
    ]
}

pub(crate) fn cgroup_mixed_entries(v1_pids: &str, v2_pids: &str) -> Vec<CgroupFixtureEntry> {
    vec![
        cgroup_ok_entry(
            "/proc/self/cgroup",
            "2:memory:/ignored\n5:cpu,pids:/pod/c1\n0::/team/leaf\n",
        ),
        cgroup_ok_entry(
            "/proc/self/mountinfo",
            "30 25 0:26 /team/leaf /cg/leafmnt rw - cgroup2 cgroup2 rw\n31 25 0:26 / /cg/rootmnt rw - cgroup2 cgroup2 rw\n32 25 0:27 /pod /cg/v1pids rw - cgroup cgroup rw,pids\n",
        ),
        cgroup_ok_entry("/cg/leafmnt/pids.max", "max\n"),
        cgroup_ok_entry("/cg/leafmnt/cpu.max", "max 100000\n"),
        cgroup_ok_entry("/cg/rootmnt/team/leaf/pids.max", "max\n"),
        cgroup_ok_entry("/cg/rootmnt/team/pids.max", v2_pids),
        cgroup_ok_entry("/cg/rootmnt/team/leaf/cpu.max", "max 100000\n"),
        cgroup_ok_entry("/cg/rootmnt/team/cpu.max", "250000 100000\n"),
        cgroup_ok_entry("/cg/v1pids/c1/pids.max", v1_pids),
    ]
}

pub(crate) fn cgroup_probe_with_fixture(
    entries: Vec<CgroupFixtureEntry>,
    probe: CgroupProbe,
) -> (u64, u64, u64, u64, u64, u64, u64, u64, u64) {
    let state = cgroup_log_new(entries);
    let (pids, quota) = {
        let mem__ = cgroup_memory(&state);
        cgroup_limits_probe(probe)
    };
    let out = rt::sure(Shared::with_mutex(
        &state,
        |log| -> Result<_, std::convert::Infallible> {
            Ok((
                pids,
                quota,
                log.cgroup_reads,
                log.mountinfo_reads,
                log.pids_max_reads,
                log.cpu_max_reads,
                log.other_reads,
                log.opens,
                log.closes,
            ))
        },
    ));
    Shared::release_mutex(state);
    out
}

#[test]
fn cgroup_limits_probe_reads_proc_once_on_v2_only_hierarchy_and_skips_cpu_max_for_pidsonly() {
    rt::testing::check(|| {
        let (pids, quota, cg_r, mi_r, pm_r, cm_r, other_r, op1, cl1) =
            cgroup_probe_with_fixture(cgroup_v2_only_entries(), CgroupProbe::PidsAndCpu);
        assert!(pids == 40 && quota == 3);
        assert!(cg_r == 1 && mi_r == 1 && pm_r > 0 && cm_r > 0 && other_r == 0 && op1 == cl1);
        let (pids2, quota2, cg_r2, mi_r2, pm_r2, cm_r2, other_r2, op2, cl2) =
            cgroup_probe_with_fixture(cgroup_v2_only_entries(), CgroupProbe::PidsOnly);
        assert!(pids2 == 40 && quota2 == 0);
        assert!(
            cg_r2 == 1 && mi_r2 == 1 && pm_r2 == pm_r && cm_r2 == 0 && other_r2 == 0 && op2 == cl2
        );
        Ok(())
    });
}

#[test]
fn cgroup_limits_probe_resolves_tighter_of_v1_and_v2_pids_max_in_both_directions() {
    rt::testing::check(|| {
        let (p1, q1, cg1, mi1, pm1, cm1, o1, op1, cl1) = cgroup_probe_with_fixture(
            cgroup_mixed_entries("24\n", "40\n"),
            CgroupProbe::PidsAndCpu,
        );
        assert!(p1 == 24 && q1 == 3);
        assert!(cg1 == 1 && mi1 == 1 && pm1 > 0 && cm1 > 0 && o1 == 0 && op1 == cl1);
        let (p2, q2, cg2, mi2, pm2, cm2, o2, op2, cl2) = cgroup_probe_with_fixture(
            cgroup_mixed_entries("80\n", "20\n"),
            CgroupProbe::PidsAndCpu,
        );
        assert!(p2 == 20 && q2 == 3);
        assert!(cg2 == 1 && mi2 == 1 && pm2 > 0 && cm2 > 0 && o2 == 0 && op2 == cl2);
        let (p3, q3, cg3, mi3, pm3, cm3, o3, op3, cl3) =
            cgroup_probe_with_fixture(cgroup_mixed_entries("80\n", "20\n"), CgroupProbe::PidsOnly);
        assert!(p3 == 20 && q3 == 0);
        assert!(cg3 == 1 && mi3 == 1 && pm3 == pm2 && cm3 == 0 && o3 == 0 && op3 == cl3);
        Ok(())
    });
}

#[test]
fn cgroup_limits_probe_picks_tighter_finite_cpu_max_across_mounts_periods_and_mount_orders() {
    rt::testing::check(|| {
        // Smaller numerator (120_000 / 50_000 = 2.4 CPUs, leafmnt) is looser than the ancestor's larger
        // numerator (150_000 / 100_000 = 1.5 CPUs -> ceil 2); rootmnt's own leaf (2.5) is looser still.
        let mi_a = "30 25 0:26 /team/leaf /cg/leafmnt rw - cgroup2 cgroup2 rw\n31 25 0:26 / /cg/rootmnt rw - cgroup2 cgroup2 rw\n";
        let mi_b = "31 25 0:26 / /cg/rootmnt rw - cgroup2 cgroup2 rw\n30 25 0:26 /team/leaf /cg/leafmnt rw - cgroup2 cgroup2 rw\n";
        let (p1, q1, cg1, mi1, _, cm1, _, op1, cl1) = cgroup_probe_with_fixture(
            vec![
                cgroup_ok_entry("/proc/self/cgroup", "0::/team/leaf\n"),
                cgroup_ok_entry("/proc/self/mountinfo", mi_a),
                cgroup_ok_entry("/cg/leafmnt/cpu.max", "120000 50000\n"),
                cgroup_ok_entry("/cg/rootmnt/team/leaf/cpu.max", "250000 100000\n"),
                cgroup_ok_entry("/cg/rootmnt/team/cpu.max", "150000 100000\n"),
            ],
            CgroupProbe::PidsAndCpu,
        );
        assert!(p1 == 0 && q1 == 2 && cg1 == 1 && mi1 == 1 && cm1 == 4 && op1 == cl1);
        let (p2, q2, cg2, mi2, _, cm2, _, op2, cl2) = cgroup_probe_with_fixture(
            vec![
                cgroup_ok_entry("/proc/self/cgroup", "0::/team/leaf\n"),
                cgroup_ok_entry("/proc/self/mountinfo", mi_b),
                cgroup_ok_entry("/cg/leafmnt/cpu.max", "120000 50000\n"),
                cgroup_ok_entry("/cg/rootmnt/team/leaf/cpu.max", "250000 100000\n"),
                cgroup_ok_entry("/cg/rootmnt/team/cpu.max", "150000 100000\n"),
            ],
            CgroupProbe::PidsAndCpu,
        );
        assert!(p2 == 0 && q2 == 2 && cg2 == 1 && mi2 == 1 && cm2 == 4 && op2 == cl2);
        // Reverse winner across mounts: leafmnt (90_000 / 100_000 = 0.9 -> ceil 1) beats rootmnt
        // (120_000 / 50_000 = 2.4 -> ceil 3) in both mount orders.
        let (p3, q3, _, _, _, _, _, op3, cl3) = cgroup_probe_with_fixture(
            vec![
                cgroup_ok_entry("/proc/self/cgroup", "0::/team/leaf\n"),
                cgroup_ok_entry("/proc/self/mountinfo", mi_a),
                cgroup_ok_entry("/cg/leafmnt/cpu.max", "90000 100000\n"),
                cgroup_ok_entry("/cg/rootmnt/team/leaf/cpu.max", "120000 50000\n"),
            ],
            CgroupProbe::PidsAndCpu,
        );
        assert!(p3 == 0 && q3 == 1 && op3 == cl3);
        let (p4, q4, _, _, _, _, _, op4, cl4) = cgroup_probe_with_fixture(
            vec![
                cgroup_ok_entry("/proc/self/cgroup", "0::/team/leaf\n"),
                cgroup_ok_entry("/proc/self/mountinfo", mi_b),
                cgroup_ok_entry("/cg/leafmnt/cpu.max", "90000 100000\n"),
                cgroup_ok_entry("/cg/rootmnt/team/leaf/cpu.max", "120000 50000\n"),
            ],
            CgroupProbe::PidsAndCpu,
        );
        assert!(p4 == 0 && q4 == 1 && op4 == cl4);
        Ok(())
    });
}

#[test]
fn cgroup_limits_probe_handles_membership_open_read_and_eintr_errors_and_omits_mountinfo_without_a_hierarchy()
 {
    rt::testing::check(|| {
        assert!(!cgroup_text_has_hierarchy(b""));
        assert!(!cgroup_text_has_hierarchy(
            b"2:memory:/a\n3:cpu,cpuacct:/a\n"
        ));
        assert!(!cgroup_text_has_hierarchy(b"2:memory:/a/../b\n"));
        assert!(cgroup_text_has_hierarchy(
            b"2:memory:/a\n0::/user.slice/app\n"
        ));
        assert!(cgroup_text_has_hierarchy(b"5:cpu,pids:/kubepods/pod1\n"));
        assert!(cgroup_text_has_hierarchy(b"0::/a/../b\n"));
        // Absent /proc/self/cgroup -> (0, 0), mountinfo never read.
        let (p0, q0, cg0, mi0, pm0, cm0, _, op0, cl0) =
            cgroup_probe_with_fixture(Vec::new(), CgroupProbe::PidsAndCpu);
        assert!(p0 == 0 && q0 == 0 && cg0 == 1 && mi0 == 0 && pm0 == 0 && cm0 == 0 && op0 == cl0);
        // Unreadable /proc/self/cgroup -> fallback, mountinfo never read.
        let (p1, q1, cg1, mi1, pm1, cm1, _, op1, cl1) = cgroup_probe_with_fixture(
            vec![CgroupFixtureEntry {
                path: Str::lit("/proc/self/cgroup"),
                action: CgroupFixtureAction::OpenError,
            }],
            CgroupProbe::PidsAndCpu,
        );
        assert!(
            p1 == CGROUP_PIDS_FALLBACK
                && q1 == 0
                && cg1 == 1
                && mi1 == 0
                && pm1 == 0
                && cm1 == 0
                && op1 == cl1
        );
        // Non-pids v1 memberships only -> (0, 0), mountinfo never read.
        let (p2, q2, cg2, mi2, pm2, cm2, _, op2, cl2) = cgroup_probe_with_fixture(
            vec![
                cgroup_ok_entry("/proc/self/cgroup", "2:memory:/a\n3:cpu,cpuacct:/a\n"),
                CgroupFixtureEntry {
                    path: Str::lit("/proc/self/mountinfo"),
                    action: CgroupFixtureAction::OpenError,
                },
            ],
            CgroupProbe::PidsAndCpu,
        );
        assert!(p2 == 0 && q2 == 0 && cg2 == 1 && mi2 == 0 && pm2 == 0 && cm2 == 0 && op2 == cl2);
        // Unreadable /proc/self/mountinfo with v2 membership -> fallback.
        let (p3, q3, cg3, mi3, pm3, cm3, _, op3, cl3) = cgroup_probe_with_fixture(
            vec![
                cgroup_ok_entry("/proc/self/cgroup", "0::/team/leaf\n"),
                CgroupFixtureEntry {
                    path: Str::lit("/proc/self/mountinfo"),
                    action: CgroupFixtureAction::OpenError,
                },
            ],
            CgroupProbe::PidsAndCpu,
        );
        assert!(
            p3 == CGROUP_PIDS_FALLBACK
                && q3 == 0
                && cg3 == 1
                && mi3 == 1
                && pm3 == 0
                && cm3 == 0
                && op3 == cl3
        );
        // Unsafe relative cgroup path -> fallback, no cpu.max reads.
        let (p4, q4, cg4, mi4, pm4, cm4, _, op4, cl4) = cgroup_probe_with_fixture(
            vec![
                cgroup_ok_entry("/proc/self/cgroup", "0::/team/../leaf\n"),
                cgroup_ok_entry(
                    "/proc/self/mountinfo",
                    "31 25 0:26 / /cg/rootmnt rw - cgroup2 cgroup2 rw\n",
                ),
            ],
            CgroupProbe::PidsAndCpu,
        );
        assert!(
            p4 == CGROUP_PIDS_FALLBACK
                && q4 == 0
                && cg4 == 1
                && mi4 == 1
                && pm4 == 0
                && cm4 == 0
                && op4 == cl4
        );
        // Valid v2 membership with no matching mount entry (e.g. /sys unmounted) -> unobserved (0).
        let (p5, q5, cg5, mi5, pm5, cm5, _, op5, cl5) = cgroup_probe_with_fixture(
            vec![
                cgroup_ok_entry("/proc/self/cgroup", "0::/team/leaf\n"),
                cgroup_ok_entry(
                    "/proc/self/mountinfo",
                    "43 30 0:38 / /proc rw - proc proc rw\n",
                ),
            ],
            CgroupProbe::PidsAndCpu,
        );
        assert_eq!(p5, 0);
        assert_eq!(q5, 0);
        assert_eq!(cg5, 1);
        assert_eq!(mi5, 1);
        assert_eq!(pm5, 0);
        assert_eq!(cm5, 0);
        assert_eq!(op5, cl5);
        // Unreadable pids.max on open folds in fallback while valid cpu.max still resolves.
        let (p6, q6, cg6, mi6, pm6, cm6, _, op6, cl6) = cgroup_probe_with_fixture(
            vec![
                cgroup_ok_entry("/proc/self/cgroup", "0::/team/leaf\n"),
                cgroup_ok_entry(
                    "/proc/self/mountinfo",
                    "31 25 0:26 / /cg/rootmnt rw - cgroup2 cgroup2 rw\n",
                ),
                CgroupFixtureEntry {
                    path: Str::lit("/cg/rootmnt/team/leaf/pids.max"),
                    action: CgroupFixtureAction::OpenError,
                },
                cgroup_ok_entry("/cg/rootmnt/team/leaf/cpu.max", "250000 100000\n"),
            ],
            CgroupProbe::PidsAndCpu,
        );
        assert!(
            p6 == CGROUP_PIDS_FALLBACK
                && q6 == 3
                && cg6 == 1
                && mi6 == 1
                && pm6 > 0
                && cm6 > 0
                && op6 == cl6
        );
        // Post-open read error after partial bytes discards partial "24\n", folds fallback, and closes handle;
        // unreadable leaf cpu.max is skipped while valid ancestor cpu.max resolves.
        let (p7, q7, cg7, mi7, pm7, cm7, _, op7, cl7) = cgroup_probe_with_fixture(
            vec![
                cgroup_ok_entry("/proc/self/cgroup", "0::/team/leaf\n"),
                cgroup_ok_entry(
                    "/proc/self/mountinfo",
                    "31 25 0:26 / /cg/rootmnt rw - cgroup2 cgroup2 rw\n",
                ),
                CgroupFixtureEntry {
                    path: Str::lit("/cg/rootmnt/team/leaf/pids.max"),
                    action: CgroupFixtureAction::ReadErrorAfter(Str::lit("24\n")),
                },
                CgroupFixtureEntry {
                    path: Str::lit("/cg/rootmnt/team/leaf/cpu.max"),
                    action: CgroupFixtureAction::ReadErrorAfter(Str::lit("50000 100000\n")),
                },
                cgroup_ok_entry("/cg/rootmnt/team/cpu.max", "250000 100000\n"),
            ],
            CgroupProbe::PidsAndCpu,
        );
        assert!(
            p7 == CGROUP_PIDS_FALLBACK
                && q7 == 3
                && cg7 == 1
                && mi7 == 1
                && pm7 == 3
                && cm7 == 3
                && op7 == cl7
        );
        // EINTR during read retries cleanly and resolves the limit; handle closes cleanly.
        let (p8, q8, cg8, mi8, _, _, _, op8, cl8) = cgroup_probe_with_fixture(
            vec![
                CgroupFixtureEntry {
                    path: Str::lit("/proc/self/cgroup"),
                    action: CgroupFixtureAction::EintrThenOk(Str::lit("0::/team/leaf\n")),
                },
                CgroupFixtureEntry {
                    path: Str::lit("/proc/self/mountinfo"),
                    action: CgroupFixtureAction::EintrThenOk(Str::lit(
                        "31 25 0:26 / /cg/rootmnt rw - cgroup2 cgroup2 rw\n",
                    )),
                },
                CgroupFixtureEntry {
                    path: Str::lit("/cg/rootmnt/team/leaf/pids.max"),
                    action: CgroupFixtureAction::EintrThenOk(Str::lit("32\n")),
                },
                CgroupFixtureEntry {
                    path: Str::lit("/cg/rootmnt/team/leaf/cpu.max"),
                    action: CgroupFixtureAction::EintrThenOk(Str::lit("150000 100000\n")),
                },
            ],
            CgroupProbe::PidsAndCpu,
        );
        assert!(p8 == 32 && q8 == 2 && cg8 == 1 && mi8 == 1 && op8 == cl8);
        // Absent/unlimited-only pids.max hierarchy resolves to unlimited (0), not fallback.
        let (p9, q9, cg9, mi9, pm9, _, _, op9, cl9) = cgroup_probe_with_fixture(
            vec![
                cgroup_ok_entry("/proc/self/cgroup", "0::/team/leaf\n"),
                cgroup_ok_entry(
                    "/proc/self/mountinfo",
                    "31 25 0:26 / /cg/rootmnt rw - cgroup2 cgroup2 rw\n",
                ),
                cgroup_ok_entry("/cg/rootmnt/team/pids.max", "max\n"),
            ],
            CgroupProbe::PidsOnly,
        );
        assert!(p9 == 0 && q9 == 0 && cg9 == 1 && mi9 == 1 && pm9 == 3 && op9 == cl9);
        Ok(())
    });
}

#[test]
fn cgroup_limits_probe_treats_unmounted_hierarchies_and_absent_mountinfo_as_unobserved() {
    rt::testing::check(|| {
        let nix_cg = "0::/system.slice/nix-daemon.service\n";
        let proc_only_mi = "43 30 0:38 / /proc rw - proc proc rw\n";
        // Sandbox with /proc mounted and no cgroup2 or v1 pids mount (e.g. Nix or bwrap without /sys).
        let (p_nix, q_nix, cg_nix, mi_nix, pm_nix, cm_nix, _, op_nix, cl_nix) =
            cgroup_probe_with_fixture(
                vec![
                    cgroup_ok_entry("/proc/self/cgroup", nix_cg),
                    cgroup_ok_entry("/proc/self/mountinfo", proc_only_mi),
                ],
                CgroupProbe::PidsOnly,
            );
        assert_eq!(p_nix, 0);
        assert_eq!(q_nix, 0);
        assert_eq!(cg_nix, 1);
        assert_eq!(mi_nix, 1);
        assert_eq!(pm_nix, 0);
        assert_eq!(cm_nix, 0);
        assert_eq!(op_nix, cl_nix);
        let nproc = os::nproc_soft_limit();
        let expected = if nproc != 0 {
            (nproc / 4).min(256).max(1)
        } else {
            256
        };
        let budget = total_os_threads_max_for_pids(8, p_nix);
        assert_eq!(budget, expected);
        if nproc == 0 || nproc >= 260 {
            assert!(budget > 64);
        }
        // Disjoint cgroup2 mount root that does not contain the process's cgroup path -> unobserved.
        let (p_other, q_other, _, _, pm_other, cm_other, _, op_other, cl_other) =
            cgroup_probe_with_fixture(
                vec![
                    cgroup_ok_entry("/proc/self/cgroup", nix_cg),
                    cgroup_ok_entry(
                        "/proc/self/mountinfo",
                        "31 25 0:26 /other /sys/fs/cgroup rw - cgroup2 cgroup2 rw\n",
                    ),
                ],
                CgroupProbe::PidsAndCpu,
            );
        assert_eq!(p_other, 0);
        assert_eq!(q_other, 0);
        assert_eq!(pm_other, 0);
        assert_eq!(cm_other, 0);
        assert_eq!(op_other, cl_other);
        // Hybrid host: unmounted v2 0::/ must not mask a mounted v1 pids.max of 2048.
        let (p_hyb, q_hyb, cg_hyb, mi_hyb, pm_hyb, cm_hyb, _, op_hyb, cl_hyb) =
            cgroup_probe_with_fixture(
                vec![
                    cgroup_ok_entry("/proc/self/cgroup", "7:pids:/pod/c1\n0::/\n"),
                    cgroup_ok_entry(
                        "/proc/self/mountinfo",
                        "32 25 0:27 /pod /cg/v1pids rw - cgroup cgroup rw,pids\n",
                    ),
                    cgroup_ok_entry("/cg/v1pids/c1/pids.max", "2048\n"),
                ],
                CgroupProbe::PidsAndCpu,
            );
        assert_eq!(p_hyb, 2048);
        assert_eq!(q_hyb, 0);
        assert_eq!(cg_hyb, 1);
        assert_eq!(mi_hyb, 1);
        assert!(pm_hyb > 0);
        assert_eq!(cm_hyb, 0);
        assert_eq!(op_hyb, cl_hyb);
        // Absent /proc/self/mountinfo (CG_ABSENT) -> (0, 0) for both probe modes; CG_ERROR -> fallback.
        let modes: [CgroupProbe; 2] = [CgroupProbe::PidsOnly, CgroupProbe::PidsAndCpu];
        for &mode in modes.iter() {
            let (p_abs, q_abs, cg_abs, mi_abs, pm_abs, cm_abs, _, op_abs, cl_abs) =
                cgroup_probe_with_fixture(vec![cgroup_ok_entry("/proc/self/cgroup", nix_cg)], mode);
            assert_eq!(p_abs, 0);
            assert_eq!(q_abs, 0);
            assert_eq!(cg_abs, 1);
            assert_eq!(mi_abs, 1);
            assert_eq!(pm_abs, 0);
            assert_eq!(cm_abs, 0);
            assert_eq!(op_abs, cl_abs);
        }
        let (p_fail, q_fail, _, _, _, _, _, op_fail, cl_fail) = cgroup_probe_with_fixture(
            vec![
                cgroup_ok_entry("/proc/self/cgroup", nix_cg),
                CgroupFixtureEntry {
                    path: Str::lit("/proc/self/mountinfo"),
                    action: CgroupFixtureAction::OpenError,
                },
            ],
            CgroupProbe::PidsOnly,
        );
        assert_eq!(p_fail, CGROUP_PIDS_FALLBACK);
        assert_eq!(q_fail, 0);
        assert_eq!(op_fail, cl_fail);
        // Unsafe .. and NUL paths still fail closed to CGROUP_PIDS_FALLBACK, even without mountinfo.
        let (p_bad, q_bad, cg_bad, mi_bad, pm_bad, cm_bad, _, op_bad, cl_bad) =
            cgroup_probe_with_fixture(
                vec![cgroup_ok_entry("/proc/self/cgroup", "0::/team/../leaf\n")],
                CgroupProbe::PidsAndCpu,
            );
        assert_eq!(p_bad, CGROUP_PIDS_FALLBACK);
        assert_eq!(q_bad, 0);
        assert_eq!(cg_bad, 1);
        assert_eq!(mi_bad, 1);
        assert_eq!(pm_bad, 0);
        assert_eq!(cm_bad, 0);
        assert_eq!(op_bad, cl_bad);
        let state = cgroup_log_new(Vec::new());
        let mut state_scope = Scoped::new(state, Shared::release_mutex);
        let state = &mut *state_scope;
        {
            let mem__ = cgroup_memory(&state);
            let mi_bytes = proc_only_mi.as_bytes().to_vec();
            assert_eq!(
                cgroup_member_limit(CG_ABSENT, b"", b"0::/team/../leaf"),
                CGROUP_PIDS_FALLBACK
            );
            assert_eq!(
                cgroup_member_limit(CG_OK, &mi_bytes, b"0::/team/../leaf"),
                CGROUP_PIDS_FALLBACK
            );
            assert_eq!(
                cgroup_member_limit(CG_ABSENT, b"", b"0::/team/bad\0leaf"),
                CGROUP_PIDS_FALLBACK
            );
            assert_eq!(
                cgroup_member_limit(CG_OK, &mi_bytes, b"0::/team/bad\0leaf"),
                CGROUP_PIDS_FALLBACK
            );
            assert_eq!(cgroup_member_limit(CG_ABSENT, b"", b"0::/team/leaf"), 0);
            Ok(())
        }
    });
}

pub(crate) fn idle_poll_wait_task(stop: Shared<Atomic<u64>>, waits: Shared<Atomic<u64>>) {
    let mut stop_scope = Scoped::new(stop, Shared::release_atomic);
    let stop = &mut *stop_scope;
    let mut waits_scope = Scoped::new(waits, Shared::release_atomic);
    let waits = &mut *waits_scope;
    let Ok(mut p) = crate::threads::translated::tests::shim3::poll::open() else {
        return;
    };
    let mut events: Vec<PollEvent> = Vec::new();
    while Shared::with(stop, |a| a.load(rt::sync::Ordering::Acquire)) == 0 {
        let r: Result<u64, IoError> = crate::threads::translated::tests::shim3::poll::wait(
            &mut p,
            &mut events,
            Some(50_000_000),
        );
        if matches!(r, Ok(_)) {
            let _ = Shared::with(waits, |a| a.fetch_add(1, rt::sync::Ordering::Relaxed));
        }
    }
    let _ = crate::threads::translated::tests::shim3::poll::close(&mut p);
}

/// Waits for compute-pool startup (`POOL_IDLE`/`POOL_STARTING` -> running/none) and rescue state
/// `2`. Returns `(page, 1)` when rescue is active, `(0, 1)` when this host is ineligible for a
/// rescue thread (`POOL_NONE` or tight thread budget), or `(0, code)` on timeout.
pub(crate) fn idle_poll_await_rescue_ready(timeout_ms: u64, base_err: u64) -> (u64, u64) {
    let mut page: Page = Page::NONE;
    for _i in 0..timeout_ms {
        let p = os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire);
        if p != 0 {
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            let st = unsafe { Word::at(p + POOL_STATE_OFF) }
                .r32()
                .load(rt::sync::Ordering::Acquire);
            if st != POOL_IDLE && st != POOL_STARTING {
                // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                page = unsafe { Page::at(p) };
                break;
            }
        }
        pr2937_sleep_ms(1);
    }
    if page.is_none() {
        return (0, base_err);
    }
    if page.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire) != POOL_RUNNING
        || !pool_rescue_budget_ok(page)
    {
        return (0, 1);
    }
    if pr2937_await_u64(page.word(POOL_RESCUE_STATE_OFF).addr(), 2, timeout_ms) {
        return (page.addr(), 1);
    }
    if page.w32(POOL_STATE_OFF).load(rt::sync::Ordering::Acquire) != POOL_RUNNING
        || !pool_rescue_budget_ok(page)
    {
        return (0, 1);
    }
    (0, base_err + 1)
}

pub(crate) fn idle_poll_await_clotmon_state(page: Page, want: u32, timeout_ms: u64) -> bool {
    for _i in 0..timeout_ms {
        if page
            .w32(POOL_CLOTMON_ARMED_OFF)
            .load(rt::sync::Ordering::SeqCst)
            == want
        {
            return true;
        }
        pr2937_sleep_ms(1);
    }
    false
}

/// Whether every live spawned slot other than `worker_slot` is parked and ineligible to retire,
/// so an already-woken idle carrier (for example when slot 0 popped and ran the worker inline
/// before slot 1 was scheduled) cannot take `P` mid-observation.
pub(crate) fn idle_poll_other_slots_parked(page: Page, worker_slot: u64) -> bool {
    let spawned = page.w64(POOL_SPAWNED_OFF).load(rt::sync::Ordering::SeqCst);
    for s in 0..spawned {
        if s == worker_slot || pool_slot_dead(page, s) {
            continue;
        }
        if pool_slot_may_retire_on(page, s) {
            return false;
        }
        let pka = page_mask_word_at(page, POOL_PARKED_OFF, CH_PARKED_OFF, s >> 6);
        let dpka = page_mask_word_at(page, POOL_DEEP_PARKED_OFF, CH_DEEP_PARKED_OFF, s >> 6);
        let bit: u64 = 1u64 << (s & 63);
        let pk = if !pka.is_none() {
            pka.r64().load(rt::sync::Ordering::SeqCst)
        } else {
            0
        };
        let dpk = if !dpka.is_none() {
            dpka.r64().load(rt::sync::Ordering::SeqCst)
        } else {
            0
        };
        if ((pk | dpk) & bit) == 0 {
            return false;
        }
    }
    true
}

/// Wakes the rescue thread once and waits until it finishes a pass after this call and settles in
/// `CLOTMON_STATE_DISARMED` with `POOL_RESCUE_NEEDED_OFF == 0`. Callers must have already quiesced
/// the pool so no peer takes `P` or wakes rescue concurrently. Because `pool_rescue_loop` clears
/// `DISARMED` before dropping `POOL_RESCUE_NEEDED_OFF`, observing `needed == 0` then
/// `state == CLOTMON_STATE_DISARMED` is ordered after the top-of-loop `ARMED` store.
pub(crate) fn idle_poll_await_clotmon_disarmed_settled(page: Page, timeout_ms: u64) -> bool {
    pool_rescue_wake(page);
    for _i in 0..timeout_ms {
        let needed = page
            .w32(POOL_RESCUE_NEEDED_OFF)
            .load(rt::sync::Ordering::SeqCst);
        let state = page
            .w32(POOL_CLOTMON_ARMED_OFF)
            .load(rt::sync::Ordering::SeqCst);
        if needed == 0 && state == CLOTMON_STATE_DISARMED {
            return true;
        }
        pr2937_sleep_ms(1);
    }
    false
}

pub(crate) fn idle_poll_quiet_observer(
    s_ref: Shared<Atomic<u64>>,
    w_ref: Shared<Atomic<u64>>,
    r_ref: Shared<Atomic<u64>>,
) {
    let mut s_ref_scope = Scoped::new(s_ref, Shared::release_atomic);
    let s_ref = &mut *s_ref_scope;
    let mut w_ref_scope = Scoped::new(w_ref, Shared::release_atomic);
    let w_ref = &mut *w_ref_scope;
    let mut r_ref_scope = Scoped::new(r_ref, Shared::release_atomic);
    let r_ref = &mut *r_ref_scope;
    'defer_310: {
        let (page, ready_code) = idle_poll_await_rescue_ready(3000, 40);
        if page == 0 {
            Shared::with(r_ref, |a| a.store(ready_code, rt::sync::Ordering::Release));
            break 'defer_310;
        }
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        if !idle_poll_await_clotmon_state(unsafe { Page::at(page) }, CLOTMON_STATE_BACKOFF, 3000) {
            Shared::with(r_ref, |a| a.store(42, rt::sync::Ordering::Release));
            break 'defer_310;
        }
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        let gen_before = unsafe { Word::at(page + POOL_RESCUE_GEN_OFF) }
            .r32()
            .load(rt::sync::Ordering::SeqCst);
        let waits_before = Shared::with(w_ref, |a| a.load(rt::sync::Ordering::Acquire));
        let t0 = os::monotonic_ns();
        let mut enough_waits = false;
        for _i in 0u64..3000 {
            pr2937_sleep_ms(10);
            let elapsed = sub_sat_u64(os::monotonic_ns(), t0);
            let done_waits = Shared::with(w_ref, |a| a.load(rt::sync::Ordering::Acquire));
            if elapsed >= 600_000_000 && done_waits >= waits_before + 32 {
                enough_waits = true;
                break;
            }
        }
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        let gen_after = unsafe { Word::at(page + POOL_RESCUE_GEN_OFF) }
            .r32()
            .load(rt::sync::Ordering::SeqCst);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        let armed_after = unsafe { Word::at(page + POOL_CLOTMON_ARMED_OFF) }
            .r32()
            .load(rt::sync::Ordering::SeqCst);
        let code: u64 = if !enough_waits {
            43
        } else if gen_after != gen_before {
            44
        } else if armed_after != CLOTMON_STATE_BACKOFF {
            45
        } else {
            1
        };
        Shared::with(r_ref, |a| a.store(code, rt::sync::Ordering::Release));
    };
    Shared::with(s_ref, |a| a.store(1, rt::sync::Ordering::Release));
}

pub(crate) fn idle_poll_quiet_rescue_child() {
    let stop = Shared::<Atomic<u64>>::new_atomic(&0);
    let waits = Shared::<Atomic<u64>>::new_atomic(&0);
    let result = Shared::<Atomic<u64>>::new_atomic(&0);
    {
        let off__ = os::off_pool();
        rt::tasks::scope(|scope_312__| {
            let obs = {
                let result = &result;
                let stop = &stop;
                let waits = &waits;
                scope_312__.fork(move || -> Result<_, std::convert::Infallible> {
                    let s_ref = stop.share();
                    let w_ref = waits.share();
                    let r_ref = result.share();
                    idle_poll_quiet_observer(s_ref, w_ref, r_ref);
                    Ok(())
                })
            };
            {
                let _layer_315 = crate::threads::translated::tests::shim3::poll::Live::provide();

                let off__ = os::on_pool();
                rt::tasks::scope(|scope_313__| {
                    let mut tasks = Vec::new();
                    for _i in 0u64..4 {
                        tasks.push({
                            let stop = &stop;
                            let waits = &waits;
                            scope_313__.fork(move || -> Result<_, std::convert::Infallible> {
                                let s_ref = stop.share();
                                let w_ref = waits.share();
                                idle_poll_wait_task(s_ref, w_ref);
                                Ok(())
                            })
                        });
                    }
                    tasks.into_iter().for_each(|t| rt::sure(t.join()));
                });
            }
            rt::sure(obs.join());
        });
    }
    let code = Shared::with(&result, |a| a.load(rt::sync::Ordering::Acquire));
    Shared::release_atomic(stop);
    Shared::release_atomic(waits);
    Shared::release_atomic(result);
    if code != 1 {
        r5_child_exit(code as i32);
    }
    r5_child_exit(0);
}

pub(crate) fn disarmed_resume_busy_observer(
    gate_a: u64,
    p_ref: Shared<Atomic<u64>>,
    s_ref: Shared<Atomic<u64>>,
    r_ref: Shared<Atomic<u64>>,
) {
    let mut p_ref_scope = Scoped::new(p_ref, Shared::release_atomic);
    let p_ref = &mut *p_ref_scope;
    let mut s_ref_scope = Scoped::new(s_ref, Shared::release_atomic);
    let s_ref = &mut *s_ref_scope;
    let mut r_ref_scope = Scoped::new(r_ref, Shared::release_atomic);
    let r_ref = &mut *r_ref_scope;
    'defer_316: {
        let (page, ready_code) = idle_poll_await_rescue_ready(3000, 50);
        if page == 0 {
            Shared::with(r_ref, |a| a.store(ready_code, rt::sync::Ordering::Release));
            break 'defer_316;
        }
        // Wait until the worker has surrendered its token via enter_blocking, no token is held,
        // no work is queued, no carrier is booting, and every other live slot is parked. Bound the
        // wait above `CARRIER_IDLE_NS` so a transiently over-spawned retiring slot can finish exiting.
        let parked_timeout_ms = CARRIER_IDLE_NS / 1_000_000 + 2000;
        let mut parked = false;
        for _i in 0..parked_timeout_ms {
            let p_tag = Shared::with(p_ref, |a| a.load(rt::sync::Ordering::Acquire));
            // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
            if p_tag != 0
                && pool_p_held_seqcst(unsafe { Page::at(page) }) == 0
                && !pool_any_work_on(unsafe { Page::at(page) })
                && pool_booting_count_on(unsafe { Page::at(page) }) == 0
                && idle_poll_other_slots_parked(unsafe { Page::at(page) }, p_tag - 1)
            {
                parked = true;
                break;
            }
            pr2937_sleep_ms(1);
        }
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        if !parked || !idle_poll_await_clotmon_disarmed_settled(unsafe { Page::at(page) }, 3000) {
            Shared::with(r_ref, |a| a.store(52, rt::sync::Ordering::Release));
            break 'defer_316;
        }
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        let gen_disarmed = unsafe { Word::at(page + POOL_RESCUE_GEN_OFF) }
            .r32()
            .load(rt::sync::Ordering::SeqCst);
        // Advance past the initial 230 +- 23 ms controller epoch while DISARMED so waking the worker
        // deterministically hits the post-disarm CPU baseline -> BACKOFF -> ARMED_IDLE path.
        pr2937_sleep_ms(300);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        if unsafe { Word::at(page + POOL_CLOTMON_ARMED_OFF) }
            .r32()
            .load(rt::sync::Ordering::SeqCst)
            != CLOTMON_STATE_DISARMED
        {
            Shared::with(r_ref, |a| a.store(55, rt::sync::Ordering::Release));
            break 'defer_316;
        }
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        if unsafe { Word::at(page + POOL_RESCUE_GEN_OFF) }
            .r32()
            .load(rt::sync::Ordering::SeqCst)
            != gen_disarmed
        {
            Shared::with(r_ref, |a| a.store(57, rt::sync::Ordering::Release));
            break 'defer_316;
        }
        // Wake the single worker in place (exit_blocking -> pool_p_retake, zero enqueueing).
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(gate_a) }
            .r32()
            .store(1, rt::sync::Ordering::SeqCst);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        os::wake_one(unsafe { Word::at(gate_a) }.r32());
        // Clotmon must wake from DISARMED, enter BACKOFF for its baseline slice, then observe
        // sustained CPU, exit BACKOFF, and resume normal ~230 ms monitoring (`CLOTMON_STATE_ARMED_IDLE`).
        let mut woke = false;
        for _i in 0u64..1000 {
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            if unsafe { Word::at(page + POOL_RESCUE_GEN_OFF) }
                .r32()
                .load(rt::sync::Ordering::SeqCst)
                != gen_disarmed
                || unsafe { Word::at(page + POOL_CLOTMON_ARMED_OFF) }
                    .r32()
                    .load(rt::sync::Ordering::SeqCst)
                    != CLOTMON_STATE_DISARMED
            {
                woke = true;
                break;
            }
            pr2937_sleep_ms(1);
        }
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let entered_backoff =
            idle_poll_await_clotmon_state(unsafe { Page::at(page) }, CLOTMON_STATE_BACKOFF, 1000);
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let resumed = idle_poll_await_clotmon_state(
            unsafe { Page::at(page) },
            CLOTMON_STATE_ARMED_IDLE,
            3000,
        );
        let code: u64 = if !woke {
            53
        } else if !entered_backoff {
            56
        } else if !resumed {
            54
        } else {
            1
        };
        Shared::with(r_ref, |a| a.store(code, rt::sync::Ordering::Release));
    };
    {
        Shared::with(s_ref, |a| a.store(1, rt::sync::Ordering::Release));
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(gate_a) }
            .r32()
            .store(1, rt::sync::Ordering::SeqCst);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        os::wake_one(unsafe { Word::at(gate_a) }.r32());
    }
}

pub(crate) fn disarmed_resume_busy_child() {
    let gate_a = r5_zero_buf(8);
    let parked = Shared::<Atomic<u64>>::new_atomic(&0);
    let stop = Shared::<Atomic<u64>>::new_atomic(&0);
    let result = Shared::<Atomic<u64>>::new_atomic(&0);
    {
        let off__ = os::off_pool();
        rt::tasks::scope(|scope_319__| {
            let obs = {
                let parked = &parked;
                let result = &result;
                let stop = &stop;
                scope_319__.fork(move || -> Result<_, std::convert::Infallible> {
                    let p_ref = parked.share();
                    let s_ref = stop.share();
                    let r_ref = result.share();
                    disarmed_resume_busy_observer(gate_a, p_ref, s_ref, r_ref);
                    Ok(())
                })
            };
            {
                let _layer_324 = crate::threads::translated::tests::shim3::poll::Live::provide();

                let off__ = os::on_pool();
                rt::tasks::scope(|scope_320__| {
                    let worker = {
                        let parked = &parked;
                        let stop = &stop;
                        scope_320__.fork(move || -> Result<_, std::convert::Infallible> {
                            let p_ref = parked.share();
                            let s_ref = stop.share();
                            let mut p_ref_scope = Scoped::new(p_ref, Shared::release_atomic);
                            let p_ref = &mut *p_ref_scope;
                            let mut s_ref_scope = Scoped::new(s_ref, Shared::release_atomic);
                            let s_ref = &mut *s_ref_scope;
                            let tok = enter_blocking(BlockKind::Readiness);
                            let p = os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire);
                            let slot_tag = if p != 0 {
                                // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                                pool_slot_peek(unsafe { Page::at(p) }) + 1
                            } else {
                                POOL_MAX_SLOTS + 1
                            };
                            Shared::with(p_ref, |a| a.store(slot_tag, rt::sync::Ordering::Release));
                            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                            while unsafe { Word::at(gate_a) }
                                .r32()
                                .load(rt::sync::Ordering::SeqCst)
                                == 0
                            {
                                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                                os::park(unsafe { Word::at(gate_a) }.r32(), 0);
                            }
                            exit_blocking(tok);
                            // Burn CPU without queueing work or calling pool_width().
                            let mut acc: u64 = 1;
                            while Shared::with(s_ref, |a| a.load(rt::sync::Ordering::Acquire)) == 0
                            {
                                for _k in 0u64..10_000 {
                                    acc = u64_add_wrap(acc, 1);
                                }
                                let _ = std::hint::black_box::<u64>(acc);
                            }
                            Ok(())
                        })
                    };
                    rt::sure(worker.join());
                });
            }
            rt::sure(obs.join());
        });
    }
    let code = Shared::with(&result, |a| a.load(rt::sync::Ordering::Acquire));
    Shared::release_atomic(parked);
    Shared::release_atomic(stop);
    Shared::release_atomic(result);
    os::rt_free(gate_a);
    if code != 1 {
        r5_child_exit(code as i32);
    }
    r5_child_exit(0);
}

#[test]
fn idle_telemetry_gate_backoff_and_rescue_wake_invariants_keep_timed_waits_quiet() {
    rt::testing::check(|| {
        // Pure CPU quietness predicate: quiet below 100 permille, busy at/above 100, fail-open on 0/backwards.
        assert!(pool_idle_cpu_quiet(
            1_000_000_000,
            10_000_000,
            1_230_000_000,
            10_000_000
        ));
        assert!(pool_idle_cpu_quiet(
            1_000_000_000,
            10_000_000,
            1_230_000_000,
            10_500_000
        ));
        assert!(pool_idle_cpu_quiet(
            1_000_000_000,
            10_000_000,
            1_230_000_000,
            32_999_999
        ));
        assert!(!pool_idle_cpu_quiet(
            1_000_000_000,
            10_000_000,
            1_230_000_000,
            33_000_000
        ));
        assert!(!pool_idle_cpu_quiet(
            1_000_000_000,
            10_000_000,
            1_230_000_000,
            240_000_000
        ));
        assert!(!pool_idle_cpu_quiet(
            1_000_000_000,
            0,
            1_230_000_000,
            10_000_000
        ));
        assert!(!pool_idle_cpu_quiet(
            1_000_000_000,
            10_000_000,
            1_230_000_000,
            0
        ));
        assert!(!pool_idle_cpu_quiet(
            1_230_000_000,
            10_000_000,
            1_230_000_000,
            10_000_000
        ));
        assert!(!pool_idle_cpu_quiet(
            1_230_000_000,
            10_000_000,
            1_000_000_000,
            10_000_000
        ));
        assert!(!pool_idle_cpu_quiet(
            1_000_000_000,
            10_000_000,
            1_230_000_000,
            9_999_999
        ));
        // Exponential idle probe backoff: 460 ms -> 920 ms -> 1.84 s -> 3.68 s -> 5 s cap (overflow-safe).
        assert_eq!(pool_idle_sample_backoff_ns(0), POOL_IDLE_SAMPLE_MIN_NS);
        assert_eq!(
            pool_idle_sample_backoff_ns(POOL_IDLE_SAMPLE_MIN_NS),
            920_000_000
        );
        assert_eq!(pool_idle_sample_backoff_ns(920_000_000), 1_840_000_000);
        assert_eq!(pool_idle_sample_backoff_ns(1_840_000_000), 3_680_000_000);
        assert_eq!(
            pool_idle_sample_backoff_ns(3_680_000_000),
            POOL_IDLE_SAMPLE_MAX_NS
        );
        assert_eq!(
            pool_idle_sample_backoff_ns(POOL_IDLE_SAMPLE_MAX_NS),
            POOL_IDLE_SAMPLE_MAX_NS
        );
        assert_eq!(
            pool_idle_sample_backoff_ns(u64::MAX),
            POOL_IDLE_SAMPLE_MAX_NS
        );
        {
            let c1 = os::proc_cpu_ns();
            let c2 = os::proc_cpu_ns();
            assert!(c1 > 0 && c2 >= c1);
        }
        // On a live root page: pool_p_retake wakes DISARMED (preserving DISARMED => p_held == 0) and
        // stays quiet on BACKOFF; pool_width_nudge_narrow wakes DISARMED and BACKOFF even when the
        // probe flag is already 1, and stays quiet on ARMED_IDLE.
        if os::steps() == 0 {
            let st_unit = rt::test::run_child(|| {
                let p = r5_zero_buf(POOL_PAGE_BYTES);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(p + POOL_PAGE_GEN_OFF) }
                    .r64()
                    .store(11, rt::sync::Ordering::Release);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(p + POOL_STATE_OFF) }
                    .r32()
                    .store(POOL_RUNNING, rt::sync::Ordering::Release);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(p + POOL_WIDTH_OFF) }
                    .r64()
                    .store(8, rt::sync::Ordering::Release);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(p + POOL_BASE_CAP_OFF) }
                    .r64()
                    .store(8, rt::sync::Ordering::Release);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(p + POOL_BASE_TARGET_OFF) }
                    .r64()
                    .store(4, rt::sync::Ordering::Release);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(p + POOL_TARGET_OFF) }
                    .r64()
                    .store(4, rt::sync::Ordering::Release);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(p + POOL_SPAWNED_OFF) }
                    .r64()
                    .store(4, rt::sync::Ordering::Release);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(p + POOL_RESCUE_STATE_OFF) }
                    .r64()
                    .store(2, rt::sync::Ordering::SeqCst);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(p + POOL_RESCUE_SNAP_OFF) }
                    .r64()
                    .store(1, rt::sync::Ordering::Release);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(p + POOL_CLOTMON_ARMED_OFF) }
                    .r32()
                    .store(CLOTMON_STATE_BACKOFF, rt::sync::Ordering::SeqCst);
                os::root(ROOT_POOL_LIMIT).store(0, rt::sync::Ordering::Release);
                os::root(ROOT_POOL_PAGE).store(p, rt::sync::Ordering::SeqCst);
                // BACKOFF suppresses pool_p_retake nudges.
                // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                pool_p_retake(unsafe { Page::at(p) }, 1);
                // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                if !pool_slot_holds_p(unsafe { Page::at(p) }, 1) {
                    r5_child_exit(10);
                }
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                if unsafe { Word::at(p + POOL_RESCUE_GEN_OFF) }
                    .r32()
                    .load(rt::sync::Ordering::SeqCst)
                    != 0
                {
                    r5_child_exit(11);
                }
                // DISARMED is woken by pool_p_retake so resumed CPU work is never stranded.
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(p + POOL_CLOTMON_ARMED_OFF) }
                    .r32()
                    .store(CLOTMON_STATE_DISARMED, rt::sync::Ordering::SeqCst);
                // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                pool_p_retake(unsafe { Page::at(p) }, 2);
                // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                if !pool_slot_holds_p(unsafe { Page::at(p) }, 2) {
                    r5_child_exit(12);
                }
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                let g_after_retake = unsafe { Word::at(p + POOL_RESCUE_GEN_OFF) }
                    .r32()
                    .load(rt::sync::Ordering::SeqCst);
                if g_after_retake == 0 {
                    r5_child_exit(13);
                }
                // Narrowed-to-1 width probe wakes BACKOFF even when probe flag is already 1, and stays quiet on ARMED_IDLE.
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(p + POOL_TARGET_OFF) }
                    .r64()
                    .store(1, rt::sync::Ordering::Release);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(p + POOL_CLOTMON_ARMED_OFF) }
                    .r32()
                    .store(CLOTMON_STATE_BACKOFF, rt::sync::Ordering::SeqCst);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(p + POOL_WIDTH_PROBE_OFF) }
                    .r32()
                    .store(1, rt::sync::Ordering::SeqCst);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(p + POOL_RESCUE_NEEDED_OFF) }
                    .r32()
                    .store(0, rt::sync::Ordering::SeqCst);
                // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                pool_width_nudge_narrow(unsafe { Page::at(p) });
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                let g1 = unsafe { Word::at(p + POOL_RESCUE_GEN_OFF) }
                    .r32()
                    .load(rt::sync::Ordering::SeqCst);
                if g1 == g_after_retake {
                    r5_child_exit(14);
                }
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(p + POOL_CLOTMON_ARMED_OFF) }
                    .r32()
                    .store(CLOTMON_STATE_ARMED_IDLE, rt::sync::Ordering::SeqCst);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                unsafe { Word::at(p + POOL_RESCUE_NEEDED_OFF) }
                    .r32()
                    .store(0, rt::sync::Ordering::SeqCst);
                // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
                pool_width_nudge_narrow(unsafe { Page::at(p) });
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                let g2 = unsafe { Word::at(p + POOL_RESCUE_GEN_OFF) }
                    .r32()
                    .load(rt::sync::Ordering::SeqCst);
                if g2 != g1 {
                    r5_child_exit(15);
                }
                r5_child_exit(0);
            })?;
            assert!((st_unit & 127) == 0 && ((st_unit >> 8) & 255) == 0);
            // Live end-to-end: timed Poll.wait tasks hold rescue in BACKOFF with zero peer nudges,
            // and a tickless disarmed worker resuming busy CPU without enqueueing enters BACKOFF and re-arms sampling.
            let st_quiet = rt::test::run_child(|| idle_poll_quiet_rescue_child())?;
            assert!((st_quiet & 127) == 0 && ((st_quiet >> 8) & 255) == 0);
            let st_resume = rt::test::run_child(|| disarmed_resume_busy_child())?;
            assert!((st_resume & 127) == 0 && ((st_resume >> 8) & 255) == 0);
        };
        Ok(())
    });
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum HeldLockKind {
    Mutex_,
    Semaphore_,
    AllMutex_,
}

/// One arm of the deterministic held-lock `par_map` / `all` test: the holder's own slot waits until
/// a peer carrier claims the sibling arm, then finishes immediately so the holder enters its join
/// while the peer stays parked on `release_peer`.
pub(crate) fn held_deterministic_arm(
    holder_slot: u64,
    peer_in_par: &WaitFlag,
    release_peer: &WaitFlag,
) -> u64 {
    if pool_slot() == holder_slot {
        let t0 = os::monotonic_ns();
        while !peer_in_par.is_set() && sub_sat_u64(os::monotonic_ns(), t0) < 3_000_000_000 {
            os::yield_now();
        }
        return 1;
    }
    peer_in_par.notify_all();
    if !release_peer.wait_timeout(10_000_000_000) {
        r5_child_exit(82);
    }
    1
}

/// Runs the inner parallel section under `m` or `s` for [[held_lock_par_map_deterministic_child]].
pub(crate) fn held_deterministic_run_inner(
    kind: HeldLockKind,
    holder_slot: u64,
    peer_in_par: &WaitFlag,
    release_peer: &WaitFlag,
) -> u64 {
    match kind {
        HeldLockKind::AllMutex_ => {
            let (a, b) = rt::tasks::scope(|scope_326__| {
                let one = scope_326__.fork(move || -> Result<_, std::convert::Infallible> {
                    Ok(held_deterministic_arm(
                        holder_slot,
                        peer_in_par,
                        release_peer,
                    ))
                });
                let two = scope_326__.fork(move || -> Result<_, std::convert::Infallible> {
                    Ok(held_deterministic_arm(
                        holder_slot,
                        peer_in_par,
                        release_peer,
                    ))
                });
                (rt::sure(one.join()), rt::sure(two.join()))
            });
            a + b
        }
        HeldLockKind::Mutex_ | HeldLockKind::Semaphore_ => {
            let xs: [u64; 2] = [0, 1];
            let ys = rt::tasks::par_map(&xs, |&_x| {
                held_deterministic_arm(holder_slot, peer_in_par, release_peer)
            });
            ys[0] + ys[1]
        }
    }
}

/// Acquires `m` or `s` and runs [[held_deterministic_run_inner]] (named fn so `m.with` stays
/// outside `fork`).
pub(crate) fn held_deterministic_holder_body(
    kind: HeldLockKind,
    m: &Mutex<u64>,
    s: &Semaphore,
    seen: &Atomic<u64>,
    hs: u64,
    peer_in_par: &WaitFlag,
    release_peer: &WaitFlag,
) {
    match kind {
        HeldLockKind::Semaphore_ => {
            s.acquire(1);
            let add = held_deterministic_run_inner(kind, hs, peer_in_par, release_peer);
            let _ = seen.fetch_add(add, rt::sync::Ordering::AcqRel);
            s.release(1);
        }
        HeldLockKind::Mutex_ | HeldLockKind::AllMutex_ => {
            rt::sure(m.with(|v| -> Result<_, std::convert::Infallible> {
                *v += held_deterministic_run_inner(kind, hs, peer_in_par, release_peer);
                Ok(())
            }));
        }
    }
}

/// Acquires `m` or `s` and adds 100 (named fn so `m.with` stays outside `fork`).
pub(crate) fn held_deterministic_contender_body(
    kind: HeldLockKind,
    m: &Mutex<u64>,
    s: &Semaphore,
    seen: &Atomic<u64>,
) {
    match kind {
        HeldLockKind::Semaphore_ => {
            s.acquire(1);
            let _ = seen.fetch_add(100, rt::sync::Ordering::AcqRel);
            s.release(1);
        }
        HeldLockKind::Mutex_ | HeldLockKind::AllMutex_ => {
            rt::sure(m.with(|v| -> Result<_, std::convert::Infallible> {
                *v += 100;
                Ok(())
            }));
        }
    }
}

/// Deterministic regression for #4416 on a full 3-slot pool (`pool_carriers_full`): a worker
/// holding a `Mutex` or `Semaphore` permit while waiting in `par_map` (or `all`) must deep-park and
/// ignore an unrelated queued sibling that asks for the same lock or permit, even after an explicit
/// wakeup.
pub(crate) fn held_lock_par_map_deterministic_child(kind: HeldLockKind) -> i32 {
    if sync02_fixed_pool(3) != 3 {
        return 70;
    }
    // SAFETY: both names are for the same words, and the second record is not larger.
    let page: Page = unsafe { Page::at(pool_at(0).addr()) };
    let m = Mutex::<u64>::new(0u64);
    let s = Semaphore::new(1);
    let seen = Atomic::new(0u64);
    let holder_slot = Atomic::new(0u64);
    let contender_started = Atomic::new(0u64);
    let h_started = WaitFlag::new();
    let p_started = WaitFlag::new();
    let p_go = WaitFlag::new();
    let h_go = WaitFlag::new();
    let peer_in_par = WaitFlag::new();
    let release_peer = WaitFlag::new();
    let rc: i32 = {
        let off__ = os::on_pool();
        rt::tasks::scope(|scope_327__| {
            let holder = {
                let h_go = &h_go;
                let h_started = &h_started;
                let holder_slot = &holder_slot;
                let m = &m;
                let peer_in_par = &peer_in_par;
                let release_peer = &release_peer;
                let s = &s;
                let seen = &seen;
                scope_327__.fork(move || -> Result<_, std::convert::Infallible> {
                    let hs = pool_slot();
                    holder_slot.store(hs, rt::sync::Ordering::Release);
                    h_started.notify_all();
                    if !h_go.wait_timeout(5_000_000_000) {
                        r5_child_exit(83);
                    }
                    held_deterministic_holder_body(kind, m, s, seen, hs, peer_in_par, release_peer);
                    Ok(())
                })
            };
            if !h_started.wait_timeout(5_000_000_000) {
                r5_child_exit(71);
            }
            let primer = {
                let p_go = &p_go;
                let p_started = &p_started;
                scope_327__.fork(move || -> Result<_, std::convert::Infallible> {
                    p_started.notify_all();
                    if !p_go.wait_timeout(5_000_000_000) {
                        r5_child_exit(84);
                    };
                    Ok(())
                })
            };
            if !p_started.wait_timeout(5_000_000_000) {
                r5_child_exit(72);
            }
            p_go.notify_all();
            rt::sure(primer.join());
            if !pool_carriers_full(page) {
                r5_child_exit(73);
            }
            let hs = holder_slot.load(rt::sync::Ordering::Acquire);
            if hs == 0 || hs >= 3 {
                r5_child_exit(74);
            }
            h_go.notify_all();
            if !peer_in_par.wait_timeout(5_000_000_000) {
                r5_child_exit(75);
            }
            let bit = 1u64 << hs;
            let dh = page_deque_at(page, hs);
            let t0 = os::monotonic_ns();
            let (wl0, init_shallow) = loop {
                let wl = dh.w64(DQ_WAIT_LIVE).load(rt::sync::Ordering::Acquire);
                let pk = page.w64(POOL_PARKED_OFF).load(rt::sync::Ordering::Acquire);
                let dpk = page
                    .w64(POOL_DEEP_PARKED_OFF)
                    .load(rt::sync::Ordering::Acquire);
                if wl != 0 && ((pk | dpk) & bit) != 0 {
                    break (wl, (pk & bit) != 0);
                }
                if sub_sat_u64(os::monotonic_ns(), t0) > 3_000_000_000 {
                    break (0, false);
                }
                os::yield_now();
            };
            if wl0 == 0 {
                r5_child_exit(76);
            }
            // Queue an unrelated outer sibling requesting the held lock/permit, then force a full
            // wake -> rescan -> repark cycle verified by `DQ_WAIT_SEQ` advancing across both
            // `pool_wait_meta_clear` (+2) and `pool_wait_meta_set` (+2).
            let contender = {
                let contender_started = &contender_started;
                let m = &m;
                let s = &s;
                let seen = &seen;
                scope_327__.fork(move || -> Result<_, std::convert::Infallible> {
                    contender_started.store(1, rt::sync::Ordering::Release);
                    held_deterministic_contender_body(kind, m, s, seen);
                    Ok(())
                })
            };
            let seq0 = dh.w64(DQ_WAIT_SEQ).load(rt::sync::Ordering::SeqCst);
            pool_wake_at(page, hs);
            let t1 = os::monotonic_ns();
            let mut last_poke = t1;
            let mut saw_shallow = init_shallow;
            let reparked_deep = loop {
                let seq1 = dh.w64(DQ_WAIT_SEQ).load(rt::sync::Ordering::Acquire);
                let wl = dh.w64(DQ_WAIT_LIVE).load(rt::sync::Ordering::Acquire);
                let pk = page.w64(POOL_PARKED_OFF).load(rt::sync::Ordering::Acquire);
                let dpk = page
                    .w64(POOL_DEEP_PARKED_OFF)
                    .load(rt::sync::Ordering::Acquire);
                if (pk & bit) != 0 {
                    saw_shallow = true;
                }
                if seq1 >= seq0 + 4
                    && (seq1 & 1) == 0
                    && wl == wl0
                    && (dpk & bit) != 0
                    && (pk & bit) == 0
                {
                    break true;
                }
                let now = os::monotonic_ns();
                if sub_sat_u64(now, t1) > 3_000_000_000 {
                    break false;
                }
                if sub_sat_u64(now, last_poke) >= 50_000_000 {
                    pool_wake_at(page, hs);
                    last_poke = now;
                }
                os::yield_now();
            };
            if saw_shallow || !reparked_deep {
                r5_child_exit(77);
            }
            if contender_started.load(rt::sync::Ordering::Acquire) != 0 {
                r5_child_exit(78);
            }
            release_peer.notify_all();
            rt::sure(holder.join());
            rt::sure(contender.join());
            0
        })
    };
    let total = Mutex::into_inner(m) + seen.load(rt::sync::Ordering::Acquire);
    let _ = Atomic::into_inner(seen);
    let _ = Atomic::into_inner(holder_slot);
    let _ = Atomic::into_inner(contender_started);
    WaitFlag::close(h_started);
    WaitFlag::close(p_started);
    WaitFlag::close(p_go);
    WaitFlag::close(h_go);
    WaitFlag::close(peer_in_par);
    WaitFlag::close(release_peer);
    if rc != 0 {
        rc
    } else if total != 102 {
        79
    } else {
        0
    }
}

/// Small CPU step used by [[held_lock_par_map_stress_child]] to overlap `par_map` chunks.
pub(crate) fn held_stress_step(x: u64) -> u64 {
    let mut s = x;
    for i in 0..20_000u64 {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(i);
    }
    1 + s / u64::MAX
}

/// Inner 2-item `par_map` (named fn so the inner closure stays outside the outer `par_map`).
pub(crate) fn held_stress_pair(x: u64) -> u64 {
    let pair: [u64; 2] = [x, x + 10];
    let zs = rt::tasks::par_map(&pair, |&z| held_stress_step(z));
    zs[0] + zs[1]
}

/// Nested `par_map` sum (4 outer x 2 inner = 8) so the stress test also covers nested liveness.
pub(crate) fn held_stress_total(xs: &[u64]) -> u64 {
    let ys = rt::tasks::par_map(xs, |&x| held_stress_pair(x));
    let mut n: u64 = 0;
    for &y in ys.iter() {
        n += y;
    }
    n
}

/// One contended task of [[held_lock_par_map_stress_child]] (named fn for `m.with`).
pub(crate) fn held_stress_one(
    kind: HeldLockKind,
    m: &Mutex<u64>,
    s: &Semaphore,
    seen: &Atomic<u64>,
    xs: &[u64],
) {
    match kind {
        HeldLockKind::Semaphore_ => {
            s.acquire(1);
            let _ = seen.fetch_add(held_stress_total(xs), rt::sync::Ordering::AcqRel);
            s.release(1);
        }
        HeldLockKind::Mutex_ | HeldLockKind::AllMutex_ => {
            rt::sure(m.with(|v| -> Result<_, std::convert::Infallible> {
                *v += held_stress_total(xs);
                Ok(())
            }));
        }
    }
}

/// Concurrent regression for #4416 on a saturated 4-slot pool: 20 tasks contend on one `Mutex` or
/// `Semaphore` and run a nested `par_map` while holding it.
pub(crate) fn held_lock_par_map_stress_child(kind: HeldLockKind) -> i32 {
    if sync02_fixed_pool(4) != 4 {
        return 80;
    }
    let xs: [u64; 4] = [1, 2, 3, 4];
    for _round in 0u64..10 {
        let m = Mutex::<u64>::new(0u64);
        let s = Semaphore::new(1);
        let seen = Atomic::new(0u64);
        {
            let off__ = os::on_pool();
            rt::tasks::for_n_unordered(20, 20, |_i| held_stress_one(kind, &m, &s, &seen, &xs));
        }
        let got = Mutex::into_inner(m) + seen.load(rt::sync::Ordering::Acquire);
        let _ = Atomic::into_inner(seen);
        if got != 160 {
            return 81;
        }
    }
    0
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum HeldRunMode {
    Deterministic,
    Stress,
}

// ----- written by hand: what stands for `layer CgroupRead.Memory`, and a test of attributes that Rust sets in one call

/// Answers the reads of control groups from a list, and counts them, until it is dropped.
pub(crate) struct CgroupMemory;
pub(crate) fn cgroup_memory(state: &Shared<Mutex<CgroupReadLog>>) -> CgroupMemory {
    let log = std::ptr::from_ref(state).expose_provenance();
    os::set_cgroup_reader(Some(Box::new(move |path: &[u8]| {
        let wm = os::rt_state_get(STATE_ARENA_WM);
        // SAFETY: the reader goes away with `CgroupMemory`, and the test keeps the list longer than that.
        let log =
            unsafe { &*std::ptr::with_exposed_provenance::<Shared<Mutex<CgroupReadLog>>>(log) };
        let answer = log.with_mutex(|log| {
            cgroup_log_record(log, path, wm, 0);
            let found = log.entries.iter().find(|e| e.path.as_bytes() == path);
            let answer = match found.map(|e| &e.action) {
                None => (CG_ABSENT, Vec::new()),
                Some(CgroupFixtureAction::OpenError) => (CG_ERROR, Vec::new()),
                // An interrupted read is tried again, and the rest is as if it had not been.
                Some(CgroupFixtureAction::Ok(b) | CgroupFixtureAction::EintrThenOk(b)) => {
                    (CG_OK, b.as_bytes().to_vec())
                }
                Some(CgroupFixtureAction::ReadErrorAfter(_)) => (CG_ERROR + 0x80, Vec::new()),
            };
            if answer.0 != CG_ABSENT && answer.0 != CG_ERROR {
                log.opens += 1;
                log.closes += 1;
            }
            Ok::<_, std::convert::Infallible>((answer.0 & 0x7F, answer.1))
        });
        answer.unwrap_or_else(|e| match e {})
    })));
    CgroupMemory
}
impl Drop for CgroupMemory {
    fn drop(&mut self) {
        os::set_cgroup_reader(None);
    }
}

/// "worker stacks request a pthread guard of at least 64 KiB"
#[test]
fn worker_stacks_request_a_pthread_guard_of_at_least_64_kib() {
    assert!(WORKER_GUARD_BYTES >= 65_536);
    assert_eq!(os::carrier_guard_bytes(), Some(65_536));
}

pub(crate) fn held_lock_run_child(kind: HeldLockKind, mode: HeldRunMode) -> i32 {
    let run = || {
        // A child that hangs ends by itself.
        crate::threads::translated::tests::shim3::a17_wait_unwind_child::alarm(15);
        r5_child_exit(match mode {
            HeldRunMode::Deterministic => held_lock_par_map_deterministic_child(kind),
            HeldRunMode::Stress => held_lock_par_map_stress_child(kind),
        });
    };
    rt::test::run_child(run).unwrap_or(-1)
}
/// "par_map and all under a held Mutex or Semaphore never run unrelated jobs when pool is full"
#[test]
fn par_map_and_all_under_a_held_mutex_or_semaphore_never_run_unrelated_jobs_when_pool_is_full() {
    assert_eq!(
        (os::tls_get(TLS_FLAGS) & (POOL_WORKER_BIT | BLK_WORKER_BIT)),
        0
    );
    assert_eq!(
        held_lock_run_child(HeldLockKind::Mutex_, HeldRunMode::Deterministic),
        0
    );
    assert_eq!(
        held_lock_run_child(HeldLockKind::Semaphore_, HeldRunMode::Deterministic),
        0
    );
    assert_eq!(
        held_lock_run_child(HeldLockKind::AllMutex_, HeldRunMode::Deterministic),
        0
    );
    assert_eq!(
        held_lock_run_child(HeldLockKind::Mutex_, HeldRunMode::Stress),
        0
    );
    assert_eq!(
        held_lock_run_child(HeldLockKind::Semaphore_, HeldRunMode::Stress),
        0
    );
}

/// "pids_max_parse rejects trailing junk, overflow, signs, and embedded NUL"
#[test]
fn pids_max_parse_rejects_trailing_junk_overflow_signs_and_embedded_nul() {
    let cases: [(&[u8], u64); 26] = [
        (b"1024", 1024),
        (b"1024\n", 1024),
        (b"1024\r\n", 1024),
        (b"1024  \t\r\n", 1024),
        (b"18446744073709551615\n", u64::MAX),
        (b"18446744073709551616\n", 0),
        (b"99999999999999999999999\n", 0),
        (b"max", 0),
        (b"max\n", 0),
        (b"max1", 0),
        (b"maximum\n", 0),
        (b"", 0),
        (b"\n", 0),
        (b"   \n", 0),
        (b"0", 0),
        (b"0\n", 0),
        (b"-1\n", 0),
        (b"+12\n", 0),
        (b" 12\n", 0),
        (b"123abc", 0),
        (b"123abc\n", 0),
        (b"123 456\n", 0),
        (b"123\njunk", 0),
        (b"123\0", 0),
        (b"123\0\n", 0),
        (b"123\n\0", 0),
    ];
    for (text, want) in cases {
        assert_eq!(
            pids_max_parse(text),
            want,
            "{:?}",
            text.escape_ascii().to_string()
        );
    }
    assert_eq!(pids_max_parse(b"123\x0b"), 0);
    assert_eq!(pids_max_parse(b"123\x0c"), 0);

    // A malformed leaf pids.max with trailing junk must not mask a valid ancestor limit.
    let (pids, quota, _, _, _, _, _, opens, closes) = cgroup_probe_with_fixture(
        vec![
            cgroup_ok_entry("/proc/self/cgroup", "0::/team/leaf\n"),
            cgroup_ok_entry(
                "/proc/self/mountinfo",
                "31 25 0:26 / /cg/m rw - cgroup2 cgroup2 rw\n",
            ),
            cgroup_ok_entry("/cg/m/team/leaf/pids.max", "12abc\n"),
            cgroup_ok_entry("/cg/m/team/pids.max", "64\n"),
        ],
        CgroupProbe::PidsOnly,
    );
    assert_eq!((pids, quota, opens), (64, 0, closes));
}

/// "POOL_EXT_ACTIVE_OFF tracks off-pool helpers and worker local pops record exec_live". Without what it asks of the recovery (`unwind_*`), and
/// without `job_forked_inline`, which belongs to the numbers of jobs. Neither is translated.
#[test]
fn pool_ext_active_off_tracks_off_pool_helpers_and_worker_local_pops_record_exec_live() {
    assert_eq!(POOL_EXT_ACTIVE_OFF, 47232);
    assert_eq!(POOL_EXT_ACTIVE_OFF & 127, 0);
    const { assert!(POOL_EXT_ACTIVE_OFF >= POOL_HOOK_OFF + 128) };
    const { assert!(POOL_EXT_ACTIVE_OFF + 128 <= POOL_PAGE_BYTES) };
    assert_eq!(POOL_INLINE_SLOT, POOL_MAX_SLOTS + 1);
    assert_ne!(POOL_INLINE_SLOT, BLOCKING_ENTRY_ARG);
    let status = rt::test::run_child(|| {
        let at = unwind_zero_buf(POOL_PAGE_BYTES);
        // SAFETY: the buffer is as large as a page of the pool, has only zeroes, and is never given back.
        let page = unsafe { Page::at(at) };
        // SAFETY: the words that the test makes are never given back.
        let word = |at: u64| unsafe { Word::at(at) };
        let read = |at: u64| word(at).r64().load(rt::sync::Ordering::Acquire);
        let ext = || {
            page.w64(POOL_EXT_ACTIVE_OFF)
                .load(rt::sync::Ordering::Acquire)
        };
        let epoch = || {
            page.w64(POOL_WAKE_EPOCH_OFF)
                .load(rt::sync::Ordering::Acquire)
        };
        page.w32(POOL_STATE_OFF)
            .store(POOL_RUNNING, rt::sync::Ordering::Release);
        page.w64(POOL_WIDTH_OFF)
            .store(2, rt::sync::Ordering::Release);
        page.w64(POOL_SPAWNED_OFF)
            .store(2, rt::sync::Ordering::Release);
        page.w64(POOL_UNWINDING_OFF)
            .store(1, rt::sync::Ordering::SeqCst);
        os::tls_set(TLS_POOL_RUN_HEAD, 0);

        // 1. Off-pool enter/leave brackets POOL_EXT_ACTIVE_OFF and bumps wake epoch.
        let ep0 = epoch();
        assert_eq!(pool_enter_claim_on(page, POOL_MAX_SLOTS, false), 0);
        assert_eq!((ext(), epoch()), (1, ep0 + 1));
        let _ = pool_enter_claim_on(page, POOL_MAX_SLOTS, false);
        pool_leave_exec_on(page, POOL_MAX_SLOTS, 0);
        assert_eq!(ext(), 1);
        pool_leave_exec_on(page, POOL_MAX_SLOTS, 0);
        assert_eq!(ext(), 0);
        // Saturates at zero.
        pool_leave_exec_on(page, POOL_MAX_SLOTS, 0);
        assert_eq!(ext(), 0);

        // 3. pool_run_inline records POOL_INLINE_SLOT without modifying POOL_EXT_ACTIVE_OFF.
        os::root(ROOT_POOL_PAGE).store(at, rt::sync::Ordering::Release);
        let seen_slot = unwind_zero_buf(8);
        let live_inl = unwind_zero_buf(8);
        word(live_inl).r64().store(1, rt::sync::Ordering::Release);
        let (code, env, pay) = os::parts(Box::leak(Box::new(move || {
            let f = os::tls_get(TLS_POOL_RUN_HEAD);
            word(seen_slot)
                .r64()
                .store(read(f + RUN_FRAME_SLOT), rt::sync::Ordering::Release);
        })));
        pool_run_inline(live_inl, code, env, pay);
        assert_eq!(read(seen_slot), POOL_INLINE_SLOT);
        assert_eq!(ext(), 0);
        assert_eq!(read(live_inl) & LIVE_COUNT, 0);

        // 4. Non-migrated local pop on me = 1 records exec_live and bumps DQ_HELP.
        let d1 = page_deque_at(page, 1);
        let d1_ring = unwind_zero_buf(RING_SLOTS << 6);
        d1.w64(DQ_RING).set(d1_ring);
        let _ = pool_mark_bit(page.word(POOL_P_MASK_OFF), 1, true);
        let seen = unwind_zero_buf(16);
        let live_run = unwind_zero_buf(8);
        word(live_run).r64().store(1, rt::sync::Ordering::Release);
        // SAFETY: the first slot of the ring that the test made.
        p3_put_job(unsafe { Slot::at(d1_ring) }, live_run, move || {
            let live = page_exec_live_at(page, 1, 0)
                .r64()
                .load(rt::sync::Ordering::Acquire);
            word(seen).r64().store(live, rt::sync::Ordering::Release);
            word(seen + 8)
                .r64()
                .store(pool_ld(d1.word(DQ_HELP)), rt::sync::Ordering::Release);
        });
        d1.w64(DQ_BOTTOM).store(1, rt::sync::Ordering::Release);
        assert!(pool_pop_run_on(page, 1, d1, false, true));
        assert_eq!((read(seen), read(seen + 8)), (live_run, 1));
        assert_eq!(
            page_exec_live_at(page, 1, 0)
                .r64()
                .load(rt::sync::Ordering::Acquire),
            0
        );
        assert_eq!(pool_ld(d1.word(DQ_HELP)), 0);
        assert_eq!(read(live_run) & LIVE_COUNT, 0);
        r5_child_exit(0);
    });
    assert_eq!(status.ok(), Some(0));
}
