use crate::threads::translated::os;
use crate::threads::translated::tests::shim::{rt, *};
use crate::threads::translated::*;

pub(crate) fn wl_assert_no_pin(opt: Option<FirePin>) {
    match opt {
        None => {}
        Some(pin) => {
            wl_assert_no_resume(wait_notify_resume(pin));
            assert!(false);
        }
    }
}

pub(crate) fn wl_assert_no_resume(opt: Option<ResumeToken>) {
    match opt {
        None => {}
        Some(tok) => {
            resume_token_consume(tok);
            assert!(false);
        }
    }
}

pub(crate) fn wl_bell(round_a: Round) -> u32 {
    round_a.bell().load(rt::sync::Ordering::Acquire)
}

pub(crate) fn wl_zero_alloc_roundtrip(round_a: Round, line_a: Line) {
    let _budget = AllocBudget::new(0);
    let gen_: u64 = t::wait_round_reset(round_a, 1, 0x100, WAIT_DEADLINE_NONE);
    let arm_a: Arm = t::wait_round_arm_at(round_a, 0);
    t::wait_arm_init(arm_a, gen_, 0, WAIT_ARM_SOURCE);
    wait_line_push_back(line_a, arm_a);
    let Some(pin) = wait_arm_try_claim(arm_a, WAIT_CLAIM_FIRST) else {
        os::trap(TRAP_ASSERTION_FAILED, 0);
        return;
    };
    let _ = wait_line_unlink(line_a, arm_a);
    let _ = wait_notify(pin);
    let _ = wait_round_park_native(round_a);
    wait_round_retire(round_a);
}

#[test]
fn wait_line_layout_sizes_alignment_ctl_packing_generation_advance_and_deadline_clamping() {
    rt::testing::check(|| {
        assert_eq!(WAIT_LINE_BYTES, 8);
        assert_eq!(WAIT_LINE_LOCKED_BYTES, 12);
        assert_eq!(WAIT_ROUND_BYTES, 32);
        assert_eq!(WAIT_ROUND_ALIGN, 32);
        assert_eq!(WAIT_ARM_BYTES, 32);
        assert_eq!(WAIT_ROUND_DEADLINE + 8, WAIT_ROUND_BYTES);
        assert_eq!(WAIT_ARM_META + 8, WAIT_ARM_BYTES);
        assert_eq!(std::mem::size_of::<FirePin>() as u64, 16);
        assert_eq!(std::mem::size_of::<ResumeToken>() as u64, 16);
        assert_eq!(wait_round_size_bytes(0), 32);
        assert_eq!(wait_round_size_bytes(1), 64);
        assert_eq!(wait_round_size_bytes(4), 160);
        assert_eq!(wait_round_size_bytes(WAIT_ROUND_MAX_ARMS), 32_800);
        assert!(
            wait_round_alloc(
                WAIT_ROUND_MAX_ARMS + 1,
                WAIT_BACKEND_NATIVE,
                0,
                WAIT_DEADLINE_NONE
            )
            .is_none()
        );
        let all_flags: u64 = WAIT_FLAG_CANCELLED
            | WAIT_FLAG_PUBLISHED
            | WAIT_FLAG_ABORTED
            | WAIT_FLAG_PUB_WAIT
            | WAIT_FLAG_RETIRE_WAIT;
        let ctl: u64 = wait_ctl_pack(
            WAIT_STATE_DRAINING,
            all_flags,
            WAIT_FIRING_REF_MAX,
            WAIT_GEN_MAX,
        );
        assert_eq!(wait_ctl_state(ctl), WAIT_STATE_DRAINING);
        assert_eq!(wait_ctl_refs(ctl), WAIT_FIRING_REF_MAX);
        assert_eq!(wait_ctl_gen(ctl), WAIT_GEN_MAX);
        assert_eq!((ctl & all_flags), all_flags);
        let ctl2: u64 = wait_ctl_pack(
            WAIT_STATE_PARKED,
            WAIT_FLAG_CANCELLED | WAIT_FLAG_PUBLISHED,
            123,
            7,
        );
        assert_eq!(wait_ctl_state(ctl2), WAIT_STATE_PARKED);
        assert_eq!(wait_ctl_refs(ctl2), 123);
        assert_eq!(wait_ctl_gen(ctl2), 7);
        assert_eq!((ctl2 & WAIT_FLAG_ABORTED), 0);
        assert_eq!((ctl2 & WAIT_FLAG_PUB_WAIT), 0);
        assert_eq!((ctl2 & WAIT_FLAG_RETIRE_WAIT), 0);
        let r: Round = wait_round_alloc(3, WAIT_BACKEND_CONT, 0xCAFE0, WAIT_DEADLINE_NONE);
        assert!(!r.is_none());
        assert_eq!((r.addr() & (WAIT_ROUND_ALIGN - 1)), 0);
        assert_eq!(wait_round_target(r), 0xCAFE0);
        assert_eq!(wait_round_backend(r), WAIT_BACKEND_CONT);
        for i in 0u32..3 {
            let a: Arm = t::wait_round_arm_at(r, i);
            assert!(a.addr() == r.addr() + 32 + i as u64 * 32);
            assert!(wait_arm_round(a) == r);
            assert_eq!(wait_arm_index(a), i);
            assert_eq!(wait_arm_kind(a), WAIT_ARM_SOURCE);
            assert_eq!(wait_arm_gen(a), 1);
        }
        wait_arm_set_kind(t::wait_round_arm_at(r, 1), WAIT_ARM_CANCEL);
        wait_arm_set_kind(t::wait_round_arm_at(r, 2), WAIT_ARM_TIMER);
        wait_round_retire(r);
        assert_eq!(t::wait_round_reset(r, 3, 0xBEEF0, WAIT_DEADLINE_NONE), 2);
        assert_eq!(wait_round_target(r), 0xBEEF0);
        assert_eq!(wait_round_backend(r), WAIT_BACKEND_CONT);
        assert_eq!(wait_arm_kind(t::wait_round_arm_at(r, 1)), WAIT_ARM_CANCEL);
        assert_eq!(wait_arm_kind(t::wait_round_arm_at(r, 2)), WAIT_ARM_TIMER);
        assert_eq!(wait_arm_gen(t::wait_round_arm_at(r, 2)), 2);
        wait_round_retire(r);
        t::wait_round_free(r);
        // In-place initialization uses zero extra allocations beyond the caller buffer.
        let buf: Round = t::round_cell(wait_round_size_bytes(2), WAIT_ROUND_ALIGN);
        assert!(!buf.is_none());
        let end_2__ = {
            t::wait_round_init_at(buf, 2, WAIT_BACKEND_DET, 0x40, 5, 999);
            assert_eq!(wait_round_gen(buf), 5);
            assert_eq!(wait_round_backend(buf), WAIT_BACKEND_DET);
            assert_eq!(wait_round_target(buf), 0x40);
            assert!(wait_arm_round(t::wait_round_arm_at(buf, 1)) == buf);
            wait_round_retire(buf);
            assert_eq!(t::wait_round_reset(buf, 2, 0x80, WAIT_DEADLINE_NONE), 6);
            wait_round_retire(buf);
            assert_eq!(wait_gen_next(0), 1);
            assert_eq!(wait_gen_next(41), 42);
            assert_eq!(
                wait_deadline_from(u64::MAX - 5, 100),
                WAIT_DEADLINE_MAX_FINITE
            );
            assert_eq!(wait_deadline_from(1000, 250), 1250);
            assert_eq!(wait_deadline_min(500, WAIT_DEADLINE_NONE), 500);
            assert_eq!(wait_deadline_min(WAIT_DEADLINE_NONE, 500), 500);
            assert_eq!(wait_deadline_min(200, 500), 200);
            assert_eq!(wait_initial_rem_ns(86_400_000_000_000, 0), 0);
            assert_eq!(wait_initial_rem_ns(1000, 1000), 0);
            assert_eq!(wait_initial_rem_ns(1000, 1200), 0);
            assert_eq!(wait_initial_rem_ns(1250, 1000), 250);
            Ok(())
        };
        t::free(buf.addr(), WAIT_ROUND_ALIGN);
        end_2__
    });
}

