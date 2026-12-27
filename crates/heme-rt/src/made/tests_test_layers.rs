//! Translated from `std.tests.test_layers`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/layers_tests.blood
#[test]
#[cfg(test)]
fn stdio_null_reads_end_of_input_drops_every_write_and_is_never_a_tty() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::stdio::Null::provide();

        let mut buf: Bytes = Bytes::new();
        assert_eq!(rt::sys::stdio::read_in(&mut buf)?, 0);
        assert_eq!(buf.len() as u64, 0);
        rt::sys::stdio::write_out(&[104, 105])?;
        rt::sys::stdio::eprintln("dropped");
        assert!(
            !rt::sys::stdio::is_tty(0) && !rt::sys::stdio::is_tty(1) && !rt::sys::stdio::is_tty(2)
        );
        Ok(())
    });
}

// std/test/layers_tests.blood
#[test]
#[cfg(test)]
fn stdio_brokenpipe_fails_writes_brokenpipe_while_stderr_still_takes_a_line() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::stdio::BrokenPipe::provide();

        let kind: IoKind = match 'try_1: {
            match rt::sys::stdio::write_out(&[1]) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(IoKind::Invalid)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind,
        };
        assert!(kind == IoKind::BrokenPipe);
        rt::sys::stdio::eprintln("still here");
        let mut buf: Bytes = Bytes::new();
        assert!(rt::sys::stdio::read_in(&mut buf)? == 0 && !rt::sys::stdio::is_tty(1));
        Ok(())
    });
}

// std/test/layers_tests.blood
#[test]
#[cfg(test)]
fn stdio_full_fails_stdout_with_enospc_while_stderr_still_takes_a_line() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::stdio::Full::provide();

        let full: bool = match 'try_1: {
            match rt::sys::stdio::write_out(&[1]) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError {
                kind: IoKind::Other(code),
                ..
            }) => code == libc::ENOSPC,
            Err(IoError { .. }) => false,
        };
        assert!(full);
        rt::sys::stdio::eprintln("diagnostic survives");
        let mut buf: Bytes = Bytes::new();
        assert!(rt::sys::stdio::read_in(&mut buf)? == 0 && !rt::sys::stdio::is_tty(1));
        Ok(())
    });
}

// std/test/layers_tests.blood
#[test]
#[cfg(test)]
fn stdio_capture_feeds_stdin_captures_stdout_and_stderr_without_draining_and_configures_tty() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::stdio::Capture::provide();

        assert_eq!(rt::sys::stdio::Capture::stdin_left(), 0);
        rt::sys::stdio::Capture::feed_text("hello");
        rt::sys::stdio::Capture::feed(&[33]);
        assert_eq!(rt::sys::stdio::Capture::stdin_left(), 6);
        let mut buf: Bytes = Bytes::new();
        assert_eq!(rt::sys::stdio::read_in(&mut buf)?, 6);
        assert_eq!(&*bytes_to_str(&buf)?, "hello!");
        assert_eq!(rt::sys::stdio::Capture::stdin_left(), 0);
        let mut again: Bytes = Bytes::new();
        assert!(rt::sys::stdio::read_in(&mut again)? == 0 && again.is_empty());
        rt::sys::stdio::write_out(&[111, 107])?;
        rt::sys::stdio::eprintln("warn");
        let mut snap1: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
        snap1.push(33);
        assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "ok");
        assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 2);
        let mut err1: Vec<u8> = rt::sys::stdio::Capture::stderr_bytes();
        err1.push(33);
        assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "warn\n");
        assert_eq!(rt::sys::stdio::Capture::stderr_bytes().len() as u64, 5);
        assert!(!rt::sys::stdio::is_tty(1));
        rt::sys::stdio::Capture::set_tty(true);
        assert!(rt::sys::stdio::is_tty(1) && !rt::sys::stdio::is_tty(-1));
        rt::sys::stdio::Capture::clear_stdout();
        assert!(
            rt::sys::stdio::Capture::stdout_bytes().is_empty()
                && rt::sys::stdio::Capture::stderr_text()? == "warn\n"
        );
        rt::sys::stdio::Capture::clear_stderr();
        assert!(
            rt::sys::stdio::Capture::stdout_bytes().is_empty()
                && rt::sys::stdio::Capture::stderr_bytes().is_empty()
        );
        Ok(())
    });
}

