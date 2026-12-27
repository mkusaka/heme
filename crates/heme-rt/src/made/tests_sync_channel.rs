//! Translated from `std.tests.sync_channel`.
pub use crate::made::types::*;
use crate::sync::Mutex;
use crate::*;
use std::sync::Arc;

// std/sync/channel_tests.blood
#[test]
#[cfg(test)]
fn channel_u64_bounded_try_send_try_recv_recv_drain_close_into_vec_pure_vm() {
    rt::testing::check(|| {
        let ch = rt::Channel::new(3);
        assert!(ch.len() == 0 && !ch.is_closed());
        assert!(ch.try_recv().is_err());
        assert!(ch.try_send(10).is_ok());
        assert!(ch.try_send(20).is_ok());
        assert!(ch.try_send(30).is_ok());
        assert_eq!(ch.len(), 3);
        match ch.try_send(40) {
            Err(SendError::Full(item)) => {
                assert_eq!(item, 40);
            }
            _ => {
                assert!(false);
            }
        }
        let first = match ch.recv() {
            Ok(v) => v,
            Err(ChannelClosed {}) => 0,
        };
        assert_eq!(first, 10);
        assert!(ch.send(40).is_ok());
        let mut batch: Vec<u64> = Vec::new();
        assert_eq!(ch.drain(&mut batch), 3);
        assert!(batch.len() == 3 && batch[0] == 20 && batch[1] == 30 && batch[2] == 40);
        assert_eq!(ch.len(), 0);
        assert!(ch.send(50).is_ok());
        assert!(ch.send(60).is_ok());
        ch.close();
        assert!(ch.is_closed());
        match ch.try_send(70) {
            Err(SendError::Closed(item)) => {
                assert_eq!(item, 70);
            }
            _ => {
                assert!(false);
            }
        }
        match ch.send(80) {
            Err(SendError::Closed(item)) => {
                assert_eq!(item, 80);
            }
            _ => {
                assert!(false);
            }
        }
        let buffered = match ch.recv() {
            Ok(v) => v,
            Err(ChannelClosed {}) => 0,
        };
        assert_eq!(buffered, 50);
        let left = rt::Channel::into_vec(ch);
        assert!(left.len() == 1 && left[0] == 60);
        let ch2 = rt::Channel::new(2);
        ch2.close();
        match ch2.try_recv() {
            Err(error) => {
                assert!(error == TryRecvError::Closed);
            }
            _ => {
                assert!(false);
            }
        }
        let closed_hit = match 'try_1: {
            let _ = match ch2.recv() {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(ChannelClosed {}) => true,
        };
        assert!(closed_hit);
        let _ = rt::Channel::into_vec(ch2);
        Ok(())
    });
}

// std/sync/channel_tests.blood
#[test]
#[cfg(test)]
fn channel_str_growable_channel_preserves_owned_strings_in_fifo_order_pure_vm() {
    rt::testing::check(|| {
        let ch = rt::Channel::unbounded();
        assert!(ch.send(Str::lit("alpha")).is_ok());
        assert!(ch.send(Str::lit("beta")).is_ok());
        assert!(ch.send(Str::lit("gamma")).is_ok());
        let head = match ch.recv() {
            Ok(v) => v,
            Err(ChannelClosed {}) => Str::lit("closed"),
        };
        assert_eq!(&*head, "alpha");
        let mut rest: Vec<Str> = Vec::new();
        assert_eq!(ch.drain(&mut rest), 2);
        assert!(rest[0] == "beta" && rest[1] == "gamma");
        let _ = rt::Channel::into_vec(ch);
        Ok(())
    });
}

// std/sync/channel_tests.blood
#[test]
#[cfg(test)]
fn sink_release_closes_the_channel_only_when_the_last_sender_drops_pure_vm() {
    rt::testing::check(|| {
        let ch = rt::Channel::unbounded();
        let s1 = ch.sink();
        let s2 = s1.share();
        assert!(s1.try_send(11).is_ok());
        rt::Sink::release(s1);
        assert!(!ch.is_closed());
        assert!(s2.try_send(22).is_ok());
        rt::Sink::release(s2);
        assert!(ch.is_closed());
        let v1 = match ch.recv() {
            Ok(v) => v,
            Err(ChannelClosed {}) => 0,
        };
        let v2 = match ch.recv() {
            Ok(v) => v,
            Err(ChannelClosed {}) => 0,
        };
        assert!(v1 == 11 && v2 == 22);
        match ch.try_recv() {
            Err(error) => {
                assert!(error == TryRecvError::Closed);
            }
            _ => {
                assert!(false);
            }
        }
        let hit_closed = match 'try_1: {
            let _ = match ch.recv() {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(ChannelClosed {}) => true,
        };
        assert!(hit_closed);
        assert_eq!(rt::Channel::into_vec(ch).len() as u64, 0);
        Ok(())
    });
}

