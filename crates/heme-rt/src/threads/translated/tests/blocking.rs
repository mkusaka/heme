use crate::threads::translated::os;
#[allow(unused_imports)]
use crate::threads::translated::tests::shim3::{cgroup_fifo_sys, rt, *};
use crate::threads::translated::*;
use crate::threads::translated::{BlockKind, BlockToken};

pub(crate) fn rtb_zero_buf(bytes: u64) -> u64 {
    let p: u64 = os::rt_alloc(bytes);
    assert!(p != 0);
    for i in 0..(bytes >> 3u64) {
        // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
        unsafe { Word::at(p + (i << 3u64)) }.r64().set(0);
    }
    p
}

pub(crate) fn rtb_make_node(next: u64, live: u64, gen_: u64) -> u64 {
    let n: u64 = rtb_zero_buf(BLK_NODE_ENV + JOB_INLINE);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(n + BLK_NODE_NEXT) }.r64().set(next);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(n + BLK_NODE_LIVE) }.r64().set(live);
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    unsafe { Word::at(n + BLK_NODE_GEN) }.r64().set(gen_);
    n
}

pub(crate) fn rtb_done_wake(page: Page) -> u32 {
    page.w32(BLK_DONE_WAKE_OFF).load(rt::sync::Ordering::SeqCst)
}

pub(crate) fn rtb_waiters(page: Page) -> u32 {
    page.w32(BLK_WAITERS_OFF).load(rt::sync::Ordering::SeqCst)
}

pub(crate) fn rtb_lock_clean(page: Page) -> bool {
    page.w32(BLK_LOCK_OFF).load(rt::sync::Ordering::Acquire) == 0
        && pool_ld(page.word(BLK_OWNER_OFF)) == 0
}

pub(crate) fn rtb_exited_zero(status: i32) -> bool {
    (status & 127) == 0 && ((status >> 8i32) & 255) == 0
}

pub(crate) fn rtb_child_fail(code: i32) {
    rt::raw::sys::proc_sys::_exit(code);
}

#[test]
fn blocking_done_decrements_live_without_mapping_pool_page_when_root_pool_page_is_zero() {
    rt::testing::check(|| {
        let live: u64 = rtb_zero_buf(8);
        let end_2__ = 'defer_2: {
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            unsafe { Word::at(live) }
                .r64()
                .store((7u64 << 32u64) | 2, rt::sync::Ordering::SeqCst);
            blocking_done_at(Page::NONE, live);
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            assert_eq!(
                unsafe { Word::at(live) }
                    .r64()
                    .load(rt::sync::Ordering::SeqCst),
                ((7u64 << 32u64) | 1)
            );
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            unsafe { Word::at(live) }
                .r64()
                .store((5u64 << 32u64) | 2, rt::sync::Ordering::SeqCst);
            let status: i32 = match rt::test::run_child(|| {
                if os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::Acquire) != 0 {
                    os::root(ROOT_POOL_PAGE).store(0, rt::sync::Ordering::SeqCst);
                    os::tls_set(TLS_POOL_SLOT_PAGE, 0);
                }
                blocking_done(live);
                // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
                if unsafe { Word::at(live) }
                    .r64()
                    .load(rt::sync::Ordering::SeqCst)
                    != ((5u64 << 32u64) | 1)
                {
                    rtb_child_fail(81);
                }
                if os::root(ROOT_POOL_PAGE).load(rt::sync::Ordering::SeqCst) != 0 {
                    rtb_child_fail(82);
                }
            }) {
                Ok(v) => v,
                Err(e) => break 'defer_2 Err(e.into()),
            };
            assert!(rtb_exited_zero(status));
            Ok(())
        };
        os::rt_free(live);
        end_2__
    });
}

#[test]
fn blocking_wake_waiters_at_wraps_u32_max_without_trapping_and_skips_when_no_waiters() {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(rtb_zero_buf(POOL_PAGE_BYTES)) };
        let end_3__ = {
            page.w32(BLK_WAITERS_OFF)
                .store(0, rt::sync::Ordering::SeqCst);
            page.w32(BLK_DONE_WAKE_OFF)
                .store(0xFFFF_FFFF, rt::sync::Ordering::SeqCst);
            blocking_wake_waiters_at(page);
            assert_eq!(rtb_done_wake(page), 0xFFFF_FFFF);
            page.w32(BLK_WAITERS_OFF)
                .store(1, rt::sync::Ordering::SeqCst);
            blocking_wake_waiters_at(page);
            assert_eq!(rtb_done_wake(page), 0);
            blocking_wake_waiters_at(page);
            assert_eq!(rtb_done_wake(page), 1);
            Ok(())
        };
        os::rt_free(page.addr());
        end_3__
    });
}

