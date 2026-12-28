//! The behaviour that the tests of `std.tasks` check, from `tasks_tests.blood` and its neighbours.
//! What they check of fibers, exported functions and the memory layout has no counterpart here.
use crate::service::Service;
use crate::sync::{Barrier, Channel, Mutex, WaitFlag};
use crate::tasks::*;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};

fn ms(n: u64) {
    std::thread::sleep(Duration::from_millis(n));
}

fn fails<R>(f: impl FnOnce() -> R) -> crate::Str {
    let Err(panic) = catch_unwind(AssertUnwindSafe(f)) else {
        panic!("this has to panic");
    };
    let text = panic.downcast_ref::<crate::Str>().cloned();
    text.or_else(|| {
        panic
            .downcast_ref::<&str>()
            .map(|s| crate::Str::from(s.to_string()))
    })
    .unwrap_or_default()
}

#[test]
fn forks_run_on_the_pool_and_joins_return_each_childs_own_ok_or_err() {
    let me = std::thread::current().id();
    let got = scope(|s| {
        let flag = WaitFlag::new();
        let flag = &*Box::leak(Box::new(flag));
        let a = s.fork(|| {
            flag.notify_all();
            (std::thread::current().id(), Ok::<u64, crate::Str>(7))
        });
        // The task runs while this thread waits for something else.
        assert!(flag.wait_timeout(10_000_000_000));
        let b = s.fork(|| Err::<u64, crate::Str>("no".into()));
        (a.join(), b.join())
    });
    assert_ne!(got.0.0, me);
    assert_eq!((got.0.1, got.1), (Ok(7), Err("no".into())));
}

#[test]
fn forks_nested_three_deep_reach_every_leaf_once() {
    fn tree(depth: u32, hits: &AtomicU64) {
        if depth == 0 {
            hits.fetch_add(1, SeqCst);
            return;
        }
        scope(|s| {
            for _ in 0..12 {
                s.fork(|| tree(depth - 1, hits));
            }
        });
    }
    let hits = AtomicU64::new(0);
    tree(3, &hits);
    assert_eq!(hits.load(SeqCst), 12 * 12 * 12);
}

#[test]
fn a_scope_with_two_places_never_runs_more_than_two() {
    for places in [1, 2, 3] {
        let (now, most) = (AtomicU64::new(0), AtomicU64::new(0));
        let sum: u64 = scope_with(places, |s| {
            let one = |i: u64| {
                most.fetch_max(now.fetch_add(1, SeqCst) + 1, SeqCst);
                ms(3);
                now.fetch_sub(1, SeqCst);
                i
            };
            let tasks: Vec<_> = (0..6).map(|i| s.fork(move || one(i))).collect();
            tasks.into_iter().map(Task::join).sum()
        });
        assert_eq!(sum, 15);
        assert!(
            most.load(SeqCst) <= places,
            "{} of {places}",
            most.load(SeqCst)
        );
    }
}

/// The third fork waits for a place, and the first to end is not the first that began.
#[test]
fn a_place_goes_to_whichever_child_ends_first() {
    let ch = Channel::new(1);
    let got = scope_with(2, |s| {
        let waiter = s.fork(|| ch.recv().unwrap_or(0));
        let quick = s.fork(|| 1);
        let third = s.fork(|| 10);
        ch.send(100).unwrap();
        waiter.join() + quick.join() + third.join()
    });
    assert_eq!(got, 111);
}

#[test]
fn leaving_a_scope_cancels_it_and_waits_for_its_tasks() {
    let ended = AtomicBool::new(false);
    scope(|s| {
        s.fork(|| {
            let token = scope_token();
            token.wait();
            ms(20);
            ended.store(true, SeqCst);
        });
    });
    assert!(ended.load(SeqCst));
}