#[test]
fn wait_line_circular_fifo_push_back_head_mid_tail_unlink_pop_front_and_pinned_detach() {
    rt::testing::check(|| {
        let line_a: Line = t::line_cell(WAIT_LINE_BYTES, 8);
        let line_b: Line = t::line_cell(WAIT_LINE_BYTES, 8);
        assert!(!line_a.is_none() && !line_b.is_none());
        let end_3__ = {
            let end_4__ = {
                wait_line_init(line_a);
                wait_line_init(line_b);
                assert!(wait_line_is_empty(line_a));
                assert!(wait_line_head(line_a).is_none());
                assert!(wait_line_tail(line_a).is_none());
                assert!(wait_line_pop_front(line_a).is_none());
                assert!(wait_line_next(line_a, Arm::NONE).is_none());
                let round_a: Round =
                    wait_round_alloc(4, WAIT_BACKEND_NATIVE, 0, WAIT_DEADLINE_NONE);
                assert!(!round_a.is_none());
                let a0: Arm = t::wait_round_arm_at(round_a, 0);
                let a1: Arm = t::wait_round_arm_at(round_a, 1);
                let a2: Arm = t::wait_round_arm_at(round_a, 2);
                let a3: Arm = t::wait_round_arm_at(round_a, 3);
                assert!(!wait_line_unlink(Line::NONE, a0));
                assert!(!wait_line_unlink(t::line_at(line_a.addr() + 4), a0));
                // Singleton push/unlink.
                wait_line_push_back(line_a, a0);
                assert!(wait_line_head(line_a) == a0 && wait_line_tail(line_a) == a0);
                assert!(wait_line_next(line_a, a0).is_none());
                assert!(wait_line_unlink(line_a, a0));
                assert!(wait_line_is_empty(line_a));
                assert!(!wait_line_unlink(line_a, a0));
                // 2-element unlink tail, then head.
                wait_line_push_back(line_a, a0);
                wait_line_push_back(line_a, a1);
                assert!(wait_line_unlink(line_a, a1));
                assert!(wait_line_head(line_a) == a0 && wait_line_tail(line_a) == a0);
                wait_line_push_back(line_a, a1);
                assert!(wait_line_unlink(line_a, a0));
                assert!(wait_line_head(line_a) == a1 && wait_line_tail(line_a) == a1);
                assert!(wait_line_unlink(line_a, a1));
                assert!(wait_line_is_empty(line_a));
                // 3-element middle unlink and pop_front FIFO order.
                wait_line_push_back(line_a, a0);
                wait_line_push_back(line_a, a1);
                wait_line_push_back(line_a, a2);
                assert!(wait_arm_is_linked(a0) && wait_arm_is_linked(a1) && wait_arm_is_linked(a2));
                assert!(wait_line_head(line_a) == a0 && wait_line_tail(line_a) == a2);
                assert!(wait_line_next(line_a, a0) == a1);
                assert!(wait_line_next(line_a, a1) == a2);
                assert!(wait_line_next(line_a, a2).is_none());
                assert!(wait_line_unlink(line_a, a1));
                assert!(!wait_line_unlink(line_a, a1));
                assert!(wait_line_next(line_a, a0) == a2);
                assert!(wait_line_pop_front(line_a) == a0);
                assert!(wait_line_head(line_a) == a2);
                // Detach with accumulator combines two lines onto one singly-linked chain.
                wait_line_push_back(line_a, a0);
                wait_line_push_back(line_b, a3);
                let acc: Arm = wait_line_take_all_pinned(line_b, false, Arm::NONE);
                let detached: Arm = wait_line_take_all_pinned(line_a, false, acc);
                assert!(wait_line_is_empty(line_a) && wait_line_is_empty(line_b));
                assert!(detached == a0);
                assert!(a0.next().load(rt::sync::Ordering::Relaxed) == a2);
                assert!(a2.next().load(rt::sync::Ordering::Relaxed) == a3);
                assert!(a3.next().load(rt::sync::Ordering::Relaxed).is_none());
                assert!(
                    wait_arm_is_detached(a0)
                        && wait_arm_is_detached(a2)
                        && wait_arm_is_detached(a3)
                );
                assert!(!wait_arm_is_linked(a0) && !wait_line_unlink(line_a, a2));
                assert_eq!(wait_ctl_refs(wait_round_ctl(round_a)), 3);
                assert_eq!(wait_arm_fire_detached_chain(detached), 3);
                assert_eq!(wait_ctl_refs(wait_round_ctl(round_a)), 0);
                assert_eq!(wl_bell(round_a), 0);
                wait_round_retire(round_a);
                t::wait_round_free(round_a);
                Ok(())
            };
            t::free(line_b.addr(), 8);
            end_4__
        };
        t::free(line_a.addr(), 8);
        end_3__
    });
}

#[test]
fn wait_line_exclusive_claim_wins_once_suppresses_bell_on_early_publish_and_keeps_claim_on_cancel()
{
    rt::testing::check(|| {
        let slot_a: u64 = t::cell(8, 8);
        assert!(slot_a != 0);
        let end_5__ = 'defer_5: {
            t::word::<u64>(slot_a).store(0, rt::sync::Ordering::Relaxed);
            let round_a: Round =
                wait_round_alloc(2, WAIT_BACKEND_NATIVE, slot_a, WAIT_DEADLINE_NONE);
            assert!(!round_a.is_none());
            let a0: Arm = t::wait_round_arm_at(round_a, 0);
            let a1: Arm = t::wait_round_arm_at(round_a, 1);
            let Some(pin0) = wait_arm_try_claim(a0, WAIT_CLAIM_FIRST) else {
                assert!(false);
                break 'defer_5 Ok(());
            };
            assert!(fire_pin_round(&pin0) == round_a);
            assert_eq!(fire_pin_tag(&pin0), WAIT_CLAIM_FIRST);
            assert!(fire_pin_is_exclusive(&pin0));
            assert_eq!(fire_pin_target(&pin0), slot_a);
            assert_eq!(wait_ctl_refs(wait_round_ctl(round_a)), 1);
            wl_assert_no_pin(wait_arm_try_claim(a1, WAIT_CLAIM_FIRST + 2));
            assert_eq!(wait_ctl_refs(wait_round_ctl(round_a)), 1);
            // Non-exclusive cancel pin sets CANCELLED without overwriting claim or setting exclusive.
            let Some(cpin) = wait_round_try_cancel(round_a, 1) else {
                assert!(false);
                break 'defer_5 Ok(());
            };
            assert!(!fire_pin_is_exclusive(&cpin));
            assert!(wait_round_is_cancelled(round_a));
            assert_eq!(wait_round_claim(round_a), WAIT_CLAIM_FIRST);
            assert!(!wait_round_is_published(round_a));
            assert_eq!(wait_ctl_refs(wait_round_ctl(round_a)), 2);
            // Claim-first, move-once, publish-last: no PUB_WAIT sleeper, so bell stays 0 (no wake syscall).
            t::word::<u64>(fire_pin_target(&pin0)).store(0x1234_5678, rt::sync::Ordering::Relaxed);
            assert!(!wait_notify(pin0));
            assert!(!wait_notify(cpin));
            assert!(wait_round_is_published(round_a));
            assert_eq!(wait_ctl_refs(wait_round_ctl(round_a)), 0);
            assert_eq!(wl_bell(round_a), 0);
            assert!(wait_round_park_native(round_a) == WaitParkStatus::Woken);
            assert_eq!(
                t::word::<u64>(slot_a).load(rt::sync::Ordering::Acquire),
                0x1234_5678
            );
            wait_round_retire(round_a);
            let gen2: u64 = t::wait_round_reset(round_a, 2, 0, WAIT_DEADLINE_NONE);
            assert_eq!(gen2, 2);
            assert_eq!(wait_round_claim(round_a), WAIT_CLAIM_NONE);
            assert!(!wait_round_is_cancelled(round_a));
            assert!(!wait_round_is_published(round_a));
            assert_eq!(wait_arm_gen(a0), gen2);
            assert!(!wait_arm_is_detached(a0) && !wait_arm_is_linked(a0));
            // Stale generation in an arm slot is rejected against the reset round.
            t::wait_arm_init(a1, 1, 1, WAIT_ARM_SOURCE);
            wl_assert_no_pin(wait_arm_try_wake(a1));
            wl_assert_no_pin(wait_arm_try_claim(a1, WAIT_CLAIM_FIRST));
            wl_assert_no_pin(wait_round_try_cancel(round_a, 1));
            let Some(wpin) = wait_arm_try_wake(a0) else {
                assert!(false);
                break 'defer_5 Ok(());
            };
            assert!(!fire_pin_is_exclusive(&wpin));
            let _ = wait_notify(wpin);
            assert_eq!(wl_bell(round_a), 0);
            wait_round_retire(round_a);
            t::wait_round_free(round_a);
            Ok(())
        };
        t::free(slot_a, 8);
        end_5__
    });
}