#[test]
fn blocking_abort_spawn_at_wakes_once_on_unlink_without_starvation_and_clears_spawn_fail_when_q_idle()
 {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(rtb_zero_buf(POOL_PAGE_BYTES)) };
        let live: u64 = rtb_zero_buf(8);
        let end_4__ = {
            page.w32(BLK_WAITERS_OFF)
                .store(1, rt::sync::Ordering::SeqCst);
            // Unlink last queued node (`q: 1 -> 0 == idle`): clears stale spawn-fail and wakes once even when !starved.
            let n1: u64 = rtb_make_node(0, live, 1);
            pool_st(page.word(BLK_HEAD_OFF), n1);
            pool_st(page.word(BLK_TAIL_OFF), n1);
            pool_st(page.word(BLK_QUEUED_OFF), 1);
            pool_st(page.word(BLK_TOTAL_OFF), 2);
            pool_st(page.word(BLK_IDLE_OFF), 0);
            pool_st(page.word(BLK_SPAWN_FAIL_OFF), 1);
            let done0: u32 = rtb_done_wake(page);
            // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
            assert!(!blocking_abort_spawn_at(
                page,
                unsafe { BlkNode::at(n1) },
                1
            ));
            assert_eq!(pool_ld(page.word(BLK_QUEUED_OFF)), 0);
            assert!(
                pool_ld(page.word(BLK_SPAWN_FAIL_OFF)) == 0 && !blocking_starved_at_locked(page)
            );
            assert_eq!(rtb_done_wake(page), done0 + 1);
            assert!(rtb_lock_clean(page));
            // Unlink drops `q: 2 -> 1 == idle`: clears stale spawn-fail and wakes once.
            let n_sib: u64 = rtb_make_node(0, live, 3);
            let end_5__ = {
                let n2: u64 = rtb_make_node(n_sib, live, 2);
                pool_st(page.word(BLK_HEAD_OFF), n2);
                pool_st(page.word(BLK_TAIL_OFF), n_sib);
                pool_st(page.word(BLK_QUEUED_OFF), 2);
                pool_st(page.word(BLK_TOTAL_OFF), 2);
                pool_st(page.word(BLK_IDLE_OFF), 1);
                pool_st(page.word(BLK_SPAWN_FAIL_OFF), 1);
                let done1: u32 = rtb_done_wake(page);
                // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
                assert!(!blocking_abort_spawn_at(
                    page,
                    unsafe { BlkNode::at(n2) },
                    2
                ));
                assert!(
                    pool_ld(page.word(BLK_QUEUED_OFF)) == 1
                        && pool_ld(page.word(BLK_HEAD_OFF)) == n_sib
                );
                assert!(
                    pool_ld(page.word(BLK_SPAWN_FAIL_OFF)) == 0
                        && !blocking_starved_at_locked(page)
                );
                assert_eq!(rtb_done_wake(page), done1 + 1);
                assert!(rtb_lock_clean(page));
                // Both `starved` and `unlinked` (`q: 2 -> 1 > idle`): keeps spawn-fail = 1 and wakes once, not twice.
                let n3: u64 = rtb_make_node(n_sib, live, 4);
                pool_st(page.word(BLK_HEAD_OFF), n3);
                pool_st(page.word(BLK_TAIL_OFF), n_sib);
                pool_st(page.word(BLK_QUEUED_OFF), 2);
                pool_st(page.word(BLK_TOTAL_OFF), BLOCKING_DEFAULT_CAP);
                pool_st(page.word(BLK_IDLE_OFF), 0);
                pool_st(page.word(BLK_SPAWN_FAIL_OFF), 1);
                let done2: u32 = rtb_done_wake(page);
                // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
                assert!(!blocking_abort_spawn_at(
                    page,
                    unsafe { BlkNode::at(n3) },
                    4
                ));
                assert!(
                    pool_ld(page.word(BLK_QUEUED_OFF)) == 1
                        && pool_ld(page.word(BLK_HEAD_OFF)) == n_sib
                );
                assert!(
                    pool_ld(page.word(BLK_SPAWN_FAIL_OFF)) == 1 && blocking_starved_at_locked(page)
                );
                assert_eq!(rtb_done_wake(page), done2 + 1);
                assert!(rtb_lock_clean(page));
                // Empty queue (`q0 == 0 == idle`, already popped): clears stale spawn-fail without spurious wake.
                pool_st(page.word(BLK_HEAD_OFF), 0);
                pool_st(page.word(BLK_TAIL_OFF), 0);
                pool_st(page.word(BLK_QUEUED_OFF), 0);
                pool_st(page.word(BLK_TOTAL_OFF), 2);
                pool_st(page.word(BLK_IDLE_OFF), 0);
                pool_st(page.word(BLK_SPAWN_FAIL_OFF), 1);
                let done3: u32 = rtb_done_wake(page);
                // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
                assert!(blocking_abort_spawn_at(
                    page,
                    unsafe { BlkNode::at(n_sib) },
                    99
                ));
                assert_eq!(pool_ld(page.word(BLK_SPAWN_FAIL_OFF)), 0);
                assert_eq!(rtb_done_wake(page), done3);
                assert!(rtb_lock_clean(page));
                Ok(())
            };
            os::rt_free(n_sib);
            end_5__
        };
        {
            os::rt_free(live);
            os::rt_free(page.addr());
        }
        end_4__
    });
}

