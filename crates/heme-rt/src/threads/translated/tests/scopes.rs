use crate::threads::translated::os;
#[allow(unused_imports)]
use crate::threads::translated::tests::shim3::{cgroup_fifo_sys, rt, *};
use crate::threads::translated::*;
use crate::threads::translated::{
    BlockKind, BlockToken, CancelToken, Cancelled, NoError, Timeout, scope_cancelled,
};

#[derive(Debug)]
pub(crate) struct WordErr {
    pub text: Str,
}

/// A heap `str`, or the same word failed as a `WordErr`.
pub(crate) fn heap_word(n: u64, bad: bool) -> Result<Str, WordErr> {
    let w = rt::text(&[&"word-", &n, &"-tail"]);
    if bad {
        return Err(WordErr { text: w.clone() });
    }
    Ok(w)
}

#[test]
fn joining_and_cancelling_finished_tasks_drop_their_heap_owning_result_str_worderr_once() {
    rt::testing::check(|| {
        let _layer_2 = rt::tasks::deterministic();

        let total = rt::tasks::scope_with(2, |scope_1__| {
            let a = scope_1__.fork(move || -> Result<_, WordErr> { Ok(heap_word(1, false)?) });
            let b = scope_1__.fork(move || -> Result<_, WordErr> { Ok(heap_word(2, true)?) });
            let c = scope_1__.fork(move || -> Result<_, WordErr> { Ok(heap_word(3, false)?) });
            let d = scope_1__.fork(move || -> Result<_, WordErr> { Ok(heap_word(4, true)?) });
            c.cancel();
            d.cancel();
            let ra: Result<Str, WordErr> = a.join();
            let rb: Result<Str, WordErr> = b.join();
            let la = match ra {
                Ok(value) => value == "word-1-tail",
                Err(..) => false,
            };
            let lb = match rb {
                Ok(..) => false,
                Err(error) => error.text == "word-2-tail",
            };
            la && lb
        });
        assert!(total);
        Ok(())
    });
}

#[test]
fn cancelled_tasks_still_running_free_their_own_boxes_and_the_scope_s_exit_waits_for_them() {
    rt::testing::check(|| {
        for seed in 1u64..9 {
            rt::tasks::fiber_seed(seed);
            let ran = Atomic::<u64>::new(0);
            // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
            let ran_at = unsafe { Word::of64(&ran) };
            {
                let _layer_5 = rt::tasks::deterministic();

                rt::tasks::scope_with(4, |scope_4__| {
                    let t = scope_4__.fork(move || -> Result<_, WordErr> {
                        rt::tasks::fiber_sleep(3600000000000);
                        let _ = ran_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                        Ok(heap_word(5, false)?)
                    });
                    let u = scope_4__.fork(move || -> Result<_, WordErr> {
                        rt::tasks::fiber_sleep(7200000000000);
                        let _ = ran_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                        Ok(heap_word(6, true)?)
                    });
                    let v = scope_4__.fork(move || -> Result<_, WordErr> {
                        let _ = ran_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                        Ok(heap_word(7, false)?)
                    });
                    t.cancel();
                    u.cancel();
                    v.cancel();
                });
            }
            assert_eq!(ran.load(rt::sync::Ordering::Acquire), 3);
        }
        Ok(())
    });
}

/// The old slot wait joined the newest child, which here waits on the parent's send after the
/// third fork: a deadlock, though the sleeping child frees its slot an hour in.
#[test]
fn scope_max_concurrency_2_gives_a_slot_to_whichever_child_ends_first_so_a_child_waiting_on_the_parent_never_deadlocks()
 {
    rt::testing::check(|| {
        if os::fibers_active() {
            for seed in 1u64..9 {
                rt::tasks::fiber_seed(seed);
                let got = {
                    let _layer_8 = rt::tasks::deterministic();

                    let ch = rt::Channel::<u64>::new(1);
                    let sum = rt::tasks::scope_with(2, |scope_7__| {
                        let slow =
                            scope_7__.fork(move || -> Result<_, std::convert::Infallible> {
                                rt::tasks::fiber_sleep(3600000000000);
                                Ok(1u64)
                            });
                        let waiter = {
                            let ch = &ch;
                            scope_7__.fork(move || -> Result<_, std::convert::Infallible> {
                                Ok(match ch.recv() {
                                    Ok(v) => v,
                                    Err(ChannelClosed {}) => 0,
                                })
                            })
                        };
                        let third = scope_7__
                            .fork(move || -> Result<_, std::convert::Infallible> { Ok(10u64) });
                        let _ = ch.send(100);
                        let a = match slow.join() {
                            Ok(value) => value,
                            Err(..) => 0,
                        };
                        let b = match waiter.join() {
                            Ok(value) => value,
                            Err(..) => 0,
                        };
                        let c = match third.join() {
                            Ok(value) => value,
                            Err(..) => 0,
                        };
                        a + b + c
                    });
                    let _ = rt::Channel::<u64>::into_vec(ch);
                    sum
                };
                assert_eq!(got, 111);
            }
            Ok(())
        } else {
            let got = {
                let _layer_10 = rt::tasks::deterministic();

                let ch = rt::Channel::<u64>::new(1);
                let _ = ch.send(100);
                let sum = rt::tasks::scope_with(2, |scope_9__| {
                    let first =
                        scope_9__.fork(move || -> Result<_, std::convert::Infallible> { Ok(1u64) });
                    let second = {
                        let ch = &ch;
                        scope_9__.fork(move || -> Result<_, std::convert::Infallible> {
                            Ok(match ch.recv() {
                                Ok(v) => v,
                                Err(ChannelClosed {}) => 0,
                            })
                        })
                    };
                    let third = scope_9__
                        .fork(move || -> Result<_, std::convert::Infallible> { Ok(10u64) });
                    let a = match first.join() {
                        Ok(value) => value,
                        Err(..) => 0,
                    };
                    let b = match second.join() {
                        Ok(value) => value,
                        Err(..) => 0,
                    };
                    let c = match third.join() {
                        Ok(value) => value,
                        Err(..) => 0,
                    };
                    a + b + c
                });
                let _ = rt::Channel::<u64>::into_vec(ch);
                sum
            };
            assert_eq!(got, 111);
            Ok(())
        }
    });
}

#[test]
fn scope_max_concurrency_4_runs_six_children_two_cancelled_mid_sleep_and_exits_only_once_all_six_ended()
 {
    rt::testing::check(|| {
        {
            let _layer_12 = rt::tasks::deterministic();

            let ran = Atomic::<u64>::new(0);
            // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
            let ran_at = unsafe { Word::of64(&ran) };
            let kept = rt::tasks::scope_with(4, |scope_11__| {
                let t1 = scope_11__.fork(move || -> Result<_, WordErr> {
                    rt::tasks::fiber_sleep(10);
                    let _ = ran_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(heap_word(1, false)?)
                });
                let t2 = scope_11__.fork(move || -> Result<_, WordErr> {
                    rt::tasks::fiber_sleep(20);
                    let _ = ran_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(heap_word(2, true)?)
                });
                let t3 = scope_11__.fork(move || -> Result<_, WordErr> {
                    rt::tasks::fiber_sleep(30);
                    let _ = ran_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(heap_word(3, false)?)
                });
                let t4 = scope_11__.fork(move || -> Result<_, WordErr> {
                    rt::tasks::fiber_sleep(40);
                    let _ = ran_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(heap_word(4, false)?)
                });
                let t5 = scope_11__.fork(move || -> Result<_, WordErr> {
                    rt::tasks::fiber_sleep(50);
                    let _ = ran_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(heap_word(5, true)?)
                });
                let t6 = scope_11__.fork(move || -> Result<_, WordErr> {
                    rt::tasks::fiber_sleep(60);
                    let _ = ran_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(heap_word(6, false)?)
                });
                t4.cancel();
                t5.cancel();
                let ok1 = matches!(t1.join(), Ok(..));
                let ok2 = matches!(t2.join(), Ok(..));
                let ok3 = matches!(t3.join(), Ok(..));
                let ok6 = matches!(t6.join(), Ok(..));
                (if ok1 { 1u64 } else { 0 })
                    + (if ok2 { 1 } else { 0 })
                    + (if ok3 { 1 } else { 0 })
                    + (if ok6 { 1 } else { 0 })
            });
            assert!(kept == 3 && ran.load(rt::sync::Ordering::Acquire) == 6);
            Ok(())
        }
    });
}

/// Enters `depth` nested deterministic scopes recursively, verifying each child's token stays
/// inline and observes parent cancellation without allocating heap memory.
pub(crate) fn nested_det_scopes(parent: CancelToken, depth: u64, seed: u64) -> u64 {
    let frame = det_scope_enter(parent, None, seed);
    let tok = frame.token();
    // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
    let inline_ok = tok.cancel_addr == unsafe { Word::of64(&frame.cancel_cell) }.addr()
        && !det_is_cancelled(tok);
    let sub = if depth <= 1 {
        0u64
    } else {
        nested_det_scopes(tok, depth - 1, seed + 1)
    };
    det_scope_exit(&frame);
    if inline_ok && det_is_cancelled(tok) {
        1 + sub
    } else {
        0
    }
}

