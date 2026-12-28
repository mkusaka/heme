//! The locks of std.sync on loom. See models.rs for what a model finds.
use crate::threads::translated::*;
use loom::sync::Arc;
use loom::thread::spawn;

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
/// Looks at every word of a value at its last place, before another thread knows it: loom has to see them made first.
fn known<T: std::fmt::Debug>(v: T) -> T {
    let _ = format!("{v:?}");
    v
}
/// An infallible block for `with`.
fn sure<T>(r: Result<T, std::convert::Infallible>) -> T {
    r.unwrap_or_else(|e| match e {})
}
const LONG: u64 = 1_000_000_000;

fn count_under_a_lock(threads: u64) {
    let m = known(Arc::new(Mutex::<u64>::new(0)));
    let ts: Vec<_> = (0..threads)
        .map(|_| {
            let m = m.clone();
            spawn(move || {
                sure(m.with(|v| {
                    *v += 1;
                    Ok(())
                }));
            })
        })
        .collect();
    sure(m.with(|v| {
        *v += 1;
        Ok(())
    }));
    for t in ts {
        t.join().unwrap();
    }
    assert_eq!(sure(m.with(|v| Ok(*v))), threads + 1);
    assert!(!m.is_locked() && !m.is_poisoned());
}
#[test]
fn a_mutex_counts_two() {
    loom::model(|| count_under_a_lock(1));
}
#[test]
fn a_mutex_counts_three() {
    loom::model(|| count_under_a_lock(2));
}
#[test]
fn a_try_does_not_wait_and_takes_nothing_away() {
    loom::model(|| {
        let m = known(Arc::new(Mutex::<u64>::new(0)));
        let n = m.clone();
        let t = spawn(move || {
            sure(n.with(|v| {
                *v += 1;
                Ok(())
            }));
        });
        let got = sure(m.try_with(|v| {
            *v += 10;
            Ok(())
        }))
        .is_some();
        t.join().unwrap();
        assert_eq!(sure(m.with(|v| Ok(*v))), if got { 11 } else { 1 });
    });
}
#[test]
fn a_raw_lock_orders_what_is_under_it() {
    loom::model(|| {
        let (word, p) = (
            known(Arc::new(Atomic::<u32>::new(MUTEX_UNLOCKED))),
            payload(),
        );
        let ts: Vec<_> = (0..2)
            .map(|_| {
                let (word, p) = (word.clone(), p.clone());
                spawn(move || {
                    mutex_lock_raw(&word);
                    put(&p, get(&p) + 1);
                    mutex_unlock_raw(&word);
                })
            })
            .collect();
        for t in ts {
            t.join().unwrap();
        }
        assert_eq!(get(&p), 2);
    });
}

/// Counts its ends. The last handle ends it, once, and in an order that every holder's use comes before.
struct Watched(Payload, Payload);
// SAFETY: loom looks at both.
unsafe impl Send for Watched {}
// SAFETY: as above.
unsafe impl Sync for Watched {}
impl Drop for Watched {
    fn drop(&mut self) {
        put(&self.1, get(&self.1) + 1);
        assert_eq!(get(&self.0), 3);
    }
}
#[test]
fn the_last_handle_of_a_shared_value_ends_it() {
    loom::model(|| {
        let (v, ends) = (payload(), payload());
        put(&v, 3);
        let s = Shared::new(Watched(v, ends.clone()));
        let ts: Vec<_> = (0..2)
            .map(|_| {
                let s = s.share();
                spawn(move || {
                    assert_eq!(s.with(|w| get(&w.0)), 3);
                    s.release();
                })
            })
            .collect();
        s.release();
        for t in ts {
            t.join().unwrap();
        }
        assert_eq!(get(&ends), 1);
    });
}
#[test]
fn one_of_two_may_take_a_shared_value_out() {
    loom::model(|| {
        let s = Shared::new(7u64);
        let u = s.share();
        let t = spawn(move || match u.try_unwrap() {
            Ok(v) => v,
            Err(u) => {
                u.release();
                0
            }
        });
        let mine = match s.try_unwrap() {
            Ok(v) => v,
            Err(s) => {
                s.release();
                0
            }
        };
        let theirs = t.join().unwrap();
        assert!(mine + theirs == 7 || mine + theirs == 0);
    });
}
#[test]
fn a_shared_mutex_keeps_every_increment_and_is_freed_once() {
    loom::model(|| {
        let s = Shared::<Mutex<u64>>::new_mutex(0);
        s.with(|m| {
            known(m);
        });
        let u = s.share();
        let total = payload();
        let all = total.clone();
        let t = spawn(move || {
            sure(u.with_mutex(|v| {
                *v += 1;
                Ok(())
            }));
            u.release_mutex_with(|v| put(&all, v));
        });
        sure(s.with_mutex(|v| {
            *v += 1;
            Ok(())
        }));
        let all = total.clone();
        s.release_mutex_with(|v| put(&all, v));
        t.join().unwrap();
        assert_eq!(get(&total), 2);
    });
}