#[test]
fn blocking_take_own_at_wakes_only_external_waiters_and_clears_spawn_fail_only_when_q_idle() {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(rtb_zero_buf(POOL_PAGE_BYTES)) };
        let live: u64 = rtb_zero_buf(8);
        let n1: u64 = rtb_make_node(0, live, 1);
        let n2: u64 = rtb_make_node(0, live, 2);
        let n3: u64 = rtb_make_node(0, live, 3);
        let end_6__ = {
            // Not starved: returns 0 without dropping waiter registration or waking.
            pool_st(page.word(BLK_HEAD_OFF), n1);
            pool_st(page.word(BLK_TAIL_OFF), n1);
            pool_st(page.word(BLK_QUEUED_OFF), 1);
            pool_st(page.word(BLK_TOTAL_OFF), 1);
            pool_st(page.word(BLK_IDLE_OFF), 0);
            pool_st(page.word(BLK_SPAWN_FAIL_OFF), 0);
            page.w32(BLK_WAITERS_OFF)
                .store(2, rt::sync::Ordering::SeqCst);
            let done0: u32 = rtb_done_wake(page);
            assert!(blocking_take_own_at(page, live).is_none());
            assert!(
                rtb_waiters(page) == 2
                    && rtb_done_wake(page) == done0
                    && pool_ld(page.word(BLK_QUEUED_OFF)) == 1
            );
            // Lone helper (`waiters: 1 -> 0`): no self-wake; clears spawn-fail since `q: 1 -> 0 == idle`.
            pool_st(page.word(BLK_TOTAL_OFF), BLOCKING_DEFAULT_CAP);
            pool_st(page.word(BLK_SPAWN_FAIL_OFF), 1);
            page.w32(BLK_WAITERS_OFF)
                .store(1, rt::sync::Ordering::SeqCst);
            assert!(blocking_take_own_at(page, live).addr() == n1);
            assert!(rtb_waiters(page) == 0 && rtb_done_wake(page) == done0);
            assert!(
                pool_ld(page.word(BLK_QUEUED_OFF)) == 0
                    && pool_ld(page.word(BLK_SPAWN_FAIL_OFF)) == 0
            );
            assert!(rtb_lock_clean(page));
            // External waiter (`waiters: 2 -> 1`), `q: 2 -> 1 > idle`: wakes once, keeps spawn-fail = 1.
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            unsafe { Word::at(n1 + BLK_NODE_NEXT) }.r64().set(n2);
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            unsafe { Word::at(n2 + BLK_NODE_NEXT) }.r64().set(0);
            pool_st(page.word(BLK_HEAD_OFF), n1);
            pool_st(page.word(BLK_TAIL_OFF), n2);
            pool_st(page.word(BLK_QUEUED_OFF), 2);
            pool_st(page.word(BLK_IDLE_OFF), 0);
            pool_st(page.word(BLK_SPAWN_FAIL_OFF), 1);
            page.w32(BLK_WAITERS_OFF)
                .store(2, rt::sync::Ordering::SeqCst);
            assert!(blocking_take_own_at(page, live).addr() == n1);
            assert!(rtb_waiters(page) == 1 && rtb_done_wake(page) == done0 + 1);
            assert!(
                pool_ld(page.word(BLK_QUEUED_OFF)) == 1
                    && pool_ld(page.word(BLK_SPAWN_FAIL_OFF)) == 1
            );
            assert!(rtb_lock_clean(page));
            // External waiter (`waiters: 2 -> 1`), `q: 2 -> 1 == idle`: wakes once and clears spawn-fail.
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            unsafe { Word::at(n2 + BLK_NODE_NEXT) }.r64().set(n3);
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            unsafe { Word::at(n3 + BLK_NODE_NEXT) }.r64().set(0);
            pool_st(page.word(BLK_HEAD_OFF), n2);
            pool_st(page.word(BLK_TAIL_OFF), n3);
            pool_st(page.word(BLK_QUEUED_OFF), 2);
            pool_st(page.word(BLK_IDLE_OFF), 1);
            pool_st(page.word(BLK_SPAWN_FAIL_OFF), 1);
            page.w32(BLK_WAITERS_OFF)
                .store(2, rt::sync::Ordering::SeqCst);
            assert!(blocking_take_own_at(page, live).addr() == n2);
            assert!(rtb_waiters(page) == 1 && rtb_done_wake(page) == done0 + 2);
            assert!(
                pool_ld(page.word(BLK_QUEUED_OFF)) == 1
                    && pool_ld(page.word(BLK_SPAWN_FAIL_OFF)) == 0
            );
            assert!(rtb_lock_clean(page));
            Ok(())
        };
        {
            os::rt_free(n3);
            os::rt_free(n2);
            os::rt_free(n1);
            os::rt_free(live);
            os::rt_free(page.addr());
        }
        end_6__
    });
}