/// `ScopeFrame.cancel_cell` is stored inline on the frame (zero heap allocation), transitions to
/// cancelled on `det_scope_exit`, and reads cancelled within its frame's lifetime.
#[test]
fn a_scope_s_cancel_cell_lives_inline_on_scopeframe_and_reads_cancelled_once_exited() {
    fn run(seed: u64) -> TestResult {
        rt::tasks::fiber_seed(seed);
        {
            let _layer_13 = rt::tasks::deterministic();

            let frame = det_scope_enter(
                CancelToken {
                    cancel_addr: 0,
                    parent_addr: 0,
                },
                None,
                3 + seed,
            );
            let tok = frame.token();
            // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
            assert_eq!(
                tok.cancel_addr,
                unsafe { Word::of64(&frame.cancel_cell) }.addr()
            );
            assert!(!tok.is_cancelled());
            det_scope_exit(&frame);
            assert!(tok.is_cancelled());
            Ok(())
        }
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

/// 1,000 sequential and nested deterministic scopes reuse stack-inline cancel cells and leak 0 bytes.
#[test]
fn t_1_000_sequential_and_nested_deterministic_scopes_leak_0_bytes() {
    rt::testing::check(|| {
        {
            let _layer_21 = rt::tasks::deterministic();

            let root = CancelToken {
                cancel_addr: 0,
                parent_addr: 0,
            };
            let b0 = rt::perf::heap_bytes();
            let a0 = heap_allocs();
            let mut seq_first: u64 = 0;
            for i in 0u64..1000 {
                let f = det_scope_enter(root, None, i + 1);
                let t = f.token();
                if i == 0 {
                    seq_first = t.cancel_addr;
                }
                // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
                assert!(
                    t.cancel_addr == unsafe { Word::of64(&f.cancel_cell) }.addr()
                        && !t.is_cancelled()
                );
                det_scope_exit(&f);
                assert!(t.is_cancelled());
            }
            assert!(seq_first != 0);
            let mut nested_total: u64 = 0;
            for g in 0u64..100 {
                nested_total = nested_total + nested_det_scopes(root, 10, g + 1);
            }
            assert_eq!(nested_total, 1000);
            let mut expr_total: u64 = 0;
            for _ in 0u64..100 {
                expr_total =
                    expr_total + rt::tasks::scope(|scope_19__| rt::tasks::scope(|scope_20__| 1));
            }
            assert_eq!(expr_total, 100);
            assert_eq!(heap_allocs(), a0);
            assert_eq!(rt::perf::heap_bytes(), b0);
            Ok(())
        }
    });
}

/// A cancelled task's box is freed by the cancel only after its job has finished, and the box a
/// later fork takes back (the allocator hands the same word out again) is written, marked and
/// freed by that fork alone. Under BLOOD_RT_SCRUB=1 a state word read after its free reads 0xdd,
/// so a cancel that freed a running job's box, or a join that read a cancelled one, fails here.
#[test]
fn a_cancel_frees_its_finished_box_and_the_box_a_later_fork_reuses_is_that_fork_s_own() {
    fn run(seed: u64) -> TestResult {
        rt::tasks::fiber_seed(seed);
        {
            let _layer_23 = rt::tasks::deterministic();

            let kept = rt::tasks::scope_with(4, |scope_22__| {
                let a = scope_22__.fork(move || -> Result<_, WordErr> { Ok(heap_word(1, false)?) });
                a.cancel();
                let b = scope_22__.fork(move || -> Result<_, WordErr> { Ok(heap_word(2, false)?) });
                b.cancel();
                let c = scope_22__.fork(move || -> Result<_, WordErr> { Ok(heap_word(3, false)?) });
                let d = scope_22__.fork(move || -> Result<_, WordErr> { Ok(heap_word(4, true)?) });
                let rc: Result<Str, WordErr> = c.join();
                let rd: Result<Str, WordErr> = d.join();
                let okc = match rc {
                    Ok(value) => value == "word-3-tail",
                    Err(..) => false,
                };
                let okd = match rd {
                    Ok(..) => false,
                    Err(error) => error.text == "word-4-tail",
                };
                if okc && okd { 1u64 } else { 0 }
            });
            assert_eq!(kept, 1);
            Ok(())
        }
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn the_outcome_box_s_published_layout_is_payload_16_done_1_cancelled_2_and_a_fork_round_trips_through_it()
 {
    rt::testing::check(|| {
        // The compiler's `conc_fork` (`compiler/check/conc.blood`) allocates and marks the box from
        // these same constants; `compiler/check/conc_tests.blood` pins the payload site it writes.
        // A moved offset or a swapped mark here would corrupt or double-free the box under
        // `BLOOD_RT_SCRUB`, which the join below and the box tests above run under.
        assert!(TASK_BOX_PAYLOAD == 16 && TASK_BOX_DONE == 1 && TASK_BOX_CANCELLED == 2);
        {
            let _layer_25 = rt::tasks::deterministic();

            let ok = rt::tasks::scope(|scope_24__| {
                let t: rt::tasks::Task<'_, Result<u64, std::convert::Infallible>> =
                    scope_24__.fork(move || -> Result<_, std::convert::Infallible> { Ok(7) });
                let had_box = t.has_box();
                let joined: Result<u64, std::convert::Infallible> = t.join();
                let joined_ok = match joined {
                    Ok(value) => value == 7,
                    Err(..) => false,
                };
                if had_box && joined_ok { 1u64 } else { 0 }
            });
            assert_eq!(ok, 1);
            Ok(())
        }
    });
}

/// One leaf of a nested fork tree. A fork body holds the word's address (a `Copy` `u64`), never
/// the cell itself: an interior-mutable cell is affine, so only its address crosses a worker.
pub(crate) fn pool_leaf(hits_at: u64) {
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    let _ = unsafe { Word::at(hits_at) }
        .r64()
        .fetch_add(1, rt::sync::Ordering::AcqRel);
}

/// A scope of `fan` leaf forks, joined by its exit.
pub(crate) fn pool_fan(fan: u64, hits_at: u64) {
    let frame = rt::tasks::scope_enter(make_cancel_token(0, 0), None);
    for _ in 0..fan {
        rt::tasks::task_forget(rt::tasks::fork(&frame, || pool_leaf(hits_at)));
    }
    rt::tasks::scope_exit(&frame);
}

/// A scope of `inner` forks, each a [[pool_fan]].
pub(crate) fn pool_mid(inner: u64, fan: u64, hits_at: u64) {
    let frame = rt::tasks::scope_enter(make_cancel_token(0, 0), None);
    for _ in 0..inner {
        rt::tasks::task_forget(rt::tasks::fork(&frame, || pool_fan(fan, hits_at)));
    }
    rt::tasks::scope_exit(&frame);
}

/// A scope of `outer` forks, each a [[pool_mid]]: three levels of nested scopes.
pub(crate) fn pool_tree(outer: u64, inner: u64, fan: u64, hits_at: u64) {
    let frame = rt::tasks::scope_enter(make_cancel_token(0, 0), None);
    for _ in 0..outer {
        rt::tasks::task_forget(rt::tasks::fork(&frame, || pool_mid(inner, fan, hits_at)));
    }
    rt::tasks::scope_exit(&frame);
}

#[test]
fn pooltasks_forks_run_on_the_pool_joins_return_each_child_s_own_ok_or_err() {
    rt::testing::check(|| {
        let ok = rt::tasks::scope(|scope_29__| {
            let a = scope_29__.fork(move || -> Result<_, WordErr> { Ok(heap_word(1, false)?) });
            let b = scope_29__.fork(move || -> Result<_, WordErr> { Ok(heap_word(2, true)?) });
            let c =
                scope_29__.fork(move || -> Result<_, std::convert::Infallible> { Ok(40u64 + 2) });
            let ra: Result<Str, WordErr> = a.join();
            let rb: Result<Str, WordErr> = b.join();
            let rc: Result<u64, std::convert::Infallible> = c.join();
            let la = match ra {
                Ok(value) => value == "word-1-tail",
                Err(..) => false,
            };
            let lb = match rb {
                Ok(..) => false,
                Err(error) => error.text == "word-2-tail",
            };
            let lc = match rc {
                Ok(value) => value == 42,
                Err(..) => false,
            };
            la && lb && lc
        });
        assert!(ok);
        let cpus: u64 = rt::os::cpu_count();
        let raw = ({
            let _layer_30 = rt::sys::SystemEnv::provide();

            rt::sys::env::var("BLOOD_THREADS")
        })
        .unwrap_or_default();
        let parsed = rt::text::parse_u64(&raw).unwrap_or(0);
        let limit = if parsed > POOL_MAX_SLOTS { 0 } else { parsed };
        let base_want = if limit == 0 {
            cpus.min(POOL_MAX_SLOTS)
        } else {
            limit
        };
        let budget = total_os_threads_max(cpus);
        let cap = POOL_MAX_SLOTS.min(if budget <= 5 { budget } else { budget - 2 });
        let expected = base_want.min(cap);
        let rescue_ok = (budget == 0 || (budget > cap && budget - cap > 1));
        let width = rt::tasks::width();
        if cfg!(target_os = "linux") && limit == 0 && rescue_ok {
            // `pool_initial_want` may narrow the initial target to a Linux cgroup v2 `cpu.max`
            // quota when `BLOOD_THREADS` is unset and rescue headroom exists.
            assert!(width >= 1 && width <= expected);
            Ok(())
        } else {
            assert_eq!(width, expected);
            Ok(())
        }
    });
}

/// 20,220 forks three levels deep: every thread waiting on a child runs jobs meanwhile, so no wait
/// leaves the pool short of threads, and no thread runs more than `HELP_DEPTH_MAX` steals deep.
#[test]
fn pooltasks_20_220_forks_nested_three_deep_across_the_pool_reach_every_leaf_once() {
    rt::testing::check(|| {
        let hits = Atomic::<u64>::new(0);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        pool_tree(20, 10, 100, unsafe { Word::of64(&hits) }.addr());
        assert_eq!(hits.load(rt::sync::Ordering::Acquire), 20000);
        Ok(())
    });
}

#[test]
fn pooltasks_scope_max_concurrency_2_runs_six_children_never_more_than_two_at_once() {
    rt::testing::check(|| {
        let live = Atomic::<u64>::new(0);
        let peak = Atomic::<u64>::new(0);
        let done = Atomic::<u64>::new(0);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let live_at = unsafe { Word::of64(&live) };
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let peak_at = unsafe { Word::of64(&peak) };
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let done_at = unsafe { Word::of64(&done) };
        rt::tasks::scope_with(2, |scope_31__| {
            for _ in 0..6u64 {
                let t = scope_31__.fork(move || -> Result<_, std::convert::Infallible> {
                    let now = live_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel) + 1;
                    loop {
                        let p = peak_at.r64().load(rt::sync::Ordering::Acquire);
                        if now <= p {
                            break;
                        }
                        let (_, won) = peak_at.r64().compare_exchange(
                            p,
                            now,
                            rt::sync::Ordering::AcqRel,
                            rt::sync::Ordering::Acquire,
                        );
                        if won {
                            break;
                        }
                    }
                    for _ in 0..20000u64 {
                        let _ = done_at.r64().load(rt::sync::Ordering::Relaxed);
                    }
                    let _ = live_at.r64().fetch_sub(1, rt::sync::Ordering::AcqRel);
                    let _ = done_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(())
                });
                let _ = t.join();
            }
        });
        assert!(
            done.load(rt::sync::Ordering::Acquire) == 6
                && peak.load(rt::sync::Ordering::Acquire) <= 2
        );
        Ok(())
    });
}

#[test]
fn pooltasks_all_and_race_join_their_arms_on_the_pool() {
    rt::testing::check(|| {
        let (n, s) = rt::sure(rt::tasks::scope(|scope_35__| {
            let arm_35_0__ = scope_35__.fork(move || {
                rt::tasks::all_arm(|| -> Result<_, std::convert::Infallible> { Ok(40u64 + 2) })
            });
            let arm_35_1__ = scope_35__.fork(move || {
                rt::tasks::all_arm(|| -> Result<_, std::convert::Infallible> { Ok("two") })
            });
            match (arm_35_0__.join(), arm_35_1__.join()) {
                (Ok(v0__), Ok(v1__)) => Ok((v0__, v1__)),
                (v0__, v1__) => Err(rt::tasks::first_failure([v0__.err(), v1__.err()], |_| {
                    false
                })),
            }
        }));
        assert!(n == 42 && s == "two");
        let w: u64 = rt::sure({
            let won_36__ = rt::tasks::Winner::new();
            let won_36__ = &won_36__;
            rt::tasks::scope(|scope_36__| {
                let arm_36_0__ = scope_36__.fork(move || {
                    won_36__.arm(0, || -> Result<_, std::convert::Infallible> { Ok(7) })
                });
                let arm_36_1__ = scope_36__.fork(move || {
                    won_36__.arm(1, || -> Result<_, std::convert::Infallible> { Ok(7) })
                });
                won_36__.pick([arm_36_0__.join(), arm_36_1__.join()])
            })
        });
        assert_eq!(w, 7);
        Ok(())
    });
}

/// Natively `std.tasks.Tasks.Deterministic.fork` runs each job inline, so an arm's completion position is
/// its lexical one: the first arm publishes every time (the red probe saw 4 of 8 wrong).
pub(crate) fn native_race_order(counter: &Atomic<u64>) -> u64 {
    let mut misses = 0u64;
    rt::tasks::scope(|scope_37__| {
        for i in 0u64..8 {
            let winner = rt::sure({
                let won_39__ = rt::tasks::Winner::new();
                let won_39__ = &won_39__;
                rt::tasks::scope(|scope_39__| {
                    let arm_39_0__ = scope_39__.fork(move || {
                        won_39__.arm(0, || -> Result<_, std::convert::Infallible> {
                            Ok(counter.fetch_add(1, rt::sync::Ordering::SeqCst))
                        })
                    });
                    let arm_39_1__ = scope_39__.fork(move || {
                        won_39__.arm(1, || -> Result<_, std::convert::Infallible> {
                            Ok(counter.fetch_add(1, rt::sync::Ordering::SeqCst))
                        })
                    });
                    won_39__.pick([arm_39_0__.join(), arm_39_1__.join()])
                })
            });
            if winner != i * 2 {
                misses = misses + 1;
            }
        }
    });
    misses
}

#[test]
fn a_race_picks_the_arm_that_published_first_natively_eight_inline_fork_races_pick_the_left_arm() {
    rt::testing::check(|| {
        let _layer_40 = rt::tasks::deterministic();

        let counter = Atomic::<u64>::new(0);
        let misses = native_race_order(&counter);
        let visits = Atomic::into_inner(counter);
        assert_eq!(visits, 16);
        assert_eq!(misses, 0);
        Ok(())
    });
}

/// A real finish order held open by a flag: the left arm publishes as soon as the right arm has
/// started, and the right arm only publishes after a 100 ms std.tasks.sleep, so the left arm wins every time
/// while the race still has to join the sleeping loser.
pub(crate) fn native_first_publish_race(want: u64, started: &Atomic<u64>) -> u64 {
    rt::sure({
        let won_41__ = rt::tasks::Winner::new();
        let won_41__ = &won_41__;
        rt::tasks::scope(|scope_41__| {
            let arm_41_0__ = scope_41__.fork(move || {
                won_41__.arm(0, || -> Result<_, std::convert::Infallible> {
                    // Bounded handshake: let the right arm start, but never spin unbounded on a 1-thread pool.
                    let mut spins = 0u64;
                    while started.load(rt::sync::Ordering::Acquire) == 0 && spins < 1_000_000 {
                        spins = spins + 1;
                        rt::tasks::fiber_yield();
                    }
                    Ok(want)
                })
            });
            let arm_41_1__ = scope_41__.fork(move || {
                won_41__.arm(1, || -> Result<_, std::convert::Infallible> {
                    started.store(1, rt::sync::Ordering::Release);
                    rt::sys::clock::sleep(rt::Duration {
                        ns: 100 * 1_000_000,
                    });
                    Ok(255)
                })
            });
            won_41__.pick([arm_41_0__.join(), arm_41_1__.join()])
        })
    })
}

#[test]
fn pooltasks_a_race_returns_the_arm_that_published_first_and_joins_a_sleeping_loser() {
    rt::testing::check(|| {
        let _layer_45 = rt::sys::clock::Live::provide();

        rt::tasks::scope(|scope_43__| {
            for want in 0u64..4 {
                let at = rt::sys::clock::now();
                let gate = Atomic::<u64>::new(0);
                let winner = native_first_publish_race(want, &gate);
                let _ = Atomic::into_inner(gate);
                let elapsed = rt::sys::clock::now() - at;
                assert_eq!(winner, want);
                assert!(elapsed >= 100_000_000);
            }
        });
        Ok(())
    });
}

#[test]
fn offpooltasks_a_race_returns_the_arm_that_published_first_and_joins_a_sleeping_loser() {
    rt::testing::check(|| {
        let _layer_48 = rt::sys::clock::Live::provide();

        let off__ = os::off_pool();
        rt::tasks::scope(|scope_46__| {
            for want in 0u64..2 {
                let at = rt::sys::clock::now();
                let gate = Atomic::<u64>::new(0);
                let winner = native_first_publish_race(want, &gate);
                let _ = Atomic::into_inner(gate);
                let elapsed = rt::sys::clock::now() - at;
                assert_eq!(winner, want);
                assert!(elapsed >= 100_000_000);
            }
        });
        Ok(())
    });
}

pub(crate) fn pool_square(x: u64) -> u64 {
    x * x
}

/// One heap block for the results, however many runs: every fork's packet travels inline.
#[test]
fn par_map_on_pooltasks_maps_every_item_once_in_order_into_one_heap_block() {
    rt::testing::check(|| {
        // The start of the pool reads the limits of the system through a buffer on the heap. In Blood that buffer is in the frame.
        rt::tasks::par_map(&[1u64, 2], |&x| x);
        let sizes: Vec<u64> = vec![0, 1, 2, 7, 64, 1000, 4096];
        {
            for &n in sizes.iter() {
                let mut items: Vec<u64> = Vec::with_capacity(n as usize);
                for i in 0..n {
                    items.push(i);
                }
                let a0 = heap_allocs();
                let sq = rt::tasks::par_map(&items, |&x| pool_square(x));
                let a1 = heap_allocs();
                assert!(sq.len() as u64 == n && (n == 0 || a1 - a0 == 1));
                for i in 0..n {
                    assert_eq!(sq[i as usize], i * i);
                }
                let k = 3u64;
                let scaled = rt::tasks::par_map(&items, |&x| x * k + 1);
                for i in 0..n {
                    assert_eq!(scaled[i as usize], i * 3 + 1);
                }
            }
            Ok(())
        }
    });
}

pub(crate) fn pool_word(x: u64) -> Str {
    rt::text(&[&"item-", &x])
}

#[test]
fn par_map_returns_heap_owning_results_built_on_any_thread_in_order() {
    rt::testing::check(|| {
        let mut items: Vec<u64> = Vec::with_capacity(300);
        for i in 0..300u64 {
            items.push(i);
        }
        let words = rt::tasks::par_map(&items, |&x| pool_word(x));
        assert!(words.len() == 300 && words[0] == "item-0" && words[299] == "item-299");
        Ok(())
    });
}

pub(crate) fn nested_row_sum(row: u64) -> u64 {
    let cols: Vec<u64> = vec![1, 2, 3, 4];
    let parts = rt::tasks::par_map(&cols, |&c| c * row);
    let mut s = 0u64;
    for i in 0..parts.len() as u64 {
        s = s + parts[i as usize];
    }
    s
}

/// A helper that itself parallelizes is callable from a `std.tasks.par_map` worker, so parallelism
/// composes: the outer `std.tasks.par_map` fans out, and each worker's inner `std.tasks.par_map` nests on the same pool.
#[test]
fn t_280_par_map_on_pooltasks_calls_a_helper_that_itself_needs_tasks() {
    rt::testing::check(|| {
        let rows: Vec<u64> = vec![1, 2, 3];
        let sums = rt::tasks::par_map(&rows, |&r| nested_row_sum(r));
        assert!(sums.len() == 3 && sums[0] == 10 && sums[1] == 20 && sums[2] == 30);
        Ok(())
    });
}

/// The starvation shape: an outer `std.tasks.par_map` with as many items as the pool is wide (8 on
/// a full machine) whose every worker calls a middle `std.tasks.par_map` whose every worker calls an inner
/// `std.tasks.par_map`. Every pool thread is then busy waiting on its own children, so a pool that parked
/// waiters instead of running their own queued work would deadlock here. Every leaf is counted,
/// so a dropped child (a silent short-circuit) fails the count as loudly as a hang.
pub(crate) fn nested_task_leaf(n: u64, hits_at: u64) -> u64 {
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    let _ = unsafe { Word::at(hits_at) }
        .r64()
        .fetch_add(1, rt::sync::Ordering::AcqRel);
    n
}

pub(crate) fn nested_task_inner(base: u64, hits_at: u64) -> u64 {
    let xs: Vec<u64> = vec![1, 2, 3, 4, 5, 6, 7, 8];
    let parts = rt::tasks::par_map(&xs, |&x| nested_task_leaf(base + x, hits_at));
    let mut s = 0u64;
    for i in 0..parts.len() as u64 {
        s = s + parts[i as usize];
    }
    s
}

pub(crate) fn nested_task_mid(base: u64, hits_at: u64) -> u64 {
    let ys: Vec<u64> = vec![1, 2, 3, 4, 5, 6, 7, 8];
    let rows = rt::tasks::par_map(&ys, |&y| nested_task_inner(base + y * 8, hits_at));
    let mut s = 0u64;
    for i in 0..rows.len() as u64 {
        s = s + rows[i as usize];
    }
    s
}

#[test]
fn t_280_three_level_nested_par_map_8_x_8_x_8_on_pooltasks_reaches_every_leaf_once() {
    rt::testing::check(|| {
        let hits = Atomic::<u64>::new(0);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let hits_at = unsafe { Word::of64(&hits) };
        let zs: Vec<u64> = vec![0, 8, 16, 24, 32, 40, 48, 56];
        let total = {
            let out = rt::tasks::par_map(&zs, |&z| nested_task_mid(z * 8, hits_at.addr()));
            let mut s = 0u64;
            for i in 0..out.len() as u64 {
                s = s + out[i as usize];
            }
            s
        };
        assert_eq!(hits.load(rt::sync::Ordering::Acquire), 512);
        // Sum of `64*o + 8*y + x` over o, y, x in 0..8, 1..8, 1..8: 4096*28 + 8*2592.
        assert_eq!(total, 135424);
        Ok(())
    });
}

/// Nested `std.tasks.par_for` takes the same path (it forks the same way `std.tasks.par_map` does).
pub(crate) fn nested_for_inner(base: u64, hits_at: u64) {
    let xs: Vec<u64> = vec![1, 2, 3, 4];
    rt::tasks::par_for(&xs, |&x| {
        let _ = nested_task_leaf(base + x, hits_at);
    });
}

#[test]
fn t_280_nested_par_for_inside_par_map_on_pooltasks_reaches_every_inner_item() {
    rt::testing::check(|| {
        let hits = Atomic::<u64>::new(0);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let hits_at = unsafe { Word::of64(&hits) };
        let zs: Vec<u64> = vec![1, 2, 3, 4, 5, 6, 7, 8];
        rt::tasks::par_for(&zs, |&z| nested_for_inner(z * 64, hits_at.addr()));
        assert_eq!(hits.load(rt::sync::Ordering::Acquire), 32);
        Ok(())
    });
}

/// `OffPoolTasks` keeps a cached OS thread per fork outside the pool, so nesting composes the
/// same way: each waiting outer worker helps the inner jobs counted on its own scope.
pub(crate) fn nested_blocking_inner(base: u64, hits_at: u64) -> u64 {
    let xs: Vec<u64> = vec![1, 2, 3, 4];
    let parts = rt::tasks::par_map(&xs, |&x| nested_task_leaf(base + x, hits_at));
    let mut s = 0u64;
    for i in 0..parts.len() as u64 {
        s = s + parts[i as usize];
    }
    s
}

#[test]
fn t_280_nested_par_map_on_offpooltasks_joins_every_inner_item() {
    rt::testing::check(|| {
        let hits = Atomic::<u64>::new(0);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let hits_at = unsafe { Word::of64(&hits) };
        let ys: Vec<u64> = vec![0, 4, 8, 12];
        let total = {
            let off__ = os::off_pool();
            let out = rt::tasks::par_map(&ys, |&y| nested_blocking_inner(y, hits_at.addr()));
            let mut s = 0u64;
            for i in 0..out.len() as u64 {
                s = s + out[i as usize];
            }
            s
        };
        assert_eq!(hits.load(rt::sync::Ordering::Acquire), 16);
        // Per outer base: sum of 4*base + (1 + 2 + 3 + 4), over bases 0, 4, 8, 12.
        assert_eq!(total, 4 * 24 + 4 * 10);
        Ok(())
    });
}

#[test]
fn par_for_and_par_map_on_tasks_deterministic_run_in_order_on_the_calling_fiber() {
    rt::testing::check(|| {
        let items: Vec<u64> = vec![1, 2, 3];
        let sum = Atomic::<u64>::new(0);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let sum_at = unsafe { Word::of64(&sum) };
        {
            let _layer_60 = rt::tasks::deterministic();

            assert_eq!(rt::tasks::width(), 1);
            rt::tasks::par_for(&items, |&x| {
                let _ = sum_at.r64().fetch_add(x, rt::sync::Ordering::AcqRel);
            });
            let sq = rt::tasks::par_map(&items, |&x| pool_square(x));
            assert!(sq.len() == 3 && sq[2] == 9u64);
        }
        assert_eq!(sum.load(rt::sync::Ordering::Acquire), 6);
        Ok(())
    });
}

#[test]
fn par_for_on_pooltasks_runs_every_item_once() {
    rt::testing::check(|| {
        let mut items: Vec<u64> = Vec::with_capacity(1000);
        for i in 0..1000u64 {
            items.push(i);
        }
        let sum = Atomic::<u64>::new(0);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let sum_at = unsafe { Word::of64(&sum) };
        rt::tasks::par_for(&items, |&x| {
            let _ = sum_at.r64().fetch_add(x, rt::sync::Ordering::AcqRel);
        });
        assert_eq!(sum.load(rt::sync::Ordering::Acquire), 499500);
        Ok(())
    });
}

pub(crate) fn pool_long_word(x: u64) -> Str {
    rt::text(&[&"long-heap-word-payload-for-par-map-slot-", &x])
}

#[test]
fn offpooltasks_forks_ok_err_results_large_packet_spill_max_concurrency_and_queued_64_jobs() {
    rt::testing::check(|| {
        {
            let off__ = os::off_pool();
            let ok = rt::tasks::scope(|scope_62__| {
                let a =
                    scope_62__.fork(move || -> Result<_, WordErr> { Ok(heap_word(11, false)?) });
                let b = scope_62__.fork(move || -> Result<_, WordErr> { Ok(heap_word(22, true)?) });
                let p0: u64 = 1;
                let p1: u64 = 2;
                let p2: u64 = 3;
                let p3: u64 = 4;
                let p4: u64 = 5;
                let p5: u64 = 6;
                let p6: u64 = 7;
                let p7: u64 = 8;
                let big = scope_62__.fork(move || -> Result<_, std::convert::Infallible> {
                    Ok(p0 + p1 + p2 + p3 + p4 + p5 + p6 + p7)
                });
                let ra: Result<Str, WordErr> = a.join();
                let rb: Result<Str, WordErr> = b.join();
                let rc: Result<u64, std::convert::Infallible> = big.join();
                let la = match ra {
                    Ok(value) => value == "word-11-tail",
                    Err(..) => false,
                };
                let lb = match rb {
                    Ok(..) => false,
                    Err(error) => error.text == "word-22-tail",
                };
                let lc = match rc {
                    Ok(value) => value == 36,
                    Err(..) => false,
                };
                la && lb && lc
            });
            assert!(ok);
            assert!(rt::tasks::width() >= (if os::fibers_active() { 1 } else { 2 }));
        }
        // Queue 80 jobs (> BLOCKING_DEFAULT_CAP = 64) in one scope without max_concurrency; all must finish.
        let hits = Atomic::<u64>::new(0);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let hits_at = unsafe { Word::of64(&hits) };
        {
            let off__ = os::off_pool();
            let frame = rt::tasks::scope_enter(make_cancel_token(0, 0), None);
            for _ in 0..80u64 {
                rt::tasks::task_forget(rt::tasks::fork(&frame, || pool_leaf(hits_at.addr())));
            }
            rt::tasks::scope_exit(&frame);
        }
        assert_eq!(hits.load(rt::sync::Ordering::Acquire), 80);
        // Bounded max_concurrency = 2 never exceeds 2 active children.
        let live = Atomic::<u64>::new(0);
        let peak = Atomic::<u64>::new(0);
        let done = Atomic::<u64>::new(0);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let live_at = unsafe { Word::of64(&live) };
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let peak_at = unsafe { Word::of64(&peak) };
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let done_at = unsafe { Word::of64(&done) };
        {
            let off__ = os::off_pool();
            rt::tasks::scope_with(2, |scope_64__| {
                for _ in 0..6u64 {
                    let t = scope_64__.fork(move || -> Result<_, std::convert::Infallible> {
                        let now = live_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel) + 1;
                        loop {
                            let p = peak_at.r64().load(rt::sync::Ordering::Acquire);
                            if now <= p {
                                break;
                            }
                            let (_, won) = peak_at.r64().compare_exchange(
                                p,
                                now,
                                rt::sync::Ordering::AcqRel,
                                rt::sync::Ordering::Acquire,
                            );
                            if won {
                                break;
                            }
                        }
                        for _ in 0..20000u64 {
                            let _ = done_at.r64().load(rt::sync::Ordering::Relaxed);
                        }
                        let _ = live_at.r64().fetch_sub(1, rt::sync::Ordering::AcqRel);
                        let _ = done_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                        Ok(())
                    });
                    let _ = t.join();
                }
            });
        }
        assert!(
            done.load(rt::sync::Ordering::Acquire) == 6
                && peak.load(rt::sync::Ordering::Acquire) <= 2
        );
        Ok(())
    });
}

#[test]
fn par_for_chunks_mut_writes_disjoint_chunks_across_pooltasks_and_tasks_deterministic_including_zst_str_1_elem_tail_and_emp()
 {
    rt::testing::check(|| {
        // 1. std.tasks.Tasks.Deterministic: empty, 1-elem, non-multiple tail
        {
            let _layer_70 = rt::tasks::deterministic();

            let mut empty_v: Vec<u64> = Vec::new();
            let empty_s = &mut empty_v[..0];
            let empty_hits = Atomic::<u64>::new(0);
            // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
            let empty_hits_addr = unsafe { Word::of64(&empty_hits) };
            rt::tasks::par_for_chunks_mut::<u64>(empty_s, 4, |_idx, _ch| {
                let _ = empty_hits_addr
                    .r64()
                    .fetch_add(1, rt::sync::Ordering::AcqRel);
            });
            assert_eq!(empty_hits.load(rt::sync::Ordering::Acquire), 0);
            let mut one_v: Vec<u64> = vec![7];
            let one_s = &mut one_v[..1];
            let one_ok = Atomic::<u64>::new(1);
            // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
            let one_ok_addr = unsafe { Word::of64(&one_ok) };
            rt::tasks::par_for_chunks_mut::<u64>(one_s, 4, |idx, ch| {
                if idx != 0 || ch.len() != 1 {
                    one_ok_addr.r64().store(0, rt::sync::Ordering::Release);
                }
                ch[0] = ch[0] * 3;
            });
            assert!(one_ok.load(rt::sync::Ordering::Acquire) == 1 && one_v[0] == 21);
            let mut det_v: Vec<u64> = vec![0; 19];
            let det_s = &mut det_v[..19];
            rt::tasks::par_for_chunks_mut::<u64>(det_s, 5, |idx, ch| {
                for j in 0u64..ch.len() as u64 {
                    ch[j as usize] = idx * 100 + j + 1;
                }
            });
            for i in 0u64..19 {
                assert_eq!(det_v[i as usize], (i / 5) * 100 + (i % 5) + 1);
            }
        }
        // 2. PoolTasks: multi-threaded non-multiple >64 chunks (503 elements, chunk_len = 3 -> 168 chunks)
        {
            let n: u64 = 503;
            let mut out_v: Vec<u64> = vec![0; n as usize];
            let out_s = &mut out_v[..n as usize];
            rt::tasks::par_for_chunks_mut::<u64>(out_s, 3, |idx, ch| {
                for j in 0u64..ch.len() as u64 {
                    ch[j as usize] = idx * 1000 + j + 1;
                }
            });
            for i in 0u64..n {
                assert_eq!(out_v[i as usize], (i / 3) * 1000 + (i % 3) + 1);
            }
            // DSP-style f32 buffer direct parallel write
            let fn_len: u64 = 1029;
            let mut dsp_v: Vec<f32> = vec![0.0f32; fn_len as usize];
            let dsp_s = &mut dsp_v[..fn_len as usize];
            rt::tasks::par_for_chunks_mut::<f32>(dsp_s, 32, |idx, ch| {
                let base: u64 = idx * 32;
                for j in 0u64..ch.len() as u64 {
                    ch[j as usize] = (base + j) as f32 * 0.5f32;
                }
            });
            for i in 0u64..fn_len {
                assert!(dsp_v[i as usize] == i as f32 * 0.5f32);
            }
            // ZST `[()]` across std.tasks.PoolTasks
            let z_hits = Atomic::<u64>::new(0);
            // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
            let z_hits_addr = unsafe { Word::of64(&z_hits) };
            let mut zv: Vec<()> = vec![(); 25];
            let zs = &mut zv[..25];
            rt::tasks::par_for_chunks_mut::<()>(zs, 4, |_idx, ch| {
                let _ = z_hits_addr
                    .r64()
                    .fetch_add(ch.len() as u64, rt::sync::Ordering::AcqRel);
            });
            assert_eq!(z_hits.load(rt::sync::Ordering::Acquire), 25);
            // Heap-owning non-copy `[str]` mutated in parallel across std.tasks.PoolTasks
            let mut sv: Vec<Str> = vec![Str::lit("init-long-heap-string-payload-before"); 75];
            let ss = &mut sv[..75];
            rt::tasks::par_for_chunks_mut::<Str>(ss, 7, |idx, ch| {
                for j in 0u64..ch.len() as u64 {
                    ch[j as usize] =
                        rt::text(&[&"par-chunk-", &idx, &"-item-", &j, &"-heap-owned-string"]);
                }
            });
            for i in 0u64..75 {
                assert_eq!(
                    &*sv[i as usize],
                    &*rt::text(&[
                        &"par-chunk-",
                        &(i / 7),
                        &"-item-",
                        &(i % 7),
                        &"-heap-owned-string"
                    ])
                );
            }
            Ok(())
        }
    });
}

#[test]
fn par_for_chunks_mut_and_par_map_dynamic_boundary_u64_max_heap_vec_and_128_tile_torture() {
    rt::testing::check(|| {
        // 1. Boundary & u64.MAX chunk_len across std.tasks.PoolTasks and std.tasks.Tasks.Deterministic
        {
            let mut empty_v: Vec<u64> = Vec::new();
            let empty_s = &mut empty_v[..0];
            let hits = Atomic::<u64>::new(0);
            // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
            let hits_addr = unsafe { Word::of64(&hits) };
            rt::tasks::par_for_chunks_mut::<u64>(empty_s, u64::MAX, |_idx, _ch| {
                let _ = hits_addr.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
            });
            assert_eq!(hits.load(rt::sync::Ordering::Acquire), 0);
            let mut single_v: Vec<u64> = vec![41];
            let single_s = &mut single_v[..1];
            rt::tasks::par_for_chunks_mut::<u64>(single_s, u64::MAX, |idx, ch| {
                if idx == 0 && ch.len() == 1 {
                    ch[0] = ch[0] + 1;
                }
            });
            assert_eq!(single_v[0], 42);
            let mut seven_v: Vec<u64> = vec![1, 2, 3, 4, 5, 6, 7];
            let seven_s = &mut seven_v[..7];
            rt::tasks::par_for_chunks_mut::<u64>(seven_s, u64::MAX, |idx, ch| {
                if idx == 0 {
                    for j in 0u64..ch.len() as u64 {
                        ch[j as usize] = ch[j as usize] * 10;
                    }
                }
            });
            for i in 0u64..7 {
                assert_eq!(seven_v[i as usize], (i + 1) * 10);
            }
            let mapped_max: Vec<u64> =
                rt::tasks::par_map_dynamic::<u64, u64>(&seven_v, u64::MAX, |&x| x + 5);
            assert_eq!(mapped_max.len() as u64, 7);
            for i in 0u64..7 {
                assert_eq!(mapped_max[i as usize], (i + 1) * 10 + 5);
            }
            let mapped_one: Vec<Str> =
                rt::tasks::par_map_dynamic::<u64, Str>(&single_v, 1, |&x| pool_long_word(x));
            assert!(mapped_one.len() == 1 && mapped_one[0] == pool_long_word(42));
            // 2. Heavy tile-stealing: 192 tiles (chunk_len = 1 -> 3-word heap done_bits) of heap `str`
            let mut ids: Vec<u64> = Vec::with_capacity(192);
            for i in 0u64..192 {
                ids.push(i);
            }
            let out192: Vec<Str> =
                rt::tasks::par_map_dynamic::<u64, Str>(&ids, 1, |&x| pool_long_word(x));
            assert_eq!(out192.len() as u64, 192);
            for i in 0u64..192 {
                assert_eq!(&*out192[i as usize], &*pool_long_word(i));
            }
            // 3. Heap-owning `[Vec<u64>]` mutated in place in parallel via `std.tasks.par_for_chunks_mut`
            let mut vecs: Vec<Vec<u64>> = Vec::with_capacity(64);
            for i in 0u64..64 {
                vecs.push(vec![i, i + 1]);
            }
            let vs = &mut vecs[..64];
            rt::tasks::par_for_chunks_mut::<Vec<u64>>(vs, 3, |idx, ch| {
                for j in 0u64..ch.len() as u64 {
                    let mut v: Vec<u64> = Vec::with_capacity(4);
                    v.push(idx);
                    v.push(j);
                    v.push(idx * 3 + j);
                    ch[j as usize] = v;
                }
            });
            for i in 0u64..64 {
                assert!(
                    vecs[i as usize].len() == 3
                        && vecs[i as usize][0] == i / 3
                        && vecs[i as usize][1] == i % 3
                        && vecs[i as usize][2] == i
                );
            }
        }
        // 4. chunk_len == 0 MUST trap even when len == 0
        {
            rt::testing::expect_trap_msg("std.tasks.par_check_chunk_len", || {
                let mut e: Vec<u64> = Vec::new();
                let es = &mut e[..0];
                rt::tasks::par_for_chunks_mut::<u64>(es, 0, |_i, _c| {});
            });
            rt::testing::expect_trap_msg("std.tasks.par_check_chunk_len", || {
                let e: Vec<u64> = Vec::new();
                let _ = rt::tasks::par_map_dynamic::<u64, u64>(&e, 0, |&x| x);
            });
            Ok(())
        }
    });
}

#[test]
fn taskcell_cancel_vs_completion_race_drops_heap_result_str_worderr_once_across_pooltasks_and_offpooltasks()
 {
    rt::testing::check(|| {
        // Race std.tasks.Task.cancel against real worker completion on BOTH std.tasks.PoolTasks and OffPoolTasks so both
        // arms of the TASK_BOX_DONE + TASK_BOX_CANCELLED atomic handshake fire under BLOOD_RT_SCRUB=1.
        {
            for round in 0u64..120 {
                rt::tasks::scope(|scope_86__| {
                    let t_ok = scope_86__.fork(move || -> Result<_, WordErr> {
                        if (round & 1) == 0 {
                            for k in 0u64..(round & 63) * 16 {
                                let _ = std::hint::black_box::<u64>(k);
                            }
                        }
                        Ok(heap_word(round, false)?)
                    });
                    let t_err = scope_86__.fork(move || -> Result<_, WordErr> {
                        if (round & 2) == 0 {
                            for k in 0u64..(round & 31) * 32 {
                                let _ = std::hint::black_box::<u64>(k);
                            }
                        }
                        Ok(heap_word(round + 1000, true)?)
                    });
                    if (round & 3) == 0 {
                        t_ok.cancel();
                        let r_err = t_err.join();
                        assert!(
                            (match &r_err {
                                Err(error) =>
                                    error.text == rt::text(&[&"word-", &(round + 1000), &"-tail"]),
                                Ok(..) => false,
                            })
                        );
                    } else {
                        t_err.cancel();
                        let r_ok = t_ok.join();
                        assert!(
                            (match &r_ok {
                                Ok(value) => *value == rt::text(&[&"word-", &round, &"-tail"]),
                                Err(..) => false,
                            })
                        );
                    }
                });
            }
        }
        {
            let off__ = os::off_pool();
            for round in 0u64..48 {
                rt::tasks::scope(|scope_90__| {
                    let t1 = scope_90__.fork(move || -> Result<_, WordErr> {
                        for k in 0u64..(round & 15) * 64 {
                            let _ = std::hint::black_box::<u64>(k);
                        }
                        Ok(heap_word(round, (round & 1) == 1)?)
                    });
                    let t2 = scope_90__
                        .fork(move || -> Result<_, WordErr> { Ok(heap_word(round + 500, false)?) });
                    t1.cancel();
                    let r2 = t2.join();
                    assert!(
                        (match &r2 {
                            Ok(value) => *value == rt::text(&[&"word-", &(round + 500), &"-tail"]),
                            Err(..) => false,
                        })
                    );
                });
            }
            Ok(())
        }
    });
}

#[test]
fn offpooltasks_nested_scopes_real_concurrent_max_concurrency_cross_nesting_with_pooltasks_and_unwind_link()
 {
    rt::testing::check(|| {
        // 1. Real concurrent max_concurrency = 2 under OffPoolTasks: fork ALL 8 first, then join!
        let live = Atomic::<u64>::new(0);
        let peak = Atomic::<u64>::new(0);
        let done = Atomic::<u64>::new(0);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let live_at = unsafe { Word::of64(&live) };
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let peak_at = unsafe { Word::of64(&peak) };
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let done_at = unsafe { Word::of64(&done) };
        {
            let off__ = os::off_pool();
            rt::tasks::scope_with(2, |scope_92__| {
                let t0 = scope_92__.fork(move || -> Result<_, WordErr> {
                    let now = live_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel) + 1;
                    loop {
                        let p = peak_at.r64().load(rt::sync::Ordering::Acquire);
                        if now <= p {
                            break;
                        }
                        let (_, won) = peak_at.r64().compare_exchange(
                            p,
                            now,
                            rt::sync::Ordering::AcqRel,
                            rt::sync::Ordering::Acquire,
                        );
                        if won {
                            break;
                        }
                    }
                    for k in 0u64..40000 {
                        let _ = std::hint::black_box::<u64>(k);
                    }
                    let _ = live_at.r64().fetch_sub(1, rt::sync::Ordering::AcqRel);
                    let _ = done_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(heap_word(0, false)?)
                });
                let t1 = scope_92__.fork(move || -> Result<_, WordErr> {
                    let now = live_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel) + 1;
                    loop {
                        let p = peak_at.r64().load(rt::sync::Ordering::Acquire);
                        if now <= p {
                            break;
                        }
                        let (_, won) = peak_at.r64().compare_exchange(
                            p,
                            now,
                            rt::sync::Ordering::AcqRel,
                            rt::sync::Ordering::Acquire,
                        );
                        if won {
                            break;
                        }
                    }
                    for k in 0u64..40000 {
                        let _ = std::hint::black_box::<u64>(k);
                    }
                    let _ = live_at.r64().fetch_sub(1, rt::sync::Ordering::AcqRel);
                    let _ = done_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(heap_word(1, false)?)
                });
                let t2 = scope_92__.fork(move || -> Result<_, WordErr> {
                    let now = live_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel) + 1;
                    loop {
                        let p = peak_at.r64().load(rt::sync::Ordering::Acquire);
                        if now <= p {
                            break;
                        }
                        let (_, won) = peak_at.r64().compare_exchange(
                            p,
                            now,
                            rt::sync::Ordering::AcqRel,
                            rt::sync::Ordering::Acquire,
                        );
                        if won {
                            break;
                        }
                    }
                    for k in 0u64..40000 {
                        let _ = std::hint::black_box::<u64>(k);
                    }
                    let _ = live_at.r64().fetch_sub(1, rt::sync::Ordering::AcqRel);
                    let _ = done_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(heap_word(2, false)?)
                });
                let t3 = scope_92__.fork(move || -> Result<_, WordErr> {
                    let now = live_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel) + 1;
                    loop {
                        let p = peak_at.r64().load(rt::sync::Ordering::Acquire);
                        if now <= p {
                            break;
                        }
                        let (_, won) = peak_at.r64().compare_exchange(
                            p,
                            now,
                            rt::sync::Ordering::AcqRel,
                            rt::sync::Ordering::Acquire,
                        );
                        if won {
                            break;
                        }
                    }
                    for k in 0u64..40000 {
                        let _ = std::hint::black_box::<u64>(k);
                    }
                    let _ = live_at.r64().fetch_sub(1, rt::sync::Ordering::AcqRel);
                    let _ = done_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(heap_word(3, false)?)
                });
                let t4 = scope_92__.fork(move || -> Result<_, WordErr> {
                    let now = live_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel) + 1;
                    loop {
                        let p = peak_at.r64().load(rt::sync::Ordering::Acquire);
                        if now <= p {
                            break;
                        }
                        let (_, won) = peak_at.r64().compare_exchange(
                            p,
                            now,
                            rt::sync::Ordering::AcqRel,
                            rt::sync::Ordering::Acquire,
                        );
                        if won {
                            break;
                        }
                    }
                    for k in 0u64..40000 {
                        let _ = std::hint::black_box::<u64>(k);
                    }
                    let _ = live_at.r64().fetch_sub(1, rt::sync::Ordering::AcqRel);
                    let _ = done_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(heap_word(4, false)?)
                });
                let t5 = scope_92__.fork(move || -> Result<_, WordErr> {
                    let now = live_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel) + 1;
                    loop {
                        let p = peak_at.r64().load(rt::sync::Ordering::Acquire);
                        if now <= p {
                            break;
                        }
                        let (_, won) = peak_at.r64().compare_exchange(
                            p,
                            now,
                            rt::sync::Ordering::AcqRel,
                            rt::sync::Ordering::Acquire,
                        );
                        if won {
                            break;
                        }
                    }
                    for k in 0u64..40000 {
                        let _ = std::hint::black_box::<u64>(k);
                    }
                    let _ = live_at.r64().fetch_sub(1, rt::sync::Ordering::AcqRel);
                    let _ = done_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(heap_word(5, false)?)
                });
                assert!(
                    (match t0.join() {
                        Ok(value) => value == "word-0-tail",
                        Err(..) => false,
                    })
                );
                assert!(
                    (match t1.join() {
                        Ok(value) => value == "word-1-tail",
                        Err(..) => false,
                    })
                );
                assert!(
                    (match t2.join() {
                        Ok(value) => value == "word-2-tail",
                        Err(..) => false,
                    })
                );
                assert!(
                    (match t3.join() {
                        Ok(value) => value == "word-3-tail",
                        Err(..) => false,
                    })
                );
                assert!(
                    (match t4.join() {
                        Ok(value) => value == "word-4-tail",
                        Err(..) => false,
                    })
                );
                assert!(
                    (match t5.join() {
                        Ok(value) => value == "word-5-tail",
                        Err(..) => false,
                    })
                );
            });
        }
        assert!(
            done.load(rt::sync::Ordering::Acquire) == 6
                && peak.load(rt::sync::Ordering::Acquire) <= 2
        );
        // 2. 3-level nested OffPoolTasks scopes (links/unlinks STATE_ACTIVE_SCOPE 3 deep + grandparent cancel propagation)
        //    plus cross-function OffPoolTasks -> std.tasks.PoolTasks nesting
        let saw_cancel = Atomic::<u64>::new(0);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let saw_cancel_addr = unsafe { Word::of64(&saw_cancel) };
        {
            let off__ = os::off_pool();
            let outer = rt::tasks::scope_enter(make_cancel_token(0, 0), None);
            let otok = rt::tasks::token(&outer);
            let mid = rt::tasks::scope_enter(otok, None);
            let mtok = rt::tasks::token(&mid);
            let leaf = rt::tasks::scope_enter(mtok, None);
            let ltok = rt::tasks::token(&leaf);
            rt::tasks::task_forget(rt::tasks::fork(&outer, || {
                let _ = saw_cancel_addr
                    .r64()
                    .fetch_add(10, rt::sync::Ordering::AcqRel);
            }));
            rt::tasks::task_forget(rt::tasks::fork(&mid, || {
                let _ = saw_cancel_addr
                    .r64()
                    .fetch_add(100, rt::sync::Ordering::AcqRel);
            }));
            CancelToken::cancel(otok);
            rt::tasks::task_forget(rt::tasks::fork(&leaf, || {
                if CancelToken::is_cancelled(ltok) {
                    let _ = saw_cancel_addr
                        .r64()
                        .fetch_add(1, rt::sync::Ordering::AcqRel);
                }
            }));
            rt::tasks::scope_exit(&leaf);
            rt::tasks::scope_exit(&mid);
            rt::tasks::scope_exit(&outer);
            rt::tasks::scope(|scope_105__| {
                let tok = rt::tasks::scope_token();
                let outer_res = scope_105__.fork(move || -> Result<_, std::convert::Infallible> {
                    Ok(blocking_nested_mid(tok, saw_cancel_addr.addr()))
                });
                assert!(
                    (match outer_res.join() {
                        Ok(value) => value == 36,
                        Err(..) => false,
                    })
                );
            });
        }
        assert_eq!(saw_cancel.load(rt::sync::Ordering::Acquire), 111);
        // 3. Cross-nested std.tasks.PoolTasks outer -> OffPoolTasks inner + child forking onto parent std.tasks.PoolTasks frame
        let parent_fork_hits = Atomic::<u64>::new(0);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let parent_hits_addr = unsafe { Word::of64(&parent_fork_hits) };
        let pframe = det_scope_enter(make_cancel_token(0, 0), None, 0x9e3779b97f4a7c15);
        for _ in 0u64..8 {
            let _ = crate::threads::translated::tests::shim3::pool_fork_id(&pframe, || {
                pool_child_reenter(&pframe, parent_hits_addr.addr())
            });
        }
        pool_scope_exit(&pframe);
        assert_eq!(parent_fork_hits.load(rt::sync::Ordering::Acquire), 16);
        // 4. Trap inside nested OffPoolTasks scope with active blocking child exercises scope-unwind link
        rt::testing::expect_trap_msg("std.tasks.task_box_check", || {
            blocking_unwind_trap_body();
        });
        Ok(())
    });
}

