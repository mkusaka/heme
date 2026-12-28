//! `wait_line` on loom. Every order of the threads' steps is tried, or every one with at most `LOOM_MAX_PREEMPTIONS` forced
//! changes of thread. A model fails on a wrong answer, a deadlock (a lost wake), a race on the payload, and a touch of a freed round.
use crate::threads::translated::*;
use loom::thread::spawn;
use std::sync::Arc;

/// What a sender hands over. It is no atomic, so loom sees whether the publication orders it.
type Payload = Arc<loom::cell::UnsafeCell<u64>>;
fn put(p: &Payload, v: u64) {
    // SAFETY: loom checks it.
    p.with_mut(|p| unsafe { *p = v });
}
fn get(p: &Payload) -> u64 {
    // SAFETY: loom checks it.
    p.with(|p| unsafe { *p })
}
fn payload() -> Payload {
    Arc::new(loom::cell::UnsafeCell::new(0))
}
fn round(arms: u32, backend: u32) -> Round {
    wait_round_alloc(arms, backend, 0, WAIT_DEADLINE_NONE)
}
fn arm(r: Round, i: u32) -> Arm {
    // SAFETY: the models only ask for arms that they made.
    unsafe { wait_round_arm_at(r, i) }
}
fn free(r: Round) {
    // SAFETY: what the models are there to check.
    unsafe { wait_round_free(r) }
}
fn line() -> Line {
    // SAFETY: 8 bytes that are never freed, used under the lock of the model.
    let l = unsafe { Line::at(os::alloc(8, 8)) };
    wait_line_init(l);
    l
}

/// `wake` against the park, and the retirement and free right after: the waker's last touch comes before the free.
fn one_wake(backend_exclusive: bool) {
    let (r, p) = (round(1, WAIT_BACKEND_NATIVE), payload());
    // The pin is taken where the line's lock would keep the round alive.
    let pin = if backend_exclusive {
        wait_arm_try_claim(arm(r, 0), WAIT_CLAIM_FIRST)
    } else {
        wait_arm_try_wake(arm(r, 0))
    }
    .unwrap();
    let q = p.clone();
    let t = spawn(move || {
        if backend_exclusive {
            put(&q, 7);
        }
        wait_notify(pin);
    });
    assert_eq!(wait_round_park_native(r), WaitParkStatus::Woken);
    if backend_exclusive {
        assert_eq!(get(&p), 7);
    }
    wait_round_retire(r);
    free(r);
    t.join().unwrap();
}
#[test]
fn notify_wakes_a_parked_round_that_is_freed_at_once() {
    loom::model(|| one_wake(false));
}
#[test]
fn publish_orders_the_payload_and_the_round_is_freed_at_once() {
    loom::model(|| one_wake(true));
}

#[test]
fn retire_waits_for_a_pin_in_flight() {
    for backend in [WAIT_BACKEND_NATIVE, WAIT_BACKEND_CONT] {
        for exclusive in [false, true] {
            loom::model(move || {
                let r = round(1, backend);
                let pin = if exclusive {
                    wait_arm_try_claim(arm(r, 0), WAIT_CLAIM_FIRST)
                } else {
                    wait_arm_try_wake(arm(r, 0))
                }
                .unwrap();
                let t = spawn(move || assert!(wait_notify_resume(pin).is_none()));
                wait_round_retire(r);
                assert_eq!(wait_ctl_state(wait_round_ctl(r)), WAIT_STATE_IDLE);
                free(r);
                t.join().unwrap();
            });
        }
    }
}

#[test]
fn retire_waits_for_two_pins() {
    loom::model(|| {
        let r = round(1, WAIT_BACKEND_NATIVE);
        let (a, b) = (
            wait_arm_try_wake(arm(r, 0)).unwrap(),
            wait_arm_try_wake(arm(r, 0)).unwrap(),
        );
        let t = spawn(move || {
            wait_notify(a);
        });
        let u = spawn(move || {
            wait_notify(b);
        });
        wait_round_retire(r);
        free(r);
        t.join().unwrap();
        u.join().unwrap();
    });
}