pub(crate) fn rtb_help_own_probe(page: Page) -> (u32, u32, u64) {
    (
        rtb_waiters(page),
        rtb_done_wake(page),
        pool_ld(page.word(BLK_SPAWN_FAIL_OFF)),
    )
}

pub(crate) fn rtb_help_own_child() {
    os::root(ROOT_POOL_PAGE).store(0, rt::sync::Ordering::SeqCst);
    os::tls_set(TLS_POOL_SLOT_PAGE, 0);
    let page: Page = pool_page();
    if page.is_none() {
        rtb_child_fail(80);
    }
    mutex_lock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
    pool_st(page.word(BLK_TOTAL_OFF), BLOCKING_DEFAULT_CAP);
    pool_st(page.word(BLK_IDLE_OFF), 0);
    pool_st(page.word(BLK_SPAWN_FAIL_OFF), 1);
    mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
    // 1. Lone helper: no wake bump inside inline job body, spawn-fail cleared.
    let mut done_after_lone: u32 = 0;
    let lone: (u32, u32, u64) = {
        let off__ = os::off_pool();
        rt::tasks::scope(|scope_7__| {
            let t = scope_7__.fork(move || -> Result<_, std::convert::Infallible> {
                Ok(rtb_help_own_probe(page))
            });
            done_after_lone = rtb_done_wake(page);
            match t.join() {
                Ok(v) => v,
                Err(_) => (99, 99, 99),
            }
        })
    };
    if lone.0 != 0 || lone.1 != done_after_lone || lone.2 != 0 {
        rtb_child_fail(81);
    }
    // 2. External waiter registered: wake bump already happened before job body starts.
    mutex_lock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
    pool_st(page.word(BLK_SPAWN_FAIL_OFF), 1);
    mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
    page.w32(BLK_WAITERS_OFF)
        .store(1, rt::sync::Ordering::SeqCst);
    let mut done_after_ext: u32 = 0;
    let ext: (u32, u32, u64) = {
        let off__ = os::off_pool();
        rt::tasks::scope(|scope_8__| {
            let t = scope_8__.fork(move || -> Result<_, std::convert::Infallible> {
                Ok(rtb_help_own_probe(page))
            });
            done_after_ext = rtb_done_wake(page);
            match t.join() {
                Ok(v) => v,
                Err(_) => (99, 99, 99),
            }
        })
    };
    page.w32(BLK_WAITERS_OFF)
        .store(0, rt::sync::Ordering::SeqCst);
    mutex_lock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
    pool_st(page.word(BLK_TOTAL_OFF), 0);
    mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
    if ext.0 != 1 || ext.1 != done_after_ext + 1 || ext.2 != 0 {
        rtb_child_fail(82);
    }
}