pub(crate) fn blocking_unwind_trap_body() {
    {
        let off__ = os::off_pool();
        let shared = Atomic::<u64>::new(0);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let shared_at = unsafe { Word::of64(&shared) };
        rt::tasks::scope(|scope_107__| {
            let c = scope_107__.fork(move || -> Result<_, std::convert::Infallible> {
                for k in 0u64..50000 {
                    let _ = shared_at.r64().fetch_add(1, rt::sync::Ordering::Relaxed);
                    let _ = std::hint::black_box::<u64>(k);
                }
                Ok(())
            });
            task_box_check(false);
            let _ = c.join();
        });
    }
}

pub(crate) fn pool_child_reenter(frame: &ScopeFrame, hits_addr: u64) {
    let _ = crate::threads::translated::tests::shim3::pool_fork_id(frame, move || {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        let _ = unsafe { Word::at(hits_addr) }
            .r64()
            .fetch_add(1, rt::sync::Ordering::AcqRel);
    });
    {
        let off__ = os::off_pool();
        rt::tasks::scope(|scope_109__| {
            let b = scope_109__.fork(move || -> Result<_, std::convert::Infallible> {
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                let _ = unsafe { Word::at(hits_addr) }
                    .r64()
                    .fetch_add(1, rt::sync::Ordering::AcqRel);
                Ok(())
            });
            let _ = b.join();
        });
    }
}

pub(crate) fn blocking_nested_leaf(root_tok: CancelToken, saw_cancel_addr: u64) -> u64 {
    rt::tasks::scope(|scope_110__| {
        let leaf_tok = rt::tasks::scope_token();
        let leaf_t: rt::tasks::Task<'_, Result<u64, std::convert::Infallible>> =
            scope_110__.fork(move || -> Result<_, std::convert::Infallible> {
                let _ = root_tok;
                let _ = leaf_tok;
                let _ = saw_cancel_addr;
                {
                    let xs: Vec<u64> = vec![1, 2, 3, 4, 5, 6];
                    let ys: Vec<u64> = rt::tasks::par_map::<u64, u64>(&xs, |&x| pool_square(x));
                    Ok(ys[5])
                }
            });
        match leaf_t.join() {
            Ok(value) => value,
            Err(..) => 0,
        }
    })
}

pub(crate) fn blocking_nested_mid(root_tok: CancelToken, saw_cancel_addr: u64) -> u64 {
    rt::tasks::scope(|scope_111__| {
        let mid_t = scope_111__.fork(move || -> Result<_, std::convert::Infallible> {
            Ok(blocking_nested_leaf(root_tok, saw_cancel_addr))
        });
        match mid_t.join() {
            Ok(value) => value,
            Err(..) => 0,
        }
    })
}

pub(crate) struct WrappedTask<'a> {
    pub t: rt::tasks::Task<'a, Result<u64, std::convert::Infallible>>,
}

pub(crate) fn wrap_scoped_task(
    t: rt::tasks::Task<'_, Result<u64, std::convert::Infallible>>,
) -> WrappedTask<'_> {
    WrappedTask { t }
}

pub(crate) fn join_scoped_pair(
    a: rt::tasks::Task<'_, Result<u64, std::convert::Infallible>>,
    b: rt::tasks::Task<'_, Result<u64, std::convert::Infallible>>,
) -> u64 {
    let va = rt::sure(a.join());
    va + rt::sure(b.join())
}

pub(crate) fn run_scoped_task_shapes() -> u64 {
    rt::tasks::scope(|scope_112__| {
        let outer = scope_112__.fork(move || -> Result<_, std::convert::Infallible> { Ok(100u64) });
        let WrappedTask { t: w } = wrap_scoped_task(
            scope_112__.fork(move || -> Result<_, std::convert::Infallible> { Ok(10) }),
        );
        let (_, tup_t) = (
            0u64,
            scope_112__.fork(move || -> Result<_, std::convert::Infallible> { Ok(20u64) }),
        );
        let opt_t: Option<rt::tasks::Task<'_, Result<u64, std::convert::Infallible>>> =
            Some(scope_112__.fork(move || -> Result<_, std::convert::Infallible> { Ok(5) }));
        let cancelled =
            scope_112__.fork(move || -> Result<_, std::convert::Infallible> { Ok(999u64) });
        cancelled.cancel();
        let inner_sum = rt::tasks::scope(|scope_113__| {
            let xs: Vec<rt::tasks::Task<'_, Result<u64, std::convert::Infallible>>> = vec![
                scope_113__.fork(move || -> Result<_, std::convert::Infallible> { Ok(3) }),
                scope_113__.fork(move || -> Result<_, std::convert::Infallible> { Ok(4) }),
            ];
            let mut s = 0u64;
            for item in xs {
                let v = match item.join() {
                    Ok(value) => value,
                    Err(..) => 0,
                };
                s = s + v;
            }
            s
        });
        let from_opt = match opt_t {
            Some(t) => rt::sure(t.join()),
            None => 0,
        };
        let pair_sum = join_scoped_pair(w, tup_t);
        rt::sure(outer.join()) + pair_sum + from_opt + inner_sum
    })
}

#[test]
fn structured_scope_forks_support_wrapped_in_scope_joins_helper_joins_cancel_and_outer_tasks_live_across_nested_scopes()
 {
    rt::testing::check(|| {
        let det_got = {
            let _layer_115 = rt::tasks::deterministic();

            run_scoped_task_shapes()
        };
        assert_eq!(det_got, 142);
        let pool_got = run_scoped_task_shapes();
        assert_eq!(pool_got, 142);
        Ok(())
    });
}

#[test]
fn canceltoken_wait_wait_timeout_and_nested_child_scope_propagation_wake_waiters_without_spinning()
{
    rt::testing::check(|| {
        let off__ = os::off_pool();
        let woke_child = Atomic::<u64>::new(0);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let woke_a = unsafe { Word::of64(&woke_child) };
        rt::tasks::scope(|scope_116__| {
            let outer_tok = rt::tasks::scope_token();
            let child_ready = Atomic::<u64>::new(0);
            // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
            let ready_a = unsafe { Word::of64(&child_ready) };
            let trig = scope_116__.fork(move || -> Result<_, std::convert::Infallible> {
                while ready_a.r64().load(rt::sync::Ordering::Acquire) == 0 {
                    let _ = outer_tok.wait_timeout(500_000);
                }
                let timed_out = !outer_tok.wait_timeout(1_000_000);
                outer_tok.cancel();
                if timed_out { Ok(1u64) } else { Ok(0u64) }
            });
            rt::tasks::scope(|scope_118__| {
                let inner_tok = rt::tasks::scope_token();
                let waiter = scope_118__.fork(move || -> Result<_, std::convert::Infallible> {
                    ready_a.r64().store(1, rt::sync::Ordering::Release);
                    inner_tok.wait();
                    if inner_tok.is_cancelled() {
                        let _ = woke_a.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                    };
                    Ok(())
                });
                let _ = waiter.join();
            });
            assert!(
                (match trig.join() {
                    Ok(value) => value == 1u64,
                    Err(..) => false,
                })
            );
        });
        assert_eq!(woke_child.load(rt::sync::Ordering::Acquire), 1);
        Ok(())
    });
}

#[test]
fn canceltoken_wait_and_wait_timeout_wake_deterministic_vm_fibers_on_sibling_cancel() {
    rt::testing::check(|| {
        if !os::fibers_active() {
            return Ok(());
        }
        {
            let _layer_120 = rt::tasks::deterministic();

            let ok = rt::tasks::scope(|scope_119__| {
                let tok = rt::tasks::scope_token();
                let w = scope_119__.fork(move || -> Result<_, std::convert::Infallible> {
                    tok.wait();
                    if tok.is_cancelled() {
                        Ok(9u64)
                    } else {
                        Ok(0u64)
                    }
                });
                let c = scope_119__.fork(move || -> Result<_, std::convert::Infallible> {
                    let early = tok.wait_timeout(1_000);
                    tok.cancel();
                    if early { Ok(0u64) } else { Ok(1u64) }
                });
                let a = match c.join() {
                    Ok(value) => value,
                    Err(..) => 0u64,
                };
                let b = match w.join() {
                    Ok(value) => value,
                    Err(..) => 0u64,
                };
                a + b
            });
            assert_eq!(ok, 10);
            Ok(())
        }
    });
}

#[test]
fn std_rt_fibers_active_matches_std_perf_steps_before_during_and_after_offpooltasks_fork() {
    rt::testing::check(|| {
        let want = os::steps() != 0;
        assert!(os::fibers_active() == want);
        {
            let off__ = os::off_pool();
            let (child_val, parent_live) = rt::tasks::scope(|scope_121__| {
                let t = scope_121__.fork(move || -> Result<_, std::convert::Infallible> {
                    Ok(os::fibers_active())
                });
                let mid = os::fibers_active();
                let cv = t.join().ok().unwrap_or_else(|| !want);
                (cv, mid)
            });
            assert!(child_val == want && parent_live == want);
        }
        assert!(os::fibers_active() == want);
        Ok(())
    });
}

/// Forks and joins one nested child, then counts its value on `hits_at`.
pub(crate) fn tasks_nested_join_one(hits_at: u64) {
    let inner = rt::tasks::scope(|scope_122__| {
        let c = scope_122__.fork(move || -> Result<_, std::convert::Infallible> { Ok(1u64) });
        match c.join() {
            Ok(value) => value,
            Err(..) => 0,
        }
    });
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    let _ = unsafe { Word::at(hits_at) }
        .r64()
        .fetch_add(inner, rt::sync::Ordering::AcqRel);
}

/// Each `OffPoolTasks` job forks and joins a nested child while the owner's `max_concurrency = 2`
/// forks park for a free slot: both predicates wait on the one `BLK_DONE_WAKE_OFF` word, so a
/// completion that woke only one waiter would strand the other.
#[test]
fn offpooltasks_slot_waiters_and_join_waiters_share_the_done_wake_word_without_losing_a_wake() {
    rt::testing::check(|| {
        if os::fibers_active() {
            return Ok(());
        }
        let hits = Atomic::<u64>::new(0);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let hits_at = unsafe { Word::of64(&hits) };
        for _ in 0..8u64 {
            {
                let off__ = os::off_pool();
                let frame = rt::tasks::scope_enter(make_cancel_token(0, 0), Some(2));
                for _ in 0..16u64 {
                    rt::tasks::task_forget(rt::tasks::fork(&frame, || {
                        tasks_nested_join_one(hits_at.addr())
                    }));
                }
                rt::tasks::scope_exit(&frame);
            }
        }
        assert_eq!(hits.load(rt::sync::Ordering::Acquire), 128);
        Ok(())
    });
}