// std/test/layers_tests.blood
#[test]
#[cfg(test)]
fn stdio_capture_keeps_invalid_utf_8_as_bytes_and_text_reads_refuse_it() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::stdio::Capture::provide();

        rt::sys::stdio::write_out(&[255])?;
        assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 1);
        assert!(
            (match 'try_1: {
                let _ = match rt::sys::stdio::Capture::stdout_text() {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Malformed { .. }) => true,
            })
        );
        rt::sys::stdio::Capture::feed(&[255]);
        let mut buf: Bytes = Bytes::new();
        assert_eq!(rt::sys::stdio::read_in(&mut buf)?, 1);
        assert!(
            (match 'try_2: {
                let _ = match bytes_to_str(&buf) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Malformed { .. }) => true,
            })
        );
        Ok(())
    });
}

// std/test/layers_tests.blood
#[test]
#[cfg(test)]
fn stdio_capture_and_env_test_start_fresh_and_isolate_nested_scopes() {
    rt::testing::check(|| {
        {
            let _layer_4 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed_text("outer-in");
            rt::sys::stdio::write_out(&[65])?;
            // Nested provide starts fresh and restores outer streams on exit.
            // Nested provide starts fresh and restores outer streams on exit.
            {
                let _layer_1 = rt::sys::stdio::Capture::provide();

                assert_eq!(rt::sys::stdio::Capture::stdin_left(), 0);
                assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
                rt::sys::stdio::Capture::feed_text("inner");
                rt::sys::stdio::write_out(&[66])?;
                assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "B");
            }
            assert_eq!(rt::sys::stdio::Capture::stdin_left(), 8);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "A");
            // Inner forwarding Stdio shadows read_in while keeping stdout capture and CaptureControl.
            // Inner forwarding Stdio shadows read_in while keeping stdout capture and CaptureControl.
            {
                let _layer_3 = rt::FailStdinForwardOut::provide();

                let mut buf: Bytes = Bytes::new();
                let failed: bool = match 'try_2: {
                    let _ = match rt::sys::stdio::read_in(&mut buf) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { .. }) => true,
                };
                assert!(failed);
                rt::sys::stdio::write_out(&[67])?;
                assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "AC");
            }
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "AC");
        }
        {
            let _layer_5 = rt::sys::stdio::Capture::provide();

            assert!(
                rt::sys::stdio::Capture::stdin_left() == 0
                    && rt::sys::stdio::Capture::stdout_bytes().is_empty()
            );
        }
        {
            let _layer_7 = rt::sys::env::Test::provide();

            rt::sys::env::Test::set("OUTER", "1");
            rt::sys::env::Test::push_arg("o");
            {
                let _layer_6 = rt::sys::env::Test::provide();

                assert_eq!(rt::sys::env::Test::var_count(), 0);
                assert!(matches!(rt::sys::env::var("OUTER"), None));
                assert!(matches!(rt::sys::env::arg(0), None));
                rt::sys::env::Test::set("INNER", "2");
                assert_eq!(rt::sys::env::Test::var_count(), 1);
            }
            assert_eq!(rt::sys::env::Test::var_count(), 1);
            assert!(
                (match rt::sys::env::var("OUTER") {
                    Some(v) => v == "1",
                    None => false,
                })
            );
            assert!(matches!(rt::sys::env::var("INNER"), None));
        }
        {
            let _layer_8 = rt::sys::env::Test::provide();

            assert_eq!(rt::sys::env::Test::var_count(), 0);
            assert!(matches!(rt::sys::env::var("OUTER"), None));
            Ok(())
        }
    });
}