#[test]
fn blocking_help_own_wakes_external_waiter_before_executing_inline_job() {
    rt::testing::check(|| {
        let status: i32 = rt::test::run_child(|| rtb_help_own_child())?;
        assert!(rtb_exited_zero(status));
        Ok(())
    });
}

#[test]
fn blocking_finish_spawn_at_clears_spawn_fail_only_when_queued_idle_and_skips_lock_when_zero() {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(rtb_zero_buf(POOL_PAGE_BYTES)) };
        let end_9__ = {
            // Fast path: returns without acquiring `BLK_LOCK_OFF` when `BLK_SPAWN_FAIL_OFF == 0`.
            page.w64(BLK_SPAWN_FAIL_OFF)
                .store(0, rt::sync::Ordering::Release);
            page.w32(BLK_LOCK_OFF).store(1, rt::sync::Ordering::SeqCst);
            pool_st(page.word(BLK_OWNER_OFF), 0xDEAD);
            blocking_finish_spawn_at(page);
            page.w32(BLK_LOCK_OFF).store(0, rt::sync::Ordering::SeqCst);
            pool_st(page.word(BLK_OWNER_OFF), 0);
            assert_eq!(pool_ld(page.word(BLK_SPAWN_FAIL_OFF)), 0);
            // `queued > idle`: preserves `BLK_SPAWN_FAIL_OFF == 1`.
            page.w64(BLK_SPAWN_FAIL_OFF)
                .store(1, rt::sync::Ordering::Release);
            pool_st(page.word(BLK_QUEUED_OFF), 2);
            pool_st(page.word(BLK_IDLE_OFF), 1);
            blocking_finish_spawn_at(page);
            assert!(pool_ld(page.word(BLK_SPAWN_FAIL_OFF)) == 1 && rtb_lock_clean(page));
            // `queued == idle > 0`: clears `BLK_SPAWN_FAIL_OFF`.
            pool_st(page.word(BLK_QUEUED_OFF), 1);
            pool_st(page.word(BLK_IDLE_OFF), 1);
            blocking_finish_spawn_at(page);
            assert!(pool_ld(page.word(BLK_SPAWN_FAIL_OFF)) == 0 && rtb_lock_clean(page));
            // `queued < idle`: clears `BLK_SPAWN_FAIL_OFF`.
            page.w64(BLK_SPAWN_FAIL_OFF)
                .store(1, rt::sync::Ordering::Release);
            pool_st(page.word(BLK_QUEUED_OFF), 0);
            pool_st(page.word(BLK_IDLE_OFF), 2);
            blocking_finish_spawn_at(page);
            assert!(pool_ld(page.word(BLK_SPAWN_FAIL_OFF)) == 0 && rtb_lock_clean(page));
            // `queued == 0 && idle == 0`: clears `BLK_SPAWN_FAIL_OFF`.
            page.w64(BLK_SPAWN_FAIL_OFF)
                .store(1, rt::sync::Ordering::Release);
            pool_st(page.word(BLK_QUEUED_OFF), 0);
            pool_st(page.word(BLK_IDLE_OFF), 0);
            blocking_finish_spawn_at(page);
            assert!(pool_ld(page.word(BLK_SPAWN_FAIL_OFF)) == 0 && rtb_lock_clean(page));
            Ok(())
        };
        os::rt_free(page.addr());
        end_9__
    });
}