#[test]
fn wait_line_two_phase_continuation_park_emits_linear_resumetoken_exactly_once() {
    rt::testing::check(|| {
        let round_a: Round = wait_round_alloc(1, WAIT_BACKEND_CONT, 0xCAFE0, WAIT_DEADLINE_NONE);
        assert!(!round_a.is_none());
        let a0: Arm = t::wait_round_arm_at(round_a, 0);
        // Case 1: notifier arrives during PARKING -> commit returns false, no ResumeToken emitted.
        assert!(wait_round_begin_park_coop(round_a));
        let Some(p1) = wait_arm_try_wake(a0) else {
            assert!(false);
            return Ok(());
        };
        wl_assert_no_resume(wait_notify_resume(p1));
        assert!(!wait_round_commit_park_coop(round_a));
        assert!(wait_round_mark_running(round_a));
        wait_round_retire(round_a);
        // Case 2: clean PARKED transition -> exactly one of two racing wakers yields ResumeToken.
        let g2: u64 = t::wait_round_reset(round_a, 1, 0xCAFE0, WAIT_DEADLINE_NONE);
        assert!(wait_round_begin_park_coop(round_a));
        assert!(wait_round_commit_park_coop(round_a));
        let Some(wa) = wait_arm_try_wake(a0) else {
            assert!(false);
            return Ok(());
        };
        let Some(wb) = wait_arm_try_wake(a0) else {
            assert!(false);
            return Ok(());
        };
        let mut got: u64 = 0;
        match wait_notify_resume(wa) {
            Some(tok) => {
                assert!(resume_token_round(&tok) == round_a);
                assert_eq!(resume_token_target(&tok), 0xCAFE0);
                assert!(wait_ctl_refs(wait_round_ctl(round_a)) >= 1);
                resume_token_consume(tok);
                got += 1;
            }
            None => {}
        }
        match wait_notify_resume(wb) {
            Some(tok) => {
                assert!(resume_token_round(&tok) == round_a);
                assert_eq!(resume_token_target(&tok), 0xCAFE0);
                assert!(wait_ctl_refs(wait_round_ctl(round_a)) >= 1);
                resume_token_consume(tok);
                got += 1;
            }
            None => {}
        }
        assert_eq!(got, 1);
        assert_eq!(wl_bell(round_a), 0);
        assert!(wait_round_mark_running(round_a));
        // Case 3: cancel before begin_park_coop rejects suspension immediately.
        let _ = wait_round_rearm(round_a);
        let Some(cp) = wait_round_try_cancel(round_a, g2) else {
            assert!(false);
            return Ok(());
        };
        assert!(!wait_round_begin_park_coop(round_a));
        wl_assert_no_resume(wait_notify_resume(cp));
        wait_round_retire(round_a);
        t::wait_round_free(round_a);
        // Native round never returns a ResumeToken even on PARKED -> READY.
        let nr: Round = wait_round_alloc(1, WAIT_BACKEND_NATIVE, 0x100, WAIT_DEADLINE_NONE);
        assert!(!nr.is_none());
        let na: Arm = t::wait_round_arm_at(nr, 0);
        assert!(wait_round_begin_park_coop(nr));
        assert!(wait_round_commit_park_coop(nr));
        let Some(np) = wait_arm_try_wake(na) else {
            assert!(false);
            return Ok(());
        };
        wl_assert_no_resume(wait_notify_resume(np));
        assert_eq!(wl_bell(nr), 1);
        wait_round_retire(nr);
        t::wait_round_free(nr);
        Ok(())
    });
}

#[test]
fn wait_line_abort_trap_blocks_late_claims_clears_waiter_flags_and_preserves_draining() {
    rt::testing::check(|| {
        let round_a: Round = wait_round_alloc(1, WAIT_BACKEND_NATIVE, 0, WAIT_DEADLINE_NONE);
        assert!(!round_a.is_none());
        let a0: Arm = t::wait_round_arm_at(round_a, 0);
        // Simulate a registered PUB_WAIT sleeper before abort_trap; abort must clear it and bump bell.
        let cur: u64 = wait_round_ctl(round_a);
        round_a
            .ctl()
            .store(cur | WAIT_FLAG_PUB_WAIT, rt::sync::Ordering::Release);
        wait_round_abort_trap(round_a);
        assert_eq!(wait_round_claim(round_a), WAIT_CLAIM_ABORTED);
        assert!((wait_round_ctl(round_a) & WAIT_FLAG_ABORTED) != 0);
        assert_eq!(
            (wait_round_ctl(round_a) & (WAIT_FLAG_PUB_WAIT | WAIT_FLAG_RETIRE_WAIT)),
            0
        );
        assert_eq!(wait_ctl_state(wait_round_ctl(round_a)), WAIT_STATE_RETIRING);
        assert_eq!(wl_bell(round_a), 1);
        wl_assert_no_pin(wait_arm_try_claim(a0, WAIT_CLAIM_FIRST));
        wl_assert_no_pin(wait_arm_try_wake(a0));
        wl_assert_no_pin(wait_round_try_cancel(round_a, 1));
        assert!(wait_round_park_native(round_a) == WaitParkStatus::Aborted);
        // Calling abort_trap while DRAINING preserves DRAINING so retire never re-parks.
        round_a.ctl().store(
            wait_ctl_pack(WAIT_STATE_DRAINING, 0, 0, 1),
            rt::sync::Ordering::Release,
        );
        wait_round_abort_trap(round_a);
        assert_eq!(wait_ctl_state(wait_round_ctl(round_a)), WAIT_STATE_DRAINING);
        assert!((wait_round_ctl(round_a) & WAIT_FLAG_ABORTED) != 0);
        wait_round_retire(round_a);
        assert_eq!(wait_ctl_state(wait_round_ctl(round_a)), WAIT_STATE_IDLE);
        // Abort on IDLE is a no-op and must not overwrite claim.
        let idle_r: Round = wait_round_alloc(1, WAIT_BACKEND_NATIVE, 0, WAIT_DEADLINE_NONE);
        assert!(!idle_r.is_none());
        wait_round_retire(idle_r);
        wait_round_abort_trap(idle_r);
        assert_eq!(wait_round_claim(idle_r), WAIT_CLAIM_NONE);
        assert_eq!(wait_ctl_state(wait_round_ctl(idle_r)), WAIT_STATE_IDLE);
        t::wait_round_free(idle_r);
        t::wait_round_free(round_a);
        Ok(())
    });
}

#[test]
fn wait_line_reset_and_notify_roundtrip_allocates_zero_heap_bytes() {
    rt::testing::check(|| {
        let line_a: Line = t::line_cell(WAIT_LINE_BYTES, 8);
        let round_a: Round = wait_round_alloc(1, WAIT_BACKEND_NATIVE, 0, WAIT_DEADLINE_NONE);
        assert!(!line_a.is_none() && !round_a.is_none());
        wait_line_init(line_a);
        wait_round_retire(round_a);
        wl_zero_alloc_roundtrip(round_a, line_a);
        t::wait_round_free(round_a);
        t::free(line_a.addr(), 8);
        Ok(())
    });
}

#[test]
fn wait_line_two_line_select_with_losing_arm_relay_wakes_second_waiter_on_line_b() {
    rt::testing::check(|| {
        let line_a: Line = t::line_cell(WAIT_LINE_BYTES, 8);
        let line_b: Line = t::line_cell(WAIT_LINE_BYTES, 8);
        let w1: Round = wait_round_alloc(2, WAIT_BACKEND_NATIVE, 8, WAIT_DEADLINE_NONE);
        let w2: Round = wait_round_alloc(1, WAIT_BACKEND_NATIVE, 16, WAIT_DEADLINE_NONE);
        assert!(!line_a.is_none() && !line_b.is_none() && !w1.is_none() && !w2.is_none());
        let end_6__ = {
            let end_7__ = 'defer_7: {
                wait_line_init(line_a);
                wait_line_init(line_b);
                let w1_a: Arm = t::wait_round_arm_at(w1, 0);
                let w1_b: Arm = t::wait_round_arm_at(w1, 1);
                let w2_b: Arm = t::wait_round_arm_at(w2, 0);
                wait_line_push_back(line_a, w1_a);
                wait_line_push_back(line_b, w1_b);
                wait_line_push_back(line_b, w2_b);
                let Some(pa) = wait_arm_try_wake(w1_a) else {
                    assert!(false);
                    break 'defer_7 Ok(());
                };
                let Some(pb) = wait_arm_try_wake(w1_b) else {
                    assert!(false);
                    break 'defer_7 Ok(());
                };
                let _ = wait_notify(pa);
                let _ = wait_notify(pb);
                assert!(wait_round_park_native(w1) == WaitParkStatus::Woken);
                assert!(wait_line_unlink(line_a, w1_a));
                assert!(wait_line_unlink(line_b, w1_b));
                match wait_line_relay_one_locked(line_b) {
                    None => {
                        assert!(false);
                    }
                    Some(pr) => {
                        assert!(fire_pin_round(&pr) == w2);
                        let _ = wait_notify(pr);
                    }
                }
                assert!(wait_round_park_native(w2) == WaitParkStatus::Woken);
                assert!(wait_line_unlink(line_b, w2_b));
                wait_round_retire(w1);
                wait_round_retire(w2);
                t::wait_round_free(w1);
                t::wait_round_free(w2);
                Ok(())
            };
            t::free(line_b.addr(), 8);
            end_7__
        };
        t::free(line_a.addr(), 8);
        end_6__
    });
}