#[test]
fn noerror_and_cancelled_implement_show() {
    rt::testing::check(|| {
        let ne = rt::tasks::NoError { _uninhabited: () };
        assert_eq!(
            std::mem::size_of::<std::convert::Infallible>() as u64,
            std::mem::size_of::<()>() as u64
        );
        assert!(ne == ne);
        assert!(format!("{ne:?}").contains("NoError"));
        assert!(format!("{:?}", rt::tasks::Cancelled {}).contains("Cancelled"));
        Ok(())
    });
}

/// The waiter nodes on `hub_a`'s list are exactly `want` (head first), and every node's `prev`
/// names the node before it.
pub(crate) fn hub_waiters_are(hub_a: u64, want: &Vec<u64>) -> bool {
    // SAFETY: the word holds only a hub that `cancel_hub_slot_addr` named, or 0. It stays until its scope has closed, which waits for the scopes inside of it.
    let ha = cancel_hub_addrs(unsafe { Hub::at(hub_a) });
    {
        let (mut cur, mut prev, mut i): (u64, u64, u64) =
            (ha.waiters_a.r64().load(rt::sync::Ordering::Acquire), 0, 0);
        loop {
            if cur == 0 {
                break i == want.len() as u64;
            }
            if i >= want.len() as u64 || want[i as usize] != cur {
                break false;
            }
            // SAFETY: the list holds only nodes that `cancel_wait_link` put there, and each stays until it is off the list and `firing` is 0.
            let wn = cancel_wait_node_addrs(unsafe { WNode::at(cur) });
            if wn.prev_a.r64().load(rt::sync::Ordering::Relaxed) != prev {
                break false;
            }
            {
                (cur, prev, i) = (
                    wn.next_a.r64().load(rt::sync::Ordering::Relaxed),
                    cur,
                    i + 1,
                );
                continue;
            };
        }
    }
}

/// The child hubs on `hub_a`'s `children` are exactly `want` (head first), `sibling_prev` mirroring
/// `sibling_next`.
pub(crate) fn hub_children_are(hub_a: u64, want: &Vec<u64>) -> bool {
    // SAFETY: the word holds only a hub that `cancel_hub_slot_addr` named, or 0. It stays until its scope has closed, which waits for the scopes inside of it.
    let ha = cancel_hub_addrs(unsafe { Hub::at(hub_a) });
    {
        let (mut cur, mut prev, mut i): (u64, u64, u64) =
            (ha.children_a.r64().load(rt::sync::Ordering::Acquire), 0, 0);
        loop {
            if cur == 0 {
                break i == want.len() as u64;
            }
            if i >= want.len() as u64 || want[i as usize] != cur {
                break false;
            }
            // SAFETY: the word holds only a hub that `cancel_hub_slot_addr` named, or 0. It stays until its scope has closed, which waits for the scopes inside of it.
            let ca = cancel_hub_addrs(unsafe { Hub::at(cur) });
            if ca.sibling_prev_a.r64().load(rt::sync::Ordering::Relaxed) != prev {
                break false;
            }
            {
                (cur, prev, i) = (
                    ca.sibling_next_a.r64().load(rt::sync::Ordering::Relaxed),
                    cur,
                    i + 1,
                );
                continue;
            };
        }
    }
}

#[test]
fn cancelhub_waiters_and_children_unlink_in_o_1_at_head_middle_and_tail_and_unregister_is_idempotent()
 {
    rt::testing::check(|| {
        let f = det_scope_enter(make_cancel_token(0, 0), None, 1);
        let tok = ScopeFrame::token(&f);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let hub_a = unsafe { Hub::of(&f.hub) };
        let a = cancel_wait_futex_node(Word::NONE);
        let b = cancel_wait_futex_node(Word::NONE);
        let c = cancel_wait_futex_node(Word::NONE);
        // SAFETY: `cancel_wait_unregister` takes the node off the list before its frame goes away.
        let aa = unsafe { WNode::of(&a) };
        // SAFETY: `cancel_wait_unregister` takes the node off the list before its frame goes away.
        let ba = unsafe { WNode::of(&b) };
        // SAFETY: `cancel_wait_unregister` takes the node off the list before its frame goes away.
        let ca = unsafe { WNode::of(&c) };
        assert!(
            cancel_wait_register(tok, &a)
                && cancel_wait_register(tok, &b)
                && cancel_wait_register(tok, &c)
        );
        assert!(hub_waiters_are(
            hub_a.addr(),
            &vec![ca.addr(), ba.addr(), aa.addr()]
        ));
        cancel_wait_unregister(&a);
        assert!(hub_waiters_are(hub_a.addr(), &vec![ca.addr(), ba.addr()]));
        cancel_wait_unregister(&c);
        assert!(hub_waiters_are(hub_a.addr(), &vec![ba.addr()]));
        assert!(cancel_wait_register(tok, &a) && cancel_wait_register(tok, &c));
        assert!(hub_waiters_are(
            hub_a.addr(),
            &vec![ca.addr(), aa.addr(), ba.addr()]
        ));
        cancel_wait_unregister(&a);
        assert!(hub_waiters_are(hub_a.addr(), &vec![ca.addr(), ba.addr()]));
        cancel_wait_unregister(&a);
        cancel_wait_unregister(&a);
        assert!(hub_waiters_are(hub_a.addr(), &vec![ca.addr(), ba.addr()]));
        cancel_wait_unregister(&b);
        cancel_wait_unregister(&c);
        cancel_wait_unregister(&c);
        assert!(hub_waiters_are(hub_a.addr(), &Vec::new()));
        let k1 = det_scope_enter(tok, None, 2);
        let k2 = det_scope_enter(tok, None, 3);
        let k3 = det_scope_enter(tok, None, 4);
        let h1 = scope_task_cancel_key(&k1) & CANCEL_KEY_ADDR_MASK;
        let h2 = scope_task_cancel_key(&k2) & CANCEL_KEY_ADDR_MASK;
        let h3 = scope_task_cancel_key(&k3) & CANCEL_KEY_ADDR_MASK;
        assert!(hub_children_are(hub_a.addr(), &vec![h3, h2, h1]));
        retire_cancel_hub(&k2.hub);
        assert!(hub_children_are(hub_a.addr(), &vec![h3, h1]));
        retire_cancel_hub(&k2.hub);
        retire_cancel_hub(&k1.hub);
        assert!(hub_children_are(hub_a.addr(), &vec![h3]));
        retire_cancel_hub(&k3.hub);
        assert!(hub_children_are(hub_a.addr(), &Vec::new()));
        det_scope_exit(&f);
        Ok(())
    });
}

/// One round of [[a native cancel wakes every waiter outside the hub lock]]: two parked waiters,
/// one churning `wait_timeout` registrations that re-registers once woken, and a canceller after
/// `delay_ns`. Answers how many of the three saw the cancellation.
pub(crate) fn cancel_wake_round(delay_ns: u64) -> u64 {
    let woke = Atomic::<u64>::new(0);
    // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
    let woke_a = unsafe { Word::of64(&woke) };
    rt::tasks::scope(|scope_127__| {
        let tok = rt::tasks::scope_token();
        let w1 = scope_127__.fork(move || -> Result<_, std::convert::Infallible> {
            tok.wait();
            let _ = woke_a.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
            Ok(())
        });
        let w2 = scope_127__.fork(move || -> Result<_, std::convert::Infallible> {
            tok.wait();
            let _ = woke_a.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
            Ok(())
        });
        let churn = scope_127__.fork(move || -> Result<_, std::convert::Infallible> {
            while !tok.wait_timeout(20_000) {}
            // A woken waiter queries and registers again at once: no hub lock is held for it.
            let again = cancel_wait_futex_node(Word::NONE);
            if !cancel_wait_register(tok, &again) && tok.is_cancelled() {
                let _ = woke_a.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
            }
            cancel_wait_unregister(&again);
            Ok(())
        });
        let killer = scope_127__.fork(move || -> Result<_, std::convert::Infallible> {
            let _ = tok.wait_timeout(delay_ns);
            tok.cancel();
            Ok(())
        });
        let _ = killer.join();
        let _ = churn.join();
        let _ = w2.join();
        let _ = w1.join();
    });
    woke.load(rt::sync::Ordering::Acquire)
}

#[test]
fn a_native_cancel_wakes_every_waiter_outside_the_hub_lock_while_others_register_unregister_and_re_register()
 {
    rt::testing::check(|| {
        if os::fibers_active() {
            return Ok(());
        }
        {
            let off__ = os::off_pool();
            for round in 0u64..40 {
                assert_eq!(cancel_wake_round((round % 5) * 40_000 + 1), 3);
            }
            Ok(())
        }
    });
}

#[test]
fn unregister_waits_out_a_fire_that_detached_the_node_and_still_owes_it_a_wake() {
    rt::testing::check(|| {
        let f = det_scope_enter(make_cancel_token(0, 0), None, 1);
        let tok = ScopeFrame::token(&f);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let hub_a = unsafe { Hub::of(&f.hub) };
        let word = Atomic::<u32>::new(0);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let node = cancel_wait_futex_node(unsafe { Word::of32(&word) });
        assert!(cancel_wait_register(tok, &node));
        // Detach the way a fire does, without its wake: the node is pinned and off the list.
        let chain = cancel_hub_detach_tree(hub_a, 0, WNode::NONE, false);
        // SAFETY: `cancel_wait_unregister` takes the node off the list before its frame goes away.
        assert!(
            chain.addr() == unsafe { WNode::of(&node) }.addr()
                && hub_waiters_are(hub_a.addr(), &Vec::new())
        );
        assert_eq!(node.inner.firing.load(rt::sync::Ordering::Acquire), 1);
        assert!(cancel_hub_detach_tree(hub_a, 0, WNode::NONE, false).is_none());
        assert!(!cancel_wait_register(
            tok,
            &cancel_wait_futex_node(Word::NONE)
        ));
        cancel_wait_wake_futex_chain(chain.addr());
        assert_eq!(word.load(rt::sync::Ordering::Acquire), 1);
        assert_eq!(node.inner.firing.load(rt::sync::Ordering::Acquire), 0);
        cancel_wait_unregister(&node);
        cancel_wait_unregister(&node);
        det_scope_exit(&f);
        Ok(())
    });
}

/// Sleeps the calling thread for at least `ns` on a futex nobody signals.
pub(crate) fn cancel_test_nap(ns: u64) {
    let quiet = Atomic::<u32>::new(0);
    let until = now_ns() + ns;
    while now_ns() < until {
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        park_u32_timeout(unsafe { Word::of32(&quiet) }.r32(), 0u32, ns, 0);
    }
}

/// Unregisters the node at `node_a` (outside any export frame, pinned by the detached `chain`) on
/// another thread, and answers whether that unregister, once started, was still blocked after 50 ms
/// and finished once the chain's wake dropped the pin. `done_a` reads `1` once the worker starts
/// and `2` once its unregister returns.
pub(crate) fn cancel_unregister_overlaps_pin(node_a: u64, chain: u64, done_a: u64) -> bool {
    rt::tasks::scope(|scope_131__| {
        let unreg = scope_131__.fork(move || -> Result<_, std::convert::Infallible> {
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            unsafe { Word::at(done_a) }
                .r32()
                .store(1, rt::sync::Ordering::Release);
            // SAFETY: the list holds only nodes that `cancel_wait_link` put there, and each stays until it is off the list and `firing` is 0.
            cancel_wait_detach(unsafe { WNode::at(node_a) }, 0);
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            unsafe { Word::at(done_a) }
                .r32()
                .store(2, rt::sync::Ordering::Release);
            Ok(())
        });
        let started = {
            let mut spins: u64 = 0;
            loop {
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                if unsafe { Word::at(done_a) }
                    .r32()
                    .load(rt::sync::Ordering::Acquire)
                    != 0
                {
                    break true;
                }
                if spins >= 5000 {
                    break false;
                }
                cancel_test_nap(1000000);
                {
                    spins = spins + 1;
                    continue;
                };
            }
        };
        cancel_test_nap(50000000);
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        let blocked = unsafe { Word::at(done_a) }
            .r32()
            .load(rt::sync::Ordering::Acquire)
            == 1;
        cancel_wait_wake_futex_chain(chain);
        let _ = unreg.join();
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        started
            && blocked
            && unsafe { Word::at(done_a) }
                .r32()
                .load(rt::sync::Ordering::Acquire)
                == 2
    })
}

#[test]
fn native_unregister_on_another_thread_blocks_while_a_fire_s_wake_still_pins_its_node() {
    rt::testing::check(|| {
        if os::fibers_active() {
            return Ok(());
        }
        let f = det_scope_enter(make_cancel_token(0, 0), None, 1);
        let tok = ScopeFrame::token(&f);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let hub_a = unsafe { Hub::of(&f.hub) };
        let word = Atomic::<u32>::new(0);
        let done = Atomic::<u32>::new(0);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let node = cancel_wait_futex_node(unsafe { Word::of32(&word) });
        assert!(cancel_wait_register(tok, &node));
        let chain = cancel_hub_detach_tree(hub_a, 0, WNode::NONE, false);
        // SAFETY: `cancel_wait_unregister` takes the node off the list before its frame goes away.
        assert!(chain.addr() == unsafe { WNode::of(&node) }.addr());
        let overlapped = {
            let off__ = os::off_pool();
            // SAFETY: `cancel_wait_unregister` takes the node off the list before its frame goes away. the scope closes before its frame goes away, and with that nobody has the address any more.
            cancel_unregister_overlaps_pin(
                unsafe { WNode::of(&node) }.addr(),
                chain.addr(),
                unsafe { Word::of32(&done) }.addr(),
            )
        };
        assert!(overlapped);
        assert_eq!(word.load(rt::sync::Ordering::Acquire), 1);
        det_scope_exit(&f);
        Ok(())
    });
}

#[test]
fn a_keep_poll_detach_leaves_a_poll_wait_node_linked_for_the_next_native_fire_and_wakes_the_rest() {
    rt::testing::check(|| {
        let f = det_scope_enter(make_cancel_token(0, 0), None, 1);
        let tok = ScopeFrame::token(&f);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let hub_a = unsafe { Hub::of(&f.hub) };
        let word = Atomic::<u32>::new(0);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let futex = cancel_wait_futex_node(unsafe { Word::of32(&word) });
        // SAFETY: `cancel_wait_unregister` takes the node off the list before its frame goes away.
        let futex_a = unsafe { WNode::of(&futex) };
        // A poll node whose wake cell is never signalled here: only its linkage is checked.
        let poll = cancel_poll_node(1);
        // SAFETY: `cancel_wait_unregister` takes the node off the list before its frame goes away.
        let poll_a = unsafe { WNode::of(&poll) };
        assert!(cancel_wait_register(tok, &futex));
        assert!(cancel_wait_register(tok, &poll));
        let chain = cancel_hub_detach_tree(hub_a, 0, WNode::NONE, true);
        assert!(chain.addr() == futex_a.addr());
        assert!(hub_waiters_are(hub_a.addr(), &vec![poll_a.addr()]));
        assert_eq!(
            poll.inner.linked_hub.load(rt::sync::Ordering::Acquire),
            hub_a.addr()
        );
        assert_eq!(poll.inner.firing.load(rt::sync::Ordering::Acquire), 0);
        cancel_wait_wake_futex_chain(chain.addr());
        assert_eq!(word.load(rt::sync::Ordering::Acquire), 1);
        // The fired hub refuses new waiters but a later walk still finds the poll node.
        assert!(!cancel_wait_register(
            tok,
            &cancel_wait_futex_node(Word::NONE)
        ));
        cancel_wait_unregister(&poll);
        assert!(hub_waiters_are(hub_a.addr(), &Vec::new()));
        cancel_wait_unregister(&futex);
        det_scope_exit(&f);
        Ok(())
    });
}