#[test]
fn blocking_set_cap_at_sets_the_thread_cap_only_while_no_thread_queued_or_reserved_job_exists_0_restores_the_default()
 {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(rtb_zero_buf(POOL_PAGE_BYTES)) };
        let end_10__ = {
            assert_eq!(blocking_cap_at(page), BLOCKING_DEFAULT_CAP);
            assert!(
                blocking_set_cap_at(page, 8) && blocking_cap_at(page) == 8 && rtb_lock_clean(page)
            );
            // The starvation predicate reads the configured cap, not the default.
            pool_st(page.word(BLK_TOTAL_OFF), 8);
            pool_st(page.word(BLK_QUEUED_OFF), 1);
            assert!(blocking_starved_at_locked(page));
            // Refused while any thread, queued job or reserved job is counted; the cap stays put.
            assert!(!blocking_set_cap_at(page, 0) && blocking_cap_at(page) == 8);
            pool_st(page.word(BLK_TOTAL_OFF), 0);
            assert!(!blocking_set_cap_at(page, 0) && blocking_cap_at(page) == 8);
            pool_st(page.word(BLK_QUEUED_OFF), 0);
            pool_st(page.word(BLK_RESERVED_OFF), 1);
            assert!(!blocking_set_cap_at(page, 0) && blocking_cap_at(page) == 8);
            pool_st(page.word(BLK_RESERVED_OFF), 0);
            // `0` restores the default once the pool is empty again.
            assert!(blocking_set_cap_at(page, 0) && blocking_cap_at(page) == BLOCKING_DEFAULT_CAP);
            pool_st(page.word(BLK_TOTAL_OFF), 8);
            pool_st(page.word(BLK_QUEUED_OFF), 1);
            assert!(!blocking_starved_at_locked(page));
            assert!(rtb_lock_clean(page));
            Ok(())
        };
        os::rt_free(page.addr());
        end_10__
    });
}

#[test]
fn blocking_reserve_at_admits_below_blocking_queue_cap_counting_reservations_and_refuses_at_it_without_parking_or_waking()
 {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(rtb_zero_buf(POOL_PAGE_BYTES)) };
        let end_11__ = {
            page.w32(BLK_WAITERS_OFF)
                .store(1, rt::sync::Ordering::SeqCst);
            let done0: u32 = rtb_done_wake(page);
            let wake0: u32 = page.w32(BLK_WAKE_OFF).load(rt::sync::Ordering::SeqCst);
            pool_st(page.word(BLK_QUEUED_OFF), BLOCKING_QUEUE_CAP - 2);
            assert!(blocking_reserve_at(page) && pool_ld(page.word(BLK_RESERVED_OFF)) == 1);
            assert!(blocking_reserve_at(page) && pool_ld(page.word(BLK_RESERVED_OFF)) == 2);
            // Queued plus reserved reached the cap: refused at once, nothing counted.
            assert!(!blocking_reserve_at(page) && pool_ld(page.word(BLK_RESERVED_OFF)) == 2);
            pool_st(page.word(BLK_RESERVED_OFF), 0);
            pool_st(page.word(BLK_QUEUED_OFF), BLOCKING_QUEUE_CAP);
            assert!(!blocking_reserve_at(page) && pool_ld(page.word(BLK_RESERVED_OFF)) == 0);
            assert_eq!(pool_ld(page.word(BLK_QUEUED_OFF)), BLOCKING_QUEUE_CAP);
            assert!(rtb_waiters(page) == 1 && rtb_done_wake(page) == done0);
            assert_eq!(
                page.w32(BLK_WAKE_OFF).load(rt::sync::Ordering::SeqCst),
                wake0
            );
            assert!(rtb_lock_clean(page));
            Ok(())
        };
        os::rt_free(page.addr());
        end_11__
    });
}