#[test]
fn wait_line_wake_cap_4094_reserves_slot_4095_for_the_first_cancel_wake() {
    rt::testing::check(|| {
        let round_a: Round = wait_round_alloc(1, WAIT_BACKEND_DET, 0, WAIT_DEADLINE_NONE);
        assert!(!round_a.is_none());
        let a0: Arm = t::wait_round_arm_at(round_a, 0);
        let mut pins = Vec::new();
        for _ in 0u64..WAIT_WAKE_REF_CAP {
            let Some(p) = wait_arm_try_wake(a0) else {
                assert!(false);
                break;
            };
            pins.push(p);
        }
        assert_eq!(wait_ctl_refs(wait_round_ctl(round_a)), WAIT_WAKE_REF_CAP);
        wl_assert_no_pin(wait_arm_try_wake(a0));
        wl_assert_no_pin(wait_arm_try_claim(a0, WAIT_CLAIM_FIRST));
        let Some(cpin) = wait_round_try_cancel(round_a, 1) else {
            assert!(false);
            return Ok(());
        };
        assert!(wait_round_is_cancelled(round_a));
        assert_eq!(wait_ctl_refs(wait_round_ctl(round_a)), WAIT_FIRING_REF_MAX);
        wl_assert_no_pin(wait_round_try_cancel(round_a, 1));
        let _ = wait_notify(cpin);
        pins.into_iter().for_each(|p| {
            let _ = wait_notify(p);
        });
        assert_eq!(wait_ctl_refs(wait_round_ctl(round_a)), 0);
        wait_round_retire(round_a);
        t::wait_round_free(round_a);
        Ok(())
    });
}

#[test]
fn wait_line_non_exclusive_wake_preserves_pub_wait_without_bumping_bell() {
    rt::testing::check(|| {
        let round_a: Round = wait_round_alloc(1, WAIT_BACKEND_NATIVE, 0, WAIT_DEADLINE_NONE);
        assert!(!round_a.is_none());
        let a0: Arm = t::wait_round_arm_at(round_a, 0);
        let Some(cp) = wait_arm_try_claim(a0, WAIT_CLAIM_FIRST) else {
            assert!(false);
            return Ok(());
        };
        let Some(wp) = wait_arm_try_wake(a0) else {
            let _ = wait_notify(cp);
            assert!(false);
            return Ok(());
        };
        // Simulate owner parked in wait_round_wait_published on a READY unpublished round.
        let ctl_a = round_a.ctl();
        let cur: u64 = wait_round_ctl(round_a);
        ctl_a.store(
            (cur & 0xFFFF_FFFF_FFFF_FFF8) | WAIT_STATE_READY | WAIT_FLAG_PUB_WAIT,
            rt::sync::Ordering::Release,
        );
        assert!(!wait_notify(wp));
        assert!((wait_round_ctl(round_a) & WAIT_FLAG_PUB_WAIT) != 0);
        assert!(!wait_round_is_published(round_a));
        assert_eq!(wl_bell(round_a), 0);
        // Exclusive publish clears PUB_WAIT, sets PUBLISHED, and bumps bell once.
        assert!(!wait_notify(cp));
        assert_eq!((wait_round_ctl(round_a) & WAIT_FLAG_PUB_WAIT), 0);
        assert!(wait_round_is_published(round_a));
        assert_eq!(wl_bell(round_a), 1);
        assert_eq!(wait_ctl_refs(wait_round_ctl(round_a)), 0);
        wait_round_retire(round_a);
        t::wait_round_free(round_a);
        Ok(())
    });
}

pub(crate) fn wl_stress_claim(arm_a: Arm, tag: u32, payload_a: u64, wins_a: u64) {
    match wait_arm_try_claim(arm_a, tag) {
        None => {}
        Some(pin) => {
            t::word::<u64>(payload_a).store(tag as u64 * 10, rt::sync::Ordering::Relaxed);
            let _ = t::word::<u64>(wins_a).fetch_add(1, rt::sync::Ordering::Relaxed);
            let _ = wait_notify(pin);
        }
    }
}

#[test]
fn wait_line_native_concurrent_claims_elect_exactly_one_winner_and_publish_payload() {
    rt::testing::check(|| {
        if os::fibers_active() {
            return Ok(());
        }
        {
            if rt::tasks::width() < 2 {
                return Ok(());
            }
            let round_a: Round = wait_round_alloc(4, WAIT_BACKEND_NATIVE, 0, WAIT_DEADLINE_NONE);
            let scratch: u64 = t::cell(16, 8);
            assert!(!round_a.is_none() && scratch != 0);
            let end_9__ = {
                wait_round_retire(round_a);
                for iter in 0u64..200 {
                    let _ = t::wait_round_reset(round_a, 4, iter * 8, WAIT_DEADLINE_NONE);
                    t::word::<u64>(scratch).store(0, rt::sync::Ordering::Relaxed);
                    t::word::<u64>(scratch + 8).store(0, rt::sync::Ordering::Relaxed);
                    rt::tasks::scope(|scope_11__| {
                        let mut tasks = Vec::new();
                        for i in 0u32..4 {
                            let arm_a: Arm = t::wait_round_arm_at(round_a, i);
                            let tag: u32 = WAIT_CLAIM_FIRST + i * 2;
                            tasks.push(scope_11__.fork(
                                move || -> Result<_, std::convert::Infallible> {
                                    {
                                        wl_stress_claim(arm_a, tag, scratch, scratch + 8);
                                        Ok(())
                                    }
                                },
                            ));
                        }
                        assert!(wait_round_park_native(round_a) == WaitParkStatus::Woken);
                        let winner: u32 = wait_round_claim(round_a);
                        assert!(winner >= WAIT_CLAIM_FIRST);
                        assert!(wait_round_wait_published(round_a));
                        assert_eq!(
                            t::word::<u64>(scratch).load(rt::sync::Ordering::Acquire),
                            winner as u64 * 10
                        );
                        tasks.into_iter().for_each(|t| rt::sure(t.join()));
                    });
                    assert_eq!(
                        t::word::<u64>(scratch + 8).load(rt::sync::Ordering::Acquire),
                        1
                    );
                    wait_round_retire(round_a);
                }
                t::wait_round_free(round_a);
                Ok(())
            };
            t::free(scratch, 8);
            end_9__
        }
    });
}

#[test]
fn wait_line_native_finite_deadline_expires_cleanly() {
    rt::testing::check(|| {
        if os::fibers_active() {
            return Ok(());
        }
        {
            let _ = rt::tasks::width();
            let now: u64 = os::monotonic_ns();
            if now == 0 {
                return Ok(());
            }
            let dl: u64 = wait_deadline_from(now, 5_000_000);
            let round_a: Round = wait_round_alloc(0, WAIT_BACKEND_NATIVE, 0, dl);
            assert!(!round_a.is_none());
            assert!(wait_round_park_native(round_a) == WaitParkStatus::TimedOut);
            assert_eq!(wait_round_claim(round_a), WAIT_CLAIM_TIMEOUT);
            assert!(os::monotonic_ns() >= dl);
            wait_round_retire(round_a);
            t::wait_round_free(round_a);
            Ok(())
        }
    });
}

pub(crate) fn wl_claim_and_delay_publish(
    round_a: Round,
    arm_a: Arm,
    payload_a: u64,
    gate_a: u64,
    val: u64,
) {
    let Some(pin) = wait_arm_try_claim(arm_a, WAIT_CLAIM_FIRST) else {
        return;
    };
    t::word::<u32>(gate_a).store(1, rt::sync::Ordering::Release);
    while t::word::<u32>(gate_a).load(rt::sync::Ordering::Acquire) == 1 {
        os::yield_now();
    }
    // Wait until the owner actually registers WAIT_FLAG_PUB_WAIT before publishing.
    while (wait_round_ctl(round_a) & WAIT_FLAG_PUB_WAIT) == 0 {
        os::yield_now();
    }
    t::word::<u64>(payload_a).store(val, rt::sync::Ordering::Relaxed);
    let _ = wait_notify(pin);
}