// std/test/layers_tests.blood
#[test]
#[cfg(test)]
fn env_test_seeds_variables_arguments_and_host_name_from_memory() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::env::Test::provide();

        assert!(matches!(rt::sys::env::var("HOME"), None));
        rt::sys::env::Test::set("HOME", "/home/test");
        rt::sys::env::Test::set("TERM", "dumb");
        assert_eq!(rt::sys::env::Test::var_count(), 2);
        assert!(
            (match rt::sys::env::var("HOME") {
                Some(value) => value == "/home/test",
                None => false,
            })
        );
        rt::sys::env::Test::unset("TERM");
        assert!(rt::sys::env::Test::var_count() == 1 && matches!(rt::sys::env::var("TERM"), None));
        assert!(matches!(rt::sys::env::arg(0), None));
        rt::sys::env::Test::push_arg("--verbose");
        rt::sys::env::Test::push_arg("path");
        assert!(
            (match rt::sys::env::arg(0) {
                Some(value) => value == "--verbose",
                None => false,
            })
        );
        assert!(
            (match rt::sys::env::arg(1) {
                Some(value) => value == "path",
                None => false,
            })
        );
        assert!(matches!(rt::sys::env::arg(2), None));
        rt::sys::env::Test::push_arg_bytes(&[0xff]);
        assert!(
            (match rt::sys::env::arg(2) {
                Some(value) => value == "\u{fffd}",
                None => false,
            })
        );
        assert!(
            (match rt::sys::env::arg_bytes(2) {
                Some(raw) => raw.len() == 1 && (&raw)[0] == 0xff,
                None => false,
            })
        );
        assert_eq!(&*rt::sys::env::hostname()?, "test-host");
        rt::sys::env::Test::set_hostname("box");
        assert_eq!(&*rt::sys::env::hostname()?, "box");
        rt::sys::env::Test::clear_args();
        assert!(matches!(rt::sys::env::arg(0), None));
        Ok(())
    });
}

// std/test/layers_tests.blood
#[test]
#[cfg(test)]
fn clock_test_is_fixed_until_advanced_and_can_step_on_every_read() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::clock::Test::provide();

        assert!(rt::sys::clock::now() == 0 && rt::sys::clock::now() == 0);
        rt::sys::clock::Test::advance(rt::time::nanos(5));
        assert_eq!(rt::sys::clock::now(), 5);
        rt::sys::clock::Test::set_step(rt::time::nanos(2));
        assert_eq!(rt::sys::clock::Test::reading(), 5);
        assert!(
            rt::sys::clock::now() == 5 && rt::sys::clock::now() == 7 && rt::sys::clock::now() == 9
        );
        rt::sys::clock::Test::reset();
        assert!(rt::sys::clock::Test::reading() == 0 && rt::sys::clock::now() == 0);
        Ok(())
    });
}

// std/test/layers_tests.blood
#[test]
#[cfg(test)]
fn clock_test_wall_is_the_epoch_until_advanced_and_can_step_on_every_read() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::clock::Test::provide();

        assert_eq!(rt::sys::clock::wall().ns, 0);
        rt::sys::clock::Test::advance(rt::time::seconds(1));
        assert_eq!(rt::sys::clock::wall().ns, 1000000000);
        rt::sys::clock::Test::set_step(rt::time::nanos(500));
        assert!(rt::sys::clock::wall().ns == 1000000000 && rt::sys::clock::wall().ns == 1000000500);
        rt::sys::clock::Test::reset();
        assert!(rt::sys::clock::Test::reading() == 0 && rt::sys::clock::wall().ns == 0);
        Ok(())
    });
}

// std/test/layers_tests.blood
#[test]
#[cfg(test)]
fn clock_test_saturates_its_readings_and_clamps_wall_nanoseconds_at_std_i64_max() {
    rt::testing::check(|| {
        let max_d: Duration = Duration { ns: i64::MAX };
        {
            let _layer_1 = rt::sys::clock::Test::provide();

            // Two `i64.MAX` advances reach `u64.MAX - 1` without needing a separate `u64` op.
            // Two `i64.MAX` advances reach `u64.MAX - 1` without needing a separate `u64` op.
            rt::sys::clock::Test::advance(max_d);
            rt::sys::clock::Test::advance(max_d);
            assert!(
                rt::sys::clock::Test::reading() == u64::MAX - 1
                    && rt::sys::clock::now() == u64::MAX - 1
            );
            // A step past the u64 ceiling holds the reading instead of wrapping to zero.
            // A step past the u64 ceiling holds the reading instead of wrapping to zero.
            rt::sys::clock::Test::advance(rt::time::nanos(5));
            assert_eq!(rt::sys::clock::Test::reading(), u64::MAX);
            rt::sys::clock::Test::set_step(rt::time::nanos(2));
            assert!(rt::sys::clock::now() == u64::MAX && rt::sys::clock::now() == u64::MAX);
            rt::sys::clock::Test::reset();
            assert!(rt::sys::clock::Test::reading() == 0 && rt::sys::clock::now() == 0);
        }
        {
            let _layer_2 = rt::sys::clock::Test::provide();

            rt::sys::clock::Test::advance(max_d);
            rt::sys::clock::Test::advance(max_d);
            rt::sys::clock::Test::advance(rt::time::nanos(1));
            assert_eq!(rt::sys::clock::Test::reading(), u64::MAX);
            // Wall readings are signed: past `std.i64.MAX` the clock holds the latest stamp, never negative.
            // Wall readings are signed: past `std.i64.MAX` the clock holds the latest stamp, never negative.
            assert_eq!(rt::sys::clock::wall().ns, i64::MAX);
            rt::sys::clock::Test::set_step(rt::time::nanos(1));
            assert_eq!(rt::sys::clock::wall().ns, i64::MAX);
            rt::sys::clock::Test::reset();
            assert!(rt::sys::clock::Test::reading() == 0 && rt::sys::clock::wall().ns == 0);
            Ok(())
        }
    });
}