#[test]
fn blocking_abort_spawn_at_rolls_back_only_an_unclaimed_job_and_never_drops_a_claimed_one() {
    rt::testing::check(|| {
        // SAFETY: the number is a page that `pool_page` mapped, or 0. A page that was published is never given back.
        let page: Page = unsafe { Page::at(rtb_zero_buf(POOL_PAGE_BYTES)) };
        let live: u64 = rtb_zero_buf(8);
        let other: u64 = rtb_make_node(0, live, 7);
        let claimed: u64 = rtb_make_node(0, live, 6);
        let end_12__ = {
            // A worker already popped `claimed`: the thread count rolls back, the job stays claimed,
            // its node and the sibling still queued are left alone, and reservations are untouched.
            pool_st(page.word(BLK_HEAD_OFF), other);
            pool_st(page.word(BLK_TAIL_OFF), other);
            pool_st(page.word(BLK_QUEUED_OFF), 1);
            pool_st(page.word(BLK_TOTAL_OFF), 2);
            pool_st(page.word(BLK_RESERVED_OFF), 3);
            // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
            assert!(blocking_abort_spawn_at(
                page,
                unsafe { BlkNode::at(claimed) },
                6
            ));
            assert!(
                pool_ld(page.word(BLK_TOTAL_OFF)) == 1 && pool_ld(page.word(BLK_QUEUED_OFF)) == 1
            );
            assert!(
                pool_ld(page.word(BLK_HEAD_OFF)) == other
                    && pool_ld(page.word(BLK_RESERVED_OFF)) == 3
            );
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            assert!(
                unsafe { Word::at(claimed + BLK_NODE_GEN) }.r64().get() == 6
                    && unsafe { Word::at(claimed + BLK_NODE_LIVE) }.r64().get() == live
            );
            // Still unclaimed: unlinked and freed (`false`), so the caller rolls back its own count.
            let mine: u64 = rtb_make_node(0, live, 8);
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            unsafe { Word::at(other + BLK_NODE_NEXT) }.r64().set(mine);
            pool_st(page.word(BLK_TAIL_OFF), mine);
            pool_st(page.word(BLK_QUEUED_OFF), 2);
            pool_st(page.word(BLK_TOTAL_OFF), 2);
            // SAFETY: the list holds only nodes that `blocking_node_new` made and nobody has taken out yet, or the caller has just taken this one out.
            assert!(!blocking_abort_spawn_at(
                page,
                unsafe { BlkNode::at(mine) },
                8
            ));
            assert!(
                pool_ld(page.word(BLK_TOTAL_OFF)) == 1 && pool_ld(page.word(BLK_QUEUED_OFF)) == 1
            );
            assert!(
                pool_ld(page.word(BLK_HEAD_OFF)) == other
                    && pool_ld(page.word(BLK_TAIL_OFF)) == other
            );
            // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
            assert!(
                unsafe { Word::at(other + BLK_NODE_NEXT) }.r64().get() == 0
                    && pool_ld(page.word(BLK_RESERVED_OFF)) == 3
            );
            assert!(rtb_lock_clean(page));
            Ok(())
        };
        {
            os::rt_free(claimed);
            os::rt_free(other);
            os::rt_free(live);
            os::rt_free(page.addr());
        }
        end_12__
    });
}

pub(crate) fn rtb_fork_probe() -> u64 {
    os::pool_tid()
}

/// The `live` of the job this thread runs inline, when [[blocking_runs_job_on]] finds it; else `0`.
pub(crate) fn rtb_inline_live() -> u64 {
    // SAFETY: the record stays in this frame until the last use of its address, and the address is taken out of the thread-local words before that.
    let f: Frame = unsafe { Frame::at(os::tls_get(TLS_POOL_RUN_HEAD)) };
    if f.is_none() {
        return 0;
    }
    let live: u64 = f.w64(RUN_FRAME_LIVE).get();
    if live != 0 && blocking_runs_job_on(live) {
        live
    } else {
        0
    }
}