#[test]
fn wait_line_cancel_arriving_before_claim_publish_sleeps_via_pub_wait_and_wakes_on_publish() {
    rt::testing::check(|| {
        if os::fibers_active() {
            return Ok(());
        }
        {
            if rt::tasks::width() < 2 {
                return Ok(());
            }
            let round_a: Round = wait_round_alloc(1, WAIT_BACKEND_NATIVE, 0, WAIT_DEADLINE_NONE);
            let scratch: u64 = t::cell(16, 8);
            assert!(!round_a.is_none() && scratch != 0);
            let end_15__ = {
                let payload_a: u64 = scratch;
                let gate_a: u64 = scratch + 8;
                t::word::<u64>(payload_a).store(0, rt::sync::Ordering::Relaxed);
                t::word::<u32>(gate_a).store(0, rt::sync::Ordering::Relaxed);
                let a0: Arm = t::wait_round_arm_at(round_a, 0);
                rt::tasks::scope(|scope_16__| {
                    let t = scope_16__.fork(move || -> Result<_, std::convert::Infallible> {
                        {
                            wl_claim_and_delay_publish(round_a, a0, payload_a, gate_a, 0xBEEF);
                            Ok(())
                        }
                    });
                    while t::word::<u32>(gate_a).load(rt::sync::Ordering::Acquire) == 0 {
                        os::yield_now();
                    }
                    match wait_round_try_cancel(round_a, 1) {
                        Some(cpin) => {
                            let _ = wait_notify(cpin);
                        }
                        None => {
                            assert!(false);
                        }
                    }
                    assert_eq!(wait_ctl_state(wait_round_ctl(round_a)), WAIT_STATE_READY);
                    assert!(!wait_round_is_published(round_a));
                    t::word::<u32>(gate_a).store(2, rt::sync::Ordering::Release);
                    assert!(wait_round_park_native(round_a) == WaitParkStatus::Woken);
                    assert!(wait_round_is_published(round_a));
                    assert_eq!((wait_round_ctl(round_a) & WAIT_FLAG_PUB_WAIT), 0);
                    assert!(wl_bell(round_a) >= 1);
                    assert_eq!(
                        t::word::<u64>(payload_a).load(rt::sync::Ordering::Acquire),
                        0xBEEF
                    );
                    rt::sure(t.join());
                });
                wait_round_retire(round_a);
                t::wait_round_free(round_a);
                Ok(())
            };
            t::free(scratch, 8);
            end_15__
        }
    });
}

pub(crate) fn wl_hold_pin_until_retire_wait(
    round_a: Round,
    arm_a: Arm,
    gate_a: u64,
    exclusive: bool,
) {
    let Some(pin) = (if exclusive {
        wait_arm_try_claim(arm_a, WAIT_CLAIM_FIRST)
    } else {
        wait_arm_try_wake(arm_a)
    }) else {
        return;
    };
    t::word::<u32>(gate_a).store(1, rt::sync::Ordering::Release);
    while (wait_round_ctl(round_a) & WAIT_FLAG_RETIRE_WAIT) == 0 {
        os::yield_now();
    }
    wl_assert_no_resume(wait_notify_resume(pin));
}

#[test]
fn wait_line_retire_handshake_wakes_immediately_via_retire_wait_draining_without_uaf() {
    rt::testing::check(|| {
        if os::fibers_active() {
            return Ok(());
        }
        {
            if rt::tasks::width() < 2 {
                return Ok(());
            }
            let gate_a: u64 = t::cell(8, 8);
            assert!(gate_a != 0);
            let end_19__ = {
                // Exercise both notify-only and exclusive pins, plus both NATIVE and CONT backends.
                for iter in 0u64..40 {
                    let exclusive: bool = (iter & 1) == 1;
                    let backend: u32 = if (iter & 2) == 0 {
                        WAIT_BACKEND_NATIVE
                    } else {
                        WAIT_BACKEND_CONT
                    };
                    let round_a: Round = wait_round_alloc(1, backend, 0, WAIT_DEADLINE_NONE);
                    assert!(!round_a.is_none());
                    let a0: Arm = t::wait_round_arm_at(round_a, 0);
                    t::word::<u32>(gate_a).store(0, rt::sync::Ordering::Relaxed);
                    rt::tasks::scope(|scope_21__| {
                        let t = scope_21__.fork(move || -> Result<_, std::convert::Infallible> {
                            {
                                wl_hold_pin_until_retire_wait(round_a, a0, gate_a, exclusive);
                                Ok(())
                            }
                        });
                        while t::word::<u32>(gate_a).load(rt::sync::Ordering::Acquire) == 0 {
                            os::yield_now();
                        }
                        wait_round_retire(round_a);
                        assert_eq!(wait_ctl_state(wait_round_ctl(round_a)), WAIT_STATE_IDLE);
                        assert_eq!(wait_ctl_refs(wait_round_ctl(round_a)), 0);
                        assert!(wl_bell(round_a) >= 1);
                        // Immediately free the round while the notifier is exiting to stress lifetime safety.
                        t::wait_round_free(round_a);
                        rt::sure(t.join());
                    });
                }
                Ok(())
            };
            t::free(gate_a, 8);
            end_19__
        }
    });
}

#[test]
fn wait_line_detached_cancel_chain_fires_pinned_rounds_and_drops_firing_ref() {
    rt::testing::check(|| {
        let line_a: Line = t::line_cell(WAIT_LINE_BYTES, 8);
        let r1: Round = wait_round_alloc(1, WAIT_BACKEND_NATIVE, 8, WAIT_DEADLINE_NONE);
        let r2: Round = wait_round_alloc(1, WAIT_BACKEND_CONT, 16, WAIT_DEADLINE_NONE);
        assert!(!line_a.is_none() && !r1.is_none() && !r2.is_none());
        let end_23__ = {
            wait_line_init(line_a);
            let a1: Arm = t::wait_round_arm_at(r1, 0);
            let a2: Arm = t::wait_round_arm_at(r2, 0);
            wait_arm_set_kind(a1, WAIT_ARM_CANCEL);
            wait_arm_set_kind(a2, WAIT_ARM_CANCEL);
            wait_line_push_back(line_a, a1);
            wait_line_push_back(line_a, a2);
            assert!(wait_round_begin_park_coop(r2));
            assert!(wait_round_commit_park_coop(r2));
            let head: Arm = wait_line_take_all_pinned(line_a, true, Arm::NONE);
            assert_eq!(wait_ctl_refs(wait_round_ctl(r1)), 1);
            assert_eq!(wait_ctl_refs(wait_round_ctl(r2)), 1);
            let got_a: u64 = t::cell(8, 8);
            assert!(got_a != 0);
            let end_24__ = {
                t::word::<u64>(got_a).store(0, rt::sync::Ordering::Relaxed);
                assert_eq!(
                    wait_arm_fire_detached_chain_with(head, |tok| {
                        assert!(resume_token_round(&tok) == r2);
                        assert_eq!(resume_token_target(&tok), 16);
                        assert_eq!(wait_ctl_refs(wait_round_ctl(r2)), 1);
                        resume_token_consume(tok);
                        let _ = t::word::<u64>(got_a).fetch_add(1, rt::sync::Ordering::Relaxed);
                    }),
                    2
                );
                assert_eq!(t::word::<u64>(got_a).load(rt::sync::Ordering::Acquire), 1);
                assert_eq!(wait_ctl_refs(wait_round_ctl(r1)), 0);
                assert_eq!(wait_ctl_refs(wait_round_ctl(r2)), 0);
                assert!(wait_round_is_cancelled(r1) && wait_round_is_cancelled(r2));
                assert_eq!(wait_ctl_state(wait_round_ctl(r2)), WAIT_STATE_READY);
                assert!(wait_round_park_native(r1) == WaitParkStatus::Cancelled);
                wait_round_retire(r1);
                wait_round_retire(r2);
                t::wait_round_free(r1);
                t::wait_round_free(r2);
                Ok(())
            };
            t::free(got_a, 8);
            end_24__
        };
        t::free(line_a.addr(), 8);
        end_23__
    });
}

