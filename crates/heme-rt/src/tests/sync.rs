//! The behaviour that the tests of `std.sync` check, from `channel_tests.blood`, `mutex_tests.blood`,
//! `wait_flag_tests.blood` and `barrier_tests.blood`.
use crate::sync::*;
use crate::tasks::{parallel_for, run_workers, scope};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};

fn ms(n: u64) {
    std::thread::sleep(Duration::from_millis(n));
}

#[test]
fn a_bounded_channel_keeps_order_and_tells_full_empty_and_closed() {
    let ch = Channel::new(2);
    assert_eq!(ch.try_recv(), Err(TryRecvError::Empty));
    assert_eq!((ch.try_send(1), ch.try_send(2)), (Ok(()), Ok(())));
    assert_eq!(ch.try_send(3), Err(SendError::Full(3)));
    assert_eq!((ch.len(), ch.recv(), ch.try_send(3)), (2, Ok(1), Ok(())));
    ch.close();
    assert!(ch.is_closed());
    assert_eq!(ch.send(4), Err(SendError::Closed(4)));
    assert_eq!((ch.recv(), ch.try_recv()), (Ok(2), Ok(3)));
    assert_eq!(
        (ch.recv(), ch.try_recv()),
        (Err(ChannelClosed), Err(TryRecvError::Closed))
    );
}

#[test]
fn drain_and_into_vec_return_the_oldest_first() {
    let ch = Channel::unbounded();
    let sink = ch.sink();
    (0..5).for_each(|i| sink.send(crate::Str::from(i.to_string())).unwrap());
    let mut out = vec![crate::Str::from("before")];
    assert_eq!((ch.recv().unwrap(), ch.drain(&mut out)), ("0".into(), 4));
    assert_eq!(out, ["before", "1", "2", "3", "4"]);
    sink.send("5".into()).unwrap();
    assert_eq!(ch.into_vec(), ["5"]);
    assert_eq!(sink.send("6".into()), Err(SendError::Closed("6".into())));
}

#[test]
fn the_last_sink_closes_the_channel_and_a_late_one_does_not_open_it() {
    let ch = Channel::new(4);
    let (a, b) = (ch.sink(), ch.sink().share());
    a.send(1).unwrap();
    a.release();
    assert!(!ch.is_closed());
    scope(|s| {
        let last = s.fork(|| (ch.recv(), ch.recv()));
        ms(10);
        b.release();
        assert_eq!(last.join(), (Ok(1), Err(ChannelClosed)));
    });
    assert_eq!(ch.sink().send(2), Err(SendError::Closed(2)));
}

#[test]
fn the_last_receiver_closes_the_channel_for_blocked_senders() {
    let ch = Channel::new(1);
    ch.send(1).unwrap();
    scope(|s| {
        let blocked = s.fork(|| ch.send(2));
        ch.with_receiver(|r| {
            drop(r.share());
            ms(10);
            assert!(!r.is_closed());
        });
        assert_eq!(blocked.join(), Err(SendError::Closed(2)));
    });
    assert_eq!(ch.into_vec(), [1]);
}

#[test]
fn several_senders_and_receivers_pass_every_item_once() {
    for cap in [1, 4, 100, 0] {
        let ch = Channel::new(cap);
        let left = AtomicU64::new(4);
        let got = run_workers(8, |w| {
            if w < 4 {
                (0..2_000).for_each(|i| ch.send(w * 2_000 + i).unwrap());
                if left.fetch_sub(1, SeqCst) == 1 {
                    ch.close();
                }
                return Vec::new();
            }
            std::iter::from_fn(|| ch.recv().ok()).collect::<Vec<u64>>()
        });
        // Each receiver sees the items of one sender in order.
        for v in &got {
            for w in 0..4 {
                let own: Vec<_> = v.iter().filter(|i| **i / 2_000 == w).collect();
                assert!(own.is_sorted());
            }
        }
        let mut all: Vec<u64> = got.into_iter().flatten().collect();
        all.sort_unstable();
        assert_eq!(all, (0..8_000).collect::<Vec<_>>(), "{cap}");
    }
}