/// Blocking `std` waits park through `park_point`, whose token handoff reaches
/// no host call, so a pure test whose fibers block on a full channel, an empty one and a scope's
/// token runs as deterministic VM fibers under default VM execution. Under forced native execution
/// `std.tasks.fiber_spawn` runs each fork inline, so that interleaving cannot happen (the capacity-1 send
/// would block its own producer); the test then checks the same channel and token waits on their
/// non-blocking paths instead of passing by skipping. Its native blocking equivalent runs on
/// `std.tasks.PoolTasks` in the next test, which stays out of this one so this one stays pure.
#[test]
fn h_4_channel_and_canceltoken_waits_keep_a_pure_test_on_deterministic_vm_fibers() {
    fn run(seed: u64) -> TestResult {
        if os::fibers_active() {
            rt::tasks::fiber_seed(seed);
            let det = {
                let _layer_133 = rt::tasks::deterministic();

                h4_channel_token_sum()
            };
            assert_eq!(det, 136);
            Ok(())
        } else {
            let inline = {
                let _layer_134 = rt::tasks::deterministic();

                h4_inline_sum()
            };
            assert_eq!(inline, 136);
            Ok(())
        }
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

/// The native equivalent of H-4: the same blocking channel and `CancelToken` scenario on
/// `std.tasks.PoolTasks`, where each blocking wait hands the runnable token to a carrier. A host whose pool
/// cannot run a second carrier cannot interleave the producer and the joiner.
#[test]
fn h_4_native_channel_and_canceltoken_waits_hand_the_runnable_token_to_a_pooltasks_carrier() {
    rt::testing::check(|| {
        if rt::tasks::width() < 2 {
            return Ok(());
        }
        let pool = h4_channel_token_sum();
        assert_eq!(pool, 136);
        Ok(())
    });
}

/// H-4's waits on their non-blocking paths, for forks that run inline: a capacity-8 channel never
/// fills, every receive finds a value, and the token is cancelled before it is waited on.
pub(crate) fn h4_inline_sum() -> u64 {
    let ch = rt::Channel::<u64>::new(8);
    let total = rt::tasks::scope(|scope_135__| {
        let tok = rt::tasks::scope_token();
        let prod = {
            let ch = &ch;
            scope_135__.fork(move || -> Result<_, std::convert::Infallible> {
                for i in 1u64..9 {
                    let _ = ch.send(i);
                }
                Ok(())
            })
        };
        let _ = prod.join();
        let mut sum = 0u64;
        for _ in 0u64..8 {
            sum = sum
                + (match ch.recv() {
                    Ok(v) => v,
                    Err(ChannelClosed {}) => 0,
                });
        }
        tok.cancel();
        tok.wait();
        sum + (if tok.is_cancelled() { 100 } else { 0 })
    });
    rt::Channel::<u64>::release(ch);
    total
}

/// The H-4 scenario: a producer blocks on a full capacity-1 channel, the joiner on an empty one,
/// and a waiter on the scope's token until it is cancelled. `136` when every wait woke correctly.
pub(crate) fn h4_channel_token_sum() -> u64 {
    let ch = rt::Channel::<u64>::new(1);
    let total = rt::tasks::scope(|scope_138__| {
        let tok = rt::tasks::scope_token();
        let prod = {
            let ch = &ch;
            scope_138__.fork(move || -> Result<_, std::convert::Infallible> {
                for i in 1u64..9 {
                    let _ = ch.send(i);
                }
                Ok(())
            })
        };
        let waiter = scope_138__.fork(move || -> Result<_, std::convert::Infallible> {
            tok.wait();
            if tok.is_cancelled() {
                Ok(100u64)
            } else {
                Ok(0u64)
            }
        });
        let mut sum = 0u64;
        for _ in 0u64..8 {
            sum = sum
                + (match ch.recv() {
                    Ok(v) => v,
                    Err(ChannelClosed {}) => 0,
                });
        }
        tok.cancel();
        let _ = prod.join();
        sum + rt::sure(waiter.join())
    });
    rt::Channel::<u64>::release(ch);
    total
}

#[test]
fn cancel_token_cell_resolves_zero_raw_cell_and_hub_tagged_tokens_to_cancel_at_cell() {
    rt::testing::check(|| {
        assert_eq!(cancel_token_cell(make_cancel_token(0, 0)), 0);
        assert!(cancel_token_hub(make_cancel_token(0, 0)).is_none());
        assert_eq!(
            cancel_token_cell(make_cancel_token(CANCEL_KEY_IS_HUB, 0)),
            0
        );
        assert!(cancel_token_hub(make_cancel_token(CANCEL_KEY_IS_HUB, 0)).is_none());
        let raw = Atomic::<u64>::new(0);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let raw_a = unsafe { Word::of64(&raw) };
        let raw_tok = make_cancel_token(raw_a.addr(), 0);
        assert!(cancel_token_cell(raw_tok) == raw_a.addr() && cancel_token_hub(raw_tok).is_none());
        let unreadied = det_scope_enter(make_cancel_token(0, 0), None, 1);
        let end_141__ = {
            // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
            let u_hub = unsafe { Hub::of(&unreadied.hub) };
            let u_tok = make_cancel_token(u_hub.addr() | CANCEL_KEY_IS_HUB, 0);
            assert!(
                cancel_token_hub(u_tok).addr() == u_hub.addr() && cancel_token_cell(u_tok) == 0
            );
            let parent = det_scope_enter(make_cancel_token(0, 0), None, 2);
            let end_142__ = {
                let key = scope_task_cancel_key(&parent);
                // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
                let hub_a = unsafe { Hub::of(&parent.hub) };
                // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
                let cell_a = unsafe { Word::of64(&parent.cancel_cell) };
                let ha = cancel_hub_addrs(hub_a);
                let stored_ca = ha.cancel_at_a.r64().load(rt::sync::Ordering::Acquire);
                let hub_tok = make_cancel_token(key, 0);
                assert!(stored_ca == cell_a.addr() && cell_a.addr() != hub_a.addr());
                assert!(cancel_token_hub(hub_tok).addr() == hub_a.addr());
                assert_eq!(cancel_token_cell(hub_tok), cell_a.addr());
                assert!(
                    cancel_token_cell(hub_tok) != hub_a.addr()
                        && cancel_token_cell(hub_tok) != ha.cancel_at_a.addr()
                );
                let scope_tok = ScopeFrame::token(&parent);
                assert!(
                    cancel_token_cell(scope_tok) == cell_a.addr()
                        && cancel_token_hub(scope_tok).addr() == hub_a.addr()
                );
                Ok(())
            };
            det_scope_exit(&parent);
            end_142__
        };
        det_scope_exit(&unreadied);
        end_141__
    });
}

pub(crate) fn helper_sleep_ok(d: Duration) -> bool {
    match 'try_143: {
        match rt::tasks::sleep(d) {
            Ok(v) => v,
            Err(e) => break 'try_143 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(rt::tasks::Cancelled {}) => false,
    }
}

pub(crate) fn helper_nested_sleep_ok(started: &WaitFlag, d: Duration) -> bool {
    rt::tasks::scope(|scope_144__| {
        started.notify_all();
        helper_sleep_ok(d)
    })
}

pub(crate) fn check_native_sleep_suite() {
    // Outside any scope: non-positive and short positive durations complete cleanly.
    assert!(helper_sleep_ok(rt::Duration { ns: 0 * 1_000_000 }));
    assert!(helper_sleep_ok(Duration { ns: -5 }));
    assert!(helper_sleep_ok(rt::Duration { ns: 1 * 1_000_000 }));
    // Inside a live scope: completes cleanly, then fails immediately once cancelled.
    rt::tasks::scope(|scope_145__| {
        let tok = rt::tasks::scope_token();
        assert!(helper_sleep_ok(rt::Duration { ns: 1 * 1_000_000 }));
        assert!(helper_sleep_ok(rt::Duration { ns: 0 * 1_000_000 }));
        assert!(helper_sleep_ok(Duration { ns: -5 }));
        tok.cancel();
        let t0 = os::monotonic_ns();
        assert!(!helper_sleep_ok(rt::time::seconds(0)));
        assert!(!helper_sleep_ok(Duration { ns: -5 }));
        assert!(!helper_sleep_ok(rt::time::seconds(30)));
        assert!(os::monotonic_ns() - t0 < 1_000_000_000);
    });
    // Sibling cancel wakes a 10 s std.tasks.sleep early.
    if !os::fibers_active() {
        let started = WaitFlag::new();
        {
            let (ok, elapsed) = rt::tasks::scope(|scope_147__| {
                let tok = rt::tasks::scope_token();
                let sleeper = {
                    let started = &started;
                    scope_147__.fork(move || -> Result<_, std::convert::Infallible> {
                        started.notify_all();
                        Ok(helper_sleep_ok(rt::time::seconds(10)))
                    })
                };
                assert!(started.wait_timeout(2_000_000_000));
                let t0 = os::monotonic_ns();
                tok.cancel();
                (rt::sure(sleeper.join()), os::monotonic_ns() - t0)
            });
            assert!(!ok && elapsed < 2_000_000_000);
            // Parent cancel wakes a nested-scope 10 s std.tasks.sleep early.
            let nested_started = WaitFlag::new();
            {
                let (n_ok, n_elapsed) = rt::tasks::scope(|scope_149__| {
                    let outer = rt::tasks::scope_token();
                    let sleeper = {
                        let nested_started = &nested_started;
                        scope_149__.fork(move || -> Result<_, std::convert::Infallible> {
                            Ok(helper_nested_sleep_ok(
                                nested_started,
                                rt::time::seconds(10),
                            ))
                        })
                    };
                    assert!(nested_started.wait_timeout(2_000_000_000));
                    let t0 = os::monotonic_ns();
                    outer.cancel();
                    (rt::sure(sleeper.join()), os::monotonic_ns() - t0)
                });
                assert!(!n_ok && n_elapsed < 2_000_000_000);
            }
            nested_started.close();
        }
        started.close();
    }
}

#[test]
fn scope_cancelled_and_scope_watches_track_the_active_native_scope_chain() {
    rt::testing::check(|| {
        if os::fibers_active() {
            return Ok(());
        }
        let zero = make_cancel_token(0, 0);
        assert!(!scope_cancelled());
        assert!(!scope_watches(zero));
        let detached_f = det_scope_enter(zero, None, 1);
        let detached_tok = ScopeFrame::token(&detached_f);
        assert!(!scope_watches(detached_tok));
        rt::tasks::scope(|scope_150__| {
            let outer = rt::tasks::scope_token();
            let sib_f = det_scope_enter(outer, None, 2);
            let sib_tok = ScopeFrame::token(&sib_f);
            assert!(!scope_cancelled());
            assert!(scope_watches(outer));
            assert!(!scope_watches(zero));
            assert!(!scope_watches(detached_tok));
            assert!(!scope_watches(sib_tok));
            rt::tasks::scope(|scope_151__| {
                let inner = rt::tasks::scope_token();
                assert!(!scope_cancelled());
                assert!(scope_watches(inner));
                assert!(scope_watches(outer));
                assert!(!scope_watches(sib_tok));
                assert!(!scope_watches(detached_tok));
                let child = scope_151__.fork(move || -> Result<_, std::convert::Infallible> {
                    Ok((
                        scope_cancelled(),
                        scope_watches(inner),
                        scope_watches(outer),
                        scope_watches(sib_tok),
                    ))
                });
                let (c_can, c_in, c_out, c_sib) = rt::sure(child.join());
                assert!(!c_can && c_in && c_out && !c_sib);
                inner.cancel();
                assert!(scope_cancelled());
                assert!(scope_watches(inner));
            });
            assert!(!scope_cancelled());
            rt::tasks::scope(|scope_152__| {
                let inner2 = rt::tasks::scope_token();
                assert!(!scope_cancelled());
                outer.cancel();
                assert!(scope_cancelled());
                assert!(scope_watches(inner2));
                assert!(scope_watches(outer));
            });
            assert!(scope_cancelled());
            det_scope_exit(&sib_f);
        });
        det_scope_exit(&detached_f);
        assert!(!scope_cancelled());
        Ok(())
    });
}

#[test]
fn std_tasks_sleep_completes_cleanly_and_fails_cancelled_on_immediate_or_concurrent_cancel() {
    rt::testing::check(|| {
        check_native_sleep_suite();
        {
            let off__ = os::off_pool();
            check_native_sleep_suite();
            Ok(())
        }
    });
}

/// Pure callers of `scope_cancelled` and `scope_watches` stay free of `std.tasks.fiber_spawn`/`std.tasks.fiber_join`
/// via `fibers_active()`. `vm_case_flags` skips `std.rt.fibers_active` on the current compiler,
/// while the v0.0.22 seed still marks callers `vm_only` and refuses `BLOOD_RT_SCRUB=1` native runs.
#[test]
fn scope_cancelled_and_scope_watches_stay_pure_without_tasks_or_fibers() {
    rt::testing::check(|| {
        let zero = make_cancel_token(0, 0);
        let cell = Atomic::<u64>::new(0);
        // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
        let live = make_cancel_token(unsafe { Word::of64(&cell) }.addr(), 0);
        assert_eq!(os::cancel_scope_state(), CANCEL_SCOPE_NONE);
        assert!(!scope_cancelled());
        assert!(!scope_watches(zero));
        assert!(!scope_watches(live));
        Ok(())
    });
}

pub fn nested_sums(rows: &[u64]) -> Vec<u64> {
    rt::tasks::par_map(rows, |&row| nested_row_sum(row) + rt::tasks::width())
}

#[test]
fn nested_par_map_and_par_for_preserve_a_bound_provider_under_saturation() {
    rt::testing::check(|| {
        let rows: Vec<u64> = (1u64..130).map(|r| r).collect::<Vec<_>>();
        let hits = Atomic::new(0u64);
        {
            let off__ = os::on_pool();
            let width = rt::tasks::width();
            let sums = nested_sums(&rows);
            for i in 0..rows.len() as u64 {
                assert_eq!(sums[i as usize], rows[i as usize] * 10 + width);
            }
            rt::tasks::par_for(&rows, |&row| {
                let _ = hits.fetch_add(nested_row_sum(row), rt::sync::Ordering::AcqRel);
            });
        }
        assert_eq!(Atomic::into_inner(hits), 83850);
        Ok(())
    });
}

#[test]
fn nested_par_map_preserves_deterministic_width_and_order() {
    fn run(seed: u64) -> TestResult {
        rt::tasks::fiber_seed(seed);
        let rows: Vec<u64> = vec![1, 2, 3];
        {
            let _layer_154 = rt::tasks::deterministic();

            let sums = nested_sums(&rows);
            assert_eq!(sums[0], 11);
            assert_eq!(sums[1], 21);
            assert_eq!(sums[2], 31);
            Ok(())
        }
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn nested_par_map_total_maps_retain_every_slot_and_forward_cancellation() {
    rt::testing::check(|| {
        let mut xs: Vec<u64> = (0u64..80).map(|i| i).collect::<Vec<_>>();
        let hits = Atomic::new(0u64);
        {
            let off__ = os::on_pool();
            rt::tasks::scope(|scope_155__| {
                let tok = rt::tasks::scope_token();
                tok.cancel();
                let a = rt::tasks::par_map(&xs, |&i| if scope_cancelled() { i } else { 999 });
                let b = rt::tasks::par_map_dynamic(&xs, 4, |&i| nested_row_sum(i));
                assert_eq!(a.len() as u64, xs.len() as u64);
                assert_eq!(b.len() as u64, xs.len() as u64);
                for i in 0..xs.len() as u64 {
                    assert_eq!(a[i as usize], i);
                    assert_eq!(b[i as usize], i * 10);
                }
                rt::tasks::par_for(&xs, |&x| {
                    let _ = hits.fetch_add(x, rt::sync::Ordering::AcqRel);
                });
                rt::tasks::par_for_chunks_mut(&mut xs, 5, |i, chunk| {
                    chunk[0] = i + 1;
                });
            });
        }
        assert_eq!(Atomic::into_inner(hits), 3160);
        for i in 0..16u64 {
            assert_eq!(xs[(i * 5) as usize], i + 1);
        }
        Ok(())
    });
}

/// Whether the calling worker's inherited cancellation chain has been cancelled.

/// The inner scope is created on the executing thread. Cancelling it must reach a
/// helper across a function boundary without touching the caller's worker or scope.
pub fn local_stop() -> bool {
    let xs: Vec<u64> = vec![1, 2, 3];
    rt::tasks::scope(|scope_158__| {
        let inner = rt::tasks::scope_token();
        inner.cancel();
        let seen = rt::tasks::par_map(&xs, |&_x| scope_cancelled());
        seen.len() == 3 && seen[0] && seen[1] && seen[2]
    })
}

#[test]
fn nested_par_map_uses_the_immediate_scope_in_stolen_workers_and_never_closes_the_caller() {
    rt::testing::check(|| {
        let rows: Vec<u64> = (1u64..65).map(|i| i).collect::<Vec<_>>();
        {
            let off__ = os::on_pool();
            rt::tasks::scope(|scope_159__| {
                let parent = rt::tasks::scope_token();
                let done =
                    rt::tasks::par_map(
                        &rows,
                        |&row| if local_stop() { nested_row_sum(row) } else { 0 },
                    );
                for i in 0..rows.len() as u64 {
                    assert_eq!(done[i as usize], 10 * rows[i as usize]);
                }
                assert!(!parent.is_cancelled());
                let job = scope_159__
                    .fork(move || -> Result<_, std::convert::Infallible> { Ok(nested_row_sum(7)) });
                assert_eq!(rt::sure(job.join()), 70);
            });
            Ok(())
        }
    });
}

pub fn cancelled_in_child() -> bool {
    let items: Vec<u64> = vec![1, 2];
    let seen = rt::tasks::par_map(&items, |&_x| scope_cancelled());
    seen[0] && seen[1]
}

#[test]
fn nested_par_map_inherits_cancellation_through_a_deterministic_fork_and_restores_the_parent() {
    fn run(seed: u64) -> TestResult {
        rt::tasks::fiber_seed(seed);
        {
            let _layer_163 = rt::tasks::deterministic();

            rt::tasks::scope(|scope_161__| {
                let outer = rt::tasks::scope_token();
                let seen = rt::tasks::scope(|scope_162__| {
                    let inner = rt::tasks::scope_token();
                    inner.cancel();
                    let task = scope_162__.fork(move || -> Result<_, std::convert::Infallible> {
                        Ok(cancelled_in_child())
                    });
                    rt::sure(task.join())
                });
                assert!(seen);
                assert!(!outer.is_cancelled());
                assert!(!cancelled_in_child());
            });
            Ok(())
        }
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn nested_par_map_forwards_the_selected_provider_to_every_dynamic_worker() {
    rt::testing::check(|| {
        let mut rows: Vec<u64> = vec![1, 2, 3, 4, 5, 6, 7, 8];
        {
            let off__ = os::on_pool();
            let parts = rt::tasks::par_map_dynamic(&rows, 2, |&r| nested_row_sum(r));
            rt::tasks::par_for_chunks_mut(&mut rows, 2, |_i, chunk| {
                for i in 0..chunk.len() as u64 {
                    chunk[i as usize] = nested_row_sum(chunk[i as usize]);
                }
            });
            for i in 0..rows.len() as u64 {
                assert_eq!(parts[i as usize], rows[i as usize]);
            }
            Ok(())
        }
    });
}

pub fn fork_sum(row: u64) -> u64 {
    rt::tasks::scope(|scope_166__| {
        let job = scope_166__
            .fork(move || -> Result<_, std::convert::Infallible> { Ok(nested_row_sum(row)) });
        rt::sure(job.join())
    })
}

#[test]
fn nested_par_map_workers_can_call_a_forking_helper_without_capturing_the_caller() {
    rt::testing::check(|| {
        let rows: Vec<u64> = vec![1, 2, 3, 4];
        {
            let off__ = os::on_pool();
            rt::tasks::scope(|scope_167__| {
                let parent = rt::tasks::scope_token();
                let outcomes: Vec<u64> = rt::tasks::par_map(&rows, |&r| {
                    let local = rt::tasks::scope_context(None);
                    if local == parent {
                        return 0;
                    }
                    rt::tasks::scope(|scope_168__| fork_sum(r))
                });
                for i in 0..rows.len() as u64 {
                    assert_eq!(outcomes[i as usize], rows[i as usize] * 10);
                }
                assert!(!parent.is_cancelled());
            });
            Ok(())
        }
    });
}

/// The map is total: it returns every slot once the parent's cancellation woke the running tile.
pub fn map_until_parent_stops(xs: &[u64], ready: &WaitFlag, woke: &WaitFlag) -> bool {
    let result = rt::tasks::par_map_dynamic(xs, 32, |&i| {
        if i == 3 {
            rt::tasks::scope(|scope_170__| {
                let local = rt::tasks::scope_token();
                ready.notify_all();
                if local.wait_timeout(2_000_000_000) {
                    woke.notify_all();
                }
            });
        }
        rt::text(&[&"allocated-result-while-the-parent-cancels-", &i])
    });
    result.len() == xs.len() && result[3] == "allocated-result-while-the-parent-cancels-3"
}

#[test]
fn nested_par_map_parent_cancels_a_running_tile_through_fork_and_worker_scopes() {
    rt::testing::check(|| {
        let ready = WaitFlag::new();
        let end_171__ = {
            let woke = WaitFlag::new();
            let end_172__ = {
                let xs: Vec<u64> = (0u64..128).map(|i| i).collect::<Vec<_>>();
                {
                    let off__ = os::on_pool();
                    rt::tasks::scope(|scope_173__| {
                        let parent = rt::tasks::scope_token();
                        let task = {
                            let ready = &ready;
                            let woke = &woke;
                            let xs = &xs;
                            scope_173__.fork(move || -> Result<_, std::convert::Infallible> {
                                Ok(map_until_parent_stops(xs, ready, woke))
                            })
                        };
                        let started = ready.wait_timeout(2_000_000_000);
                        parent.cancel();
                        // A timeout followed by a final cancellation poll also returns true.
                        // Require the wake before the worker's two-second deadline.
                        let prompt = woke.wait_timeout(1_000_000_000);
                        let finished = rt::sure(task.join());
                        assert!(started);
                        assert!(prompt);
                        assert!(woke.is_set());
                        assert!(finished);
                    });
                    Ok(())
                }
            };
            woke.close();
            end_172__
        };
        ready.close();
        end_171__
    });
}

/// One bounded round: whether child 2 saw child 3 start while it still held its own slot. Child 1
/// is on a carrier before child 2 is queued, and the pause lets idle carriers park, so an owner
/// that ran queued children while it waits for a slot would reach child 2 first, and the slot child
/// 1 frees would stay idle until child 2 gives up. Every wait is bounded, so a broken round ends too.
pub(crate) fn freed_slot_starts_third_child() -> bool {
    let c1_started = WaitFlag::new();
    let end_174__ = {
        let c2_started = WaitFlag::new();
        let end_175__ = {
            let c3_started = WaitFlag::new();
            let end_176__ = {
                rt::tasks::scope_with(2, |scope_177__| {
                    let c1 = {
                        let c1_started = &c1_started;
                        let c2_started = &c2_started;
                        scope_177__.fork(move || -> Result<_, std::convert::Infallible> {
                            c1_started.notify_all();
                            let _ = c2_started.wait_timeout(600_000_000);
                            Ok(())
                        })
                    };
                    let _ = c1_started.wait_timeout(600_000_000);
                    let _ = rt::tasks::sleep(rt::Duration { ns: 5 * 1_000_000 });
                    let c2 = {
                        let c2_started = &c2_started;
                        let c3_started = &c3_started;
                        scope_177__.fork(move || -> Result<_, std::convert::Infallible> {
                            c2_started.notify_all();
                            Ok(c3_started.wait_timeout(600_000_000))
                        })
                    };
                    let c3 = {
                        let c3_started = &c3_started;
                        scope_177__.fork(move || -> Result<_, std::convert::Infallible> {
                            {
                                c3_started.notify_all();
                                Ok(())
                            }
                        })
                    };
                    let _ = c1.join();
                    let saw_c3 = rt::sure(c2.join());
                    let _ = c3.join();
                    saw_c3
                })
            };
            c3_started.close();
            end_176__
        };
        c2_started.close();
        end_175__
    };
    c1_started.close();
    end_174__
}

#[test]
fn scope_max_concurrency_2_starts_child_3_as_soon_as_child_1_finishes_without_waiting_on_child_2() {
    rt::testing::check(|| {
        if os::fibers_active() {
            return Ok(());
        }
        // A carrier can win the race for child 2 in one round, so a few rounds must all pass.
        let saw_c3: bool = {
            let off__ = os::on_pool();
            // The owner and two children at once, and a thread left to start.
            if rt::tasks::carrier_limit() < 4 {
                return Ok(());
            }
            'find_178: {
                for _ in 0u64..8 {
                    if !freed_slot_starts_third_child() {
                        break 'find_178 false;
                    }
                }
                true
            }
        };
        assert!(saw_c3);
        Ok(())
    });
}

/// Child `i` of [[bounded_chain]]: whether the next one started while it ran.
pub(crate) fn bounded_link(started: &Vec<WaitFlag>, i: u64) -> bool {
    started[i as usize].notify_all();
    i + 1 == started.len() as u64 || started[(i + 1) as usize].wait_timeout(5_000_000_000)
}

/// `n` children with two places. Each ends only once the next has started, so the owner has to fork
/// one for every one that waits. Whether none waited in vain.
pub(crate) fn bounded_chain(n: u64) -> bool {
    let mut started: Vec<WaitFlag> = Vec::with_capacity(n as usize);
    for _ in 0..n {
        started.push(WaitFlag::new());
    }
    let met = rt::tasks::scope_with(2, |scope_181__| {
        let mut links: Vec<rt::tasks::Task<'_, Result<bool, std::convert::Infallible>>> =
            Vec::with_capacity(n as usize);
        for i in 0..n {
            let link: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = {
                let started = &started;
                scope_181__.fork(move || -> Result<_, std::convert::Infallible> {
                    Ok(bounded_link(started, i))
                })
            };
            links.push(link);
        }
        let mut met = true;
        for link in links {
            met = rt::sure(link.join()) && met;
        }
        met
    });
    for flag in started {
        flag.close();
    }
    met
}

#[test]
fn pooltasks_children_that_wait_for_each_other_across_max_concurrency_2_all_end() {
    rt::testing::check(|| {
        let off__ = os::on_pool();
        // Once no thread is left to start, an owner that waits for a place runs children itself.
        if rt::tasks::carrier_limit() < 8 {
            return Ok(());
        }
        for _ in 0u64..20 {
            assert!(bounded_chain(3));
            assert!(bounded_chain(8));
        }
        let inside = rt::tasks::scope(|scope_186__| {
            let a = scope_186__
                .fork(move || -> Result<_, std::convert::Infallible> { Ok(bounded_chain(3)) });
            let b = scope_186__
                .fork(move || -> Result<_, std::convert::Infallible> { Ok(bounded_chain(8)) });
            let met_a = rt::sure(a.join());
            rt::sure(b.join()) && met_a
        });
        assert!(inside);
        Ok(())
    });
}

pub(crate) fn bounded_branch(depth: u64) -> u64 {
    bounded_tree(depth)
}

/// Leaves of a tree of bounded scopes `depth` deep, three children each.
pub(crate) fn bounded_tree(depth: u64) -> u64 {
    if depth == 0 {
        return 1;
    }
    rt::tasks::scope_with(2, |scope_187__| {
        let a = scope_187__
            .fork(move || -> Result<_, std::convert::Infallible> { Ok(bounded_branch(depth - 1)) });
        let b = scope_187__
            .fork(move || -> Result<_, std::convert::Infallible> { Ok(bounded_branch(depth - 1)) });
        let c = scope_187__
            .fork(move || -> Result<_, std::convert::Infallible> { Ok(bounded_branch(depth - 1)) });
        let ab = rt::sure(a.join()) + rt::sure(b.join());
        ab + rt::sure(c.join())
    })
}

#[test]
fn pooltasks_bounded_scopes_nested_six_deep_reach_every_leaf() {
    rt::testing::check(|| {
        let off__ = os::on_pool();
        assert_eq!(bounded_tree(6), 729);
        Ok(())
    });
}

#[test]
fn pooltasks_children_of_a_bounded_scope_that_block_in_a_channel_free_their_places_as_messages_come()
 {
    rt::testing::check(|| {
        let asks = rt::Channel::<u64>::new(0);
        let ch = rt::Channel::<u64>::new(1);
        let sum = {
            let off__ = os::on_pool();
            rt::tasks::scope(|scope_188__| {
                let feeder = {
                    let asks = &asks;
                    let ch = &ch;
                    scope_188__.fork(move || -> Result<_, std::convert::Infallible> {
                        for _ in 0u64..12 {
                            if let Ok(n) = asks.recv_timeout(5_000_000_000) {
                                let _ = ch.send(n);
                            }
                        }
                        Ok(())
                    })
                };
                let sum = rt::tasks::scope_with(3, |scope_190__| {
                    let mut takers: Vec<
                        rt::tasks::Task<'_, Result<u64, std::convert::Infallible>>,
                    > = Vec::with_capacity(12);
                    for i in 0u64..12 {
                        let taker: rt::tasks::Task<'_, Result<u64, std::convert::Infallible>> = {
                            let asks = &asks;
                            let ch = &ch;
                            scope_190__.fork(move || -> Result<_, std::convert::Infallible> {
                                let _ = asks.send(i + 1);
                                match ch.recv_timeout(5_000_000_000) {
                                    Ok(got) => Ok(got),
                                    Err(_) => Ok(0),
                                }
                            })
                        };
                        takers.push(taker);
                    }
                    let mut sum = 0u64;
                    for taker in takers {
                        sum = sum + rt::sure(taker.join());
                    }
                    sum
                });
                // Ends a feeder whose takers gave up.
                rt::Channel::close(&ch);
                let _ = feeder.join();
                sum
            })
        };
        rt::Channel::<u64>::release(ch);
        rt::Channel::<u64>::release(asks);
        assert_eq!(sum, 78);
        Ok(())
    });
}

/// Cancels `token` a little after `started`, so an owner about to wait for a place does.
pub(crate) fn cancel_after(started: &WaitFlag, token: CancelToken) {
    let _ = started.wait_timeout(5_000_000_000);
    let _ = rt::tasks::sleep(rt::Duration { ns: 2 * 1_000_000 });
    token.cancel();
}

/// The two children that hold both places end only when the scope is cancelled, by a task outside
/// it, once the owner waits to fork the third.
#[test]
fn pooltasks_cancelling_a_bounded_scope_whose_owner_waits_for_a_place_ends_it() {
    rt::testing::check(|| {
        let started = WaitFlag::new();
        let end_193__ = 'defer_193: {
            let cancelled = Atomic::new(0u64);
            {
                let off__ = os::on_pool();
                if rt::tasks::carrier_limit() < 4 {
                    break 'defer_193 Ok(());
                }
                rt::tasks::scope(|scope_194__| {
                    let outer = rt::tasks::scope_token();
                    let canceller = {
                        let started = &started;
                        scope_194__.fork(move || -> Result<_, std::convert::Infallible> {
                            {
                                cancel_after(started, outer);
                                Ok(())
                            }
                        })
                    };
                    rt::tasks::scope_with(2, |scope_195__| {
                        let mut waits: Vec<
                            rt::tasks::Task<'_, Result<(), std::convert::Infallible>>,
                        > = Vec::with_capacity(4);
                        for i in 0u64..4 {
                            let wait: rt::tasks::Task<'_, Result<(), std::convert::Infallible>> = {
                                let cancelled = &cancelled;
                                let started = &started;
                                scope_195__.fork(move || -> Result<_, std::convert::Infallible> {
                                    if i == 1 {
                                        started.notify_all();
                                    }
                                    if exchange_scope(None).wait_timeout(5_000_000_000) {
                                        let _ = cancelled.fetch_add(1, rt::sync::Ordering::AcqRel);
                                    };
                                    Ok(())
                                })
                            };
                            waits.push(wait);
                        }
                        for wait in waits {
                            let _ = wait.join();
                        }
                    });
                    let _ = canceller.join();
                });
            }
            assert_eq!(Atomic::into_inner(cancelled), 4);
            Ok(())
        };
        started.close();
        end_193__
    });
}

/// Spins until `go` is set, a few seconds at most, then `more` rounds.
pub(crate) fn spin_from(go: &Atomic<u32>, more: u64) {
    for _ in 0u64..2_000_000_000 {
        if go.load(rt::sync::Ordering::Acquire) != 0 {
            break;
        }
    }
    for i in 0..more {
        let _ = std::hint::black_box::<u64>(i);
    }
}

/// Two children hold both places. As one ends the other forks a fourth onto the same scope, which
/// may take the free place while the owner is already leaving its wait for it, and which ends only
/// once the third has started. Whether it did: an owner that ran it could not fork the third.
pub(crate) fn refilled_place_round(lag: u64) -> bool {
    let go = Atomic::new(0u32);
    let third = WaitFlag::new();
    let met = Atomic::new(0u32);
    let frame = det_scope_enter(make_cancel_token(0, 0), Some(2), 0x9e3779b97f4a7c15);
    let _ = crate::threads::translated::tests::shim3::pool_fork_id(&frame, || spin_from(&go, 0));
    let _ = crate::threads::translated::tests::shim3::pool_fork_id(&frame, || {
        spin_from(&go, lag);
        let _ = crate::threads::translated::tests::shim3::pool_fork_id(&frame, || {
            if third.wait_timeout(200_000_000) {
                met.store(1, rt::sync::Ordering::Release);
            }
        });
    });
    go.store(1, rt::sync::Ordering::Release);
    let _ = crate::threads::translated::tests::shim3::pool_fork_id(&frame, || third.notify_all());
    pool_scope_exit(&frame);
    third.close();
    let _ = Atomic::into_inner(go);
    Atomic::into_inner(met) == 1
}

#[test]
fn pooltasks_an_owner_whose_freed_place_a_child_takes_back_does_not_run_that_child() {
    rt::testing::check(|| {
        if os::fibers_active() {
            return Ok(());
        }
        let met = {
            let off__ = os::on_pool();
            // Both spinning children and the owner run at once, and a thread is left to start.
            if rt::tasks::carrier_limit() < 5 || rt::tasks::width() < 3 {
                return Ok(());
            }
            'find_200: {
                for i in 0u64..3_000 {
                    if !refilled_place_round(i % 150) {
                        break 'find_200 false;
                    }
                }
                true
            }
        };
        assert!(met);
        Ok(())
    });
}

/// A short scope's frame goes while a child may still be waking its owner for a place it freed.
#[test]
fn pooltasks_100_000_tiny_children_with_eight_places_and_5_000_short_bounded_scopes_run_each_child_once()
 {
    rt::testing::check(|| {
        let hits = Atomic::new(0u64);
        {
            let off__ = os::on_pool();
            rt::tasks::scope_with(8, |scope_202__| {
                let mut bumps: Vec<rt::tasks::Task<'_, Result<(), std::convert::Infallible>>> =
                    Vec::with_capacity(100_000);
                for _ in 0u64..100_000 {
                    let bump: rt::tasks::Task<'_, Result<(), std::convert::Infallible>> = {
                        let hits = &hits;
                        scope_202__.fork(move || -> Result<_, std::convert::Infallible> {
                            {
                                let _ = hits.fetch_add(1, rt::sync::Ordering::AcqRel);
                                Ok(())
                            }
                        })
                    };
                    bumps.push(bump);
                }
                for bump in bumps {
                    let _ = bump.join();
                }
            });
            for _ in 0u64..5_000 {
                rt::tasks::scope_with(2, |scope_206__| {
                    let a = {
                        let hits = &hits;
                        scope_206__.fork(move || -> Result<_, std::convert::Infallible> {
                            let _ = hits.fetch_add(1, rt::sync::Ordering::AcqRel);
                            Ok(())
                        })
                    };
                    let b = {
                        let hits = &hits;
                        scope_206__.fork(move || -> Result<_, std::convert::Infallible> {
                            let _ = hits.fetch_add(1, rt::sync::Ordering::AcqRel);
                            Ok(())
                        })
                    };
                    let c = {
                        let hits = &hits;
                        scope_206__.fork(move || -> Result<_, std::convert::Infallible> {
                            let _ = hits.fetch_add(1, rt::sync::Ordering::AcqRel);
                            Ok(())
                        })
                    };
                    let _ = a.join();
                    let _ = b.join();
                    let _ = c.join();
                });
            }
        }
        assert_eq!(Atomic::into_inner(hits), 115_000);
        Ok(())
    });
}