#[test]
fn two_claims_elect_one() {
    loom::model(|| {
        let (r, p) = (round(2, WAIT_BACKEND_NATIVE), payload());
        let lock = Arc::new(loom::sync::Mutex::new(true));
        let ts: Vec<_> = (0..2)
            .map(|i| {
                let (p, lock) = (p.clone(), lock.clone());
                spawn(move || {
                    // As the line's lock would: the round is only looked at while its owner has not taken the arm back.
                    let live = lock.lock().unwrap();
                    let pin = if *live {
                        wait_arm_try_claim(arm(r, i), WAIT_CLAIM_FIRST + 2 * i)
                    } else {
                        None
                    };
                    drop(live);
                    if let Some(pin) = pin {
                        put(&p, u64::from(WAIT_CLAIM_FIRST + 2 * i));
                        wait_notify(pin);
                    }
                })
            })
            .collect();
        assert_eq!(wait_round_park_native(r), WaitParkStatus::Woken);
        assert_eq!(get(&p), u64::from(wait_round_claim(r)));
        *lock.lock().unwrap() = false;
        wait_round_retire(r);
        free(r);
        for t in ts {
            t.join().unwrap();
        }
    });
}

#[test]
fn a_cancel_does_not_take_back_a_claim() {
    loom::model(|| {
        let (r, p) = (round(1, WAIT_BACKEND_NATIVE), payload());
        let pin = wait_arm_try_claim(arm(r, 0), WAIT_CLAIM_FIRST).unwrap();
        let cancel = wait_round_try_cancel(r, 1).unwrap();
        let q = p.clone();
        let t = spawn(move || {
            put(&q, 9);
            wait_notify(pin);
        });
        let u = spawn(move || {
            wait_notify(cancel);
        });
        assert_eq!(wait_round_park_native(r), WaitParkStatus::Woken);
        assert_eq!(get(&p), 9);
        wait_round_retire(r);
        free(r);
        t.join().unwrap();
        u.join().unwrap();
    });
}

#[test]
fn an_aborted_claim_wakes_without_a_payload() {
    loom::model(|| {
        let r = round(1, WAIT_BACKEND_NATIVE);
        let pin = wait_arm_try_claim(arm(r, 0), WAIT_CLAIM_FIRST).unwrap();
        let t = spawn(move || assert!(wait_pin_abort(pin).is_none()));
        assert!(!wait_round_wait_published(r));
        assert!(wait_round_is_aborted(r) && !wait_round_is_published(r));
        wait_round_retire(r);
        free(r);
        t.join().unwrap();
    });
}

/// The owner gives up while a sender publishes: afterwards it can tell whether there is a payload to drop.
#[test]
fn an_abort_of_the_owner_keeps_what_the_sender_did() {
    for publish in [true, false] {
        loom::model(move || {
            let (r, p) = (round(1, WAIT_BACKEND_NATIVE), payload());
            let pin = wait_arm_try_claim(arm(r, 0), WAIT_CLAIM_FIRST).unwrap();
            let q = p.clone();
            let t = spawn(move || {
                if publish {
                    put(&q, 5);
                    wait_notify(pin);
                } else {
                    wait_pin_abort(pin);
                }
            });
            wait_round_abort_trap(r);
            wait_round_retire(r);
            assert!(wait_round_is_aborted(r));
            assert_eq!(wait_round_is_published(r), publish);
            if publish {
                assert_eq!(get(&p), 5);
            }
            free(r);
            t.join().unwrap();
        });
    }
}

/// The way of a condition variable: everyone is taken off the line under the lock and fired after it. The owner that sees the mark
/// on its arm does not take the lock at all.
fn detached(is_cancel: bool, uncounted: bool) {
    let l = line();
    let lock = Arc::new(loom::sync::Mutex::new(()));
    let r = round(1, WAIT_BACKEND_NATIVE);
    let a = arm(r, 0);
    wait_line_push_back(l, a);
    let t = spawn({
        let lock = lock.clone();
        move || {
            let g = lock.lock().unwrap();
            let head = if uncounted {
                wait_line_detach_all_uc(l, is_cancel, Arm::NONE)
            } else {
                wait_line_take_all_pinned(l, is_cancel, Arm::NONE)
            };
            drop(g);
            if uncounted {
                wait_line_fire_chain_uc(head)
            } else {
                wait_arm_fire_detached_chain(head)
            }
        }
    });
    assert_eq!(
        wait_round_park_native(r),
        if is_cancel {
            WaitParkStatus::Cancelled
        } else {
            WaitParkStatus::Woken
        }
    );
    if !wait_arm_is_detached(a) {
        let _g = lock.lock().unwrap();
        wait_line_unlink(l, a);
    }
    wait_round_retire(r);
    free(r);
    assert_eq!(t.join().unwrap(), 1);
}
#[test]
fn a_detached_chain_wakes_and_leaves_the_round_alone() {
    loom::model(|| detached(false, false));
    loom::model(|| detached(true, false));
}
#[test]
fn a_detached_chain_without_step_counts_does_the_same() {
    loom::model(|| detached(false, true));
    loom::model(|| detached(true, true));
}