// std/test/layers_tests.blood
#[test]
#[cfg(test)]
fn clock_test_drives_timer_alongside_memfs_isolates_scopes_and_ignores_non_positive_advances() {
    rt::testing::check(|| {
        {
            let _layer_4 = rt::sys::clock::Test::provide();
            let _layer_5 = rt::sys::MemFs::provide();

            let timer = rt::Timer::start();
            rt::sys::clock::Test::advance(rt::time::seconds(5));
            assert_eq!(timer.elapsed_ms(), 5000);
            assert_eq!(rt::sys::clock::zone_offset(Timestamp { ns: 0 })?, 0);
            // Zero and negative durations leave the reading unchanged and clear the step.
            // Zero and negative durations leave the reading unchanged and clear the step.
            rt::sys::clock::Test::advance(Duration { ns: 0 });
            rt::sys::clock::Test::advance(Duration { ns: -50 });
            rt::sys::clock::sleep(Duration { ns: 0 });
            rt::sys::clock::sleep(Duration { ns: -50 });
            assert_eq!(rt::sys::clock::Test::reading(), 5_000_000_000);
            rt::sys::clock::Test::set_step(rt::time::nanos(7));
            rt::sys::clock::Test::set_step(Duration { ns: -1 });
            assert!(
                rt::sys::clock::now() == 5_000_000_000 && rt::sys::clock::now() == 5_000_000_000
            );
            rt::sys::clock::sleep(rt::time::seconds(1));
            assert_eq!(timer.elapsed_ms(), 6000);
            // An inner provide of another service shares the outer clock state.
            // An inner provide of another service shares the outer clock state.
            {
                let _layer_1 = rt::sys::MemFs::provide();

                rt::sys::clock::Test::advance(rt::Duration {
                    ns: 250 * 1_000_000,
                });
                assert_eq!(rt::sys::clock::now(), 6_250_000_000);
            }
            assert_eq!(rt::sys::clock::now(), 6_250_000_000);
            // Shadowing Clock alone keeps TestControl wired to the outer Clock.Test state.
            // Shadowing Clock alone keeps TestControl wired to the outer Clock.Test state.
            {
                let _layer_2 = rt::OffsetTenClock::provide();

                assert_eq!(rt::sys::clock::now(), 6_250_000_010);
                rt::sys::clock::Test::advance(rt::time::nanos(5));
                assert_eq!(rt::sys::clock::now(), 6_250_000_015);
            }
            assert_eq!(rt::sys::clock::now(), 6_250_000_005);
            // A nested provide of Clock.Test starts fresh at 0 and restores the outer clock on exit.
            // A nested provide of Clock.Test starts fresh at 0 and restores the outer clock on exit.
            {
                let _layer_3 = rt::sys::clock::Test::provide();

                assert_eq!(rt::sys::clock::now(), 0);
                rt::sys::clock::Test::advance(rt::time::seconds(2));
                assert_eq!(rt::sys::clock::now(), 2_000_000_000);
            }
            assert_eq!(rt::sys::clock::now(), 6_250_000_005);
        }
        {
            let _layer_6 = rt::sys::clock::Test::provide();

            assert_eq!(rt::sys::clock::now(), 0);
            Ok(())
        }
    });
}

// std/test/layers_tests.blood
#[test]
#[cfg(test)]
fn clock_fixed_stays_at_zero_across_now_wall_zone_offset_and_sleep() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::clock::Fixed::provide();

        assert_eq!(rt::sys::clock::now(), 0);
        assert_eq!(rt::sys::clock::wall().ns, 0);
        assert_eq!(rt::sys::clock::zone_offset(Timestamp { ns: 123 })?, 0);
        rt::sys::clock::sleep(rt::time::seconds(10));
        assert_eq!(rt::sys::clock::now(), 0);
        assert_eq!(rt::sys::clock::wall().ns, 0);
        Ok(())
    });
}