pub(crate) fn lin_join_add(s: &Shared<Atomic<u64>>, delta: u64) -> u64 {
    rt::sure(
        s.with(|cnt: &Atomic<u64>| -> Result<_, std::convert::Infallible> {
            Ok(cnt.fetch_add(delta, rt::sync::Ordering::AcqRel))
        }),
    )
}

#[test]
fn pooltasks_genuinely_linear_channel_sink_and_shared_handles_can_be_consumed_after_race_and_all() {
    rt::testing::check(|| {
        let off__ = os::on_pool();
        let ch = rt::Channel::<u64>::new(8);
        let sink = ch.sink();
        let shared = Shared::<Atomic<u64>>::new_atomic(&0);
        let (a, b) = rt::sure(rt::tasks::scope(|scope_207__| {
            let arm_207_0__ = {
                let shared = &shared;
                let sink = &sink;
                scope_207__.fork(move || {
                    rt::tasks::all_arm(|| -> Result<_, std::convert::Infallible> {
                        let _ = sink.try_send(10);
                        Ok(lin_join_add(shared, 1))
                    })
                })
            };
            let arm_207_1__ = {
                let ch = &ch;
                let shared = &shared;
                scope_207__.fork(move || {
                    rt::tasks::all_arm(|| -> Result<_, std::convert::Infallible> {
                        let _ = ch.try_send(20);
                        Ok(lin_join_add(shared, 2))
                    })
                })
            };
            match (arm_207_0__.join(), arm_207_1__.join()) {
                (Ok(v0__), Ok(v1__)) => Ok((v0__, v1__)),
                (v0__, v1__) => Err(rt::tasks::first_failure([v0__.err(), v1__.err()], |_| {
                    false
                })),
            }
        }));
        let won = rt::sure({
            let won_208__ = rt::tasks::Winner::new();
            let won_208__ = &won_208__;
            rt::tasks::scope(|scope_208__| {
                let arm_208_0__ = {
                    let shared = &shared;
                    scope_208__.fork(move || {
                        won_208__.arm(0, || -> Result<_, std::convert::Infallible> {
                            Ok(lin_join_add(shared, 4))
                        })
                    })
                };
                let arm_208_1__ = {
                    let shared = &shared;
                    scope_208__.fork(move || {
                        won_208__.arm(1, || -> Result<_, std::convert::Infallible> {
                            Ok(lin_join_add(shared, 8))
                        })
                    })
                };
                won_208__.pick([arm_208_0__.join(), arm_208_1__.join()])
            })
        });
        assert!(a + b <= 3);
        assert!(won <= 15);
        // Consume all three linear handles directly in the same scope after the joins.
        rt::Sink::release(sink);
        let items = rt::Channel::into_vec(ch);
        assert_eq!(items.len() as u64, 2);
        assert_eq!(items[0] + items[1], 30);
        let final_count = match Shared::try_unwrap_atomic(shared) {
            Ok(v) => v,
            Err(s) => {
                Shared::release_atomic(s);
                0
            }
        };
        // `all` runs both arms (1 + 2 = 3); `race` runs at least one arm (4, 8, or both).
        assert!((final_count == 7 || final_count == 11 || final_count == 15));
        Ok(())
    });
}

#[test]
fn pooltasks_outer_fork_retains_loan_across_inner_race_and_releases_linear_channel_on_join() {
    rt::testing::check(|| {
        let off__ = os::on_pool();
        let ch = rt::Channel::<u64>::new(8);
        let total = rt::tasks::scope(|scope_209__| {
            let outer = {
                let ch = &ch;
                scope_209__.fork(move || -> Result<_, std::convert::Infallible> {
                    let _ = ch.try_send(100);
                    Ok(1u64)
                })
            };
            let r = rt::sure({
                let won_210__ = rt::tasks::Winner::new();
                let won_210__ = &won_210__;
                rt::tasks::scope(|scope_210__| {
                    let arm_210_0__ = {
                        let ch = &ch;
                        scope_210__.fork(move || {
                            won_210__.arm(0, || -> Result<_, std::convert::Infallible> {
                                let _ = ch.try_send(1);
                                Ok(2u64)
                            })
                        })
                    };
                    let arm_210_1__ = {
                        let ch = &ch;
                        scope_210__.fork(move || {
                            won_210__.arm(1, || -> Result<_, std::convert::Infallible> {
                                let _ = ch.try_send(2);
                                Ok(3u64)
                            })
                        })
                    };
                    won_210__.pick([arm_210_0__.join(), arm_210_1__.join()])
                })
            });
            r + rt::sure(outer.join())
        });
        assert!((total == 3 || total == 4));
        let items = rt::Channel::into_vec(ch);
        let mut sum = 0u64;
        for &x in items.iter() {
            sum += x;
        }
        assert!(items.len() >= 2 && items.len() <= 3);
        assert!((sum == 101 || sum == 102 || sum == 103));
        Ok(())
    });
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DetErrA {
    pub code: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DetErrB {
    pub tag: u64,
}

pub(crate) fn conc_add(x: u64, y: u64) -> u64 {
    let (a, b) = rt::sure(rt::tasks::scope(|scope_212__| {
        let arm_212_0__ = scope_212__.fork(move || {
            rt::tasks::all_arm(|| -> Result<_, std::convert::Infallible> { Ok(x * 2) })
        });
        let arm_212_1__ = scope_212__.fork(move || {
            rt::tasks::all_arm(|| -> Result<_, std::convert::Infallible> { Ok(y + 3) })
        });
        match (arm_212_0__.join(), arm_212_1__.join()) {
            (Ok(v0__), Ok(v1__)) => Ok((v0__, v1__)),
            (v0__, v1__) => Err(rt::tasks::first_failure([v0__.err(), v1__.err()], |_| {
                false
            })),
        }
    }));
    a + b
}

pub(crate) fn may_fail_a(should: bool, val: u64) -> Result<u64, DetErrA> {
    if should {
        return Err(DetErrA { code: val });
    }
    Ok(val)
}

pub(crate) fn may_fail_b(should: bool, val: u64) -> Result<u64, DetErrB> {
    if should {
        return Err(DetErrB { tag: val });
    }
    Ok(val)
}

#[test]
fn all_returns_mixed_type_tuple_and_forwards_needs_tasks_helpers() {
    rt::testing::check(|| {
        let _layer_214 = rt::tasks::deterministic();

        let (n, s, ok) = rt::sure(rt::tasks::scope(|scope_213__| {
            let arm_213_0__ = scope_213__.fork(move || {
                rt::tasks::all_arm(|| -> Result<_, std::convert::Infallible> {
                    Ok(conc_add(10, 4))
                })
            });
            let arm_213_1__ = scope_213__.fork(move || {
                rt::tasks::all_arm(|| -> Result<_, std::convert::Infallible> { Ok("hello") })
            });
            let arm_213_2__ = scope_213__.fork(move || {
                rt::tasks::all_arm(|| -> Result<_, std::convert::Infallible> { Ok(true) })
            });
            match (arm_213_0__.join(), arm_213_1__.join(), arm_213_2__.join()) {
                (Ok(v0__), Ok(v1__), Ok(v2__)) => Ok((v0__, v1__, v2__)),
                (v0__, v1__, v2__) => Err(rt::tasks::first_failure(
                    [v0__.err(), v1__.err(), v2__.err()],
                    |_| false,
                )),
            }
        }));
        assert!(n == 27 && s == "hello" && ok);
        Ok(())
    });
}

#[test]
fn all_error_cancels_sibling_runs_sibling_defer_cleanup_and_joins_before_unwind() {
    rt::testing::check(|| {
        {
            let _layer_219 = rt::tasks::deterministic();

            let sibling_defer = Atomic::<u64>::new(0);
            // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
            let sibling_defer_at = unsafe { Word::of64(&sibling_defer) };
            let failed = match 'try_215: {
                let _ = match rt::tasks::scope(|scope_216__| {
                    let arm_216_0__ = scope_216__.fork(move || {
                        rt::tasks::all_arm(|| -> Result<_, rt::OneOf2<DetErrA, DetErrB>> {
                            let end_217__ = 'defer_217: {
                                Ok(match may_fail_a(true, 77) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_217 Err(rt::OneOf2::A(e)),
                                })
                            };
                            let _ = sibling_defer_at
                                .r64()
                                .fetch_add(1, rt::sync::Ordering::AcqRel);
                            end_217__
                        })
                    });
                    let arm_216_1__ = scope_216__.fork(move || {
                        rt::tasks::all_arm(|| -> Result<_, rt::OneOf2<DetErrA, DetErrB>> {
                            let end_218__ = 'defer_218: {
                                Ok(match may_fail_b(false, 9) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_218 Err(rt::OneOf2::B(e)),
                                })
                            };
                            let _ = sibling_defer_at
                                .r64()
                                .fetch_add(10, rt::sync::Ordering::AcqRel);
                            end_218__
                        })
                    });
                    match (arm_216_0__.join(), arm_216_1__.join()) {
                        (Ok(v0__), Ok(v1__)) => Ok((v0__, v1__)),
                        (v0__, v1__) => {
                            Err(rt::tasks::first_failure([v0__.err(), v1__.err()], |_| {
                                false
                            }))
                        }
                    }
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_215 Err(e),
                };
                Ok(0u64)
            } {
                Ok(v) => v,
                Err(rt::OneOf2::A(DetErrA { code })) => code,
                Err(rt::OneOf2::B(DetErrB { tag })) => tag,
            };
            assert_eq!(failed, 77);
            assert_eq!(sibling_defer.load(rt::sync::Ordering::Acquire), 11);
            Ok(())
        }
    });
}

#[test]
fn race_returns_winner_runs_loser_defer_and_drops_loser_owned_value_cleanly() {
    rt::testing::check(|| {
        {
            let _layer_223 = rt::tasks::deterministic();

            let defers = Atomic::<u64>::new(0);
            // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
            let defers_at = unsafe { Word::of64(&defers) };
            let winner: Vec<u64> = rt::sure({
                let won_220__ = rt::tasks::Winner::new();
                let won_220__ = &won_220__;
                rt::tasks::scope(|scope_220__| {
                    let arm_220_0__ = scope_220__.fork(move || {
                        won_220__.arm(0, || -> Result<_, std::convert::Infallible> {
                            let end_221__ = { Ok(vec![10, 20]) };
                            let _ = defers_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                            end_221__
                        })
                    });
                    let arm_220_1__ = scope_220__.fork(move || {
                        won_220__.arm(1, || -> Result<_, std::convert::Infallible> {
                            let end_222__ = { Ok(vec![30, 40, 50]) };
                            let _ = defers_at.r64().fetch_add(10, rt::sync::Ordering::AcqRel);
                            end_222__
                        })
                    });
                    won_220__.pick([arm_220_0__.join(), arm_220_1__.join()])
                })
            });
            assert!((winner.len() == 2 || winner.len() == 3));
            assert_eq!(defers.load(rt::sync::Ordering::Acquire), 11);
            Ok(())
        }
    });
}

#[test]
fn race_propagates_an_error_when_both_arms_fail_and_permits_a_local_fallback() {
    rt::testing::check(|| {
        let _layer_227 = rt::tasks::deterministic();

        let err_seen = match 'try_224: {
            let _ = match {
                let won_225__ = rt::tasks::Winner::new();
                let won_225__ = &won_225__;
                rt::tasks::scope(|scope_225__| {
                    let arm_225_0__ = scope_225__.fork(move || {
                        won_225__.arm(0, || -> Result<_, DetErrA> { Ok(may_fail_a(true, 55)?) })
                    });
                    let arm_225_1__ = scope_225__.fork(move || {
                        won_225__.arm(1, || -> Result<_, DetErrA> { Ok(may_fail_a(true, 66)?) })
                    });
                    won_225__.pick([arm_225_0__.join(), arm_225_1__.join()])
                })
            } {
                Ok(v) => v,
                Err(e) => break 'try_224 Err(e),
            };
            Ok(0u64)
        } {
            Ok(v) => v,
            Err(DetErrA { code }) => code,
        };
        assert!((err_seen == 55 || err_seen == 66));
        let recovered: u64 = rt::sure({
            let won_226__ = rt::tasks::Winner::new();
            let won_226__ = &won_226__;
            rt::tasks::scope(|scope_226__| {
                let arm_226_0__ = scope_226__.fork(move || {
                    won_226__.arm(0, || -> Result<_, std::convert::Infallible> {
                        Ok(match may_fail_a(true, 1) {
                            Ok(v) => v,
                            Err(DetErrA { .. }) => 99,
                        })
                    })
                });
                let arm_226_1__ = scope_226__.fork(move || {
                    won_226__.arm(1, || -> Result<_, std::convert::Infallible> { Ok(88) })
                });
                won_226__.pick([arm_226_0__.join(), arm_226_1__.join()])
            })
        });
        assert!((recovered == 99 || recovered == 88));
        Ok(())
    });
}

#[derive(Clone, Copy, Debug)]
pub struct DetRaceProblem {
    pub number: u64,
}

pub(crate) fn det_race_problem(n: u64) -> Result<u64, DetRaceProblem> {
    Err(DetRaceProblem { number: n })
}

#[test]
fn race_fast_success_beats_late_failure_a_value_first_wins_over_a_later_error() {
    rt::testing::check(|| {
        // The value must publish before the sleeping failure's error; inline forks run it after.
        if os::fibers_active() {
            {
                let _layer_232 = rt::tasks::deterministic();

                rt::tasks::scope(|scope_228__| {
                    for _ in 0..8u64 {
                        let winner: u64 = match 'try_230: {
                            Ok(
                                match {
                                    let won_231__ = rt::tasks::Winner::new();
                                    let won_231__ = &won_231__;
                                    rt::tasks::scope(|scope_231__| {
                                        let arm_231_0__ = scope_231__.fork(move || {
                                            won_231__.arm(0, || -> Result<_, DetRaceProblem> {
                                                rt::tasks::fiber_sleep(1000000);
                                                Ok(det_race_problem(99)?)
                                            })
                                        });
                                        let arm_231_1__ = scope_231__.fork(move || {
                                            won_231__
                                                .arm(1, || -> Result<_, DetRaceProblem> { Ok(1) })
                                        });
                                        won_231__.pick([arm_231_0__.join(), arm_231_1__.join()])
                                    })
                                } {
                                    Ok(v) => v,
                                    Err(e) => break 'try_230 Err(e),
                                },
                            )
                        } {
                            Ok(v) => v,
                            Err(DetRaceProblem { number }) => number,
                        };
                        assert_eq!(winner, 1);
                    }
                });
                Ok(())
            }
        } else {
            {
                let _layer_236 = rt::tasks::deterministic();

                rt::tasks::scope(|scope_233__| {
                    let winner: u64 = match 'try_234: {
                        Ok(
                            match {
                                let won_235__ = rt::tasks::Winner::new();
                                let won_235__ = &won_235__;
                                rt::tasks::scope(|scope_235__| {
                                    let arm_235_0__ = scope_235__.fork(move || {
                                        won_235__.arm(0, || -> Result<_, DetRaceProblem> {
                                            rt::tasks::fiber_sleep(1000000);
                                            Ok(det_race_problem(99)?)
                                        })
                                    });
                                    let arm_235_1__ = scope_235__.fork(move || {
                                        won_235__.arm(1, || -> Result<_, DetRaceProblem> { Ok(1) })
                                    });
                                    won_235__.pick([arm_235_0__.join(), arm_235_1__.join()])
                                })
                            } {
                                Ok(v) => v,
                                Err(e) => break 'try_234 Err(e),
                            },
                        )
                    } {
                        Ok(v) => v,
                        Err(DetRaceProblem { number }) => number,
                    };
                    assert_eq!(winner, 99);
                });
                Ok(())
            }
        }
    });
}

#[test]
fn race_fast_failure_beats_late_success_an_error_first_wins_over_a_later_value() {
    rt::testing::check(|| {
        let _layer_241 = rt::tasks::deterministic();

        rt::tasks::scope(|scope_237__| {
            for _ in 0..8u64 {
                let winner: u64 = match 'try_239: {
                    Ok(
                        match {
                            let won_240__ = rt::tasks::Winner::new();
                            let won_240__ = &won_240__;
                            rt::tasks::scope(|scope_240__| {
                                let arm_240_0__ = scope_240__.fork(move || {
                                    won_240__.arm(0, || -> Result<_, DetRaceProblem> {
                                        Ok(det_race_problem(41)?)
                                    })
                                });
                                let arm_240_1__ = scope_240__.fork(move || {
                                    won_240__.arm(1, || -> Result<_, DetRaceProblem> {
                                        rt::tasks::fiber_sleep(1000000);
                                        Ok(99)
                                    })
                                });
                                won_240__.pick([arm_240_0__.join(), arm_240_1__.join()])
                            })
                        } {
                            Ok(v) => v,
                            Err(e) => break 'try_239 Err(e),
                        },
                    )
                } {
                    Ok(v) => v,
                    Err(DetRaceProblem { number }) => number,
                };
                assert_eq!(winner, 41);
            }
        });
        Ok(())
    });
}

pub(crate) fn det_race_middle_run(visits: &Atomic<u64>) -> Vec<u64> {
    rt::sure({
        let won_242__ = rt::tasks::Winner::new();
        let won_242__ = &won_242__;
        rt::tasks::scope(|scope_242__| {
            let arm_242_0__ = scope_242__.fork(move || {
                won_242__.arm(0, || -> Result<_, std::convert::Infallible> {
                    let end_243__ = {
                        rt::tasks::fiber_sleep(100);
                        Ok(vec![7])
                    };
                    let _ = visits.fetch_add(1, rt::sync::Ordering::AcqRel);
                    end_243__
                })
            });
            let arm_242_1__ = scope_242__.fork(move || {
                won_242__.arm(1, || -> Result<_, std::convert::Infallible> {
                    let end_244__ = { Ok(vec![1, 2]) };
                    let _ = visits.fetch_add(10, rt::sync::Ordering::AcqRel);
                    end_244__
                })
            });
            let arm_242_2__ = scope_242__.fork(move || {
                won_242__.arm(2, || -> Result<_, std::convert::Infallible> {
                    let end_245__ = {
                        rt::tasks::fiber_sleep(200);
                        Ok(vec![3])
                    };
                    let _ = visits.fetch_add(100, rt::sync::Ordering::AcqRel);
                    end_245__
                })
            });
            won_242__.pick([arm_242_0__.join(), arm_242_1__.join(), arm_242_2__.join()])
        })
    })
}