#[test]
fn cancel_reaches_inner_scopes_and_wakes_what_waits_there() {
    let start = Instant::now();
    let ch = Channel::<u64>::unbounded();
    let flag = WaitFlag::new();
    let got = scope(|s| {
        let a = s.fork(|| scope(|_| ch.recv().is_err()));
        let b = s.fork(|| scope(|t| t.fork(|| flag.wait_cancel(None)).join()));
        let c = s.fork(|| scope_token().wait_timeout(60_000_000_000));
        ms(20);
        assert!(!s.token().is_cancelled());
        s.token().cancel();
        (a.join(), b.join(), c.join())
    });
    assert_eq!(got, (true, false, true));
    assert!(!ch.is_closed() && !flag.is_set() && !scope_token().is_cancelled());
    assert!(start.elapsed() < Duration::from_secs(20));
    assert!(!scope(|s| s.token().wait_timeout(1_000_000)));
}

#[test]
fn task_cancel_cancels_its_scope() {
    scope(|s| {
        let t = s.fork(|| 1);
        t.cancel();
        assert!(s.token().is_cancelled());
    });
}

#[test]
fn a_panic_goes_on_in_the_owner_after_the_others_ended() {
    let ended = AtomicU64::new(0);
    let text = fails(|| {
        scope(|s| {
            s.fork(|| panic!("first"));
            for _ in 0..3 {
                s.fork(|| {
                    ms(10);
                    ended.fetch_add(1, SeqCst);
                });
            }
        });
    });
    assert_eq!((text.as_str(), ended.load(SeqCst)), ("first", 3));
    assert_eq!(
        fails(|| scope(|s| s.fork(|| panic!("joined")).join())),
        "joined"
    );
    // Without the panic hook, so that the join is as near to the panic as it can be.
    for _ in 0..500 {
        let quiet = || std::panic::resume_unwind(Box::new("quiet"));
        assert_eq!(fails(|| scope(|s| s.fork(quiet).join())), "quiet");
    }
    let ended = AtomicU64::new(0);
    let step = |i| {
        assert!(i != 2, "two");
        ms(5);
        ended.fetch_add(1, SeqCst);
    };
    assert_eq!(fails(|| parallel_for(6, step)), "two");
    assert_eq!(ended.load(SeqCst), 5);
    // The one on the calling thread.
    assert_eq!(
        fails(|| parallel_for(3, |i| assert!(i != 0, "zero"))),
        "zero"
    );
    // The pool still works.
    assert_eq!(run_workers(5, |i| i), [0, 1, 2, 3, 4]);
}

#[test]
fn par_map_maps_every_item_once_and_in_order() {
    for n in [0, 1, 2, 7, 64, 1_000] {
        let items: Vec<u64> = (0..n).collect();
        let want: Vec<crate::Str> = items
            .iter()
            .map(|x| crate::Str::from(x.to_string()))
            .collect();
        assert_eq!(par_map(&items, u64::to_string), want);
        for chunk in [1, 3, 5_000] {
            assert_eq!(par_map_dynamic(&items, chunk, u64::to_string), want);
        }
        let hits: Vec<AtomicU64> = items.iter().map(|_| AtomicU64::new(0)).collect();
        par_for(&hits, |h| _ = h.fetch_add(1, SeqCst));
        assert!(hits.iter().all(|h| h.load(SeqCst) == 1));
    }
    assert_eq!(par_map(&[(); 5], |()| ()).len(), 5);
}

#[test]
fn par_for_chunks_mut_writes_every_chunk_once() {
    for n in [0, 1, 5, 64, 129, 1_000] {
        for len in [1, 3, 64, u64::MAX] {
            let mut v = vec![0u64; n];
            par_for_chunks_mut(&mut v, len, |i, part| {
                part.iter_mut().for_each(|x| *x += i + 1);
            });
            let want: Vec<u64> = (0..n as u64).map(|i| i / len + 1).collect();
            assert_eq!(v, want, "{n} by {len}");
        }
    }
    let empty: &mut [u8] = &mut [];
    assert!(!fails(|| par_for_chunks_mut(empty, 0, |_, _| ())).is_empty());
}