// std/sync/channel_tests.blood
#[test]
#[cfg(test)]
fn channel_str_into_vec_and_closed_sink_try_send_clean_up_non_copy_heap_strings_across_both_stacks()
{
    rt::testing::check(|| {
        let ch = rt::Channel::new(4);
        let sink = ch.sink();
        assert!(
            sink.try_send(rt::text(&[&"one-", &1u64, &"-heap-payload"]))
                .is_ok()
        );
        assert!(
            sink.try_send(rt::text(&[&"two-", &2u64, &"-heap-payload"]))
                .is_ok()
        );
        let first = match ch.try_recv() {
            Ok(value) => value,
            Err(..) => Str::new(),
        };
        assert_eq!(&*first, "one-1-heap-payload");
        assert!(
            sink.try_send(rt::text(&[&"three-", &3u64, &"-heap-payload"]))
                .is_ok()
        );
        let rem = rt::Channel::into_vec(ch);
        assert!(
            rem.len() == 2 && rem[0] == "two-2-heap-payload" && rem[1] == "three-3-heap-payload"
        );
        let rejected = match sink.try_send(rt::text(&[&"four-", &4u64, &"-heap-payload"])) {
            Err(SendError::Closed(item)) => item,
            _ => Str::new(),
        };
        assert_eq!(&*rejected, "four-4-heap-payload");
        rt::Sink::release(sink);
        Ok(())
    });
}

// std/sync/channel_tests.blood
#[test]
#[cfg(test)]
fn channel_u64_close_and_last_sink_release_drain_all_buffered_items_across_both_in_buf_and_out_buf_in_fifo_order()
 {
    rt::testing::check(|| {
        // 1. Explicit close with both out_buf and in_buf populated -> recv() drains all then ChannelClosed
        // 1. Explicit close with both out_buf and in_buf populated -> recv() drains all then ChannelClosed
        let ch = rt::Channel::new(10);
        for i in 1u64..6 {
            assert!(ch.try_send(i).is_ok());
        }
        assert_eq!(
            (match ch.recv() {
                Ok(v) => v,
                Err(ChannelClosed {}) => 0,
            }),
            1
        );
        // Now out_buf holds [5, 4, 3, 2]; push 6..=10 into in_buf.
        // Now out_buf holds [5, 4, 3, 2]; push 6..=10 into in_buf.
        for i in 6u64..11 {
            assert!(ch.try_send(i).is_ok());
        }
        ch.close();
        assert!(ch.is_closed() && ch.len() == 9);
        for want in 2u64..11 {
            let got = match ch.recv() {
                Ok(v) => v,
                Err(ChannelClosed {}) => 0,
            };
            assert_eq!(got, want);
        }
        assert!(
            (match 'try_4: {
                let _ = match ch.recv() {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(ChannelClosed {}) => true,
            })
        );
        match ch.try_recv() {
            Err(error) => {
                assert!(error == TryRecvError::Closed);
            }
            _ => {
                assert!(false);
            }
        }
        assert_eq!(rt::Channel::into_vec(ch).len() as u64, 0);
        // 2. Last Sink.release with both stacks populated -> try_recv() + drain() keep exact FIFO order
        // 2. Last Sink.release with both stacks populated -> try_recv() + drain() keep exact FIFO order
        let ch2 = rt::Channel::unbounded();
        let s = ch2.sink();
        for i in 1u64..5 {
            assert!(s.try_send(i).is_ok());
        }
        match ch2.try_recv() {
            Ok(value) => {
                assert_eq!(value, 1);
            }
            _ => {
                assert!(false);
            }
        }
        for i in 5u64..9 {
            assert!(s.try_send(i).is_ok());
        }
        rt::Sink::release(s);
        assert!(ch2.is_closed());
        match ch2.try_recv() {
            Ok(value) => {
                assert_eq!(value, 2);
            }
            _ => {
                assert!(false);
            }
        }
        let mut batch: Vec<u64> = vec![0];
        assert_eq!(ch2.drain(&mut batch), 6);
        assert!(batch.len() == 7 && batch[0] == 0);
        for k in 1u64..7 {
            assert_eq!(batch[k as usize], k + 2);
        }
        assert_eq!(ch2.drain(&mut batch), 0);
        match ch2.try_recv() {
            Err(error) => {
                assert!(error == TryRecvError::Closed);
            }
            _ => {
                assert!(false);
            }
        }
        assert_eq!(rt::Channel::into_vec(ch2).len() as u64, 0);
        // 3. Drain fast-swap into pre-reserved empty Vec preserves FIFO and drops old buffer cleanly
        // 3. Drain fast-swap into pre-reserved empty Vec preserves FIFO and drops old buffer cleanly
        let ch3 = rt::Channel::unbounded();
        for i in 10u64..20 {
            assert!(ch3.try_send(i).is_ok());
        }
        let mut pre: Vec<u64> = Vec::with_capacity(256);
        assert_eq!(ch3.drain(&mut pre), 10);
        assert!(pre.len() == 10 && pre[0] == 10 && pre[9] == 19);
        assert_eq!(rt::Channel::into_vec(ch3).len() as u64, 0);
        Ok(())
    });
}