#[test]
fn race_middle_wins_and_every_defer_runs_the_middle_arm_wins_and_all_three_cleanups_run() {
    rt::testing::check(|| {
        // Only a VM interleaving finishes the middle arm before both sleeping neighbours.
        if os::fibers_active() {
            {
                let _layer_248 = rt::tasks::deterministic();

                rt::tasks::scope(|scope_246__| {
                    for _ in 0..8u64 {
                        let visits = Atomic::<u64>::new(0);
                        let outcome = det_race_middle_run(&visits);
                        let cleaned = Atomic::into_inner(visits);
                        assert_eq!(cleaned, 111);
                        assert_eq!(outcome.len() as u64, 2);
                        assert!(outcome[0] == 1 && outcome[1] == 2);
                    }
                });
                Ok(())
            }
        } else {
            // Inline forks run the first arm to its end, and every arm's defer still runs.
            {
                let _layer_249 = rt::tasks::deterministic();

                let visits = Atomic::<u64>::new(0);
                let outcome = det_race_middle_run(&visits);
                let cleaned = Atomic::into_inner(visits);
                assert!(cleaned == 111 && outcome.len() == 1 && outcome[0] == 7);
                Ok(())
            }
        }
    });
}

/// A race opened from inside another race's arm: an inline nested race there is refused
/// unsupported:closure, but the same nesting through a helper runs nested.
pub(crate) fn det_race_inner() -> u64 {
    rt::sure({
        let won_250__ = rt::tasks::Winner::new();
        let won_250__ = &won_250__;
        rt::tasks::scope(|scope_250__| {
            let arm_250_0__ = scope_250__.fork(move || {
                won_250__.arm(0, || -> Result<_, std::convert::Infallible> { Ok(1) })
            });
            let arm_250_1__ = scope_250__.fork(move || {
                won_250__.arm(1, || -> Result<_, std::convert::Infallible> {
                    rt::tasks::fiber_sleep(1000000);
                    Ok(2)
                })
            });
            won_250__.pick([arm_250_0__.join(), arm_250_1__.join()])
        })
    })
}

#[test]
fn a_nested_race_decides_its_own_winner_and_the_outer_race_keeps_it() {
    rt::testing::check(|| {
        let _layer_254 = rt::tasks::deterministic();

        rt::tasks::scope(|scope_251__| {
            for _ in 0..8u64 {
                let winner: u64 = rt::sure({
                    let won_253__ = rt::tasks::Winner::new();
                    let won_253__ = &won_253__;
                    rt::tasks::scope(|scope_253__| {
                        let arm_253_0__ = scope_253__.fork(move || {
                            won_253__.arm(0, || -> Result<_, std::convert::Infallible> {
                                Ok(det_race_inner())
                            })
                        });
                        let arm_253_1__ = scope_253__.fork(move || {
                            won_253__.arm(1, || -> Result<_, std::convert::Infallible> {
                                rt::tasks::fiber_sleep(2000000);
                                Ok(9)
                            })
                        });
                        won_253__.pick([arm_253_0__.join(), arm_253_1__.join()])
                    })
                });
                assert_eq!(winner, 1);
            }
        });
        Ok(())
    });
}

#[test]
fn same_typed_competing_errors_the_first_failure_publishes_and_a_later_one_cannot_replace_it() {
    rt::testing::check(|| {
        let _layer_259 = rt::tasks::deterministic();

        rt::tasks::scope(|scope_255__| {
            for _ in 0..8u64 {
                let winner: u64 = match 'try_257: {
                    Ok(
                        match {
                            let won_258__ = rt::tasks::Winner::new();
                            let won_258__ = &won_258__;
                            rt::tasks::scope(|scope_258__| {
                                let arm_258_0__ = scope_258__.fork(move || {
                                    won_258__.arm(0, || -> Result<_, DetRaceProblem> {
                                        Ok(det_race_problem(11)?)
                                    })
                                });
                                let arm_258_1__ = scope_258__.fork(move || {
                                    won_258__.arm(1, || -> Result<_, DetRaceProblem> {
                                        rt::tasks::fiber_sleep(1000000);
                                        Ok(det_race_problem(22)?)
                                    })
                                });
                                won_258__.pick([arm_258_0__.join(), arm_258_1__.join()])
                            })
                        } {
                            Ok(v) => v,
                            Err(e) => break 'try_257 Err(e),
                        },
                    )
                } {
                    Ok(v) => v,
                    Err(DetRaceProblem { number }) => number,
                };
                assert_eq!(winner, 11);
            }
        });
        Ok(())
    });
}

#[test]
fn an_error_win_still_joins_the_loser_and_runs_its_cleanup_exactly_once() {
    rt::testing::check(|| {
        {
            let _layer_263 = rt::tasks::deterministic();

            let defers = Atomic::<u64>::new(0);
            // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
            let defers_at = unsafe { Word::of64(&defers) };
            let seen: u64 = match 'try_260: {
                Ok(
                    match {
                        let won_261__ = rt::tasks::Winner::new();
                        let won_261__ = &won_261__;
                        rt::tasks::scope(|scope_261__| {
                            let arm_261_0__ = scope_261__.fork(move || {
                                won_261__.arm(0, || -> Result<_, DetRaceProblem> {
                                    Ok(det_race_problem(7)?)
                                })
                            });
                            let arm_261_1__ = scope_261__.fork(move || {
                                won_261__.arm(1, || -> Result<_, DetRaceProblem> {
                                    let end_262__ = 'defer_262: {
                                        rt::tasks::fiber_sleep(1000000);
                                        let _loser: Vec<u64> = vec![5, 6];
                                        Ok(match det_race_problem(8) {
                                            Ok(v) => v,
                                            Err(e) => break 'defer_262 Err(e),
                                        })
                                    };
                                    let _ =
                                        defers_at.r64().fetch_add(10, rt::sync::Ordering::AcqRel);
                                    end_262__
                                })
                            });
                            won_261__.pick([arm_261_0__.join(), arm_261_1__.join()])
                        })
                    } {
                        Ok(v) => v,
                        Err(e) => break 'try_260 Err(e),
                    },
                )
            } {
                Ok(v) => v,
                Err(DetRaceProblem { number }) => number,
            };
            assert_eq!(seen, 7);
            assert_eq!(defers.load(rt::sync::Ordering::Acquire), 10);
            Ok(())
        }
    });
}

#[test]
fn scope_max_concurrency_linear_task_join_ok_join_result_err_cancel_and_defer() {
    rt::testing::check(|| {
        let _layer_266 = rt::tasks::deterministic();

        let exited = Atomic::<u64>::new(0);
        let sum = rt::tasks::scope_with(4, |scope_264__| {
            let end_265__ = {
                let t1 = scope_264__
                    .fork(move || -> Result<_, std::convert::Infallible> { Ok(20u64 + 22) });
                let t2 =
                    scope_264__.fork(move || -> Result<_, DetErrA> { Ok(may_fail_a(true, 9)?) });
                let t3 =
                    scope_264__.fork(move || -> Result<_, std::convert::Infallible> { Ok(999u64) });
                let v2: u64 = match t2.join() {
                    Ok(value) => value,
                    Err(error) => error.code,
                };
                t3.cancel();
                let v1 = rt::sure(t1.join());
                v1 + v2
            };
            let _ = exited.fetch_add(1, rt::sync::Ordering::AcqRel);
            end_265__
        });
        assert_eq!(sum, 51);
        assert_eq!(exited.load(rt::sync::Ordering::Acquire), 1);
        Ok(())
    });
}

/// Bumps the scope's live-children peak and yields at least once, holding its slot (bounded to
/// 64 yields) until `peak_at` reaches `want_peak` so capped-concurrency tests do not race the
/// scheduler's seed order.
pub(crate) fn det_bump(active_at: u64, peak_at: u64, want_peak: u64) {
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    let now = unsafe { Word::at(active_at) }
        .r64()
        .fetch_add(1, rt::sync::Ordering::AcqRel)
        + 1;
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if now
        > unsafe { Word::at(peak_at) }
            .r64()
            .load(rt::sync::Ordering::Acquire)
    {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(peak_at) }
            .r64()
            .store(now, rt::sync::Ordering::Release);
    }
    rt::tasks::fiber_yield();
    for _ in 0u64..64 {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        if unsafe { Word::at(peak_at) }
            .r64()
            .load(rt::sync::Ordering::Acquire)
            >= want_peak
        {
            break;
        }
        rt::tasks::fiber_yield();
    }
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(active_at) }.r64().store(
        unsafe { Word::at(active_at) }
            .r64()
            .load(rt::sync::Ordering::Acquire)
            - 1,
        rt::sync::Ordering::Release,
    );
}

#[test]
fn scope_max_concurrency_1_runs_one_child_at_a_time_queueing_the_rest() {
    rt::testing::check(|| {
        {
            let _layer_269 = rt::tasks::deterministic();

            let active = Atomic::<u64>::new(0);
            let peak = Atomic::<u64>::new(0);
            // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
            let active_at = unsafe { Word::of64(&active) };
            // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
            let peak_at = unsafe { Word::of64(&peak) };
            rt::tasks::scope_with(1, |scope_268__| {
                let t1 = scope_268__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        det_bump(active_at.addr(), peak_at.addr(), 1);
                        Ok(())
                    }
                });
                let t2 = scope_268__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        det_bump(active_at.addr(), peak_at.addr(), 1);
                        Ok(())
                    }
                });
                let t3 = scope_268__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        det_bump(active_at.addr(), peak_at.addr(), 1);
                        Ok(())
                    }
                });
                let _ = t1.join();
                let _ = t2.join();
                let _ = t3.join();
            });
            assert!(
                peak.load(rt::sync::Ordering::Acquire) == 1
                    && active.load(rt::sync::Ordering::Acquire) == 0
            );
            Ok(())
        }
    });
}

#[test]
fn cancelling_a_long_sleeping_task_via_task_cancel_does_not_wait_for_it() {
    rt::testing::check(|| {
        {
            let _layer_270 = rt::tasks::deterministic();

            let root_tok = CancelToken {
                cancel_addr: 0,
                parent_addr: 0,
            };
            let frame = rt::tasks::scope_enter(root_tok, None);
            let tok = rt::tasks::token(&frame);
            let done = Atomic::<u64>::new(0);
            // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
            let done_at = unsafe { Word::of64(&done) };
            let t = rt::tasks::fork(&frame, || {
                rt::tasks::fiber_sleep(3600000000000);
                done_at.r64().store(1, rt::sync::Ordering::Release);
            });
            assert!(!CancelToken::is_cancelled(tok));
            t.cancel();
            assert!(CancelToken::is_cancelled(tok) && !CancelToken::is_cancelled(root_tok));
            if os::fibers_active() {
                assert_eq!(done.load(rt::sync::Ordering::Acquire), 0);
            }
            rt::tasks::scope_exit(&frame);
            Ok(())
        }
    });
}

#[test]
fn canceltoken_parent_to_child_propagation() {
    rt::testing::check(|| {
        let _layer_271 = rt::tasks::deterministic();

        let root_tok = CancelToken {
            cancel_addr: 0,
            parent_addr: 0,
        };
        let parent = rt::tasks::scope_enter(root_tok, None);
        let ptok = rt::tasks::token(&parent);
        let child = rt::tasks::scope_enter(ptok, Some(2));
        let ctok = rt::tasks::token(&child);
        assert!(!CancelToken::is_cancelled(ptok) && !CancelToken::is_cancelled(ctok));
        CancelToken::cancel(ptok);
        assert!(CancelToken::is_cancelled(ptok) && CancelToken::is_cancelled(ctok));
        rt::tasks::scope_exit(&child);
        rt::tasks::scope_exit(&parent);
        Ok(())
    });
}

#[test]
fn cancelling_a_scope_reaches_every_scope_nested_below_it_three_levels_down() {
    rt::testing::check(|| {
        let _layer_272 = rt::tasks::deterministic();

        let root_tok = CancelToken {
            cancel_addr: 0,
            parent_addr: 0,
        };
        let outer = rt::tasks::scope_enter(root_tok, None);
        let otok = rt::tasks::token(&outer);
        let mid = rt::tasks::scope_enter(otok, None);
        let mtok = rt::tasks::token(&mid);
        let inner = rt::tasks::scope_enter(mtok, None);
        let itok = rt::tasks::token(&inner);
        let leaf = rt::tasks::scope_enter(itok, None);
        let ltok = rt::tasks::token(&leaf);
        assert!(!CancelToken::is_cancelled(ltok) && !CancelToken::is_cancelled(otok));
        CancelToken::cancel(mtok);
        assert!(!CancelToken::is_cancelled(otok));
        assert!(
            CancelToken::is_cancelled(mtok)
                && CancelToken::is_cancelled(itok)
                && CancelToken::is_cancelled(ltok)
        );
        CancelToken::cancel(otok);
        assert!(CancelToken::is_cancelled(otok));
        rt::tasks::scope_exit(&leaf);
        rt::tasks::scope_exit(&inner);
        rt::tasks::scope_exit(&mid);
        rt::tasks::scope_exit(&outer);
        Ok(())
    });
}

#[test]
fn contextual_keywords_scope_all_race_fork_remain_valid_identifiers() {
    rt::testing::check(|| {
        let scope: u64 = 1;
        let all: u64 = 2;
        let race: u64 = 3;
        let fork: u64 = 4;
        if all > 0 {
            assert_eq!(scope + all + race + fork, 10);
            Ok(())
        } else {
            assert!(false);
            Ok(())
        }
    });
}

/// One schedule of a fork that steps, yields through `std.tasks.Tasks.yield_now` and steps again, beside a
/// fork that steps once: the mutex word records the order (16 when the second ran in between).
pub(crate) fn det_yield_round(seed: u64) -> u64 {
    rt::tasks::fiber_seed(seed);
    {
        let _layer_274 = rt::tasks::deterministic();

        let order = Mutex::<u64>::new(0);
        rt::tasks::scope(|scope_273__| {
            let first = {
                let order = &order;
                scope_273__.fork(move || -> Result<_, std::convert::Infallible> {
                    let frame = det_scope_enter(
                        CancelToken {
                            cancel_addr: 0,
                            parent_addr: 0,
                        },
                        None,
                        seed,
                    );
                    rt::sure(order.with(|v| -> Result<_, std::convert::Infallible> {
                        *v = *v * 3 + 1;
                        Ok(())
                    }));
                    let _ = det_yield_rng(&frame);
                    rt::sure(order.with(|v| -> Result<_, std::convert::Infallible> {
                        *v = *v * 3 + 1;
                        Ok(())
                    }));
                    Ok(())
                })
            };
            let second = {
                let order = &order;
                scope_273__.fork(move || -> Result<_, std::convert::Infallible> {
                    {
                        rt::sure(order.with(|v| -> Result<_, std::convert::Infallible> {
                            *v = *v * 3 + 2;
                            Ok(())
                        }));
                        Ok(())
                    }
                })
            };
            let _ = first.join();
            let _ = second.join();
        });
        Mutex::<u64>::into_inner(order)
    }
}

/// `std.tasks.Tasks.Deterministic.yield_now` drew a schedule word and kept the CPU, so a fork's two steps
/// around it always ran back to back.
#[test]
fn tasks_deterministic_yield_now_lets_a_ready_sibling_run_between_two_steps_on_some_seed() {
    rt::testing::check(|| {
        if os::fibers_active() {
            let mut between = false;
            for seed in 1u64..65 {
                if det_yield_round(seed) == 16 {
                    between = true;
                }
            }
            assert!(between);
            Ok(())
        } else {
            assert_eq!(det_yield_round(1), 14);
            Ok(())
        }
    });
}

/// Six yielding children under a cap of four, each counted while it runs: the peak says the scope
/// really runs four at once, and six ran because each finishing child hands its slot on.
#[test]
fn scope_max_concurrency_4_runs_four_yielding_children_at_once_and_queues_the_rest() {
    rt::testing::check(|| {
        let want_peak = if os::fibers_active() { 4u64 } else { 1 };
        for seed in 1..9u64 {
            rt::tasks::fiber_seed(seed);
            let (peak, ran) = {
                let _layer_278 = rt::tasks::deterministic();

                let active = Atomic::<u64>::new(0);
                let peak = Atomic::<u64>::new(0);
                let ran = Atomic::<u64>::new(0);
                // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
                let active_at = unsafe { Word::of64(&active) };
                // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
                let peak_at = unsafe { Word::of64(&peak) };
                // SAFETY: the scope closes before its frame goes away, and with that nobody has the address any more.
                let ran_at = unsafe { Word::of64(&ran) };
                rt::tasks::scope_with(4, |scope_277__| {
                    let t1 = scope_277__.fork(move || -> Result<_, std::convert::Infallible> {
                        det_bump(active_at.addr(), peak_at.addr(), want_peak);
                        let _ = ran_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                        Ok(())
                    });
                    let t2 = scope_277__.fork(move || -> Result<_, std::convert::Infallible> {
                        det_bump(active_at.addr(), peak_at.addr(), want_peak);
                        let _ = ran_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                        Ok(())
                    });
                    let t3 = scope_277__.fork(move || -> Result<_, std::convert::Infallible> {
                        det_bump(active_at.addr(), peak_at.addr(), want_peak);
                        let _ = ran_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                        Ok(())
                    });
                    let t4 = scope_277__.fork(move || -> Result<_, std::convert::Infallible> {
                        det_bump(active_at.addr(), peak_at.addr(), want_peak);
                        let _ = ran_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                        Ok(())
                    });
                    let t5 = scope_277__.fork(move || -> Result<_, std::convert::Infallible> {
                        det_bump(active_at.addr(), peak_at.addr(), want_peak);
                        let _ = ran_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                        Ok(())
                    });
                    let t6 = scope_277__.fork(move || -> Result<_, std::convert::Infallible> {
                        det_bump(active_at.addr(), peak_at.addr(), want_peak);
                        let _ = ran_at.r64().fetch_add(1, rt::sync::Ordering::AcqRel);
                        Ok(())
                    });
                    let _ = t1.join();
                    let _ = t2.join();
                    let _ = t3.join();
                    let _ = t4.join();
                    let _ = t5.join();
                    let _ = t6.join();
                });
                (
                    peak.load(rt::sync::Ordering::Acquire),
                    ran.load(rt::sync::Ordering::Acquire),
                )
            };
            assert!(peak == want_peak && ran == 6);
        }
        Ok(())
    });
}

#[test]
fn offpooltasks_falls_back_cleanly_to_deterministic_fibers_under_the_bir_vm() {
    rt::testing::check(|| {
        let off__ = os::off_pool();
        let out: u64 = rt::tasks::scope(|scope_279__| {
            let a = scope_279__.fork(move || -> Result<_, std::convert::Infallible> { Ok(20u64) });
            let b = scope_279__.fork(move || -> Result<_, std::convert::Infallible> { Ok(22u64) });
            let va: u64 = match a.join() {
                Ok(value) => value,
                Err(..) => 0,
            };
            let vb: u64 = match b.join() {
                Ok(value) => value,
                Err(..) => 0,
            };
            va + vb
        });
        assert_eq!(out, 42);
        Ok(())
    });
}

#[derive(Debug)]
pub(crate) struct FcZstLin {}

#[derive(Debug)]
pub(crate) struct FcSmallLin {
    pub id: u64,
}

#[derive(Debug)]
pub(crate) struct FcWideLin {
    pub id: u64,
    pub tag: u64,
    pub label: Str,
}