#[test]
fn close_wakes_every_receiver_and_a_burst_wakes_enough() {
    let ch = Channel::<u64>::unbounded();
    let sum = AtomicU64::new(0);
    scope(|s| {
        for _ in 0..12 {
            s.fork(|| {
                while let Ok(i) = ch.recv() {
                    sum.fetch_add(i, SeqCst);
                    ms(1);
                }
            });
        }
        ms(20);
        (0..100).for_each(|i| ch.send(i).unwrap());
        ms(5);
        ch.close();
    });
    assert_eq!(sum.into_inner(), (0..100).sum());
}

#[test]
fn recv_timeout_tells_time_from_end() {
    let ch = Channel::<u8>::new(1);
    let start = Instant::now();
    assert_eq!(ch.recv_timeout(20_000_000), Err(RecvTimeoutError::Timeout));
    assert!(start.elapsed() >= Duration::from_millis(20));
    assert_eq!(ch.recv_timeout(0), Err(RecvTimeoutError::Timeout));
    ch.send(1).unwrap();
    assert_eq!(ch.recv_timeout(0), Ok(1));
    ch.close();
    assert_eq!(ch.recv_timeout(u64::MAX), Err(RecvTimeoutError::Closed));
}

#[test]
fn a_mutex_excludes_and_returns_what_the_body_made() {
    let m = Mutex::new((0u64, 0u64));
    parallel_for(8, |_| {
        for _ in 0..5_000 {
            m.with(|v| {
                assert_eq!(v.0, v.1);
                v.0 += 1;
                std::hint::black_box(&v);
                v.1 += 1;
            });
        }
    });
    assert_eq!(m.with(|v| v.0), 40_000);
    assert!(!m.is_locked());
    m.with(|_| assert!(m.is_locked() && m.try_with(|_| ()).is_none()));
    assert_eq!(m.try_with(|v| v.1), Some(40_000));
    assert_eq!(m.into_inner(), (40_000, 40_000));
}

#[test]
fn a_mutex_stops_on_a_second_lock_and_after_a_panic() {
    let stops = |f: &dyn Fn()| catch_unwind(AssertUnwindSafe(f)).is_err();
    let m = Mutex::new(0);
    assert!(stops(&|| m.with(|_| m.with(|_| ()))));
    // The panic went through the outer body.
    assert!(stops(&|| m.with(|_| ())));
    assert!(stops(&|| _ = m.try_with(|_| ())));
}

#[test]
fn a_flag_wakes_all_who_wait_and_stays_set() {
    let flag = WaitFlag::new();
    assert!(!flag.is_set() && !flag.wait_timeout(0) && !flag.wait_timeout(5_000_000));
    assert!(!flag.wait_cancel(Some(5_000_000)));
    let woken = run_workers(5, |w| {
        if w == 0 {
            ms(10);
            flag.notify_all();
        }
        if w % 2 == 0 {
            flag.wait_timeout(u64::MAX)
        } else {
            flag.wait_cancel(None)
        }
    });
    assert_eq!(woken, [true; 5]);
    assert!(flag.is_set() && flag.wait_timeout(0));
    // Set wins over a cancelled scope.
    scope(|s| {
        s.token().cancel();
        assert!(flag.wait_cancel(None));
        assert!(!WaitFlag::new().wait_cancel(None));
    });
    flag.close();
}

#[test]
fn a_barrier_lets_one_lead_each_round() {
    let b = Barrier::new(6);
    let (inside, leads) = (AtomicU64::new(0), AtomicU64::new(0));
    parallel_for(6, |_| {
        for round in 1..=50 {
            inside.fetch_add(1, SeqCst);
            if b.wait() {
                leads.fetch_add(1, SeqCst);
            }
            assert!(inside.load(SeqCst) >= 6 * round);
            b.wait();
        }
    });
    assert_eq!((leads.into_inner(), b.parties()), (50, 6));
    assert!(Barrier::new(1).wait());
}
