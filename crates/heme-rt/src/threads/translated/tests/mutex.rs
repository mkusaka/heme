use crate::threads::translated::os;
use crate::threads::translated::tests::shim::{rt, *};
use crate::threads::translated::*;

/// `k` threads, or the pool's width when it has fewer: every job of a wave this wide runs at once.
pub(crate) fn mutex_pool_n(k: u64) -> u64 {
    let w = rt::tasks::width();
    if w < k { w } else { k }
}

pub(crate) fn black_box_u64(x: u64) -> u64 {
    std::hint::black_box(x)
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MutexBoom {
    pub code: u64,
}

pub(crate) fn fail_after_bump(v: &mut u64, should_fail: bool) -> Result<u64, MutexBoom> {
    *v = *v + 7;
    if should_fail {
        return Err(MutexBoom { code: *v });
    }
    Ok(*v)
}

pub(crate) fn check_nested_owner(m: &Mutex<u64>) -> bool {
    m.is_held_by_current_task()
        && !mutex_try_lock_at(&mutex_state_addr::<u64>(m), &mutex_owner_addr::<u64>(m))
}

pub(crate) fn transfer_mutex<T: Portable>(m: Mutex<T>) -> Mutex<T> {
    m
}

#[test]
fn mutex_u64_with_try_with_move_while_unlocked_owner_tid_tracking_and_into_inner_pure_vm() {
    rt::testing::check(|| {
        let m = Mutex::<u64>::new(10);
        assert!(!m.is_locked() && !m.is_held_by_current_task());
        let (got, held_inside) = rt::sure(m.with(|v| -> Result<_, std::convert::Infallible> {
            let ok = m.is_locked() && m.is_held_by_current_task() && check_nested_owner(&m);
            *v = *v + 32;
            Ok((*v, ok))
        }));
        assert!(held_inside && got == 42 && !m.is_locked() && !m.is_held_by_current_task());
        let moved = transfer_mutex::<u64>(m);
        assert!(
            rt::sure(moved.try_with(|v| -> Result<_, std::convert::Infallible> {
                *v = *v * 2;
                Ok(*v)
            })) == Some(84)
        );
        assert!(!moved.is_locked());
        assert_eq!(Mutex::<u64>::into_inner(moved), 84);
        Ok(())
    });
}

#[test]
fn mutex_u64_with_unlocks_unconditionally_on_normal_and_failing_paths_pure_vm() {
    rt::testing::check(|| {
        let m = Mutex::<u64>::new(100);
        let ok_res =
            rt::sure(m.with(|v| -> Result<_, std::convert::Infallible> {
                Ok(fail_after_bump(v, false))
            }));
        assert!(ok_res.is_ok() && !m.is_locked() && !m.is_held_by_current_task());
        let err_res = rt::sure(
            m.with(|v| -> Result<_, std::convert::Infallible> { Ok(fail_after_bump(v, true)) }),
        );
        assert!(err_res.is_err() && !m.is_locked() && !m.is_held_by_current_task());
        let after = rt::sure(m.with(|v| -> Result<_, std::convert::Infallible> {
            *v = *v + 1;
            Ok(*v)
        }));
        assert!(after == 115 && !m.is_locked());
        assert_eq!(Mutex::<u64>::into_inner(m), 115);
        Ok(())
    });
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CounterJob {
    pub ready_a: u64,
    pub need: u32,
    pub iters: u64,
}

pub(crate) fn counter_worker(m: &Mutex<u64>, job: CounterJob) -> u64 {
    let _ = t::word::<u32>(job.ready_a).fetch_add(1, rt::sync::Ordering::AcqRel);
    loop {
        if t::word::<u32>(job.ready_a).load(rt::sync::Ordering::Acquire) >= job.need {
            break;
        }
        continue;
    }
    for _i in 0u64..job.iters {
        rt::sure(m.with(|v| -> Result<_, std::convert::Infallible> {
            *v += 1;
            Ok(())
        }));
    }
    job.iters
}

#[test]
fn mutex_u64_8_thread_native_contention_counter_has_zero_lost_increments() {
    rt::testing::check(|| {
        let m = Mutex::<u64>::new(0);
        let ready = Atomic::<u32>::new(0);
        let n = mutex_pool_n(8);
        let iters: u64 = 2000;
        let jobs: Vec<CounterJob> = vec![
            CounterJob {
                ready_a: os::address(&ready),
                need: n as u32,
                iters
            };
            n as usize
        ];
        let outs: Vec<u64> = rt::tasks::par_map(&jobs, |&job| counter_worker(&m, job));
        assert_eq!(outs.len() as u64, n);
        assert!(!m.is_locked() && !m.is_held_by_current_task());
        assert_eq!(Atomic::into_inner(ready), n as u32);
        assert_eq!(Mutex::<u64>::into_inner(m), n * iters);
        Ok(())
    });
}

pub(crate) fn push_under_mutex_no_cow(m: &Mutex<Vec<u64>>, count: u64, expected_hdr: u64) -> u64 {
    let mut same_ptr_hits: u64 = 0;
    for i in 0u64..count {
        let _ = rt::sure(
            m.with(|v: &mut Vec<u64>| -> Result<_, std::convert::Infallible> {
                v.push(i);
                Ok(v.len() as u64)
            }),
        );
        if t::word::<u64>(mutex_value_addr::<Vec<u64>>(m).addr()).load(rt::sync::Ordering::Relaxed)
            == expected_hdr
        {
            same_ptr_hits = same_ptr_hits + 1;
        }
    }
    same_ptr_hits
}

#[test]
fn mutex_vec_u64_with_keeps_the_exact_same_backing_buffer_pointer_across_pushes_0_cow_clones_0_leaks()
 {
    rt::testing::check(|| {
        let mut v: Vec<u64> = Vec::new();
        buf_reserve(&mut v, 128);
        v.push(999);
        let m = Mutex::<Vec<u64>>::new(v);
        let hdr_before = t::word::<u64>(mutex_value_addr::<Vec<u64>>(&m).addr())
            .load(rt::sync::Ordering::Relaxed);
        let allocs_before = heap_allocs();
        let hits = push_under_mutex_no_cow(&m, 64, hdr_before);
        let allocs_after = heap_allocs();
        let hdr_after = t::word::<u64>(mutex_value_addr::<Vec<u64>>(&m).addr())
            .load(rt::sync::Ordering::Relaxed);
        assert!(hits == 64 && hdr_after == hdr_before && allocs_after == allocs_before);
        let out = Mutex::<Vec<u64>>::into_inner(m);
        assert!(out.len() == 65 && out[0] == 999 && out[64] == 63);
        Ok(())
    });
}

pub(crate) fn deep_stack_reentry_check(m: &Mutex<u64>, depth: u64) -> bool {
    let pad: [u64; 512] = [depth; 512];
    let touch = black_box_u64(pad[0] + pad[511]);
    if depth == 0 {
        touch == 0
            && m.is_held_by_current_task()
            && !mutex_try_lock_at(&mutex_state_addr::<u64>(m), &mutex_owner_addr::<u64>(m))
    } else {
        touch > 0 && deep_stack_reentry_check(m, depth - 1)
    }
}

#[test]
fn mutex_tls_owner_tid_stays_identical_across_32_kib_stack_recursion_depth_for_deterministic_re_entry_trap()
 {
    rt::testing::check(|| {
        let _ = heap_allocs();
        let m = Mutex::<u64>::new(7);
        let held_deep = rt::sure(m.with(|v| -> Result<_, std::convert::Infallible> {
            *v = *v + 1;
            Ok(deep_stack_reentry_check(&m, 12))
        }));
        assert!(held_deep && !m.is_locked() && !m.is_held_by_current_task());
        assert_eq!(Mutex::<u64>::into_inner(m), 8);
        Ok(())
    });
}

pub(crate) fn mutex_push_and_fail(m: &Mutex<Vec<u64>>, item: u64) -> Result<u64, MutexBoom> {
    let sa = mutex_state_addr::<Vec<u64>>(m);
    let oa = mutex_owner_addr::<Vec<u64>>(m);
    let va = mutex_value_addr::<Vec<u64>>(m).addr();
    mutex_lock_at(&sa, &oa);
    let end_4__ = 'defer_4: {
        let val = t::lent::<Vec<u64>>(va);
        val.push(item);
        break 'defer_4 Err(MutexBoom {
            code: val.len() as u64,
        });
    };
    mutex_unlock_at(&sa, &oa);
    end_4__
}

#[test]
fn mutex_defer_write_back_preserves_heap_owned_vec_across_direct_failure_and_try_with() {
    rt::testing::check(|| {
        let m: Mutex<Vec<u64>> = Mutex::<Vec<u64>>::new(vec![10, 20]);
        let code: u64 = match mutex_push_and_fail(&m, 30) {
            Ok(v) => v,
            Err(MutexBoom { code }) => code,
        };
        assert!(code == 3 && !m.is_locked() && !m.is_held_by_current_task());
        let got = rt::sure(m.try_with(
            |xs: &mut Vec<u64>| -> Result<_, std::convert::Infallible> {
                xs.push(40);
                Ok(xs.len() as u64)
            },
        ));
        assert!(got == Some(4) && !m.is_locked());
        let out = Mutex::<Vec<u64>>::into_inner(m);
        assert!(out.len() == 4 && out[0] == 10 && out[2] == 30 && out[3] == 40);
        Ok(())
    });
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MutexAltErr {
    pub tag: u8,
}

pub(crate) fn mutex_early_return_helper(m: &Mutex<Vec<u8>>) -> u64 {
    rt::sure(
        m.with(|xs: &mut Vec<u8>| -> Result<_, std::convert::Infallible> {
            xs.push(42);
            Ok(xs.len() as u64)
        }),
    )
}

/// Pushes one byte under the lock and then fails, with one of two errors.
pub(crate) fn mutex_try_push_and_fail(
    m: &Mutex<Vec<u8>>,
) -> Result<Option<u64>, rt::OneOf2<MutexAltErr, MutexBoom>> {
    Ok(m.try_with(
        |xs: &mut Vec<u8>| -> Result<_, rt::OneOf2<MutexAltErr, MutexBoom>> {
            xs.push(99);
            if xs.len() == 11 {
                return Err(rt::OneOf2::A(MutexAltErr { tag: 11 }));
            }
            if xs.len() == 12 {
                return Err(rt::OneOf2::B(MutexBoom { code: 12 }));
            }
            Ok(xs.len() as u64)
        },
    )?)
}

/// What [[mutex_try_push_and_fail]] failed with, `0` when it found the lock held, `1` when it did not fail.
pub(crate) fn mutex_try_fail_code(m: &Mutex<Vec<u8>>) -> u64 {
    match 'try_5: {
        Ok(
            if matches!(
                match mutex_try_push_and_fail(m) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                },
                Some(_)
            ) {
                1
            } else {
                0
            },
        )
    } {
        Ok(v) => v,
        Err(rt::OneOf2::B(MutexBoom { code })) => code,
        Err(rt::OneOf2::A(MutexAltErr { tag })) => tag as u64,
    }
}

#[test]
fn mutex_with_and_try_with_propagate_fails_and_write_back_on_every_exit() {
    rt::testing::check(|| {
        let m: Mutex<Vec<u8>> = Mutex::<Vec<u8>>::new(vec![1, 2]);
        // Single-error failure propagation with heap mutation write-back
        let c1: u64 = match m.with(|xs: &mut Vec<u8>| -> Result<_, MutexBoom> {
            xs.push(3);
            Err(MutexBoom {
                code: xs.len() as u64,
            })
        }) {
            Ok(v) => v,
            Err(MutexBoom { code }) => code,
        };
        assert!(c1 == 3 && !m.is_locked() && !m.is_held_by_current_task());
        // Multi-error callback propagation
        let c2: u64 = match m.with(
            |xs: &mut Vec<u8>| -> Result<_, rt::OneOf2<MutexAltErr, MutexBoom>> {
                xs.push(4);
                if xs.len() == 4 {
                    return Err(rt::OneOf2::A(MutexAltErr { tag: 77 }));
                }
                Err(rt::OneOf2::B(MutexBoom { code: 0 }))
            },
        ) {
            Ok(v) => v,
            Err(rt::OneOf2::B(MutexBoom { code })) => code,
            Err(rt::OneOf2::A(MutexAltErr { tag })) => tag as u64,
        };
        assert!(c2 == 77 && !m.is_locked());
        // Infallible closure needs no try/catch
        let ok_len: u64 = rt::sure(m.with(
            |xs: &mut Vec<u8>| -> Result<_, std::convert::Infallible> {
                xs.push(5);
                Ok(xs.len() as u64)
            },
        ));
        assert!(ok_len == 5 && !m.is_locked());
        // A closure's own return, and a break of a loop written inside it, write back and unlock
        // cleanly; a break naming a loop outside the closure is refused at check.
        assert!(mutex_early_return_helper(&m) == 6 && !m.is_locked());
        for i in 0u64..3 {
            rt::sure(
                m.with(|xs: &mut Vec<u8>| -> Result<_, std::convert::Infallible> {
                    xs.push((10 + i) as u8);
                    for j in 0u64..2 {
                        if j == 1 {
                            break;
                        }
                    }
                    if i == 2 {
                        return Ok(());
                    }
                    if i == 1 {
                        return Ok(());
                    }
                    xs.push(88);
                    Ok(())
                }),
            );
        }
        assert!(!m.is_locked());
        // `try_with` forwards each error the same way. On a held lock it is `.None` and never runs the body.
        assert_eq!(
            rt::sure(
                m.with(|_xs: &mut Vec<u8>| -> Result<_, std::convert::Infallible> {
                    Ok(mutex_try_fail_code(&m))
                })
            ),
            0
        );
        assert!(mutex_try_fail_code(&m) == 11 && !m.is_locked() && !m.is_poisoned());
        assert!(mutex_try_fail_code(&m) == 12 && !m.is_locked() && !m.is_poisoned());
        let v1 = Mutex::<Vec<u8>>::into_inner(m);
        assert!(
            v1.len() == 12
                && v1[5] == 42
                && v1[6] == 10
                && v1[7] == 88
                && v1[9] == 12
                && v1[11] == 99
        );
        Ok(())
    });
}

