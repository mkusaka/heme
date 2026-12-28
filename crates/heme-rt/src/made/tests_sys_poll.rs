//! Translated from `std.tests.sys_poll`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn test_poll_registers_reports_what_a_test_says_is_ready_and_refills_its_list_in_place() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::poll::Test::provide();

        let mut p: Poller = rt::sys::poll::open()?;
        rt::sys::poll::register(
            &mut p,
            11,
            Token { raw: 1 },
            rt::Interest::of(InterestFlag::Readable),
        )?;
        rt::sys::poll::register(
            &mut p,
            12,
            Token { raw: 2 },
            rt::Interest::of(InterestFlag::Writable),
        )?;
        assert_eq!(rt::sys::test_poll_count(&p), 2);
        assert!(rt::sys::test_poll_registered(&p, 11) && rt::sys::test_poll_registered(&p, 12));
        assert!(!rt::sys::test_poll_registered(&p, 13));
        assert!(
            (match 'try_1: {
                match rt::sys::poll::register(
                    &mut p,
                    11,
                    Token { raw: 3 },
                    rt::Interest::of(InterestFlag::Readable),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Exists,
            })
        );
        let mut out: Vec<PollEvent> = Vec::with_capacity(4);
        let reserved: u64 = heap_allocs();
        let quiet: u64 = rt::sys::poll::wait(&mut p, &mut out, Some(1000000))?;
        assert!(quiet == 0 && out.is_empty());
        assert_eq!(heap_allocs(), reserved);
        assert!(matches!(rt::sys::test_poll_last_timeout(&p), Some(_)));
        assert_eq!(rt::sys::test_poll_waits(&p), 1);
        rt::sys::test_poll_ready(&mut p, 12, rt::ReadySet::of(Ready::Writable))?;
        let one: u64 = rt::sys::poll::wait(&mut p, &mut out, Some(1000000))?;
        assert!(one == 1 && out.len() == 1);
        assert!(
            out[0].token.raw == 2
                && out[0].writable
                && !out[0].readable
                && !out[0].hangup
                && !out[0].error
        );
        let once: u64 = rt::sys::poll::wait(&mut p, &mut out, Some(1000000))?;
        assert!(once == 0 && out.is_empty());
        rt::sys::poll::close(&mut p)?;
        assert!(
            (match 'try_2: {
                match rt::sys::poll::wait(&mut p, &mut out, None) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            })
        );
        rt::sys::poll::close(&mut p)?;
        rt::sys::caller_open_register_wait()?;
        Ok(())
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn test_poll_modify_replaces_the_token_a_descriptor_reports() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::poll::Test::provide();

        let mut p: Poller = rt::sys::poll::open()?;
        rt::sys::poll::register(
            &mut p,
            31,
            Token { raw: 1 },
            rt::Interest::of(InterestFlag::Readable),
        )?;
        rt::sys::poll::modify(
            &mut p,
            31,
            Token { raw: 2 },
            rt::Interest::of(InterestFlag::Readable).with(InterestFlag::Writable),
        )?;
        rt::sys::test_poll_ready(&mut p, 31, rt::ReadySet::of(Ready::Writable))?;
        let mut out: Vec<PollEvent> = Vec::with_capacity(4);
        let n: u64 = rt::sys::poll::wait(&mut p, &mut out, None)?;
        assert!(n == 1 && out[0].token.raw == 2 && out[0].writable);
        assert!(matches!(rt::sys::test_poll_last_timeout(&p), None));
        rt::sys::poll::close(&mut p)?;
        Ok(())
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn test_poll_reports_a_hangup_and_deregister_forgets_a_descriptor_twice_over() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::poll::Test::provide();

        let mut p: Poller = rt::sys::poll::open()?;
        rt::sys::poll::register(
            &mut p,
            21,
            Token { raw: 9 },
            rt::Interest::of(InterestFlag::Readable),
        )?;
        rt::sys::test_poll_ready(
            &mut p,
            21,
            rt::ReadySet::of(Ready::Readable).with(Ready::Hangup),
        )?;
        let mut out: Vec<PollEvent> = Vec::with_capacity(4);
        let n: u64 = rt::sys::poll::wait(&mut p, &mut out, None)?;
        assert!(n == 1 && out[0].hangup && out[0].readable && out[0].token.raw == 9);
        assert!(
            (match 'try_1: {
                match rt::sys::test_poll_ready(&mut p, 22, rt::ReadySet::of(Ready::Readable)) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::NotFound,
            })
        );
        rt::sys::poll::deregister(&mut p, 21)?;
        rt::sys::poll::deregister(&mut p, 21)?;
        assert!(!rt::sys::test_poll_registered(&p, 21) && rt::sys::test_poll_count(&p) == 0);
        assert!(
            (match 'try_2: {
                match rt::sys::poll::modify(
                    &mut p,
                    21,
                    Token { raw: 9 },
                    rt::Interest::of(InterestFlag::Readable),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::NotFound,
            })
        );
        rt::sys::poll::close(&mut p)?;
        Ok(())
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn interest_bits_and_a_nanosecond_timeout_become_the_kernel_s_shapes() {
    rt::testing::check(|| {
        let read_edge: Interest = rt::Interest::of(InterestFlag::Readable).with(InterestFlag::Edge);
        assert!(
            read_edge.contains(InterestFlag::Readable) && read_edge.contains(InterestFlag::Edge)
        );
        assert!(
            !read_edge.contains(InterestFlag::Writable)
                && !rt::Interest::empty().contains(InterestFlag::Readable)
        );
        assert_eq!(
            rt::sys::epoll_flags(read_edge),
            (rt::os::EPOLLIN | rt::os::EPOLLRDHUP | rt::os::EPOLLET)
        );
        assert_eq!(
            rt::sys::epoll_flags(rt::Interest::of(InterestFlag::Writable)),
            rt::os::EPOLLOUT
        );
        assert_eq!(rt::sys::poll_timeout_ms(None), -1);
        assert_eq!(rt::sys::poll_timeout_ms(Some(0)), 0);
        assert_eq!(rt::sys::poll_timeout_ms(Some(1000000)), 1);
        assert_eq!(rt::sys::poll_timeout_ms(Some(1000001)), 2);
        assert_eq!(
            rt::sys::poll_timeout_ms(Some(18446744073709551615)),
            2147483647
        );
        let mut timespec: Timespec = Timespec { sec: 0, nsec: 0 };
        if let Some(value) = rt::sys::poll_timespec(Some(2500000000)) {
            timespec = value;
        }
        assert!(timespec.sec == 2 && timespec.nsec == 500000000);
        assert!(matches!(rt::sys::poll_timespec(None), None));
        // Darwin's kevent64 fails EINVAL from 2^31 seconds on, so longer asks cap just below it.
        // Darwin's kevent64 fails EINVAL from 2^31 seconds on, so longer asks cap just below it.
        for &ns in [2147483647999999999u64, 2147483648000000000, u64::MAX].iter() {
            let mut capped: Timespec = Timespec { sec: 0, nsec: 0 };
            if let Some(value) = rt::sys::poll_timespec(Some(ns)) {
                capped = value;
            }
            assert!(capped.sec == 2147483647 && capped.nsec == 999999999);
        }
        Ok(())
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn system_poll_accepts_a_u64_max_timeout_and_still_reports_a_ready_descriptor() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::poll::Live::provide();

        let mut ends: PollTestFdPair = PollTestFdPair {
            read_fd: -1,
            write_fd: -1,
        };
        let made: i32 = rt::raw::sys::poll_test_pipe_sys::pipe(&mut ends)?;
        assert_eq!(made, 0);
        let mut p: Poller = rt::sys::poll::open()?;
        rt::sys::poll::register(
            &mut p,
            ends.read_fd,
            Token { raw: 9 },
            rt::Interest::of(InterestFlag::Readable),
        )?;
        let wrote: i64 = rt::raw::sys::poll_test_pipe_sys::pipe_write(
            ends.write_fd,
            PollTestByte { byte: 1 },
            1,
        )?;
        assert_eq!(wrote, 1);
        let mut out: Vec<PollEvent> = Vec::with_capacity(4);
        assert_eq!(rt::sys::poll::wait(&mut p, &mut out, Some(u64::MAX))?, 1);
        assert!(out[0].token.raw == 9 && out[0].readable);
        assert_eq!(
            rt::sys::poll::wait(&mut p, &mut out, Some(2147483648000000000))?,
            1
        );
        rt::sys::poll::deregister(&mut p, ends.read_fd)?;
        rt::sys::poll::close(&mut p)?;
        let a: i32 = rt::raw::sys::poll_test_pipe_sys::pipe_close(ends.write_fd)?;
        let b: i32 = rt::raw::sys::poll_test_pipe_sys::pipe_close(ends.read_fd)?;
        assert!(a == 0 && b == 0);
        Ok(())
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn one_epoll_entry_is_three_words_on_x86_64_and_four_with_data_at_word_two_on_arm64() {
    rt::testing::check(|| {
        let small: EpollShape = EpollShape {
            stride: 3,
            data_word: 1,
        };
        let packed: EpollEntry = rt::sys::ep_entry(small, 1, 0x0000_0001_0000_0002);
        assert!(
            packed.words[0] == 1
                && packed.words[1] == 2
                && packed.words[2] == 1
                && packed.words[3] == 0
        );
        let wide: EpollShape = EpollShape {
            stride: 4,
            data_word: 2,
        };
        let padded: EpollEntry = rt::sys::ep_entry(wide, 1, 0x0000_0001_0000_0002);
        assert!(
            padded.words[0] == 1
                && padded.words[1] == 0
                && padded.words[2] == 2
                && padded.words[3] == 1
        );
        let readable: PollEvent = rt::sys::epoll_event_of(77, rt::os::EPOLLRDHUP | rt::os::EPOLLIN);
        assert!(
            readable.token.raw == 77
                && readable.readable
                && readable.hangup
                && !readable.writable
                && !readable.error
        );
        // An errored descriptor is ready both ways, as `EV_ERROR` reads on Darwin: a read or a write
        // returns the error at once instead of blocking.
        // An errored descriptor is ready both ways, as `EV_ERROR` reads on Darwin: a read or a write
        // returns the error at once instead of blocking.
        let failed: PollEvent = rt::sys::epoll_event_of(78, rt::os::EPOLLERR);
        assert!(
            failed.token.raw == 78
                && failed.error
                && !failed.hangup
                && failed.readable
                && failed.writable
        );
        Ok(())
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn system_poll_wakes_on_a_real_pipe_times_out_when_it_drains_and_reports_the_hangup() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::poll::Live::provide();

        let mut ends: PollTestFdPair = PollTestFdPair {
            read_fd: -1,
            write_fd: -1,
        };
        let made: i32 = rt::raw::sys::poll_test_pipe_sys::pipe(&mut ends)?;
        assert!(made == 0 && ends.read_fd >= 0 && ends.write_fd >= 0);
        let mut p: Poller = rt::sys::poll::open()?;
        rt::sys::poll::register(
            &mut p,
            ends.read_fd,
            Token { raw: 7 },
            rt::Interest::of(InterestFlag::Readable),
        )?;
        let byte: PollTestByte = PollTestByte { byte: 120 };
        let wrote: i64 = rt::raw::sys::poll_test_pipe_sys::pipe_write(ends.write_fd, byte, 1)?;
        assert_eq!(wrote, 1);
        let mut out: Vec<PollEvent> = Vec::with_capacity(4);
        let reserved: u64 = heap_allocs();
        let lit: u64 = rt::sys::poll::wait(&mut p, &mut out, Some(2000000000))?;
        assert!(lit == 1 && out.len() == 1);
        assert_eq!(heap_allocs(), reserved);
        assert!(out[0].token.raw == 7 && out[0].readable && !out[0].hangup && !out[0].error);
        let mut drained: PollTestByte = PollTestByte { byte: 0 };
        let got: i64 = rt::raw::sys::poll_test_pipe_sys::pipe_read(ends.read_fd, &mut drained, 1)?;
        assert!(got == 1 && drained.byte == 120);
        let started: u64 = now_ns();
        let quiet: u64 = rt::sys::poll::wait(&mut p, &mut out, Some(1000000))?;
        let waited: u64 = now_ns() - started;
        assert!(quiet == 0 && out.is_empty());
        assert!(waited >= 500000);
        let shut: i32 = rt::raw::sys::poll_test_pipe_sys::pipe_close(ends.write_fd)?;
        assert_eq!(shut, 0);
        let hup: u64 = rt::sys::poll::wait(&mut p, &mut out, Some(2000000000))?;
        assert!(hup == 1 && out[0].hangup && out[0].token.raw == 7);
        rt::sys::poll::deregister(&mut p, ends.read_fd)?;
        rt::sys::poll::close(&mut p)?;
        let shut_read: i32 = rt::raw::sys::poll_test_pipe_sys::pipe_close(ends.read_fd)?;
        assert_eq!(shut_read, 0);
        Ok(())
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn darwin_modify_delete_code_returns_enoent_only_when_neither_filter_existed() {
    rt::testing::check(|| {
        assert_eq!(rt::sys::darwin_modify_delete_code(0, 0), 0);
        assert_eq!(rt::sys::darwin_modify_delete_code(0, libc::ENOENT), 0);
        assert_eq!(rt::sys::darwin_modify_delete_code(libc::ENOENT, 0), 0);
        assert_eq!(
            rt::sys::darwin_modify_delete_code(libc::ENOENT, libc::ENOENT),
            libc::ENOENT
        );
        assert_eq!(
            rt::sys::darwin_modify_delete_code(libc::EBADF, libc::ENOENT),
            libc::EBADF
        );
        assert_eq!(
            rt::sys::darwin_modify_delete_code(libc::ENOENT, libc::EBADF),
            libc::EBADF
        );
        Ok(())
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn system_poll_modify_on_unregistered_descriptor_fails_notfound() {
    rt::testing::check(|| {
        let _layer_7 = rt::sys::poll::Live::provide();

        let mut ends = PollTestFdPair {
            read_fd: -1,
            write_fd: -1,
        };
        let _ = rt::raw::sys::poll_test_pipe_sys::pipe(&mut ends)?;
        let end_1__ = 'defer_1: {
            let mut p: Poller = match rt::sys::poll::open() {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let end_2__ = {
                let not_found: bool = match 'try_3: {
                    match rt::sys::poll::modify(
                        &mut p,
                        ends.read_fd,
                        Token { raw: 7 },
                        rt::Interest::of(InterestFlag::Readable),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::NotFound,
                };
                assert!(not_found);
                Ok(())
            };
            let _ = match 'try_4: {
                match rt::sys::poll::close(&mut p) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            end_2__
        };
        {
            let _ = match 'try_5: {
                match rt::raw::sys::poll_test_pipe_sys::pipe_close(ends.read_fd) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(0i32)
            } {
                Ok(v) => v,
                Err(Errno { .. }) => 0,
            };
            let _ = match 'try_6: {
                match rt::raw::sys::poll_test_pipe_sys::pipe_close(ends.write_fd) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                Ok(0i32)
            } {
                Ok(v) => v,
                Err(Errno { .. }) => 0,
            };
        }
        end_1__
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn system_poll_close_marks_poller_spent_even_when_close_2_fails_ebadf() {
    rt::testing::check(|| {
        {
            let _layer_3 = rt::sys::poll::Live::provide();

            let layout: EpollLayout = rt::os::epoll_layout(rt::os::host_cpu());
            let mut p: Poller = Poller {
                fd: 999999,
                shape: EpollShape {
                    stride: layout.stride as u8,
                    data_word: layout.data_at as u8,
                },
                regs: Vec::new(),
                waits: 0,
                last_timeout: None,
                darwin_regs: rt::Map::new(),
                test_tag: None,
                wake_cell: 0,
                wait_mode: LinuxWaitMode::Pwait2,
                win_fds: Vec::new(),
                win_meta: Vec::new(),
                win_cursor: 0,
                interrupted: false,
                timed_out_ns: None,
            };
            let first_err: Option<IoKind> = match 'try_1: {
                match rt::sys::poll::close(&mut p) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => Some(kind),
            };
            assert!(matches!(first_err, Some(IoKind::Other(code)) if code == libc::EBADF));
            assert_eq!(p.fd, rt::sys::CLOSED_QUEUE);
            // Second close must be a no-op, not another close(999999).
            // Second close must be a no-op, not another close(999999).
            rt::sys::poll::close(&mut p)?;
            let mut out: Vec<PollEvent> = Vec::with_capacity(2);
            let after: Option<IoKind> = match 'try_2: {
                let _ = match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => Some(kind),
            };
            assert!(matches!(after, Some(IoKind::Invalid)));
            Ok(())
        }
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn keventbatch64_layout_evfilt_user_builders_and_pwait2_fallback_predicates() {
    rt::testing::check(|| {
        assert_eq!(rt::sys::POLL_BATCH, 64);
        assert_eq!(std::mem::size_of::<Kevent64>() as u64, 48);
        assert_eq!(std::mem::align_of::<Kevent64>() as u64, 8);
        assert_eq!(std::mem::size_of::<KeventBatch8>() as u64, 384);
        assert_eq!(std::mem::size_of::<KeventBatch64>() as u64, 3072);
        assert_eq!(std::mem::align_of::<KeventBatch64>() as u64, 8);
        assert_eq!(rt::os::EVFILT_USER, -10);
        assert_eq!(rt::os::NOTE_FFNOP, 0);
        assert_eq!(rt::os::NOTE_TRIGGER, 16777216);
        assert_eq!(rt::os::SYS_EPOLL_PWAIT2, 441);
        assert_eq!(rt::os::LINUX_SIGSET_BYTES, 8);
        assert_eq!(rt::os::EFD_CLOEXEC, rt::os::O_CLOEXEC);
        assert_eq!(rt::os::EFD_NONBLOCK, rt::os::O_NONBLOCK);
        assert_eq!(
            rt::os::EFD_NONBLOCK_CLOEXEC,
            (rt::os::O_CLOEXEC | rt::os::O_NONBLOCK)
        );
        let tok = Token {
            raw: 0x1234_5678_9ABC_DEF0,
        };
        let reg = rt::sys::darwin_wake_register_change(tok);
        assert_eq!(reg.filter, rt::os::EVFILT_USER);
        assert_eq!(reg.flags, (rt::os::EV_ADD | rt::os::EV_CLEAR));
        assert_eq!(reg.fflags, rt::os::NOTE_FFNOP);
        assert_eq!(reg.udata, tok.raw);
        let trig = rt::sys::darwin_wake_trigger_change(tok);
        assert_eq!(trig.filter, rt::os::EVFILT_USER);
        assert_eq!(trig.flags, 0);
        assert_eq!(trig.fflags, rt::os::NOTE_TRIGGER);
        assert_eq!(trig.udata, tok.raw);
        let ev = rt::sys::kevent_event_of(trig);
        assert!(ev.token == tok && ev.readable && !ev.writable && !ev.hangup && !ev.error);
        assert!(rt::sys::is_pwait2_unsupported(libc::ENOSYS));
        assert!(rt::sys::is_pwait2_unsupported(libc::EPERM));
        assert!(!rt::sys::is_pwait2_unsupported(libc::EINTR));
        assert!(!rt::sys::is_pwait2_unsupported(libc::EINVAL));
        assert!(!rt::sys::is_pwait2_unsupported(libc::EBADF));
        assert_eq!(rt::sys::poll_timeout_ms(Some(1)), 1);
        assert_eq!(rt::sys::poll_timeout_ms(Some(150000)), 1);
        Ok(())
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn a_failed_kernel_wake_releases_the_pending_bit_and_allows_another_send() {
    rt::testing::check(|| {
        let cell = rt::sys::wake_cell_new_win(rt::sys::WAKE_NO_SOCK, rt::sys::WAKE_NO_SOCK, 42);
        let end_1__ = {
            let w = rt::sys::waker_make(cell);
            let end_2__ = {
                w.wake();
                assert_eq!(
                    rt::rt::atomic_load_at::<u64>(
                        cell + rt::sys::WAKE_OFF_STATE,
                        rt::sync::Ordering::Acquire
                    ),
                    rt::sys::WAKE_STATE_RETRY
                );
                w.wake();
                assert_eq!(w.signal_count(), 2);
                assert_eq!(
                    rt::rt::atomic_load_at::<u64>(
                        cell + rt::sys::WAKE_OFF_STATE,
                        rt::sync::Ordering::Acquire
                    ),
                    rt::sys::WAKE_STATE_RETRY
                );
                // A drain may belong to a later successful wake that raced failure cleanup.
                // A drain may belong to a later successful wake that raced failure cleanup.
                assert!(rt::sys::wake_consume(cell));
                assert!(!rt::sys::wake_consume(cell));
                Ok(())
            };
            w.release();
            end_2__
        };
        rt::sys::wake_cell_dec(cell);
        end_1__
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn poll_test_deterministic_waker_coalesces_combines_with_fd_events_and_seals_on_close() {
    rt::testing::check(|| {
        {
            let _layer_7 = rt::sys::poll::Test::provide();

            let mut p: Poller = rt::sys::poll::open()?;
            assert_eq!(rt::sys::test_poll_wake_signals(&p), 0);
            let tok = rt::sys::WAKE_TOKEN;
            let w: Waker = p.waker(tok)?;
            let end_1__ = 'defer_1: {
                rt::sys::assert_portable_shareable(&w);
                assert!(w.token() == tok && !w.is_closed() && w.signal_count() == 0);
                // Requesting the same token shares the existing cell; a different token fails Exists.
                // Requesting the same token shares the existing cell; a different token fails Exists.
                let w_same: Waker = match p.waker(tok) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let end_2__ = 'defer_2: {
                    assert!(w_same.token() == tok);
                    let diff_exists: bool = match 'try_3: {
                        let bad = match p.waker(Token { raw: 42 }) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        bad.release();
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, .. }) => kind == IoKind::Exists,
                    };
                    assert!(diff_exists);
                    // 1000 repeated wakes before wait coalesce into 1 signal and 1 PollEvent with 0 allocs.
                    // 1000 repeated wakes before wait coalesce into 1 signal and 1 PollEvent with 0 allocs.
                    let mut out: Vec<PollEvent> = Vec::with_capacity(8);
                    let reserved: u64 = heap_allocs();
                    for _i in 0u64..500 {
                        w.wake();
                        w_same.wake();
                    }
                    assert!(w.signal_count() == 1 && rt::sys::test_poll_wake_signals(&p) == 1);
                    let n1: u64 = match rt::sys::poll::wait(&mut p, &mut out, Some(5000000000)) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    assert!(n1 == 1 && out.len() == 1);
                    assert!(
                        out[0].token == tok
                            && out[0].readable
                            && !out[0].writable
                            && !out[0].hangup
                            && !out[0].error
                    );
                    assert_eq!(heap_allocs(), reserved);
                    // Next wait sees nothing until another wake.
                    // Next wait sees nothing until another wake.
                    let n2: u64 = match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    assert!(n2 == 0 && out.is_empty());
                    // Wake combined with a ready mock fd reports both events cleanly.
                    // Wake combined with a ready mock fd reports both events cleanly.
                    match rt::sys::poll::register(
                        &mut p,
                        55,
                        Token { raw: 55 },
                        rt::Interest::of(InterestFlag::Readable),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    match rt::sys::test_poll_ready(&mut p, 55, rt::ReadySet::of(Ready::Readable)) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let w_clone: Waker = w.share();
                    let end_5__ = 'defer_5: {
                        w_clone.wake();
                        assert_eq!(w.signal_count(), 2);
                        let n3: u64 = match rt::sys::poll::wait(&mut p, &mut out, None) {
                            Ok(v) => v,
                            Err(e) => break 'defer_5 Err(e.into()),
                        };
                        assert!(n3 == 2 && out[0].token == tok && out[1].token.raw == 55);
                        // Closing the poller marks all wakers closed; further wakes are no-ops.
                        // Closing the poller marks all wakers closed; further wakes are no-ops.
                        match rt::sys::poll::close(&mut p) {
                            Ok(v) => v,
                            Err(e) => break 'defer_5 Err(e.into()),
                        };
                        assert!(w.is_closed() && w_same.is_closed() && w_clone.is_closed());
                        w.wake();
                        assert_eq!(w.signal_count(), 2);
                        let after_close: bool = match 'try_6: {
                            let bad = match p.waker(tok) {
                                Ok(v) => v,
                                Err(e) => break 'try_6 Err(e),
                            };
                            bad.release();
                            Ok(false)
                        } {
                            Ok(v) => v,
                            Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                        };
                        assert!(after_close);
                        Ok(())
                    };
                    w_clone.release();
                    end_5__
                };
                w_same.release();
                end_2__
            };
            w.release();
            end_1__
        }
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn system_poll_coalesces_1000_wakes_into_1_kernel_signal_with_zero_warm_allocations() {
    rt::testing::check(|| {
        {
            let _layer_5 = rt::sys::poll::Live::provide();

            let low_before: i32 = {
                let probe_before: Fd = rt::os::open("/dev/null", rt::os::O_RDONLY, 0)?;
                let raw: i32 = probe_before.raw;
                rt::os::close(probe_before)?;
                raw
            };
            let mut p: Poller = rt::sys::poll::open()?;
            let tok = Token { raw: 9001 };
            let w: Waker = p.waker(tok)?;
            let end_1__ = 'defer_1: {
                let mut out: Vec<PollEvent> = Vec::with_capacity(8);
                // Internal Linux eventfd cannot be tampered with through register/modify/deregister.
                // Internal Linux eventfd cannot be tampered with through register/modify/deregister.
                if cfg!(target_os = "linux") {
                    let efd: i32 = rt::sys::wake_cell_fd(p.wake_cell);
                    assert!(efd >= 0);
                    let mod_refused: bool = match 'try_2: {
                        match rt::sys::poll::modify(
                            &mut p,
                            efd,
                            Token { raw: 1 },
                            rt::Interest::of(InterestFlag::Readable),
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                    };
                    let del_refused: bool = match 'try_3: {
                        match rt::sys::poll::deregister(&mut p, efd) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                    };
                    assert!(mod_refused && del_refused);
                }
                let reserved: u64 = heap_allocs();
                for _i in 0u64..1000 {
                    w.wake();
                }
                assert_eq!(w.signal_count(), 1);
                let n1: u64 = match rt::sys::poll::wait(&mut p, &mut out, Some(1000000000)) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(
                    n1 == 1
                        && out[0].token == tok
                        && out[0].readable
                        && !out[0].writable
                        && !out[0].hangup
                        && !out[0].error
                );
                let n2: u64 = match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(n2, 0);
                assert_eq!(heap_allocs(), reserved);
                // Second cycle re-arms cleanly.
                // Second cycle re-arms cleanly.
                w.wake();
                w.wake();
                assert_eq!(w.signal_count(), 2);
                let n3: u64 = match rt::sys::poll::wait(&mut p, &mut out, Some(1000000000)) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(n3 == 1 && out[0].token == tok);
                match rt::sys::poll::close(&mut p) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(w.is_closed());
                w.wake();
                assert_eq!(w.signal_count(), 2);
                // Both epoll/kqueue and eventfd are closed with zero FD leak.
                // Both epoll/kqueue and eventfd are closed with zero FD leak.
                let low_after: i32 = {
                    let probe_after: Fd = match rt::os::open("/dev/null", rt::os::O_RDONLY, 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let raw: i32 = probe_after.raw;
                    match rt::os::close(probe_after) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    raw
                };
                assert_eq!(low_after, low_before);
                Ok(())
            };
            w.release();
            end_1__
        }
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn system_poll_cross_thread_waker_wake_unblocks_5s_poll_wait_in_under_5ms() {
    rt::testing::check(|| {
        {
            let _layer_20 = rt::sys::poll::Live::provide();

            let mut p: Poller = rt::sys::poll::open()?;
            let end_1__ = 'defer_1: {
                let w: Waker = match p.waker(rt::sys::WAKE_TOKEN) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let end_2__ = 'defer_2: {
                    let mut out: Vec<PollEvent> = Vec::with_capacity(8);
                    // Note: PoolTasks.fork only wakes a parked worker when a second job is queued (`b > t`),
                    // so each blocking `Poll.wait` pairs its waker `fork` with a companion no-op `fork`.
                    // Warm up the pool once so first-thread spawn does not skew wake latency.
                    // Note: PoolTasks.fork only wakes a parked worker when a second job is queued (`b > t`),
                    // so each blocking `Poll.wait` pairs its waker `fork` with a companion no-op `fork`.
                    // Warm up the pool once so first-thread spawn does not skew wake latency.
                    let mut warm_ok: bool = false;
                    rt::tasks::scope(|scope_3__| {
                        let wt = {
                            let w = &w;
                            scope_3__.fork(move || -> Result<_, std::convert::Infallible> {
                                {
                                    w.wake();
                                    Ok(())
                                }
                            })
                        };
                        let wk = scope_3__
                            .fork(move || -> Result<_, std::convert::Infallible> { Ok(()) });
                        warm_ok = match 'try_4: {
                            let n = match rt::sys::poll::wait(&mut p, &mut out, Some(5000000000)) {
                                Ok(v) => v,
                                Err(e) => break 'try_4 Err(e),
                            };
                            Ok(n == 1)
                        } {
                            Ok(v) => v,
                            Err(IoError { .. }) => false,
                        };
                        let _ = wk.join();
                        let _ = wt.join();
                    });
                    assert!(warm_ok);
                    // Borrowed `w` across `fork` (`Shareable` proof): unblock a 5 s wait in < 5 ms,
                    // verifying release/acquire visibility of `payload` across the Dekker fence.
                    // Borrowed `w` across `fork` (`Shareable` proof): unblock a 5 s wait in < 5 ms,
                    // verifying release/acquire visibility of `payload` across the Dekker fence.
                    let armed = rt::Atomic::new(0);
                    let wake_ts = rt::Atomic::new(0);
                    let payload = rt::Atomic::new(0);
                    let start_ns: u64 = now_ns();
                    let mut done_ns: u64 = 0;
                    let mut got_n: u64 = 0;
                    rt::tasks::scope(|scope_5__| {
                        let t = {
                            let armed = &armed;
                            let payload = &payload;
                            let w = &w;
                            let wake_ts = &wake_ts;
                            scope_5__.fork(move || -> Result<_, std::convert::Infallible> {
                                loop {
                                    if rt::Atomic::load(armed, rt::sync::Ordering::Acquire) != 0 {
                                        break;
                                    }
                                }
                                let wait_until: u64 = now_ns() + 500000;
                                loop {
                                    if now_ns() >= wait_until {
                                        break;
                                    }
                                }
                                rt::Atomic::store(
                                    payload,
                                    0xCAFE_BABE,
                                    rt::sync::Ordering::Release,
                                );
                                rt::Atomic::store(wake_ts, now_ns(), rt::sync::Ordering::Release);
                                w.wake();
                                Ok(())
                            })
                        };
                        let kick = scope_5__
                            .fork(move || -> Result<_, std::convert::Infallible> { Ok(()) });
                        rt::Atomic::store(&armed, 1, rt::sync::Ordering::Release);
                        got_n = match rt::sys::poll::wait(&mut p, &mut out, Some(5000000000)) {
                            Ok(v) => v,
                            Err(IoError { .. }) => 0,
                        };
                        done_ns = now_ns();
                        let _ = kick.join();
                        let _ = t.join();
                    });
                    let t_wake: u64 = rt::Atomic::into_inner(wake_ts);
                    let seen_payload: u64 = rt::Atomic::into_inner(payload);
                    let _ = rt::Atomic::into_inner(armed);
                    assert!(got_n == 1 && out.len() == 1);
                    assert!(
                        out[0].token == rt::sys::WAKE_TOKEN && out[0].readable && !out[0].writable
                    );
                    assert_eq!(seen_payload, 0xCAFE_BABE);
                    let latency_ns: u64 = if done_ns > t_wake {
                        done_ns - t_wake
                    } else {
                        0
                    };
                    assert!(latency_ns < 5000000);
                    assert!((done_ns - start_ns) < 1000000000);
                    // Drained cleanly: immediate poll sees 0 events.
                    // Drained cleanly: immediate poll sees 0 events.
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    // 4-thread concurrent wake coalescing storm + live close barrier safety.
                    // 4-thread concurrent wake coalescing storm + live close barrier safety.
                    let sig_before: u64 = w.signal_count();
                    let w2: Waker = w.share();
                    let end_8__ = 'defer_8: {
                        rt::tasks::scope(|scope_9__| {
                            let s1 = {
                                let w = &w;
                                scope_9__.fork(move || -> Result<_, std::convert::Infallible> {
                                    for _k in 0u64..250 {
                                        w.wake();
                                    }
                                    Ok(())
                                })
                            };
                            let s2 = {
                                let w2 = &w2;
                                scope_9__.fork(move || -> Result<_, std::convert::Infallible> {
                                    for _k in 0u64..250 {
                                        w2.wake();
                                    }
                                    Ok(())
                                })
                            };
                            let s3 = {
                                let w = &w;
                                scope_9__.fork(move || -> Result<_, std::convert::Infallible> {
                                    for _k in 0u64..250 {
                                        w.wake();
                                    }
                                    Ok(())
                                })
                            };
                            let s4 = {
                                let w2 = &w2;
                                scope_9__.fork(move || -> Result<_, std::convert::Infallible> {
                                    for _k in 0u64..250 {
                                        w2.wake();
                                    }
                                    Ok(())
                                })
                            };
                            let _ = s1.join();
                            let _ = s2.join();
                            let _ = s3.join();
                            let _ = s4.join();
                        });
                        // All 1000 concurrent wakes across 4 threads coalesce into exactly 1 kernel signal!
                        // All 1000 concurrent wakes across 4 threads coalesce into exactly 1 kernel signal!
                        assert_eq!(w.signal_count(), sig_before + 1);
                        assert_eq!(
                            match rt::sys::poll::wait(&mut p, &mut out, Some(1000000000)) {
                                Ok(v) => v,
                                Err(e) => break 'defer_8 Err(e.into()),
                            },
                            1
                        );
                        assert_eq!(
                            match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                                Ok(v) => v,
                                Err(e) => break 'defer_8 Err(e.into()),
                            },
                            0
                        );
                        // Now close the Poller concurrently while worker threads hammer `w2.wake()`.
                        // Now close the Poller concurrently while worker threads hammer `w2.wake()`.
                        let storm_started = rt::Atomic::new(0);
                        let mut close_ok: bool = false;
                        rt::tasks::scope(|scope_14__| {
                            let c1 = {
                                let storm_started = &storm_started;
                                let w2 = &w2;
                                scope_14__.fork(move || -> Result<_, std::convert::Infallible> {
                                    let _ = rt::Atomic::fetch_add(
                                        storm_started,
                                        1,
                                        rt::sync::Ordering::AcqRel,
                                    );
                                    for _k in 0u64..250 {
                                        w2.wake();
                                    }
                                    Ok(())
                                })
                            };
                            let c2 = {
                                let storm_started = &storm_started;
                                let w = &w;
                                scope_14__.fork(move || -> Result<_, std::convert::Infallible> {
                                    let _ = rt::Atomic::fetch_add(
                                        storm_started,
                                        1,
                                        rt::sync::Ordering::AcqRel,
                                    );
                                    for _k in 0u64..250 {
                                        w.wake();
                                    }
                                    Ok(())
                                })
                            };
                            loop {
                                if rt::Atomic::load(&storm_started, rt::sync::Ordering::Acquire)
                                    != 0
                                {
                                    break;
                                }
                            }
                            close_ok = match 'try_18: {
                                match rt::sys::poll::close(&mut p) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_18 Err(e),
                                };
                                Ok(true)
                            } {
                                Ok(v) => v,
                                Err(IoError { .. }) => false,
                            };
                            let _ = c1.join();
                            let _ = c2.join();
                        });
                        let _ = rt::Atomic::into_inner(storm_started);
                        assert!(close_ok && w.is_closed() && w2.is_closed());
                        Ok(())
                    };
                    w2.release();
                    end_8__
                };
                w.release();
                end_2__
            };
            let _ = match 'try_19: {
                match rt::sys::poll::close(&mut p) {
                    Ok(v) => v,
                    Err(e) => break 'try_19 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            end_1__
        }
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn system_poll_delivers_more_than_8_simultaneous_pipe_events_in_one_batch() {
    rt::testing::check(|| {
        let _layer_10 = rt::sys::poll::Live::provide();

        let count: u64 = 16;
        let mut r_fds: Vec<i32> = Vec::with_capacity(count as usize);
        let mut w_fds: Vec<i32> = Vec::with_capacity(count as usize);
        for _i in 0..count {
            let mut ends = PollTestFdPair {
                read_fd: -1,
                write_fd: -1,
            };
            let made: i32 = rt::raw::sys::poll_test_pipe_sys::pipe(&mut ends)?;
            assert!(made == 0 && ends.read_fd >= 0 && ends.write_fd >= 0);
            r_fds.push(ends.read_fd);
            w_fds.push(ends.write_fd);
        }
        let end_2__ = 'defer_2: {
            let mut p: Poller = match rt::sys::poll::open() {
                Ok(v) => v,
                Err(e) => break 'defer_2 Err(e.into()),
            };
            let end_3__ = 'defer_3: {
                let byte = PollTestByte { byte: 42 };
                for i in 0..count {
                    match rt::sys::poll::register(
                        &mut p,
                        r_fds[i as usize],
                        Token { raw: i + 1 },
                        rt::Interest::of(InterestFlag::Readable),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 Err(e.into()),
                    };
                    let wrote: i64 = match rt::raw::sys::poll_test_pipe_sys::pipe_write(
                        w_fds[i as usize],
                        byte,
                        1,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 Err(e.into()),
                    };
                    assert_eq!(wrote, 1);
                }
                let mut out: Vec<PollEvent> = Vec::with_capacity(64);
                let lit: u64 = match rt::sys::poll::wait(&mut p, &mut out, Some(2000000000)) {
                    Ok(v) => v,
                    Err(e) => break 'defer_3 Err(e.into()),
                };
                assert!(lit == count && out.len() as u64 == count);
                let mut seen: [bool; 16] = [false; 16];
                for i in 0..lit {
                    let tok: u64 = out[i as usize].token.raw;
                    assert!(
                        tok >= 1
                            && tok <= count
                            && out[i as usize].readable
                            && !seen[(tok - 1) as usize]
                    );
                    seen[(tok - 1) as usize] = true;
                }
                Ok(())
            };
            let _ = match 'try_6: {
                match rt::sys::poll::close(&mut p) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            end_3__
        };
        for i in 0..r_fds.len() as u64 {
            let _ = match 'try_8: {
                match rt::raw::sys::poll_test_pipe_sys::pipe_close(r_fds[i as usize]) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                Ok(0i32)
            } {
                Ok(v) => v,
                Err(Errno { .. }) => 0,
            };
            let _ = match 'try_9: {
                match rt::raw::sys::poll_test_pipe_sys::pipe_close(w_fds[i as usize]) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                };
                Ok(0i32)
            } {
                Ok(v) => v,
                Err(Errno { .. }) => 0,
            };
        }
        end_2__
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn a_linux_queue_skips_epoll_pwait2_on_older_bionic_even_with_an_interposed_global_wrapper() {
    rt::testing::check(|| {
        // Older Bionic without epoll_pwait2 anywhere -> WaitMs.
        // Older Bionic without epoll_pwait2 anywhere -> WaitMs.
        assert!(matches!(
            rt::sys::linux_wait_mode(
                |name| if name == "android_set_abort_message" {
                    1
                } else {
                    0
                },
                |_| Some(0)
            ),
            LinuxWaitMode::WaitMs
        ));
        // Older Bionic where an app or dependency exports an interposed epoll_pwait2 wrapper in the
        // global scope, while Bionic's libc.so itself does not -> WaitMs (never raw SYS_epoll_pwait2).
        // Older Bionic where an app or dependency exports an interposed epoll_pwait2 wrapper in the
        // global scope, while Bionic's libc.so itself does not -> WaitMs (never raw SYS_epoll_pwait2).
        assert!(matches!(
            rt::sys::linux_wait_mode(|_| 1, |_| Some(0)),
            LinuxWaitMode::WaitMs
        ));
        // Bionic detected, but libc.so could not be opened -> fail safe to WaitMs.
        // Bionic detected, but libc.so could not be opened -> fail safe to WaitMs.
        assert!(matches!(
            rt::sys::linux_wait_mode(|_| 1, |_| None),
            LinuxWaitMode::WaitMs
        ));
        // Bionic API 35+: libc.so itself exports epoll_pwait2 -> Pwait2.
        // Bionic API 35+: libc.so itself exports epoll_pwait2 -> Pwait2.
        assert!(matches!(
            rt::sys::linux_wait_mode(
                |name| if name == "android_set_abort_message" {
                    1
                } else {
                    0
                },
                |name| if name == "epoll_pwait2" {
                    Some(1)
                } else {
                    Some(0)
                }
            ),
            LinuxWaitMode::Pwait2
        ));
        // Non-Bionic Linux (glibc/musl): skips libc.so lookup and probes the kernel.
        // Non-Bionic Linux (glibc/musl): skips libc.so lookup and probes the kernel.
        let mut libc_probes: u64 = 0;
        assert!(matches!(
            rt::sys::linux_wait_mode(
                |name| if name == "epoll_pwait2" { 1 } else { 0 },
                |_| {
                    libc_probes = libc_probes + 1;
                    None
                }
            ),
            LinuxWaitMode::Pwait2
        ));
        assert!(matches!(
            rt::sys::linux_wait_mode(
                |_| 0,
                |_| {
                    libc_probes = libc_probes + 1;
                    None
                }
            ),
            LinuxWaitMode::Pwait2
        ));
        assert_eq!(libc_probes, 0);
        if !cfg!(target_os = "linux") {
            assert_eq!(rt::sys::linux_symbol("free"), 0);
            assert!(matches!(rt::sys::linux_lib_symbol("libc.so", "free"), None));
        } else if rt::sys::linux_symbol("free") != 0 {
            assert_eq!(rt::sys::linux_symbol("__blood_absent_sym_probe"), 0);
        } else {
            // Static musl has no dynamic symbol table; tolerate null dlsym and verify Pwait2 fallback.
            // Static musl has no dynamic symbol table; tolerate null dlsym and verify Pwait2 fallback.
            assert!(matches!(rt::sys::linux_lib_symbol("libc.so", "free"), None));
            assert!(matches!(
                rt::sys::linux_default_wait_mode(),
                LinuxWaitMode::Pwait2
            ));
        }
        // Cached host default stays stable across repeated queries.
        // Cached host default stays stable across repeated queries.
        let first = rt::sys::linux_default_wait_mode();
        assert!(rt::sys::linux_default_wait_mode() == first);
        Ok(())
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn linux_syscall_gate_probeable_matches_bionic_seccomp_floors_and_ignores_global_wrappers() {
    rt::testing::check(|| {
        // Non-Bionic Linux (glibc/musl): skips libc.so lookup for every gate.
        // Non-Bionic Linux (glibc/musl): skips libc.so lookup for every gate.
        let mut libc_probes: u64 = 0;
        assert!(rt::sys::linux_syscall_gate_probeable(
            LinuxSyscallGate::IoUring,
            |_| 0,
            |_| {
                libc_probes += 1;
                None
            }
        ));
        assert!(rt::sys::linux_syscall_gate_probeable(
            LinuxSyscallGate::Membarrier,
            |_| 0,
            |_| {
                libc_probes += 1;
                None
            }
        ));
        assert!(rt::sys::linux_syscall_gate_probeable(
            LinuxSyscallGate::Statx,
            |_| 0,
            |_| {
                libc_probes += 1;
                None
            }
        ));
        assert_eq!(libc_probes, 0);
        // Exact Bionic marker symbol triggers gating (API 28 / Android 9 -> all false).
        // Exact Bionic marker symbol triggers gating (API 28 / Android 9 -> all false).
        assert!(!rt::sys::linux_syscall_gate_probeable(
            LinuxSyscallGate::IoUring,
            |name| if name == "android_set_abort_message" {
                1
            } else {
                0
            },
            |_| {
                libc_probes += 1;
                Some(1)
            }
        ));
        assert_eq!(libc_probes, 0);
        assert!(!rt::sys::linux_syscall_gate_probeable(
            LinuxSyscallGate::Membarrier,
            |name| if name == "android_set_abort_message" {
                1
            } else {
                0
            },
            |_| Some(0)
        ));
        assert!(!rt::sys::linux_syscall_gate_probeable(
            LinuxSyscallGate::Statx,
            |name| if name == "android_set_abort_message" {
                1
            } else {
                0
            },
            |_| Some(0)
        ));
        // Interposed global wrappers and unloadable libc.so both fail safe to false on Bionic.
        // Interposed global wrappers and unloadable libc.so both fail safe to false on Bionic.
        assert!(!rt::sys::linux_syscall_gate_probeable(
            LinuxSyscallGate::Membarrier,
            |_| 1,
            |_| Some(0)
        ));
        assert!(!rt::sys::linux_syscall_gate_probeable(
            LinuxSyscallGate::Statx,
            |_| 1,
            |_| Some(0)
        ));
        assert!(!rt::sys::linux_syscall_gate_probeable(
            LinuxSyscallGate::IoUring,
            |_| 1,
            |_| None
        ));
        assert!(!rt::sys::linux_syscall_gate_probeable(
            LinuxSyscallGate::Membarrier,
            |_| 1,
            |_| None
        ));
        assert!(!rt::sys::linux_syscall_gate_probeable(
            LinuxSyscallGate::Statx,
            |_| 1,
            |_| None
        ));
        // Bionic API 29 (Android 10): LIBC_Q exports android_get_device_api_level (membarrier allowed).
        // Bionic API 29 (Android 10): LIBC_Q exports android_get_device_api_level (membarrier allowed).
        assert!(rt::sys::linux_syscall_gate_probeable(
            LinuxSyscallGate::Membarrier,
            |name| if name == "android_set_abort_message" {
                1
            } else {
                0
            },
            |name| if name == "android_get_device_api_level" {
                Some(1)
            } else {
                Some(0)
            }
        ));
        assert!(!rt::sys::linux_syscall_gate_probeable(
            LinuxSyscallGate::Statx,
            |name| if name == "android_set_abort_message" {
                1
            } else {
                0
            },
            |name| if name == "android_get_device_api_level" {
                Some(1)
            } else {
                Some(0)
            }
        ));
        // Bionic API 30+ (Android 11+): LIBC_R also exports statx; io_uring stays blocked.
        // Bionic API 30+ (Android 11+): LIBC_R also exports statx; io_uring stays blocked.
        assert!(rt::sys::linux_syscall_gate_probeable(
            LinuxSyscallGate::Membarrier,
            |name| if name == "android_set_abort_message" {
                1
            } else {
                0
            },
            |name| if name == "android_get_device_api_level" || name == "statx" {
                Some(1)
            } else {
                Some(0)
            }
        ));
        assert!(rt::sys::linux_syscall_gate_probeable(
            LinuxSyscallGate::Statx,
            |name| if name == "android_set_abort_message" {
                1
            } else {
                0
            },
            |name| if name == "android_get_device_api_level" || name == "statx" {
                Some(1)
            } else {
                Some(0)
            }
        ));
        assert!(!rt::sys::linux_syscall_gate_probeable(
            LinuxSyscallGate::IoUring,
            |name| if name == "android_set_abort_message" {
                1
            } else {
                0
            },
            |_| Some(1)
        ));
        Ok(())
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn system_poll_supports_sub_millisecond_timeouts_without_spinning_and_preserves_waitms_fallback() {
    rt::testing::check(|| {
        {
            let _layer_4 = rt::sys::poll::Live::provide();

            let mut p: Poller = rt::sys::poll::open()?;
            let end_1__ = 'defer_1: {
                let mut out: Vec<PollEvent> = Vec::with_capacity(4);
                // Very short positive timeout (1 ns) returns 0 cleanly without error.
                // Very short positive timeout (1 ns) returns 0 cleanly without error.
                let tiny: u64 = match rt::sys::poll::wait(&mut p, &mut out, Some(1)) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(tiny == 0 && out.is_empty());
                // On Linux >= 5.11 (epoll_pwait2) and Darwin (kevent64 timespec), a 150 us wait finishes
                // strictly under the old 1 ms floor while genuinely sleeping (not spin-returning at 0 us).
                // On Linux >= 5.11 (epoll_pwait2) and Darwin (kevent64 timespec), a 150 us wait finishes
                // strictly under the old 1 ms floor while genuinely sleeping (not spin-returning at 0 us).
                let mut best_ns: u64 = u64::MAX;
                for _r in 0u64..5 {
                    let t0: u64 = now_ns();
                    let n: u64 = match rt::sys::poll::wait(&mut p, &mut out, Some(150000)) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let dt: u64 = now_ns() - t0;
                    assert!(n == 0 && out.is_empty());
                    assert!(dt >= 50000);
                    if dt < best_ns {
                        best_ns = dt;
                    }
                }
                if !cfg!(target_os = "linux") || matches!(p.wait_mode, LinuxWaitMode::Pwait2) {
                    assert!(best_ns < 900000);
                }
                // WaitMs fallback rounds positive sub-ms timeouts up to 1 ms instead of spinning at 0 ms.
                // WaitMs fallback rounds positive sub-ms timeouts up to 1 ms instead of spinning at 0 ms.
                if cfg!(target_os = "linux") {
                    p.wait_mode = LinuxWaitMode::WaitMs;
                    let t0: u64 = now_ns();
                    let n: u64 = match rt::sys::poll::wait(&mut p, &mut out, Some(100000)) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let dt: u64 = now_ns() - t0;
                    assert!(n == 0 && dt >= 500000);
                };
                Ok(())
            };
            let _ = match 'try_3: {
                match rt::sys::poll::close(&mut p) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            end_1__
        }
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn system_poll_waker_tolerates_user_fd_sharing_the_same_token() {
    rt::testing::check(|| {
        {
            let _layer_7 = rt::sys::poll::Live::provide();

            let mut ends = PollTestFdPair {
                read_fd: -1,
                write_fd: -1,
            };
            let _ = rt::raw::sys::poll_test_pipe_sys::pipe(&mut ends)?;
            let end_1__ = 'defer_1: {
                let shared_tok = Token { raw: 77 };
                let mut p: Poller = match rt::sys::poll::open() {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let end_2__ = 'defer_2: {
                    let w: Waker = match p.waker(shared_tok) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let end_3__ = 'defer_3: {
                        match rt::sys::poll::register(
                            &mut p,
                            ends.read_fd,
                            shared_tok,
                            rt::Interest::of(InterestFlag::Readable),
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_3 Err(e.into()),
                        };
                        let mut out: Vec<PollEvent> = Vec::with_capacity(4);
                        // Pipe fires alone under shared_tok: delivered without clobbering the waker.
                        // Pipe fires alone under shared_tok: delivered without clobbering the waker.
                        let byte = PollTestByte { byte: 99 };
                        assert_eq!(
                            match rt::raw::sys::poll_test_pipe_sys::pipe_write(
                                ends.write_fd,
                                byte,
                                1
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_3 Err(e.into()),
                            },
                            1
                        );
                        let n1: u64 = match rt::sys::poll::wait(&mut p, &mut out, Some(1000000000))
                        {
                            Ok(v) => v,
                            Err(e) => break 'defer_3 Err(e.into()),
                        };
                        assert!(n1 == 1 && out[0].token == shared_tok && out[0].readable);
                        let mut drained = PollTestByte { byte: 0 };
                        assert!(
                            (match rt::raw::sys::poll_test_pipe_sys::pipe_read(
                                ends.read_fd,
                                &mut drained,
                                1
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_3 Err(e.into()),
                            }) == 1
                                && drained.byte == 99
                        );
                        // Now waker fires under shared_tok and drains cleanly.
                        // Now waker fires under shared_tok and drains cleanly.
                        w.wake();
                        let n2: u64 = match rt::sys::poll::wait(&mut p, &mut out, Some(1000000000))
                        {
                            Ok(v) => v,
                            Err(e) => break 'defer_3 Err(e.into()),
                        };
                        assert!(n2 == 1 && out[0].token == shared_tok && out[0].readable);
                        assert_eq!(
                            match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                                Ok(v) => v,
                                Err(e) => break 'defer_3 Err(e.into()),
                            },
                            0
                        );
                        Ok(())
                    };
                    w.release();
                    end_3__
                };
                let _ = match 'try_4: {
                    match rt::sys::poll::close(&mut p) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    Ok(true)
                } {
                    Ok(v) => v,
                    Err(IoError { .. }) => false,
                };
                end_2__
            };
            {
                let _ = match 'try_5: {
                    match rt::raw::sys::poll_test_pipe_sys::pipe_close(ends.read_fd) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    Ok(0i32)
                } {
                    Ok(v) => v,
                    Err(Errno { .. }) => 0,
                };
                let _ = match 'try_6: {
                    match rt::raw::sys::poll_test_pipe_sys::pipe_close(ends.write_fd) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    Ok(0i32)
                } {
                    Ok(v) => v,
                    Err(Errno { .. }) => 0,
                };
            }
            end_1__
        }
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn waker_allocation_charges_state_heap_allocs_and_state_heap_bytes_once_per_wake_cell() {
    rt::testing::check(|| {
        {
            let _layer_6 = rt::sys::poll::Test::provide();

            let mut p: Poller = rt::sys::poll::open()?;
            let end_1__ = 'defer_1: {
                let tok = Token { raw: 91 };
                let a0: u64 = heap_allocs();
                let b0: u64 = rt::perf::heap_bytes();
                let w1: Waker = match p.waker(tok) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let end_2__ = 'defer_2: {
                    assert_eq!(heap_allocs(), a0 + 1);
                    assert_eq!(rt::perf::heap_bytes(), b0 + rt::sys::WAKE_CELL_BYTES);
                    // Re-fetching with the same token and sharing increment refcount with zero extra heap allocation.
                    // Re-fetching with the same token and sharing increment refcount with zero extra heap allocation.
                    let w2: Waker = match p.waker(tok) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let end_3__ = {
                        let w3: Waker = w1.share();
                        let end_4__ = {
                            assert_eq!(heap_allocs(), a0 + 1);
                            assert_eq!(rt::perf::heap_bytes(), b0 + rt::sys::WAKE_CELL_BYTES);
                            Ok(())
                        };
                        w3.release();
                        end_4__
                    };
                    w2.release();
                    end_3__
                };
                w1.release();
                end_2__
            };
            let _ = match 'try_5: {
                match rt::sys::poll::close(&mut p) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            end_1__
        }
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn system_poll_waker_preserves_writable_and_hangup_flags_on_shared_token() {
    rt::testing::check(|| {
        {
            let _layer_16 = rt::sys::poll::Live::provide();

            let shared_tok = Token { raw: 78 };
            let mut p: Poller = rt::sys::poll::open()?;
            let end_1__ = 'defer_1: {
                let w: Waker = match p.waker(shared_tok) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let end_2__ = 'defer_2: {
                    let mut out: Vec<PollEvent> = Vec::with_capacity(8);
                    // 1. Edge-triggered writable pipe registered BEFORE Waker.wake() so the pipe sits ahead of
                    //    eventfd in epoll's ready list: a single wait must deliver BOTH writable: true and the
                    //    readable wake without dropping EPOLLOUT or permanently losing the edge wakeup.
                    // 1. Edge-triggered writable pipe registered BEFORE Waker.wake() so the pipe sits ahead of
                    //    eventfd in epoll's ready list: a single wait must deliver BOTH writable: true and the
                    //    readable wake without dropping EPOLLOUT or permanently losing the edge wakeup.
                    {
                        let mut ends = PollTestFdPair {
                            read_fd: -1,
                            write_fd: -1,
                        };
                        let _ = match rt::raw::sys::poll_test_pipe_sys::pipe(&mut ends) {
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
                                match rt::sys::poll::register(
                                    &mut p,
                                    ends.write_fd,
                                    shared_tok,
                                    rt::Interest::of(InterestFlag::Writable)
                                        .with(InterestFlag::Edge),
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                                };
                                w.wake();
                                let n: u64 =
                                    match rt::sys::poll::wait(&mut p, &mut out, Some(1000000000)) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                                    };
                                let mut saw_writable: bool = false;
                                let mut saw_wake: bool = false;
                                for i in 0..n {
                                    assert!(out[i as usize].token == shared_tok);
                                    if out[i as usize].writable {
                                        saw_writable = true;
                                    }
                                    if out[i as usize].readable && !out[i as usize].writable {
                                        saw_wake = true;
                                    }
                                }
                                assert!(n == 2 && saw_writable && saw_wake);
                                match rt::sys::poll::deregister(&mut p, ends.write_fd) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                                };
                                assert_eq!(
                                    match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                                    },
                                    0
                                );
                            })
                        };
                        {
                            let _ = match 'try_5: {
                                match rt::raw::sys::poll_test_pipe_sys::pipe_close(ends.read_fd) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_5 Err(e),
                                };
                                Ok(0i32)
                            } {
                                Ok(v) => v,
                                Err(Errno { .. }) => 0,
                            };
                            let _ = match 'try_6: {
                                match rt::raw::sys::poll_test_pipe_sys::pipe_close(ends.write_fd) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_6 Err(e),
                                };
                                Ok(0i32)
                            } {
                                Ok(v) => v,
                                Err(Errno { .. }) => 0,
                            };
                        }
                        match end_3__ {
                            rt::Flow::Value(()) => {}
                            rt::Flow::Return(v) => break 'defer_2 v,
                        }
                    }
                    // 2. Closed pipe peer (EPOLLHUP / EV_EOF) ready BEFORE Waker.wake() under the same token:
                    //    a single wait must preserve hangup: true and also drain the waker.
                    // 2. Closed pipe peer (EPOLLHUP / EV_EOF) ready BEFORE Waker.wake() under the same token:
                    //    a single wait must preserve hangup: true and also drain the waker.
                    {
                        let mut ends = PollTestFdPair {
                            read_fd: -1,
                            write_fd: -1,
                        };
                        let _ = match rt::raw::sys::poll_test_pipe_sys::pipe(&mut ends) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        };
                        let mut w_closed: bool = false;
                        let end_7__: rt::Flow<
                            _,
                            _,
                            std::convert::Infallible,
                            std::convert::Infallible,
                        > = 'defer_7: {
                            rt::Flow::Value({
                                match rt::sys::poll::register(
                                    &mut p,
                                    ends.read_fd,
                                    shared_tok,
                                    rt::Interest::of(InterestFlag::Readable),
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_7 rt::Flow::Return(Err(e.into())),
                                };
                                let _ = match rt::raw::sys::poll_test_pipe_sys::pipe_close(
                                    ends.write_fd,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_7 rt::Flow::Return(Err(e.into())),
                                };
                                w_closed = true;
                                w.wake();
                                let n: u64 =
                                    match rt::sys::poll::wait(&mut p, &mut out, Some(1000000000)) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_7 rt::Flow::Return(Err(e.into())),
                                    };
                                let mut saw_hangup: bool = false;
                                let mut saw_wake: bool = false;
                                for i in 0..n {
                                    assert!(out[i as usize].token == shared_tok);
                                    if out[i as usize].hangup {
                                        saw_hangup = true;
                                    }
                                    if out[i as usize].readable && !out[i as usize].hangup {
                                        saw_wake = true;
                                    }
                                }
                                assert!(n == 2 && saw_hangup && saw_wake);
                                match rt::sys::poll::deregister(&mut p, ends.read_fd) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_7 rt::Flow::Return(Err(e.into())),
                                };
                                assert_eq!(
                                    match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_7 rt::Flow::Return(Err(e.into())),
                                    },
                                    0
                                );
                            })
                        };
                        {
                            let _ = match 'try_9: {
                                match rt::raw::sys::poll_test_pipe_sys::pipe_close(ends.read_fd) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_9 Err(e),
                                };
                                Ok(0i32)
                            } {
                                Ok(v) => v,
                                Err(Errno { .. }) => 0,
                            };
                            if !w_closed {
                                let _ = match 'try_10: {
                                    match rt::raw::sys::poll_test_pipe_sys::pipe_close(
                                        ends.write_fd,
                                    ) {
                                        Ok(v) => v,
                                        Err(e) => break 'try_10 Err(e),
                                    };
                                    Ok(0i32)
                                } {
                                    Ok(v) => v,
                                    Err(Errno { .. }) => 0,
                                };
                            }
                        }
                        match end_7__ {
                            rt::Flow::Value(()) => {}
                            rt::Flow::Return(v) => break 'defer_2 v,
                        }
                    }
                    // 3. Unread byte AND closed peer (EPOLLIN | EPOLLHUP) ready BEFORE Waker.wake() under the
                    //    same token: a single wait must preserve both readable and hangup without draining eventfd.
                    // 3. Unread byte AND closed peer (EPOLLIN | EPOLLHUP) ready BEFORE Waker.wake() under the
                    //    same token: a single wait must preserve both readable and hangup without draining eventfd.
                    {
                        let mut ends = PollTestFdPair {
                            read_fd: -1,
                            write_fd: -1,
                        };
                        let _ = match rt::raw::sys::poll_test_pipe_sys::pipe(&mut ends) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        };
                        let mut w_closed: bool = false;
                        let end_11__ = 'defer_11: {
                            let b = PollTestByte { byte: 7 };
                            assert_eq!(
                                match rt::raw::sys::poll_test_pipe_sys::pipe_write(
                                    ends.write_fd,
                                    b,
                                    1
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_11 Err(e.into()),
                                },
                                1
                            );
                            let _ =
                                match rt::raw::sys::poll_test_pipe_sys::pipe_close(ends.write_fd) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_11 Err(e.into()),
                                };
                            w_closed = true;
                            match rt::sys::poll::register(
                                &mut p,
                                ends.read_fd,
                                shared_tok,
                                rt::Interest::of(InterestFlag::Readable),
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_11 Err(e.into()),
                            };
                            w.wake();
                            let n: u64 =
                                match rt::sys::poll::wait(&mut p, &mut out, Some(1000000000)) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_11 Err(e.into()),
                                };
                            let mut saw_in_hup: bool = false;
                            let mut saw_wake: bool = false;
                            for i in 0..n {
                                assert!(out[i as usize].token == shared_tok);
                                if out[i as usize].readable && out[i as usize].hangup {
                                    saw_in_hup = true;
                                }
                                if out[i as usize].readable && !out[i as usize].hangup {
                                    saw_wake = true;
                                }
                            }
                            assert!(n == 2 && saw_in_hup && saw_wake);
                            match rt::sys::poll::deregister(&mut p, ends.read_fd) {
                                Ok(v) => v,
                                Err(e) => break 'defer_11 Err(e.into()),
                            };
                            assert_eq!(
                                match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_11 Err(e.into()),
                                },
                                0
                            );
                            Ok(())
                        };
                        {
                            let _ = match 'try_13: {
                                match rt::raw::sys::poll_test_pipe_sys::pipe_close(ends.read_fd) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_13 Err(e),
                                };
                                Ok(0i32)
                            } {
                                Ok(v) => v,
                                Err(Errno { .. }) => 0,
                            };
                            if !w_closed {
                                let _ = match 'try_14: {
                                    match rt::raw::sys::poll_test_pipe_sys::pipe_close(
                                        ends.write_fd,
                                    ) {
                                        Ok(v) => v,
                                        Err(e) => break 'try_14 Err(e),
                                    };
                                    Ok(0i32)
                                } {
                                    Ok(v) => v,
                                    Err(Errno { .. }) => 0,
                                };
                            }
                        }
                        end_11__
                    }
                };
                w.release();
                end_2__
            };
            let _ = match 'try_15: {
                match rt::sys::poll::close(&mut p) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            end_1__
        }
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn poll_register_fd_modify_fd_and_deregister_fd_operate_on_borrowedfd_without_dismantling_linear_fd()
 {
    rt::testing::check(|| {
        // 1. Mock Poll.Test path.
        // 1. Mock Poll.Test path.
        {
            let _layer_2 = rt::sys::poll::Test::provide();

            let mut p: Poller = rt::sys::poll::open()?;
            let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
                rt::Flow::Value({
                    let fake_fd: Fd = rt::os::from_raw(77);
                    match rt::sys::poll::register_fd(
                        &mut p,
                        fake_fd,
                        Token { raw: 10 },
                        rt::Interest::of(InterestFlag::Readable),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    assert!(rt::sys::test_poll_registered(&p, 77));
                    match rt::sys::poll::modify_fd(
                        &mut p,
                        fake_fd,
                        Token { raw: 20 },
                        rt::Interest::of(InterestFlag::Writable),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    match rt::sys::test_poll_ready(&mut p, 77, rt::ReadySet::of(Ready::Writable)) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    let mut out: Vec<PollEvent> = Vec::new();
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        },
                        1
                    );
                    assert!(out[0].token == (Token { raw: 20 }) && out[0].writable);
                    match rt::sys::poll::deregister_fd(&mut p, fake_fd) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    match rt::sys::poll::deregister_fd(&mut p, fake_fd) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    assert!(!rt::sys::test_poll_registered(&p, 77));
                })
            };
            let _ = rt::sys::poll::close(&mut p);
            match end_1__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        // 2. Live Poll.Live over a real OS pipe with linear std.os.Fd handles.
        // 2. Live Poll.Live over a real OS pipe with linear std.os.Fd handles.
        {
            let _layer_6 = rt::sys::poll::Live::provide();

            let mut ends = PollTestFdPair {
                read_fd: -1,
                write_fd: -1,
            };
            let _ = rt::raw::sys::poll_test_pipe_sys::pipe(&mut ends)?;
            let rfd: Fd = rt::os::from_raw(ends.read_fd);
            let end_3__ = {
                let wfd: Fd = rt::os::from_raw(ends.write_fd);
                let end_4__ = 'defer_4: {
                    let mut p: Poller = match rt::sys::poll::open() {
                        Ok(v) => v,
                        Err(e) => break 'defer_4 Err(e.into()),
                    };
                    let end_5__ = 'defer_5: {
                        let mut out: Vec<PollEvent> = Vec::new();
                        match rt::sys::poll::register_fd(
                            &mut p,
                            rfd,
                            Token { raw: 41 },
                            rt::Interest::of(InterestFlag::Readable),
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_5 Err(e.into()),
                        };
                        assert_eq!(
                            match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                                Ok(v) => v,
                                Err(e) => break 'defer_5 Err(e.into()),
                            },
                            0
                        );
                        let msg = PollTestByte { byte: 99 };
                        assert_eq!(
                            match rt::raw::sys::poll_test_pipe_sys::pipe_write(wfd.raw, msg, 1) {
                                Ok(v) => v,
                                Err(e) => break 'defer_5 Err(e.into()),
                            },
                            1
                        );
                        assert_eq!(
                            match rt::sys::poll::wait(&mut p, &mut out, Some(1000000000)) {
                                Ok(v) => v,
                                Err(e) => break 'defer_5 Err(e.into()),
                            },
                            1
                        );
                        assert!(out[0].token == (Token { raw: 41 }) && out[0].readable);
                        match rt::sys::poll::modify_fd(
                            &mut p,
                            rfd,
                            Token { raw: 42 },
                            rt::Interest::of(InterestFlag::Readable),
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_5 Err(e.into()),
                        };
                        assert_eq!(
                            match rt::sys::poll::wait(&mut p, &mut out, Some(1000000000)) {
                                Ok(v) => v,
                                Err(e) => break 'defer_5 Err(e.into()),
                            },
                            1
                        );
                        assert!(out[0].token == (Token { raw: 42 }) && out[0].readable);
                        {
                            let drain = &mut rt::filled::<u8>(0, 1)[..];
                            assert!(
                                (match rfd.read(drain) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_5 Err(e.into()),
                                }) == 1
                                    && drain[0] == 99
                            );
                        }
                        match rt::sys::poll::deregister_fd(&mut p, rfd) {
                            Ok(v) => v,
                            Err(e) => break 'defer_5 Err(e.into()),
                        };
                        assert_eq!(
                            match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                                Ok(v) => v,
                                Err(e) => break 'defer_5 Err(e.into()),
                            },
                            0
                        );
                        Ok(())
                    };
                    let _ = rt::sys::poll::close(&mut p);
                    end_5__
                };
                rt::os::close_quiet(wfd);
                end_4__
            };
            rt::os::close_quiet(rfd);
            end_3__
        }
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn poll_register_fd_modify_fd_and_deregister_fd_reject_negative_borrowedfd_and_deregister_stops_ready_events()
 {
    rt::testing::check(|| {
        {
            let _layer_8 = rt::sys::poll::Live::provide();

            let mut ends = PollTestFdPair {
                read_fd: -1,
                write_fd: -1,
            };
            let _ = rt::raw::sys::poll_test_pipe_sys::pipe(&mut ends)?;
            let rfd: Fd = rt::os::from_raw(ends.read_fd);
            let end_1__ = {
                let wfd: Fd = rt::os::from_raw(ends.write_fd);
                let end_2__ = 'defer_2: {
                    let mut sp: Poller = match rt::sys::poll::open() {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let end_3__ = 'defer_3: {
                        let mut out: Vec<PollEvent> = Vec::new();
                        // Negative BorrowedFd fails EBADF across register_fd / modify_fd / deregister_fd.
                        // Negative BorrowedFd fails EBADF across register_fd / modify_fd / deregister_fd.
                        let neg: Fd = rt::os::from_raw(-1);
                        let neg_reg: bool = match 'try_4: {
                            match rt::sys::poll::register_fd(
                                &mut sp,
                                neg,
                                Token { raw: 9 },
                                rt::Interest::of(InterestFlag::Readable),
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_4 Err(e),
                            };
                            Ok(false)
                        } {
                            Ok(v) => v,
                            Err(IoError { kind, .. }) => {
                                matches!(kind, IoKind::Other(code) if code == libc::EBADF)
                            }
                        };
                        let neg_mod: bool = match 'try_5: {
                            match rt::sys::poll::modify_fd(
                                &mut sp,
                                neg,
                                Token { raw: 9 },
                                rt::Interest::of(InterestFlag::Readable),
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_5 Err(e),
                            };
                            Ok(false)
                        } {
                            Ok(v) => v,
                            Err(IoError { kind, .. }) => {
                                matches!(kind, IoKind::Other(code) if code == libc::EBADF)
                            }
                        };
                        let neg_del: bool = match 'try_6: {
                            match rt::sys::poll::deregister_fd(&mut sp, neg) {
                                Ok(v) => v,
                                Err(e) => break 'try_6 Err(e),
                            };
                            Ok(false)
                        } {
                            Ok(v) => v,
                            Err(IoError { kind, .. }) => {
                                matches!(kind, IoKind::Other(code) if code == libc::EBADF)
                            }
                        };
                        assert!(neg_reg && neg_mod && neg_del);
                        // Empty interest fails Invalid on register_fd.
                        // Empty interest fails Invalid on register_fd.
                        let empty_reg: bool = match 'try_7: {
                            match rt::sys::poll::register_fd(
                                &mut sp,
                                rfd,
                                Token { raw: 1 },
                                rt::Interest::empty(),
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_7 Err(e),
                            };
                            Ok(false)
                        } {
                            Ok(v) => v,
                            Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                        };
                        assert!(empty_reg);
                        // Register, write a byte so pipe is readable, then deregister without draining: wait sees 0.
                        // Register, write a byte so pipe is readable, then deregister without draining: wait sees 0.
                        match rt::sys::poll::register_fd(
                            &mut sp,
                            rfd,
                            Token { raw: 55 },
                            rt::Interest::of(InterestFlag::Readable),
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_3 Err(e.into()),
                        };
                        let msg = PollTestByte { byte: 7 };
                        assert_eq!(
                            match rt::raw::sys::poll_test_pipe_sys::pipe_write(wfd.raw, msg, 1) {
                                Ok(v) => v,
                                Err(e) => break 'defer_3 Err(e.into()),
                            },
                            1
                        );
                        assert_eq!(
                            match rt::sys::poll::wait(&mut sp, &mut out, Some(1000000000)) {
                                Ok(v) => v,
                                Err(e) => break 'defer_3 Err(e.into()),
                            },
                            1
                        );
                        assert!(out[0].token == (Token { raw: 55 }) && out[0].readable);
                        match rt::sys::poll::deregister_fd(&mut sp, rfd) {
                            Ok(v) => v,
                            Err(e) => break 'defer_3 Err(e.into()),
                        };
                        assert_eq!(
                            match rt::sys::poll::wait(&mut sp, &mut out, Some(0)) {
                                Ok(v) => v,
                                Err(e) => break 'defer_3 Err(e.into()),
                            },
                            0
                        );
                        // std.os.PollFd.new and std.os.poll_batch_fd construct PollFd / PollBatch from BorrowedFd.
                        // std.os.PollFd.new and std.os.poll_batch_fd construct PollFd / PollBatch from BorrowedFd.
                        let entry: PollFd = rt::PollFd::new(rfd, rt::os::POLLIN);
                        assert!(
                            entry.fd == rfd.raw
                                && entry.events == rt::os::POLLIN
                                && entry.revents == 0
                        );
                        let mut batch: PollBatch = rt::os::poll_batch_fd(rfd, rt::os::POLLIN);
                        assert!(
                            batch.items[0].fd == rfd.raw && batch.items[0].events == rt::os::POLLIN
                        );
                        assert_eq!(
                            match rt::raw::os::libc::poll(&mut batch, rt::CNfds::from_u64(1), 0) {
                                Ok(v) => v,
                                Err(e) => break 'defer_3 Err(e.into()),
                            },
                            1
                        );
                        assert!((batch.items[0].revents & rt::os::POLLIN) != 0);
                        let mut neg_batch: PollBatch = rt::os::poll_batch_fd(neg, rt::os::POLLIN);
                        assert!(
                            neg_batch.items[0].fd == -1
                                && (match rt::raw::os::libc::poll(
                                    &mut neg_batch,
                                    rt::CNfds::from_u64(1),
                                    0
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_3 Err(e.into()),
                                }) == 0
                        );
                        Ok(())
                    };
                    let _ = rt::sys::poll::close(&mut sp);
                    end_3__
                };
                rt::os::close_quiet(wfd);
                end_2__
            };
            rt::os::close_quiet(rfd);
            end_1__
        }
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn poll_rejects_empty_interest_negative_system_fds_and_cross_layer_close_consistently() {
    rt::testing::check(|| {
        // Poll.Test rejects Interest.empty() and Interest.of(.Edge) on register and modify.
        // Poll.Test rejects Interest.empty() and Interest.of(.Edge) on register and modify.
        {
            let _layer_8 = rt::sys::poll::Test::provide();

            let mut tp: Poller = rt::sys::poll::open()?;
            let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
                rt::Flow::Value({
                    for &bad in [rt::Interest::empty(), rt::Interest::of(InterestFlag::Edge)].iter()
                    {
                        let r_inv: bool = match 'try_3: {
                            match rt::sys::poll::register(&mut tp, 91, Token { raw: 1 }, bad) {
                                Ok(v) => v,
                                Err(e) => break 'try_3 Err(e),
                            };
                            Ok(false)
                        } {
                            Ok(v) => v,
                            Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                        };
                        assert!(r_inv);
                    }
                    match rt::sys::poll::register(
                        &mut tp,
                        91,
                        Token { raw: 1 },
                        rt::Interest::of(InterestFlag::Readable),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    for &bad in [rt::Interest::empty(), rt::Interest::of(InterestFlag::Edge)].iter()
                    {
                        let m_inv: bool = match 'try_5: {
                            match rt::sys::poll::modify(&mut tp, 91, Token { raw: 2 }, bad) {
                                Ok(v) => v,
                                Err(e) => break 'try_5 Err(e),
                            };
                            Ok(false)
                        } {
                            Ok(v) => v,
                            Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                        };
                        assert!(m_inv);
                    }
                    // Poll.Live.close refuses a Poll.Test poller without closing it.
                    // Poll.Live.close refuses a Poll.Test poller without closing it.
                    let wrong_close: bool = {
                        let _layer_7 = rt::sys::poll::Live::provide();

                        match 'try_6: {
                            match rt::sys::poll::close(&mut tp) {
                                Ok(v) => v,
                                Err(e) => break 'try_6 Err(e),
                            };
                            Ok(false)
                        } {
                            Ok(v) => v,
                            Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                        }
                    };
                    assert!(wrong_close && rt::sys::test_poll_registered(&tp, 91));
                })
            };
            let _ = rt::sys::poll::close(&mut tp);
            match end_1__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        // Poll.Live rejects empty interest with Invalid, negative fd with EBADF, and Poll.Test.close.
        // Poll.Live rejects empty interest with Invalid, negative fd with EBADF, and Poll.Test.close.
        {
            let _layer_22 = rt::sys::poll::Live::provide();

            let mut ends = PollTestFdPair {
                read_fd: -1,
                write_fd: -1,
            };
            let _ = rt::raw::sys::poll_test_pipe_sys::pipe(&mut ends)?;
            let end_9__ = 'defer_9: {
                let mut sp: Poller = match rt::sys::poll::open() {
                    Ok(v) => v,
                    Err(e) => break 'defer_9 Err(e.into()),
                };
                let end_10__ = 'defer_10: {
                    for &bad in [rt::Interest::empty(), rt::Interest::of(InterestFlag::Edge)].iter()
                    {
                        let r_inv: bool = match 'try_12: {
                            match rt::sys::poll::register(
                                &mut sp,
                                ends.read_fd,
                                Token { raw: 1 },
                                bad,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_12 Err(e),
                            };
                            Ok(false)
                        } {
                            Ok(v) => v,
                            Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                        };
                        assert!(r_inv);
                    }
                    match rt::sys::poll::register(
                        &mut sp,
                        ends.read_fd,
                        Token { raw: 1 },
                        rt::Interest::of(InterestFlag::Readable),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_10 Err(e.into()),
                    };
                    for &bad in [rt::Interest::empty(), rt::Interest::of(InterestFlag::Edge)].iter()
                    {
                        let m_inv: bool = match 'try_14: {
                            match rt::sys::poll::modify(
                                &mut sp,
                                ends.read_fd,
                                Token { raw: 2 },
                                bad,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_14 Err(e),
                            };
                            Ok(false)
                        } {
                            Ok(v) => v,
                            Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                        };
                        assert!(m_inv);
                    }
                    let neg_reg: bool = match 'try_15: {
                        match rt::sys::poll::register(
                            &mut sp,
                            -1,
                            Token { raw: 9 },
                            rt::Interest::of(InterestFlag::Readable),
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_15 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, .. }) => {
                            matches!(kind, IoKind::Other(code) if code == libc::EBADF)
                        }
                    };
                    let neg_mod: bool = match 'try_16: {
                        match rt::sys::poll::modify(
                            &mut sp,
                            -1,
                            Token { raw: 9 },
                            rt::Interest::of(InterestFlag::Readable),
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_16 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, .. }) => {
                            matches!(kind, IoKind::Other(code) if code == libc::EBADF)
                        }
                    };
                    let neg_del: bool = match 'try_17: {
                        match rt::sys::poll::deregister(&mut sp, -1) {
                            Ok(v) => v,
                            Err(e) => break 'try_17 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, .. }) => {
                            matches!(kind, IoKind::Other(code) if code == libc::EBADF)
                        }
                    };
                    assert!(neg_reg && neg_mod && neg_del);
                    let wrong_test_close: bool = {
                        let _layer_19 = rt::sys::poll::Test::provide();

                        match 'try_18: {
                            match rt::sys::poll::close(&mut sp) {
                                Ok(v) => v,
                                Err(e) => break 'try_18 Err(e),
                            };
                            Ok(false)
                        } {
                            Ok(v) => v,
                            Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                        }
                    };
                    assert!(wrong_test_close);
                    Ok(())
                };
                let _ = rt::sys::poll::close(&mut sp);
                end_10__
            };
            {
                let _ = match 'try_20: {
                    match rt::raw::sys::poll_test_pipe_sys::pipe_close(ends.read_fd) {
                        Ok(v) => v,
                        Err(e) => break 'try_20 Err(e),
                    };
                    Ok(0i32)
                } {
                    Ok(v) => v,
                    Err(Errno { .. }) => 0,
                };
                let _ = match 'try_21: {
                    match rt::raw::sys::poll_test_pipe_sys::pipe_close(ends.write_fd) {
                        Ok(v) => v,
                        Err(e) => break 'try_21 Err(e),
                    };
                    Ok(0i32)
                } {
                    Ok(v) => v,
                    Err(Errno { .. }) => 0,
                };
            }
            end_9__
        }
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn wsapollfd_layout_winsock_flags_and_timeout_rounding_match_win64_abi() {
    rt::testing::check(|| {
        assert_eq!(std::mem::size_of::<WsaPollFd>() as u64, 16);
        assert_eq!(std::mem::align_of::<WsaPollFd>() as u64, 8);
        assert_eq!(rt::sys::WSA_POLLRDNORM, 0x0100);
        assert_eq!(rt::sys::WSA_POLLWRNORM, 0x0010);
        assert_eq!(rt::sys::WSA_POLLERR, 0x0001);
        assert_eq!(rt::sys::WSA_POLLHUP, 0x0002);
        assert_eq!(rt::sys::WSA_POLLNVAL, 0x0004);
        // Never POSIX POLLOUT (4): Winsock writable is POLLWRNORM (0x0010).
        // Never POSIX POLLOUT (4): Winsock writable is POLLWRNORM (0x0010).
        assert_eq!(
            rt::sys::win_wsa_events(rt::Interest::of(InterestFlag::Readable)),
            0x0100
        );
        assert_eq!(
            rt::sys::win_wsa_events(rt::Interest::of(InterestFlag::Writable)),
            0x0010
        );
        assert_eq!(
            rt::sys::win_wsa_events(
                rt::Interest::of(InterestFlag::Readable).with(InterestFlag::Writable)
            ),
            0x0110
        );
        let tok = Token { raw: 42 };
        let r = rt::sys::win_wsa_event_of(tok, rt::sys::WSA_POLLRDNORM);
        assert!(r.token == tok && r.readable && !r.writable && !r.hangup && !r.error);
        let w = rt::sys::win_wsa_event_of(tok, rt::sys::WSA_POLLWRNORM);
        assert!(!w.readable && w.writable && !w.hangup && !w.error);
        let h = rt::sys::win_wsa_event_of(tok, rt::sys::WSA_POLLHUP);
        assert!(h.readable && !h.writable && h.hangup && !h.error);
        let e = rt::sys::win_wsa_event_of(tok, rt::sys::WSA_POLLERR);
        assert!(e.readable && e.writable && !e.hangup && e.error);
        let nv = rt::sys::win_wsa_event_of(tok, rt::sys::WSA_POLLNVAL);
        assert!(nv.readable && nv.writable && !nv.hangup && nv.error);
        // Timeout conversion: None -> -1, 0 -> 0, sub-ms rounds up to 1, overflow clamps to i32::MAX (never -1).
        // Timeout conversion: None -> -1, 0 -> 0, sub-ms rounds up to 1, overflow clamps to i32::MAX (never -1).
        assert_eq!(rt::sys::win_poll_timeout_ms(None), -1);
        assert_eq!(rt::sys::win_poll_timeout_ms(Some(0)), 0);
        assert_eq!(rt::sys::win_poll_timeout_ms(Some(1)), 1);
        assert_eq!(rt::sys::win_poll_timeout_ms(Some(999_999)), 1);
        assert_eq!(rt::sys::win_poll_timeout_ms(Some(1_000_000)), 1);
        assert_eq!(rt::sys::win_poll_timeout_ms(Some(1_000_001)), 2);
        assert_eq!(
            rt::sys::win_poll_timeout_ms(Some(0xFFFF_FFFF_FFFF_FFFF)),
            2_147_483_647
        );
        Ok(())
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn win_poll_collect_rotates_scan_cursor_past_poll_batch_and_distinguishes_wake_slot_by_identity() {
    rt::testing::check(|| {
        let n: u64 = 100;
        let mut fds: Vec<WsaPollFd> = Vec::with_capacity(n as usize);
        let mut meta: Vec<WinPollMeta> = Vec::with_capacity(n as usize);
        for i in 0u64..n {
            fds.push(WsaPollFd {
                sock: 1000 + i,
                events: rt::sys::WSA_POLLRDNORM,
                revents: rt::sys::WSA_POLLRDNORM,
                pad: 0,
            });
            meta.push(WinPollMeta {
                fd: i as i32,
                slot_gen: 1,
                token: Token { raw: i },
                interest: rt::Interest::of(InterestFlag::Readable),
                is_wake: false,
            });
        }
        let mut out: Vec<PollEvent> = Vec::with_capacity(rt::sys::POLL_BATCH as usize);
        let (cur1, wake1): (u64, bool) =
            rt::sys::win_poll_collect(&fds, &meta, 0, rt::sys::POLL_BATCH, &mut out);
        assert!(out.len() as u64 == rt::sys::POLL_BATCH && !wake1 && cur1 == 64);
        assert!(out[0].token.raw == 0 && out[63].token.raw == 63);
        out.clear();
        let (cur2, wake2): (u64, bool) =
            rt::sys::win_poll_collect(&fds, &meta, cur1, rt::sys::POLL_BATCH, &mut out);
        assert!(out.len() as u64 == rt::sys::POLL_BATCH && !wake2 && cur2 == 28);
        assert!(
            out[0].token.raw == 64
                && out[35].token.raw == 99
                && out[36].token.raw == 0
                && out[63].token.raw == 27
        );
        // User socket sharing WAKE_TOKEN must not set wake_ready; only is_wake slot triggers wake_ready.
        // User socket sharing WAKE_TOKEN must not set wake_ready; only is_wake slot triggers wake_ready.
        let shared_tok = rt::sys::WAKE_TOKEN;
        let mut fds2: Vec<WsaPollFd> = vec![
            WsaPollFd {
                sock: 500,
                events: rt::sys::WSA_POLLWRNORM,
                revents: rt::sys::WSA_POLLWRNORM,
                pad: 0,
            },
            rt::WsaPollFd::new(501, rt::sys::WSA_POLLRDNORM),
        ];
        let meta2: Vec<WinPollMeta> = vec![
            WinPollMeta {
                fd: 7,
                slot_gen: 1,
                token: shared_tok,
                interest: rt::Interest::of(InterestFlag::Writable),
                is_wake: false,
            },
            WinPollMeta {
                fd: -1,
                slot_gen: 0,
                token: shared_tok,
                interest: rt::Interest::of(InterestFlag::Readable),
                is_wake: true,
            },
        ];
        out.clear();
        let (_, w_user): (u64, bool) =
            rt::sys::win_poll_collect(&fds2, &meta2, 0, rt::sys::POLL_BATCH, &mut out);
        assert!(
            !w_user
                && out.len() == 1
                && out[0].token == shared_tok
                && out[0].writable
                && !out[0].readable
        );
        fds2[1] = WsaPollFd {
            sock: 501,
            events: rt::sys::WSA_POLLRDNORM,
            revents: rt::sys::WSA_POLLRDNORM,
            pad: 0,
        };
        out.clear();
        let (_, w_both): (u64, bool) =
            rt::sys::win_poll_collect(&fds2, &meta2, 0, rt::sys::POLL_BATCH, &mut out);
        assert!(w_both && out.len() == 2);
        assert!(out[0].writable && !out[0].readable);
        assert!(out[1].readable && !out[1].writable);
        Ok(())
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn system_poll_modify_with_unchanged_token_and_interestflag_edge_rearms_already_delivered_read_and_write_edges()
 {
    rt::testing::check(|| {
        {
            let _layer_10 = rt::sys::poll::Live::provide();

            let mut p: Poller = rt::sys::poll::open()?;
            let end_1__ = 'defer_1: {
                let mut ends = PollTestFdPair {
                    read_fd: -1,
                    write_fd: -1,
                };
                let _ = match rt::raw::sys::poll_test_pipe_sys::pipe(&mut ends) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let end_2__ = 'defer_2: {
                    let tok_r = Token { raw: 91 };
                    let tok_w = Token { raw: 92 };
                    let mut out: Vec<PollEvent> = Vec::with_capacity(8);
                    let r_edge = rt::Interest::of(InterestFlag::Readable).with(InterestFlag::Edge);
                    let w_edge = rt::Interest::of(InterestFlag::Writable).with(InterestFlag::Edge);
                    let rw_edge = rt::Interest::of(InterestFlag::Readable)
                        .with(InterestFlag::Writable)
                        .with(InterestFlag::Edge);
                    // Start empty: modifying with InterestFlag.Edge when no byte is queued must not fire a spurious event.
                    // Start empty: modifying with InterestFlag.Edge when no byte is queued must not fire a spurious event.
                    match rt::sys::poll::register(&mut p, ends.read_fd, tok_r, r_edge) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    match rt::sys::poll::modify(&mut p, ends.read_fd, tok_r, r_edge) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    // Write 2 bytes, read 1 so 1 unread byte stays after the initial edge is consumed.
                    // Write 2 bytes, read 1 so 1 unread byte stays after the initial edge is consumed.
                    assert_eq!(
                        match rt::raw::sys::poll_test_pipe_sys::pipe_write(
                            ends.write_fd,
                            PollTestByte { byte: 1 },
                            1
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        1
                    );
                    assert_eq!(
                        match rt::raw::sys::poll_test_pipe_sys::pipe_write(
                            ends.write_fd,
                            PollTestByte { byte: 2 },
                            1
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        1
                    );
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(1_000_000_000)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        1
                    );
                    assert!(out[0].token == tok_r && out[0].readable);
                    let mut drained = PollTestByte { byte: 0 };
                    assert_eq!(
                        match rt::raw::sys::poll_test_pipe_sys::pipe_read(
                            ends.read_fd,
                            &mut drained,
                            1
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        1
                    );
                    // XNU's pipe read filter may emit one edge when the unread count changes (2 -> 1); consume it.
                    // XNU's pipe read filter may emit one edge when the unread count changes (2 -> 1); consume it.
                    let _ = match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    // 1. R|Edge -> R|Edge (same token) rearms the unread byte once and preserves EV_CLEAR.
                    // 1. R|Edge -> R|Edge (same token) rearms the unread byte once and preserves EV_CLEAR.
                    match rt::sys::poll::modify(&mut p, ends.read_fd, tok_r, r_edge) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(1_000_000_000)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        1
                    );
                    assert!(out[0].token == tok_r && out[0].readable);
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    // 2. R|Edge -> RW|Edge (same token) rearms the kept read edge.
                    // 2. R|Edge -> RW|Edge (same token) rearms the kept read edge.
                    match rt::sys::poll::modify(&mut p, ends.read_fd, tok_r, rw_edge) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let n_rw: u64 = match rt::sys::poll::wait(&mut p, &mut out, Some(1_000_000_000))
                    {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let mut saw_r: bool = false;
                    for i in 0..n_rw {
                        if out[i as usize].token == tok_r && out[i as usize].readable {
                            saw_r = true;
                        }
                    }
                    assert!(saw_r);
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    // 2b. RW|Edge -> RW|Edge (same token) rearms the kept read edge too.
                    // 2b. RW|Edge -> RW|Edge (same token) rearms the kept read edge too.
                    match rt::sys::poll::modify(&mut p, ends.read_fd, tok_r, rw_edge) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let n_rwrw: u64 =
                        match rt::sys::poll::wait(&mut p, &mut out, Some(1_000_000_000)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        };
                    let mut saw_r2: bool = false;
                    for i in 0..n_rwrw {
                        if out[i as usize].token == tok_r && out[i as usize].readable {
                            saw_r2 = true;
                        }
                    }
                    assert!(saw_r2);
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    // 3. RW|Edge -> R|Edge (dropping Writable, same token) still rearms the kept read edge.
                    // 3. RW|Edge -> R|Edge (dropping Writable, same token) still rearms the kept read edge.
                    match rt::sys::poll::modify(&mut p, ends.read_fd, tok_r, r_edge) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(1_000_000_000)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        1
                    );
                    assert!(out[0].token == tok_r && out[0].readable);
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    match rt::sys::poll::deregister(&mut p, ends.read_fd) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    // 4. RW|Edge -> RW|Edge and RW|Edge -> W|Edge rearm the kept write edge too.
                    // 4. RW|Edge -> RW|Edge and RW|Edge -> W|Edge rearm the kept write edge too.
                    match rt::sys::poll::register(&mut p, ends.write_fd, tok_w, rw_edge) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let n_w0: u64 = match rt::sys::poll::wait(&mut p, &mut out, Some(1_000_000_000))
                    {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let mut saw_w0: bool = false;
                    for i in 0..n_w0 {
                        if out[i as usize].token == tok_w && out[i as usize].writable {
                            saw_w0 = true;
                        }
                    }
                    assert!(saw_w0);
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    match rt::sys::poll::modify(&mut p, ends.write_fd, tok_w, rw_edge) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let n_w1: u64 = match rt::sys::poll::wait(&mut p, &mut out, Some(1_000_000_000))
                    {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let mut saw_w1: bool = false;
                    for i in 0..n_w1 {
                        if out[i as usize].token == tok_w && out[i as usize].writable {
                            saw_w1 = true;
                        }
                    }
                    assert!(saw_w1);
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    match rt::sys::poll::modify(&mut p, ends.write_fd, tok_w, w_edge) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(1_000_000_000)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        1
                    );
                    assert!(out[0].token == tok_w && out[0].writable);
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    match rt::sys::poll::deregister(&mut p, ends.write_fd) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    Ok(())
                };
                {
                    let _ = match 'try_7: {
                        match rt::raw::sys::poll_test_pipe_sys::pipe_close(ends.read_fd) {
                            Ok(v) => v,
                            Err(e) => break 'try_7 Err(e),
                        };
                        Ok(0i32)
                    } {
                        Ok(v) => v,
                        Err(Errno { .. }) => 0,
                    };
                    let _ = match 'try_8: {
                        match rt::raw::sys::poll_test_pipe_sys::pipe_close(ends.write_fd) {
                            Ok(v) => v,
                            Err(e) => break 'try_8 Err(e),
                        };
                        Ok(0i32)
                    } {
                        Ok(v) => v,
                        Err(Errno { .. }) => 0,
                    };
                }
                end_2__
            };
            let _ = match 'try_9: {
                match rt::sys::poll::close(&mut p) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            end_1__
        }
    });
}

// std/sys/poll_tests.blood
// The wait must have blocked (it began before the cancel) and ended well inside the armed wait's
// one-second scope re-check, so only the native fire's channel signal can have ended it.
#[test]
#[cfg(test)]
fn a_system_poll_wait_ends_early_with_nothing_reported_when_its_task_scope_is_cancelled_from_another_thread()
 {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::poll::Live::provide();
        let _layer_2 = rt::sys::clock::Live::provide();

        let about = rt::Atomic::new(0);
        let res: (u64, u64) = rt::sys::poll_cancel_round(&about, false, PollCancelVia::Native);
        let _ = rt::Atomic::into_inner(about);
        assert_eq!(res.0, 0);
        assert!(res.1 >= 30000000 && res.1 < 900000000);
        Ok(())
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn a_system_poll_wait_timers_ends_early_when_its_task_scope_is_cancelled_and_fires_no_timer() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::poll::Live::provide();
        let _layer_2 = rt::sys::clock::Live::provide();

        let about = rt::Atomic::new(0);
        let res: (u64, u64) = rt::sys::poll_cancel_round(&about, true, PollCancelVia::Native);
        let _ = rt::Atomic::into_inner(about);
        assert_eq!(res.0, 0);
        assert!(res.1 >= 30000000 && res.1 < 900000000);
        Ok(())
    });
}

// std/sys/poll_tests.blood
// A native deterministic fire also signals the armed wait's wake channel, ending it well inside
// the one-second backstop slice.
#[test]
#[cfg(test)]
fn a_system_poll_wait_in_a_native_scope_still_ends_when_tasks_deterministic_cancels_the_scope() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::poll::Live::provide();
        let _layer_2 = rt::sys::clock::Live::provide();

        let about = rt::Atomic::new(0);
        let res: (u64, u64) = rt::sys::poll_cancel_round(&about, false, PollCancelVia::Det);
        let _ = rt::Atomic::into_inner(about);
        assert_eq!(res.0, 0);
        assert!(res.1 >= 30000000 && res.1 < 900000000);
        Ok(())
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn a_cancellation_signal_on_a_waker_s_channel_is_drained_without_reporting_the_waker_s_token() {
    rt::testing::check(|| {
        {
            let _layer_4 = rt::sys::poll::Live::provide();

            let mut p: Poller = rt::sys::poll::open()?;
            let end_1__ = 'defer_1: {
                let w: Waker = match p.waker(rt::sys::WAKE_TOKEN) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let end_2__ = 'defer_2: {
                    let mut out: Vec<PollEvent> = Vec::with_capacity(4);
                    // A zero-timeout probe drains a cancellation signal and reports nothing.
                    // A zero-timeout probe drains a cancellation signal and reports nothing.
                    rt::sys::poll_cancel_wake(p.wake_cell);
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    // Outside any scope a queued cancellation signal (one an earlier scope's wait left) is
                    // drained without cutting the wait short.
                    // Outside any scope a queued cancellation signal (one an earlier scope's wait left) is
                    // drained without cutting the wait short.
                    rt::sys::poll_cancel_wake(p.wake_cell);
                    let t0: u64 = now_ns();
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(200000000)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    assert!(now_ns() - t0 >= 150000000);
                    // Drained: the next wait blocks to its timeout instead of returning on the signal.
                    // Drained: the next wait blocks to its timeout instead of returning on the signal.
                    let t1: u64 = now_ns();
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(50000000)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    assert!(now_ns() - t1 >= 40000000);
                    // A queued Waker wake is reported however short the timeout.
                    // A queued Waker wake is reported however short the timeout.
                    w.wake();
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(1)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        1
                    );
                    assert!(out[0].token == rt::sys::WAKE_TOKEN);
                    // A Waker wake that coincides with a cancellation is still reported, once.
                    // A Waker wake that coincides with a cancellation is still reported, once.
                    rt::sys::poll_cancel_wake(p.wake_cell);
                    w.wake();
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(1000000000)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        1
                    );
                    assert!(out[0].token == rt::sys::WAKE_TOKEN);
                    // A cancellation signal that lands after its Waker wake was reported is not a second event.
                    // A cancellation signal that lands after its Waker wake was reported is not a second event.
                    w.wake();
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(1000000000)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        1
                    );
                    rt::sys::poll_cancel_wake(p.wake_cell);
                    assert_eq!(
                        match rt::sys::poll::wait(&mut p, &mut out, Some(50000000)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    Ok(())
                };
                w.release();
                end_2__
            };
            let _ = match 'try_3: {
                match rt::sys::poll::close(&mut p) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            end_1__
        }
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn system_poll_refuses_the_reserved_cancellation_wake_token_for_a_descriptor() {
    rt::testing::check(|| {
        let _layer_5 = rt::sys::poll::Live::provide();

        let mut ends: PollTestFdPair = PollTestFdPair {
            read_fd: -1,
            write_fd: -1,
        };
        let made: i32 = rt::raw::sys::poll_test_pipe_sys::pipe(&mut ends)?;
        assert_eq!(made, 0);
        let mut p: Poller = rt::sys::poll::open()?;
        let end_1__ = 'defer_1: {
            let refused: bool = match 'try_2: {
                match rt::sys::poll::register(
                    &mut p,
                    ends.read_fd,
                    rt::sys::WAKE_CHANNEL_TOKEN,
                    rt::Interest::of(InterestFlag::Readable),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            };
            assert!(refused);
            match rt::sys::poll::register(
                &mut p,
                ends.read_fd,
                Token { raw: 3 },
                rt::Interest::of(InterestFlag::Readable),
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let moved: bool = match 'try_3: {
                match rt::sys::poll::modify(
                    &mut p,
                    ends.read_fd,
                    rt::sys::WAKE_CHANNEL_TOKEN,
                    rt::Interest::of(InterestFlag::Readable),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            };
            assert!(moved);
            let _ = match rt::raw::sys::poll_test_pipe_sys::pipe_close(ends.write_fd) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let _ = match rt::raw::sys::poll_test_pipe_sys::pipe_close(ends.read_fd) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            Ok(())
        };
        let _ = match 'try_4: {
            match rt::sys::poll::close(&mut p) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(true)
        } {
            Ok(v) => v,
            Err(IoError { .. }) => false,
        };
        end_1__
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn poll_test_rejects_negative_fd_with_ebadf_and_wake_channel_token_with_invalid() {
    rt::testing::check(|| {
        {
            let _layer_8 = rt::sys::poll::Test::provide();

            let mut p: Poller = rt::sys::poll::open()?;
            let end_1__ = 'defer_1: {
                let neg_reg: bool = match 'try_2: {
                    match rt::sys::poll::register(
                        &mut p,
                        -1,
                        Token { raw: 9 },
                        rt::Interest::of(InterestFlag::Readable),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => {
                        matches!(kind, IoKind::Other(code) if code == libc::EBADF)
                    }
                };
                // fd < 0 takes precedence over empty interest, matching Poll.Live.
                // fd < 0 takes precedence over empty interest, matching Poll.Live.
                let neg_empty_reg: bool = match 'try_3: {
                    match rt::sys::poll::register(
                        &mut p,
                        -1,
                        Token { raw: 9 },
                        rt::Interest::empty(),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => {
                        matches!(kind, IoKind::Other(code) if code == libc::EBADF)
                    }
                };
                let neg_mod: bool = match 'try_4: {
                    match rt::sys::poll::modify(
                        &mut p,
                        -1,
                        Token { raw: 9 },
                        rt::Interest::of(InterestFlag::Readable),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => {
                        matches!(kind, IoKind::Other(code) if code == libc::EBADF)
                    }
                };
                let neg_empty_mod: bool = match 'try_5: {
                    match rt::sys::poll::modify(&mut p, -1, Token { raw: 9 }, rt::Interest::empty())
                    {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => {
                        matches!(kind, IoKind::Other(code) if code == libc::EBADF)
                    }
                };
                assert!(neg_reg && neg_empty_reg && neg_mod && neg_empty_mod);
                let wake_reg: bool = match 'try_6: {
                    match rt::sys::poll::register(
                        &mut p,
                        7,
                        rt::sys::WAKE_CHANNEL_TOKEN,
                        rt::Interest::of(InterestFlag::Readable),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                };
                assert!(wake_reg && rt::sys::test_poll_count(&p) == 0);
                match rt::sys::poll::register(
                    &mut p,
                    7,
                    Token { raw: 3 },
                    rt::Interest::of(InterestFlag::Readable),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let wake_mod: bool = match 'try_7: {
                    match rt::sys::poll::modify(
                        &mut p,
                        7,
                        rt::sys::WAKE_CHANNEL_TOKEN,
                        rt::Interest::of(InterestFlag::Readable),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                };
                assert!(wake_mod && rt::sys::test_poll_registered(&p, 7));
                // fd == 0 remains valid.
                // fd == 0 remains valid.
                match rt::sys::poll::register(
                    &mut p,
                    0,
                    Token { raw: 4 },
                    rt::Interest::of(InterestFlag::Readable),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(rt::sys::test_poll_count(&p), 2);
                Ok(())
            };
            let _ = rt::sys::poll::close(&mut p);
            end_1__
        }
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn test_poll_tag_round_trips_on_poll_test_without_registering_an_fd_and_rejects_closed_or_system_pollers()
 {
    rt::testing::check(|| {
        {
            let _layer_2 = rt::sys::poll::Test::provide();

            let mut p: Poller = rt::sys::poll::open()?;
            assert!(matches!(rt::sys::test_poll_tag(&p), None));
            rt::sys::test_poll_set_tag(&mut p, 42)?;
            assert!(
                matches!(rt::sys::test_poll_tag(&p), Some(42)) && rt::sys::test_poll_count(&p) == 0
            );
            rt::sys::test_poll_set_tag(&mut p, 0)?;
            assert!(
                matches!(rt::sys::test_poll_tag(&p), Some(0)) && rt::sys::test_poll_count(&p) == 0
            );
            rt::sys::poll::close(&mut p)?;
            assert!(matches!(rt::sys::test_poll_tag(&p), None));
            let set_closed: bool = match 'try_1: {
                match rt::sys::test_poll_set_tag(&mut p, 99) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            };
            assert!(set_closed && matches!(rt::sys::test_poll_tag(&p), None));
        }
        {
            let _layer_5 = rt::sys::poll::Live::provide();

            let mut sp: Poller = rt::sys::poll::open()?;
            let end_3__ = {
                assert!(matches!(rt::sys::test_poll_tag(&sp), None));
                let set_sys: bool = match 'try_4: {
                    match rt::sys::test_poll_set_tag(&mut sp, 7) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                };
                assert!(set_sys && matches!(rt::sys::test_poll_tag(&sp), None));
                Ok(())
            };
            let _ = rt::sys::poll::close(&mut sp);
            end_3__
        }
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn poller_is_system_distinguishes_live_system_queues_from_mock_and_closed_queues() {
    rt::testing::check(|| {
        let raw_mock: Poller = rt::sys::test_poller();
        assert!(!raw_mock.is_system() && !rt::Poller::is_system(&raw_mock));
        {
            let _layer_1 = rt::sys::poll::Test::provide();

            let mut mp: Poller = rt::sys::poll::open()?;
            assert!(!mp.is_system() && !rt::Poller::is_system(&mp));
            rt::sys::poll::close(&mut mp)?;
            assert!(!mp.is_system() && !rt::Poller::is_system(&mp));
        }
        {
            let _layer_2 = rt::sys::poll::Live::provide();

            let mut sp: Poller = rt::sys::poll::open()?;
            assert!(sp.is_system() && rt::Poller::is_system(&sp));
            rt::sys::poll::close(&mut sp)?;
            assert!(!sp.is_system() && !rt::Poller::is_system(&sp));
            Ok(())
        }
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn poller_was_interrupted_starts_false_reflects_interruption_clears_on_wait_close_and_rejects_non_mock_setter()
 {
    rt::testing::check(|| {
        {
            let _layer_2 = rt::sys::poll::Test::provide();

            let mut p: Poller = rt::sys::poll::open()?;
            let mut out: Vec<PollEvent> = Vec::with_capacity(2);
            assert!(!p.was_interrupted() && !rt::Poller::was_interrupted(&p));
            rt::sys::test_poll_set_interrupted(&mut p, true)?;
            assert!(p.was_interrupted() && rt::Poller::was_interrupted(&p));
            rt::sys::test_poll_set_interrupted(&mut p, false)?;
            assert!(!p.was_interrupted());
            // A clean wait clears a previously interrupted flag.
            // A clean wait clears a previously interrupted flag.
            rt::sys::test_poll_set_interrupted(&mut p, true)?;
            assert_eq!(rt::sys::poll::wait(&mut p, &mut out, Some(0))?, 0);
            assert!(!p.was_interrupted());
            // Closing clears the flag and refuses subsequent mock setter writes.
            // Closing clears the flag and refuses subsequent mock setter writes.
            rt::sys::test_poll_set_interrupted(&mut p, true)?;
            rt::sys::poll::close(&mut p)?;
            assert!(!p.was_interrupted());
            let set_closed: bool = match 'try_1: {
                match rt::sys::test_poll_set_interrupted(&mut p, true) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            };
            assert!(set_closed && !p.was_interrupted());
        }
        {
            let _layer_4 = rt::sys::poll::Live::provide();

            let mut sp: Poller = rt::sys::poll::open()?;
            let mut out: Vec<PollEvent> = Vec::with_capacity(2);
            assert!(!sp.was_interrupted() && !rt::Poller::was_interrupted(&sp));
            let set_sys: bool = match 'try_3: {
                match rt::sys::test_poll_set_interrupted(&mut sp, true) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            };
            assert!(set_sys && !sp.was_interrupted());
            // Reflects an interrupted wait flag set by the kernel backend and clears on the next clean wait.
            // Reflects an interrupted wait flag set by the kernel backend and clears on the next clean wait.
            sp.interrupted = true;
            assert!(sp.was_interrupted());
            assert_eq!(rt::sys::poll::wait(&mut sp, &mut out, Some(0))?, 0);
            assert!(!sp.was_interrupted());
            // Closing a system poller also clears the interrupted flag.
            // Closing a system poller also clears the interrupted flag.
            sp.interrupted = true;
            rt::sys::poll::close(&mut sp)?;
            assert!(!sp.was_interrupted());
            Ok(())
        }
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn poll_wait_clears_out_before_validation_on_poll_test_and_poll_live() {
    rt::testing::check(|| {
        let stale: PollEvent = PollEvent {
            token: Token { raw: 0xDEAD },
            readable: true,
            writable: true,
            hangup: false,
            error: false,
        };
        {
            let _layer_7 = rt::sys::poll::Test::provide();

            let mut p: Poller = rt::sys::poll::open()?;
            rt::sys::poll::register(
                &mut p,
                10,
                Token { raw: 1 },
                rt::Interest::of(InterestFlag::Readable),
            )?;
            let mut out: Vec<PollEvent> = Vec::with_capacity(4);
            let cap0: u64 = out.capacity() as u64;
            // Timeout with no ready events clears stale entries while keeping capacity.
            // Timeout with no ready events clears stale entries while keeping capacity.
            out.push(stale);
            assert_eq!(rt::sys::poll::wait(&mut p, &mut out, Some(0))?, 0);
            assert!(out.is_empty() && out.capacity() as u64 == cap0);
            // Ready event cleanly replaces stale entries.
            // Ready event cleanly replaces stale entries.
            out.push(stale);
            rt::sys::test_poll_ready(&mut p, 10, rt::ReadySet::of(Ready::Readable))?;
            assert_eq!(rt::sys::poll::wait(&mut p, &mut out, Some(0))?, 1);
            assert!(out.len() == 1 && out[0].token.raw == 1 && out[0].readable && !out[0].writable);
            // System poller rejected by Poll.Test still clears out.
            // System poller rejected by Poll.Test still clears out.
            let mut sp: Poller = {
                let _layer_1 = rt::sys::poll::Live::provide();

                rt::sys::poll::open()?
            };
            let end_2__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_2: {
                rt::Flow::Value({
                    let sys_err: bool = match 'try_3: {
                        let _ = match rt::sys::poll::wait(&mut sp, &mut out, Some(0)) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                    };
                    assert!(sys_err && out.is_empty() && out.capacity() as u64 == cap0);
                    // Closed mock poller clears out without counting as a served wait.
                    // Closed mock poller clears out without counting as a served wait.
                    let waits_before: u64 = rt::sys::test_poll_waits(&p);
                    match rt::sys::poll::close(&mut p) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                    };
                    out.push(stale);
                    let closed_err: bool = match 'try_4: {
                        let _ = match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, .. }) => kind == IoKind::Invalid,
                    };
                    assert!(
                        closed_err
                            && out.is_empty()
                            && out.capacity() as u64 == cap0
                            && rt::sys::test_poll_waits(&p) == waits_before
                    );
                })
            };
            let _ = match 'try_5: {
                {
                    let _layer_6 = rt::sys::poll::Live::provide();

                    match rt::sys::poll::close(&mut sp) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    }
                }
                Ok(true)
            } {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            match end_2__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        {
            let _layer_13 = rt::sys::poll::Live::provide();

            let mut sp: Poller = rt::sys::poll::open()?;
            let mut out: Vec<PollEvent> = Vec::with_capacity(4);
            let cap0: u64 = out.capacity() as u64;
            // Timeout with no ready events clears stale entries while keeping capacity.
            // Timeout with no ready events clears stale entries while keeping capacity.
            out.push(stale);
            assert_eq!(rt::sys::poll::wait(&mut sp, &mut out, Some(0))?, 0);
            assert!(out.is_empty() && out.capacity() as u64 == cap0);
            // Mock poller rejected by Poll.Live still clears out.
            // Mock poller rejected by Poll.Live still clears out.
            let mut mp: Poller = rt::sys::test_poller();
            out.push(stale);
            let mock_err: bool = match 'try_8: {
                let _ = match rt::sys::poll::wait(&mut mp, &mut out, Some(0)) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            };
            assert!(mock_err && out.is_empty() && out.capacity() as u64 == cap0);
            // Closed system poller clears out.
            // Closed system poller clears out.
            rt::sys::poll::close(&mut sp)?;
            out.push(stale);
            let closed_err: bool = match 'try_9: {
                let _ = match rt::sys::poll::wait(&mut sp, &mut out, Some(0)) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Invalid,
            };
            assert!(closed_err && out.is_empty() && out.capacity() as u64 == cap0);
            // Invalid raw kernel queue descriptor fails EBADF with out cleared.
            // Invalid raw kernel queue descriptor fails EBADF with out cleared.
            if cfg!(target_os = "linux") || cfg!(target_os = "macos") {
                let layout: EpollLayout = rt::os::epoll_layout(rt::os::host_cpu());
                let mut bad: Poller = Poller {
                    fd: 999999,
                    shape: EpollShape {
                        stride: layout.stride as u8,
                        data_word: layout.data_at as u8,
                    },
                    regs: Vec::new(),
                    waits: 0,
                    last_timeout: None,
                    darwin_regs: rt::Map::new(),
                    test_tag: None,
                    wake_cell: 0,
                    wait_mode: LinuxWaitMode::Pwait2,
                    win_fds: Vec::new(),
                    win_meta: Vec::new(),
                    win_cursor: 0,
                    interrupted: false,
                    timed_out_ns: None,
                };
                out.push(stale);
                let badf_err: bool = match 'try_10: {
                    let _ = match rt::sys::poll::wait(&mut bad, &mut out, Some(0)) {
                        Ok(v) => v,
                        Err(e) => break 'try_10 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => {
                        matches!(kind, IoKind::Other(code) if code == libc::EBADF)
                    }
                };
                assert!(badf_err && out.is_empty() && out.capacity() as u64 == cap0);
            }
            // Cross-target backend helpers clear out before returning ENOSYS.
            // Cross-target backend helpers clear out before returning ENOSYS.
            if !cfg!(target_os = "macos") {
                let mut intr: bool = false;
                let mut timed: Option<u64> = None;
                out.push(stale);
                let nosys: bool = match 'try_11: {
                    let _ =
                        match rt::sys::darwin_wait(-1, 0, &mut out, Some(0), &mut intr, &mut timed)
                        {
                            Ok(v) => v,
                            Err(e) => break 'try_11 Err(e),
                        };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => {
                        matches!(kind, IoKind::Other(code) if code == libc::ENOSYS)
                    }
                };
                assert!(
                    nosys
                        && matches!(timed, None)
                        && out.is_empty()
                        && out.capacity() as u64 == cap0
                );
            }
            {
                out.push(stale);
                sp.timed_out_ns = Some(1);
                let nosys: bool = match 'try_12: {
                    let _ = match rt::sys::win_poll_wait(&mut sp, &mut out, Some(0)) {
                        Ok(v) => v,
                        Err(e) => break 'try_12 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => {
                        matches!(kind, IoKind::Other(code) if code == libc::ENOSYS)
                    }
                };
                assert!(nosys && out.is_empty() && out.capacity() as u64 == cap0);
                assert!(matches!(sp.timed_out_ns, None));
                Ok(())
            }
        }
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn poll_batch_stays_64_and_epollevents512_layout_holds_512_events() {
    rt::testing::check(|| {
        assert_eq!(rt::sys::POLL_BATCH, 64);
        assert_eq!(rt::sys::LINUX_POLL_BATCH, 512);
        assert_eq!(std::mem::size_of::<EpollEvents512>() as u64, 8192);
        assert_eq!(std::mem::align_of::<EpollEvents512>() as u64, 4);
        Ok(())
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn system_poll_drains_128_ready_pipe_descriptors_in_one_linux_epoll_batch() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        assert_eq!(rt::sys::POLL_BATCH, 64);
        {
            let _layer_10 = rt::sys::poll::Live::provide();

            let count: u64 = 128;
            let mut r_fds: Vec<i32> = Vec::with_capacity(count as usize);
            let mut w_fds: Vec<i32> = Vec::with_capacity(count as usize);
            let end_1__ = 'defer_1: {
                for _i in 0u64..count {
                    let mut ends = PollTestFdPair {
                        read_fd: -1,
                        write_fd: -1,
                    };
                    let made: i32 = match rt::raw::sys::poll_test_pipe_sys::pipe(&mut ends) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    assert!(made == 0 && ends.read_fd >= 0 && ends.write_fd >= 0);
                    r_fds.push(ends.read_fd);
                    w_fds.push(ends.write_fd);
                }
                let mut p: Poller = match rt::sys::poll::open() {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let end_3__ = 'defer_3: {
                    let byte = PollTestByte { byte: 42 };
                    for i in 0u64..count {
                        match rt::sys::poll::register(
                            &mut p,
                            r_fds[i as usize],
                            Token { raw: i + 1 },
                            rt::Interest::of(InterestFlag::Readable),
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_3 Err(e.into()),
                        };
                        let wrote: i64 = match rt::raw::sys::poll_test_pipe_sys::pipe_write(
                            w_fds[i as usize],
                            byte,
                            1,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_3 Err(e.into()),
                        };
                        assert_eq!(wrote, 1);
                    }
                    let mut out: Vec<PollEvent> = Vec::with_capacity(count as usize);
                    let lit: u64 = match rt::sys::poll::wait(&mut p, &mut out, Some(2_000_000_000))
                    {
                        Ok(v) => v,
                        Err(e) => break 'defer_3 Err(e.into()),
                    };
                    assert!(lit == count && out.len() as u64 == count);
                    let mut seen: [bool; 128] = [false; 128];
                    for i in 0u64..lit {
                        let tok: u64 = out[i as usize].token.raw;
                        assert!(
                            tok >= 1
                                && tok <= count
                                && out[i as usize].readable
                                && !seen[(tok - 1) as usize]
                        );
                        seen[(tok - 1) as usize] = true;
                    }
                    Ok(())
                };
                let _ = match 'try_6: {
                    match rt::sys::poll::close(&mut p) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    Ok(true)
                } {
                    Ok(v) => v,
                    Err(IoError { .. }) => false,
                };
                end_3__
            };
            for i in 0u64..r_fds.len() as u64 {
                let _ = match 'try_8: {
                    match rt::raw::sys::poll_test_pipe_sys::pipe_close(r_fds[i as usize]) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    };
                    Ok(0i32)
                } {
                    Ok(v) => v,
                    Err(Errno { .. }) => 0,
                };
                let _ = match 'try_9: {
                    match rt::raw::sys::poll_test_pipe_sys::pipe_close(w_fds[i as usize]) {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    };
                    Ok(0i32)
                } {
                    Ok(v) => v,
                    Err(Errno { .. }) => 0,
                };
            }
            end_1__
        }
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn interest_layout_and_set_operations() {
    rt::testing::check(|| {
        assert_eq!(std::mem::size_of::<Interest>() as u64, 1);
        assert_eq!(std::mem::size_of::<PollReg>() as u64, 16);
        assert_eq!(std::mem::size_of::<WinPollMeta>() as u64, 24);
        let empty: Interest = rt::Interest::empty();
        assert!(empty.is_empty());
        assert!(
            !empty.contains(InterestFlag::Readable)
                && !empty.contains(InterestFlag::Writable)
                && !empty.contains(InterestFlag::Edge)
        );
        let r: Interest = rt::Interest::of(InterestFlag::Readable);
        let w: Interest = rt::Interest::of(InterestFlag::Writable);
        let e: Interest = rt::Interest::of(InterestFlag::Edge);
        let rw: Interest = r.with(InterestFlag::Writable);
        let we: Interest = w.with(InterestFlag::Edge);
        assert!(!r.is_empty() && r.with(InterestFlag::Readable) == r && r != w);
        assert!(rw == r.union(w) && rw == w.union(r));
        assert!(
            rw.contains(InterestFlag::Readable)
                && rw.contains(InterestFlag::Writable)
                && !rw.contains(InterestFlag::Edge)
        );
        assert!(rw.union(empty) == rw && empty.union(rw) == rw);
        let rwe: Interest = rw.union(e);
        let copy: Interest = rwe;
        assert!(
            copy.contains(InterestFlag::Readable)
                && copy.contains(InterestFlag::Writable)
                && copy.contains(InterestFlag::Edge)
        );
        assert!(rw.intersection(we) == w && we.intersection(rw) == w);
        assert!(
            rwe.intersection(r) == r
                && r.intersection(e) == empty
                && rwe.intersection(empty).is_empty()
        );
        Ok(())
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn readyset_layout_and_set_operations() {
    rt::testing::check(|| {
        assert_eq!(std::mem::size_of::<ReadySet>() as u64, 1);
        let empty: ReadySet = rt::ReadySet::empty();
        assert!(empty.is_empty());
        assert!(
            !empty.contains(Ready::Readable)
                && !empty.contains(Ready::Writable)
                && !empty.contains(Ready::Hangup)
                && !empty.contains(Ready::Failed)
        );
        let r: ReadySet = rt::ReadySet::of(Ready::Readable);
        let w: ReadySet = rt::ReadySet::of(Ready::Writable);
        let h: ReadySet = rt::ReadySet::of(Ready::Hangup);
        let f: ReadySet = rt::ReadySet::of(Ready::Failed);
        let rw: ReadySet = r.with(Ready::Writable);
        let wh: ReadySet = w.with(Ready::Hangup);
        let hf: ReadySet = h.with(Ready::Failed);
        assert!(!r.is_empty() && r.with(Ready::Readable) == r && h != f);
        assert!(rw == r.union(w) && rw == w.union(r));
        assert!(rw.union(empty) == rw && empty.union(hf) == hf);
        let all: ReadySet = rw.union(hf);
        let copy: ReadySet = all;
        assert!(
            copy.contains(Ready::Readable)
                && copy.contains(Ready::Writable)
                && copy.contains(Ready::Hangup)
                && copy.contains(Ready::Failed)
        );
        assert!(!hf.contains(Ready::Readable) && !hf.contains(Ready::Writable));
        assert!(rw.intersection(wh) == w && wh.intersection(hf) == h);
        assert!(
            all.intersection(f) == f
                && rw.intersection(hf) == empty
                && all.intersection(empty).is_empty()
        );
        Ok(())
    });
}

// std/sys/poll_tests.blood
#[test]
#[cfg(test)]
fn poll_test_readyset_delivers_hangup_and_failed_and_clears_with_empty() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::poll::Test::provide();

        let mut p: Poller = rt::sys::poll::open()?;
        let end_1__ = 'defer_1: {
            match rt::sys::poll::register(
                &mut p,
                44,
                Token { raw: 44 },
                rt::Interest::of(InterestFlag::Readable),
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let mut out: Vec<PollEvent> = Vec::new();
            match rt::sys::test_poll_ready(&mut p, 44, rt::ReadySet::of(Ready::Hangup)) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(
                match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                1
            );
            assert!(!out[0].readable && !out[0].writable && out[0].hangup && !out[0].error);
            match rt::sys::test_poll_ready(&mut p, 44, rt::ReadySet::of(Ready::Failed)) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(
                match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                1
            );
            assert!(!out[0].readable && !out[0].writable && !out[0].hangup && out[0].error);
            match rt::sys::test_poll_ready(&mut p, 44, rt::ReadySet::of(Ready::Readable)) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            match rt::sys::test_poll_ready(&mut p, 44, rt::ReadySet::empty()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(
                match rt::sys::poll::wait(&mut p, &mut out, Some(0)) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                0
            );
            Ok(())
        };
        let _ = rt::sys::poll::close(&mut p);
        end_1__
    });
}
