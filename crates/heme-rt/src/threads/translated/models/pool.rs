//! The pool on loom. The models play the carriers themselves: a pool that is already running, whose rescue thread is said to be there,
//! so no wait has an end of its own and a lost wake is a deadlock.
use crate::threads::translated::loomed::{model, one_order, settle, setup};
use crate::threads::translated::*;
use loom::thread::spawn;
use std::sync::atomic::Ordering::{Relaxed, SeqCst};

/// A pool with `width` slots and as many tokens, all of them held.
fn pool(width: u64, tokens: u64) -> Page {
    setup();
    // SAFETY: a page that stays to the end of the run, as those below.
    let page = unsafe { Page::at(os::os_map(POOL_PAGE_BYTES)) };
    pool_st(page.word(INJ_RING_OFF), os::os_map(INJ_SLOTS * 72));
    pool_st(
        page.word(INJ_STAMPS_OFF),
        pool_ld(page.word(INJ_RING_OFF)) + (INJ_SLOTS << 6),
    );
    page.w32(POOL_STATE_OFF).store(POOL_RUNNING, Relaxed);
    for word in [POOL_WIDTH_OFF, POOL_BASE_CAP_OFF, POOL_SPAWNED_OFF] {
        pool_st(page.word(word), width);
    }
    pool_st(page.word(POOL_TARGET_OFF), tokens);
    pool_st(page.word(POOL_BASE_TARGET_OFF), tokens);
    pool_st(page.word(POOL_RESCUE_STATE_OFF), 2);
    pool_st(page.word(POOL_PAGE_GEN_OFF), 1);
    pool_st(page.word(POOL_HOOK_OFF), os::pool_hook_addr());
    for slot in 0..width {
        assert!(pool_init_slot_on(page, slot));
    }
    // Somebody has slot 0, or a thread of the model would take it.
    pool_st(page_tid_at(page, 0), u64::MAX);
    root_page().store(page.addr(), SeqCst);
    page
}
fn root_page() -> &'static Atomic<u64> {
    os::root(ROOT_POOL_PAGE)
}
fn hold(page: Page, slots: u64) {
    page.w64(POOL_P_MASK_OFF).store(slots, Relaxed);
}
/// This thread is the carrier of `slot`.
fn carrier(page: Page, slot: u64) {
    os::tls_set(TLS_FLAGS, POOL_WORKER_BIT);
    pool_st(page_tid_at(page, slot), os::pool_tid());
}
fn word(v: u64) -> u64 {
    let at = os::alloc(8, 8);
    at_word(at).store(v, Relaxed);
    at
}
fn at_word(at: u64) -> &'static Atomic<u64> {
    // SAFETY: a word of the model, there to the end of the run.
    unsafe { Word::at(at) }.r64()
}
/// The parts of a job that adds one to `counter`.
fn job(counter: u64) -> (u64, u64, u64) {
    os::parts(Box::leak(Box::new(move || {
        at_word(counter).fetch_add(1, Relaxed);
    })))
}
/// Puts a job into the deque of the calling owner, as `pool_fork_with` does, without its search for a carrier.
fn push(d: Dq, live: u64, counter: u64) {
    let b = pool_ld(d.word(DQ_BOTTOM));
    // SAFETY: the ring and the stamps of this deque.
    let (ring, stamp) = unsafe { (Ring::at(d.w64(DQ_RING).get()), dq_stamp_addr(d, b)) };
    let s = Slot::within(ring.part((b & RING_MASK) << 6, 64));
    let n = dq_next_push_seq(d);
    stamp.r64().store(STAMP_WRITING, Relaxed);
    os::fence(std::sync::atomic::Ordering::Release);
    let (code, env, pay) = job(counter);
    pool_copy_inline_env(s, env, pay);
    pool_st(s.word(JOB_CODE), code);
    pool_st(s.word(JOB_LIVE), live);
    pool_st(s.word(JOB_PAY), job_pack_pay(pay, 0));
    stamp.r64().store(n, std::sync::atomic::Ordering::Release);
    d.w64(DQ_BOTTOM)
        .store(b + 1, std::sync::atomic::Ordering::Release);
}
fn ran(counter: u64) -> u64 {
    at_word(counter).load(Relaxed)
}

