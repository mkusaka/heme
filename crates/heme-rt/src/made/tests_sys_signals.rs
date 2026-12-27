//! Translated from `std.tests.sys_signals`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn every_watched_signal_keeps_the_number_its_host_gives_it() {
    rt::testing::check_alone(|| {
        assert_eq!(
            rt::Signal::number(rt::sys::WATCHED_SIGNALS[0]),
            rt::os::SIGINT
        );
        assert_eq!(
            rt::Signal::number(rt::sys::WATCHED_SIGNALS[1]),
            rt::os::SIGTERM
        );
        assert_eq!(
            rt::Signal::number(rt::sys::WATCHED_SIGNALS[2]),
            rt::os::SIGHUP
        );
        assert_eq!(
            rt::Signal::number(rt::sys::WATCHED_SIGNALS[3]),
            rt::os::SIGQUIT
        );
        assert_eq!(
            rt::Signal::number(rt::sys::WATCHED_SIGNALS[4]),
            rt::os::SIGUSR1
        );
        assert_eq!(
            rt::Signal::number(rt::sys::WATCHED_SIGNALS[5]),
            rt::os::SIGUSR2
        );
        Ok(())
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn every_watched_signal_round_trips_through_its_host_number() {
    rt::testing::check_alone(|| {
        for i in 0..6u64 {
            assert!(rt::sys::signals_tests::number_round_trips(
                rt::sys::WATCHED_SIGNALS[i as usize]
            ));
        }
        Ok(())
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn each_watched_signal_owns_a_distinct_non_zero_mask_bit_in_table_order() {
    rt::testing::check_alone(|| {
        let mut seen: u8 = 0;
        for i in 0..6u64 {
            let bit: u8 = rt::Signal::mask_bit(rt::sys::WATCHED_SIGNALS[i as usize]);
            assert_eq!(bit, (1u64 << i) as u8);
            assert_eq!((seen & bit), 0);
            seen = seen | bit;
        }
        assert_eq!(seen, 63);
        Ok(())
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn a_number_no_watcher_names_is_not_a_watched_signal() {
    rt::testing::check_alone(|| {
        assert!(matches!(rt::Signal::from_number(0), None));
        assert!(matches!(rt::Signal::from_number(9), None));
        assert!(matches!(rt::Signal::from_number(99), None));
        assert!(matches!(rt::Signal::from_number(-1), None));
        Ok(())
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn a_memory_watcher_reads_nothing_before_a_signal_is_injected() {
    rt::testing::check_alone(|| {
        let _layer_2 = rt::sys::signals::Test::provide();

        let watch: Vec<Signal> = vec![Signal::Int];
        let w: SignalWatcher = rt::sys::signals::open(&watch)?;
        let end_1__ = 'defer_1: {
            assert!(matches!(
                match rt::sys::signals::try_recv(&w) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                None
            ));
            assert!(matches!(
                match rt::sys::signals::wait(&w, Some(0)) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                None
            ));
            Ok(())
        };
        rt::sys::signals::close(w).unwrap_or_else(|_| ());
        end_1__
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn a_memory_watcher_reads_distinct_signals_first_raised_first_and_ignores_unwatched_ones() {
    rt::testing::check_alone(|| {
        let _layer_2 = rt::sys::signals::Test::provide();

        let watch: Vec<Signal> = vec![Signal::Int, Signal::Term, Signal::Hup];
        let w: SignalWatcher = rt::sys::signals::open(&watch)?;
        let end_1__ = 'defer_1: {
            rt::sys::signals::Test::inject(Signal::Int);
            rt::sys::signals::Test::inject(Signal::Term);
            rt::sys::signals::Test::inject(Signal::Hup);
            rt::sys::signals::Test::inject(Signal::Usr1);
            rt::sys::signals::Test::inject(Signal::Usr2);
            assert!(rt::sys::signals_tests::signal_is(
                match rt::sys::signals::try_recv(&w) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                Signal::Int
            ));
            assert!(rt::sys::signals_tests::signal_is(
                match rt::sys::signals::try_recv(&w) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                Signal::Term
            ));
            assert!(rt::sys::signals_tests::signal_is(
                match rt::sys::signals::try_recv(&w) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                Signal::Hup
            ));
            assert!(matches!(
                match rt::sys::signals::try_recv(&w) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                None
            ));
            Ok(())
        };
        rt::sys::signals::close(w).unwrap_or_else(|_| ());
        end_1__
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn a_memory_watcher_coalesces_a_signal_raised_repeatedly_into_one_read() {
    rt::testing::check_alone(|| {
        let _layer_2 = rt::sys::signals::Test::provide();

        let watch: Vec<Signal> = vec![Signal::Term];
        let w: SignalWatcher = rt::sys::signals::open(&watch)?;
        let end_1__ = 'defer_1: {
            rt::sys::signals::Test::inject(Signal::Term);
            rt::sys::signals::Test::inject(Signal::Term);
            rt::sys::signals::Test::inject(Signal::Term);
            assert!(rt::sys::signals_tests::signal_is(
                match rt::sys::signals::try_recv(&w) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                Signal::Term
            ));
            assert!(matches!(
                match rt::sys::signals::try_recv(&w) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                None
            ));
            rt::sys::signals::Test::inject(Signal::Term);
            assert!(rt::sys::signals_tests::signal_is(
                match rt::sys::signals::try_recv(&w) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                Signal::Term
            ));
            Ok(())
        };
        rt::sys::signals::close(w).unwrap_or_else(|_| ());
        end_1__
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn two_memory_watchers_each_read_only_their_own_signals_and_closing_them_counts_down() {
    rt::testing::check_alone(|| {
        let mut after_one: u64 = 0;
        let mut one_term: bool = true;
        let mut one_hup: bool = false;
        let mut after_two: u64 = 1;
        let mut two_hup: bool = true;
        {
            let _layer_3 = rt::sys::signals::Test::provide();

            let hups: Vec<Signal> = vec![Signal::Hup];
            let terms: Vec<Signal> = vec![Signal::Term];
            let w2: SignalWatcher = rt::sys::signals::open(&hups)?;
            let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
                rt::Flow::Value({
                    let w1: SignalWatcher = match rt::sys::signals::open(&terms) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    let end_2__: rt::Flow<
                        _,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_2: {
                        rt::Flow::Value({
                            assert_eq!(rt::sys::signals::Test::open_count(), 2);
                            assert!(rt::sys::signals::Test::is_watching(Signal::Term));
                            assert!(rt::sys::signals::Test::is_watching(Signal::Hup));
                            rt::sys::signals::Test::inject(Signal::Term);
                            rt::sys::signals::Test::inject(Signal::Hup);
                            assert!(rt::sys::signals_tests::signal_is(
                                match rt::sys::signals::try_recv(&w1) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                                },
                                Signal::Term
                            ));
                            assert!(matches!(
                                match rt::sys::signals::try_recv(&w1) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                                },
                                None
                            ));
                            assert!(rt::sys::signals_tests::signal_is(
                                match rt::sys::signals::try_recv(&w2) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                                },
                                Signal::Hup
                            ));
                            assert!(matches!(
                                match rt::sys::signals::try_recv(&w2) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                                },
                                None
                            ));
                        })
                    };
                    {
                        rt::sys::signals::close(w1).unwrap_or_else(|_| ());
                        after_one = rt::sys::signals::Test::open_count();
                        one_term = rt::sys::signals::Test::is_watching(Signal::Term);
                        one_hup = rt::sys::signals::Test::is_watching(Signal::Hup);
                    }
                    match end_2__ {
                        rt::Flow::Value(()) => {}
                        rt::Flow::Return(v) => break 'defer_1 rt::Flow::Return(v),
                    }
                })
            };
            {
                rt::sys::signals::close(w2).unwrap_or_else(|_| ());
                after_two = rt::sys::signals::Test::open_count();
                two_hup = rt::sys::signals::Test::is_watching(Signal::Hup);
            }
            match end_1__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        assert_eq!(after_one, 1);
        assert!(!one_term);
        assert!(one_hup);
        assert_eq!(after_two, 0);
        assert!(!two_hup);
        Ok(())
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn a_deduplicated_and_an_empty_watch_list_open_read_nothing_and_close() {
    rt::testing::check_alone(|| {
        let _layer_3 = rt::sys::signals::Test::provide();

        {
            let twice: Vec<Signal> = vec![Signal::Term, Signal::Term];
            let w: SignalWatcher = rt::sys::signals::open(&twice)?;
            let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
                rt::Flow::Value({
                    assert!(matches!(
                        match rt::sys::signals::try_recv(&w) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        },
                        None
                    ));
                })
            };
            rt::sys::signals::close(w).unwrap_or_else(|_| ());
            match end_1__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        {
            let none: Vec<Signal> = Vec::new();
            let empty: SignalWatcher = rt::sys::signals::open(&none)?;
            let end_2__ = 'defer_2: {
                assert!(matches!(
                    match rt::sys::signals::try_recv(&empty) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    },
                    None
                ));
                Ok(())
            };
            rt::sys::signals::close(empty).unwrap_or_else(|_| ());
            end_2__
        }
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn a_memory_watcher_hands_out_no_poll_descriptor_and_the_system_layer_refuses_it() {
    rt::testing::check_alone(|| {
        let _layer_4 = rt::sys::signals::Test::provide();

        let watch: Vec<Signal> = vec![Signal::Term];
        let w: SignalWatcher = rt::sys::signals::open(&watch)?;
        let end_1__ = {
            let refused: bool = {
                let _layer_2 = rt::sys::SystemProcess::provide();
                let _layer_3 = rt::sys::signals::Live::provide();

                rt::sys::signals_tests::system_refuses_tape(&w)
            };
            assert!(matches!(rt::sys::signals::poll_fd(&w), None));
            assert!(refused);
            Ok(())
        };
        rt::sys::signals::close(w).unwrap_or_else(|_| ());
        end_1__
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn a_live_watcher_reads_a_self_sent_sigterm_and_sigint_and_then_has_nothing_left() {
    rt::testing::check_alone(|| {
        let _layer_2 = rt::sys::SystemProcess::provide();
        let _layer_3 = rt::sys::signals::Live::provide();

        let watch: Vec<Signal> = vec![Signal::Term, Signal::Int];
        let w: SignalWatcher = rt::sys::signals::open(&watch)?;
        let end_1__ = 'defer_1: {
            match rt::sys::signals_tests::signal_self(Signal::Term) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::sys::signals_tests::signal_self(Signal::Int) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let first: Option<Signal> = match rt::sys::signals::wait(&w, Some(2000000000)) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let second: Option<Signal> = match rt::sys::signals::wait(&w, Some(2000000000)) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(rt::sys::signals_tests::pair_has(
                first,
                second,
                Signal::Term
            ));
            assert!(rt::sys::signals_tests::pair_has(first, second, Signal::Int));
            assert!(matches!(
                match rt::sys::signals::try_recv(&w) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                None
            ));
            Ok(())
        };
        rt::sys::signals::close(w).unwrap_or_else(|_| ());
        end_1__
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn a_live_watcher_coalesces_two_sigusr1_raises_into_one_read() {
    rt::testing::check_alone(|| {
        let _layer_2 = rt::sys::SystemProcess::provide();
        let _layer_3 = rt::sys::signals::Live::provide();

        let watch: Vec<Signal> = vec![Signal::Usr1];
        let w: SignalWatcher = rt::sys::signals::open(&watch)?;
        let end_1__ = 'defer_1: {
            match rt::sys::signals_tests::signal_self(Signal::Usr1) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::sys::signals_tests::signal_self(Signal::Usr1) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(rt::sys::signals_tests::signal_is(
                match rt::sys::signals::wait(&w, Some(1000000000)) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                Signal::Usr1
            ));
            assert!(matches!(
                match rt::sys::signals::try_recv(&w) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                None
            ));
            Ok(())
        };
        rt::sys::signals::close(w).unwrap_or_else(|_| ());
        end_1__
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn a_live_poll_queue_wakes_on_the_watcher_s_descriptor_and_settles_after_the_read() {
    rt::testing::check_alone(|| {
        let _layer_3 = rt::sys::SystemProcess::provide();
        let _layer_4 = rt::sys::signals::Live::provide();
        let _layer_5 = rt::sys::poll::Live::provide();

        let mut p: Poller = rt::sys::poll::open()?;
        let end_1__ = 'defer_1: {
            let watch: Vec<Signal> = vec![Signal::Usr2];
            let w: SignalWatcher = match rt::sys::signals::open(&watch) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let end_2__ = 'defer_2: {
                let mut out: Vec<PollEvent> = Vec::with_capacity(4);
                let fd: Option<BorrowedFd> = rt::sys::signals::poll_fd(&w);
                if let Some(value) = fd {
                    match rt::sys::poll::register_fd(
                        &mut p,
                        value,
                        Token { raw: 77 },
                        rt::Interest::of(InterestFlag::Readable),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    match rt::sys::signals_tests::signal_self(Signal::Usr2) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let woke: u64 = match rt::sys::poll::wait(&mut p, &mut out, Some(1000000000)) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    assert_eq!(woke, 1);
                    assert!(out[0].token == (Token { raw: 77 }));
                    assert!(out[0].readable);
                    assert!(rt::sys::signals_tests::signal_is(
                        match rt::sys::signals::try_recv(&w) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        Signal::Usr2
                    ));
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    assert_eq!(out.len() as u64, 0);
                    match rt::sys::poll::deregister_fd(&mut p, value) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    Ok(())
                } else {
                    break 'defer_2 Err(rt::sys::io(IoKind::Invalid, "signal watcher").into());
                }
            };
            rt::sys::signals::close(w).unwrap_or_else(|_| ());
            end_2__
        };
        let _ = rt::sys::poll::close(&mut p);
        end_1__
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn a_watcher_puts_the_caller_s_default_sigusr1_disposition_back_on_close() {
    rt::testing::check_alone(|| {
        // Darwin replaces each watched signal's disposition with `SIG_IGN` and restores it on close;
        // Linux blocks the signal in the mask and never touches its disposition. Either way the
        // caller's `SIG_DFL` is what a watcher opened and closed leaves behind.
        // Darwin replaces each watched signal's disposition with `SIG_IGN` and restores it on close;
        // Linux blocks the signal in the mask and never touches its disposition. Either way the
        // caller's `SIG_DFL` is what a watcher opened and closed leaves behind.
        assert!((cfg!(target_os = "macos") || cfg!(target_os = "linux")));
        let before: u64 = rt::raw::sys::proc_sys::signal(rt::os::SIGUSR1, rt::os::SIG_DFL);
        let end_1__ = 'defer_1: {
            {
                let _layer_3 = rt::sys::SystemProcess::provide();
                let _layer_4 = rt::sys::signals::Live::provide();

                let watch: Vec<Signal> = vec![Signal::Usr1];
                let w: SignalWatcher = match rt::sys::signals::open(&watch) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                {}
                rt::sys::signals::close(w).unwrap_or_else(|_| ());
            }
            let probe: u64 = rt::raw::sys::proc_sys::signal(rt::os::SIGUSR1, rt::os::SIG_IGN);
            assert_eq!(probe, rt::os::SIG_DFL);
            Ok(())
        };
        let _ = rt::raw::sys::proc_sys::signal(rt::os::SIGUSR1, before);
        end_1__
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn a_watcher_leaves_a_sigusr1_the_caller_already_ignored() {
    rt::testing::check_alone(|| {
        // Opened and closed over a caller that already ignores `SIGUSR1`, neither host puts
        // `SIG_DFL` back: Darwin restores the `SIG_IGN` it saved, Linux leaves the disposition alone.
        // Opened and closed over a caller that already ignores `SIGUSR1`, neither host puts
        // `SIG_DFL` back: Darwin restores the `SIG_IGN` it saved, Linux leaves the disposition alone.
        assert!((cfg!(target_os = "macos") || cfg!(target_os = "linux")));
        let before: u64 = rt::raw::sys::proc_sys::signal(rt::os::SIGUSR1, rt::os::SIG_IGN);
        let end_1__ = 'defer_1: {
            {
                let _layer_3 = rt::sys::SystemProcess::provide();
                let _layer_4 = rt::sys::signals::Live::provide();

                let watch: Vec<Signal> = vec![Signal::Usr1];
                let w: SignalWatcher = match rt::sys::signals::open(&watch) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                {}
                rt::sys::signals::close(w).unwrap_or_else(|_| ());
            }
            let probe: u64 = rt::raw::sys::proc_sys::signal(rt::os::SIGUSR1, rt::os::SIG_IGN);
            assert_eq!(probe, rt::os::SIG_IGN);
            Ok(())
        };
        let _ = rt::raw::sys::proc_sys::signal(rt::os::SIGUSR1, before);
        end_1__
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn closing_one_of_two_overlapping_live_watchers_keeps_the_second_safe_and_restores_on_the_last() {
    rt::testing::check_alone(|| {
        assert!((cfg!(target_os = "macos") || cfg!(target_os = "linux")));
        let before: u64 = rt::raw::sys::proc_sys::signal(rt::os::SIGUSR1, rt::os::SIG_DFL);
        let end_1__ = 'defer_1: {
            {
                let _layer_4 = rt::sys::SystemProcess::provide();
                let _layer_5 = rt::sys::signals::Live::provide();

                let w2: SignalWatcher = match rt::sys::signals::open(&vec![Signal::Usr1]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let end_2__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_2: {
                    rt::Flow::Value({
                        {
                            let w1: SignalWatcher =
                                match rt::sys::signals::open(&vec![Signal::Usr1]) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                                };
                            let end_3__: rt::Flow<
                                _,
                                _,
                                std::convert::Infallible,
                                std::convert::Infallible,
                            > = 'defer_3: {
                                rt::Flow::Value({
                                    assert!(matches!(
                                        match rt::sys::signals::try_recv(&w1) {
                                            Ok(v) => v,
                                            Err(e) =>
                                                break 'defer_3 rt::Flow::Return(Err(e.into())),
                                        },
                                        None
                                    ));
                                })
                            };
                            rt::sys::signals::close(w1).unwrap_or_else(|_| ());
                            match end_3__ {
                                rt::Flow::Value(()) => {}
                                rt::Flow::Return(v) => break 'defer_2 rt::Flow::Return(v),
                            }
                        }
                        // w1 closed first (refcount 2 -> 1): SIGUSR1 must remain watched/masked for w2 and not kill us.
                        // w1 closed first (refcount 2 -> 1): SIGUSR1 must remain watched/masked for w2 and not kill us.
                        match rt::sys::signals_tests::signal_self(Signal::Usr1) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        };
                        assert!(rt::sys::signals_tests::signal_is(
                            match rt::sys::signals::wait(&w2, Some(1000000000)) {
                                Ok(v) => v,
                                Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                            },
                            Signal::Usr1
                        ));
                        assert!(matches!(
                            match rt::sys::signals::try_recv(&w2) {
                                Ok(v) => v,
                                Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                            },
                            None
                        ));
                    })
                };
                rt::sys::signals::close(w2).unwrap_or_else(|_| ());
                match end_2__ {
                    rt::Flow::Value(()) => {}
                    rt::Flow::Return(v) => break 'defer_1 v,
                }
            }
            // w2 closed last (refcount 1 -> 0): original SIG_DFL disposition is restored.
            // w2 closed last (refcount 1 -> 0): original SIG_DFL disposition is restored.
            let probe: u64 = rt::raw::sys::proc_sys::signal(rt::os::SIGUSR1, rt::os::SIG_IGN);
            assert_eq!(probe, rt::os::SIG_DFL);
            Ok(())
        };
        let _ = rt::raw::sys::proc_sys::signal(rt::os::SIGUSR1, before);
        end_1__
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn a_real_child_spawned_while_a_watcher_holds_sigint_sigterm_and_sighup_still_dies_of_each() {
    rt::testing::check_alone(|| {
        // Darwin's watcher `SIG_IGN` survives `exec` and Linux's watcher mask survives `posix_spawn`,
        // so without `WatchedSpawn` each child would ignore or hold back the signal and exit 0. The
        // plain, process-group and batch spawns each build their own spawn attributes. The test starts
        // from `SIG_DFL` and unblocked whatever it was run under (`nohup`, a background job).
        // Darwin's watcher `SIG_IGN` survives `exec` and Linux's watcher mask survives `posix_spawn`,
        // so without `WatchedSpawn` each child would ignore or hold back the signal and exit 0. The
        // plain, process-group and batch spawns each build their own spawn attributes. The test starts
        // from `SIG_DFL` and unblocked whatever it was run under (`nohup`, a background job).
        assert!((cfg!(target_os = "macos") || cfg!(target_os = "linux")));
        let held: Vec<Signal> = vec![Signal::Int, Signal::Term, Signal::Hup];
        let had: Vec<u64> = rt::sys::signals_tests::swap_handlers(&held, rt::os::SIG_DFL);
        let end_1__ = {
            let had_mask: SigSet = rt::sys::signals_tests::mask_signals(rt::os::SIG_UNBLOCK, &held);
            let end_2__ = 'defer_2: {
                {
                    let _layer_5 = rt::sys::SystemProcess::provide();
                    let _layer_6 = rt::sys::signals::Live::provide();

                    let w: SignalWatcher = match rt::sys::signals::open(&held) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let end_3__: rt::Flow<
                        _,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_3: {
                        rt::Flow::Value({
                            for i in 0..held.len() as u64 {
                                let sig: Signal = held[i as usize];
                                assert!(rt::sys::signals_tests::died_of(
                                    (match rt::sys::process::run_status(
                                        &rt::sys::signals_tests::child_raising(sig, false)
                                    ) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                                    })
                                    .status,
                                    sig
                                ));
                                assert!(rt::sys::signals_tests::died_of(
                                    (match rt::sys::process::run_status(
                                        &rt::sys::signals_tests::child_raising(sig, true)
                                    ) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                                    })
                                    .status,
                                    sig
                                ));
                                let outs: Vec<Output> = match rt::sys::run_batch(
                                    &vec![rt::sys::signals_tests::child_raising(sig, false)],
                                    1,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                                };
                                assert!(rt::sys::signals_tests::died_of(outs[0].status, sig));
                            }
                            // The parent's own watcher still holds and reads its signals after the spawns.
                            // The parent's own watcher still holds and reads its signals after the spawns.
                            match rt::sys::signals_tests::signal_self(Signal::Term) {
                                Ok(v) => v,
                                Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                            };
                            match rt::sys::signals_tests::signal_self(Signal::Hup) {
                                Ok(v) => v,
                                Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                            };
                            let first: Option<Signal> =
                                match rt::sys::signals::wait(&w, Some(2000000000)) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                                };
                            let second: Option<Signal> =
                                match rt::sys::signals::wait(&w, Some(2000000000)) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                                };
                            assert!(rt::sys::signals_tests::pair_has(
                                first,
                                second,
                                Signal::Term
                            ));
                            assert!(rt::sys::signals_tests::pair_has(first, second, Signal::Hup));
                            assert!(matches!(
                                match rt::sys::signals::try_recv(&w) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                                },
                                None
                            ));
                        })
                    };
                    rt::sys::signals::close(w).unwrap_or_else(|_| ());
                    match end_3__ {
                        rt::Flow::Value(()) => {}
                        rt::Flow::Return(v) => break 'defer_2 v,
                    }
                }
                // Closing the last watcher puts each default disposition back.
                // Closing the last watcher puts each default disposition back.
                let now: Vec<u64> = rt::sys::signals_tests::swap_handlers(&held, rt::os::SIG_DFL);
                for i in 0..now.len() as u64 {
                    assert_eq!(now[i as usize], rt::os::SIG_DFL);
                }
                Ok(())
            };
            rt::sys::signals_tests::restore_mask(had_mask);
            end_2__
        };
        rt::sys::signals_tests::restore_handlers(&held, &had);
        end_1__
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn a_real_child_keeps_a_sighup_its_parent_ignored_before_the_watcher_opened() {
    rt::testing::check_alone(|| {
        // `nohup`: the caller's own `SIG_IGN` is what the child inherits, watcher or not.
        // `nohup`: the caller's own `SIG_IGN` is what the child inherits, watcher or not.
        assert!((cfg!(target_os = "macos") || cfg!(target_os = "linux")));
        let hup: Vec<Signal> = vec![Signal::Hup];
        let had: Vec<u64> = rt::sys::signals_tests::swap_handlers(&hup, rt::os::SIG_IGN);
        let end_1__ = {
            let had_mask: SigSet = rt::sys::signals_tests::mask_signals(rt::os::SIG_UNBLOCK, &hup);
            let end_2__ = 'defer_2: {
                let status: Exit = {
                    let _layer_4 = rt::sys::SystemProcess::provide();
                    let _layer_5 = rt::sys::signals::Live::provide();

                    let w: SignalWatcher = match rt::sys::signals::open(&hup) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let end_3__: rt::Flow<
                        _,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_3: {
                        rt::Flow::Value({
                            (match rt::sys::process::run_status(
                                &rt::sys::signals_tests::child_raising(Signal::Hup, false),
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                            })
                            .status
                        })
                    };
                    rt::sys::signals::close(w).unwrap_or_else(|_| ());
                    match end_3__ {
                        rt::Flow::Value(v) => v,
                        rt::Flow::Return(v) => break 'defer_2 v,
                    }
                };
                let now: Vec<u64> = rt::sys::signals_tests::swap_handlers(&hup, rt::os::SIG_IGN);
                assert_eq!(now[0], rt::os::SIG_IGN);
                assert!(rt::sys::signals_tests::exited_zero(status));
                Ok(())
            };
            rt::sys::signals_tests::restore_mask(had_mask);
            end_2__
        };
        rt::sys::signals_tests::restore_handlers(&hup, &had);
        end_1__
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn a_real_child_keeps_a_sighup_its_parent_blocked_before_the_watcher_opened() {
    rt::testing::check_alone(|| {
        // A mask the caller set itself is inherited as `posix_spawn` always does; only the bits a
        // watcher added are cleared. `SIG_DFL` first, so only the block can keep the child alive.
        // A mask the caller set itself is inherited as `posix_spawn` always does; only the bits a
        // watcher added are cleared. `SIG_DFL` first, so only the block can keep the child alive.
        assert!((cfg!(target_os = "macos") || cfg!(target_os = "linux")));
        let hup: Vec<Signal> = vec![Signal::Hup];
        let had: Vec<u64> = rt::sys::signals_tests::swap_handlers(&hup, rt::os::SIG_DFL);
        let end_1__ = {
            let had_mask: SigSet = rt::sys::signals_tests::mask_signals(rt::sys::SIG_BLOCK, &hup);
            let end_2__ = 'defer_2: {
                let status: Exit = {
                    let _layer_4 = rt::sys::SystemProcess::provide();
                    let _layer_5 = rt::sys::signals::Live::provide();

                    let w: SignalWatcher = match rt::sys::signals::open(&hup) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let end_3__: rt::Flow<
                        _,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_3: {
                        rt::Flow::Value({
                            (match rt::sys::process::run_status(
                                &rt::sys::signals_tests::child_raising(Signal::Hup, false),
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                            })
                            .status
                        })
                    };
                    rt::sys::signals::close(w).unwrap_or_else(|_| ());
                    match end_3__ {
                        rt::Flow::Value(v) => v,
                        rt::Flow::Return(v) => break 'defer_2 v,
                    }
                };
                assert!(rt::sys::signals_tests::exited_zero(status));
                Ok(())
            };
            rt::sys::signals_tests::restore_mask(had_mask);
            end_2__
        };
        rt::sys::signals_tests::restore_handlers(&hup, &had);
        end_1__
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn signals_test_isolates_nested_and_sequential_provide_scopes() {
    rt::testing::check_alone(|| {
        {
            let _layer_4 = rt::sys::signals::Test::provide();

            let outer: SignalWatcher = rt::sys::signals::open(&vec![Signal::Term])?;
            let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
                rt::Flow::Value({
                    assert_eq!(rt::sys::signals::Test::open_count(), 1);
                    assert!(rt::sys::signals::Test::is_watching(Signal::Term));
                    rt::sys::signals::Test::inject(Signal::Term);
                    {
                        let _layer_3 = rt::sys::signals::Test::provide();

                        assert_eq!(rt::sys::signals::Test::open_count(), 0);
                        assert!(!rt::sys::signals::Test::is_watching(Signal::Term));
                        let inner: SignalWatcher = match rt::sys::signals::open(&vec![Signal::Hup])
                        {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        };
                        let end_2__: rt::Flow<
                            _,
                            _,
                            std::convert::Infallible,
                            std::convert::Infallible,
                        > = 'defer_2: {
                            rt::Flow::Value({
                                assert_eq!(rt::sys::signals::Test::open_count(), 1);
                                assert!(rt::sys::signals::Test::is_watching(Signal::Hup));
                                rt::sys::signals::Test::inject(Signal::Hup);
                                assert!(rt::sys::signals_tests::signal_is(
                                    match rt::sys::signals::try_recv(&inner) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                                    },
                                    Signal::Hup
                                ));
                            })
                        };
                        rt::sys::signals::close(inner).unwrap_or_else(|_| ());
                        match end_2__ {
                            rt::Flow::Value(()) => {}
                            rt::Flow::Return(v) => break 'defer_1 rt::Flow::Return(v),
                        }
                    }
                    assert_eq!(rt::sys::signals::Test::open_count(), 1);
                    assert!(rt::sys::signals::Test::is_watching(Signal::Term));
                    assert!(!rt::sys::signals::Test::is_watching(Signal::Hup));
                    assert!(rt::sys::signals_tests::signal_is(
                        match rt::sys::signals::try_recv(&outer) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        },
                        Signal::Term
                    ));
                    assert!(matches!(
                        match rt::sys::signals::try_recv(&outer) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        },
                        None
                    ));
                })
            };
            rt::sys::signals::close(outer).unwrap_or_else(|_| ());
            match end_1__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        {
            let _layer_5 = rt::sys::signals::Test::provide();

            assert_eq!(rt::sys::signals::Test::open_count(), 0);
            assert!(!rt::sys::signals::Test::is_watching(Signal::Term));
            Ok(())
        }
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn repeated_memory_watcher_open_and_close_cycles_stay_bounded_and_leave_zero_open() {
    rt::testing::check_alone(|| {
        let _layer_3 = rt::sys::signals::Test::provide();

        for _i in 0u64..64 {
            let w: SignalWatcher = rt::sys::signals::open(&vec![Signal::Term])?;
            {
                assert_eq!(rt::sys::signals::Test::open_count(), 1);
            }
            rt::sys::signals::close(w).unwrap_or_else(|_| ());
        }
        assert_eq!(rt::sys::signals::Test::open_count(), 0);
        assert!(!rt::sys::signals::Test::is_watching(Signal::Term));
        Ok(())
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn the_host_bundle_opens_a_watcher_that_reads_nothing_and_closes() {
    rt::testing::check_alone(|| {
        let _layer_2 = rt::sys::signals::Live::provide();

        let watch: Vec<Signal> = { vec![Signal::Usr1] };
        let w: SignalWatcher = rt::sys::signals::open(&watch)?;
        let end_1__ = 'defer_1: {
            assert!(matches!(
                match rt::sys::signals::try_recv(&w) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                None
            ));
            Ok(())
        };
        w.close().unwrap_or_else(|_| ());
        end_1__
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn windows_ctrl_event_mapping_unsupported_signal_rejection_and_timeout_clamping() {
    rt::testing::check_alone(|| {
        assert!(rt::sys::win_ctrl_to_signal(rt::sys::WIN_CTRL_C_EVENT) == Some(Signal::Int));
        assert!(rt::sys::win_ctrl_to_signal(rt::sys::WIN_CTRL_BREAK_EVENT) == Some(Signal::Quit));
        assert!(rt::sys::win_ctrl_to_signal(rt::sys::WIN_CTRL_CLOSE_EVENT) == Some(Signal::Term));
        assert!(rt::sys::win_ctrl_to_signal(rt::sys::WIN_CTRL_LOGOFF_EVENT) == Some(Signal::Hup));
        assert!(
            rt::sys::win_ctrl_to_signal(rt::sys::WIN_CTRL_SHUTDOWN_EVENT) == Some(Signal::Term)
        );
        assert!(matches!(rt::sys::win_ctrl_to_signal(99), None));
        assert!(rt::sys::win_signal_supported(Signal::Int));
        assert!(rt::sys::win_signal_supported(Signal::Term));
        assert!(rt::sys::win_signal_supported(Signal::Hup));
        assert!(rt::sys::win_signal_supported(Signal::Quit));
        assert!(!rt::sys::win_signal_supported(Signal::Usr1));
        assert!(!rt::sys::win_signal_supported(Signal::Usr2));
        let ok_mask: u8 = rt::sys::win_validate_signals(&vec![
            Signal::Int,
            Signal::Term,
            Signal::Int,
            Signal::Hup,
            Signal::Quit,
        ])?;
        assert_eq!(
            ok_mask,
            (rt::Signal::mask_bit(Signal::Int)
                | rt::Signal::mask_bit(Signal::Term)
                | rt::Signal::mask_bit(Signal::Hup)
                | rt::Signal::mask_bit(Signal::Quit))
        );
        let usr1_rejected: bool = match 'try_1: {
            let _ = match rt::sys::win_validate_signals(&vec![Signal::Int, Signal::Usr1]) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => {
                matches!(kind, IoKind::Other(code) if code == libc::ENOTSUP)
            }
        };
        let usr2_rejected: bool = match 'try_2: {
            let _ = match rt::sys::win_validate_signals(&vec![Signal::Usr2]) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => {
                matches!(kind, IoKind::Other(code) if code == libc::ENOTSUP)
            }
        };
        assert!(usr1_rejected && usr2_rejected);
        assert_eq!(rt::sys::win_sig_timeout_ms(None), 0xFFFF_FFFF);
        assert_eq!(rt::sys::win_sig_timeout_ms(Some(0)), 0);
        assert_eq!(rt::sys::win_sig_timeout_ms(Some(1)), 1);
        assert_eq!(
            rt::sys::win_sig_timeout_ms(Some(0xFFFF_FFFF_FFFF_FFFF)),
            0x7FFF_FFFF
        );
        assert!(rt::sys::win_mask_watches_int(rt::Signal::mask_bit(
            Signal::Int
        )));
        assert!(rt::sys::win_mask_watches_int(
            rt::Signal::mask_bit(Signal::Int) | rt::Signal::mask_bit(Signal::Term)
        ));
        assert!(!rt::sys::win_mask_watches_int(
            rt::Signal::mask_bit(Signal::Term) | rt::Signal::mask_bit(Signal::Hup)
        ));
        Ok(())
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn a_watcher_preserves_full_sigaction_flags_and_mask_across_open_and_close() {
    rt::testing::check_alone(|| {
        assert!((cfg!(target_os = "macos") || cfg!(target_os = "linux")));
        {
            let _layer_1 = rt::sys::SystemProcess::provide();
            let _layer_2 = rt::sys::signals::Live::provide();

            assert!(
                rt::sys::darwin_sigaction_roundtrip_ok()?
                    && rt::sys::linux_sigaction_and_mask_roundtrip_ok()?
            );
            Ok(())
        }
    });
}

// std/sys/signals_tests.blood
/// The raw-address helpers are `priv fn` in `pal/win/signals.blood`, and a sibling file's private
/// short name is home only in its own namespace, hence the `namespace std.sys;` above. The table
/// and cursors are plain host cells, so this runs on every host, not just Windows.
#[test]
#[cfg(test)]
fn windows_per_signal_monotonic_sequences_deliver_independently_to_multiple_watchers_without_stealing()
 {
    rt::testing::check_alone(|| {
        let tbl: u64 = rt::sys::win_sig_table_alloc();
        let end_1__ = {
            let cur_a: u64 = rt::sys::win_sig_cursor_alloc(tbl);
            let end_2__ = {
                let cur_b: u64 = rt::sys::win_sig_cursor_alloc(tbl);
                let end_3__ = {
                    // Unwatched events return false (handler returns FALSE so OS chain continues).
                    // Unwatched events return false (handler returns FALSE so OS chain continues).
                    assert!(!rt::sys::win_sig_publish(tbl, rt::sys::WIN_CTRL_C_EVENT));
                    assert!(!rt::sys::win_sig_publish(
                        tbl,
                        rt::sys::WIN_CTRL_CLOSE_EVENT
                    ));
                    // Register two watchers on Int and one each on Term + Hup.
                    // Register two watchers on Int and one each on Term + Hup.
                    rt::sys::win_sig_table_set_count(tbl, Signal::Int, 2);
                    rt::sys::win_sig_table_set_count(tbl, Signal::Term, 1);
                    rt::sys::win_sig_table_set_count(tbl, Signal::Hup, 1);
                    let mask_a: u8 =
                        rt::Signal::mask_bit(Signal::Int) | rt::Signal::mask_bit(Signal::Term);
                    let mask_b: u8 =
                        rt::Signal::mask_bit(Signal::Int) | rt::Signal::mask_bit(Signal::Hup);
                    // Two Ctrl+C events coalesce per watcher, and reading Watcher A does not steal from Watcher B.
                    // Two Ctrl+C events coalesce per watcher, and reading Watcher A does not steal from Watcher B.
                    assert!(rt::sys::win_sig_publish(tbl, rt::sys::WIN_CTRL_C_EVENT));
                    assert!(rt::sys::win_sig_publish(tbl, rt::sys::WIN_CTRL_C_EVENT));
                    assert!(
                        rt::sys::win_sig_try_recv_from(tbl, cur_a, mask_a) == Some(Signal::Int)
                    );
                    assert!(matches!(
                        rt::sys::win_sig_try_recv_from(tbl, cur_a, mask_a),
                        None
                    ));
                    assert!(
                        rt::sys::win_sig_try_recv_from(tbl, cur_b, mask_b) == Some(Signal::Int)
                    );
                    assert!(matches!(
                        rt::sys::win_sig_try_recv_from(tbl, cur_b, mask_b),
                        None
                    ));
                    // CTRL_CLOSE_EVENT notifies both the Term watcher and the Hup watcher.
                    // CTRL_CLOSE_EVENT notifies both the Term watcher and the Hup watcher.
                    assert!(rt::sys::win_sig_publish(tbl, rt::sys::WIN_CTRL_CLOSE_EVENT));
                    assert!(
                        rt::sys::win_sig_try_recv_from(tbl, cur_a, mask_a) == Some(Signal::Term)
                    );
                    assert!(
                        rt::sys::win_sig_try_recv_from(tbl, cur_b, mask_b) == Some(Signal::Hup)
                    );
                    assert!(matches!(
                        rt::sys::win_sig_try_recv_from(tbl, cur_a, mask_a),
                        None
                    ));
                    assert!(matches!(
                        rt::sys::win_sig_try_recv_from(tbl, cur_b, mask_b),
                        None
                    ));
                    // Pre-open snapshot skips prior historical sequences.
                    // Pre-open snapshot skips prior historical sequences.
                    let cur_c: u64 = rt::sys::win_sig_cursor_alloc(tbl);
                    let end_4__ = {
                        assert!(matches!(
                            rt::sys::win_sig_try_recv_from(tbl, cur_c, mask_a),
                            None
                        ));
                        assert!(rt::sys::win_sig_publish(tbl, rt::sys::WIN_CTRL_C_EVENT));
                        assert!(
                            rt::sys::win_sig_try_recv_from(tbl, cur_c, mask_a) == Some(Signal::Int)
                        );
                        Ok(())
                    };
                    rt::sys::win_sig_cursor_free(cur_c);
                    end_4__
                };
                rt::sys::win_sig_cursor_free(cur_b);
                end_3__
            };
            rt::sys::win_sig_cursor_free(cur_a);
            end_2__
        };
        rt::sys::win_sig_table_free(tbl);
        end_1__
    });
}

// std/sys/signals_tests.blood
/// The Linux thread entries are plain table words, so these run on every host: the "threads" are
/// tid numbers no live thread has, and every assertion is a decision `linux_open`/`linux_close`
/// take from them. Without them the cross-thread leak they guard is invisible until a signal
/// stays blocked on a thread for the rest of the process.
#[test]
#[cfg(test)]
fn a_linux_thread_defers_unblock_while_a_sibling_holds_sigterm_and_releases_it_on_the_last_close() {
    rt::testing::check_alone(|| {
        let tbl: u64 = rt::sys::sig_table_get();
        let a: u64 = 0xF00D_0000_0000_0001;
        let b: u64 = 0xF00D_0000_0000_0002;
        let term: u8 = rt::sys::linux_bits(&vec![Signal::Term]);
        rt::sys::sig_table_lock(tbl);
        // Both threads open a SIGTERM watcher from an unblocked mask, so neither already blocked it.
        // Both threads open a SIGTERM watcher from an unblocked mask, so neither already blocked it.
        let kept_a: bool = rt::sys::linux_tid_retain(tbl, a, term, 0);
        let kept_b: bool = rt::sys::linux_tid_retain(tbl, b, term, 0);
        // Thread B closes while thread A still holds one: B defers SIGTERM and keeps its slot.
        // Thread B closes while thread A still holds one: B defers SIGTERM and keeps its slot.
        let due_b: Option<u8> = rt::sys::linux_tid_release(tbl, b, term);
        let due_b_again: Option<u8> = rt::sys::linux_tid_release(tbl, b, term);
        let b_early_drain: u8 = rt::sys::linux_tid_drain_deferred(tbl, b);
        // Thread A closes last (global 1 -> 0): A unblocks immediately, then B can drain its slot.
        // Thread A closes last (global 1 -> 0): A unblocks immediately, then B can drain its slot.
        let due_a: Option<u8> = rt::sys::linux_tid_release(tbl, a, term);
        let drained_b: u8 = rt::sys::linux_tid_drain_deferred(tbl, b);
        let gone_a: bool = matches!(rt::sys::linux_tid_slot_find(tbl, a), None);
        let gone_b: bool = matches!(rt::sys::linux_tid_slot_find(tbl, b), None);
        rt::sys::sig_table_unlock(tbl);
        assert!(kept_a && kept_b);
        assert!(due_b == Some(0));
        assert!(due_b_again == Some(0));
        assert_eq!(b_early_drain, 0);
        assert!(due_a == Some(term));
        assert_eq!(drained_b, term);
        assert!(gone_a && gone_b);
        // The other order: thread A closes first (deferred), thread B closes last (immediate).
        // The other order: thread A closes first (deferred), thread B closes last (immediate).
        rt::sys::sig_table_lock(tbl);
        let kept_a2: bool = rt::sys::linux_tid_retain(tbl, a, term, 0);
        let kept_b2: bool = rt::sys::linux_tid_retain(tbl, b, term, 0);
        let first_a: Option<u8> = rt::sys::linux_tid_release(tbl, a, term);
        let then_b: Option<u8> = rt::sys::linux_tid_release(tbl, b, term);
        let drained_a: u8 = rt::sys::linux_tid_drain_deferred(tbl, a);
        rt::sys::sig_table_unlock(tbl);
        assert!(kept_a2 && kept_b2);
        assert!(first_a == Some(0));
        assert!(then_b == Some(term));
        assert_eq!(drained_a, term);
        Ok(())
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn a_linux_thread_counts_its_own_overlapping_watchers_and_keeps_a_block_it_set_itself() {
    rt::testing::check_alone(|| {
        let tbl: u64 = rt::sys::sig_table_get();
        let a: u64 = 0xF00D_0000_0000_0011;
        let term: u8 = rt::sys::linux_bits(&vec![Signal::Term]);
        let hup: u8 = rt::sys::linux_bits(&vec![Signal::Hup]);
        let term_hup_word: u64 = rt::sys::linux_word(&vec![Signal::Term, Signal::Hup]);
        rt::sys::sig_table_lock(tbl);
        // Two watchers for SIGTERM on one thread: only the second close unblocks it.
        // Two watchers for SIGTERM on one thread: only the second close unblocks it.
        let one: bool = rt::sys::linux_tid_retain(tbl, a, term, 0);
        let two: bool = rt::sys::linux_tid_retain(tbl, a, term, 0);
        let still: Option<u8> = rt::sys::linux_tid_release(tbl, a, term);
        let last: Option<u8> = rt::sys::linux_tid_release(tbl, a, term);
        // One watcher covering SIGTERM and SIGHUP: each signal comes back on its own close.
        // One watcher covering SIGTERM and SIGHUP: each signal comes back on its own close.
        let both: bool = rt::sys::linux_tid_retain(tbl, a, term | hup, 0);
        let off_term: Option<u8> = rt::sys::linux_tid_release(tbl, a, term);
        let off_hup: Option<u8> = rt::sys::linux_tid_release(tbl, a, hup);
        // A thread that already blocked both before its watcher opened keeps them blocked, on close.
        // A thread that already blocked both before its watcher opened keeps them blocked, on close.
        let prior: bool = rt::sys::linux_tid_retain(tbl, a, term | hup, term_hup_word);
        let kept_term: Option<u8> = rt::sys::linux_tid_release(tbl, a, term);
        let kept_hup: Option<u8> = rt::sys::linux_tid_release(tbl, a, hup);
        let gone: bool = matches!(rt::sys::linux_tid_slot_find(tbl, a), None);
        rt::sys::sig_table_unlock(tbl);
        assert!(one && two);
        assert!(still == Some(0));
        assert!(last == Some(term));
        assert!(both);
        assert!(off_term == Some(term));
        assert!(off_hup == Some(hup));
        assert!(prior);
        assert!(kept_term == Some(0));
        assert!(kept_hup == Some(0));
        assert!(gone);
        Ok(())
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn the_linux_thread_table_grows_into_an_overflow_slab_past_64_threads_and_frees_every_entry() {
    rt::testing::check_alone(|| {
        let tbl: u64 = rt::sys::sig_table_get();
        let base: u64 = 0xF00D_0000_0001_0000;
        let term: u8 = rt::sys::linux_bits(&vec![Signal::Term]);
        // Eight more threads than the inline run holds: the last eight live in an overflow slab.
        // Eight more threads than the inline run holds: the last eight live in an overflow slab.
        let span: u64 = rt::sys::LINUX_TID_SLOTS + 8;
        rt::sys::sig_table_lock(tbl);
        let mut claimed: u64 = 0;
        for k in 0..span {
            if rt::sys::linux_tid_retain(tbl, base + k, term, 0) {
                claimed = claimed + 1;
            }
        }
        // Every one of them is tracked, the overflow slab's eight included: no thread is left to the
        // process-wide counts for want of an entry.
        // Every one of them is tracked, the overflow slab's eight included: no thread is left to the
        // process-wide counts for want of an entry.
        let mut tracked: u64 = 0;
        for k in 0..span {
            if matches!(rt::sys::linux_tid_slot_find(tbl, base + k), Some(..)) {
                tracked = tracked + 1;
            }
        }
        // Only the final close drops the global SIGTERM count to zero; the earlier 71 defer and
        // drain once the last thread closes, freeing every entry across the inline run and slab.
        // Only the final close drops the global SIGTERM count to zero; the earlier 71 defer and
        // drain once the last thread closes, freeing every entry across the inline run and slab.
        let mut freed: u64 = 0;
        for k in 0..span {
            if let Some(bits) = rt::sys::linux_tid_release(tbl, base + k, term) {
                if bits == term {
                    freed = freed + 1;
                }
            }
        }
        let mut drained: u64 = 0;
        for k in 0..span {
            if rt::sys::linux_tid_drain_deferred(tbl, base + k) == term {
                drained = drained + 1;
            }
        }
        let mut gone: u64 = 0;
        for k in 0..span {
            if matches!(rt::sys::linux_tid_slot_find(tbl, base + k), None) {
                gone = gone + 1;
            }
        }
        // An empty watch list owns no entry, so a later thread still finds the run free.
        // An empty watch list owns no entry, so a later thread still finds the run free.
        let no_mask: bool = rt::sys::linux_tid_retain(tbl, base + span, 0, 0);
        let no_entry: bool = matches!(rt::sys::linux_tid_slot_find(tbl, base + span), None);
        let no_release: bool = matches!(rt::sys::linux_tid_release(tbl, base + span, 0), None);
        rt::sys::sig_table_unlock(tbl);
        assert_eq!(claimed, span);
        assert_eq!(tracked, span);
        assert!(freed == 1 && drained == span - 1);
        assert_eq!(gone, span);
        assert!(no_mask && no_entry && no_release);
        Ok(())
    });
}

// std/sys/signals_tests.blood
/// `posix_spawn` inherits the *spawning thread's* mask, so `WatchedSpawn.hold` reads the thread
/// table: a thread's own watchers decide the bits they cover, per signal, and a thread with no entry
/// of its own — a worker created after a watcher blocked a signal through `pthread_create` — takes
/// what the live watchers installed. Threads are tid numbers no live thread has, so every assertion
/// here is a decision the spawn takes, on every host.
#[test]
#[cfg(test)]
fn a_linux_spawn_unblocks_a_watcher_s_installed_bits_per_signal_for_an_owned_and_an_inheriting_thread()
 {
    rt::testing::check_alone(|| {
        let tbl: u64 = rt::sys::sig_table_get();
        let a: u64 = 0xF00D_0000_0000_0031;
        let b: u64 = 0xF00D_0000_0000_0032;
        let c: u64 = 0xF00D_0000_0000_0033;
        let d: u64 = 0xF00D_0000_0000_0034;
        let term: u8 = rt::sys::linux_bits(&vec![Signal::Term]);
        let int: u8 = rt::sys::linux_bits(&vec![Signal::Int]);
        let term_bit: u64 = rt::sys::linux_word(&vec![Signal::Term]);
        let int_bit: u64 = rt::sys::linux_word(&vec![Signal::Int]);
        rt::sys::sig_table_lock(tbl);
        // A already blocked SIGTERM before its watcher opened, so A's child keeps that block.
        // A already blocked SIGTERM before its watcher opened, so A's child keeps that block.
        let kept_a: bool = rt::sys::linux_tid_retain(tbl, a, term, term_bit);
        if kept_a {
            rt::sys::linux_live_watchers_inc(tbl);
        }
        // B's watcher is what blocked SIGTERM on B, so B's child must unblock it.
        // B's watcher is what blocked SIGTERM on B, so B's child must unblock it.
        let kept_b: bool = rt::sys::linux_tid_retain(tbl, b, term, 0);
        if kept_b {
            rt::sys::linux_live_watchers_inc(tbl);
        }
        // D's watcher installed SIGINT and found SIGTERM already blocked: only SIGINT comes back, so a
        // per-signal bit is what decides, never "this thread blocked something".
        // D's watcher installed SIGINT and found SIGTERM already blocked: only SIGINT comes back, so a
        // per-signal bit is what decides, never "this thread blocked something".
        let kept_d: bool = rt::sys::linux_tid_retain(tbl, d, int | term, term_bit);
        if kept_d {
            rt::sys::linux_live_watchers_inc(tbl);
        }
        // While A (pre-blocked Term), B (unblocked Term), and D (unblocked Int + pre-blocked Term) are
        // all open: each thread's own watched signal overrides the process fallback, while unwatched
        // signals inherit what any live watcher installed (so A and B both inherit D's Int).
        // While A (pre-blocked Term), B (unblocked Term), and D (unblocked Int + pre-blocked Term) are
        // all open: each thread's own watched signal overrides the process fallback, while unwatched
        // signals inherit what any live watcher installed (so A and B both inherit D's Int).
        let seen_a_all: u64 = rt::sys::linux_spawn_unblock_mask(tbl, a);
        let seen_b_all: u64 = rt::sys::linux_spawn_unblock_mask(tbl, b);
        let seen_d: u64 = rt::sys::linux_spawn_unblock_mask(tbl, d);
        let seen_c: u64 = rt::sys::linux_spawn_unblock_mask(tbl, c);
        let _ = rt::sys::linux_tid_release(tbl, d, int | term);
        rt::sys::linux_live_watchers_dec(tbl);
        // With D gone, only Term is watched: A keeps its own pre-block even while B holds unblocked Term.
        // With D gone, only Term is watched: A keeps its own pre-block even while B holds unblocked Term.
        let seen_a_term: u64 = rt::sys::linux_spawn_unblock_mask(tbl, a);
        let seen_b_term: u64 = rt::sys::linux_spawn_unblock_mask(tbl, b);
        let _ = rt::sys::linux_tid_release(tbl, b, term);
        rt::sys::linux_live_watchers_dec(tbl);
        // B and D are gone, so only A's pre-blocked watcher is left and C's child keeps SIGTERM too.
        // B and D are gone, so only A's pre-blocked watcher is left and C's child keeps SIGTERM too.
        let seen_c_blocked: u64 = rt::sys::linux_spawn_unblock_mask(tbl, c);
        let _ = rt::sys::linux_tid_release(tbl, a, term);
        rt::sys::linux_live_watchers_dec(tbl);
        let _ = rt::sys::linux_tid_drain_deferred(tbl, b);
        let _ = rt::sys::linux_tid_drain_deferred(tbl, d);
        let live_end: u32 = rt::sys::linux_live_watchers_get(tbl);
        rt::sys::sig_table_unlock(tbl);
        assert!(kept_a && kept_b && kept_d);
        assert_eq!(seen_a_all, int_bit);
        assert_eq!(seen_b_all, (term_bit | int_bit));
        assert_eq!(seen_d, int_bit);
        assert_eq!(seen_c, (term_bit | int_bit));
        assert_eq!(seen_a_term, 0);
        assert_eq!(seen_b_term, term_bit);
        assert_eq!(seen_c_blocked, 0);
        assert_eq!(live_end, 0);
        Ok(())
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn a_live_linux_thread_keeps_sigterm_blocked_on_close_while_another_thread_holds_a_watcher() {
    rt::testing::check_alone(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        let term_bit: u64 = 1u64 << (rt::os::SIGTERM - 1) as u64;
        // Start this thread from an unblocked SIGTERM, so A's watcher decides the bit and nothing the
        // harness was started under does.
        // Start this thread from an unblocked SIGTERM, so A's watcher decides the bit and nothing the
        // harness was started under does.
        let mut unblock: SigSet = SigSet { words: [0u64; 16] };
        unblock.words[0] = term_bit;
        let mut had: SigSet = SigSet { words: [0u64; 16] };
        let _ = rt::raw::sys::proc_sys::sigmask(rt::os::SIG_UNBLOCK, &mut unblock, &mut had);
        let end_1__ = 'defer_1: {
            let main_tid: u64 = rt::sys::sig_current_tid();
            let done: WaitFlag = rt::WaitFlag::new();
            let mut done_scope = Scoped::new(done, rt::WaitFlag::close);
            let done = &mut *done_scope;
            let mut ran: bool = false;
            let mut ok: bool = false;
            {
                let _layer_4 = rt::sys::SystemProcess::provide();
                let _layer_5 = rt::sys::signals::Live::provide();

                // Thread A: this thread holds a SIGTERM watcher across thread B's whole life. The two
                // cells B writes are made after the one fallible call, so no early exit owns them.
                // Thread A: this thread holds a SIGTERM watcher across thread B's whole life. The two
                // cells B writes are made after the one fallible call, so no early exit owns them.
                let w: SignalWatcher = match rt::sys::signals::open(&vec![Signal::Term]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                {
                    let b_ran: Atomic<u32> = rt::Atomic::new(0);
                    let b_ok: Atomic<u32> = rt::Atomic::new(0);
                    let a_mask: SigSet = rt::sys::signals_thread_mask();
                    assert!((a_mask.words[0] & term_bit) != 0);
                    rt::tasks::scope(|scope_3__| {
                        // Park thread A before joining so PoolTasks runs thread B on a detached carrier,
                        // never inline via help-first join on this thread.
                        // Park thread A before joining so PoolTasks runs thread B on a detached carrier,
                        // never inline via help-first join on this thread.
                        let t = {
                            let b_ok = &b_ok;
                            let b_ran = &b_ran;
                            let done = &*done;
                            scope_3__.fork(move || -> Result<_, std::convert::Infallible> {
                                let good: bool = rt::sys::sig_current_tid() != main_tid
                                    && rt::sys::own_thread_sigterm_roundtrip(term_bit);
                                rt::Atomic::store(
                                    b_ok,
                                    if good { 1 } else { 0 },
                                    rt::sync::Ordering::Release,
                                );
                                rt::Atomic::store(b_ran, 1, rt::sync::Ordering::Release);
                                rt::WaitFlag::notify_all(done);
                                Ok(())
                            })
                        };
                        let _ = rt::WaitFlag::wait_timeout(done, 5_000_000_000);
                        let _ = t.join();
                    });
                    // B closed its own watcher while A's was open: A's mask is still held.
                    // B closed its own watcher while A's was open: A's mask is still held.
                    let a_still: SigSet = rt::sys::signals_thread_mask();
                    assert!((a_still.words[0] & term_bit) != 0);
                    ran = rt::Atomic::into_inner(b_ran) == 1;
                    ok = rt::Atomic::into_inner(b_ok) == 1;
                }
                rt::sys::signals::close(w).unwrap_or_else(|_| ());
            }
            // A's own close gives this thread its mask back.
            // A's own close gives this thread its mask back.
            let after: SigSet = rt::sys::signals_thread_mask();
            assert_eq!((after.words[0] & term_bit), 0);
            assert!(ran && ok);
            Ok(())
        };
        {
            let mut back: SigSet = had;
            let mut was: SigSet = SigSet { words: [0u64; 16] };
            let _ = rt::raw::sys::proc_sys::sigmask(rt::sys::SIG_SETMASK, &mut back, &mut was);
        }
        end_1__
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn a_real_child_spawned_from_a_watcher_free_worker_still_dies_of_the_opener_s_sigterm() {
    rt::testing::check_alone(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        // A worker holds no watcher entry of its own: `pthread_create` copies the main thread's blocked
        // SIGTERM into it, and a child spawned from there must not keep that block, or `Process.run`'s
        // child would hold SIGTERM back for its whole life. The main thread starts from an unblocked
        // SIGTERM, so the watcher's own block is the only one in play.
        // A worker holds no watcher entry of its own: `pthread_create` copies the main thread's blocked
        // SIGTERM into it, and a child spawned from there must not keep that block, or `Process.run`'s
        // child would hold SIGTERM back for its whole life. The main thread starts from an unblocked
        // SIGTERM, so the watcher's own block is the only one in play.
        let term_bit: u64 = 1u64 << (rt::os::SIGTERM - 1) as u64;
        let mut unblock: SigSet = SigSet { words: [0u64; 16] };
        unblock.words[0] = term_bit;
        let mut had: SigSet = SigSet { words: [0u64; 16] };
        let _ = rt::raw::sys::proc_sys::sigmask(rt::os::SIG_UNBLOCK, &mut unblock, &mut had);
        let end_1__ = 'defer_1: {
            let main_tid: u64 = rt::sys::sig_current_tid();
            let done: WaitFlag = rt::WaitFlag::new();
            let mut done_scope = Scoped::new(done, rt::WaitFlag::close);
            let done = &mut *done_scope;
            let mut ran: bool = false;
            let mut proved: bool = false;
            let mut died: bool = false;
            {
                let _layer_6 = rt::sys::SystemProcess::provide();
                let _layer_7 = rt::sys::signals::Live::provide();

                let w: SignalWatcher = match rt::sys::signals::open(&vec![Signal::Term]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                {
                    let b_proved: Atomic<u32> = rt::Atomic::new(0);
                    let b_died: Atomic<u32> = rt::Atomic::new(0);
                    let b_ran: Atomic<u32> = rt::Atomic::new(0);
                    rt::tasks::scope(|scope_3__| {
                        let t = {
                            let b_died = &b_died;
                            let b_proved = &b_proved;
                            let b_ran = &b_ran;
                            let done = &*done;
                            scope_3__.fork(move || -> Result<_, std::convert::Infallible> {
                                if cfg!(target_os = "linux") {
                                    // The premise: this worker owns no watcher, and SIGTERM is blocked in its mask.
                                    // `pthread_create` copies the creator's mask into a fresh worker, while the cached
                                    // pool can hand back a thread created under an older mask, so block it where it is
                                    // still clear and restore that below.
                                    // The premise: this worker owns no watcher, and SIGTERM is blocked in its mask.
                                    // `pthread_create` copies the creator's mask into a fresh worker, while the cached
                                    // pool can hand back a thread created under an older mask, so block it where it is
                                    // still clear and restore that below.
                                    let before: SigSet = rt::sys::signals_thread_mask();
                                    let mut w_had: SigSet = SigSet { words: [0u64; 16] };
                                    let forced: bool = (before.words[0] & term_bit) == 0;
                                    if forced {
                                        let mut set: SigSet = SigSet { words: [0u64; 16] };
                                        set.words[0] = term_bit;
                                        let _ = rt::raw::sys::proc_sys::sigmask(
                                            rt::sys::SIG_BLOCK,
                                            &mut set,
                                            &mut w_had,
                                        );
                                    }
                                    {
                                        let mask: SigSet = rt::sys::signals_thread_mask();
                                        let other: bool = rt::sys::sig_current_tid() != main_tid;
                                        let held: u32 = if (mask.words[0] & term_bit) != 0 && other
                                        {
                                            1
                                        } else {
                                            0
                                        };
                                        rt::Atomic::store(
                                            b_proved,
                                            held,
                                            rt::sync::Ordering::Release,
                                        );
                                        // The consequence: a worker with no watcher of its own still gives its child
                                        // SIGTERM back, so the default action ends the child.
                                        // The consequence: a worker with no watcher of its own still gives its child
                                        // SIGTERM back, so the default action ends the child.
                                        let ended: bool = match 'try_5: {
                                            let cmd: Command =
                                                rt::sys::signals_tests::child_raising(
                                                    Signal::Term,
                                                    false,
                                                );
                                            Ok(rt::sys::signals_tests::died_of(
                                                (match rt::sys::process::run_status(&cmd) {
                                                    Ok(v) => v,
                                                    Err(e) => break 'try_5 Err(e),
                                                })
                                                .status,
                                                Signal::Term,
                                            ))
                                        } {
                                            Ok(v) => v,
                                            Err(IoError { .. }) => false,
                                        };
                                        let death: u32 = if ended { 1 } else { 0 };
                                        rt::Atomic::store(
                                            b_died,
                                            death,
                                            rt::sync::Ordering::Release,
                                        );
                                        rt::Atomic::store(b_ran, 1, rt::sync::Ordering::Release);
                                    }
                                    if forced {
                                        let mut back: SigSet = w_had;
                                        let mut was: SigSet = SigSet { words: [0u64; 16] };
                                        let _ = rt::raw::sys::proc_sys::sigmask(
                                            rt::sys::SIG_SETMASK,
                                            &mut back,
                                            &mut was,
                                        );
                                    }
                                }
                                rt::WaitFlag::notify_all(done);
                                Ok(())
                            })
                        };
                        let _ = rt::WaitFlag::wait_timeout(done, 5_000_000_000);
                        let _ = t.join();
                    });
                    proved = rt::Atomic::into_inner(b_proved) == 1;
                    died = rt::Atomic::into_inner(b_died) == 1;
                    ran = rt::Atomic::into_inner(b_ran) == 1;
                }
                rt::sys::signals::close(w).unwrap_or_else(|_| ());
            }
            assert!(ran);
            assert!(proved);
            assert!(died);
            Ok(())
        };
        {
            let mut back: SigSet = had;
            let mut was: SigSet = SigSet { words: [0u64; 16] };
            let _ = rt::raw::sys::proc_sys::sigmask(rt::sys::SIG_SETMASK, &mut back, &mut was);
        }
        end_1__
    });
}

// std/sys/signals_tests.blood
/// The Linux spawn fast path: with no live watcher the table count is zero and `hold` skips the
/// thread-entry scan; opening and closing watchers — including a close on another thread — moves
/// the count while the per-signal snapshot stays exact whenever watchers are live. The thread
/// entries are tid numbers no live thread has, so every assertion is a table decision on any host.
#[test]
#[cfg(test)]
fn the_linux_spawn_snapshot_skips_the_table_at_zero_live_watchers_and_counts_cross_thread_closes() {
    rt::testing::check_alone(|| {
        let tbl: u64 = rt::sys::sig_table_get();
        let a: u64 = 0xF00D_0000_0000_0041;
        let b: u64 = 0xF00D_0000_0000_0042;
        let c: u64 = 0xF00D_0000_0000_0043;
        let term: u8 = rt::sys::linux_bits(&vec![Signal::Term]);
        let int: u8 = rt::sys::linux_bits(&vec![Signal::Int]);
        let int_term: u8 = int | term;
        let term_bit: u64 = rt::sys::linux_word(&vec![Signal::Term]);
        let int_bit: u64 = rt::sys::linux_word(&vec![Signal::Int]);
        rt::sys::sig_table_lock(tbl);
        let live_start: u32 = rt::sys::linux_live_watchers_get(tbl);
        let idle_bits: u64 = rt::sys::linux_spawn_unblock_mask(tbl, a);
        // A retained entry does not defeat the zero-watcher fast path.
        // A retained entry does not defeat the zero-watcher fast path.
        let kept_stale: bool = rt::sys::linux_tid_retain(tbl, a, term, 0);
        let stale_bits: u64 = rt::sys::linux_spawn_unblock_mask(tbl, a);
        let _ = rt::sys::linux_tid_release(tbl, a, term);
        // Open A (pre-blocked Term) and B (unblocked Int + Term) as linux_open does: retain + count.
        // Open A (pre-blocked Term) and B (unblocked Int + Term) as linux_open does: retain + count.
        let kept_a: bool = rt::sys::linux_tid_retain(tbl, a, term, term_bit);
        if kept_a {
            rt::sys::linux_live_watchers_inc(tbl);
        }
        let live_one: u32 = rt::sys::linux_live_watchers_get(tbl);
        let kept_b: bool = rt::sys::linux_tid_retain(tbl, b, int_term, 0);
        if kept_b {
            rt::sys::linux_live_watchers_inc(tbl);
        }
        let live_two: u32 = rt::sys::linux_live_watchers_get(tbl);
        let seen_a: u64 = rt::sys::linux_spawn_unblock_mask(tbl, a);
        let seen_b: u64 = rt::sys::linux_spawn_unblock_mask(tbl, b);
        let seen_c: u64 = rt::sys::linux_spawn_unblock_mask(tbl, c);
        // Close B's watcher on another thread: the owner tid is B, and the live count drops globally.
        // Close B's watcher on another thread: the owner tid is B, and the live count drops globally.
        let released_b: Option<u8> = rt::sys::linux_tid_release(tbl, b, int_term);
        rt::sys::linux_live_watchers_dec(tbl);
        let live_after_b: u32 = rt::sys::linux_live_watchers_get(tbl);
        let seen_c_after_b: u64 = rt::sys::linux_spawn_unblock_mask(tbl, c);
        let _ = rt::sys::linux_tid_release(tbl, a, term);
        rt::sys::linux_live_watchers_dec(tbl);
        let _ = rt::sys::linux_tid_drain_deferred(tbl, b);
        let live_end: u32 = rt::sys::linux_live_watchers_get(tbl);
        let idle_again: u64 = rt::sys::linux_spawn_unblock_mask(tbl, c);
        rt::sys::sig_table_unlock(tbl);
        assert_eq!(live_start, 0);
        assert_eq!(idle_bits, 0);
        assert!(kept_stale);
        assert_eq!(stale_bits, 0);
        assert!(kept_a && kept_b);
        assert_eq!(live_one, 1);
        assert_eq!(live_two, 2);
        assert_eq!(seen_a, int_bit);
        assert_eq!(seen_b, (term_bit | int_bit));
        assert_eq!(seen_c, (term_bit | int_bit));
        assert!(released_b == Some(int));
        assert_eq!(live_after_b, 1);
        assert_eq!(seen_c_after_b, 0);
        assert_eq!(live_end, 0);
        assert_eq!(idle_again, 0);
        Ok(())
    });
}

// std/sys/signals_tests.blood
/// On Linux, `linux_open` and `linux_close` move the shared live-watcher count, and a close from
/// another thread drops the owner's watcher and the process-wide count back to zero.
#[test]
#[cfg(test)]
fn the_linux_live_watcher_count_tracks_open_and_cross_thread_close_back_to_zero() {
    rt::testing::check_alone(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        let tbl: u64 = rt::sys::sig_table_get();
        let term: u8 = rt::sys::linux_bits(&vec![Signal::Term]);
        let owner: u64 = 0xF00D_0000_0000_0051;
        assert_eq!(rt::sys::linux_live_watchers_get(tbl), 0);
        {
            let _layer_2 = rt::sys::SystemProcess::provide();
            let _layer_3 = rt::sys::signals::Live::provide();

            let w: SignalWatcher = rt::sys::signals::open(&vec![Signal::Term])?;
            {
                rt::sys::sig_table_lock(tbl);
                let during: u32 = rt::sys::linux_live_watchers_get(tbl);
                rt::sys::sig_table_unlock(tbl);
                assert_eq!(during, 1);
            }
            rt::sys::signals::close(w).unwrap_or_else(|_| ());
        }
        assert_eq!(rt::sys::linux_live_watchers_get(tbl), 0);
        // A watcher opened on `owner` and closed from this (different) tid decrements the live count
        // and records the due bit in `owner`'s deferred_unblock mask so `owner` can still flush it.
        // A watcher opened on `owner` and closed from this (different) tid decrements the live count
        // and records the due bit in `owner`'s deferred_unblock mask so `owner` can still flush it.
        let term_bit: u64 = rt::sys::linux_word(&vec![Signal::Term]);
        let exited_owner: u64 = 0xF00D_0000_0000_0052;
        rt::sys::sig_table_lock(tbl);
        let d0: u32 = rt::sys::linux_deferred_slots_get(tbl);
        let kept: bool = rt::sys::linux_tid_retain(tbl, owner, term, 0);
        if kept {
            rt::sys::linux_live_watchers_inc(tbl);
        }
        let live_open: u32 = rt::sys::linux_live_watchers_get(tbl);
        rt::sys::sig_table_unlock(tbl);
        let no_fd: Option<Fd> = None;
        rt::sys::linux_close(no_fd, term, owner);
        let live_closed: u32 = rt::sys::linux_live_watchers_get(tbl);
        rt::sys::sig_table_lock(tbl);
        let owner_def: u8 = match rt::sys::linux_tid_slot_find(tbl, owner) {
            Some(at) => rt::sys::linux_tid_slot_deferred_get(at),
            None => 0,
        };
        let owner_spawn: u64 = rt::sys::linux_spawn_unblock_mask(tbl, owner);
        let d_mid: u32 = rt::sys::linux_deferred_slots_get(tbl);
        let owner_drained: u8 = rt::sys::linux_tid_drain_deferred(tbl, owner);
        let gone: bool = matches!(rt::sys::linux_tid_slot_find(tbl, owner), None);
        // If the owner already exited while a watcher was moved away, cross-thread close drops the
        // slot immediately without recording deferred_unblock on the dead thread.
        // If the owner already exited while a watcher was moved away, cross-thread close drops the
        // slot immediately without recording deferred_unblock on the dead thread.
        let kept_ex: bool = rt::sys::linux_tid_retain(tbl, exited_owner, term, 0);
        if kept_ex {
            rt::sys::linux_live_watchers_inc(tbl);
        }
        rt::sys::sig_table_unlock(tbl);
        rt::sys::linux_sig_tls_dtor(exited_owner);
        rt::sys::sig_table_lock(tbl);
        let ex_kept_while_live: bool =
            matches!(rt::sys::linux_tid_slot_find(tbl, exited_owner), Some(..));
        rt::sys::sig_table_unlock(tbl);
        let no_fd2: Option<Fd> = None;
        rt::sys::linux_close(no_fd2, term, exited_owner);
        rt::sys::sig_table_lock(tbl);
        let ex_gone: bool = matches!(rt::sys::linux_tid_slot_find(tbl, exited_owner), None);
        let d_end: u32 = rt::sys::linux_deferred_slots_get(tbl);
        rt::sys::sig_table_unlock(tbl);
        assert!(kept && kept_ex);
        assert_eq!(live_open, 1);
        assert_eq!(live_closed, 0);
        assert!(owner_def == term && owner_spawn == term_bit && d_mid == d0 + 1);
        assert!(owner_drained == term && gone);
        assert!(ex_kept_while_live && ex_gone && d_end == d0);
        Ok(())
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn a_live_pre_blocked_opener_keeps_sigterm_while_an_unblocked_sibling_opener_clears_it() {
    rt::testing::check_alone(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        // Two live watchers on two threads, opened over different masks: A pre-blocked SIGTERM before
        // its `0 -> 1` open, so its child keeps the block, and B cleared SIGTERM before the `1 -> 2`
        // open, so its child gets the signal back. Both snapshots are read with both watchers open.
        // Two live watchers on two threads, opened over different masks: A pre-blocked SIGTERM before
        // its `0 -> 1` open, so its child keeps the block, and B cleared SIGTERM before the `1 -> 2`
        // open, so its child gets the signal back. Both snapshots are read with both watchers open.
        let term_bit: u64 = 1u64 << (rt::os::SIGTERM - 1) as u64;
        let mut blocked: SigSet = SigSet { words: [0u64; 16] };
        blocked.words[0] = term_bit;
        let mut had: SigSet = SigSet { words: [0u64; 16] };
        let _ = rt::raw::sys::proc_sys::sigmask(rt::sys::SIG_BLOCK, &mut blocked, &mut had);
        let end_1__ = 'defer_1: {
            let opened: WaitFlag = rt::WaitFlag::new();
            let release: WaitFlag = rt::WaitFlag::new();
            let mut release_scope = Scoped::new(release, rt::WaitFlag::close);
            let release = &mut *release_scope;
            let mut opened_scope = Scoped::new(opened, rt::WaitFlag::close);
            let opened = &mut *opened_scope;
            let mut a_bits: u64 = term_bit;
            let mut b_seen: u64 = 0;
            {
                let _layer_6 = rt::sys::SystemProcess::provide();
                let _layer_7 = rt::sys::signals::Live::provide();

                // A opens the process's first SIGTERM watcher over its pre-blocked mask.
                // A opens the process's first SIGTERM watcher over its pre-blocked mask.
                let w: SignalWatcher = match rt::sys::signals::open(&vec![Signal::Term]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                {
                    let b_bits: Atomic<u64> = rt::Atomic::new(0);
                    rt::tasks::scope(|scope_3__| {
                        let t = {
                            let b_bits = &b_bits;
                            let opened = &*opened;
                            let release = &*release;
                            scope_3__.fork(move || -> Result<_, std::convert::Infallible> {
                                {
                                    if cfg!(target_os = "linux") {
                                        // B clears SIGTERM itself, then opens the process's second watcher `1 -> 2`.
                                        // B clears SIGTERM itself, then opens the process's second watcher `1 -> 2`.
                                        let mut clear: SigSet = SigSet { words: [0u64; 16] };
                                        clear.words[0] = term_bit;
                                        let mut b_had: SigSet = SigSet { words: [0u64; 16] };
                                        let _ = rt::raw::sys::proc_sys::sigmask(
                                            rt::os::SIG_UNBLOCK,
                                            &mut clear,
                                            &mut b_had,
                                        );
                                        {
                                            let snap: (bool, u64) = match 'try_5: {
                                                let b_w: SignalWatcher =
                                                    match rt::sys::signals::open(&vec![
                                                        Signal::Term,
                                                    ]) {
                                                        Ok(v) => v,
                                                        Err(e) => break 'try_5 Err(e),
                                                    };
                                                let seen: u64 = rt::sys::own_thread_spawn_unblock();
                                                rt::WaitFlag::notify_all(opened);
                                                // Park with the watcher still open, so A reads its snapshot beside B's.
                                                // Park with the watcher still open, so A reads its snapshot beside B's.
                                                let _ = rt::WaitFlag::wait_timeout(
                                                    release,
                                                    5_000_000_000,
                                                );
                                                match rt::sys::signals::close(b_w) {
                                                    Ok(v) => v,
                                                    Err(e) => break 'try_5 Err(e),
                                                };
                                                Ok((true, seen))
                                            } {
                                                Ok(v) => v,
                                                Err(IoError { .. }) => (false, 0),
                                            };
                                            let (open_ok, bits) = snap;
                                            // A failed open still wakes A, which reads its snapshot and fails the assertion.
                                            // A failed open still wakes A, which reads its snapshot and fails the assertion.
                                            if !open_ok {
                                                rt::WaitFlag::notify_all(opened);
                                            }
                                            rt::Atomic::store(
                                                b_bits,
                                                bits,
                                                rt::sync::Ordering::Release,
                                            );
                                        }
                                        {
                                            let mut back: SigSet = b_had;
                                            let mut was: SigSet = SigSet { words: [0u64; 16] };
                                            let _ = rt::raw::sys::proc_sys::sigmask(
                                                rt::sys::SIG_SETMASK,
                                                &mut back,
                                                &mut was,
                                            );
                                        }
                                    };
                                    Ok(())
                                }
                            })
                        };
                        let _ = rt::WaitFlag::wait_timeout(opened, 5_000_000_000);
                        a_bits = rt::sys::own_thread_spawn_unblock();
                        rt::WaitFlag::notify_all(release);
                        let _ = t.join();
                    });
                    b_seen = rt::Atomic::into_inner(b_bits);
                }
                rt::sys::signals::close(w).unwrap_or_else(|_| ());
            }
            assert_eq!((a_bits & term_bit), 0);
            assert_eq!((b_seen & term_bit), term_bit);
            Ok(())
        };
        {
            let mut back: SigSet = had;
            let mut was: SigSet = SigSet { words: [0u64; 16] };
            let _ = rt::raw::sys::proc_sys::sigmask(rt::sys::SIG_SETMASK, &mut back, &mut was);
        }
        end_1__
    });
}

// std/sys/signals_tests.blood
/// Process-wide per-signal Linux watcher counts are plain table words, so this runs on every host.
#[test]
#[cfg(test)]
fn the_linux_per_signal_watcher_count_tracks_overlapping_opens_and_closes_across_threads() {
    rt::testing::check_alone(|| {
        let tbl: u64 = rt::sys::sig_table_get();
        let a: u64 = 0xF00D_0000_0000_0061;
        let b: u64 = 0xF00D_0000_0000_0062;
        let term: u8 = rt::sys::linux_bits(&vec![Signal::Term]);
        let usr1: u8 = rt::sys::linux_bits(&vec![Signal::Usr1]);
        let term_idx: u64 = rt::sys::linux_sig_index(Signal::Term);
        let usr1_idx: u64 = rt::sys::linux_sig_index(Signal::Usr1);
        rt::sys::sig_table_lock(tbl);
        let t0: u32 = rt::sys::linux_sig_count_get(tbl, term_idx);
        let u0: u32 = rt::sys::linux_sig_count_get(tbl, usr1_idx);
        let zero_tid: bool = rt::sys::linux_tid_retain(tbl, 0, term, 0);
        let empty_mask: bool = rt::sys::linux_tid_retain(tbl, a, 0, 0);
        let t_noop: u32 = rt::sys::linux_sig_count_get(tbl, term_idx);
        let a1: bool = rt::sys::linux_tid_retain(tbl, a, term, 0);
        let a2: bool = rt::sys::linux_tid_retain(tbl, a, term, 0);
        let b1: bool = rt::sys::linux_tid_retain(tbl, b, term | usr1, 0);
        let t_peak: u32 = rt::sys::linux_sig_count_get(tbl, term_idx);
        let u_peak: u32 = rt::sys::linux_sig_count_get(tbl, usr1_idx);
        let rel_b: Option<u8> = rt::sys::linux_tid_release(tbl, b, term | usr1);
        let t_after_b: u32 = rt::sys::linux_sig_count_get(tbl, term_idx);
        let u_after_b: u32 = rt::sys::linux_sig_count_get(tbl, usr1_idx);
        let rel_b_again: Option<u8> = rt::sys::linux_tid_release(tbl, b, term | usr1);
        let t_after_b2: u32 = rt::sys::linux_sig_count_get(tbl, term_idx);
        let rel_a1: Option<u8> = rt::sys::linux_tid_release(tbl, a, term);
        let t_after_a1: u32 = rt::sys::linux_sig_count_get(tbl, term_idx);
        let rel_a2: Option<u8> = rt::sys::linux_tid_release(tbl, a, term);
        let drained_b: u8 = rt::sys::linux_tid_drain_deferred(tbl, b);
        let t_end: u32 = rt::sys::linux_sig_count_get(tbl, term_idx);
        let u_end: u32 = rt::sys::linux_sig_count_get(tbl, usr1_idx);
        rt::sys::sig_table_unlock(tbl);
        assert!(t0 == 0 && u0 == 0);
        assert!(!zero_tid && empty_mask && t_noop == 0);
        assert!(a1 && a2 && b1);
        assert!(t_peak == 3 && u_peak == 1);
        assert!(rel_b == Some(usr1));
        assert!(t_after_b == 2 && u_after_b == 0);
        assert!(rel_b_again == Some(0) && t_after_b2 == 2);
        assert_eq!(drained_b, term);
        assert!(rel_a1 == Some(0) && t_after_a1 == 1);
        assert!(rel_a2 == Some(term) && t_end == 0 && u_end == 0);
        Ok(())
    });
}

// std/sys/signals_tests.blood
/// On Linux, thread B opens `[Usr1, Usr2]` while thread A holds `[Usr1]` with a thread-directed
/// pending `SIGUSR1`. Closing B's watcher must neither install process-wide `SIG_IGN` (which would
/// discard A's pending `SIGUSR1`) nor unblock `SIGUSR1` on B while A still watches it, while
/// `SIGUSR2` (whose global count drops `1 -> 0`) does unblock on B.
#[test]
#[cfg(test)]
fn closing_a_linux_sibling_watcher_preserves_another_thread_s_pending_sigusr1() {
    rt::testing::check_alone(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        let usr1_bit: u64 = 1u64 << (rt::os::SIGUSR1 - 1) as u64;
        let usr2_bit: u64 = 1u64 << (rt::os::SIGUSR2 - 1) as u64;
        let both_bits: u64 = usr1_bit | usr2_bit;
        let usr1_idx: u64 = rt::sys::linux_sig_index(Signal::Usr1);
        let usr2_idx: u64 = rt::sys::linux_sig_index(Signal::Usr2);
        let tbl: u64 = rt::sys::sig_table_get();
        let dfl: LinuxSigaction = LinuxSigaction {
            handler: rt::os::SIG_DFL,
            mask: [0u64; 16],
            flags: 0,
            pad: 0,
            restorer: 0,
        };
        let mut orig_usr1: LinuxSigaction = dfl;
        let mut orig_usr2: LinuxSigaction = dfl;
        let _ = rt::sys::linux_sigaction_retry(rt::os::SIGUSR1, Some(dfl), &mut orig_usr1);
        let _ = rt::sys::linux_sigaction_retry(rt::os::SIGUSR2, Some(dfl), &mut orig_usr2);
        let end_1__ = {
            let mut clear: SigSet = SigSet { words: [0u64; 16] };
            clear.words[0] = both_bits;
            let mut had: SigSet = SigSet { words: [0u64; 16] };
            let _ = rt::raw::sys::proc_sys::sigmask(rt::os::SIG_UNBLOCK, &mut clear, &mut had);
            let end_2__ = 'defer_2: {
                let main_tid: u64 = rt::sys::sig_current_tid();
                rt::sys::sig_table_lock(tbl);
                let d0: u32 = rt::sys::linux_deferred_slots_get(tbl);
                rt::sys::sig_table_unlock(tbl);
                let b_early: WaitFlag = rt::WaitFlag::new();
                let a_done: WaitFlag = rt::WaitFlag::new();
                let b_done: WaitFlag = rt::WaitFlag::new();
                let mut b_done_scope = Scoped::new(b_done, rt::WaitFlag::close);
                let b_done = &mut *b_done_scope;
                let mut a_done_scope = Scoped::new(a_done, rt::WaitFlag::close);
                let a_done = &mut *a_done_scope;
                let mut b_early_scope = Scoped::new(b_early, rt::WaitFlag::close);
                let b_early = &mut *b_early_scope;
                let mut b_ok: bool = false;
                let mut c_usr1_mid: u32 = 0;
                let mut c_usr2_mid: u32 = 99;
                let mut a_got_usr1: bool = false;
                let mut a_drained: bool = false;
                let mut raised: i32 = -1;
                {
                    let _layer_6 = rt::sys::SystemProcess::provide();
                    let _layer_7 = rt::sys::signals::Live::provide();

                    let w_a: SignalWatcher = match rt::sys::signals::open(&vec![Signal::Usr1]) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    // Queue SIGUSR1 strictly to thread A so unblocked sibling/pool threads cannot receive it;
                    // a stray process-wide SIG_IGN on thread B's close would still purge thread A's queue.
                    // Queue SIGUSR1 strictly to thread A so unblocked sibling/pool threads cannot receive it;
                    // a stray process-wide SIG_IGN on thread B's close would still purge thread A's queue.
                    if cfg!(target_os = "linux") {
                        raised = rt::raw::sys::sig_raise_sys::raise(rt::os::SIGUSR1);
                    }
                    let b_res: Atomic<u32> = rt::Atomic::new(0);
                    rt::tasks::scope(|scope_3__| {
                        let t = {
                            let a_done = &*a_done;
                            let b_done = &*b_done;
                            let b_early = &*b_early;
                            let b_res = &b_res;
                            scope_3__.fork(move || -> Result<_, std::convert::Infallible> {
                                if cfg!(target_os = "linux")
                                    && rt::sys::sig_current_tid() != main_tid
                                {
                                    let b_tid: u64 = rt::sys::sig_current_tid();
                                    let mut b_clear: SigSet = SigSet { words: [0u64; 16] };
                                    b_clear.words[0] = both_bits;
                                    let mut b_had: SigSet = SigSet { words: [0u64; 16] };
                                    let _ = rt::raw::sys::proc_sys::sigmask(
                                        rt::os::SIG_UNBLOCK,
                                        &mut b_clear,
                                        &mut b_had,
                                    );
                                    {
                                        let good: bool = match 'try_5: {
                                            let w_b: SignalWatcher =
                                                match rt::sys::signals::open(&vec![
                                                    Signal::Usr1,
                                                    Signal::Usr2,
                                                ]) {
                                                    Ok(v) => v,
                                                    Err(e) => break 'try_5 Err(e),
                                                };
                                            let m_open: SigSet = rt::sys::signals_thread_mask();
                                            rt::sys::sig_table_lock(tbl);
                                            let u1_both: u32 =
                                                rt::sys::linux_sig_count_get(tbl, usr1_idx);
                                            let u2_both: u32 =
                                                rt::sys::linux_sig_count_get(tbl, usr2_idx);
                                            rt::sys::sig_table_unlock(tbl);
                                            match rt::sys::signals::close(w_b) {
                                                Ok(v) => v,
                                                Err(e) => break 'try_5 Err(e),
                                            };
                                            let m_closed: SigSet = rt::sys::signals_thread_mask();
                                            // Re-opening SIGUSR1 on a thread with a deferred block is idempotent.
                                            // Re-opening SIGUSR1 on a thread with a deferred block is idempotent.
                                            let w_b2: SignalWatcher =
                                                match rt::sys::signals::open(&vec![Signal::Usr1]) {
                                                    Ok(v) => v,
                                                    Err(e) => break 'try_5 Err(e),
                                                };
                                            match rt::sys::signals::close(w_b2) {
                                                Ok(v) => v,
                                                Err(e) => break 'try_5 Err(e),
                                            };
                                            Ok(u1_both == 2
                                                && u2_both == 1
                                                && (m_open.words[0] & both_bits) == both_bits
                                                && (m_closed.words[0] & usr1_bit) != 0
                                                && (m_closed.words[0] & usr2_bit) == 0)
                                        } {
                                            Ok(v) => v,
                                            Err(IoError { .. }) => false,
                                        };
                                        rt::WaitFlag::notify_all(b_early);
                                        let _ = rt::WaitFlag::wait_timeout(a_done, 5_000_000_000);
                                        // Flush B's deferred slot now that A closed so the test leaves no lingering slot.
                                        // Flush B's deferred slot now that A closed so the test leaves no lingering slot.
                                        let held: WatchedSpawn = rt::WatchedSpawn::hold();
                                        rt::WatchedSpawn::release(held);
                                        rt::sys::sig_table_lock(tbl);
                                        let b_gone: bool = matches!(
                                            rt::sys::linux_tid_slot_find(tbl, b_tid),
                                            None
                                        );
                                        rt::sys::sig_table_unlock(tbl);
                                        rt::Atomic::store(
                                            b_res,
                                            if good && b_gone { 1 } else { 0 },
                                            rt::sync::Ordering::Release,
                                        );
                                    }
                                    {
                                        let mut back: SigSet = b_had;
                                        let mut was: SigSet = SigSet { words: [0u64; 16] };
                                        let _ = rt::raw::sys::proc_sys::sigmask(
                                            rt::sys::SIG_SETMASK,
                                            &mut back,
                                            &mut was,
                                        );
                                    }
                                } else {
                                    rt::WaitFlag::notify_all(b_early);
                                }
                                rt::WaitFlag::notify_all(b_done);
                                Ok(())
                            })
                        };
                        let _ = rt::WaitFlag::wait_timeout(b_early, 5_000_000_000);
                        rt::sys::sig_table_lock(tbl);
                        c_usr1_mid = rt::sys::linux_sig_count_get(tbl, usr1_idx);
                        c_usr2_mid = rt::sys::linux_sig_count_get(tbl, usr2_idx);
                        rt::sys::sig_table_unlock(tbl);
                        a_got_usr1 =
                            rt::sys::signals::try_recv(&w_a).ok() == Some(Some(Signal::Usr1));
                        a_drained = rt::sys::signals::try_recv(&w_a).ok() == Some(None);
                        rt::sys::signals::close(w_a).unwrap_or_else(|_| ());
                        rt::WaitFlag::notify_all(a_done);
                        let _ = rt::WaitFlag::wait_timeout(b_done, 5_000_000_000);
                        let _ = t.join();
                    });
                    b_ok = rt::Atomic::into_inner(b_res) == 1;
                }
                rt::sys::sig_table_lock(tbl);
                let c_usr1_end: u32 = rt::sys::linux_sig_count_get(tbl, usr1_idx);
                let d_end: u32 = rt::sys::linux_deferred_slots_get(tbl);
                rt::sys::sig_table_unlock(tbl);
                let after: SigSet = rt::sys::signals_thread_mask();
                let mut cur_usr1: LinuxSigaction = dfl;
                let _ = rt::sys::linux_sigaction_retry(rt::os::SIGUSR1, None, &mut cur_usr1);
                assert_eq!(raised, 0);
                assert!(b_ok);
                assert!(c_usr1_mid == 1 && c_usr2_mid == 0);
                assert!(a_got_usr1 && a_drained);
                assert!(c_usr1_end == 0 && d_end == d0);
                assert_eq!((after.words[0] & usr1_bit), 0);
                assert_eq!(cur_usr1.handler, rt::os::SIG_DFL);
                Ok(())
            };
            {
                let mut back: SigSet = had;
                let mut was: SigSet = SigSet { words: [0u64; 16] };
                let _ = rt::raw::sys::proc_sys::sigmask(rt::sys::SIG_SETMASK, &mut back, &mut was);
            }
            end_2__
        };
        {
            let mut dummy: LinuxSigaction = dfl;
            let _ = rt::sys::linux_sigaction_retry(rt::os::SIGUSR1, Some(orig_usr1), &mut dummy);
            let _ = rt::sys::linux_sigaction_retry(rt::os::SIGUSR2, Some(orig_usr2), &mut dummy);
        }
        end_1__
    });
}

// std/sys/signals_tests.blood
/// Cross-platform accounting for `deferred_unblock`: set on early release, clears on reopen
/// without poisoning `prior_blocked`, surfaces on `linux_spawn_unblock_mask` only for the owning
/// thread, stays while `linux_counts[i] > 0`, and frees the slot once both counts and deferred
/// bits reach zero.
#[test]
#[cfg(test)]
fn linux_deferred_unblocks_preserve_reopen_ownership_and_reclaim_slots_once_drained() {
    rt::testing::check_alone(|| {
        let tbl: u64 = rt::sys::sig_table_get();
        let a: u64 = 0xF00D_0000_0000_0071;
        let b: u64 = 0xF00D_0000_0000_0072;
        let c: u64 = 0xF00D_0000_0000_0073;
        let term: u8 = rt::sys::linux_bits(&vec![Signal::Term]);
        let hup: u8 = rt::sys::linux_bits(&vec![Signal::Hup]);
        let usr1: u8 = rt::sys::linux_bits(&vec![Signal::Usr1]);
        let term_bit: u64 = rt::sys::linux_word(&vec![Signal::Term]);
        rt::sys::sig_table_lock(tbl);
        let d0: u32 = rt::sys::linux_deferred_slots_get(tbl);
        // A pre-blocks SIGTERM; B opens SIGTERM + SIGHUP over a clear mask.
        // A pre-blocks SIGTERM; B opens SIGTERM + SIGHUP over a clear mask.
        let kept_a: bool = rt::sys::linux_tid_retain(tbl, a, term, term_bit);
        if kept_a {
            rt::sys::linux_live_watchers_inc(tbl);
        }
        let kept_b: bool = rt::sys::linux_tid_retain(tbl, b, term | hup, 0);
        if kept_b {
            rt::sys::linux_live_watchers_inc(tbl);
        }
        // B closes while A holds SIGTERM: SIGHUP is due now, SIGTERM is deferred and keeps B's slot.
        // B closes while A holds SIGTERM: SIGHUP is due now, SIGTERM is deferred and keeps B's slot.
        let rel_b: Option<u8> = rt::sys::linux_tid_release(tbl, b, term | hup);
        rt::sys::linux_live_watchers_dec(tbl);
        let b_def_mid: u8 = match rt::sys::linux_tid_slot_find(tbl, b) {
            Some(at) => rt::sys::linux_tid_slot_deferred_get(at),
            None => 0,
        };
        let d_mid: u32 = rt::sys::linux_deferred_slots_get(tbl);
        let early_drain: u8 = rt::sys::linux_tid_drain_deferred(tbl, b);
        let spawn_b_mid: u64 = rt::sys::linux_spawn_unblock_mask(tbl, b);
        let spawn_c_mid: u64 = rt::sys::linux_spawn_unblock_mask(tbl, c);
        // B reopens SIGTERM seeing the leftover blocked bit in `old_word`: must clear deferred without
        // poisoning `prior_blocked`, so B still gets SIGTERM back when B closes last.
        // B reopens SIGTERM seeing the leftover blocked bit in `old_word`: must clear deferred without
        // poisoning `prior_blocked`, so B still gets SIGTERM back when B closes last.
        let kept_b2: bool = rt::sys::linux_tid_retain(tbl, b, term, term_bit);
        if kept_b2 {
            rt::sys::linux_live_watchers_inc(tbl);
        }
        let d_after_reopen: u32 = rt::sys::linux_deferred_slots_get(tbl);
        let rel_a: Option<u8> = rt::sys::linux_tid_release(tbl, a, term);
        rt::sys::linux_live_watchers_dec(tbl);
        let a_gone: bool = matches!(rt::sys::linux_tid_slot_find(tbl, a), None);
        let rel_b2: Option<u8> = rt::sys::linux_tid_release(tbl, b, term);
        rt::sys::linux_live_watchers_dec(tbl);
        let b_gone_1: bool = matches!(rt::sys::linux_tid_slot_find(tbl, b), None);
        // Second cycle: B closes early while A holds SIGTERM, A closes, B sees deferred in spawn mask
        // with zero live watchers, opens unrelated SIGUSR1 (keeping SIGTERM deferred), drains SIGTERM
        // while keeping its slot alive for SIGUSR1, then closes SIGUSR1 and frees the slot.
        // Second cycle: B closes early while A holds SIGTERM, A closes, B sees deferred in spawn mask
        // with zero live watchers, opens unrelated SIGUSR1 (keeping SIGTERM deferred), drains SIGTERM
        // while keeping its slot alive for SIGUSR1, then closes SIGUSR1 and frees the slot.
        let k_a2: bool = rt::sys::linux_tid_retain(tbl, a, term, 0);
        if k_a2 {
            rt::sys::linux_live_watchers_inc(tbl);
        }
        let k_b3: bool = rt::sys::linux_tid_retain(tbl, b, term, 0);
        if k_b3 {
            rt::sys::linux_live_watchers_inc(tbl);
        }
        let _ = rt::sys::linux_tid_release(tbl, b, term);
        rt::sys::linux_live_watchers_dec(tbl);
        let _ = rt::sys::linux_tid_release(tbl, a, term);
        rt::sys::linux_live_watchers_dec(tbl);
        let spawn_b_idle: u64 = rt::sys::linux_spawn_unblock_mask(tbl, b);
        let spawn_c_idle: u64 = rt::sys::linux_spawn_unblock_mask(tbl, c);
        let k_b4: bool = rt::sys::linux_tid_retain(tbl, b, usr1, 0);
        if k_b4 {
            rt::sys::linux_live_watchers_inc(tbl);
        }
        let drained_b: u8 = rt::sys::linux_tid_drain_deferred(tbl, b);
        let b_still_live: bool = matches!(rt::sys::linux_tid_slot_find(tbl, b), Some(..));
        let _ = rt::sys::linux_tid_release(tbl, b, usr1);
        rt::sys::linux_live_watchers_dec(tbl);
        let b_gone_2: bool = matches!(rt::sys::linux_tid_slot_find(tbl, b), None);
        let d_end: u32 = rt::sys::linux_deferred_slots_get(tbl);
        rt::sys::sig_table_unlock(tbl);
        assert!(kept_a && kept_b && kept_b2 && k_a2 && k_b3 && k_b4);
        assert!(rel_b == Some(hup));
        assert!(b_def_mid == term && d_mid == d0 + 1);
        assert_eq!(early_drain, 0);
        assert!(spawn_b_mid == term_bit && spawn_c_mid == 0);
        assert_eq!(d_after_reopen, d0);
        assert!(rel_a == Some(0) && a_gone);
        assert!(rel_b2 == Some(term) && b_gone_1);
        assert!(spawn_b_idle == term_bit && spawn_c_idle == 0);
        assert!(drained_b == term && b_still_live && b_gone_2);
        assert_eq!(d_end, d0);
        Ok(())
    });
}

// std/sys/signals_tests.blood
/// On Linux, when thread B closes `SIGUSR1` while thread A still watches it, then A closes, B's
/// next open + close must NOT treat the leftover deferred block as `prior_blocked`.
#[test]
#[cfg(test)]
fn a_linux_thread_that_closed_early_still_unblocks_sigusr1_after_reopening_and_closing_last() {
    rt::testing::check_alone(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        let usr1_bit: u64 = 1u64 << (rt::os::SIGUSR1 - 1) as u64;
        let usr1: u8 = rt::sys::linux_bits(&vec![Signal::Usr1]);
        let usr1_idx: u64 = rt::sys::linux_sig_index(Signal::Usr1);
        let tbl: u64 = rt::sys::sig_table_get();
        let mut clear: SigSet = SigSet { words: [0u64; 16] };
        clear.words[0] = usr1_bit;
        let mut had: SigSet = SigSet { words: [0u64; 16] };
        let _ = rt::raw::sys::proc_sys::sigmask(rt::os::SIG_UNBLOCK, &mut clear, &mut had);
        let end_1__ = 'defer_1: {
            let main_tid: u64 = rt::sys::sig_current_tid();
            let b_early: WaitFlag = rt::WaitFlag::new();
            let a_done: WaitFlag = rt::WaitFlag::new();
            let b_done: WaitFlag = rt::WaitFlag::new();
            let mut b_done_scope = Scoped::new(b_done, rt::WaitFlag::close);
            let b_done = &mut *b_done_scope;
            let mut a_done_scope = Scoped::new(a_done, rt::WaitFlag::close);
            let a_done = &mut *a_done_scope;
            let mut b_early_scope = Scoped::new(b_early, rt::WaitFlag::close);
            let b_early = &mut *b_early_scope;
            let mut b_ok: bool = false;
            {
                let _layer_6 = rt::sys::SystemProcess::provide();
                let _layer_7 = rt::sys::signals::Live::provide();

                let w_a: SignalWatcher = match rt::sys::signals::open(&vec![Signal::Usr1]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let b_res: Atomic<u32> = rt::Atomic::new(0);
                rt::tasks::scope(|scope_2__| {
                    let t = {
                        let a_done = &*a_done;
                        let b_done = &*b_done;
                        let b_early = &*b_early;
                        let b_res = &b_res;
                        scope_2__.fork(move || -> Result<_, std::convert::Infallible> {
                            if cfg!(target_os = "linux") && rt::sys::sig_current_tid() != main_tid {
                                let b_tid: u64 = rt::sys::sig_current_tid();
                                let mut b_clear: SigSet = SigSet { words: [0u64; 16] };
                                b_clear.words[0] = usr1_bit;
                                let mut b_had: SigSet = SigSet { words: [0u64; 16] };
                                let _ = rt::raw::sys::proc_sys::sigmask(
                                    rt::os::SIG_UNBLOCK,
                                    &mut b_clear,
                                    &mut b_had,
                                );
                                {
                                    let phase1: bool = match 'try_4: {
                                        let w_b1: SignalWatcher =
                                            match rt::sys::signals::open(&vec![Signal::Usr1]) {
                                                Ok(v) => v,
                                                Err(e) => break 'try_4 Err(e),
                                            };
                                        match rt::sys::signals::close(w_b1) {
                                            Ok(v) => v,
                                            Err(e) => break 'try_4 Err(e),
                                        };
                                        let m1: SigSet = rt::sys::signals_thread_mask();
                                        rt::sys::sig_table_lock(tbl);
                                        let has_def: bool =
                                            match rt::sys::linux_tid_slot_find(tbl, b_tid) {
                                                Some(at) => {
                                                    (rt::sys::linux_tid_slot_deferred_get(at)
                                                        & usr1)
                                                        != 0
                                                }
                                                None => false,
                                            };
                                        rt::sys::sig_table_unlock(tbl);
                                        Ok((m1.words[0] & usr1_bit) != 0 && has_def)
                                    } {
                                        Ok(v) => v,
                                        Err(IoError { .. }) => false,
                                    };
                                    rt::WaitFlag::notify_all(b_early);
                                    let _ = rt::WaitFlag::wait_timeout(a_done, 5_000_000_000);
                                    let phase2: bool = if phase1 {
                                        match 'try_5: {
                                            let w_b2: SignalWatcher =
                                                match rt::sys::signals::open(&vec![Signal::Usr1]) {
                                                    Ok(v) => v,
                                                    Err(e) => break 'try_5 Err(e),
                                                };
                                            rt::sys::sig_table_lock(tbl);
                                            let cleared: bool =
                                                match rt::sys::linux_tid_slot_find(tbl, b_tid) {
                                                    Some(at) => {
                                                        (rt::sys::linux_tid_slot_deferred_get(at)
                                                            & usr1)
                                                            == 0
                                                    }
                                                    None => false,
                                                };
                                            rt::sys::sig_table_unlock(tbl);
                                            match rt::sys::signals::close(w_b2) {
                                                Ok(v) => v,
                                                Err(e) => break 'try_5 Err(e),
                                            };
                                            let m2: SigSet = rt::sys::signals_thread_mask();
                                            rt::sys::sig_table_lock(tbl);
                                            let gone: bool = matches!(
                                                rt::sys::linux_tid_slot_find(tbl, b_tid),
                                                None
                                            );
                                            rt::sys::sig_table_unlock(tbl);
                                            Ok(cleared && (m2.words[0] & usr1_bit) == 0 && gone)
                                        } {
                                            Ok(v) => v,
                                            Err(IoError { .. }) => false,
                                        }
                                    } else {
                                        false
                                    };
                                    rt::Atomic::store(
                                        b_res,
                                        if phase1 && phase2 { 1 } else { 0 },
                                        rt::sync::Ordering::Release,
                                    );
                                }
                                {
                                    let mut back: SigSet = b_had;
                                    let mut was: SigSet = SigSet { words: [0u64; 16] };
                                    let _ = rt::raw::sys::proc_sys::sigmask(
                                        rt::sys::SIG_SETMASK,
                                        &mut back,
                                        &mut was,
                                    );
                                }
                            } else {
                                rt::WaitFlag::notify_all(b_early);
                            }
                            rt::WaitFlag::notify_all(b_done);
                            Ok(())
                        })
                    };
                    let _ = rt::WaitFlag::wait_timeout(b_early, 5_000_000_000);
                    rt::sys::signals::close(w_a).unwrap_or_else(|_| ());
                    rt::WaitFlag::notify_all(a_done);
                    let _ = rt::WaitFlag::wait_timeout(b_done, 5_000_000_000);
                    let _ = t.join();
                });
                b_ok = rt::Atomic::into_inner(b_res) == 1;
            }
            rt::sys::sig_table_lock(tbl);
            let c_end: u32 = rt::sys::linux_sig_count_get(tbl, usr1_idx);
            rt::sys::sig_table_unlock(tbl);
            assert!(b_ok && c_end == 0);
            Ok(())
        };
        {
            let mut back: SigSet = had;
            let mut was: SigSet = SigSet { words: [0u64; 16] };
            let _ = rt::raw::sys::proc_sys::sigmask(rt::sys::SIG_SETMASK, &mut back, &mut was);
        }
        end_1__
    });
}

// std/sys/signals_tests.blood
/// On Linux, after thread B closes `SIGTERM` early while thread A holds it and A later closes,
/// spawning a child from B via `WatchedSpawn` still gives the child an unblocked `SIGTERM`,
/// pays back B's own thread mask, and reclaims B's slot.
#[test]
#[cfg(test)]
fn a_child_spawned_by_an_early_closing_linux_thread_still_dies_of_sigterm_after_the_last_watcher_closes()
 {
    rt::testing::check_alone(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        let term_bit: u64 = 1u64 << (rt::os::SIGTERM - 1) as u64;
        let term_idx: u64 = rt::sys::linux_sig_index(Signal::Term);
        let tbl: u64 = rt::sys::sig_table_get();
        let dfl: LinuxSigaction = LinuxSigaction {
            handler: rt::os::SIG_DFL,
            mask: [0u64; 16],
            flags: 0,
            pad: 0,
            restorer: 0,
        };
        let mut orig_term: LinuxSigaction = dfl;
        let _ = rt::sys::linux_sigaction_retry(rt::os::SIGTERM, Some(dfl), &mut orig_term);
        let end_1__ = {
            let mut clear: SigSet = SigSet { words: [0u64; 16] };
            clear.words[0] = term_bit;
            let mut had: SigSet = SigSet { words: [0u64; 16] };
            let _ = rt::raw::sys::proc_sys::sigmask(rt::os::SIG_UNBLOCK, &mut clear, &mut had);
            let end_2__ = 'defer_2: {
                let main_tid: u64 = rt::sys::sig_current_tid();
                let b_early: WaitFlag = rt::WaitFlag::new();
                let a_done: WaitFlag = rt::WaitFlag::new();
                let b_done: WaitFlag = rt::WaitFlag::new();
                let mut b_done_scope = Scoped::new(b_done, rt::WaitFlag::close);
                let b_done = &mut *b_done_scope;
                let mut a_done_scope = Scoped::new(a_done, rt::WaitFlag::close);
                let a_done = &mut *a_done_scope;
                let mut b_early_scope = Scoped::new(b_early, rt::WaitFlag::close);
                let b_early = &mut *b_early_scope;
                let mut b_ok: bool = false;
                {
                    let _layer_7 = rt::sys::SystemProcess::provide();
                    let _layer_8 = rt::sys::signals::Live::provide();

                    let w_a: SignalWatcher = match rt::sys::signals::open(&vec![Signal::Term]) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let b_res: Atomic<u32> = rt::Atomic::new(0);
                    rt::tasks::scope(|scope_3__| {
                        let t = {
                            let a_done = &*a_done;
                            let b_done = &*b_done;
                            let b_early = &*b_early;
                            let b_res = &b_res;
                            scope_3__.fork(move || -> Result<_, std::convert::Infallible> {
                                if cfg!(target_os = "linux")
                                    && rt::sys::sig_current_tid() != main_tid
                                {
                                    let b_tid: u64 = rt::sys::sig_current_tid();
                                    let mut b_clear: SigSet = SigSet { words: [0u64; 16] };
                                    b_clear.words[0] = term_bit;
                                    let mut b_had: SigSet = SigSet { words: [0u64; 16] };
                                    let _ = rt::raw::sys::proc_sys::sigmask(
                                        rt::os::SIG_UNBLOCK,
                                        &mut b_clear,
                                        &mut b_had,
                                    );
                                    {
                                        let phase1: bool = match 'try_5: {
                                            let w_b: SignalWatcher =
                                                match rt::sys::signals::open(&vec![Signal::Term]) {
                                                    Ok(v) => v,
                                                    Err(e) => break 'try_5 Err(e),
                                                };
                                            match rt::sys::signals::close(w_b) {
                                                Ok(v) => v,
                                                Err(e) => break 'try_5 Err(e),
                                            };
                                            let m1: SigSet = rt::sys::signals_thread_mask();
                                            Ok((m1.words[0] & term_bit) != 0)
                                        } {
                                            Ok(v) => v,
                                            Err(IoError { .. }) => false,
                                        };
                                        rt::WaitFlag::notify_all(b_early);
                                        let _ = rt::WaitFlag::wait_timeout(a_done, 5_000_000_000);
                                        let phase2: bool = if phase1 {
                                            rt::sys::sig_table_lock(tbl);
                                            let live_zero: bool =
                                                rt::sys::linux_live_watchers_get(tbl) == 0;
                                            let pre_spawn: u64 =
                                                rt::sys::linux_spawn_unblock_mask(tbl, b_tid);
                                            rt::sys::sig_table_unlock(tbl);
                                            let died: bool = match 'try_6: {
                                                let cmd: Command =
                                                    rt::sys::signals_tests::child_raising(
                                                        Signal::Term,
                                                        false,
                                                    );
                                                Ok(rt::sys::signals_tests::died_of(
                                                    (match rt::sys::process::run_status(&cmd) {
                                                        Ok(v) => v,
                                                        Err(e) => break 'try_6 Err(e),
                                                    })
                                                    .status,
                                                    Signal::Term,
                                                ))
                                            } {
                                                Ok(v) => v,
                                                Err(IoError { .. }) => false,
                                            };
                                            let m2: SigSet = rt::sys::signals_thread_mask();
                                            rt::sys::sig_table_lock(tbl);
                                            let gone: bool = matches!(
                                                rt::sys::linux_tid_slot_find(tbl, b_tid),
                                                None
                                            );
                                            rt::sys::sig_table_unlock(tbl);
                                            live_zero
                                                && (pre_spawn & term_bit) != 0
                                                && died
                                                && (m2.words[0] & term_bit) == 0
                                                && gone
                                        } else {
                                            false
                                        };
                                        rt::Atomic::store(
                                            b_res,
                                            if phase1 && phase2 { 1 } else { 0 },
                                            rt::sync::Ordering::Release,
                                        );
                                    }
                                    {
                                        let mut back: SigSet = b_had;
                                        let mut was: SigSet = SigSet { words: [0u64; 16] };
                                        let _ = rt::raw::sys::proc_sys::sigmask(
                                            rt::sys::SIG_SETMASK,
                                            &mut back,
                                            &mut was,
                                        );
                                    }
                                } else {
                                    rt::WaitFlag::notify_all(b_early);
                                }
                                rt::WaitFlag::notify_all(b_done);
                                Ok(())
                            })
                        };
                        let _ = rt::WaitFlag::wait_timeout(b_early, 5_000_000_000);
                        rt::sys::signals::close(w_a).unwrap_or_else(|_| ());
                        rt::WaitFlag::notify_all(a_done);
                        let _ = rt::WaitFlag::wait_timeout(b_done, 5_000_000_000);
                        let _ = t.join();
                    });
                    b_ok = rt::Atomic::into_inner(b_res) == 1;
                }
                rt::sys::sig_table_lock(tbl);
                let c_end: u32 = rt::sys::linux_sig_count_get(tbl, term_idx);
                rt::sys::sig_table_unlock(tbl);
                assert!(b_ok && c_end == 0);
                Ok(())
            };
            {
                let mut back: SigSet = had;
                let mut was: SigSet = SigSet { words: [0u64; 16] };
                let _ = rt::raw::sys::proc_sys::sigmask(rt::sys::SIG_SETMASK, &mut back, &mut was);
            }
            end_2__
        };
        {
            let mut dummy: LinuxSigaction = dfl;
            let _ = rt::sys::linux_sigaction_retry(rt::os::SIGTERM, Some(orig_term), &mut dummy);
        }
        end_1__
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn exiting_a_linux_thread_reclaims_its_deferred_slot_and_never_transfers_it_across_tls_reuse() {
    rt::testing::check_alone(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        let tbl: u64 = rt::sys::sig_table_get();
        let main_tid: u64 = rt::sys::sig_current_tid();
        let sib: u64 = 0xF00D_0000_0000_0081;
        let usr1: u8 = rt::sys::linux_bits(&vec![Signal::Usr1]);
        let usr1_bit: u64 = rt::sys::linux_word(&vec![Signal::Usr1]);
        let arg: u64 = rt::rt::cell_alloc_aligned(64, 8);
        assert!(arg != 0);
        let end_1__ = {
            rt::rt::atomic_store_at::<u64>(arg + 0, 1, rt::sync::Ordering::Relaxed);
            rt::rt::atomic_store_at::<u64>(arg + 8, usr1 as u64, rt::sync::Ordering::Relaxed);
            rt::rt::atomic_store_at::<u64>(arg + 16, usr1_bit, rt::sync::Ordering::Relaxed);
            rt::rt::atomic_store_at::<u64>(arg + 24, 0, rt::sync::Ordering::Relaxed);
            rt::rt::atomic_store_at::<u64>(arg + 32, 0, rt::sync::Ordering::Relaxed);
            rt::rt::atomic_store_at::<u64>(arg + 40, 0, rt::sync::Ordering::Relaxed);
            rt::sys::sig_table_lock(tbl);
            let d0: u32 = rt::sys::linux_deferred_slots_get(tbl);
            let kept_sib: bool = rt::sys::linux_tid_retain(tbl, sib, usr1, 0);
            if kept_sib {
                rt::sys::linux_live_watchers_inc(tbl);
            }
            rt::sys::sig_table_unlock(tbl);
            let end_2__ = {
                let (rc_create_b, rc_join_b): (i32, i32) = rt::sys::sig_test_spawn_join(arg);
                let tid_b: u64 =
                    rt::rt::atomic_load_at::<u64>(arg + 24, rt::sync::Ordering::Acquire);
                let ok_b: u64 =
                    rt::rt::atomic_load_at::<u64>(arg + 40, rt::sync::Ordering::Acquire);
                rt::sys::sig_table_lock(tbl);
                let b_gone: bool = matches!(rt::sys::linux_tid_slot_find(tbl, tid_b), None);
                let d_after_b: u32 = rt::sys::linux_deferred_slots_get(tbl);
                let _ = rt::sys::linux_tid_release(tbl, sib, usr1);
                rt::sys::linux_live_watchers_dec(tbl);
                rt::sys::sig_table_unlock(tbl);
                // Spawn 16 sequential joined pthreads so glibc recycles B's TLS/stack block; IDs must strictly increase.
                // Spawn 16 sequential joined pthreads so glibc recycles B's TLS/stack block; IDs must strictly increase.
                let mut prev_tid: u64 = tid_b;
                let mut all_fresh: bool = true;
                let mut all_ok_c: bool = true;
                for _k in 0u64..16 {
                    rt::rt::atomic_store_at::<u64>(arg + 0, 2, rt::sync::Ordering::Relaxed);
                    rt::rt::atomic_store_at::<u64>(arg + 24, 0, rt::sync::Ordering::Relaxed);
                    rt::rt::atomic_store_at::<u64>(arg + 40, 0, rt::sync::Ordering::Relaxed);
                    let (rc_c, rc_jc): (i32, i32) = rt::sys::sig_test_spawn_join(arg);
                    if rc_c != 0 || rc_jc != 0 {
                        all_ok_c = false;
                    }
                    let tid_c: u64 =
                        rt::rt::atomic_load_at::<u64>(arg + 24, rt::sync::Ordering::Acquire);
                    let ok_c: u64 =
                        rt::rt::atomic_load_at::<u64>(arg + 40, rt::sync::Ordering::Acquire);
                    if tid_c <= prev_tid || tid_c == main_tid {
                        all_fresh = false;
                    }
                    prev_tid = tid_c;
                    if ok_c != 1 {
                        all_ok_c = false;
                    }
                }
                rt::sys::sig_table_lock(tbl);
                let d_end: u32 = rt::sys::linux_deferred_slots_get(tbl);
                rt::sys::sig_table_unlock(tbl);
                assert!(kept_sib && rc_create_b == 0 && rc_join_b == 0);
                assert!(tid_b != 0 && tid_b != main_tid && ok_b == 1);
                assert!(b_gone && d_after_b == d0);
                assert!(all_fresh && all_ok_c && d_end == d0);
                Ok(())
            };
            {
                rt::sys::sig_table_lock(tbl);
                if matches!(rt::sys::linux_tid_slot_find(tbl, sib), Some(..)) {
                    let _ = rt::sys::linux_tid_release(tbl, sib, usr1);
                    rt::sys::linux_live_watchers_dec(tbl);
                }
                rt::sys::sig_table_unlock(tbl);
            }
            end_2__
        };
        rt::rt::cell_free_aligned(arg, 8);
        end_1__
    });
}

// std/sys/signals_tests.blood
/// Once `SIG_TBL_LINUX_TID_SEQ` reaches `std.u64.MAX`, `linux_tid_seq_next` fails closed with
/// `EAGAIN` on repeated calls without wrapping the counter back to `0`.
#[test]
#[cfg(test)]
fn linux_thread_generation_id_allocator_stays_saturated_at_u64_max_without_wrapping() {
    rt::testing::check_alone(|| {
        let tbl: u64 = rt::sys::sig_table_get();
        let seq_a: u64 = tbl + rt::sys::SIG_TBL_LINUX_TID_SEQ;
        rt::sys::sig_table_lock(tbl);
        let saved: u64 = rt::rt::atomic_load_at::<u64>(seq_a, rt::sync::Ordering::Relaxed);
        let end_1__ = {
            rt::rt::atomic_store_at::<u64>(seq_a, u64::MAX, rt::sync::Ordering::Relaxed);
            let r1: i32 = match 'try_2: {
                let _ = match rt::sys::linux_tid_seq_next(tbl) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            let after1: u64 = rt::rt::atomic_load_at::<u64>(seq_a, rt::sync::Ordering::Relaxed);
            let r2: i32 = match 'try_3: {
                let _ = match rt::sys::linux_tid_seq_next(tbl) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            let after2: u64 = rt::rt::atomic_load_at::<u64>(seq_a, rt::sync::Ordering::Relaxed);
            assert!(r1 == libc::EAGAIN && after1 == u64::MAX);
            assert!(r2 == libc::EAGAIN && after2 == u64::MAX);
            Ok(())
        };
        {
            rt::rt::atomic_store_at::<u64>(seq_a, saved, rt::sync::Ordering::Relaxed);
            rt::sys::sig_table_unlock(tbl);
        }
        end_1__
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn sigpipeguard_nests_restores_on_final_drop_preserves_inherited_sig_ign_and_reset_sigpipe_restores_child_default()
 {
    rt::testing::check_alone(|| {
        // Save and restore the process's original full SIGPIPE disposition around this test.
        // Save and restore the process's original full SIGPIPE disposition around this test.
        if cfg!(target_os = "linux") {
            let mut orig: LinuxSigaction = LinuxSigaction {
                handler: 0,
                mask: [0u64; 16],
                flags: 0,
                pad: 0,
                restorer: 0,
            };
            let _ = rt::sys::linux_sigaction_retry(rt::sys::SIGPIPE, None, &mut orig);
            let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
                rt::Flow::Value({
                    let dfl: LinuxSigaction = LinuxSigaction {
                        handler: rt::os::SIG_DFL,
                        mask: [0u64; 16],
                        flags: 0,
                        pad: 0,
                        restorer: 0,
                    };
                    let mut dummy0: LinuxSigaction = LinuxSigaction {
                        handler: 0,
                        mask: [0u64; 16],
                        flags: 0,
                        pad: 0,
                        restorer: 0,
                    };
                    assert_eq!(
                        rt::sys::linux_sigaction_retry(rt::sys::SIGPIPE, Some(dfl), &mut dummy0),
                        0
                    );
                    {
                        let _layer_2 = rt::sys::SystemProcess::provide();

                        // LIFO nested restore + reset_sigpipe check
                        // LIFO nested restore + reset_sigpipe check
                        let _ = {
                            let g1: SigpipeGuard = match rt::sys::ignore_sigpipe_scoped() {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                            };
                            let mut g1_scope = Scoped::new(g1, rt::SigpipeGuard::restore);
                            let g1 = &mut *g1_scope;
                            assert!(rt::SigpipeGuard::owned(g1));
                            assert_eq!(rt::sys::query_sigpipe_handler(), rt::os::SIG_IGN);
                            let _ = {
                                let g2: SigpipeGuard = match rt::sys::ignore_sigpipe_scoped() {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                                };
                                let mut g2_scope = Scoped::new(g2, rt::SigpipeGuard::restore);
                                let g2 = &mut *g2_scope;
                                assert!(rt::SigpipeGuard::owned(g2));
                            };
                            assert_eq!(rt::sys::query_sigpipe_handler(), rt::os::SIG_IGN);
                            // While an owning guard is live, WatchedSpawn resets SIGPIPE to default so neither
                            // reset_sigpipe: true nor false leaks our temporary SIG_IGN into children.
                            // While an owning guard is live, WatchedSpawn resets SIGPIPE to default so neither
                            // reset_sigpipe: true nor false leaks our temporary SIG_IGN into children.
                            let opts_reset: SpawnOptions = SpawnOptions {
                                stdin: StdinMode::Null,
                                stdout: Stream::Null,
                                stderr: Stream::Null,
                                own_group: false,
                                reset_sigpipe: true,
                                detached: false,
                            };
                            let opts_keep: SpawnOptions = SpawnOptions {
                                stdin: StdinMode::Null,
                                stdout: Stream::Null,
                                stderr: Stream::Null,
                                own_group: false,
                                reset_sigpipe: false,
                                detached: false,
                            };
                            let ex_reset: Exit = match rt::sys::run_raw_inherit(
                                &rt::sys::raw_sh("kill -PIPE $$"),
                                &opts_reset,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                            };
                            assert!(ex_reset == Exit::Signal(13));
                            let ex_keep: Exit = match rt::sys::run_raw_inherit(
                                &rt::sys::raw_sh("kill -PIPE $$; exit 0"),
                                &opts_keep,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                            };
                            assert!(ex_keep == Exit::Signal(13));
                        };
                        assert_eq!(rt::sys::query_sigpipe_handler(), rt::os::SIG_DFL);
                        // Out-of-order (FIFO) restore also keeps SIG_IGN until the last guard drops.
                        // Out-of-order (FIFO) restore also keeps SIG_IGN until the last guard drops.
                        let a: SigpipeGuard = match rt::sys::ignore_sigpipe_scoped() {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        };
                        let b: SigpipeGuard = match rt::sys::ignore_sigpipe_scoped() {
                            Ok(v) => v,
                            Err(error) => {
                                rt::SigpipeGuard::restore(a);
                                break 'defer_1 rt::Flow::Return(Err(error.into()));
                            }
                        };
                        assert!(rt::SigpipeGuard::owned(&a) && rt::SigpipeGuard::owned(&b));
                        rt::SigpipeGuard::restore(a);
                        assert_eq!(rt::sys::query_sigpipe_handler(), rt::os::SIG_IGN);
                        rt::SigpipeGuard::restore(b);
                        assert_eq!(rt::sys::query_sigpipe_handler(), rt::os::SIG_DFL);
                        // Pre-installed SIG_IGN (inherited trap '' PIPE): owned == false and stays SIG_IGN after restore.
                        // Pre-installed SIG_IGN (inherited trap '' PIPE): owned == false and stays SIG_IGN after restore.
                        let ign: LinuxSigaction = LinuxSigaction {
                            handler: rt::os::SIG_IGN,
                            mask: [0u64; 16],
                            flags: 0,
                            pad: 0,
                            restorer: 0,
                        };
                        let mut dummy1: LinuxSigaction = LinuxSigaction {
                            handler: 0,
                            mask: [0u64; 16],
                            flags: 0,
                            pad: 0,
                            restorer: 0,
                        };
                        assert_eq!(
                            rt::sys::linux_sigaction_retry(
                                rt::sys::SIGPIPE,
                                Some(ign),
                                &mut dummy1
                            ),
                            0
                        );
                        let _ = {
                            let h1: SigpipeGuard = match rt::sys::ignore_sigpipe_scoped() {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                            };
                            let mut h1_scope = Scoped::new(h1, rt::SigpipeGuard::restore);
                            let h1 = &mut *h1_scope;
                            let h2: SigpipeGuard = match rt::sys::ignore_sigpipe_scoped() {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                            };
                            let mut h2_scope = Scoped::new(h2, rt::SigpipeGuard::restore);
                            let h2 = &mut *h2_scope;
                            assert!(!rt::SigpipeGuard::owned(h1) && !rt::SigpipeGuard::owned(h2));
                            let opts_reset: SpawnOptions = SpawnOptions {
                                stdin: StdinMode::Null,
                                stdout: Stream::Null,
                                stderr: Stream::Null,
                                own_group: false,
                                reset_sigpipe: true,
                                detached: false,
                            };
                            let opts_keep: SpawnOptions = SpawnOptions {
                                stdin: StdinMode::Null,
                                stdout: Stream::Null,
                                stderr: Stream::Null,
                                own_group: false,
                                reset_sigpipe: false,
                                detached: false,
                            };
                            assert!(
                                (match rt::sys::run_raw_inherit(
                                    &rt::sys::raw_sh("kill -PIPE $$"),
                                    &opts_reset
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                                }) == Exit::Signal(13)
                            );
                            assert!(
                                (match rt::sys::run_raw_inherit(
                                    &rt::sys::raw_sh("kill -PIPE $$; exit 0"),
                                    &opts_keep
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                                }) == Exit::Code(0)
                            );
                        };
                        assert_eq!(rt::sys::query_sigpipe_handler(), rt::os::SIG_IGN);
                    }
                })
            };
            {
                let mut dummy: LinuxSigaction = LinuxSigaction {
                    handler: 0,
                    mask: [0u64; 16],
                    flags: 0,
                    pad: 0,
                    restorer: 0,
                };
                let _ = rt::sys::linux_sigaction_retry(rt::sys::SIGPIPE, Some(orig), &mut dummy);
            }
            match end_1__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        } else if cfg!(target_os = "macos") {
            let mut orig: DarwinSigaction = DarwinSigaction {
                handler: 0,
                mask: 0,
                flags: 0,
            };
            let _ = rt::sys::darwin_sigaction_retry(rt::sys::SIGPIPE, None, &mut orig);
            let end_3__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_3: {
                rt::Flow::Value({
                    let dfl: DarwinSigaction = DarwinSigaction {
                        handler: rt::os::SIG_DFL,
                        mask: 0,
                        flags: 0,
                    };
                    let mut dummy0: DarwinSigaction = DarwinSigaction {
                        handler: 0,
                        mask: 0,
                        flags: 0,
                    };
                    assert_eq!(
                        rt::sys::darwin_sigaction_retry(rt::sys::SIGPIPE, Some(dfl), &mut dummy0),
                        0
                    );
                    {
                        let _layer_4 = rt::sys::SystemProcess::provide();

                        let _ = {
                            let g1: SigpipeGuard = match rt::sys::ignore_sigpipe_scoped() {
                                Ok(v) => v,
                                Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                            };
                            let mut g1_scope = Scoped::new(g1, rt::SigpipeGuard::restore);
                            let g1 = &mut *g1_scope;
                            let _ = {
                                let g2: SigpipeGuard = match rt::sys::ignore_sigpipe_scoped() {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                                };
                                let mut g2_scope = Scoped::new(g2, rt::SigpipeGuard::restore);
                                let g2 = &mut *g2_scope;
                                assert!(rt::SigpipeGuard::owned(g1) && rt::SigpipeGuard::owned(g2));
                                assert_eq!(rt::sys::query_sigpipe_handler(), rt::os::SIG_IGN);
                                let opts_keep: SpawnOptions = SpawnOptions {
                                    stdin: StdinMode::Null,
                                    stdout: Stream::Null,
                                    stderr: Stream::Null,
                                    own_group: false,
                                    reset_sigpipe: false,
                                    detached: false,
                                };
                                assert!(
                                    (match rt::sys::run_raw_inherit(
                                        &rt::sys::raw_sh("kill -PIPE $$; exit 0"),
                                        &opts_keep
                                    ) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                                    }) == Exit::Signal(13)
                                );
                            };
                            assert_eq!(rt::sys::query_sigpipe_handler(), rt::os::SIG_IGN);
                        };
                        assert_eq!(rt::sys::query_sigpipe_handler(), rt::os::SIG_DFL);
                        let ign: DarwinSigaction = DarwinSigaction {
                            handler: rt::os::SIG_IGN,
                            mask: 0,
                            flags: 0,
                        };
                        let mut dummy1: DarwinSigaction = DarwinSigaction {
                            handler: 0,
                            mask: 0,
                            flags: 0,
                        };
                        assert_eq!(
                            rt::sys::darwin_sigaction_retry(
                                rt::sys::SIGPIPE,
                                Some(ign),
                                &mut dummy1
                            ),
                            0
                        );
                        let _ = {
                            let h: SigpipeGuard = match rt::sys::ignore_sigpipe_scoped() {
                                Ok(v) => v,
                                Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                            };
                            let mut h_scope = Scoped::new(h, rt::SigpipeGuard::restore);
                            let h = &mut *h_scope;
                            assert!(!rt::SigpipeGuard::owned(h));
                            let opts_reset: SpawnOptions = SpawnOptions {
                                stdin: StdinMode::Null,
                                stdout: Stream::Null,
                                stderr: Stream::Null,
                                own_group: false,
                                reset_sigpipe: true,
                                detached: false,
                            };
                            let opts_keep: SpawnOptions = SpawnOptions {
                                stdin: StdinMode::Null,
                                stdout: Stream::Null,
                                stderr: Stream::Null,
                                own_group: false,
                                reset_sigpipe: false,
                                detached: false,
                            };
                            assert!(
                                (match rt::sys::run_raw_inherit(
                                    &rt::sys::raw_sh("kill -PIPE $$"),
                                    &opts_reset
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                                }) == Exit::Signal(13)
                            );
                            assert!(
                                (match rt::sys::run_raw_inherit(
                                    &rt::sys::raw_sh("kill -PIPE $$; exit 0"),
                                    &opts_keep
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                                }) == Exit::Code(0)
                            );
                        };
                        assert_eq!(rt::sys::query_sigpipe_handler(), rt::os::SIG_IGN);
                    }
                })
            };
            {
                let mut dummy: DarwinSigaction = DarwinSigaction {
                    handler: 0,
                    mask: 0,
                    flags: 0,
                };
                let _ = rt::sys::darwin_sigaction_retry(rt::sys::SIGPIPE, Some(orig), &mut dummy);
            }
            match end_3__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        };
        Ok(())
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn sigpipeguard_is_a_no_op_under_process_test_and_yields_to_permanent_ignore_sigpipe() {
    rt::testing::check_alone(|| {
        let mut orig_linux: LinuxSigaction = LinuxSigaction {
            handler: 0,
            mask: [0u64; 16],
            flags: 0,
            pad: 0,
            restorer: 0,
        };
        let mut orig_darwin: DarwinSigaction = DarwinSigaction {
            handler: 0,
            mask: 0,
            flags: 0,
        };
        if cfg!(target_os = "linux") {
            let _ = rt::sys::linux_sigaction_retry(rt::sys::SIGPIPE, None, &mut orig_linux);
        } else if cfg!(target_os = "macos") {
            let _ = rt::sys::darwin_sigaction_retry(rt::sys::SIGPIPE, None, &mut orig_darwin);
        } else {
            return Ok(());
        }
        let end_1__ = 'defer_1: {
            if cfg!(target_os = "linux") {
                let dfl: LinuxSigaction = LinuxSigaction {
                    handler: rt::os::SIG_DFL,
                    mask: [0u64; 16],
                    flags: 0,
                    pad: 0,
                    restorer: 0,
                };
                let mut dummy: LinuxSigaction = LinuxSigaction {
                    handler: 0,
                    mask: [0u64; 16],
                    flags: 0,
                    pad: 0,
                    restorer: 0,
                };
                assert_eq!(
                    rt::sys::linux_sigaction_retry(rt::sys::SIGPIPE, Some(dfl), &mut dummy),
                    0
                );
            } else {
                let dfl: DarwinSigaction = DarwinSigaction {
                    handler: rt::os::SIG_DFL,
                    mask: 0,
                    flags: 0,
                };
                let mut dummy: DarwinSigaction = DarwinSigaction {
                    handler: 0,
                    mask: 0,
                    flags: 0,
                };
                assert_eq!(
                    rt::sys::darwin_sigaction_retry(rt::sys::SIGPIPE, Some(dfl), &mut dummy),
                    0
                );
            }
            // Acquire under Process.Test, verify host SIGPIPE untouched, restore under SystemProcess.
            // Acquire under Process.Test, verify host SIGPIPE untouched, restore under SystemProcess.
            let fake_g: SigpipeGuard = {
                let _layer_2 = rt::sys::process::Test::provide();

                match rt::sys::ignore_sigpipe_scoped() {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }
            };
            assert!(!rt::SigpipeGuard::owned(&fake_g));
            assert_eq!(rt::sys::query_sigpipe_handler(), rt::os::SIG_DFL);
            {
                let _layer_3 = rt::sys::SystemProcess::provide();

                rt::SigpipeGuard::restore(fake_g);
            }
            assert_eq!(rt::sys::query_sigpipe_handler(), rt::os::SIG_DFL);
            // Acquire/restore under Process.Test while an owning SystemProcess guard is live must not decrement count.
            // Acquire/restore under Process.Test while an owning SystemProcess guard is live must not decrement count.
            {
                let _layer_5 = rt::sys::SystemProcess::provide();

                let _ = {
                    let outer: SigpipeGuard = match rt::sys::ignore_sigpipe_scoped() {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let mut outer_scope = Scoped::new(outer, rt::SigpipeGuard::restore);
                    let outer = &mut *outer_scope;
                    assert!(rt::SigpipeGuard::owned(outer));
                    let inner: SigpipeGuard = {
                        let _layer_4 = rt::sys::process::Test::provide();

                        match rt::sys::ignore_sigpipe_scoped() {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }
                    };
                    assert!(!rt::SigpipeGuard::owned(&inner));
                    rt::SigpipeGuard::restore(inner);
                    assert_eq!(rt::sys::query_sigpipe_handler(), rt::os::SIG_IGN);
                };
                assert_eq!(rt::sys::query_sigpipe_handler(), rt::os::SIG_DFL);
                // Calling SystemProcess.ignore_sigpipe() inside an owning guard keeps SIG_IGN after restore.
                // Calling SystemProcess.ignore_sigpipe() inside an owning guard keeps SIG_IGN after restore.
                let _ = {
                    let g: SigpipeGuard = match rt::sys::ignore_sigpipe_scoped() {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let mut g_scope = Scoped::new(g, rt::SigpipeGuard::restore);
                    let g = &mut *g_scope;
                    assert!(rt::SigpipeGuard::owned(g));
                    rt::sys::process::ignore_sigpipe();
                };
                assert_eq!(rt::sys::query_sigpipe_handler(), rt::os::SIG_IGN);
                Ok(())
            }
        };
        if cfg!(target_os = "linux") {
            let mut dummy: LinuxSigaction = LinuxSigaction {
                handler: 0,
                mask: [0u64; 16],
                flags: 0,
                pad: 0,
                restorer: 0,
            };
            let _ = rt::sys::linux_sigaction_retry(rt::sys::SIGPIPE, Some(orig_linux), &mut dummy);
        } else if cfg!(target_os = "macos") {
            let mut dummy: DarwinSigaction = DarwinSigaction {
                handler: 0,
                mask: 0,
                flags: 0,
            };
            let _ =
                rt::sys::darwin_sigaction_retry(rt::sys::SIGPIPE, Some(orig_darwin), &mut dummy);
        }
        end_1__
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn sigpipeguard_restore_and_reraise_preserve_sig_dfl_and_sig_ign() {
    rt::testing::check_alone(|| {
        for &initial in [rt::os::SIG_DFL, rt::sys::SIG_IGN].iter() {
            let pid: i32 = rt::raw::sys::sigpipe_fork_child::fork();
            assert!(pid >= 0);
            if pid == 0 {
                let _ = rt::raw::sys::sigpipe_fork_child::alarm(5);
                {
                    let _layer_2 = rt::sys::SystemProcess::provide();

                    let mut clear: SigSet = SigSet { words: [0u64; 16] };
                    let mut prev: SigSet = SigSet { words: [0u64; 16] };
                    let _ = rt::raw::sys::proc_sys::sigmask(
                        rt::sys::SIG_SETMASK,
                        &mut clear,
                        &mut prev,
                    );
                    let _ = rt::raw::sys::proc_sys::signal(rt::sys::SIGPIPE, initial);
                    let g1: SigpipeGuard = match rt::sys::ignore_sigpipe_scoped() {
                        Ok(v) => v,
                        Err(Errno { .. }) => {
                            rt::raw::sys::proc_sys::_exit(43);
                            SigpipeGuard {
                                active: false,
                                is_owned: false,
                            }
                        }
                    };
                    let owned1: bool = rt::SigpipeGuard::owned(&g1);
                    if initial == rt::os::SIG_DFL {
                        if !owned1 {
                            rt::raw::sys::proc_sys::_exit(41);
                        }
                    } else if owned1 {
                        rt::raw::sys::proc_sys::_exit(41);
                    }
                    rt::SigpipeGuard::restore(g1);
                    let g2: SigpipeGuard = match rt::sys::ignore_sigpipe_scoped() {
                        Ok(v) => v,
                        Err(Errno { .. }) => {
                            rt::raw::sys::proc_sys::_exit(44);
                            SigpipeGuard {
                                active: false,
                                is_owned: false,
                            }
                        }
                    };
                    let owned2: bool = rt::SigpipeGuard::owned(&g2);
                    if initial == rt::os::SIG_DFL {
                        if !owned2 {
                            rt::raw::sys::proc_sys::_exit(42);
                        }
                    } else if owned2 {
                        rt::raw::sys::proc_sys::_exit(42);
                    }
                    rt::SigpipeGuard::reraise(g2);
                    rt::raw::sys::proc_sys::_exit(7);
                }
            }
            let status: i32 = rt::sys::wait_sigpipe_child(pid)?;
            if initial == rt::os::SIG_DFL {
                assert_eq!((status & 127), rt::sys::SIGPIPE);
            } else {
                assert!((status & 127) == 0 && ((status >> 8i32) & 255) == 7);
            }
        }
        Ok(())
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn sigpipeguard_reraise_is_a_no_op_for_an_inactive_guard_acquired_under_process_test() {
    rt::testing::check_alone(|| {
        let pid: i32 = rt::raw::sys::sigpipe_fork_child::fork();
        assert!(pid >= 0);
        if pid == 0 {
            let _ = rt::raw::sys::sigpipe_fork_child::alarm(5);
            {
                let _layer_3 = rt::sys::SystemProcess::provide();

                let mut clear: SigSet = SigSet { words: [0u64; 16] };
                let mut prev: SigSet = SigSet { words: [0u64; 16] };
                let _ =
                    rt::raw::sys::proc_sys::sigmask(rt::sys::SIG_SETMASK, &mut clear, &mut prev);
                let _ = rt::raw::sys::proc_sys::signal(rt::sys::SIGPIPE, rt::os::SIG_DFL);
                let g: SigpipeGuard = match 'try_1: {
                    Ok({
                        let _layer_2 = rt::sys::process::Test::provide();

                        match rt::sys::ignore_sigpipe_scoped() {
                            Ok(v) => v,
                            Err(e) => break 'try_1 Err(e),
                        }
                    })
                } {
                    Ok(v) => v,
                    Err(Errno { .. }) => {
                        rt::raw::sys::proc_sys::_exit(43);
                        SigpipeGuard {
                            active: false,
                            is_owned: false,
                        }
                    }
                };
                assert!(!rt::SigpipeGuard::owned(&g));
                rt::SigpipeGuard::reraise(g);
                assert_eq!(rt::sys::query_sigpipe_handler(), rt::os::SIG_DFL);
                rt::raw::sys::proc_sys::_exit(7);
            }
        }
        let status: i32 = rt::sys::wait_sigpipe_child(pid)?;
        assert!((status & 127) == 0 && ((status >> 8i32) & 255) == 7);
        Ok(())
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn sigpipeguard_reraise_returns_while_another_guard_still_holds_sigpipe_ignored() {
    rt::testing::check_alone(|| {
        let pid: i32 = rt::raw::sys::sigpipe_fork_child::fork();
        assert!(pid >= 0);
        if pid == 0 {
            let _ = rt::raw::sys::sigpipe_fork_child::alarm(5);
            {
                let _layer_1 = rt::sys::SystemProcess::provide();

                let mut clear: SigSet = SigSet { words: [0u64; 16] };
                let mut prev: SigSet = SigSet { words: [0u64; 16] };
                let _ =
                    rt::raw::sys::proc_sys::sigmask(rt::sys::SIG_SETMASK, &mut clear, &mut prev);
                let _ = rt::raw::sys::proc_sys::signal(rt::sys::SIGPIPE, rt::os::SIG_DFL);
                let g1: SigpipeGuard = match rt::sys::ignore_sigpipe_scoped() {
                    Ok(v) => v,
                    Err(Errno { .. }) => {
                        rt::raw::sys::proc_sys::_exit(43);
                        SigpipeGuard {
                            active: false,
                            is_owned: false,
                        }
                    }
                };
                let g2: SigpipeGuard = match rt::sys::ignore_sigpipe_scoped() {
                    Ok(v) => v,
                    Err(Errno { .. }) => {
                        rt::raw::sys::proc_sys::_exit(44);
                        SigpipeGuard {
                            active: false,
                            is_owned: false,
                        }
                    }
                };
                assert!(rt::SigpipeGuard::owned(&g1) && rt::SigpipeGuard::owned(&g2));
                rt::SigpipeGuard::reraise(g1);
                assert_eq!(rt::sys::query_sigpipe_handler(), rt::sys::SIG_IGN);
                rt::SigpipeGuard::restore(g2);
                assert_eq!(rt::sys::query_sigpipe_handler(), rt::os::SIG_DFL);
                rt::raw::sys::proc_sys::_exit(8);
            }
        }
        let status: i32 = rt::sys::wait_sigpipe_child(pid)?;
        assert!((status & 127) == 0 && ((status >> 8i32) & 255) == 8);
        Ok(())
    });
}

// std/sys/signals_tests.blood
#[test]
#[cfg(test)]
fn sigpipeguard_reraise_returns_after_permanent_process_ignore_sigpipe() {
    rt::testing::check_alone(|| {
        let pid: i32 = rt::raw::sys::sigpipe_fork_child::fork();
        assert!(pid >= 0);
        if pid == 0 {
            let _ = rt::raw::sys::sigpipe_fork_child::alarm(5);
            {
                let _layer_1 = rt::sys::SystemProcess::provide();

                let mut clear: SigSet = SigSet { words: [0u64; 16] };
                let mut prev: SigSet = SigSet { words: [0u64; 16] };
                let _ =
                    rt::raw::sys::proc_sys::sigmask(rt::sys::SIG_SETMASK, &mut clear, &mut prev);
                let _ = rt::raw::sys::proc_sys::signal(rt::sys::SIGPIPE, rt::os::SIG_DFL);
                let g: SigpipeGuard = match rt::sys::ignore_sigpipe_scoped() {
                    Ok(v) => v,
                    Err(Errno { .. }) => {
                        rt::raw::sys::proc_sys::_exit(43);
                        SigpipeGuard {
                            active: false,
                            is_owned: false,
                        }
                    }
                };
                assert!(rt::SigpipeGuard::owned(&g));
                rt::sys::process::ignore_sigpipe();
                rt::SigpipeGuard::reraise(g);
                assert_eq!(rt::sys::query_sigpipe_handler(), rt::sys::SIG_IGN);
                rt::raw::sys::proc_sys::_exit(9);
            }
        }
        let status: i32 = rt::sys::wait_sigpipe_child(pid)?;
        assert!((status & 127) == 0 && ((status >> 8i32) & 255) == 9);
        Ok(())
    });
}