/// Worker 0 runs on the caller. Above 64 workers, neighbours share a task.
#[test]
fn parallel_for_runs_every_worker_once_and_worker_0_on_the_caller() {
    let me = std::thread::current().id();
    for n in [0, 1, 4, 64, 65, 200] {
        let hits: Vec<AtomicU64> = (0..n).map(|_| AtomicU64::new(0)).collect();
        parallel_for(n, |i| {
            hits[i as usize].fetch_add(1, SeqCst);
            assert!(i != 0 || std::thread::current().id() == me);
        });
        assert!(hits.iter().all(|h| h.load(SeqCst) == 1), "{n}");
        assert_eq!(
            run_workers(n, |i| i * 2),
            (0..n).map(|i| i * 2).collect::<Vec<_>>()
        );
    }
}

#[test]
fn nested_loops_reach_every_leaf_once() {
    let items: Vec<u64> = (0..8).collect();
    let sum = |v: Vec<u64>| v.into_iter().sum::<u64>();
    let got = par_map(&items, |a| {
        sum(par_map(&items, |b| {
            sum(par_map(&items, |c| a * 64 + b * 8 + c))
        }))
    });
    assert_eq!(sum(got), (0..512).sum());
}

/// More workers than tokens, each waiting for the next: only works when a blocked one gives its
/// token to another.
#[test]
fn blocked_tasks_hand_their_token_on() {
    let n = width() * 3 + 5;
    let links: Vec<Channel<u64>> = (0..=n).map(|_| Channel::new(1)).collect();
    scope(|s| {
        for i in 0..n as usize {
            let (from, to) = (&links[i], &links[i + 1]);
            s.fork(move || to.send(from.recv().unwrap() + 1).unwrap());
        }
        links[0].send(0).unwrap();
        assert_eq!(links[n as usize].recv(), Ok(n));
    });
}

/// The same through a lock that somebody holds.
#[test]
fn a_contended_lock_hands_the_token_on() {
    let (lock, flag) = (Mutex::new(0u64), WaitFlag::new());
    let n = width() * 2 + 2;
    scope(|s| {
        lock.with(|v| {
            for _ in 0..n {
                s.fork(|| lock.with(|v| *v += 1));
            }
            s.fork(|| flag.notify_all());
            assert!(
                flag.wait_timeout(20_000_000_000),
                "a free token runs this one"
            );
            *v = 100;
        });
    });
    assert_eq!(lock.into_inner(), 100 + n);
}

#[test]
fn a_join_runs_only_jobs_of_its_own_scope() {
    // The outer jobs hold a lock while they run an inner loop. Another outer job on the same thread
    // would lock it twice.
    let locks: Vec<Mutex<u64>> = (0..4).map(|_| Mutex::new(0)).collect();
    parallel_for(64, |i| {
        locks[i as usize % 4].with(|v| {
            let items = [1u64; 9];
            *v += par_map(&items, |x| *x).into_iter().sum::<u64>();
        });
    });
    assert!(locks.into_iter().all(|l| l.into_inner() == 16 * 9));
}

#[test]
fn deterministic_tasks_run_in_order_on_the_calling_thread() {
    let _tasks = deterministic();
    assert_eq!((width(), carrier_limit()), (1, 64));
    let me = std::thread::current().id();
    let order = Mutex::new(Vec::new());
    let note = |i: u64| {
        assert_eq!(std::thread::current().id(), me);
        order.with(|o| o.push(i));
    };
    scope(|s| {
        for i in 0..3 {
            s.fork(move || note(i));
            note(10 + i);
        }
    });
    par_for(&[20, 21], |i| note(*i));
    parallel_for(3, |i| note(30 + i));
    assert_eq!(
        order.into_inner(),
        [0, 10, 1, 11, 2, 12, 20, 21, 31, 32, 30]
    );
}

/// "every par_* samples Tasks.width() once"
#[test]
fn loops_ask_for_the_width_once_and_not_for_one_item() {
    struct Count(AtomicU64);
    impl Tasks for Count {
        fn width(&self) -> u64 {
            if self.0.fetch_add(1, SeqCst) == 0 {
                2
            } else {
                0
            }
        }
    }
    let count = Arc::new(Count(AtomicU64::new(0)));
    let _tasks = provide(count.clone());
    assert_eq!(par_map(&[1], |x| x * 2), [2]);
    par_for_chunks_mut(&mut [1, 2], 2, |_, _| ());
    assert_eq!(count.0.load(SeqCst), 0);
    assert_eq!(par_map(&[1, 2, 3], |x| x * 2), [2, 4, 6]);
    assert_eq!(count.0.load(SeqCst), 1);
}