#[derive(Debug)]
pub(crate) struct FcOwnedLin {
    pub id: u64,
    pub data: Vec<u8>,
    pub note: Str,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct FcPlainErr {
    pub code: u64,
}

#[derive(Debug)]
pub(crate) struct FcHeapErr {
    pub code: u64,
    pub msg: Str,
}

pub(crate) fn fc_take_zst(z: FcZstLin) -> u64 {
    let FcZstLin {} = z;
    1
}

pub(crate) fn fc_take_small(s: FcSmallLin) -> u64 {
    let FcSmallLin { id } = s;
    id
}

pub(crate) fn fc_take_wide(w: FcWideLin) -> u64 {
    let FcWideLin { id, tag, label } = w;
    if label == "fc-wide-linear-payload-past-inline-sso-boundary" {
        id * 100 + tag
    } else {
        0
    }
}

pub(crate) fn fc_take_owned(o: FcOwnedLin) -> u64 {
    let FcOwnedLin { id, data, note } = o;
    if !data.is_empty() && note == "fc-owned-linear-note-past-inline-sso-boundary" {
        id + data[0] as u64 + data[data.len() - 1] as u64
    } else {
        0
    }
}

pub(crate) fn fc_heap_str(tag: u64) -> Str {
    rt::text(&[&"fc-heap-string-payload-past-sso-boundary-", &tag, &"-end"])
}

pub(crate) fn fc_big_str() -> Str {
    let mut out = Str::new();
    let chunk = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let reps: u64 = if os::fibers_active() { 4 } else { 128 };
    for _i in 0u64..reps {
        out.push_str(chunk);
    }
    out
}

pub(crate) fn fc_big_vec() -> Vec<u8> {
    let n: u64 = if os::fibers_active() { 256 } else { 16384 };
    vec![0x5A; n as usize]
}

pub(crate) fn fc_mk_wide(id: u64) -> FcWideLin {
    FcWideLin {
        id,
        tag: 77,
        label: Str::lit("fc-wide-linear-payload-past-inline-sso-boundary"),
    }
}

pub(crate) fn fc_mk_owned(id: u64) -> FcOwnedLin {
    FcOwnedLin {
        id,
        data: fc_big_vec(),
        note: Str::lit("fc-owned-linear-note-past-inline-sso-boundary"),
    }
}

pub(crate) fn fc_mk_u64() -> u64 {
    91
}

pub(crate) fn fc_mk_unit() {}

pub(crate) fn fc_mk_zst() -> FcZstLin {
    FcZstLin {}
}

pub(crate) fn fc_mk_small() -> FcSmallLin {
    FcSmallLin { id: 55 }
}

pub(crate) fn fc_mk_wide_gen() -> FcWideLin {
    fc_mk_wide(6)
}

pub(crate) fn fc_mk_owned_gen() -> FcOwnedLin {
    fc_mk_owned(7)
}

pub(crate) fn fc_may_fail_u64(n: u64) -> Result<u64, FcPlainErr> {
    if n == 0 {
        return Err(FcPlainErr { code: 17 });
    }
    Ok(n + 3)
}

pub(crate) fn fc_may_fail_str(tag: u64, bad: bool) -> Result<Str, FcHeapErr> {
    if bad {
        return Err(FcHeapErr {
            code: tag + 100,
            msg: fc_heap_str(tag),
        });
    }
    Ok(fc_heap_str(tag))
}

pub(crate) fn fc_may_fail_small(ok: bool) -> Result<FcSmallLin, FcPlainErr> {
    if !ok {
        return Err(FcPlainErr { code: 23 });
    }
    Ok(FcSmallLin { id: 41 })
}

pub(crate) fn fc_may_fail_owned(ok: bool) -> Result<FcOwnedLin, FcHeapErr> {
    if !ok {
        return Err(FcHeapErr {
            code: 31,
            msg: fc_big_str(),
        });
    }
    Ok(fc_mk_owned(19))
}

pub(crate) fn fc_res_owned(ok: bool) -> Result<FcOwnedLin, FcHeapErr> {
    if ok {
        Ok(fc_mk_owned(19))
    } else {
        Err(FcHeapErr {
            code: 31,
            msg: fc_big_str(),
        })
    }
}

pub(crate) fn fc_res_big_str(ok: bool) -> Result<Str, FcHeapErr> {
    if ok {
        Ok(fc_big_str())
    } else {
        Err(FcHeapErr {
            code: 37,
            msg: fc_big_str(),
        })
    }
}

pub(crate) fn fc_res_big_vec(ok: bool) -> Result<Vec<u8>, FcHeapErr> {
    if ok {
        Ok(fc_big_vec())
    } else {
        Err(FcHeapErr {
            code: 43,
            msg: fc_big_str(),
        })
    }
}

pub(crate) fn fc_fork_join_ok<T: Send>(make: impl FnOnce() -> T + Send) -> T {
    rt::tasks::scope(|scope_281__| {
        let t = scope_281__.fork(move || -> Result<_, std::convert::Infallible> { Ok(make()) });
        rt::sure(t.join())
    })
}

pub(crate) fn fc_fork_join_fail<T: Send>(
    ok: bool,
    make: impl FnOnce(bool) -> Result<T, FcHeapErr> + Send,
) -> Result<T, FcHeapErr> {
    rt::tasks::scope(|scope_282__| {
        let t = scope_282__.fork(move || -> Result<_, FcHeapErr> {
            match make(ok) {
                Ok(v) => Ok(v),
                Err(e) => Err(e),
            }
        });
        t.join()
    })
}

/// Generic `?Discard` fork whose handle is passed to `consume`, forcing the `BoxDrop.DropAt`
/// (`cell_drop_at` / `TaskBoxDrop`) path even when instantiated with discardable heap types.
pub(crate) fn fc_fork_cb<T: Send>(
    delay_ns: u64,
    make: impl FnOnce() -> T + Send,
    consume: impl FnOnce(rt::tasks::Task<'_, Result<T, std::convert::Infallible>>),
) {
    rt::tasks::scope(|scope_283__| {
        let t = scope_283__.fork(move || -> Result<_, std::convert::Infallible> {
            if delay_ns != 0 {
                rt::tasks::fiber_sleep(delay_ns);
            }
            Ok(make())
        });
        consume(t);
    });
}

pub(crate) fn fc_fork_fail_cb<T: Send>(
    delay_ns: u64,
    ok: bool,
    make: impl FnOnce(bool) -> Result<T, FcHeapErr> + Send,
    consume: impl FnOnce(rt::tasks::Task<'_, Result<T, FcHeapErr>>),
) {
    rt::tasks::scope(|scope_284__| {
        let t = scope_284__.fork(move || -> Result<_, FcHeapErr> {
            if delay_ns != 0 {
                rt::tasks::fiber_sleep(delay_ns);
            }
            match make(ok) {
                Ok(v) => Ok(v),
                Err(e) => Err(e),
            }
        });
        consume(t);
    });
}

/// Handshake barrier for `cancel-first` fork tests: holds an off-thread worker until the parent
/// cancels its task, records a release-wait timeout, and skips waiting only on inline scheduler
/// fallback (`task_tid() == parent_tid`).
#[derive(Debug)]
pub(crate) struct CancelGate {
    pub(crate) parent_tid: u64,
    pub(crate) started: WaitFlag,
    pub(crate) release: WaitFlag,
    pub(crate) ran_inline: Atomic<u64>,
    pub(crate) release_ok: Atomic<u64>,
}

impl CancelGate {
    pub(crate) fn new() -> CancelGate {
        CancelGate {
            parent_tid: os::pool_tid(),
            started: WaitFlag::new(),
            release: WaitFlag::new(),
            ran_inline: Atomic::new(0),
            release_ok: Atomic::new(1),
        }
    }
}

pub(crate) fn fc_join_plain() {
    // Plain values.
    let plain_ok = rt::tasks::scope(|scope_285__| {
        let tu = scope_285__.fork(move || -> Result<_, std::convert::Infallible> { Ok(42u64) });
        let tv = scope_285__.fork(move || -> Result<_, std::convert::Infallible> { Ok(()) });
        let tb = scope_285__.fork(move || -> Result<_, std::convert::Infallible> { Ok(true) });
        let tp =
            scope_285__.fork(move || -> Result<_, std::convert::Infallible> { Ok((7u64, false)) });
        let vu = rt::sure(tu.join());
        rt::sure(tv.join());
        let vb = rt::sure(tb.join());
        let (a, b) = rt::sure(tp.join());
        vu == 42 && vb && a == 7 && !b
    });
    assert!(plain_ok);
}

pub(crate) fn fc_join_owned() {
    // Owned heap values, Option, and Result.
    let owned_ok = rt::tasks::scope(|scope_286__| {
        let ts =
            scope_286__.fork(move || -> Result<_, std::convert::Infallible> { Ok(fc_heap_str(1)) });
        let tvec =
            scope_286__.fork(move || -> Result<_, std::convert::Infallible> { Ok(fc_big_vec()) });
        let to_some = scope_286__
            .fork(move || -> Result<_, std::convert::Infallible> { Ok(Some(fc_heap_str(2))) });
        let to_none =
            scope_286__.fork(move || -> Result<_, std::convert::Infallible> { Ok(None::<Str>) });
        let tr_ok = scope_286__.fork(move || -> Result<_, std::convert::Infallible> {
            Ok(Ok::<_, FcHeapErr>(fc_big_vec()))
        });
        let tr_err = scope_286__.fork(move || -> Result<_, std::convert::Infallible> {
            Ok(Err::<Vec<u8>, _>(FcHeapErr {
                code: 9,
                msg: fc_heap_str(3),
            }))
        });
        let ok1 = rt::sure(ts.join()) == fc_heap_str(1);
        let v = rt::sure(tvec.join());
        let ok2 = !v.is_empty() && v[0] == 0x5A;
        let ok3 = match rt::sure(to_some.join()) {
            Some(s) => s == fc_heap_str(2),
            None => false,
        };
        let ok4 = matches!(rt::sure(to_none.join()), None);
        let ok5 = match rt::sure(tr_ok.join()) {
            Ok(xs) => !xs.is_empty(),
            Err(_) => false,
        };
        let ok6 = match rt::sure(tr_err.join()) {
            Err(e) => e.code == 9 && e.msg == fc_heap_str(3),
            Ok(_) => false,
        };
        ok1 && ok2 && ok3 && ok4 && ok5 && ok6
    });
    assert!(owned_ok);
}

pub(crate) fn fc_join_linear() {
    // Linear values (ZST, small, wide, owned heap fields, Option, Result).
    let lin_ok = rt::tasks::scope(|scope_287__| {
        let tz =
            scope_287__.fork(move || -> Result<_, std::convert::Infallible> { Ok(FcZstLin {}) });
        let ts = scope_287__
            .fork(move || -> Result<_, std::convert::Infallible> { Ok(FcSmallLin { id: 12 }) });
        let tw =
            scope_287__.fork(move || -> Result<_, std::convert::Infallible> { Ok(fc_mk_wide(5)) });
        let to =
            scope_287__.fork(move || -> Result<_, std::convert::Infallible> { Ok(fc_mk_owned(8)) });
        let opt_s = scope_287__.fork(move || -> Result<_, std::convert::Infallible> {
            Ok(Some(FcSmallLin { id: 33 }))
        });
        let opt_n = scope_287__
            .fork(move || -> Result<_, std::convert::Infallible> { Ok(None::<FcSmallLin>) });
        let res_o = scope_287__.fork(move || -> Result<_, std::convert::Infallible> {
            Ok(Ok::<_, FcHeapErr>(fc_mk_owned(4)))
        });
        let res_e = scope_287__.fork(move || -> Result<_, std::convert::Infallible> {
            Ok(Err::<FcOwnedLin, _>(FcHeapErr {
                code: 5,
                msg: fc_heap_str(5),
            }))
        });
        let ok1 = fc_take_zst(rt::sure(tz.join())) == 1;
        let ok2 = fc_take_small(rt::sure(ts.join())) == 12;
        let ok3 = fc_take_wide(rt::sure(tw.join())) == 577;
        let ok4 = fc_take_owned(rt::sure(to.join())) == 8 + 0x5A * 2;
        let ok5 = match rt::sure(opt_s.join()) {
            Some(x) => fc_take_small(x) == 33,
            None => false,
        };
        let ok6 = match rt::sure(opt_n.join()) {
            None => true,
            Some(x) => {
                let _ = fc_take_small(x);
                false
            }
        };
        let ok7 = match rt::sure(res_o.join()) {
            Ok(x) => fc_take_owned(x) == 4 + 0x5A * 2,
            Err(_) => false,
        };
        let ok8 = match rt::sure(res_e.join()) {
            Err(e) => e.code == 5 && e.msg == fc_heap_str(5),
            Ok(x) => {
                let _ = fc_take_owned(x);
                false
            }
        };
        ok1 && ok2 && ok3 && ok4 && ok5 && ok6 && ok7 && ok8
    });
    assert!(lin_ok);
}

pub(crate) fn fc_join_failing() {
    // Failing forks (plain, owned, linear) on both Ok and Err, including `?` propagation.
    let fail_ok = rt::tasks::scope(|scope_288__| {
        let p_ok = scope_288__.fork(move || -> Result<_, FcPlainErr> { Ok(fc_may_fail_u64(10)?) });
        let p_err = scope_288__.fork(move || -> Result<_, FcPlainErr> { Ok(fc_may_fail_u64(0)?) });
        let s_ok =
            scope_288__.fork(move || -> Result<_, FcHeapErr> { Ok(fc_may_fail_str(11, false)?) });
        let s_err =
            scope_288__.fork(move || -> Result<_, FcHeapErr> { Ok(fc_may_fail_str(12, true)?) });
        let l_ok =
            scope_288__.fork(move || -> Result<_, FcPlainErr> { Ok(fc_may_fail_small(true)?) });
        let l_err =
            scope_288__.fork(move || -> Result<_, FcPlainErr> { Ok(fc_may_fail_small(false)?) });
        let o_ok =
            scope_288__.fork(move || -> Result<_, FcHeapErr> { Ok(fc_may_fail_owned(true)?) });
        let o_err =
            scope_288__.fork(move || -> Result<_, FcHeapErr> { Ok(fc_may_fail_owned(false)?) });
        let ok1 = match p_ok.join() {
            Ok(v) => v == 13,
            Err(_) => false,
        };
        let ok2 = (match 'try_291: {
            let _ = match p_err.join() {
                Ok(v) => v,
                Err(e) => break 'try_291 Err(e),
            };
            Ok(0u64)
        } {
            Ok(v) => v,
            Err(FcPlainErr { code }) => code + 1000,
        }) == 1017;
        let ok3 = match s_ok.join() {
            Ok(v) => v == fc_heap_str(11),
            Err(_) => false,
        };
        let ok4 = match s_err.join() {
            Err(e) => e.code == 112 && e.msg == fc_heap_str(12),
            Ok(_) => false,
        };
        let ok5 = match l_ok.join() {
            Ok(x) => fc_take_small(x) == 41,
            Err(_) => false,
        };
        let ok6 = match l_err.join() {
            Err(e) => e.code == 23,
            Ok(x) => {
                let _ = fc_take_small(x);
                false
            }
        };
        let ok7 = match o_ok.join() {
            Ok(x) => fc_take_owned(x) == 19 + 0x5A * 2,
            Err(_) => false,
        };
        let ok8 = match o_err.join() {
            Err(e) => e.code == 31 && !e.msg.is_empty(),
            Ok(x) => {
                let _ = fc_take_owned(x);
                false
            }
        };
        ok1 && ok2 && ok3 && ok4 && ok5 && ok6 && ok7 && ok8
    });
    assert!(fail_ok);
}

pub(crate) fn fc_join_generic() {
    // Generic `?Discard` joins (plain, owned, linear, failing).
    assert_eq!(fc_fork_join_ok::<u64>(fc_mk_u64), 91);
    fc_fork_join_ok::<()>(fc_mk_unit);
    assert!(!fc_fork_join_ok::<Str>(fc_big_str).is_empty());
    assert!(!fc_fork_join_ok::<Vec<u8>>(fc_big_vec).is_empty());
    assert_eq!(fc_take_zst(fc_fork_join_ok::<FcZstLin>(fc_mk_zst)), 1);
    assert_eq!(
        fc_take_small(fc_fork_join_ok::<FcSmallLin>(fc_mk_small)),
        55
    );
    assert_eq!(
        fc_take_wide(fc_fork_join_ok::<FcWideLin>(fc_mk_wide_gen)),
        677
    );
    assert_eq!(
        fc_take_owned(fc_fork_join_ok::<FcOwnedLin>(fc_mk_owned_gen)),
        7 + 0x5A * 2
    );
    assert!(
        (match fc_fork_join_fail::<FcOwnedLin>(true, fc_res_owned) {
            Ok(x) => fc_take_owned(x) == 19 + 0x5A * 2,
            Err(_) => false,
        })
    );
    assert!(
        (match fc_fork_join_fail::<FcOwnedLin>(false, fc_res_owned) {
            Err(e) => e.code == 31 && !e.msg.is_empty(),
            Ok(x) => {
                let _ = fc_take_owned(x);
                false
            }
        })
    );
}

pub(crate) fn fc_join_loops() {
    // Repeated loop forks + max_concurrency caps (exercises publish/restore per iteration).
    let want: u64 = 8 * (0x5A * 2) + 28 + 60;
    let mut s1: u64 = 0;
    let mut s2: u64 = 0;
    let mut s4: u64 = 0;
    for i in 0u64..8 {
        s1 += rt::tasks::scope_with(1, |scope_293__| {
            let a = scope_293__
                .fork(move || -> Result<_, std::convert::Infallible> { Ok(fc_mk_owned(i)) });
            let b = scope_293__
                .fork(move || -> Result<_, std::convert::Infallible> { Ok(fc_heap_str(i)) });
            let c =
                scope_293__.fork(move || -> Result<_, FcPlainErr> { Ok(fc_may_fail_u64(i + 1)?) });
            let _ = rt::sure(b.join());
            let cv = match c.join() {
                Ok(v) => v,
                Err(_) => 0,
            };
            fc_take_owned(rt::sure(a.join())) + cv
        });
        s2 += rt::tasks::scope_with(2, |scope_294__| {
            let a = scope_294__
                .fork(move || -> Result<_, std::convert::Infallible> { Ok(fc_mk_owned(i)) });
            let b = scope_294__
                .fork(move || -> Result<_, std::convert::Infallible> { Ok(fc_heap_str(i)) });
            let c =
                scope_294__.fork(move || -> Result<_, FcPlainErr> { Ok(fc_may_fail_u64(i + 1)?) });
            let _ = rt::sure(b.join());
            let cv = match c.join() {
                Ok(v) => v,
                Err(_) => 0,
            };
            fc_take_owned(rt::sure(a.join())) + cv
        });
        s4 += rt::tasks::scope_with(4, |scope_295__| {
            let a = scope_295__
                .fork(move || -> Result<_, std::convert::Infallible> { Ok(fc_mk_owned(i)) });
            let b = scope_295__
                .fork(move || -> Result<_, std::convert::Infallible> { Ok(fc_heap_str(i)) });
            let c =
                scope_295__.fork(move || -> Result<_, FcPlainErr> { Ok(fc_may_fail_u64(i + 1)?) });
            let _ = rt::sure(b.join());
            let cv = match c.join() {
                Ok(v) => v,
                Err(_) => 0,
            };
            fc_take_owned(rt::sure(a.join())) + cv
        });
    }
    assert!(s1 == want && s2 == want && s4 == want);
}

pub(crate) fn fc_run_join_matrix() {
    fc_join_plain();
    fc_join_owned();
    fc_join_linear();
    fc_join_failing();
    fc_join_generic();
    fc_join_loops();
}

pub(crate) fn fc_run_det_cancel_matrix() {
    let delays: [u64; 2] = [0, 3_600_000_000_000];
    for seed in 1u64..9 {
        rt::tasks::fiber_seed(seed);
        {
            let _layer_299 = rt::tasks::deterministic();

            rt::tasks::scope_with(4, |scope_297__| {
                let c_u64 =
                    scope_297__.fork(move || -> Result<_, std::convert::Infallible> { Ok(7u64) });
                let c_unit =
                    scope_297__.fork(move || -> Result<_, std::convert::Infallible> { Ok(()) });
                let c_str_done = scope_297__
                    .fork(move || -> Result<_, std::convert::Infallible> { Ok(fc_heap_str(seed)) });
                let c_vec_done = scope_297__
                    .fork(move || -> Result<_, std::convert::Infallible> { Ok(fc_big_vec()) });
                let c_ok_done = scope_297__
                    .fork(move || -> Result<_, FcHeapErr> { Ok(fc_may_fail_str(seed, false)?) });
                let c_err_done = scope_297__.fork(move || -> Result<_, FcHeapErr> {
                    Ok(fc_may_fail_str(seed + 100, true)?)
                });
                let c_str_run = scope_297__.fork(move || -> Result<_, std::convert::Infallible> {
                    rt::tasks::fiber_sleep(3_600_000_000_000);
                    Ok(fc_heap_str(seed + 200))
                });
                let c_err_run = scope_297__.fork(move || -> Result<_, FcHeapErr> {
                    rt::tasks::fiber_sleep(7_200_000_000_000);
                    Ok(fc_may_fail_str(seed + 300, true)?)
                });
                let keep_lin = scope_297__
                    .fork(move || -> Result<_, std::convert::Infallible> { Ok(fc_mk_owned(seed)) });
                let keep_ok = scope_297__.fork(move || -> Result<_, FcHeapErr> {
                    Ok(fc_may_fail_str(seed + 400, false)?)
                });
                c_u64.cancel();
                c_unit.cancel();
                c_str_done.cancel();
                c_vec_done.cancel();
                c_ok_done.cancel();
                c_err_done.cancel();
                c_str_run.cancel();
                c_err_run.cancel();
                let ok_lin = fc_take_owned(rt::sure(keep_lin.join())) == seed + 0x5A * 2;
                let ok_str = match keep_ok.join() {
                    Ok(s) => s == fc_heap_str(seed + 400),
                    Err(_) => false,
                };
                assert!(ok_lin && ok_str);
            });
            for &d in delays.iter() {
                fc_fork_cb::<u64>(d, fc_mk_u64, |t| t.cancel());
                fc_fork_cb::<()>(d, fc_mk_unit, |t| t.cancel());
                fc_fork_cb::<Str>(d, fc_big_str, |t| t.cancel());
                fc_fork_cb::<Vec<u8>>(d, fc_big_vec, |t| t.cancel());
                fc_fork_fail_cb::<Str>(d, true, fc_res_big_str, |t| t.cancel());
                fc_fork_fail_cb::<Str>(d, false, fc_res_big_str, |t| t.cancel());
                fc_fork_fail_cb::<Vec<u8>>(d, false, fc_res_big_vec, |t| t.cancel());
            }
        }
    }
}

#[test]
fn fork_cleanup_det_join_matrix_for_plain_owned_linear_generic_and_failing_results() {
    rt::testing::check(|| {
        let _layer_300 = rt::tasks::deterministic();

        fc_run_join_matrix();
        Ok(())
    });
}

/// On the BIR VM, `std.tasks.fiber_sleep` exercises sleeping/running-fork cancellation; natively
/// `std.tasks.Tasks.Deterministic` runs inline (`std.tasks.fiber_sleep` is a no-op), and concurrent running-fork
/// cancellation is covered by the `std.tasks.PoolTasks`/`OffPoolTasks` cancel-first test below.
#[test]
fn fork_cleanup_det_cancel_finished_and_vm_sleeping_forks_across_plain_owned_generic_and_failing_results()
 {
    rt::testing::check(|| {
        fc_run_det_cancel_matrix();
        Ok(())
    });
}

/// Heap-allocated string (> 32 bytes) so drops and `BLOOD_RT_SCRUB=1` exercise real heap memory.
pub(crate) fn comb_word(tag: &str, i: u64) -> Str {
    rt::text(&[&"combinator-heap-payload-value-", &tag, &"-index-", &i])
}

pub(crate) fn run_workers_check_counts() -> bool {
    let calls = Atomic::<u64>::new(0);
    let empty: Vec<Str> = rt::tasks::run_workers::<Str>(0, |i| {
        let _ = calls.fetch_add(1, rt::sync::Ordering::AcqRel);
        comb_word("rw0", i)
    });
    let one_tid = Atomic::<u64>::new(0);
    let caller = os::pool_tid();
    let one: Vec<Str> = rt::tasks::run_workers::<Str>(1, |i| {
        let _ = calls.fetch_add(1, rt::sync::Ordering::AcqRel);
        one_tid.store(os::pool_tid() + 1, rt::sync::Ordering::Release);
        comb_word("rw1", i)
    });
    let got_calls = Atomic::<u64>::into_inner(calls);
    let got_one_tid = Atomic::<u64>::into_inner(one_tid);
    let mut ok = empty.is_empty()
        && got_calls == 1
        && one.len() == 1
        && one[0] == comb_word("rw1", 0)
        && got_one_tid == caller + 1;
    let counts: [u64; 4] = [2, 4, 64, 65];
    for k in 0u64..4 {
        let n = counts[k as usize];
        let tid0 = Atomic::<u64>::new(0);
        let out: Vec<Str> = rt::tasks::run_workers::<Str>(n, |i| {
            if i == 0 {
                tid0.store(os::pool_tid() + 1, rt::sync::Ordering::Release);
            }
            comb_word("rwn", i)
        });
        let got_tid0 = Atomic::<u64>::into_inner(tid0);
        if out.len() as u64 != n || got_tid0 != caller + 1 {
            ok = false;
        }
        for i in 0u64..out.len() as u64 {
            if out[i as usize] != comb_word("rwn", i) {
                ok = false;
            }
        }
    }
    let units: Vec<()> = rt::tasks::run_workers::<()>(4, |_i| {});
    if units.len() != 4 {
        ok = false;
    }
    ok
}

#[test]
fn run_workers_handles_0_1_4_64_and_65_workers_with_index_order_and_worker_0_inline() {
    rt::testing::check(|| {
        let det = {
            let _layer_303 = rt::tasks::deterministic();

            run_workers_check_counts()
        };
        let pool = {
            let off__ = os::on_pool();
            run_workers_check_counts()
        };
        assert!(det && pool);
        Ok(())
    });
}

#[test]
fn run_workers_implicitly_captures_shareable_ambient_services_libc_fs_stdio() {
    rt::testing::check(|| {
        let _layer_305 = rt::sys::SystemFs::provide();
        let _layer_306 = rt::sys::SystemStdio::provide();

        let off__ = os::on_pool();
        let outs: Vec<(u64, bool, bool)> = rt::tasks::run_workers::<(u64, bool, bool)>(4, |wi| {
            let cpus = rt::os::cpu_count();
            let has_root = rt::sys::fs::exists("/").is_ok();
            let _ = rt::sys::stdio::is_tty(1);
            (wi + (if cpus > 0 { 10 } else { 0 }), cpus > 0, has_root)
        });
        assert_eq!(outs.len() as u64, 4);
        for i in 0u64..4 {
            assert!(outs[i as usize].0 == i + 10 && outs[i as usize].1 && outs[i as usize].2);
        }
        Ok(())
    });
}

pub(crate) fn raise_timeout() -> Result<u64, rt::tasks::Timeout> {
    Err(rt::tasks::Timeout {})
}

#[test]
fn timeout_is_zero_sized_copy_with_eq_and_show_and_raises_catches() {
    rt::testing::check(|| {
        let t1 = rt::tasks::Timeout {};
        let t2 = t1;
        assert_eq!(
            std::mem::size_of::<rt::tasks::Timeout>() as u64,
            std::mem::size_of::<()>() as u64
        );
        assert!(t1 == t2);
        assert!(rt::shown_text(&t1).contains("Timeout"));
        let caught = match 'try_307: {
            let _ = match raise_timeout() {
                Ok(v) => v,
                Err(e) => break 'try_307 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(rt::tasks::Timeout {}) => true,
        };
        assert!(caught);
        Ok(())
    });
}