pub(crate) fn mutex_try_none(m: &Mutex<u64>) -> bool {
    matches!(
        rt::sure(m.try_with(|_x| -> Result<_, std::convert::Infallible> { Ok(0) })),
        None
    )
}

pub(crate) fn mutex_bump_30(m: &Mutex<u64>) -> u64 {
    rt::sure(m.with(|c| -> Result<_, std::convert::Infallible> {
        *c = *c + 30;
        Ok(*c)
    }))
}

pub(crate) fn mutex_nest_2_3(m2: &Mutex<u64>, m3: &Mutex<u64>) -> u64 {
    rt::sure(m2.with(|b| -> Result<_, std::convert::Infallible> {
        let ok2 = mutex_try_none(m2);
        let c_val = mutex_bump_30(m3);
        *b = *b + 20;
        if ok2 { Ok(*b + c_val) } else { Ok(0) }
    }))
}

#[test]
fn mutex_unit_payload_nested_distinct_locks_and_same_thread_try_with_returns_none_without_trapping()
{
    rt::testing::check(|| {
        let u = Mutex::<()>::new(());
        assert!(rt::sure(u.with(
            |x| -> Result<_, std::convert::Infallible> {
                let _ = *x;
                Ok(u.is_locked() && u.is_held_by_current_task())
            }
        )));
        assert!(
            rt::sure(u.try_with(|x| -> Result<_, std::convert::Infallible> {
                let _ = *x;
                Ok(55)
            })) == Some(55)
        );
        assert!(!u.is_locked());
        let _ = Mutex::<()>::into_inner(u);
        let m1 = Mutex::<u64>::new(1);
        let m2 = Mutex::<u64>::new(2);
        let m3 = Mutex::<u64>::new(3);
        let total = rt::sure(m1.with(|a| -> Result<_, std::convert::Infallible> {
            let ok1 = mutex_try_none(&m1);
            let bc = mutex_nest_2_3(&m2, &m3);
            *a = *a + 10;
            if ok1 { Ok(*a + bc) } else { Ok(0) }
        }));
        assert!(total == 66 && !m1.is_locked() && !m2.is_locked() && !m3.is_locked());
        assert_eq!(Mutex::<u64>::into_inner(m1), 11);
        assert_eq!(Mutex::<u64>::into_inner(m2), 22);
        assert_eq!(Mutex::<u64>::into_inner(m3), 33);
        Ok(())
    });
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct UnitGuardJob {
    pub ext_a: u64,
    pub ready_a: u64,
    pub need: u32,
    pub iters: u64,
}

pub(crate) fn unit_guard_worker(m: &Mutex<()>, job: UnitGuardJob) -> u64 {
    let _ = t::word::<u32>(job.ready_a).fetch_add(1, rt::sync::Ordering::AcqRel);
    loop {
        if t::word::<u32>(job.ready_a).load(rt::sync::Ordering::Acquire) >= job.need {
            break;
        }
        continue;
    }
    for _i in 0u64..job.iters {
        rt::sure(m.with(|_u| -> Result<_, std::convert::Infallible> {
            let cur = t::word::<u64>(job.ext_a).load(rt::sync::Ordering::Relaxed);
            t::word::<u64>(job.ext_a).store(cur + 1, rt::sync::Ordering::Relaxed);
            Ok(())
        }));
    }
    job.iters
}

#[test]
fn mutex_8_thread_native_mutual_exclusion_never_corrupts_lock_state_word() {
    rt::testing::check(|| {
        let m = Mutex::<()>::new(());
        let ext = Atomic::<u64>::new(0);
        let ready = Atomic::<u32>::new(0);
        let n = mutex_pool_n(8);
        let iters: u64 = 1500;
        let job = UnitGuardJob {
            ext_a: os::address(&ext),
            ready_a: os::address(&ready),
            need: n as u32,
            iters,
        };
        let jobs: Vec<UnitGuardJob> = vec![job; n as usize];
        let _ = rt::tasks::par_map(&jobs, |&job| unit_guard_worker(&m, job));
        assert!(!m.is_locked() && !m.is_held_by_current_task());
        assert_eq!(Atomic::into_inner(ext), n * iters);
        assert_eq!(Atomic::into_inner(ready), n as u32);
        let _ = Mutex::<()>::into_inner(m);
        Ok(())
    });
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct BigBlock {
    pub words: [u64; 128],
}

pub(crate) fn big_struct_worker(m: &Mutex<BigBlock>, job: CounterJob) -> u64 {
    let _ = t::word::<u32>(job.ready_a).fetch_add(1, rt::sync::Ordering::AcqRel);
    loop {
        if t::word::<u32>(job.ready_a).load(rt::sync::Ordering::Acquire) >= job.need {
            break;
        }
        continue;
    }
    let mut torn: u64 = 0;
    for _i in 0u64..job.iters {
        let bad = rt::sure(m.with(|blk| -> Result<_, std::convert::Infallible> {
            let gen_ = blk.words[0];
            let mut err: u64 = 0;
            for k in 1u64..128 {
                if blk.words[k as usize] != gen_ {
                    err = err + 1;
                }
            }
            let next = gen_ + 1;
            for k in 0u64..128 {
                blk.words[k as usize] = next;
            }
            Ok(err)
        }));
        torn = torn + bad;
    }
    torn
}

#[test]
fn mutex_bigblock_1_kib_struct_8_thread_native_contention_has_zero_torn_reads_or_writes() {
    rt::testing::check(|| {
        let m = Mutex::<BigBlock>::new(BigBlock { words: [0u64; 128] });
        let ready = Atomic::<u32>::new(0);
        let n = mutex_pool_n(8);
        let iters: u64 = 400;
        let jobs: Vec<CounterJob> = vec![
            CounterJob {
                ready_a: os::address(&ready),
                need: n as u32,
                iters
            };
            n as usize
        ];
        let outs: Vec<u64> = rt::tasks::par_map(&jobs, |&job| big_struct_worker(&m, job));
        for &torn in outs.iter() {
            assert_eq!(torn, 0);
        }
        let final_blk = Mutex::<BigBlock>::into_inner(m);
        let want = n * iters;
        for k in 0u64..128 {
            assert_eq!(final_blk.words[k as usize], want);
        }
        assert_eq!(Atomic::into_inner(ready), n as u32);
        Ok(())
    });
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TryMixOut {
    pub won: u64,
    pub missed: u64,
}

pub(crate) fn try_with_contention_worker(m: &Mutex<u64>, job: CounterJob) -> TryMixOut {
    let _ = t::word::<u32>(job.ready_a).fetch_add(1, rt::sync::Ordering::AcqRel);
    loop {
        if t::word::<u32>(job.ready_a).load(rt::sync::Ordering::Acquire) >= job.need {
            break;
        }
        continue;
    }
    let mut won: u64 = 0;
    let mut missed: u64 = 0;
    for i in 0u64..job.iters {
        if (i & 1) == 0 {
            if matches!(
                rt::sure(m.try_with(|v| -> Result<_, std::convert::Infallible> {
                    *v += 1;
                    Ok(())
                })),
                Some(_)
            ) {
                won += 1;
            } else {
                missed += 1;
            }
        } else {
            rt::sure(m.with(|v| -> Result<_, std::convert::Infallible> {
                *v += 1;
                Ok(())
            }));
            won = won + 1;
        }
    }
    TryMixOut { won, missed }
}

#[test]
fn mutex_try_with_under_8_thread_native_contention_accounts_for_every_win_and_miss_with_zero_lost_updates()
 {
    rt::testing::check(|| {
        let m = Mutex::<u64>::new(0);
        let ready = Atomic::<u32>::new(0);
        let n = mutex_pool_n(8);
        let iters: u64 = 2000;
        let jobs: Vec<CounterJob> = vec![
            CounterJob {
                ready_a: os::address(&ready),
                need: n as u32,
                iters
            };
            n as usize
        ];
        let outs: Vec<TryMixOut> =
            rt::tasks::par_map(&jobs, |&job| try_with_contention_worker(&m, job));
        let mut total_won: u64 = 0;
        let mut total_missed: u64 = 0;
        for &o in outs.iter() {
            total_won = total_won + o.won;
            total_missed = total_missed + o.missed;
        }
        assert_eq!(total_won + total_missed, n * iters);
        assert!(!m.is_locked() && !m.is_held_by_current_task());
        assert_eq!(Mutex::<u64>::into_inner(m), total_won);
        assert_eq!(Atomic::into_inner(ready), n as u32);
        Ok(())
    });
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct OtherOwnerJob {
    pub id: u64,
    pub phase_a: u64,
}

pub(crate) fn other_owner_worker(m: &Mutex<u64>, job: OtherOwnerJob) -> u64 {
    if job.id == 0 {
        rt::sure(m.with(|v| -> Result<_, std::convert::Infallible> {
            t::word::<u32>(job.phase_a).store(1, rt::sync::Ordering::Release);
            loop {
                if t::word::<u32>(job.phase_a).load(rt::sync::Ordering::Acquire) >= 2 {
                    break;
                }
                continue;
            }
            *v = *v + 1;
            Ok(*v)
        }))
    } else {
        loop {
            if t::word::<u32>(job.phase_a).load(rt::sync::Ordering::Acquire) >= 1 {
                break;
            }
            continue;
        }
        let locked = m.is_locked() && !m.is_held_by_current_task();
        let try_failed = matches!(
            rt::sure(m.try_with(|v| -> Result<_, std::convert::Infallible> { Ok(*v) })),
            None
        );
        t::word::<u32>(job.phase_a).store(2, rt::sync::Ordering::Release);
        if locked && try_failed { 1 } else { 0 }
    }
}

#[test]
fn mutex_held_by_another_native_thread_reports_is_locked_true_is_held_by_current_task_false_and_try_with_none()
 {
    rt::testing::check(|| {
        if mutex_pool_n(2) < 2 {
            return Ok(());
        }
        let m = Mutex::<u64>::new(41);
        let phase = Atomic::<u32>::new(0);
        let jobs: Vec<OtherOwnerJob> = (0u64..2)
            .map(|id| OtherOwnerJob {
                id,
                phase_a: os::address(&phase),
            })
            .collect::<Vec<_>>();
        let outs: Vec<u64> = rt::tasks::par_map(&jobs, |&job| other_owner_worker(&m, job));
        assert!(outs[0] == 42 && outs[1] == 1);
        assert!(!m.is_locked() && !m.is_held_by_current_task());
        assert_eq!(Mutex::<u64>::into_inner(m), 42);
        assert_eq!(Atomic::into_inner(phase), 2);
        Ok(())
    });
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct BytesMutexJob {
    pub id: u64,
    pub ready_a: u64,
    pub need: u32,
    pub iters: u64,
}

pub(crate) fn bytes_mutex_worker(m: &Mutex<Bytes>, job: BytesMutexJob) -> u64 {
    let _ = t::word::<u32>(job.ready_a).fetch_add(1, rt::sync::Ordering::AcqRel);
    loop {
        if t::word::<u32>(job.ready_a).load(rt::sync::Ordering::Acquire) >= job.need {
            break;
        }
        continue;
    }
    let mut pushed: u64 = 0;
    for k in 0u64..job.iters {
        let byte: u8 = ((job.id + k) & 255) as u8;
        rt::sure(
            m.with(|b: &mut Bytes| -> Result<_, std::convert::Infallible> {
                rt::push_byte(b, byte);
                rt::push_byte(b, byte ^ 0xFF);
                Ok(())
            }),
        );
        pushed = pushed + 2;
    }
    pushed
}

#[test]
fn mutex_bytes_8_thread_native_reallocation_contention_preserves_every_byte_pair_under_poison() {
    rt::testing::check(|| {
        let m = Mutex::<Bytes>::new(Bytes::new());
        let ready = Atomic::<u32>::new(0);
        let n = mutex_pool_n(8);
        let iters: u64 = 300;
        let jobs: Vec<BytesMutexJob> = (0u64..n)
            .map(|id| BytesMutexJob {
                id,
                ready_a: os::address(&ready),
                need: n as u32,
                iters,
            })
            .collect::<Vec<_>>();
        let _ = rt::tasks::par_map(&jobs, |&job| bytes_mutex_worker(&m, job));
        let out = Mutex::<Bytes>::into_inner(m);
        assert_eq!(out.len() as u64, n * iters * 2);
        let mut idx: u64 = 0;
        while idx < out.len() as u64 {
            let v = &out[..];
            assert_eq!((v[idx as usize] ^ v[(idx + 1) as usize]), 0xFF);
            idx = idx + 2;
        }
        assert_eq!(Atomic::into_inner(ready), n as u32);
        Ok(())
    });
}

pub(crate) fn mutex_reentry_trap_body() {
    let m = Mutex::<u64>::new(1);
    rt::sure(m.with(|v| -> Result<_, std::convert::Infallible> {
        *v = *v + 1;
        rt::sure(m.with(|inner| -> Result<_, std::convert::Infallible> {
            *inner = *inner + 1;
            Ok(())
        }));
        Ok(())
    }));
    let _ = Mutex::<u64>::into_inner(m);
}

#[test]
fn mutex_traps_deterministically_on_same_thread_re_entry() {
    rt::testing::check(|| {
        rt::testing::expect_trap(mutex_reentry_trap_body);
        Ok(())
    });
}

pub(crate) fn fiber_bump_mutex(m: &Mutex<u64>, delta: u64) -> u64 {
    rt::sure(m.with(|v| -> Result<_, std::convert::Infallible> {
        let before = *v;
        rt::tasks::fiber_yield();
        *v = before + delta;
        Ok(*v)
    }))
}

pub(crate) fn fiber_try_fail_mutex(m: &Mutex<u64>, add: u64) -> u64 {
    match m.with(|v| -> Result<_, MutexBoom> {
        *v = *v + add;
        rt::tasks::fiber_yield();
        Err(MutexBoom { code: *v })
    }) {
        Ok(v) => v,
        Err(MutexBoom { code }) => code,
    }
}

#[test]
fn mutex_8_deterministic_vm_fibers_contend_on_with_a_failing_with_and_try_with_without_false_re_entry_trap()
 {
    fn run(seed: u64) -> TestResult {
        let probe = rt::tasks::fiber_spawn(|| {});
        rt::tasks::fiber_join(probe);
        if probe == 0 {
            return Ok(());
        }
        rt::tasks::fiber_seed(seed);
        {
            let _layer_25 = rt::tasks::deterministic();

            let m = Mutex::<u64>::new(0);
            let ran = rt::tasks::scope(|scope_24__| {
                let f0 = {
                    let m = &m;
                    scope_24__.fork(move || -> Result<_, std::convert::Infallible> {
                        let _ = fiber_bump_mutex(m, 1);
                        Ok(1u64)
                    })
                };
                let f1 = {
                    let m = &m;
                    scope_24__.fork(move || -> Result<_, std::convert::Infallible> {
                        let _ = fiber_bump_mutex(m, 2);
                        Ok(1u64)
                    })
                };
                let f2 = {
                    let m = &m;
                    scope_24__.fork(move || -> Result<_, std::convert::Infallible> {
                        let _ = fiber_bump_mutex(m, 4);
                        Ok(1u64)
                    })
                };
                let f3 = {
                    let m = &m;
                    scope_24__.fork(move || -> Result<_, std::convert::Infallible> {
                        let _ = fiber_try_fail_mutex(m, 8);
                        Ok(1u64)
                    })
                };
                let f4 = {
                    let m = &m;
                    scope_24__.fork(move || -> Result<_, std::convert::Infallible> {
                        let _ = fiber_try_fail_mutex(m, 16);
                        Ok(1u64)
                    })
                };
                let f7 = {
                    let m = &m;
                    scope_24__.fork(move || -> Result<_, std::convert::Infallible> {
                        let _ = rt::sure(
                            m.try_with(|x| -> Result<_, std::convert::Infallible> { Ok(*x) }),
                        );
                        let _ = fiber_bump_mutex(m, 128);
                        Ok(1u64)
                    })
                };
                let mut s: u64 = 0;
                s += match f0.join() {
                    Ok(value) => value,
                    Err(..) => 0,
                };
                s += match f1.join() {
                    Ok(value) => value,
                    Err(..) => 0,
                };
                s += match f2.join() {
                    Ok(value) => value,
                    Err(..) => 0,
                };
                s += match f3.join() {
                    Ok(value) => value,
                    Err(..) => 0,
                };
                s += match f4.join() {
                    Ok(value) => value,
                    Err(..) => 0,
                };
                s += match f7.join() {
                    Ok(value) => value,
                    Err(..) => 0,
                };
                s
            });
            assert!(ran == 6 && !m.is_locked());
            assert_eq!(Mutex::<u64>::into_inner(m), 159);
            Ok(())
        }
    }
    rt::testing::check(|| (0..4).try_for_each(run));
}

/// Simulates an `@export` trap unwind mid-`Mutex.with` / `Shared.with_mutex`: locks `(sa, oa)`,
/// poisons the cell (the transition a trap-unwind guard performs once `T` may leave `va`), moves
/// `Vec<u8>` out of `va`, forces a heap reallocation (freeing the buffer still referenced by the
/// stale `va` bytes), drops the new `Vec<u8>`, and skips the `defer` write-back/unlock.
pub(crate) fn simulate_unwind_after_realloc(sa: &Atomic<u32>, oa: &Atomic<u64>, va: u64) {
    mutex_lock_at(sa, oa);
    mutex_poison_at(sa, oa);
    let mut moved_out: Vec<u8> = t::moved_out::<Vec<u8>>(va);
    buf_reserve(&mut moved_out, 4096);
    moved_out.push(0xFE);
}

#[test]
fn p0_4_a_live_critical_section_holds_mutex_locked_mutex_locked_contended_and_is_never_a_poison_state()
 {
    rt::testing::check(|| {
        let m: Mutex<Vec<u8>> = Mutex::<Vec<u8>>::new(vec![0x11; 8]);
        let sa = mutex_state_addr::<Vec<u8>>(&m);
        assert_eq!(sa.load(rt::sync::Ordering::Acquire), MUTEX_UNLOCKED);
        let (saw_with, held_live) = rt::sure(m.with(
            |v: &mut Vec<u8>| -> Result<_, std::convert::Infallible> {
                buf_reserve(v, 128);
                v.push(0x22);
                Ok((
                    sa.load(rt::sync::Ordering::Acquire),
                    m.is_locked() && !m.is_poisoned(),
                ))
            },
        ));
        assert!(saw_with == MUTEX_LOCKED && held_live && !mutex_is_poisoned_state(saw_with));
        assert_eq!(sa.load(rt::sync::Ordering::Acquire), MUTEX_UNLOCKED);
        assert!(!m.is_locked() && !m.is_poisoned());
        let saw_try = rt::sure(m.try_with(
            |v: &mut Vec<u8>| -> Result<_, std::convert::Infallible> {
                v.push(0x33);
                Ok(sa.load(rt::sync::Ordering::Acquire))
            },
        ));
        assert!(saw_try == Some(MUTEX_LOCKED));
        assert_eq!(sa.load(rt::sync::Ordering::Acquire), MUTEX_UNLOCKED);
        let fail_state = match m.with(|v: &mut Vec<u8>| -> Result<_, MutexBoom> {
            let st = sa.load(rt::sync::Ordering::Acquire);
            v.push(0x44);
            Err(MutexBoom { code: st as u64 })
        }) {
            Ok(v) => v,
            Err(MutexBoom { code }) => code as u32,
        };
        assert!(
            fail_state == MUTEX_LOCKED && sa.load(rt::sync::Ordering::Acquire) == MUTEX_UNLOCKED
        );
        assert_eq!(Mutex::<Vec<u8>>::into_inner(m).len() as u64, 11);
        let sm: Shared<Mutex<Vec<u8>>> = Shared::<Mutex<Vec<u8>>>::new_mutex(vec![0xAA; 4]);
        let sm_sa =
            sm.with(|inner: &Mutex<Vec<u8>>| os::address(&mutex_state_addr::<Vec<u8>>(inner)));
        let sm_st = rt::sure(sm.with_mutex(
            |v: &mut Vec<u8>| -> Result<_, std::convert::Infallible> {
                buf_reserve(v, 256);
                v.push(0xBB);
                Ok(t::word::<u32>(sm_sa).load(rt::sync::Ordering::Acquire))
            },
        ));
        assert!(sm_st == MUTEX_LOCKED && !mutex_is_poisoned_state(sm_st));
        assert_eq!(
            t::word::<u32>(sm_sa).load(rt::sync::Ordering::Acquire),
            MUTEX_UNLOCKED
        );
        let sm_try = rt::sure(sm.try_with_mutex(
            |v: &mut Vec<u8>| -> Result<_, std::convert::Infallible> {
                v.push(0xCC);
                Ok(t::word::<u32>(sm_sa).load(rt::sync::Ordering::Acquire))
            },
        ));
        assert!(sm_try == Some(MUTEX_LOCKED));
        assert_eq!(
            t::word::<u32>(sm_sa).load(rt::sync::Ordering::Acquire),
            MUTEX_UNLOCKED
        );
        match Shared::<Mutex<Vec<u8>>>::try_unwrap_mutex(sm) {
            Ok(value) => {
                {
                    assert_eq!(value.len() as u64, 6);
                };
                Ok(())
            }
            Err(error) => {
                Shared::<Mutex<Vec<u8>>>::release_mutex(error);
                assert!(false);
                Ok(())
            }
        }
    });
}

/// The poison transition the trap unwind performs on a cell it abandons.
pub(crate) fn poison_cell(m: &Mutex<u64>) {
    let (sa, oa, _va) = mutex_addrs::<u64>(m);
    mutex_poison_at(&sa, &oa);
}

pub(crate) fn mutex_poisoned_with_mutex_trap_body() {
    let s = Shared::<Mutex<u64>>::new_mutex(1);
    s.with(|m: &Mutex<u64>| poison_cell(m));
    let _ = rt::sure(s.with_mutex(|v| -> Result<_, std::convert::Infallible> {
        *v = *v + 1;
        Ok(*v)
    }));
    Shared::<Mutex<u64>>::release_mutex(s);
}

pub(crate) fn mutex_poisoned_try_with_mutex_trap_body() {
    let s = Shared::<Mutex<u64>>::new_mutex(1);
    s.with(|m: &Mutex<u64>| poison_cell(m));
    let _ = rt::sure(s.try_with_mutex(|v| -> Result<_, std::convert::Infallible> { Ok(*v) }));
    Shared::<Mutex<u64>>::release_mutex(s);
}

#[test]
fn a_poisoned_mutex_reports_poisoned_not_locked_and_every_later_lock_attempt_traps_instead_of_hanging()
 {
    rt::testing::check(|| {
        let sm = Shared::<Mutex<u64>>::new_mutex(7);
        assert!(sm.with(|m: &Mutex<u64>| !m.is_poisoned() && !m.is_locked()));
        sm.with(|m: &Mutex<u64>| poison_cell(m));
        sm.with(|m: &Mutex<u64>| poison_cell(m));
        assert!(sm.with(|m: &Mutex<u64>| m.is_poisoned() && !m.is_locked()));
        Shared::<Mutex<u64>>::release_mutex(sm);
        {
            rt::testing::expect_trap(mutex_poisoned_with_mutex_trap_body);
            rt::testing::expect_trap(mutex_poisoned_try_with_mutex_trap_body);
            Ok(())
        }
    });
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PoisonWakerJob {
    pub sa: u64,
    pub parked_a: u64,
    pub woke_a: u64,
    pub poisoned_a: u64,
    pub timed_out_a: u64,
}

/// Waits on `MUTEX_LOCKED` exactly as `mutex_lock_slow` does — mark the word contended, then park on
/// it — but records the outcome instead of trapping, so the broadcast wake a poison transition sends
/// is observable inside one process. A real contender traps as soon as it sees `MUTEX_POISONED`.
/// The park is bounded by one real deadline so a lost wake fails this test instead of hanging it;
/// spurious futex wakes are legal and simply park again, so only the deadline expiring means lost.
pub(crate) fn poison_waker_worker(job: PoisonWakerJob) -> u64 {
    let mut cur = t::word::<u32>(job.sa).load(rt::sync::Ordering::Acquire);
    if cur == MUTEX_LOCKED {
        let (prev, swapped) = t::word::<u32>(job.sa).compare_exchange(
            MUTEX_LOCKED,
            MUTEX_LOCKED_CONTENDED,
            rt::sync::Ordering::Relaxed,
            rt::sync::Ordering::Relaxed,
        );
        cur = if swapped {
            MUTEX_LOCKED_CONTENDED
        } else {
            prev
        };
    }
    if cur == MUTEX_LOCKED_CONTENDED {
        let _ = t::word::<u32>(job.parked_a).fetch_add(1, rt::sync::Ordering::Release);
        let deadline = os::monotonic_ns() + 2_000_000_000;
        loop {
            let now = os::monotonic_ns();
            if now >= deadline {
                let _ = t::word::<u32>(job.timed_out_a).store(1, rt::sync::Ordering::Release);
                cur = t::word::<u32>(job.sa).load(rt::sync::Ordering::Acquire);
                break;
            }
            park_u32_timeout(t::word::<u32>(job.sa), cur, deadline - now, 0);
            cur = t::word::<u32>(job.sa).load(rt::sync::Ordering::Acquire);
            if cur != MUTEX_LOCKED_CONTENDED {
                break;
            }
        }
    }
    let _ = t::word::<u32>(job.woke_a).store(1, rt::sync::Ordering::Release);
    if mutex_is_poisoned_state(cur) {
        let _ = t::word::<u32>(job.poisoned_a).store(1, rt::sync::Ordering::Release);
    }
    1
}

#[test]
fn the_mutex_poison_transition_wakes_a_contender_parked_on_the_lock_word() {
    rt::testing::check(|| {
        let s = Shared::<Mutex<u64>>::new_mutex(0);
        let parked = Atomic::<u32>::new(0);
        let woke = Atomic::<u32>::new(0);
        let poisoned = Atomic::<u32>::new(0);
        let timed_out = Atomic::<u32>::new(0);
        let (sa, oa, _va) = s.with(|m: &Mutex<u64>| t::numbers(mutex_addrs::<u64>(m)));
        mutex_lock_at(t::word::<u32>(sa), t::word::<u64>(oa));
        let job = PoisonWakerJob {
            sa,
            parked_a: os::address(&parked),
            woke_a: os::address(&woke),
            poisoned_a: os::address(&poisoned),
            timed_out_a: os::address(&timed_out),
        };
        let mut parked_before: u32 = 0;
        rt::tasks::scope(|scope_27__| {
            let f0 = scope_27__.fork(move || -> Result<_, std::convert::Infallible> {
                Ok(poison_waker_worker(job))
            });
            let mut spins: u64 = 0;
            while (&parked).load(rt::sync::Ordering::Acquire) == 0 && spins < 400000000 {
                spins = spins + 1;
            }
            parked_before = (&parked).load(rt::sync::Ordering::Acquire);
            // `parked_a` is raised just before the futex call, so give the contender a moment to
            // actually park before broadcasting: this proves the poison wake (not the initial value
            // mismatch) is what releases it. Sleeping on a stable word keeps the wait cheap.
            park_u32_timeout(&timed_out, 0, 20_000_000, 0);
            mutex_poison_at(t::word::<u32>(sa), t::word::<u64>(oa));
            let _ = f0.join();
        });
        assert!(parked_before >= 1);
        assert!(Atomic::into_inner(parked) >= 1);
        assert_eq!(Atomic::into_inner(woke), 1);
        assert_eq!(Atomic::into_inner(poisoned), 1);
        assert_eq!(Atomic::into_inner(timed_out), 0);
        let (still_locked, now_poisoned) =
            s.with(|m: &Mutex<u64>| (m.is_locked(), m.is_poisoned()));
        assert!(!still_locked && now_poisoned);
        Shared::<Mutex<u64>>::release_mutex(s);
        Ok(())
    });
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LiveLockJob {
    pub ready_a: u64,
    pub need: u32,
    pub iters: u64,
    pub held_a: u64,
    pub wins_a: u64,
    pub misses_a: u64,
    pub poison_a: u64,
    pub owner_bad_a: u64,
}

/// Records (never traps) a held section whose published owner is not the holding thread, so the
/// test asserts on it at the end: an unlock that cleared `owner_a` after releasing the word would
/// clobber the next acquirer's `tid`, and only a count can catch that on both sides of the body.
pub(crate) fn note_owner_mismatch(m: &Mutex<u64>, job: LiveLockJob) {
    if !m.is_held_by_current_task() {
        let _ = t::word::<u64>(job.owner_bad_a).fetch_add(1, rt::sync::Ordering::Relaxed);
    }
}

pub(crate) fn live_lock_worker(m: &Mutex<u64>, job: LiveLockJob) -> u64 {
    let _ = t::word::<u32>(job.ready_a).fetch_add(1, rt::sync::Ordering::AcqRel);
    loop {
        if t::word::<u32>(job.ready_a).load(rt::sync::Ordering::Acquire) >= job.need {
            break;
        }
        continue;
    }
    for _i in 0u64..job.iters {
        let got = rt::sure(m.try_with(|v| -> Result<_, std::convert::Infallible> {
            note_owner_mismatch(m, job);
            if m.is_poisoned() {
                let _ = t::word::<u64>(job.poison_a).fetch_add(1, rt::sync::Ordering::Relaxed);
            }
            let _ = t::word::<u64>(job.held_a).fetch_add(1, rt::sync::Ordering::Relaxed);
            note_owner_mismatch(m, job);
            Ok(*v)
        }));
        match got {
            Some(..) => {
                let _ = t::word::<u64>(job.wins_a).fetch_add(1, rt::sync::Ordering::Relaxed);
            }
            None => {
                if m.is_poisoned() {
                    let _ = t::word::<u64>(job.poison_a).fetch_add(1, rt::sync::Ordering::Relaxed);
                }
                let _ = t::word::<u64>(job.misses_a).fetch_add(1, rt::sync::Ordering::Relaxed);
            }
        }
        let _ = rt::sure(m.with(|v| -> Result<_, std::convert::Infallible> {
            note_owner_mismatch(m, job);
            if m.is_poisoned() {
                let _ = t::word::<u64>(job.poison_a).fetch_add(1, rt::sync::Ordering::Relaxed);
            }
            let _ = t::word::<u64>(job.held_a).fetch_add(1, rt::sync::Ordering::Relaxed);
            *v = *v + 1;
            note_owner_mismatch(m, job);
            Ok(*v)
        }));
    }
    job.iters
}

#[test]
fn mutex_8_thread_contention_keeps_every_held_lock_live_try_with_never_misreads_it_as_poison() {
    rt::testing::check(|| {
        let m = Mutex::<u64>::new(0);
        let ready = Atomic::<u32>::new(0);
        let held = Atomic::<u64>::new(0);
        let wins = Atomic::<u64>::new(0);
        let misses = Atomic::<u64>::new(0);
        let poison = Atomic::<u64>::new(0);
        let owner_bad = Atomic::<u64>::new(0);
        let n = mutex_pool_n(8);
        let iters: u64 = 500;
        let job = LiveLockJob {
            ready_a: os::address(&ready),
            need: n as u32,
            iters,
            held_a: os::address(&held),
            wins_a: os::address(&wins),
            misses_a: os::address(&misses),
            poison_a: os::address(&poison),
            owner_bad_a: os::address(&owner_bad),
        };
        let jobs: Vec<LiveLockJob> = vec![job; n as usize];
        let outs: Vec<u64> = rt::tasks::par_map(&jobs, |&job| live_lock_worker(&m, job));
        assert_eq!(outs.len() as u64, n);
        let win_total = Atomic::into_inner(wins);
        let miss_total = Atomic::into_inner(misses);
        let held_total = Atomic::into_inner(held);
        assert_eq!(Atomic::into_inner(poison), 0);
        // Every held section, at both ends of its body, must see itself as the published owner: a
        // post-release `owner_a` clear would show up here as a clobbered acquirer.
        assert_eq!(Atomic::into_inner(owner_bad), 0);
        assert_eq!(win_total + miss_total, n * iters);
        assert_eq!(held_total, win_total + n * iters);
        assert!(!m.is_locked() && !m.is_poisoned());
        assert_eq!(Mutex::<u64>::into_inner(m), n * iters);
        assert_eq!(Atomic::into_inner(ready), n as u32);
        Ok(())
    });
}

#[test]
fn p0_4_shared_release_mutex_frees_a_poisoned_box_without_double_dropping_and_traps_on_a_live_lock()
{
    rt::testing::check(|| {
        let s1: Shared<Mutex<Vec<u8>>> = Shared::<Mutex<Vec<u8>>>::new_mutex(vec![0x5A; 32]);
        let s2 = s1.share();
        let (sa, oa, va) = s2.with(|m: &Mutex<Vec<u8>>| t::numbers(mutex_addrs::<Vec<u8>>(m)));
        simulate_unwind_after_realloc(t::word::<u32>(sa), t::word::<u64>(oa), va);
        assert_eq!(
            t::word::<u32>(sa).load(rt::sync::Ordering::Acquire),
            MUTEX_POISONED
        );
        assert!(s1.with(|m: &Mutex<Vec<u8>>| m.is_poisoned()));
        Shared::<Mutex<Vec<u8>>>::release_mutex(s2);
        Shared::<Mutex<Vec<u8>>>::release_mutex(s1);
        {
            rt::testing::expect_trap(shared_poisoned_try_with_mutex_trap_body);
            rt::testing::expect_trap(shared_live_lock_release_mutex_trap_body);
            Ok(())
        }
    });
}

pub(crate) fn mutex_poisoned_into_inner_trap_body() {
    let m: Mutex<Vec<u8>> = Mutex::<Vec<u8>>::new(vec![0x77; 24]);
    let (sa, oa, va) = mutex_addrs::<Vec<u8>>(&m);
    simulate_unwind_after_realloc(&sa, &oa, va.addr());
    let _ = Mutex::<Vec<u8>>::into_inner(m);
}

pub(crate) fn mutex_locked_into_inner_trap_body() {
    let m: Mutex<Vec<u8>> = Mutex::<Vec<u8>>::new(vec![0x77; 24]);
    let (sa, oa, _va) = mutex_addrs::<Vec<u8>>(&m);
    mutex_lock_at(&sa, &oa);
    let _ = Mutex::<Vec<u8>>::into_inner(m);
}

pub(crate) fn shared_poisoned_try_unwrap_mutex_trap_body() {
    let s: Shared<Mutex<Vec<u8>>> = Shared::<Mutex<Vec<u8>>>::new_mutex(vec![0x88; 24]);
    let (sa, oa, va) = s.with(|m: &Mutex<Vec<u8>>| t::numbers(mutex_addrs::<Vec<u8>>(m)));
    simulate_unwind_after_realloc(t::word::<u32>(sa), t::word::<u64>(oa), va);
    match Shared::<Mutex<Vec<u8>>>::try_unwrap_mutex(s) {
        Ok(value) => {
            let _ = value;
        }
        Err(error) => Shared::<Mutex<Vec<u8>>>::release_mutex(error),
    }
}

pub(crate) fn shared_locked_try_unwrap_mutex_trap_body() {
    let s: Shared<Mutex<Vec<u8>>> = Shared::<Mutex<Vec<u8>>>::new_mutex(vec![0x88; 24]);
    let (sa, oa, _va) = s.with(|m: &Mutex<Vec<u8>>| t::numbers(mutex_addrs::<Vec<u8>>(m)));
    mutex_lock_at(t::word::<u32>(sa), t::word::<u64>(oa));
    match Shared::<Mutex<Vec<u8>>>::try_unwrap_mutex(s) {
        Ok(value) => {
            let _ = value;
        }
        Err(error) => Shared::<Mutex<Vec<u8>>>::release_mutex(error),
    }
}

pub(crate) fn shared_poisoned_try_with_mutex_trap_body() {
    let s: Shared<Mutex<Vec<u8>>> = Shared::<Mutex<Vec<u8>>>::new_mutex(vec![0x31; 8]);
    let (sa, oa, va) = s.with(|m: &Mutex<Vec<u8>>| t::numbers(mutex_addrs::<Vec<u8>>(m)));
    simulate_unwind_after_realloc(t::word::<u32>(sa), t::word::<u64>(oa), va);
    let _ = rt::sure(
        s.try_with_mutex(|_v: &mut Vec<u8>| -> Result<_, std::convert::Infallible> { Ok(1) }),
    );
    Shared::<Mutex<Vec<u8>>>::release_mutex(s);
}

pub(crate) fn shared_live_lock_release_mutex_trap_body() {
    let s: Shared<Mutex<Vec<u8>>> = Shared::<Mutex<Vec<u8>>>::new_mutex(vec![0x3C; 16]);
    let (sa, oa, _va) = s.with(|m: &Mutex<Vec<u8>>| t::numbers(mutex_addrs::<Vec<u8>>(m)));
    mutex_lock_at(t::word::<u32>(sa), t::word::<u64>(oa));
    Shared::<Mutex<Vec<u8>>>::release_mutex(s);
}

#[test]
fn p0_4_mutex_into_inner_and_shared_try_unwrap_mutex_trap_cleanly_on_poisoned_or_locked_state_without_double_free()
 {
    rt::testing::check(|| {
        rt::testing::expect_trap(mutex_poisoned_into_inner_trap_body);
        rt::testing::expect_trap(mutex_locked_into_inner_trap_body);
        rt::testing::expect_trap(shared_poisoned_try_unwrap_mutex_trap_body);
        rt::testing::expect_trap(shared_locked_try_unwrap_mutex_trap_body);
        Ok(())
    });
}

#[test]
fn the_trap_unwind_protocol_is_one_table_tls_words_7_and_8_node_words_0_5_poison_after_contended() {
    rt::testing::check(|| {
        // `compiler/llvm/llvm_crash_unwind.blood`'s `write_mutex_unwind` emits the walk from these
        // constants and `llvm_mutex_unwind_tests.blood` reads them back out of the emitted text, so a
        // moved word here is a moved word on both sides or a red build.
        assert!(TLS_HELD_MUTEX == 56 && TLS_EXPORT_DEPTH == 64);
        assert!(TLS_HELD_MUTEX / 8 == 7 && TLS_EXPORT_DEPTH / 8 == 8);
        assert!(
            MUTEX_NODE_PREV == 0
                && MUTEX_NODE_STATE == 8
                && MUTEX_NODE_OWNER == 16
                && MUTEX_NODE_DEPTH == 24
        );
        assert!(MUTEX_NODE_WAKE_A == 32 && MUTEX_NODE_WAKE_B == 40);
        assert!(MUTEX_NODE_BYTES == 48 && MUTEX_NODE_BYTES / 8 == 6);
        assert_eq!(
            std::mem::size_of::<MutexUnwindNode>() as u64,
            MUTEX_NODE_BYTES
        );
        assert!(
            MUTEX_UNLOCKED == 0
                && MUTEX_LOCKED == 1
                && MUTEX_LOCKED_CONTENDED == 2
                && MUTEX_POISONED == 3
        );
        Ok(())
    });
}

/// The TLS head of this thread's held critical sections (`std.rt.RtTls` word 7) and the export
/// depth word 8 `@__blood_export_unwind` keys its poison on, read exactly as the unwinder reads them.
pub(crate) fn unwind_head() -> u64 {
    os::tls_get(TLS_HELD_MUTEX)
}

pub(crate) fn unwind_depth() -> u64 {
    os::tls_get(TLS_EXPORT_DEPTH)
}

/// Word `off` of the `{ prev, state_a, owner_a, depth, wake_a, wake_b }` node at `head`.
pub(crate) fn unwind_word(head: u64, off: u64) -> u64 {
    t::word::<u64>(head + off).load(rt::sync::Ordering::Relaxed)
}

#[test]
fn p0_4_every_mutex_critical_section_links_a_node_at_the_current_export_depth_and_pops_it_before_unlocking()
 {
    rt::testing::check(|| {
        let m: Mutex<Vec<u8>> = Mutex::<Vec<u8>>::new(vec![0x21; 3]);
        let sa = mutex_state_addr::<Vec<u8>>(&m);
        let oa = mutex_owner_addr::<Vec<u8>>(&m);
        let base = unwind_head();
        let saved_depth = unwind_depth();
        // The depth an `@export` frame would have raised: every node below must carry it, so the frame
        // that traps poisons exactly the sections it opened.
        os::tls_set(TLS_EXPORT_DEPTH, 2);
        let end_31__ = {
            let (n_state, n_owner, n_depth, n_wakes) = rt::sure(m.with(
                |v: &mut Vec<u8>| -> Result<_, std::convert::Infallible> {
                    let h = unwind_head();
                    v.push(0x22);
                    Ok((
                        unwind_word(h, MUTEX_NODE_STATE),
                        unwind_word(h, MUTEX_NODE_OWNER),
                        unwind_word(h, MUTEX_NODE_DEPTH),
                        unwind_word(h, MUTEX_NODE_WAKE_A) | unwind_word(h, MUTEX_NODE_WAKE_B),
                    ))
                },
            ));
            // A plain mutex's contenders all park on its lock word: its node names no wake words.
            assert!(
                n_state == os::address(sa)
                    && n_owner == os::address(oa)
                    && n_depth == 2
                    && n_wakes == 0
            );
            assert!(unwind_head() == base && !m.is_poisoned());
            assert_eq!(sa.load(rt::sync::Ordering::Acquire), MUTEX_UNLOCKED);
            // A normal `fail` writes `T` back, pops the node and unlocks: it never poisons.
            let failed_depth = match m.with(|v: &mut Vec<u8>| -> Result<_, MutexBoom> {
                v.push(0x33);
                Err(MutexBoom {
                    code: unwind_word(unwind_head(), MUTEX_NODE_DEPTH),
                })
            }) {
                Ok(v) => v,
                Err(MutexBoom { code }) => code,
            };
            assert!(failed_depth == 2 && unwind_head() == base && !m.is_poisoned());
            assert_eq!(sa.load(rt::sync::Ordering::Acquire), MUTEX_UNLOCKED);
            let tried = rt::sure(m.try_with(
                |v: &mut Vec<u8>| -> Result<_, std::convert::Infallible> {
                    v.push(0x44);
                    Ok(unwind_word(unwind_head(), MUTEX_NODE_DEPTH))
                },
            ));
            assert!(tried == Some(2) && unwind_head() == base);
            // A contender that found the lock held never pushed a node.
            mutex_lock_at(&sa, &oa);
            let busy = rt::sure(m.try_with(
                |v: &mut Vec<u8>| -> Result<_, std::convert::Infallible> { Ok(v.len() as u64) },
            ));
            assert!(busy == None && unwind_head() == base);
            mutex_unlock_at(&sa, &oa);
            assert_eq!(Mutex::<Vec<u8>>::into_inner(m).len() as u64, 6);
            Ok(())
        };
        os::tls_set(TLS_EXPORT_DEPTH, saved_depth);
        end_31__
    });
}

pub(crate) fn assert_unwind_node(
    head: u64,
    prev: u64,
    sa: &Atomic<u32>,
    oa: &Atomic<u64>,
    depth: u64,
) {
    assert!(head != 0 && head != prev);
    assert_eq!(unwind_word(head, MUTEX_NODE_PREV), prev);
    assert_eq!(unwind_word(head, MUTEX_NODE_STATE), os::address(sa));
    assert_eq!(unwind_word(head, MUTEX_NODE_OWNER), os::address(oa));
    assert_eq!(unwind_word(head, MUTEX_NODE_DEPTH), depth);
    assert_eq!(
        (unwind_word(head, MUTEX_NODE_WAKE_A) | unwind_word(head, MUTEX_NODE_WAKE_B)),
        0
    );
}

#[test]
fn uniform_unwind_stack_slot_skip_depth_0_leaves_tls_untouched_and_active_nested_sections_chain_cleanly()
 {
    rt::testing::check(|| {
        let m1 = Mutex::<u64>::new(1);
        let m2 = Mutex::<u64>::new(2);
        let s1 = Shared::<Mutex<u64>>::new_mutex(3);
        let s2 = Shared::<Mutex<u64>>::new_mutex(4);
        let (m1_sa, m1_oa, _) = mutex_addrs::<u64>(&m1);
        let (m2_sa, m2_oa, _) = mutex_addrs::<u64>(&m2);
        let (s1_sa, s1_oa, _) = s1.with(|m: &Mutex<u64>| t::numbers(mutex_addrs::<u64>(m)));
        let (s2_sa, s2_oa, _) = s2.with(|m: &Mutex<u64>| t::numbers(mutex_addrs::<u64>(m)));
        let base = unwind_head();
        let saved_depth = unwind_depth();
        let end_32__ = {
            // Outside any @export frame (depth == 0), none of the 4 entry points pushes onto TLS_HELD_MUTEX.
            os::tls_set(TLS_EXPORT_DEPTH, 0);
            assert_eq!(
                rt::sure(m1.with(|v| -> Result<_, std::convert::Infallible> {
                    *v = *v + 1;
                    Ok(unwind_head())
                })),
                base
            );
            assert!(
                rt::sure(m1.try_with(|v| -> Result<_, std::convert::Infallible> {
                    *v = *v + 1;
                    Ok(unwind_head())
                })) == Some(base)
            );
            assert_eq!(
                rt::sure(s1.with_mutex(|v| -> Result<_, std::convert::Infallible> {
                    *v = *v + 1;
                    Ok(unwind_head())
                })),
                base
            );
            assert!(
                rt::sure(
                    s1.try_with_mutex(|v| -> Result<_, std::convert::Infallible> {
                        *v = *v + 1;
                        Ok(unwind_head())
                    })
                ) == Some(base)
            );
            assert_eq!(unwind_head(), base);
            // Inside an @export frame (depth == 4), nested sections chain distinct stack slots and restore LIFO.
            os::tls_set(TLS_EXPORT_DEPTH, 4);
            rt::sure(m2.with(|v2| -> Result<_, std::convert::Infallible> {
                let h1 = unwind_head();
                assert_unwind_node(h1, base, &m2_sa, &m2_oa, 4);
                rt::sure(s1.with_mutex(|v3| -> Result<_, std::convert::Infallible> {
                    let h2 = unwind_head();
                    assert_unwind_node(h2, h1, t::word::<u32>(s1_sa), t::word::<u64>(s1_oa), 4);
                    let _ = rt::sure(s2.try_with_mutex(
                        |v4| -> Result<_, std::convert::Infallible> {
                            let h3 = unwind_head();
                            assert_unwind_node(
                                h3,
                                h2,
                                t::word::<u32>(s2_sa),
                                t::word::<u64>(s2_oa),
                                4,
                            );
                            rt::sure(m1.with(|v1| -> Result<_, std::convert::Infallible> {
                                let h4 = unwind_head();
                                assert_unwind_node(h4, h3, &m1_sa, &m1_oa, 4);
                                *v1 = *v1 + 1;
                                Ok(())
                            }));
                            assert_eq!(unwind_head(), h3);
                            *v4 = *v4 + 1;
                            Ok(())
                        },
                    ));
                    assert_eq!(unwind_head(), h2);
                    *v3 = *v3 + 1;
                    Ok(())
                }));
                assert_eq!(unwind_head(), h1);
                *v2 = *v2 + 1;
                Ok(())
            }));
            assert_eq!(unwind_head(), base);
            assert!(
                rt::sure(m1.try_with(|v| -> Result<_, std::convert::Infallible> {
                    assert_unwind_node(unwind_head(), base, &m1_sa, &m1_oa, 4);
                    *v = *v + 1;
                    Ok(*v)
                })) == Some(5)
            );
            assert_eq!(unwind_head(), base);
            // A normal fail from try_with or try_with_mutex writes back, pops its node, and unlocks without poisoning.
            let m1_code = match 'try_33: {
                Ok((match m1.try_with(|v| -> Result<_, MutexBoom> {
                    *v += 10;
                    assert_unwind_node(unwind_head(), base, &m1_sa, &m1_oa, 4);
                    if *v == 15 {
                        return Err(MutexBoom { code: 76 });
                    }
                    Ok(*v)
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_33 Err(e),
                })
                .unwrap_or(0))
            } {
                Ok(v) => v,
                Err(MutexBoom { code }) => code,
            };
            assert!(m1_code == 76 && unwind_head() == base && !m1.is_locked() && !m1.is_poisoned());
            let err_code = match 'try_34: {
                Ok(
                    match match s2.try_with_mutex(|v| -> Result<_, MutexBoom> {
                        *v = *v + 10;
                        assert_unwind_node(
                            unwind_head(),
                            base,
                            t::word::<u32>(s2_sa),
                            t::word::<u64>(s2_oa),
                            4,
                        );
                        Err(MutexBoom { code: 77 })
                    }) {
                        Ok(v) => v,
                        Err(e) => break 'try_34 Err(e),
                    } {
                        Some(value) => value,
                        None => 0,
                    },
                )
            } {
                Ok(v) => v,
                Err(MutexBoom { code }) => code,
            };
            assert!(err_code == 77 && unwind_head() == base);
            assert_eq!(
                rt::sure(s1.with_mutex(|v| -> Result<_, std::convert::Infallible> { Ok(*v) })),
                6
            );
            assert_eq!(
                rt::sure(s2.with_mutex(|v| -> Result<_, std::convert::Infallible> { Ok(*v) })),
                15
            );
            assert_eq!(Mutex::<u64>::into_inner(m1), 15);
            assert_eq!(Mutex::<u64>::into_inner(m2), 3);
            Shared::<Mutex<u64>>::release_mutex(s1);
            Shared::<Mutex<u64>>::release_mutex(s2);
            Ok(())
        };
        os::tls_set(TLS_EXPORT_DEPTH, saved_depth);
        end_32__
    });
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct WrapU64 {
    pub raw: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct WrapWrapU64 {
    pub inner: WrapU64,
}

#[test]
fn mutex_with_writes_back_scalars_and_copy_scalar_newtypes_via_interior_mut_slot() {
    rt::testing::check(|| {
        // u8
        let mu8 = Mutex::<u8>::new(3);
        assert_eq!(
            rt::sure(mu8.with(|v| -> Result<_, std::convert::Infallible> { Ok(*v) })),
            3
        );
        let mut seen_u8: u8 = 0;
        rt::sure(mu8.with(|v| -> Result<_, std::convert::Infallible> {
            seen_u8 = *v;
            Ok(())
        }));
        assert_eq!(seen_u8, 3);
        rt::sure(mu8.with(|v| -> Result<_, std::convert::Infallible> {
            *v = *v + 7;
            Ok(())
        }));
        assert_eq!(
            rt::sure(mu8.with(|v| -> Result<_, std::convert::Infallible> {
                *v = *v * 2;
                Ok(*v)
            })),
            20
        );
        let eu8: u64 = match mu8.with(|v| -> Result<_, MutexBoom> {
            *v = *v + 5;
            Err(MutexBoom { code: *v as u64 })
        }) {
            Ok(v) => v,
            Err(MutexBoom { code }) => code,
        };
        assert!(eu8 == 25 && !mu8.is_locked() && !mu8.is_held_by_current_task());
        assert_eq!(
            rt::sure(mu8.with(|v| -> Result<_, std::convert::Infallible> { Ok(*v) })),
            25
        );
        assert_eq!(Mutex::<u8>::into_inner(mu8), 25);
        // i32
        let mi32 = Mutex::<i32>::new(-10);
        assert_eq!(
            rt::sure(mi32.with(|v| -> Result<_, std::convert::Infallible> { Ok(*v) })),
            -10
        );
        let mut seen_i32: i32 = 0;
        rt::sure(mi32.with(|v| -> Result<_, std::convert::Infallible> {
            seen_i32 = *v;
            Ok(())
        }));
        assert_eq!(seen_i32, -10);
        rt::sure(mi32.with(|v| -> Result<_, std::convert::Infallible> {
            *v = *v + 4;
            Ok(())
        }));
        assert_eq!(
            rt::sure(mi32.with(|v| -> Result<_, std::convert::Infallible> {
                *v = *v - 11;
                Ok(*v)
            })),
            -17
        );
        let ei32: u64 = match mi32.with(|v| -> Result<_, MutexBoom> {
            *v = 42;
            Err(MutexBoom { code: 11 })
        }) {
            Ok(v) => v,
            Err(MutexBoom { code }) => code,
        };
        assert!(ei32 == 11 && !mi32.is_locked() && !mi32.is_held_by_current_task());
        assert_eq!(
            rt::sure(mi32.with(|v| -> Result<_, std::convert::Infallible> { Ok(*v) })),
            42
        );
        assert_eq!(Mutex::<i32>::into_inner(mi32), 42);
        // u64
        let mu64 = Mutex::<u64>::new(100);
        assert_eq!(
            rt::sure(mu64.with(|v| -> Result<_, std::convert::Infallible> { Ok(*v) })),
            100
        );
        let mut seen_u64: u64 = 0;
        rt::sure(mu64.with(|v| -> Result<_, std::convert::Infallible> {
            seen_u64 = *v;
            Ok(())
        }));
        assert_eq!(seen_u64, 100);
        rt::sure(mu64.with(|v| -> Result<_, std::convert::Infallible> {
            *v = *v + 23;
            Ok(())
        }));
        assert_eq!(
            rt::sure(mu64.with(|v| -> Result<_, std::convert::Infallible> {
                *v = *v * 2;
                Ok(*v)
            })),
            246
        );
        let eu64: u64 = match mu64.with(|v| -> Result<_, MutexBoom> {
            *v = *v + 9;
            Err(MutexBoom { code: *v })
        }) {
            Ok(v) => v,
            Err(MutexBoom { code }) => code,
        };
        assert!(eu64 == 255 && !mu64.is_locked() && !mu64.is_held_by_current_task());
        assert_eq!(
            rt::sure(mu64.with(|v| -> Result<_, std::convert::Infallible> { Ok(*v) })),
            255
        );
        assert_eq!(Mutex::<u64>::into_inner(mu64), 255);
        // f64 (exact binary values)
        let mf64 = Mutex::<f64>::new(1.5f64);
        assert!(
            rt::sure(mf64.with(|v| -> Result<_, std::convert::Infallible> { Ok(*v) })) == 1.5f64
        );
        let mut seen_f64: f64 = 0.0f64;
        rt::sure(mf64.with(|v| -> Result<_, std::convert::Infallible> {
            seen_f64 = *v;
            Ok(())
        }));
        assert!(seen_f64 == 1.5f64);
        rt::sure(mf64.with(|v| -> Result<_, std::convert::Infallible> {
            *v = *v + 2.5f64;
            Ok(())
        }));
        assert!(
            rt::sure(mf64.with(|v| -> Result<_, std::convert::Infallible> {
                *v = *v * 0.5f64;
                Ok(*v)
            })) == 2.0f64
        );
        let ef64: u64 = match mf64.with(|v| -> Result<_, MutexBoom> {
            *v = -7.25f64;
            Err(MutexBoom { code: 64 })
        }) {
            Ok(v) => v,
            Err(MutexBoom { code }) => code,
        };
        assert!(ef64 == 64 && !mf64.is_locked() && !mf64.is_held_by_current_task());
        assert!(
            rt::sure(mf64.with(|v| -> Result<_, std::convert::Infallible> { Ok(*v) })) == -7.25f64
        );
        assert!(Mutex::<f64>::into_inner(mf64) == -7.25f64);
        // 1-field @derive(Copy) scalar newtype
        let mw1 = Mutex::<WrapU64>::new(WrapU64 { raw: 5 });
        assert_eq!(
            rt::sure(mw1.with(|v| -> Result<_, std::convert::Infallible> { Ok(v.raw) })),
            5
        );
        let mut seen_w1: u64 = 0;
        rt::sure(mw1.with(|v| -> Result<_, std::convert::Infallible> {
            seen_w1 = v.raw;
            Ok(())
        }));
        assert_eq!(seen_w1, 5);
        rt::sure(mw1.with(|v| -> Result<_, std::convert::Infallible> {
            v.raw = 19;
            Ok(())
        }));
        assert_eq!(
            rt::sure(mw1.with(|v| -> Result<_, std::convert::Infallible> {
                *v = WrapU64 { raw: v.raw + 1 };
                Ok(v.raw)
            })),
            20
        );
        let ew1: u64 = match mw1.with(|v| -> Result<_, MutexBoom> {
            v.raw = 99;
            Err(MutexBoom { code: v.raw })
        }) {
            Ok(v) => v,
            Err(MutexBoom { code }) => code,
        };
        assert!(ew1 == 99 && !mw1.is_locked() && !mw1.is_held_by_current_task());
        assert_eq!(
            rt::sure(mw1.with(|v| -> Result<_, std::convert::Infallible> { Ok(v.raw) })),
            99
        );
        assert_eq!(Mutex::<WrapU64>::into_inner(mw1).raw, 99);
        // Nested 2-layer @derive(Copy) scalar newtype
        let mw2 = Mutex::<WrapWrapU64>::new(WrapWrapU64 {
            inner: WrapU64 { raw: 8 },
        });
        assert_eq!(
            rt::sure(mw2.with(|v| -> Result<_, std::convert::Infallible> { Ok(v.inner.raw) })),
            8
        );
        let mut seen_w2: u64 = 0;
        rt::sure(mw2.with(|v| -> Result<_, std::convert::Infallible> {
            seen_w2 = v.inner.raw;
            Ok(())
        }));
        assert_eq!(seen_w2, 8);
        rt::sure(mw2.with(|v| -> Result<_, std::convert::Infallible> {
            v.inner.raw = 31;
            Ok(())
        }));
        assert_eq!(
            rt::sure(mw2.with(|v| -> Result<_, std::convert::Infallible> {
                *v = WrapWrapU64 {
                    inner: WrapU64 {
                        raw: v.inner.raw + 2,
                    },
                };
                Ok(v.inner.raw)
            })),
            33
        );
        let ew2: u64 = match mw2.with(|v| -> Result<_, MutexBoom> {
            v.inner.raw = 777;
            Err(MutexBoom { code: v.inner.raw })
        }) {
            Ok(v) => v,
            Err(MutexBoom { code }) => code,
        };
        assert!(ew2 == 777 && !mw2.is_locked() && !mw2.is_held_by_current_task());
        assert_eq!(
            rt::sure(mw2.with(|v| -> Result<_, std::convert::Infallible> { Ok(v.inner.raw) })),
            777
        );
        assert_eq!(Mutex::<WrapWrapU64>::into_inner(mw2).inner.raw, 777);
        Ok(())
    });
}

#[derive(Debug)]
pub(crate) struct MutexLinearHandle {
    pub value: u64,
    pub consumed_a: u64,
}

#[derive(Debug)]
pub(crate) struct MutexLinearOut {
    pub tag: u64,
    pub consumed_a: u64,
}

pub(crate) fn mutex_lin_consume(h: MutexLinearHandle) -> u64 {
    let MutexLinearHandle { value, consumed_a } = h;
    let _ = t::word::<u64>(consumed_a).fetch_add(1, rt::sync::Ordering::AcqRel);
    value
}

pub(crate) fn mutex_lin_out_consume(o: MutexLinearOut) -> u64 {
    let MutexLinearOut { tag, consumed_a } = o;
    let _ = t::word::<u64>(consumed_a).fetch_add(1, rt::sync::Ordering::AcqRel);
    tag
}

#[test]
fn mutexunwindnode_keeps_exact_6_word_layout_and_alignment_under_interior_mut() {
    rt::testing::check(|| {
        assert_eq!(
            std::mem::size_of::<MutexUnwindNode>() as u64,
            MUTEX_NODE_BYTES
        );
        assert_eq!(std::mem::align_of::<MutexUnwindNode>() as u64, 8);
        let node = MutexUnwindNode {
            prev: Atomic::<u64>::new(0x1111),
            state_a: Atomic::<u64>::new(0x2222),
            owner_a: Atomic::<u64>::new(0x3333),
            depth: Atomic::<u64>::new(0x4444),
            wake_a: Atomic::<u64>::new(0x5555),
            wake_b: Atomic::<u64>::new(0x6666),
        };
        let base: Node = t::node(&node);
        assert_eq!(unwind_word(base.addr(), MUTEX_NODE_PREV), 0x1111);
        assert_eq!(unwind_word(base.addr(), MUTEX_NODE_STATE), 0x2222);
        assert_eq!(unwind_word(base.addr(), MUTEX_NODE_OWNER), 0x3333);
        assert_eq!(unwind_word(base.addr(), MUTEX_NODE_DEPTH), 0x4444);
        assert_eq!(unwind_word(base.addr(), MUTEX_NODE_WAKE_A), 0x5555);
        assert_eq!(unwind_word(base.addr(), MUTEX_NODE_WAKE_B), 0x6666);
        Ok(())
    });
}

#[test]
fn mutex_supports_discard_payload_and_return_values_across_all_non_dropping_methods() {
    rt::testing::check(|| {
        let h_drops = Atomic::<u64>::new(0);
        let o_drops = Atomic::<u64>::new(0);
        let h_a = &h_drops;
        let o_a = &o_drops;
        let m = Mutex::<MutexLinearHandle>::new(MutexLinearHandle {
            value: 10,
            consumed_a: os::address(h_a),
        });
        assert!(!m.is_locked() && !m.is_poisoned() && !m.is_held_by_current_task());
        let (read_val, locked_inside, held_inside) = rt::sure(m.with(
            |h: &mut MutexLinearHandle| -> Result<_, std::convert::Infallible> {
                h.value = h.value + 5;
                Ok((h.value, m.is_locked(), m.is_held_by_current_task()))
            },
        ));
        assert!(read_val == 15 && locked_inside && held_inside && !m.is_locked());
        let out1 = rt::sure(m.with(
            |h: &mut MutexLinearHandle| -> Result<_, std::convert::Infallible> {
                h.value = h.value + 7;
                Ok(MutexLinearOut {
                    tag: h.value,
                    consumed_a: os::address(o_a),
                })
            },
        ));
        assert_eq!(mutex_lin_out_consume(out1), 22);
        let out2 = match m.with(|h: &mut MutexLinearHandle| -> Result<_, MutexBoom> {
            h.value = h.value + 8;
            if h.value == 0 {
                return Err(MutexBoom { code: 0 });
            }
            Ok(MutexLinearOut {
                tag: h.value,
                consumed_a: os::address(o_a),
            })
        }) {
            Ok(v) => v,
            Err(MutexBoom { code }) => MutexLinearOut {
                tag: code,
                consumed_a: os::address(o_a),
            },
        };
        assert!(mutex_lin_out_consume(out2) == 30 && !m.is_locked() && !m.is_poisoned());
        let boom = match 'try_35: {
            let out_err = match m.with(|h: &mut MutexLinearHandle| -> Result<_, MutexBoom> {
                h.value = h.value + 4;
                if h.value > 0 {
                    return Err(MutexBoom { code: h.value });
                }
                Ok(MutexLinearOut {
                    tag: 0,
                    consumed_a: os::address(o_a),
                })
            }) {
                Ok(v) => v,
                Err(e) => break 'try_35 Err(e),
            };
            Ok(mutex_lin_out_consume(out_err))
        } {
            Ok(v) => v,
            Err(MutexBoom { code }) => code,
        };
        assert!(boom == 34 && !m.is_locked() && !m.is_poisoned());
        let (sa, oa, _) = mutex_addrs::<MutexLinearHandle>(&m);
        mutex_lock_at(&sa, &oa);
        assert!(m.is_locked() && m.is_held_by_current_task());
        let busy_is_none = match rt::sure(m.try_with(
            |inner: &mut MutexLinearHandle| -> Result<_, std::convert::Infallible> {
                Ok(MutexLinearOut {
                    tag: inner.value,
                    consumed_a: os::address(o_a),
                })
            },
        )) {
            None => true,
            Some(value) => {
                let _ = mutex_lin_out_consume(value);
                false
            }
        };
        mutex_unlock_at(&sa, &oa);
        assert!(busy_is_none && !m.is_locked());
        let tried = rt::sure(m.try_with(
            |h: &mut MutexLinearHandle| -> Result<_, std::convert::Infallible> {
                h.value = h.value + 6;
                Ok(MutexLinearOut {
                    tag: h.value,
                    consumed_a: os::address(o_a),
                })
            },
        ));
        let tried_tag = match tried {
            Some(value) => mutex_lin_out_consume(value),
            None => 0,
        };
        assert!(tried_tag == 40 && !m.is_locked());
        let try_boom = match 'try_36: {
            Ok(
                match match m.try_with(|h: &mut MutexLinearHandle| -> Result<_, MutexBoom> {
                    h.value += 2;
                    if h.value > 0 {
                        return Err(MutexBoom { code: h.value });
                    }
                    Ok(MutexLinearOut {
                        tag: 0,
                        consumed_a: os::address(o_a),
                    })
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_36 Err(e),
                } {
                    Some(value) => mutex_lin_out_consume(value),
                    None => 0,
                },
            )
        } {
            Ok(v) => v,
            Err(MutexBoom { code }) => code,
        };
        assert!(try_boom == 42 && !m.is_locked() && !m.is_poisoned());
        assert_eq!(Atomic::load(&h_drops, rt::sync::Ordering::Acquire), 0);
        let final_h = Mutex::<MutexLinearHandle>::into_inner(m);
        assert_eq!(mutex_lin_consume(final_h), 42);
        assert_eq!(Atomic::<u64>::into_inner(h_drops), 1);
        assert_eq!(Atomic::<u64>::into_inner(o_drops), 3);
        Ok(())
    });
}

#[derive(Debug)]
pub(crate) struct MutexLinearVec {
    pub data: Vec<u8>,
    pub tag: u64,
    pub consumed_a: u64,
}

#[derive(Debug)]
#[repr(align(64))]
pub(crate) struct MutexLinearAlign64 {
    pub value: u64,
    pub consumed_a: u64,
}

pub(crate) fn mutex_lin_vec_new(
    data: Vec<u8>,
    tag: u64,
    consumed_a: &Atomic<u64>,
) -> MutexLinearVec {
    MutexLinearVec {
        data,
        tag,
        consumed_a: os::address(consumed_a),
    }
}

pub(crate) fn mutex_lin_vec_consume(v: MutexLinearVec) -> (u64, u64) {
    let MutexLinearVec {
        data,
        tag,
        consumed_a,
    } = v;
    let _ = t::word::<u64>(consumed_a).fetch_add(1, rt::sync::Ordering::AcqRel);
    (tag, data.len() as u64)
}

pub(crate) fn mutex_lin_align64_new(value: u64, consumed_a: &Atomic<u64>) -> MutexLinearAlign64 {
    MutexLinearAlign64 {
        value,
        consumed_a: os::address(consumed_a),
    }
}

pub(crate) fn mutex_lin_align64_consume(a: MutexLinearAlign64) -> u64 {
    let MutexLinearAlign64 { value, consumed_a } = a;
    let _ = t::word::<u64>(consumed_a).fetch_add(1, rt::sync::Ordering::AcqRel);
    value
}

pub(crate) fn simulate_linear_vec_unwind_after_realloc(
    sa: &Atomic<u32>,
    oa: &Atomic<u64>,
    va: u64,
    contended: bool,
) {
    mutex_lock_at(sa, oa);
    if contended {
        sa.store(MUTEX_LOCKED_CONTENDED, rt::sync::Ordering::Release);
    }
    mutex_poison_at(sa, oa);
    let mut moved_out: MutexLinearVec = t::moved_out::<MutexLinearVec>(va);
    buf_reserve(&mut moved_out.data, 4096);
    moved_out.data.push(0xFE);
    let _ = mutex_lin_vec_consume(moved_out);
}

pub(crate) fn shared_live_lock_release_mutex_with_trap_body() {
    let drops = Atomic::<u64>::new(0);
    let s = Shared::<Mutex<MutexLinearHandle>>::new_mutex(MutexLinearHandle {
        value: 7,
        consumed_a: os::address(&drops),
    });
    let (sa, oa, _va) =
        s.with(|m: &Mutex<MutexLinearHandle>| t::numbers(mutex_addrs::<MutexLinearHandle>(m)));
    mutex_lock_at(t::word::<u32>(sa), t::word::<u64>(oa));
    Shared::<Mutex<MutexLinearHandle>>::release_mutex_with(s, |h: MutexLinearHandle| {
        let _ = mutex_lin_consume(h);
    });
    let _ = Atomic::<u64>::into_inner(drops);
}

pub(crate) fn shared_contended_lock_release_mutex_with_trap_body() {
    let drops = Atomic::<u64>::new(0);
    let s = Shared::<Mutex<MutexLinearHandle>>::new_mutex(MutexLinearHandle {
        value: 9,
        consumed_a: os::address(&drops),
    });
    let (sa, oa, _va) =
        s.with(|m: &Mutex<MutexLinearHandle>| t::numbers(mutex_addrs::<MutexLinearHandle>(m)));
    mutex_lock_at(t::word::<u32>(sa), t::word::<u64>(oa));
    t::word::<u32>(sa).store(MUTEX_LOCKED_CONTENDED, rt::sync::Ordering::Release);
    Shared::<Mutex<MutexLinearHandle>>::release_mutex_with(s, |h: MutexLinearHandle| {
        let _ = mutex_lin_consume(h);
    });
    let _ = Atomic::<u64>::into_inner(drops);
}

pub(crate) fn run_deferred_release_mutex_with(consumed_a: &Atomic<u64>) {
    let s = Shared::<Mutex<MutexLinearHandle>>::new_mutex(MutexLinearHandle {
        value: 51,
        consumed_a: os::address(consumed_a),
    });
    {
        rt::sure(s.with_mutex(
            |h: &mut MutexLinearHandle| -> Result<_, std::convert::Infallible> {
                h.value = h.value + 9;
                Ok(())
            },
        ));
    }
    Shared::release_mutex_with(s, |h: MutexLinearHandle| {
        let _ = mutex_lin_consume(h);
    });
}

#[test]
fn shared_release_mutex_with_disposes_linear_inner_t_once_on_the_last_release() {
    rt::testing::check(|| {
        let drops = Atomic::<u64>::new(0);
        let drops_a = &drops;
        let s1 = Shared::<Mutex<MutexLinearVec>>::new_mutex(mutex_lin_vec_new(
            vec![0x2A; 4],
            10,
            drops_a,
        ));
        let s2 = s1.share();
        let s3 = s2.share();
        assert_eq!(s1.strong_count(), 3);
        rt::sure(s1.with_mutex(
            |v: &mut MutexLinearVec| -> Result<_, std::convert::Infallible> {
                v.tag = v.tag + 15;
                v.data.push(0x2B);
                Ok(())
            },
        ));
        rt::sure(s2.with_mutex(
            |v: &mut MutexLinearVec| -> Result<_, std::convert::Infallible> {
                v.tag = v.tag + 17;
                v.data.push(0x2C);
                Ok(())
            },
        ));
        let mut calls: u64 = 0;
        let mut seen_tag: u64 = 0;
        let mut seen_len: u64 = 0;
        // Non-final releases (3 -> 2 -> 1) must not call `drop_value`.
        Shared::<Mutex<MutexLinearVec>>::release_mutex_with(s1, |v: MutexLinearVec| {
            let _ = mutex_lin_vec_consume(v);
            calls = calls + 1;
        });
        assert!(
            calls == 0
                && Atomic::load(&drops, rt::sync::Ordering::Acquire) == 0
                && s2.strong_count() == 2
        );
        Shared::release_mutex_with(s2, |v| {
            let _ = mutex_lin_vec_consume(v);
            calls = calls + 1;
        });
        assert!(
            calls == 0
                && Atomic::load(&drops, rt::sync::Ordering::Acquire) == 0
                && s3.strong_count() == 1
        );
        // Final release (1 -> 0) unwraps, frees the box, and calls `drop_value` once with the moved value.
        let mut seen_bytes_ok = false;
        Shared::<Mutex<MutexLinearVec>>::release_mutex_with(s3, |v: MutexLinearVec| {
            seen_bytes_ok = v.data[0] == 0x2A && v.data[4] == 0x2B && v.data[5] == 0x2C;
            let (t, n) = mutex_lin_vec_consume(v);
            seen_tag = t;
            seen_len = n;
            calls = calls + 1;
        });
        assert!(calls == 1 && seen_bytes_ok && seen_tag == 42 && seen_len == 6);
        assert_eq!(Atomic::load(&drops, rt::sync::Ordering::Acquire), 1);
        // Wide-aligned (64-byte) linear payload.
        assert_eq!(std::mem::align_of::<MutexLinearAlign64>() as u64, 64);
        let w = Shared::<Mutex<MutexLinearAlign64>>::new_mutex(mutex_lin_align64_new(99, drops_a));
        let mut seen_wide: u64 = 0;
        Shared::<Mutex<MutexLinearAlign64>>::release_mutex_with(w, |a: MutexLinearAlign64| {
            seen_wide = mutex_lin_align64_consume(a);
        });
        assert!(seen_wide == 99 && Atomic::load(&drops, rt::sync::Ordering::Acquire) == 2);
        // Works cleanly with `defer` and inferred type argument.
        run_deferred_release_mutex_with(drops_a);
        assert_eq!(Atomic::<u64>::into_inner(drops), 3);
        Ok(())
    });
}

#[test]
fn shared_release_mutex_with_reclaims_poisoned_boxes_without_invoking_cleanup_or_double_dropping_and_traps_on_live_locks()
 {
    rt::testing::check(|| {
        for round in 0u64..16 {
            let contended = (round % 2) == 1;
            // Heap-owning linear struct across two clones: clone poisons and releases, final clone frees box only.
            let drops = Atomic::<u64>::new(0);
            let drops_a = &drops;
            let s1 = Shared::<Mutex<MutexLinearVec>>::new_mutex(mutex_lin_vec_new(
                vec![0x5A; 32],
                round,
                drops_a,
            ));
            let s2 = s1.share();
            let (sa, oa, va) =
                s2.with(|m: &Mutex<MutexLinearVec>| t::numbers(mutex_addrs::<MutexLinearVec>(m)));
            simulate_linear_vec_unwind_after_realloc(
                t::word::<u32>(sa),
                t::word::<u64>(oa),
                va,
                contended,
            );
            assert_eq!(
                t::word::<u32>(sa).load(rt::sync::Ordering::Acquire),
                MUTEX_POISONED
            );
            let mut calls: u64 = 0;
            Shared::<Mutex<MutexLinearVec>>::release_mutex_with(s2, |v: MutexLinearVec| {
                let _ = mutex_lin_vec_consume(v);
                calls = calls + 1;
            });
            assert!(calls == 0 && s1.strong_count() == 1);
            Shared::<Mutex<MutexLinearVec>>::release_mutex_with(s1, |v: MutexLinearVec| {
                let _ = mutex_lin_vec_consume(v);
                calls = calls + 1;
            });
            assert!(calls == 0 && Atomic::<u64>::into_inner(drops) == 1);
            // Heap-owning Vec<u8> across two clones.
            let v1: Shared<Mutex<Vec<u8>>> = Shared::<Mutex<Vec<u8>>>::new_mutex(vec![0x4C; 32]);
            let v2 = v1.share();
            let (vsa, voa, vva) =
                v2.with(|m: &Mutex<Vec<u8>>| t::numbers(mutex_addrs::<Vec<u8>>(m)));
            simulate_unwind_after_realloc(t::word::<u32>(vsa), t::word::<u64>(voa), vva);
            let mut vec_calls: u64 = 0;
            Shared::<Mutex<Vec<u8>>>::release_mutex_with(v2, |_buf: Vec<u8>| {
                vec_calls = vec_calls + 1;
            });
            Shared::<Mutex<Vec<u8>>>::release_mutex_with(v1, |_buf: Vec<u8>| {
                vec_calls = vec_calls + 1;
            });
            assert_eq!(vec_calls, 0);
            // Wide-aligned linear payload poisoned on the sole reference.
            let w_drops = Atomic::<u64>::new(0);
            let w = Shared::<Mutex<MutexLinearAlign64>>::new_mutex(mutex_lin_align64_new(
                round, &w_drops,
            ));
            let (wsa, woa, wva) = w.with(|m: &Mutex<MutexLinearAlign64>| {
                t::numbers(mutex_addrs::<MutexLinearAlign64>(m))
            });
            mutex_lock_at(t::word::<u32>(wsa), t::word::<u64>(woa));
            mutex_poison_at(t::word::<u32>(wsa), t::word::<u64>(woa));
            let moved_w: MutexLinearAlign64 = t::moved_out::<MutexLinearAlign64>(wva);
            let _ = mutex_lin_align64_consume(moved_w);
            let mut w_calls: u64 = 0;
            Shared::<Mutex<MutexLinearAlign64>>::release_mutex_with(w, |a: MutexLinearAlign64| {
                let _ = mutex_lin_align64_consume(a);
                w_calls = w_calls + 1;
            });
            assert!(w_calls == 0 && Atomic::<u64>::into_inner(w_drops) == 1);
        }
        {
            rt::testing::expect_trap(shared_live_lock_release_mutex_with_trap_body);
            rt::testing::expect_trap(shared_contended_lock_release_mutex_with_trap_body);
            Ok(())
        }
    });
}

pub(crate) fn mutex_no_hint_poisoned_entry_trap_body() {
    let s = Shared::<Mutex<u64>>::new_mutex(1);
    let (sa, oa, _va) = s.with(|m: &Mutex<u64>| t::numbers(mutex_addrs::<u64>(m)));
    mutex_poison_at(t::word::<u32>(sa), t::word::<u64>(oa));
    mutex_lock_no_hint_at(t::word::<u32>(sa), t::word::<u64>(oa));
    Shared::<Mutex<u64>>::release_mutex(s);
}

pub(crate) fn mutex_no_hint_reentry_trap_body() {
    let m = Mutex::<u64>::new(1);
    let (sa, oa, _va) = mutex_addrs::<u64>(&m);
    mutex_lock_no_hint_at(&sa, &oa);
    mutex_lock_no_hint_at(&sa, &oa);
    mutex_unlock_at(&sa, &oa);
    let _ = Mutex::<u64>::into_inner(m);
}

pub(crate) fn mutex_no_hint_poisoned_while_parked_trap_body() {
    let s = Shared::<Mutex<u64>>::new_mutex(1);
    let held = Atomic::<u32>::new(0);
    let nap = Atomic::<u32>::new(0);
    let (sa, oa, _va) = s.with(|m: &Mutex<u64>| t::numbers(mutex_addrs::<u64>(m)));
    let held_a = &held;
    let nap_a = &nap;
    rt::tasks::scope(|scope_39__| {
        let f = scope_39__.fork(move || -> Result<_, std::convert::Infallible> {
            mutex_lock_at(t::word::<u32>(sa), t::word::<u64>(oa));
            held_a.store(1, rt::sync::Ordering::Release);
            for _ in 0u64..1000 {
                if t::word::<u32>(sa).load(rt::sync::Ordering::Acquire) == MUTEX_LOCKED_CONTENDED {
                    break;
                }
                park_u32_timeout(nap_a, 0, 1_000_000, 0);
            }
            park_u32_timeout(nap_a, 0, 10_000_000, 0);
            mutex_poison_at(t::word::<u32>(sa), t::word::<u64>(oa));
            Ok(())
        });
        while held_a.load(rt::sync::Ordering::Acquire) == 0 {
            park_u32_timeout(nap_a, 0, 100_000, 0);
        }
        mutex_lock_no_hint_at(t::word::<u32>(sa), t::word::<u64>(oa));
        let _ = f.join();
    });
    let _ = Atomic::<u32>::into_inner(held);
    let _ = Atomic::<u32>::into_inner(nap);
    Shared::<Mutex<u64>>::release_mutex(s);
}

#[test]
fn mutex_lock_no_hint_at_traps_on_poisoned_and_same_thread_re_entered_locks() {
    rt::testing::check(|| {
        rt::testing::expect_trap_msg("std.sync.mutex_trap_unrecoverable", || {
            mutex_no_hint_poisoned_entry_trap_body();
        });
        rt::testing::expect_trap_msg("std.sync.mutex_trap_deadlock", || {
            mutex_no_hint_reentry_trap_body();
        });
        if mutex_pool_n(2) >= 2 {
            rt::testing::expect_trap_msg("std.sync.mutex_trap_unrecoverable", || {
                mutex_no_hint_poisoned_while_parked_trap_body();
            });
        };
        Ok(())
    });
}

pub(crate) fn mutex_eq_same<T: PartialEq>(lock: &Mutex<u64>, a: &T, b: &T) -> bool {
    rt::sure(lock.with(|_calls| -> Result<_, std::convert::Infallible> { Ok(a == b) }))
}

pub(crate) fn mutex_eq_same_locked<T: Portable + PartialEq>(lock: &Mutex<T>, want: &T) -> bool {
    rt::sure(lock.with(|cur: &mut T| -> Result<_, std::convert::Infallible> { Ok(*cur == *want) }))
}

pub(crate) fn mutex_eq_same_opt<T: PartialEq>(
    lock: &Mutex<u64>,
    a: &Option<T>,
    b: &Option<T>,
) -> bool {
    rt::sure(lock.with(|_calls| -> Result<_, std::convert::Infallible> { Ok(a == b) }))
}

pub(crate) fn mutex_accept_storable<T>(_x: &T) -> bool {
    true
}

pub(crate) fn mutex_check_storable<T>(lock: &Mutex<u64>, a: &T) -> bool {
    rt::sure(lock.with(|_calls| -> Result<_, std::convert::Infallible> {
        Ok(mutex_accept_storable::<T>(a))
    }))
}

pub(crate) fn mutex_push_storable<T: Portable>(lock: &Mutex<Vec<T>>, item: T) -> u64 {
    rt::sure(lock.with(
        |items: &mut Vec<T>| -> Result<_, std::convert::Infallible> {
            items.push(item);
            Ok(items.len() as u64)
        },
    ))
}

pub(crate) fn mutex_swap_storable<T: Portable>(lock: &Mutex<T>, next: T) -> T {
    rt::sure(
        lock.with(|cur: &mut T| -> Result<_, std::convert::Infallible> {
            Ok(std::mem::replace(cur, next))
        }),
    )
}

pub(crate) fn mutex_flag_storable<T: PartialEq>(lock: &Mutex<u64>, a: &T, b: &T) -> bool {
    let mut matched = false;
    rt::sure(lock.with(|_calls| -> Result<_, std::convert::Infallible> {
        {
            matched = a == b;
            Ok(())
        }
    }));
    matched
}

#[test]
fn mutex_with_accepts_generic_eq_and_storable_bounds_direct_nested_and_non_copy() {
    rt::testing::check(|| {
        let lock = Mutex::<u64>::new(0);
        assert!(mutex_eq_same::<u64>(&lock, &2, &2));
        assert!(!mutex_eq_same::<u64>(&lock, &2, &3));
        assert!(mutex_eq_same_opt::<u64>(&lock, &Some(9), &Some(9)));
        assert!(!mutex_eq_same_opt::<u64>(&lock, &Some(9), &None));
        assert!(mutex_eq_same::<Str>(
            &lock,
            &Str::lit("alpha"),
            &Str::lit("alpha")
        ));
        assert!(!mutex_eq_same_opt::<Str>(
            &lock,
            &Some(Str::lit("alpha")),
            &None
        ));
        assert!(mutex_check_storable::<u64>(&lock, &4));
        assert!(mutex_check_storable::<Str>(&lock, &Str::lit("alpha")));
        assert!(mutex_flag_storable::<u64>(&lock, &5, &5));
        let _ = Mutex::<u64>::into_inner(lock);
        let typed = Mutex::<u64>::new(11);
        assert!(mutex_eq_same_locked::<u64>(&typed, &11));
        assert!(!mutex_eq_same_locked::<u64>(&typed, &12));
        let _ = Mutex::<u64>::into_inner(typed);
        let slock = Mutex::<Str>::new(Str::lit("alpha"));
        assert!(mutex_eq_same_locked::<Str>(&slock, &Str::lit("alpha")));
        assert!(!mutex_eq_same_locked::<Str>(&slock, &Str::lit("beta")));
        assert_eq!(
            &*mutex_swap_storable::<Str>(&slock, Str::lit("beta")),
            "alpha"
        );
        assert_eq!(&*Mutex::<Str>::into_inner(slock), "beta");
        let vlock: Mutex<Vec<u64>> = Mutex::<Vec<u64>>::new(Vec::new());
        assert_eq!(mutex_push_storable::<u64>(&vlock, 42), 1);
        let items = Mutex::<Vec<u64>>::into_inner(vlock);
        assert!(items.len() == 1 && items[0] == 42);
        let svlock = Mutex::<Vec<Str>>::new(Vec::new());
        assert_eq!(mutex_push_storable::<Str>(&svlock, Str::lit("one")), 1);
        let sitems = Mutex::<Vec<Str>>::into_inner(svlock);
        assert!(sitems.len() == 1 && sitems[0] == "one");
        Ok(())
    });
}

pub(crate) fn mutex_raw_poisoned_entry_trap_body() {
    let word = Atomic::new(MUTEX_POISONED);
    let wa = &word;
    mutex_lock_raw(wa);
    let _ = Atomic::into_inner(word);
}

pub(crate) fn mutex_raw_poisoned_while_parked_trap_body() {
    let word = Atomic::new(MUTEX_UNLOCKED);
    let held = Atomic::<u32>::new(0);
    let nap = Atomic::<u32>::new(0);
    let wa = &word;
    let held_a = &held;
    let nap_a = &nap;
    rt::tasks::scope(|scope_42__| {
        let f = scope_42__.fork(move || -> Result<_, std::convert::Infallible> {
            mutex_lock_raw(wa);
            held_a.store(1, rt::sync::Ordering::Release);
            for _ in 0u64..1000 {
                if wa.load(rt::sync::Ordering::Acquire) == MUTEX_LOCKED_CONTENDED {
                    break;
                }
                park_u32_timeout_raw(nap_a, 0, 1_000_000);
            }
            park_u32_timeout_raw(nap_a, 0, 10_000_000);
            let _ = wa.swap(MUTEX_POISONED, rt::sync::Ordering::AcqRel);
            os::wake_all(wa);
            Ok(())
        });
        while held_a.load(rt::sync::Ordering::Acquire) == 0 {
            park_u32_timeout_raw(nap_a, 0, 100_000);
        }
        mutex_lock_raw(wa);
        let _ = f.join();
    });
    let _ = Atomic::into_inner(nap);
    let _ = Atomic::into_inner(held);
    let _ = Atomic::into_inner(word);
}

#[test]
fn mutex_lock_raw_traps_on_poisoned_locks_at_entry_and_while_parked() {
    rt::testing::check(|| {
        rt::testing::expect_trap_msg("std.sync.mutex_trap_unrecoverable", || {
            mutex_raw_poisoned_entry_trap_body();
        });
        if mutex_pool_n(2) >= 2 {
            rt::testing::expect_trap_msg("std.sync.mutex_trap_unrecoverable", || {
                mutex_raw_poisoned_while_parked_trap_body();
            });
        };
        Ok(())
    });
}

#[test]
fn mutex_unwind_raw_skips_tls_linking_at_depth_0_and_links_a_self_owned_node_when_depth_0() {
    rt::testing::check(|| {
        let word = Atomic::new(MUTEX_UNLOCKED);
        let wa = &word;
        mutex_lock_raw(wa);
        let base = unwind_head();
        let saved_depth = unwind_depth();
        let end_45__ = {
            os::tls_set(TLS_EXPORT_DEPTH, 0);
            let at_zero = rt::sure(mutex_unwind_raw(
                wa,
                || -> Result<_, std::convert::Infallible> { Ok(unwind_head()) },
            ));
            assert!(
                at_zero == base
                    && unwind_head() == base
                    && word.load(rt::sync::Ordering::Acquire) == MUTEX_LOCKED
            );
            os::tls_set(TLS_EXPORT_DEPTH, 3);
            let (h, prev, st, owner, depth, wakes) = rt::sure(mutex_unwind_raw(
                wa,
                || -> Result<_, std::convert::Infallible> {
                    let cur = unwind_head();
                    assert!(cur != 0 && cur != base);
                    Ok((
                        cur,
                        unwind_word(cur, MUTEX_NODE_PREV),
                        unwind_word(cur, MUTEX_NODE_STATE),
                        unwind_word(cur, MUTEX_NODE_OWNER),
                        unwind_word(cur, MUTEX_NODE_DEPTH),
                        unwind_word(cur, MUTEX_NODE_WAKE_A) | unwind_word(cur, MUTEX_NODE_WAKE_B),
                    ))
                },
            ));
            assert!(prev == base && st == os::address(wa));
            assert!(owner == h + MUTEX_NODE_OWNER && depth == 3 && wakes == 0);
            assert!(
                unwind_head() == base && word.load(rt::sync::Ordering::Acquire) == MUTEX_LOCKED
            );
            let code = match mutex_unwind_raw::<_, u64>(wa, || -> Result<_, MutexBoom> {
                assert!(unwind_head() != base);
                Err(MutexBoom { code: 7 })
            }) {
                Ok(v) => v,
                Err(MutexBoom { code }) => code,
            };
            assert!(
                code == 7
                    && unwind_head() == base
                    && word.load(rt::sync::Ordering::Acquire) == MUTEX_LOCKED
            );
            mutex_unlock_raw(wa);
            assert_eq!(Atomic::into_inner(word), MUTEX_UNLOCKED);
            Ok(())
        };
        os::tls_set(TLS_EXPORT_DEPTH, saved_depth);
        end_45__
    });
}