// std/sync/channel_tests.blood
/// Concurrent `len()` while a single worker strictly sends before receiving (keeping true count in
/// `1..=2`) must never observe a torn `0`.
#[test]
#[cfg(test)]
fn vyukov_ring_len_snapshot_never_observes_torn_zero_during_send_before_recv() {
    rt::testing::check(|| {
        let ch = rt::Channel::new(4);
        assert!(ch.try_send(1).is_ok());
        let stop = rt::Atomic::new(0);
        let saw_bad = rt::Atomic::new(0);
        rt::tasks::scope(|scope_1__| {
            let reader = {
                let ch = &ch;
                let saw_bad = &saw_bad;
                let stop = &stop;
                scope_1__.fork(move || -> Result<_, std::convert::Infallible> {
                    while stop.load(rt::sync::Ordering::Acquire) == 0 {
                        let n = ch.len();
                        if n < 1 || n > 2 {
                            saw_bad.store(1, rt::sync::Ordering::Release);
                        }
                    }
                    Ok(())
                })
            };
            for i in 2u64..20_002 {
                assert!(ch.try_send(i).is_ok());
                assert!(ch.try_recv().is_ok());
            }
            stop.store(1, rt::sync::Ordering::Release);
            let _ = reader.join();
        });
        assert_eq!(rt::Atomic::into_inner(stop), 1);
        assert_eq!(rt::Atomic::into_inner(saw_bad), 0);
        assert_eq!(ch.len(), 1);
        assert!(matches!(ch.try_recv(), Ok(20_001)));
        let _ = rt::Channel::into_vec(ch);
        Ok(())
    });
}