pub(crate) fn wl_check_detached_reuse(is_cancel: bool) {
    let line_a: Line = t::line_cell(WAIT_LINE_BYTES, 8);
    assert!(!line_a.is_none());
    {
        wait_line_init(line_a);
        let live: Round = wait_round_alloc(1, WAIT_BACKEND_CONT, 0, WAIT_DEADLINE_NONE);
        let retiring: Round = wait_round_alloc(1, WAIT_BACKEND_CONT, 0, WAIT_DEADLINE_NONE);
        let stale: Round = wait_round_alloc(1, WAIT_BACKEND_CONT, 0, WAIT_DEADLINE_NONE);
        assert!(!live.is_none() && !retiring.is_none() && !stale.is_none());
        let arm: Arm = t::wait_round_arm_at(live, 0);
        let closed: Arm = t::wait_round_arm_at(retiring, 0);
        let old: Arm = t::wait_round_arm_at(stale, 0);
        let kind: u32 = if is_cancel {
            WAIT_ARM_CANCEL
        } else {
            WAIT_ARM_SOURCE
        };
        wait_arm_set_kind(arm, kind);
        wait_arm_set_kind(closed, kind);
        wait_arm_set_kind(old, kind);
        wait_line_push_back(line_a, arm);
        wait_line_push_back(line_a, closed);
        wait_line_push_back(line_a, old);
        wait_round_abort_trap(retiring);
        assert_eq!(
            wait_ctl_state(wait_round_ctl(retiring)),
            WAIT_STATE_RETIRING
        );
        // Inject a mismatched generation after enrollment; push_back rejects it at entry.
        let stale_meta: u64 = old.meta().load(rt::sync::Ordering::Relaxed);
        old.meta().store(
            (2u64 << 12u64) | (stale_meta & 0xFFF),
            rt::sync::Ordering::Relaxed,
        );
        let head: Arm = wait_line_take_all_pinned(line_a, is_cancel, Arm::NONE);
        assert!(head == arm);
        assert!(wait_line_is_empty(line_a));
        assert!(wait_line_take_all_pinned(line_a, is_cancel, Arm::NONE).is_none());
        for &a in [arm, closed, old].iter() {
            assert!(!wait_arm_is_linked(a));
            assert!(wait_arm_is_detached(a));
            assert_eq!(
                a.line().load(rt::sync::Ordering::Acquire),
                (line_a.addr() | WAIT_ARM_DETACHED_BIT)
            );
            assert!(a.prev().load(rt::sync::Ordering::Relaxed).is_none());
            assert!(a.next().load(rt::sync::Ordering::Relaxed).is_none());
            assert!(!wait_line_unlink(line_a, a));
        }
        assert_eq!(wait_ctl_refs(wait_round_ctl(retiring)), 0);
        assert_eq!(wait_ctl_refs(wait_round_ctl(stale)), 0);
        assert!(!wait_round_is_cancelled(stale));
        wait_round_retire(retiring);
        wait_round_retire(stale);
        t::wait_round_free(retiring);
        t::wait_round_free(stale);
        assert_eq!(wait_ctl_refs(wait_round_ctl(live)), 1);
        assert!(wait_round_is_cancelled(live) == is_cancel);
        assert_eq!(wait_ctl_state(wait_round_ctl(live)), WAIT_STATE_ARMING);
        assert_eq!(wait_arm_fire_detached_chain(head), 1);
        assert_eq!(wait_ctl_refs(wait_round_ctl(live)), 0);
        assert_eq!(wait_ctl_state(wait_round_ctl(live)), WAIT_STATE_READY);
        assert_eq!(wait_round_claim(live), WAIT_CLAIM_NONE);
        wait_round_retire(live);
        assert_eq!(wait_ctl_state(wait_round_ctl(live)), WAIT_STATE_IDLE);
        assert_eq!(t::wait_round_reset(live, 1, 0, WAIT_DEADLINE_NONE), 2);
        assert!(!wait_arm_is_detached(arm));
        assert!(!wait_round_is_cancelled(live));
        assert_eq!(wait_arm_kind(arm), kind);
        wait_line_push_back(line_a, arm);
        assert!(wait_arm_is_linked(arm));
        let again: Arm = wait_line_take_all_pinned(line_a, is_cancel, Arm::NONE);
        assert!(again == arm);
        assert_eq!(wait_ctl_refs(wait_round_ctl(live)), 1);
        assert_eq!(wait_arm_fire_detached_chain(again), 1);
        assert!(wait_round_is_cancelled(live) == is_cancel);
        assert_eq!(wait_ctl_state(wait_round_ctl(live)), WAIT_STATE_READY);
        assert_eq!(wait_ctl_refs(wait_round_ctl(live)), 0);
        wait_round_retire(live);
        t::wait_round_free(live);
    }
    t::free(line_a.addr(), 8);
}

#[test]
fn wait_line_detached_wakes_skip_retiring_and_stale_arms_and_allow_reuse_after_retirement() {
    rt::testing::check(|| {
        wl_check_detached_reuse(false);
        Ok(())
    });
}

#[test]
fn wait_line_detached_cancels_skip_retiring_and_stale_arms_and_allow_reuse_after_retirement() {
    rt::testing::check(|| {
        wl_check_detached_reuse(true);
        Ok(())
    });
}

#[test]
fn wait_line_cooperative_park_retries_a_changed_pin_count_and_rejects_ready_rounds() {
    rt::testing::check(|| {
        let r: Round = wait_round_alloc(1, WAIT_BACKEND_DET, 0, WAIT_DEADLINE_NONE);
        assert!(!r.is_none());
        let arm: Arm = t::wait_round_arm_at(r, 0);
        match wait_arm_try_wake(arm) {
            None => {
                assert!(false);
            }
            Some(pin) => {
                assert_eq!(wait_ctl_refs(wait_round_ctl(r)), 1);
                assert!(wait_round_begin_park_coop(r));
                assert!(!wait_notify(pin));
                assert!(!wait_round_begin_park_coop(r));
            }
        }
        assert!(wait_round_rearm(r));
        match wait_arm_try_wake(arm) {
            None => {
                assert!(false);
            }
            Some(first) => {
                let snapshot: u64 = wait_round_ctl(r);
                assert_eq!(wait_ctl_refs(snapshot), 1);
                match wait_arm_try_wake(arm) {
                    None => {
                        assert!(false);
                    }
                    Some(second) => {
                        assert_eq!(wait_ctl_refs(wait_round_ctl(r)), 2);
                        assert!(wait_round_begin_park_from(r, snapshot));
                        assert_eq!(wait_ctl_state(wait_round_ctl(r)), WAIT_STATE_PARKING);
                        assert_eq!(wait_ctl_refs(wait_round_ctl(r)), 2);
                        assert!(!wait_notify(second));
                    }
                }
                assert!(!wait_notify(first));
            }
        }
        assert_eq!(wait_ctl_refs(wait_round_ctl(r)), 0);
        assert!(!wait_round_begin_park_coop(r));
        wait_round_retire(r);
        t::wait_round_free(r);
        Ok(())
    });
}

#[test]
fn wait_line_relay_skips_a_saturated_head_without_consuming_the_reserved_cancel_pin() {
    rt::testing::check(|| {
        let line_a: Line = t::line_cell(WAIT_LINE_BYTES, 8);
        let first: Round = wait_round_alloc(1, WAIT_BACKEND_DET, 0, WAIT_DEADLINE_NONE);
        let second: Round = wait_round_alloc(1, WAIT_BACKEND_DET, 0, WAIT_DEADLINE_NONE);
        assert!(!line_a.is_none() && !first.is_none() && !second.is_none());
        let end_27__ = {
            wait_line_init(line_a);
            let head: Arm = t::wait_round_arm_at(first, 0);
            let tail: Arm = t::wait_round_arm_at(second, 0);
            wait_line_push_back(line_a, head);
            let mut pins = Vec::new();
            for _ in 0u64..WAIT_WAKE_REF_CAP {
                match wait_arm_try_wake(head) {
                    Some(pin) => {
                        pins.push(pin);
                    }
                    None => {
                        assert!(false);
                    }
                }
            }
            // Single-element circular scan terminates cleanly at tail instead of looping.
            wl_assert_no_pin(wait_line_relay_one_locked(line_a));
            wait_line_push_back(line_a, tail);
            match wait_line_relay_one_locked(line_a) {
                None => {
                    assert!(false);
                }
                Some(pin) => {
                    assert!(fire_pin_round(&pin) == second);
                    assert_eq!(fire_pin_tag(&pin), WAIT_CLAIM_NONE);
                    assert_eq!(wait_ctl_refs(wait_round_ctl(first)), WAIT_WAKE_REF_CAP);
                    assert_eq!(wait_ctl_refs(wait_round_ctl(second)), 1);
                    assert!(!wait_notify(pin));
                }
            }
            assert_eq!(wait_ctl_state(wait_round_ctl(second)), WAIT_STATE_READY);
            assert_eq!(wait_round_claim(second), WAIT_CLAIM_NONE);
            assert!(wait_line_unlink(line_a, tail));
            assert!(wait_line_take_all_pinned(line_a, false, Arm::NONE).is_none());
            assert!(!wait_arm_is_linked(head));
            pins.into_iter().for_each(|p| {
                let _ = wait_notify(p);
            });
            wait_round_retire(first);
            wait_round_retire(second);
            t::wait_round_free(first);
            t::wait_round_free(second);
            Ok(())
        };
        t::free(line_a.addr(), 8);
        end_27__
    });
}