/// `jobs` in the deque of slot 1. Its owner and `thieves` go for them.
fn once_each(jobs: usize, thieves: u64, tries: usize) {
    let page = pool(2 + thieves, 2 + thieves);
    hold(page, (1 << (2 + thieves)) - 1);
    let live = word(jobs as u64);
    let counters: Vec<u64> = (0..jobs).map(|_| word(0)).collect();
    let d = page_deque_at(page, 1);
    counters.iter().for_each(|c| push(d, live, *c));
    settle();
    let ts: Vec<_> = (0..thieves)
        .map(|i| {
            spawn(move || {
                pool_steal_from_on(page, 2 + i, page_deque_at(page, 1), 0, 0, false);
            })
        })
        .collect();
    for _ in 0..tries {
        pool_pop_run_on(page, 1, d, false, false);
    }
    ts.into_iter().for_each(|t| t.join().unwrap());
    while pool_pop_run_on(page, 1, d, false, false) {}
    assert!(counters.iter().all(|c| ran(*c) == 1), "each job once");
    assert_eq!(at_word(live).load(Relaxed) & LIVE_COUNT, 0);
}
#[test]
fn an_owner_and_a_thief_go_for_one_job() {
    model(|| once_each(1, 1, 1));
}
#[test]
fn an_owner_and_a_thief_go_for_two_jobs() {
    model(|| once_each(2, 1, 2));
}
#[test]
fn an_owner_and_two_thieves_go_for_two_jobs() {
    model(|| once_each(2, 2, 1));
}
/// The owner pushes while the thief looks: it sees a whole job or none.
#[test]
fn a_thief_looks_while_the_owner_pushes() {
    model(|| {
        let page = pool(3, 3);
        hold(page, 7);
        let (live, c) = (word(1), word(0));
        settle();
        let t = spawn(move || {
            pool_steal_from_on(page, 2, page_deque_at(page, 1), 0, 0, false);
        });
        push(page_deque_at(page, 1), live, c);
        t.join().unwrap();
        pool_pop_run_on(page, 1, page_deque_at(page, 1), false, false);
        assert_eq!(ran(c), 1);
    });
}
/// The owner takes the newest of two jobs back and puts another into the same slot, while a thief goes for both.
#[test]
fn a_thief_does_not_take_a_slot_that_is_used_again_for_what_it_was() {
    model(|| {
        let page = pool(3, 3);
        hold(page, 7);
        let d = page_deque_at(page, 1);
        let (live, a, b, c) = (word(3), word(0), word(0), word(0));
        push(d, live, a);
        push(d, live, b);
        settle();
        let t = spawn(move || {
            for _ in 0..2 {
                pool_steal_from_on(page, 2, page_deque_at(page, 1), 0, 0, false);
            }
        });
        pool_pop_run_on(page, 1, d, false, false);
        push(d, live, c);
        t.join().unwrap();
        while pool_pop_run_on(page, 1, d, false, false) {}
        assert_eq!((ran(a), ran(b), ran(c)), (1, 1, 1));
    });
}
/// A joiner looks for its own job in the middle of the owner's deque, while the owner runs that job itself and uses the slot again.
#[test]
fn a_joiner_takes_its_own_job_or_none() {
    model(|| {
        let page = pool(3, 3);
        hold(page, 7);
        let d = page_deque_at(page, 1);
        let (live, a, b, c) = (word(3), word(0), word(0), word(0));
        push(d, live, a);
        push(d, live, b);
        settle();
        // The first word of an environment names the job: here it is the address of its counter.
        let t = spawn(move || {
            pool_claim_interior_from(page, 2, page_deque_at(page, 1), live, b, 0, 0, false)
        });
        pool_pop_run_on(page, 1, d, false, false);
        push(d, live, c);
        t.join().unwrap();
        while pool_pop_run_on(page, 1, d, false, false) {}
        assert_eq!((ran(a), ran(b), ran(c)), (1, 1, 1));
    });
}
#[test]
fn two_carriers_go_for_one_job_of_the_injector() {
    model(|| {
        let page = pool(3, 3);
        hold(page, 7);
        let (live, c) = (word(1), word(0));
        let (code, env, pay) = job(c);
        // The only one who knows the page: no carrier is asked for.
        root_page().store(0, SeqCst);
        inject(page, live, code, env, pay);
        settle();
        let t = spawn(move || pool_inj_run_on(page, 0, 0, 0, 2, 0, false));
        let here = pool_inj_run_on(page, 0, 0, 0, 1, 0, false);
        let there = t.join().unwrap();
        assert!(here != there && ran(c) == 1);
    });
}
/// Lays a job into the injector as `pool_inject_with` does under its lock.
fn inject(page: Page, live: u64, code: u64, env: u64, pay: u64) {
    // SAFETY: the ring that `pool` made.
    let ring = unsafe { Inj::at(pool_ld(page.word(INJ_RING_OFF))) };
    let t = pool_ld(page.word(INJ_TAIL_OFF));
    let s = inj_slot(ring, t);
    pool_copy_inline_env(s, env, pay);
    pool_st(s.word(JOB_CODE), code);
    pool_st(s.word(JOB_LIVE), live);
    pool_st(s.word(JOB_PAY), job_pack_pay(pay, 0));
    pool_inj_stamp_write(page, ring, t);
    page.w64(INJ_TAIL_OFF)
        .store(t + 1, std::sync::atomic::Ordering::Release);
}
/// A carrier waits for its scope while the last job ends elsewhere.
#[test]
fn the_end_of_the_last_job_wakes_a_carrier_that_waits() {
    model(|| {
        let page = pool(3, 3);
        hold(page, 6);
        let live = word(1);
        settle();
        let t = spawn(move || pool_done_at(page, live));
        carrier(page, 1);
        pool_wait(live, 0, 1);
        assert_eq!(at_word(live).load(SeqCst) & LIVE_COUNT, 0);
        t.join().unwrap();
    });
}
/// The same for a thread that is none of the pool's.
#[test]
fn the_end_of_the_last_job_wakes_a_thread_from_outside() {
    model(|| {
        one_order();
        let page = pool(3, 3);
        hold(page, 6);
        let live = word(1);
        settle();
        let t = spawn(move || pool_done_at(page, live));
        os::tls_set(TLS_FLAGS, BLK_WORKER_BIT);
        pool_wait(live, 0, 1);
        t.join().unwrap();
    });
}
#[test]
fn a_waiter_for_two_jobs_sleeps_until_both_have_ended() {
    model(|| {
        let page = pool(4, 4);
        hold(page, 14);
        let live = word(2);
        settle();
        let ts = [(); 2].map(|()| spawn(move || pool_done_at(page, live)));
        carrier(page, 1);
        pool_wait(live, 0, 1);
        assert_eq!(at_word(live).load(SeqCst) & LIVE_COUNT, 0);
        ts.into_iter().for_each(|t| t.join().unwrap());
    });
}
#[test]
fn the_end_of_a_blocking_job_wakes_who_waits_for_it() {
    model(|| {
        let page = pool(2, 2);
        hold(page, 3);
        let live = word(1);
        settle();
        let t = spawn(move || blocking_done_at(page, live));
        os::tls_set(TLS_FLAGS, BLK_WORKER_BIT);
        blocking_wait(live, 0, 1);
        t.join().unwrap();
    });
}
/// A carrier without work goes to sleep while a job is forked. Either it sees the job or the fork wakes it.
fn fork_and_sleep(tokens: u64) {
    let page = pool(3, 3);
    hold(page, tokens);
    let (live, c) = (word(1), word(0));
    let (code, env, pay) = job(c);
    settle();
    let t = spawn(move || {
        carrier(page, 2);
        while at_word(c).load(SeqCst) == 0 {
            pool_park_inner_on(page, 2, 0, 0, 0, 0, WaitHelp::OwnOnly);
            pool_p_retake(page, 2);
            pool_steal_from_on(page, 2, page_deque_at(page, 1), 0, 0, false);
        }
    });
    carrier(page, 1);
    assert!(pool_fork(live, code, env, pay));
    t.join().unwrap();
    assert_eq!(ran(c), 1);
}
#[test]
fn a_fork_wakes_a_carrier_that_goes_to_sleep() {
    model(|| fork_and_sleep(6));
}
/// The carrier has no token to give back, so only its own fence orders what it says and what it looks at.
#[test]
fn a_fork_wakes_a_carrier_without_a_token() {
    model(|| fork_and_sleep(2));
}
/// One token: the owner of the queued job blocks, and has to pass it on.
#[test]
fn a_thread_that_blocks_passes_its_token_on() {
    model(|| {
        one_order();
        let page = pool(3, 1);
        hold(page, 2);
        let (live, c, done) = (word(1), word(0), word(0));
        push(page_deque_at(page, 1), live, c);
        settle();
        // SAFETY: a word of the model.
        let bell = move || unsafe { Word::at(done) }.r32();
        let t = spawn(move || {
            carrier(page, 2);
            while at_word(c).load(SeqCst) == 0 {
                pool_park_inner_on(page, 2, 0, 0, 0, 0, WaitHelp::OwnOnly);
                if pool_p_take(page, 2) {
                    pool_steal_from_on(page, 2, page_deque_at(page, 1), 0, 0, false);
                }
            }
            bell().store(1, SeqCst);
            os::wake_all(bell());
        });
        carrier(page, 1);
        let token = crate::threads::translated::enter_blocking(BlockKind::Syscall);
        // The job runs only when this thread is out of the way.
        while bell().load(SeqCst) == 0 {
            os::park(bell(), 0);
        }
        crate::threads::translated::exit_blocking(token);
        t.join().unwrap();
        assert_eq!(ran(c), 1);
    });
}