// std/sync/channel_tests.blood
/// Concurrent `len()` and `is_closed()` polling while sender and receiver hammer `cap = 1` and
/// `cap = 4` channels across `PoolTasks` and across `close()` (demotion transition). `len()` must
/// stay within `0..=cap` (no underflow or overcount), `is_closed()` must be monotonic and become
/// `true` promptly after `close()`, and nothing may deadlock or stall.
#[test]
#[cfg(test)]
fn channel_len_and_is_closed_concurrent_hammering_on_cap_1_and_cap_4_across_pooltasks() {
    rt::testing::check(|| {
        if rt::sync::channel_pool_n(2) < 2 || rt::rt::fibers_active() {
            return Ok(());
        }
        let total: u64 = 4000;
        for &cap in [1u64, 4u64].iter() {
            let ch = rt::Channel::new(cap);
            let ready = rt::WaitFlag::new();
            let stop = rt::Atomic::new(0);
            let bad_len = rt::Atomic::new(0);
            let closed_regressed = rt::Atomic::new(0);
            let saw_closed = rt::Atomic::new(0);
            let polls = rt::Atomic::new(0);
            let rx_ok = rt::Atomic::new(0);
            rt::tasks::scope(|scope_2__| {
                let rx = {
                    let ch = &ch;
                    let rx_ok = &rx_ok;
                    scope_2__.fork(move || -> Result<_, std::convert::Infallible> {
                        let mut expect: u64 = 0;
                        let mut ok = true;
                        loop {
                            let v: u64 = match ch.recv() {
                                Ok(v) => v,
                                Err(_) => break,
                            };
                            if v != expect {
                                ok = false;
                            }
                            expect = expect + 1;
                        }
                        if ok && expect == total {
                            rx_ok.store(1, rt::sync::Ordering::Release);
                        };
                        Ok(())
                    })
                };
                let obs = {
                    let bad_len = &bad_len;
                    let ch = &ch;
                    let closed_regressed = &closed_regressed;
                    let polls = &polls;
                    let ready = &ready;
                    let saw_closed = &saw_closed;
                    let stop = &stop;
                    scope_2__.fork(move || -> Result<_, std::convert::Infallible> {
                        let mut prev_closed = false;
                        let mut closed_checks: u64 = 0;
                        let mut count: u64 = 0;
                        loop {
                            let n: u64 = ch.len();
                            if n > cap {
                                bad_len.store(1, rt::sync::Ordering::Release);
                            }
                            let c: bool = ch.is_closed();
                            ready.notify_all();
                            if prev_closed && !c {
                                closed_regressed.store(1, rt::sync::Ordering::Release);
                            }
                            if c {
                                prev_closed = true;
                                closed_checks = closed_checks + 1;
                            }
                            count = count + 1;
                            if closed_checks >= 64 && stop.load(rt::sync::Ordering::Acquire) != 0 {
                                break;
                            }
                        }
                        if prev_closed {
                            saw_closed.store(1, rt::sync::Ordering::Release);
                        }
                        polls.store(count, rt::sync::Ordering::Release);
                        Ok(())
                    })
                };
                assert!(ready.wait_timeout(5_000_000_000));
                for i in 0u64..total {
                    assert!(ch.send(i).is_ok());
                }
                ch.close();
                assert!(ch.is_closed());
                stop.store(1, rt::sync::Ordering::Release);
                let _ = rx.join();
                let _ = obs.join();
            });
            rt::WaitFlag::close(ready);
            assert_eq!(rt::Atomic::into_inner(stop), 1);
            assert_eq!(rt::Atomic::into_inner(bad_len), 0);
            assert_eq!(rt::Atomic::into_inner(closed_regressed), 0);
            assert_eq!(rt::Atomic::into_inner(saw_closed), 1);
            assert!(rt::Atomic::into_inner(polls) >= 64);
            assert_eq!(rt::Atomic::into_inner(rx_ok), 1);
            assert!(ch.is_closed() && ch.len() == 0);
            let _ = rt::Channel::into_vec(ch);
        }
        Ok(())
    });
}