#[test]
fn wait_line_cancellation_cannot_publish_a_claim_or_follow_the_round_across_reset() {
    rt::testing::check(|| {
        let r: Round = wait_round_alloc(1, WAIT_BACKEND_DET, 0, WAIT_DEADLINE_NONE);
        assert!(!r.is_none());
        let gen_: u64 = wait_round_gen(r);
        let arm: Arm = t::wait_round_arm_at(r, 0);
        match wait_arm_try_claim(arm, WAIT_CLAIM_FIRST) {
            None => {
                assert!(false);
            }
            Some(owner) => {
                assert!(!wait_round_begin_park_coop(r));
                match wait_round_try_cancel(r, gen_) {
                    None => {
                        assert!(false);
                    }
                    Some(cancel) => {
                        assert_eq!(wait_ctl_refs(wait_round_ctl(r)), 2);
                        assert!(!wait_notify(cancel));
                    }
                }
                assert_eq!(wait_round_claim(r), WAIT_CLAIM_FIRST);
                assert_eq!(wait_ctl_state(wait_round_ctl(r)), WAIT_STATE_READY);
                assert_eq!(wait_ctl_refs(wait_round_ctl(r)), 1);
                assert!(!wait_round_is_published(r));
                assert!(!wait_notify(owner));
            }
        }
        assert!(wait_round_is_published(r));
        assert_eq!(wait_ctl_refs(wait_round_ctl(r)), 0);
        wait_round_retire(r);
        assert_eq!(wait_ctl_state(wait_round_ctl(r)), WAIT_STATE_IDLE);
        wl_assert_no_pin(wait_round_try_cancel(r, gen_));
        assert!(!wait_round_is_cancelled(r));
        let next: u64 = t::wait_round_reset(r, 1, 0, WAIT_DEADLINE_NONE);
        wl_assert_no_pin(wait_round_try_cancel(r, gen_));
        assert_eq!(
            wait_round_ctl(r),
            wait_ctl_pack(WAIT_STATE_ARMING, 0, 0, next)
        );
        match wait_round_try_cancel(r, next) {
            None => {
                assert!(false);
            }
            Some(cancel) => {
                assert!(!wait_round_begin_park_coop(r));
                assert!(!wait_notify(cancel));
            }
        }
        wait_round_retire(r);
        t::wait_round_free(r);
        Ok(())
    });
}

pub(crate) fn wl_claim_and_abort_after_pub_wait(round_a: Round, arm_a: Arm, gate_a: u64) {
    let Some(pin) = wait_arm_try_claim(arm_a, WAIT_CLAIM_FIRST) else {
        return;
    };
    t::word::<u32>(gate_a).store(1, rt::sync::Ordering::Release);
    while (wait_round_ctl(round_a) & WAIT_FLAG_PUB_WAIT) == 0 {
        os::yield_now();
    }
    wl_assert_no_resume(wait_pin_abort(pin));
}

#[test]
fn wait_line_wait_pin_abort_wakes_pub_wait_sleeper_as_aborted_without_publishing() {
    rt::testing::check(|| {
        if os::fibers_active() {
            return Ok(());
        }
        {
            if rt::tasks::width() < 2 {
                return Ok(());
            }
            let round_a: Round = wait_round_alloc(1, WAIT_BACKEND_NATIVE, 0, WAIT_DEADLINE_NONE);
            let gate_a: u64 = t::cell(8, 8);
            assert!(!round_a.is_none() && gate_a != 0);
            let end_30__ = {
                t::word::<u32>(gate_a).store(0, rt::sync::Ordering::Relaxed);
                let a0: Arm = t::wait_round_arm_at(round_a, 0);
                rt::tasks::scope(|scope_31__| {
                    let t = scope_31__.fork(move || -> Result<_, std::convert::Infallible> {
                        {
                            wl_claim_and_abort_after_pub_wait(round_a, a0, gate_a);
                            Ok(())
                        }
                    });
                    while t::word::<u32>(gate_a).load(rt::sync::Ordering::Acquire) == 0 {
                        os::yield_now();
                    }
                    assert!(!wait_round_wait_published(round_a));
                    assert!(!wait_round_is_published(round_a));
                    assert!(wait_round_is_aborted(round_a));
                    assert!(wait_round_park_native(round_a) == WaitParkStatus::Aborted);
                    rt::sure(t.join());
                });
                assert_eq!(wait_ctl_refs(wait_round_ctl(round_a)), 0);
                wait_round_retire(round_a);
                t::wait_round_free(round_a);
                Ok(())
            };
            t::free(gate_a, 8);
            end_30__
        }
    });
}

#[test]
fn wait_line_retire_preserves_published_across_abort_trap_until_reset_and_keeps_it_false_on_wait_pin_abort()
 {
    rt::testing::check(|| {
        let slot_a: u64 = t::cell(8, 8);
        assert!(slot_a != 0);
        let end_33__ = 'defer_33: {
            let r: Round = wait_round_alloc(1, WAIT_BACKEND_NATIVE, slot_a, WAIT_DEADLINE_NONE);
            assert!(!r.is_none());
            let a0: Arm = t::wait_round_arm_at(r, 0);
            // Case 1: sender claimed before abort_trap, then published payload before/during retire.
            t::word::<u64>(slot_a).store(0, rt::sync::Ordering::Relaxed);
            let Some(p1) = wait_arm_try_claim(a0, WAIT_CLAIM_FIRST) else {
                assert!(false);
                break 'defer_33 Ok(());
            };
            wait_round_abort_trap(r);
            assert_eq!(wait_round_claim(r), WAIT_CLAIM_FIRST);
            t::word::<u64>(fire_pin_target(&p1)).store(0xDEAD_BEEF, rt::sync::Ordering::Relaxed);
            assert!(!wait_notify(p1));
            wait_round_retire(r);
            assert_eq!(wait_ctl_state(wait_round_ctl(r)), WAIT_STATE_IDLE);
            assert_eq!(wait_ctl_refs(wait_round_ctl(r)), 0);
            assert!(
                wait_round_is_published(r)
                    && wait_round_is_aborted(r)
                    && !wait_round_is_cancelled(r)
            );
            assert_eq!(
                t::word::<u64>(slot_a).load(rt::sync::Ordering::Acquire),
                0xDEAD_BEEF
            );
            // Second retire is idempotent and keeps the preserved outcome bits.
            wait_round_retire(r);
            assert!(wait_round_is_published(r) && wait_round_is_aborted(r));
            // Case 2: reset clears PUBLISHED and ABORTED; sender calling wait_pin_abort leaves PUBLISHED false.
            let _ = t::wait_round_reset(r, 1, slot_a, WAIT_DEADLINE_NONE);
            assert!(!wait_round_is_published(r) && !wait_round_is_aborted(r));
            let Some(p2) = wait_arm_try_claim(a0, WAIT_CLAIM_FIRST + 2) else {
                assert!(false);
                break 'defer_33 Ok(());
            };
            wait_round_abort_trap(r);
            wl_assert_no_resume(wait_pin_abort(p2));
            wait_round_retire(r);
            assert_eq!(wait_ctl_state(wait_round_ctl(r)), WAIT_STATE_IDLE);
            assert_eq!(wait_ctl_refs(wait_round_ctl(r)), 0);
            assert!(!wait_round_is_published(r) && wait_round_is_aborted(r));
            t::wait_round_free(r);
            Ok(())
        };
        t::free(slot_a, 8);
        end_33__
    });
}

pub(crate) fn wl_finish_after_abort_retire_wait(
    round_a: Round,
    arm_a: Arm,
    gate_a: u64,
    do_publish: bool,
) {
    let Some(pin) = wait_arm_try_claim(arm_a, WAIT_CLAIM_FIRST) else {
        return;
    };
    t::word::<u32>(gate_a).store(1, rt::sync::Ordering::Release);
    while (wait_round_ctl(round_a) & WAIT_FLAG_RETIRE_WAIT) == 0 {
        os::yield_now();
    }
    if do_publish {
        t::word::<u64>(fire_pin_target(&pin)).store(0x7777_8888, rt::sync::Ordering::Relaxed);
        let _ = wait_notify(pin);
    } else {
        wl_assert_no_resume(wait_pin_abort(pin));
    }
}