/// A waiter that leaves by itself races with the one that empties the line.
#[test]
fn a_waiter_leaves_while_the_line_is_emptied() {
    for uncounted in [false, true] {
        loom::model(move || {
            let l = line();
            let lock = Arc::new(loom::sync::Mutex::new(()));
            let r = round(1, WAIT_BACKEND_NATIVE);
            let a = arm(r, 0);
            wait_line_push_back(l, a);
            let t = spawn({
                let lock = lock.clone();
                move || {
                    let g = lock.lock().unwrap();
                    let head = if uncounted {
                        wait_line_detach_all_uc(l, false, Arm::NONE)
                    } else {
                        wait_line_take_all_pinned(l, false, Arm::NONE)
                    };
                    drop(g);
                    if uncounted {
                        wait_line_fire_chain_uc(head)
                    } else {
                        wait_arm_fire_detached_chain(head)
                    }
                }
            });
            if !wait_arm_is_detached(a) {
                let _g = lock.lock().unwrap();
                wait_line_unlink(l, a);
            }
            wait_round_retire(r);
            free(r);
            assert!(t.join().unwrap() <= 1);
        });
    }
}

/// Two wakes and one that parks twice: none is lost, and both rounds of waiting end.
#[test]
fn a_round_is_used_again_for_the_next_wake() {
    loom::model(|| {
        let l = line();
        let state = Arc::new(loom::sync::Mutex::new(0));
        let r = round(1, WAIT_BACKEND_NATIVE);
        let a = arm(r, 0);
        let t = spawn({
            let state = state.clone();
            move || {
                for _ in 0..2 {
                    let mut s = state.lock().unwrap();
                    *s += 1;
                    let arm = wait_line_pop_front(l);
                    let pin = if arm.is_none() {
                        None
                    } else {
                        wait_arm_try_wake(arm)
                    };
                    drop(s);
                    if let Some(pin) = pin {
                        wait_notify(pin);
                    }
                }
            }
        });
        for want in 1..=2 {
            loop {
                let s = state.lock().unwrap();
                if *s >= want {
                    break;
                }
                wait_line_push_back(l, a);
                drop(s);
                assert_eq!(wait_round_park_native(r), WaitParkStatus::Woken);
                let s = state.lock().unwrap();
                wait_line_unlink(l, a);
                drop(s);
                wait_round_retire(r);
                // SAFETY: made with one arm.
                unsafe { wait_round_reset(r, 1, 0, WAIT_DEADLINE_NONE) };
            }
        }
        t.join().unwrap();
        wait_round_retire(r);
        free(r);
    });
}

/// One continuation that parks, two that wake it: exactly one gets the token.
#[test]
fn one_waker_gets_the_continuation() {
    loom::model(|| {
        let r = round(1, WAIT_BACKEND_CONT);
        let pins = [
            wait_arm_try_wake(arm(r, 0)).unwrap(),
            wait_arm_try_wake(arm(r, 0)).unwrap(),
        ];
        let ts = pins.map(|pin| {
            spawn(move || match wait_notify_resume(pin) {
                Some(token) => {
                    resume_token_consume(token);
                    1
                }
                None => 0,
            })
        });
        let parked = wait_round_begin_park_coop(r) && wait_round_commit_park_coop(r);
        let tokens: i32 = ts.into_iter().map(|t| t.join().unwrap()).sum();
        assert_eq!(tokens, i32::from(parked));
        wait_round_retire(r);
        free(r);
    });
}