#[test]
fn tasks_inherit_layers_and_scope() {
    trait Say: Send + Sync {
        fn word(&self) -> u64;
    }
    static SAY: Service<dyn Say> = Service::new();
    struct Fixed(u64);
    impl Say for Fixed {
        fn word(&self) -> u64 {
            self.0
        }
    }
    let word = || SAY.active().map_or(0, |s| s.word());
    let _a = SAY.provide(Arc::new(Fixed(5)));
    // Every job waits for all the others, so that each has a thread of its own.
    let all = Barrier::new(6);
    let apart = |_| {
        all.wait();
        (word(), scope_cancelled())
    };
    assert_eq!(run_workers(6, apart), [(5, false); 6]);
    assert_eq!(par_map(&[0; 40], |_| word()), [5; 40]);
    scope(|s| {
        let both = Barrier::new(2);
        let both = &*Box::leak(Box::new(both));
        let child = s.fork(move || {
            both.wait();
            word()
        });
        both.wait();
        assert_eq!(child.join(), 5);
        s.token().cancel();
        assert_eq!(run_workers(6, apart), [(5, true); 6]);
    });
    // A carrier keeps neither.
    drop(_a);
    assert_eq!(run_workers(6, apart), [(0, false); 6]);
}

/// `par_dispatch` makes 64 runs at most, and 0 stays on the caller with its neighbours.
#[test]
fn beyond_64_workers_neighbours_share_a_run() {
    for _ in 0..50 {
        let ids = run_workers(192, |_| {
            std::hint::black_box((0..500).sum::<u64>());
            std::thread::current().id()
        });
        assert!(ids.chunks(3).all(|run| run.iter().all(|id| *id == run[0])));
        assert_eq!(ids[0], std::thread::current().id());
    }
}

/// Loops visit every item even when the scope around them is cancelled.
#[test]
fn a_cancelled_scope_does_not_shorten_a_loop() {
    scope(|s| {
        s.token().cancel();
        assert_eq!(par_map(&[1; 50], |x| *x).len(), 50);
        assert_eq!(run_workers(9, |i| i).len(), 9);
    });
}

#[test]
fn carriers_are_used_again() {
    let ids = Mutex::new(std::collections::HashSet::new());
    for _ in 0..200 {
        parallel_for(4, |_| {
            ids.with(|s| _ = s.insert(std::thread::current().id()));
        });
    }
    // Other tests start carriers as well, but far fewer than one for each of 600 tasks.
    assert!(ids.into_inner().len() as u64 <= carrier_limit());
}

/// Many threads of the program use the pool at once.
#[test]
fn threads_outside_the_pool_share_it() {
    std::thread::scope(|s| {
        for t in 0..8u64 {
            s.spawn(move || {
                for i in 0..50 {
                    let got = run_workers(5, |w| t * 1_000 + i * 10 + w);
                    assert!(
                        got.iter()
                            .enumerate()
                            .all(|(w, x)| *x == t * 1_000 + i * 10 + w as u64)
                    );
                }
            });
        }
    });
}

/// The cancel comes before, while, and after the task gets ready to sleep.
#[test]
fn no_cancel_is_lost_when_it_meets_a_wait() {
    let never = Channel::<u64>::new(1);
    for i in 0..3_000 {
        let looking = AtomicBool::new(false);
        scope(|s| {
            s.fork(|| {
                looking.store(true, SeqCst);
                assert!(never.recv().is_err());
            });
            while !looking.load(SeqCst) && i % 4 != 0 {
                yield_now();
                std::thread::yield_now();
            }
            (0..i % 64 * 20).for_each(|_| std::hint::spin_loop());
        });
    }
}