#[test]
fn wait_line_retire_drain_preserves_publish_vs_abort_outcome_from_concurrent_sender() {
    rt::testing::check(|| {
        if os::fibers_active() {
            return Ok(());
        }
        {
            if rt::tasks::width() < 2 {
                return Ok(());
            }
            let slot_a: u64 = t::cell(8, 8);
            let gate_a: u64 = t::cell(8, 8);
            assert!(slot_a != 0 && gate_a != 0);
            let end_35__ = {
                let end_36__ = {
                    for iter in 0u64..16 {
                        let do_publish: bool = (iter & 1) == 0;
                        let r: Round =
                            wait_round_alloc(1, WAIT_BACKEND_NATIVE, slot_a, WAIT_DEADLINE_NONE);
                        assert!(!r.is_none());
                        let a0: Arm = t::wait_round_arm_at(r, 0);
                        t::word::<u64>(slot_a).store(0, rt::sync::Ordering::Relaxed);
                        t::word::<u32>(gate_a).store(0, rt::sync::Ordering::Relaxed);
                        rt::tasks::scope(|scope_38__| {
                            let t =
                                scope_38__.fork(move || -> Result<_, std::convert::Infallible> {
                                    {
                                        wl_finish_after_abort_retire_wait(
                                            r, a0, gate_a, do_publish,
                                        );
                                        Ok(())
                                    }
                                });
                            while t::word::<u32>(gate_a).load(rt::sync::Ordering::Acquire) == 0 {
                                os::yield_now();
                            }
                            wait_round_abort_trap(r);
                            wait_round_retire(r);
                            assert_eq!(wait_ctl_state(wait_round_ctl(r)), WAIT_STATE_IDLE);
                            assert_eq!(wait_ctl_refs(wait_round_ctl(r)), 0);
                            assert!(wait_round_is_aborted(r));
                            assert!(wait_round_is_published(r) == do_publish);
                            if do_publish {
                                assert_eq!(
                                    t::word::<u64>(slot_a).load(rt::sync::Ordering::Acquire),
                                    0x7777_8888
                                );
                            }
                            t::wait_round_free(r);
                            rt::sure(t.join());
                        });
                    }
                    Ok(())
                };
                t::free(gate_a, 8);
                end_36__
            };
            t::free(slot_a, 8);
            end_35__
        }
    });
}

#[test]
fn wait_line_non_exclusive_wait_pin_abort_preserves_in_flight_and_published_exclusive_claims() {
    rt::testing::check(|| {
        let r1: Round = wait_round_alloc(1, WAIT_BACKEND_NATIVE, 0, WAIT_DEADLINE_NONE);
        let r2: Round = wait_round_alloc(1, WAIT_BACKEND_NATIVE, 0, WAIT_DEADLINE_NONE);
        assert!(!r1.is_none() && !r2.is_none());
        let a1: Arm = t::wait_round_arm_at(r1, 0);
        let a2: Arm = t::wait_round_arm_at(r2, 0);
        let Some(excl1) = wait_arm_try_claim(a1, WAIT_CLAIM_FIRST) else {
            assert!(false);
            return Ok(());
        };
        let Some(wake1) = wait_arm_try_wake(a1) else {
            assert!(false);
            return Ok(());
        };
        wl_assert_no_resume(wait_pin_abort(wake1));
        assert!(!wait_round_is_aborted(r1));
        assert!(!wait_round_is_published(r1));
        assert_eq!(wait_round_claim(r1), WAIT_CLAIM_FIRST);
        assert_eq!(wait_ctl_refs(wait_round_ctl(r1)), 1);
        let Some(cancel1) = wait_round_try_cancel(r1, 1) else {
            assert!(false);
            return Ok(());
        };
        wl_assert_no_resume(wait_pin_abort(cancel1));
        assert!(!wait_round_is_aborted(r1));
        assert!(wait_round_is_cancelled(r1));
        assert_eq!(wait_round_claim(r1), WAIT_CLAIM_FIRST);
        assert_eq!(wait_ctl_refs(wait_round_ctl(r1)), 1);
        let _ = wait_notify(excl1);
        assert!(wait_round_is_published(r1));
        assert!(!wait_round_is_aborted(r1));
        assert_eq!(wait_ctl_refs(wait_round_ctl(r1)), 0);
        let Some(wake_pub) = wait_arm_try_wake(a1) else {
            assert!(false);
            return Ok(());
        };
        wl_assert_no_resume(wait_pin_abort(wake_pub));
        assert!(wait_round_is_published(r1));
        assert!(!wait_round_is_aborted(r1));
        assert!(wait_round_wait_published(r1));
        assert!(wait_round_park_native(r1) == WaitParkStatus::Woken);
        assert_eq!(wait_ctl_refs(wait_round_ctl(r1)), 0);
        let Some(excl2) = wait_arm_try_claim(a2, WAIT_CLAIM_FIRST) else {
            assert!(false);
            return Ok(());
        };
        let Some(wake2) = wait_arm_try_wake(a2) else {
            assert!(false);
            return Ok(());
        };
        wl_assert_no_resume(wait_pin_abort(wake2));
        assert_eq!(wait_round_claim(r2), WAIT_CLAIM_FIRST);
        assert_eq!(wait_ctl_refs(wait_round_ctl(r2)), 1);
        let _ = wait_notify(excl2);
        assert!(wait_round_is_published(r2));
        assert!(!wait_round_is_aborted(r2));
        assert!(!wait_round_is_cancelled(r2));
        let Some(cancel2) = wait_round_try_cancel(r2, 1) else {
            assert!(false);
            return Ok(());
        };
        wl_assert_no_resume(wait_pin_abort(cancel2));
        assert!(wait_round_is_published(r2));
        assert!(!wait_round_is_aborted(r2));
        assert!(wait_round_is_cancelled(r2));
        assert_eq!(wait_round_claim(r2), WAIT_CLAIM_FIRST);
        assert_eq!(wait_ctl_refs(wait_round_ctl(r2)), 0);
        wait_round_retire(r1);
        t::wait_round_free(r1);
        wait_round_retire(r2);
        t::wait_round_free(r2);
        Ok(())
    });
}

pub(crate) fn wl_abort_non_excl_then_publish(
    round_a: Round,
    arm_a: Arm,
    gate_a: u64,
    wake_ok_a: u64,
) {
    let Some(excl) = wait_arm_try_claim(arm_a, WAIT_CLAIM_FIRST) else {
        t::word::<u32>(wake_ok_a).store(2, rt::sync::Ordering::Release);
        t::word::<u32>(gate_a).store(1, rt::sync::Ordering::Release);
        return;
    };
    let Some(wake) = wait_arm_try_wake(arm_a) else {
        let _ = wait_notify(excl);
        t::word::<u32>(wake_ok_a).store(2, rt::sync::Ordering::Release);
        t::word::<u32>(gate_a).store(1, rt::sync::Ordering::Release);
        return;
    };
    t::word::<u32>(gate_a).store(1, rt::sync::Ordering::Release);
    while (wait_round_ctl(round_a) & WAIT_FLAG_PUB_WAIT) == 0 {
        os::yield_now();
    }
    wl_assert_no_resume(wait_pin_abort(wake));
    let ok: bool = !wait_round_is_aborted(round_a)
        && (wait_round_ctl(round_a) & WAIT_FLAG_PUB_WAIT) != 0
        && wait_ctl_refs(wait_round_ctl(round_a)) == 1;
    t::word::<u32>(wake_ok_a).store(if ok { 1 } else { 2 }, rt::sync::Ordering::Release);
    let _ = wait_notify(excl);
}

#[test]
fn wait_line_non_exclusive_wait_pin_abort_does_not_wake_pub_wait_sleeper_early() {
    rt::testing::check(|| {
        if os::fibers_active() {
            return Ok(());
        }
        {
            if rt::tasks::width() < 2 {
                return Ok(());
            }
            let round_a: Round = wait_round_alloc(1, WAIT_BACKEND_NATIVE, 0, WAIT_DEADLINE_NONE);
            let gate_a: u64 = t::cell(8, 8);
            let wake_ok_a: u64 = t::cell(8, 8);
            assert!(!round_a.is_none() && gate_a != 0 && wake_ok_a != 0);
            let end_41__ = {
                let end_42__ = {
                    t::word::<u32>(gate_a).store(0, rt::sync::Ordering::Relaxed);
                    t::word::<u32>(wake_ok_a).store(0, rt::sync::Ordering::Relaxed);
                    let a0: Arm = t::wait_round_arm_at(round_a, 0);
                    rt::tasks::scope(|scope_43__| {
                        let t = scope_43__.fork(move || -> Result<_, std::convert::Infallible> {
                            {
                                wl_abort_non_excl_then_publish(round_a, a0, gate_a, wake_ok_a);
                                Ok(())
                            }
                        });
                        while t::word::<u32>(gate_a).load(rt::sync::Ordering::Acquire) == 0 {
                            os::yield_now();
                        }
                        assert!(wait_round_wait_published(round_a));
                        rt::sure(t.join());
                    });
                    assert_eq!(
                        t::word::<u32>(wake_ok_a).load(rt::sync::Ordering::Acquire),
                        1
                    );
                    assert!(wait_round_is_published(round_a));
                    assert!(!wait_round_is_aborted(round_a));
                    assert_eq!(wait_ctl_refs(wait_round_ctl(round_a)), 0);
                    wait_round_retire(round_a);
                    t::wait_round_free(round_a);
                    Ok(())
                };
                t::free(wake_ok_a, 8);
                end_42__
            };
            t::free(gate_a, 8);
            end_41__
        }
    });
}