pub(crate) fn rtb_producer_progress_child() {
    os::root(ROOT_POOL_PAGE).store(0, rt::sync::Ordering::SeqCst);
    os::tls_set(TLS_POOL_SLOT_PAGE, 0);
    let page: Page = pool_page();
    if page.is_none() {
        rtb_child_fail(80);
    }
    let me: u64 = os::pool_tid();
    // 1. A fresh pool takes a cap of 2; one thread later, a new cap is refused.
    if !blocking_set_cap(2) || blocking_width() != 2 {
        rtb_child_fail(81);
    }
    let off: u64 = {
        let off__ = os::off_pool();
        rt::tasks::scope(|scope_13__| {
            let t = scope_13__
                .fork(move || -> Result<_, std::convert::Infallible> { Ok(rtb_fork_probe()) });
            match t.join() {
                Ok(v) => v,
                Err(_) => 0,
            }
        })
    };
    if off == 0 || off == me {
        rtb_child_fail(82);
    }
    if blocking_set_cap(4) || blocking_cap_at(page) != 2 {
        rtb_child_fail(83);
    }
    let fan: u64 = {
        let off__ = os::off_pool();
        rt::tasks::scope(|scope_14__| {
            let a = scope_14__.fork(move || -> Result<_, std::convert::Infallible> { Ok(1u64) });
            let b = scope_14__.fork(move || -> Result<_, std::convert::Infallible> { Ok(2u64) });
            let c = scope_14__.fork(move || -> Result<_, std::convert::Infallible> { Ok(3u64) });
            let d = scope_14__.fork(move || -> Result<_, std::convert::Infallible> { Ok(4u64) });
            let va = match a.join() {
                Ok(v) => v,
                Err(_) => 0,
            };
            let vb = match b.join() {
                Ok(v) => v,
                Err(_) => 0,
            };
            let vc = match c.join() {
                Ok(v) => v,
                Err(_) => 0,
            };
            let vd = match d.join() {
                Ok(v) => v,
                Err(_) => 0,
            };
            va + vb + vc + vd
        })
    };
    let (total, _, _) = blocking_counts();
    if fan != 10 || total > 2 {
        rtb_child_fail(84);
    }
    // 2. A full queue whose jobs no thread will pop: `blocking_fork` refuses at once with
    //    `.Overloaded` and leaves `live` alone, and a `OffPoolTasks` fork runs its job on the
    //    producer instead of parking for queue depth that never comes back.
    mutex_lock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
    let depth0: u64 = pool_ld(page.word(BLK_QUEUED_OFF));
    pool_st(page.word(BLK_QUEUED_OFF), BLOCKING_QUEUE_CAP);
    mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
    let live: u64 = rtb_zero_buf(8);
    let refused: bool = matches!(
        blocking_fork(live, 0, 0, 0),
        Err(BlockingForkError::Overloaded)
    );
    // SAFETY: a word of the test, or of a pool that the test made, and the test keeps it.
    if !refused || pool_ld(unsafe { Word::at(live) }) != 0 {
        rtb_child_fail(85);
    }
    os::rt_free(live);
    let ran_on: u64 = {
        let off__ = os::off_pool();
        rt::tasks::scope(|scope_15__| {
            let t = scope_15__
                .fork(move || -> Result<_, std::convert::Infallible> { Ok(rtb_fork_probe()) });
            match t.join() {
                Ok(v) => v,
                Err(_) => 0,
            }
        })
    };
    if ran_on != me {
        rtb_child_fail(86);
    }
    // That inline job sits on this thread's run-frame chain under its scope's `live`, so a fork it
    // makes into its own `max_concurrency` scope takes a slot instead of waiting on itself.
    let inline_live: u64 = {
        let off__ = os::off_pool();
        rt::tasks::scope(|scope_16__| {
            let t = scope_16__
                .fork(move || -> Result<_, std::convert::Infallible> { Ok(rtb_inline_live()) });
            match t.join() {
                Ok(v) => v,
                Err(_) => 0,
            }
        })
    };
    if inline_live == 0 || blocking_runs_job_on(inline_live) {
        rtb_child_fail(89);
    }
    if pool_ld(page.word(BLK_RESERVED_OFF)) != 0
        || pool_ld(page.word(BLK_QUEUED_OFF)) != BLOCKING_QUEUE_CAP
    {
        rtb_child_fail(87);
    }
    // 3. Depth back below the cap: jobs are admitted to the pool again (a starved join may still
    //    run its own child, so the thread it ran on is not asserted).
    mutex_lock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
    pool_st(page.word(BLK_QUEUED_OFF), depth0);
    mutex_unlock_at(page.w32(BLK_LOCK_OFF), page.w64(BLK_OWNER_OFF));
    let back: u64 = {
        let off__ = os::off_pool();
        rt::tasks::scope(|scope_17__| {
            let t = scope_17__
                .fork(move || -> Result<_, std::convert::Infallible> { Ok(rtb_fork_probe()) });
            match t.join() {
                Ok(v) => v,
                Err(_) => 0,
            }
        })
    };
    // Admitted again (no `.Overloaded`): nothing reserved is left, and the queue is back at its depth.
    if back == 0
        || pool_ld(page.word(BLK_RESERVED_OFF)) != 0
        || pool_ld(page.word(BLK_QUEUED_OFF)) != depth0
    {
        rtb_child_fail(88);
    }
}

#[test]
fn blocking_fork_a_configurable_cap_and_a_full_queue_refuses_with_overloaded_so_the_producer_runs_its_job_instead_of_parkin()
 {
    rt::testing::check(|| {
        let status: i32 = rt::test::run_child(|| rtb_producer_progress_child())?;
        assert!(rtb_exited_zero(status));
        Ok(())
    });
}