fn flag_and_payload(
    wait: impl Fn(&WaitFlag) -> bool + Send + Sync + 'static,
    may_miss: bool,
    waiters: usize,
) {
    let (f, p, wait) = (known(Arc::new(WaitFlag::new())), payload(), Arc::new(wait));
    let ts: Vec<_> = (0..waiters)
        .map(|_| {
            let (f, p, wait) = (f.clone(), p.clone(), wait.clone());
            spawn(move || {
                let got = wait(&f);
                assert!(got || may_miss);
                if got {
                    assert_eq!(get(&p), 4);
                }
            })
        })
        .collect();
    put(&p, 4);
    f.notify_all();
    for t in ts {
        t.join().unwrap();
    }
    assert!(f.is_set());
}
/// Waits as in a scope: the waiter is on the line of the flag, and its round lies in its own frame.
fn in_a_scope(f: &WaitFlag, timeout_ns: Option<u64>) -> bool {
    os::tls_set(248, 1);
    f.wait_cancel(timeout_ns)
}
#[test]
fn a_flag_wakes_who_sleeps_on_its_word() {
    loom::model(|| flag_and_payload(|f| f.wait_cancel(None), false, 1));
}
#[test]
fn a_flag_wakes_two() {
    loom::model(|| flag_and_payload(|f| f.wait_cancel(None), false, 2));
}
#[test]
fn a_flag_wakes_the_line() {
    loom::model(|| flag_and_payload(|f| in_a_scope(f, None), false, 1));
}
#[test]
fn a_flag_wakes_two_on_the_line() {
    loom::model(|| flag_and_payload(|f| in_a_scope(f, None), false, 2));
}
#[test]
fn a_wait_with_a_limit_ends_either_way() {
    loom::model(|| flag_and_payload(|f| f.wait_timeout(LONG), true, 1));
}
#[test]
fn a_wait_on_the_line_with_a_limit_ends_either_way() {
    loom::model(|| flag_and_payload(|f| in_a_scope(f, Some(LONG)), true, 1));
}

#[test]
fn a_latch_opens_when_all_have_come() {
    loom::model(|| {
        let (l, a, b) = (known(Arc::new(Latch::new(2))), payload(), payload());
        let ts: Vec<_> = [a.clone(), b.clone()]
            .into_iter()
            .map(|p| {
                let l = l.clone();
                spawn(move || {
                    put(&p, 1);
                    l.count_down();
                })
            })
            .collect();
        l.wait();
        assert_eq!(get(&a) + get(&b), 2);
        for t in ts {
            t.join().unwrap();
        }
    });
}
#[test]
fn a_latch_with_a_limit_ends_either_way() {
    loom::model(|| {
        let (l, p) = (known(Arc::new(Latch::new(1))), payload());
        let (m, q) = (l.clone(), p.clone());
        let t = spawn(move || {
            put(&q, 1);
            m.count_down();
        });
        if l.wait_timeout(Duration { ns: LONG as i64 }) {
            assert_eq!(get(&p), 1);
        }
        t.join().unwrap();
        assert!(l.try_wait());
    });
}

#[test]
fn a_barrier_lets_both_through_with_one_leader_each_round() {
    loom::model(|| {
        let (b, a, c) = (known(Arc::new(Barrier::new(2))), payload(), payload());
        let go = |b: &Barrier, mine: &Payload, other: &Payload| {
            let mut led = 0;
            for round in 1..=2 {
                put(mine, round);
                led += u32::from(b.wait());
                assert_eq!(get(other), round);
                led += 10 * u32::from(b.wait());
            }
            led
        };
        let t = spawn({
            let (b, a, c) = (b.clone(), a.clone(), c.clone());
            move || go(&b, &c, &a)
        });
        let mine = go(&b, &a, &c);
        assert_eq!(mine + t.join().unwrap(), 22);
    });
}

#[test]
fn a_barrier_orders_what_came_before_it() {
    // With at most 2 forced changes of thread a relaxed opening is not found. This model is small enough for all orders.
    let mut every = loom::model::Builder::new();
    every.preemption_bound = None;
    every.check(|| {
        let (b, a, c) = (known(Arc::new(Barrier::new(2))), payload(), payload());
        let (b2, a2, c2) = (b.clone(), a.clone(), c.clone());
        let t = spawn(move || {
            put(&a2, 1);
            b2.wait();
            assert_eq!(get(&c2), 2);
        });
        put(&c, 2);
        b.wait();
        assert_eq!(get(&a), 1);
        t.join().unwrap();
    });
}

#[test]
fn a_semaphore_lets_one_in_at_a_time() {
    loom::model(|| {
        let (s, p) = (known(Arc::new(Semaphore::new(1))), payload());
        let ts: Vec<_> = (0..2)
            .map(|_| {
                let (s, p) = (s.clone(), p.clone());
                spawn(move || {
                    sure(s.with_permit(1, || {
                        put(&p, get(&p) + 1);
                        Ok(())
                    }));
                })
            })
            .collect();
        for t in ts {
            t.join().unwrap();
        }
        assert_eq!(get(&p), 2);
        assert_eq!(s.available_permits(), 1);
    });
}
#[test]
fn a_semaphore_wakes_the_one_that_wants_two() {
    loom::model(|| {
        let s = known(Arc::new(Semaphore::new(0)));
        let u = s.clone();
        let t = spawn(move || u.acquire(2));
        s.release(1);
        s.release(1);
        t.join().unwrap();
        assert_eq!(s.available_permits(), 0);
    });
}