// std/sync/channel_tests.blood
#[test]
#[cfg(test)]
fn channel_recv_race_and_all_end_the_waits_that_no_longer_matter_and_report_the_first_outcome() {
    rt::testing::check(|| {
        let ch = rt::Channel::new(1);
        let mut ch_scope = Scoped::new(ch, rt::Channel::release);
        let ch = &mut *ch_scope;
        {
            let won: u64 = rt::sure({
                let won_1__ = rt::tasks::Winner::new();
                let won_1__ = &won_1__;
                rt::tasks::scope(|scope_1__| {
                    let arm_1_0__ = {
                        let ch = &*ch;
                        scope_1__.fork(move || {
                            won_1__.arm(0, || -> Result<_, std::convert::Infallible> {
                                Ok(ch.recv().unwrap_or(0))
                            })
                        })
                    };
                    let arm_1_1__ = scope_1__.fork(move || {
                        won_1__.arm(1, || -> Result<_, std::convert::Infallible> { Ok(5) })
                    });
                    won_1__.pick([arm_1_0__.join(), arm_1_1__.join()])
                })
            });
            assert_eq!(won, 5);
            let first: u64 = match 'try_2: {
                let (a, b): (u64, u64) = match rt::tasks::scope(|scope_3__| {
                    let arm_3_0__ = scope_3__.fork(move || {
                        rt::tasks::all_arm(|| -> Result<_, rt::OneOf2<ChStopped, ChannelClosed>> {
                            Ok(rt::sync::ch_stop_after(20).map_err(rt::OneOf2::A)?)
                        })
                    });
                    let arm_3_1__ = {
                        let ch = &*ch;
                        scope_3__.fork(move || {
                            rt::tasks::all_arm(
                                || -> Result<_, rt::OneOf2<ChStopped, ChannelClosed>> {
                                    Ok(ch.recv().map_err(rt::OneOf2::B)?)
                                },
                            )
                        })
                    };
                    match (arm_3_0__.join(), arm_3_1__.join()) {
                        (Ok(v0__), Ok(v1__)) => Ok((v0__, v1__)),
                        (v0__, v1__) => {
                            Err(rt::tasks::first_failure([v0__.err(), v1__.err()], |_| {
                                false
                            }))
                        }
                    }
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(a + b)
            } {
                Ok(v) => v,
                Err(rt::OneOf2::A(ChStopped {})) => 1,
                Err(rt::OneOf2::B(ChannelClosed {})) => 2,
            };
            assert!(first == 1 && !ch.is_closed());
            Ok(())
        }
    });
}

// std/sync/channel_tests.blood
#[test]
#[cfg(test)]
fn channel_in_a_cancelled_scope_recv_takes_what_is_there_send_fills_the_room_and_neither_waits() {
    rt::testing::check(|| {
        let ch = rt::Channel::new(2);
        let mut ch_scope = Scoped::new(ch, rt::Channel::release);
        let ch = &mut *ch_scope;
        {
            rt::tasks::scope(|scope_1__| {
                rt::tasks::scope_token().cancel();
                assert!(ch.send(1).is_ok() && ch.send(2).is_ok());
                let back: u64 = match ch.send(3) {
                    Err(SendError::Closed(item)) => item,
                    _ => 0,
                };
                assert_eq!(back, 3);
                let (a, b): (u64, u64) = (ch.recv().unwrap_or(0), ch.recv().unwrap_or(0));
                assert!(a == 1 && b == 2);
                assert!(matches!(ch.recv(), Err(_)) && rt::tasks::scope_cancelled());
                assert!(matches!(
                    ch.recv_timeout(60_000_000_000),
                    Err(RecvTimeoutError::Closed)
                ));
                // Cancelled beats late.
                // Cancelled beats late.
                assert!(matches!(ch.recv_timeout(1), Err(RecvTimeoutError::Closed)));
            });
            assert!(!ch.is_closed() && ch.send(4).is_ok() && ch.recv().unwrap_or(0) == 4);
            Ok(())
        }
    });
}

// std/sync/channel_tests.blood
#[test]
#[cfg(test)]
fn channel_a_wait_that_ends_by_a_cancel_takes_no_wake_away_from_the_ones_that_go_on() {
    rt::testing::check(|| {
        if rt::rt::fibers_active() {
            return Ok(());
        }
        {
            for round in 1u64..=300 {
                let ns: u64 = (round * 977) % 40_000;
                // One item for two receivers, one of them cancelled. A lost wake parks the other for good.
                // One item for two receivers, one of them cancelled. A lost wake parks the other for good.
                let ch = rt::Channel::new(1);
                let got: u64 = rt::tasks::scope(|scope_2__| {
                    let live = {
                        let ch = &ch;
                        scope_2__.fork(move || -> Result<_, std::convert::Infallible> {
                            Ok(ch.recv().unwrap_or(0))
                        })
                    };
                    let other = {
                        let ch = &ch;
                        scope_2__.fork(move || -> Result<_, std::convert::Infallible> {
                            Ok(rt::sync::ch_recv_cancelled_after(ch, ns))
                        })
                    };
                    assert!(ch.send(round).is_ok());
                    let b: u64 = rt::sure(other.join());
                    if b != 0 {
                        ch.close();
                    }
                    rt::sure(live.join()) + b
                });
                assert_eq!(got, round);
                rt::Channel::release(ch);
                // Two senders at a full channel, one of them cancelled.
                // Two senders at a full channel, one of them cancelled.
                let full = rt::Channel::new(1);
                assert!(full.try_send(1).is_ok());
                let sum: u64 = rt::tasks::scope(|scope_3__| {
                    let live = {
                        let full = &full;
                        scope_3__.fork(move || -> Result<_, std::convert::Infallible> {
                            Ok(full.send(2).is_ok())
                        })
                    };
                    let other = {
                        let full = &full;
                        scope_3__.fork(move || -> Result<_, std::convert::Infallible> {
                            Ok(rt::sync::ch_send_cancelled_after(full, 4, ns))
                        })
                    };
                    let a: u64 = full.recv().unwrap_or(0);
                    let went_in: bool = rt::sure(other.join());
                    let b: u64 = full.recv().unwrap_or(0);
                    let c: u64 = if went_in { full.recv().unwrap_or(0) } else { 4 };
                    assert!(rt::sure(live.join()));
                    a + b + c
                });
                assert!(sum == 7 && full.len() == 0);
                rt::Channel::release(full);
            }
            Ok(())
        }
    });
}
