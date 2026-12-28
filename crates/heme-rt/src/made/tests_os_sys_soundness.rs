//! Translated from `std.tests.os_sys_soundness`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os_sys_soundness_tests.blood
#[test]
#[cfg(test)]
fn one_leaf_is_one_path_component_under_each_flavor_s_rules() {
    rt::testing::check(|| {
        // POSIX: a backslash and a colon are ordinary name bytes; a slash, `..` and a NUL are not.
        // POSIX: a backslash and a colon are ordinary name bytes; a slash, `..` and a NUL are not.
        for &leaf in ["a\\b", "foo:bar", "leaf", ".hidden", "..leaf", "a b"].iter() {
            assert_eq!(rt::sys::leaf_code(false, leaf.as_bytes()), 0);
        }
        for &leaf in ["a/b", "sub/leaf", "..", ".", "", "/", "a\0b"].iter() {
            assert_eq!(rt::sys::leaf_code(false, leaf.as_bytes()), libc::EINVAL);
        }
        // Windows: a backslash and a drive colon are separators or worse, so `..\victim`, `sub\leaf`,
        // `C:\victim`, `C:foo` and `\\server\share` can never name one leaf.
        // Windows: a backslash and a drive colon are separators or worse, so `..\victim`, `sub\leaf`,
        // `C:\victim`, `C:foo` and `\\server\share` can never name one leaf.
        for &leaf in [
            "..\\victim",
            "C:\\victim",
            "\\\\server\\share\\victim",
            "C:foo",
            "sub\\leaf",
            "a\\..\\b",
            "C:",
        ]
        .iter()
        {
            assert_eq!(rt::sys::leaf_code(true, leaf.as_bytes()), libc::EINVAL);
        }
        for &leaf in ["a/b", "sub/leaf", "..", ".", "", "/", "a\0b"].iter() {
            assert_eq!(rt::sys::leaf_code(true, leaf.as_bytes()), libc::EINVAL);
        }
        // The Windows flavor still takes an ordinary name with none of those bytes.
        // The Windows flavor still takes an ordinary name with none of those bytes.
        for &leaf in ["leaf", ".hidden", "..leaf", "a b"].iter() {
            assert_eq!(rt::sys::leaf_code(true, leaf.as_bytes()), 0);
        }
        Ok(())
    });
}

// std/os_sys_soundness_tests.blood
#[test]
#[cfg(test)]
fn recursive_removal_requires_a_real_leaf_before_making_any_filesystem_call() {
    rt::testing::check(|| {
        // Exercise only the pure guard on dangerous inputs per flavor, keeping legal POSIX paths intact.
        // Exercise only the pure guard on dangerous inputs per flavor, keeping legal POSIX paths intact.
        let posix_bad: Vec<Str> = vec![
            Str::new(),
            Str::lit("/"),
            Str::lit("///"),
            Str::lit("."),
            Str::lit(".."),
            Str::lit("./"),
            Str::lit("../"),
            Str::lit("dir/."),
            Str::lit("dir/..//"),
        ];
        for path in posix_bad.iter() {
            let code = match 'try_2: {
                let _ = match rt::remove_tree_target_in(PathFlavor::Posix, path) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(0i32)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(code, libc::EINVAL);
        }
        assert_eq!(
            &*rt::remove_tree_target_in(PathFlavor::Posix, "dir/leaf///")?,
            "dir/leaf"
        );
        assert_eq!(
            &*rt::remove_tree_target_in(PathFlavor::Posix, "//tmp/leaf///")?,
            "//tmp/leaf"
        );
        assert_eq!(&*rt::remove_tree_target_in(PathFlavor::Posix, "\\")?, "\\");
        assert_eq!(
            &*rt::remove_tree_target_in(PathFlavor::Posix, "C:\\")?,
            "C:\\"
        );
        let win_bad: Vec<Str> = vec![
            Str::new(),
            Str::lit("/"),
            Str::lit("\\"),
            Str::lit("C:"),
            Str::lit("C:."),
            Str::lit("C:.."),
            Str::lit("C:\\"),
            Str::lit("C:/"),
            Str::lit("\\\\host\\share\\"),
            Str::lit("\\\\?\\C:\\"),
            Str::lit("\\\\.\\COM1"),
            Str::lit("dir\\.."),
        ];
        for path in win_bad.iter() {
            let code = match 'try_4: {
                let _ = match rt::remove_tree_target_in(PathFlavor::Windows, path) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(0i32)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            assert_eq!(code, libc::EINVAL);
        }
        assert_eq!(
            &*rt::remove_tree_target_in(PathFlavor::Windows, "C:\\dir\\leaf\\\\\\")?,
            "C:\\dir\\leaf"
        );
        {
            let _layer_6 = rt::sys::SystemFs::provide();

            let invalid = match 'try_5: {
                match rt::sys::fs::make_dir_all("") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => matches!(kind, IoKind::Invalid),
            };
            assert!(invalid);
            Ok(())
        }
    });
}

// std/os_sys_soundness_tests.blood
#[test]
#[cfg(test)]
fn system_poll_rejects_duplicate_registrations_without_replacing_the_original_token() {
    rt::testing::check(|| {
        {
            let _layer_7 = rt::sys::poll::Live::provide();

            let mut ends = PipePair {
                read: -1,
                write: -1,
            };
            let _ = rt::raw::sys::proc_sys::pipe(&mut ends)?;
            let end_1__ = {
                let end_2__ = 'defer_2: {
                    let mut p = match rt::sys::poll::open() {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let end_3__ = 'defer_3: {
                        let read = rt::Interest::of(InterestFlag::Readable);
                        match rt::sys::poll::register(&mut p, ends.read, Token { raw: 7 }, read) {
                            Ok(v) => v,
                            Err(e) => break 'defer_3 Err(e.into()),
                        };
                        let duplicate = match 'try_4: {
                            match rt::sys::poll::register(&mut p, ends.read, Token { raw: 8 }, read)
                            {
                                Ok(v) => v,
                                Err(e) => break 'try_4 Err(e),
                            };
                            Ok(false)
                        } {
                            Ok(v) => v,
                            Err(IoError { kind, .. }) => matches!(kind, IoKind::Exists),
                        };
                        assert!(duplicate);
                        match rt::os::write_raw_all(ends.write, b"x") {
                            Ok(v) => v,
                            Err(e) => break 'defer_3 Err(e.into()),
                        };
                        let mut events: Vec<PollEvent> = Vec::new();
                        assert_eq!(
                            match rt::sys::poll::wait(&mut p, &mut events, Some(0)) {
                                Ok(v) => v,
                                Err(e) => break 'defer_3 Err(e.into()),
                            },
                            1
                        );
                        assert_eq!(events[0].token.raw, 7);
                        match rt::sys::poll::modify(&mut p, ends.read, Token { raw: 9 }, read) {
                            Ok(v) => v,
                            Err(e) => break 'defer_3 Err(e.into()),
                        };
                        match rt::sys::poll::deregister(&mut p, ends.read) {
                            Ok(v) => v,
                            Err(e) => break 'defer_3 Err(e.into()),
                        };
                        match rt::sys::poll::deregister(&mut p, ends.read) {
                            Ok(v) => v,
                            Err(e) => break 'defer_3 Err(e.into()),
                        };
                        match rt::sys::poll::register(&mut p, ends.read, Token { raw: 10 }, read) {
                            Ok(v) => v,
                            Err(e) => break 'defer_3 Err(e.into()),
                        };
                        assert_eq!(
                            match rt::sys::poll::wait(&mut p, &mut events, Some(0)) {
                                Ok(v) => v,
                                Err(e) => break 'defer_3 Err(e.into()),
                            },
                            1
                        );
                        assert_eq!(events[0].token.raw, 10);
                        // Closing a registered descriptor without deregistering must evict stale Darwin tracking
                        // when the kernel reuses that lowest free descriptor number.
                        // Closing a registered descriptor without deregistering must evict stale Darwin tracking
                        // when the kernel reuses that lowest free descriptor number.
                        let closed_fd = ends.read;
                        rt::sys::close_raw(closed_fd);
                        ends.read = -1;
                        let mut reused = PipePair {
                            read: -1,
                            write: -1,
                        };
                        let _ = match rt::raw::sys::proc_sys::pipe(&mut reused) {
                            Ok(v) => v,
                            Err(e) => break 'defer_3 Err(e.into()),
                        };
                        let end_5__ = {
                            let end_6__ = 'defer_6: {
                                assert_eq!(reused.read, closed_fd);
                                match rt::sys::poll::register(
                                    &mut p,
                                    reused.read,
                                    Token { raw: 11 },
                                    read,
                                ) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_6 Err(e.into()),
                                };
                                match rt::os::write_raw_all(reused.write, b"y") {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_6 Err(e.into()),
                                };
                                assert_eq!(
                                    match rt::sys::poll::wait(&mut p, &mut events, Some(0)) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_6 Err(e.into()),
                                    },
                                    1
                                );
                                assert_eq!(events[0].token.raw, 11);
                                Ok(())
                            };
                            rt::sys::close_raw(reused.write);
                            end_6__
                        };
                        rt::sys::close_raw(reused.read);
                        end_5__
                    };
                    let _ = rt::sys::poll::close(&mut p);
                    end_3__
                };
                rt::sys::close_raw(ends.write);
                end_2__
            };
            rt::sys::close_raw(ends.read);
            end_1__
        }
    });
}

// std/os_sys_soundness_tests.blood
#[test]
#[cfg(test)]
fn epoll_rejects_one_slot_before_changes_and_deleting_write_only_interest_removes_the_watch() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        {
            let ep = rt::raw::os::epoll_sys::epoll_create1(rt::os::EPOLL_CLOEXEC)?;
            let end_1__ = 'defer_1: {
                let fd = match rt::raw::os::epoll_sys::eventfd(1, rt::os::EFD_NONBLOCK_CLOEXEC) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let end_2__ = 'defer_2: {
                    let add =
                        rt::Kevent64::change(fd as u64, rt::os::EVFILT_WRITE, rt::os::EV_ADD, 7);
                    let changes = &mut rt::filled::<Kevent64>(add, 1)[..];
                    let one = &mut rt::filled::<Kevent64>(rt::Kevent64::zero(), 1)[..];
                    let code = match 'try_3: {
                        let _ = match rt::os::epoll_wait_kevents(
                            ep,
                            changes,
                            one,
                            Some(Timespec { sec: 0, nsec: 0 }),
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        Ok(0i32)
                    } {
                        Ok(v) => v,
                        Err(Errno { code }) => code,
                    };
                    assert_eq!(code, libc::EINVAL);
                    let arch = rt::os::host_cpu();
                    let empty_entry = rt::os::ep_entry_for(arch, 0, 0);
                    assert_eq!(
                        rt::os::ep_ctl(ep, rt::os::EPOLL_CTL_DEL, fd, empty_entry),
                        libc::ENOENT
                    );
                    let none = &mut rt::filled::<Kevent64>(rt::Kevent64::zero(), 0)[..];
                    assert_eq!(
                        match rt::os::epoll_wait_kevents(ep, changes, none, None) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    assert_eq!(
                        rt::os::ep_apply(
                            ep,
                            rt::Kevent64::change(
                                fd as u64,
                                rt::os::EVFILT_WRITE,
                                rt::os::EV_DELETE,
                                0
                            )
                        ),
                        0
                    );
                    assert_eq!(
                        rt::os::ep_ctl(ep, rt::os::EPOLL_CTL_DEL, fd, empty_entry),
                        libc::ENOENT
                    );
                    Ok(())
                };
                rt::sys::close_raw(fd);
                end_2__
            };
            rt::sys::close_raw(ep);
            end_1__
        }
    });
}

// std/os_sys_soundness_tests.blood
#[test]
#[cfg(test)]
fn epoll_duplicate_read_does_not_arm_write_and_deleting_write_retains_level_reads_and_their_tag() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        {
            let ep = rt::raw::os::epoll_sys::epoll_create1(rt::os::EPOLL_CLOEXEC)?;
            let end_1__ = 'defer_1: {
                let fd = match rt::raw::os::epoll_sys::eventfd(1, rt::os::EFD_NONBLOCK_CLOEXEC) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let end_2__ = 'defer_2: {
                    let read =
                        rt::Kevent64::change(fd as u64, rt::os::EVFILT_READ, rt::os::EV_ADD, 11);
                    let write =
                        rt::Kevent64::change(fd as u64, rt::os::EVFILT_WRITE, rt::os::EV_ADD, 11);
                    let no_write = rt::Kevent64::change(
                        fd as u64,
                        rt::os::EVFILT_WRITE,
                        rt::os::EV_DISABLE,
                        0,
                    );
                    let changes = &mut rt::filled::<Kevent64>(rt::Kevent64::zero(), 0)[..];
                    let events = &mut rt::filled::<Kevent64>(rt::Kevent64::zero(), 2)[..];
                    let poll: Option<Timespec> = Some(Timespec { sec: 0, nsec: 0 });
                    assert_eq!(rt::os::ep_apply(ep, read), 0);
                    assert_eq!(rt::os::ep_apply(ep, read), 0);
                    assert_eq!(
                        match rt::os::epoll_wait_kevents(ep, changes, events, poll) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        1
                    );
                    assert_eq!(events[0].filter, rt::os::EVFILT_READ);
                    assert_eq!(rt::os::ep_apply(ep, write), 0);
                    assert_eq!(
                        match rt::os::epoll_wait_kevents(ep, changes, events, poll) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        2
                    );
                    assert_eq!(rt::os::ep_apply(ep, no_write), 0);
                    // Don't drain eventfd: level-triggered readiness must be reported again.
                    // Don't drain eventfd: level-triggered readiness must be reported again.
                    for _ in 0u64..2 {
                        assert_eq!(
                            match rt::os::epoll_wait_kevents(ep, changes, events, poll) {
                                Ok(v) => v,
                                Err(e) => break 'defer_2 Err(e.into()),
                            },
                            1
                        );
                        assert_eq!(events[0].filter, rt::os::EVFILT_READ);
                        assert_eq!(events[0].udata, 11);
                    }
                    Ok(())
                };
                rt::sys::close_raw(fd);
                end_2__
            };
            rt::sys::close_raw(ep);
            end_1__
        }
    });
}

// std/os_sys_soundness_tests.blood
#[test]
#[cfg(test)]
fn epoll_adding_a_second_direction_preserves_one_shot_and_edge_triggered_modes() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        {
            let ep = rt::raw::os::epoll_sys::epoll_create1(rt::os::EPOLL_CLOEXEC)?;
            let end_1__ = 'defer_1: {
                let fd = match rt::raw::os::epoll_sys::eventfd(1, rt::os::EFD_NONBLOCK_CLOEXEC) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let end_2__ = 'defer_2: {
                    let changes = &mut rt::filled::<Kevent64>(rt::Kevent64::zero(), 0)[..];
                    let events = &mut rt::filled::<Kevent64>(rt::Kevent64::zero(), 2)[..];
                    let poll: Option<Timespec> = Some(Timespec { sec: 0, nsec: 0 });
                    for &mode in [rt::os::EV_ONESHOT, rt::os::EV_CLEAR].iter() {
                        let flags = rt::os::EV_ADD | mode;
                        assert_eq!(
                            rt::os::ep_apply(
                                ep,
                                rt::Kevent64::change(fd as u64, rt::os::EVFILT_READ, flags, 5)
                            ),
                            0
                        );
                        assert_eq!(
                            rt::os::ep_apply(
                                ep,
                                rt::Kevent64::change(
                                    fd as u64,
                                    rt::os::EVFILT_WRITE,
                                    rt::os::EV_ADD,
                                    5
                                )
                            ),
                            0
                        );
                        assert_eq!(
                            match rt::os::epoll_wait_kevents(ep, changes, events, poll) {
                                Ok(v) => v,
                                Err(e) => break 'defer_2 Err(e.into()),
                            },
                            2
                        );
                        assert_eq!(
                            match rt::os::epoll_wait_kevents(ep, changes, events, poll) {
                                Ok(v) => v,
                                Err(e) => break 'defer_2 Err(e.into()),
                            },
                            0
                        );
                        assert_eq!(
                            rt::os::ep_apply(
                                ep,
                                rt::Kevent64::change(
                                    fd as u64,
                                    rt::os::EVFILT_READ,
                                    rt::os::EV_DELETE,
                                    5
                                )
                            ),
                            0
                        );
                    }
                    // Re-arming a spent EV_ONESHOT entry with plain EV_ADD must not inherit sticky oneshot/ET.
                    // Re-arming a spent EV_ONESHOT entry with plain EV_ADD must not inherit sticky oneshot/ET.
                    assert_eq!(
                        rt::os::ep_apply(
                            ep,
                            rt::Kevent64::change(
                                fd as u64,
                                rt::os::EVFILT_READ,
                                rt::os::EV_ADD | rt::os::EV_ONESHOT,
                                6
                            )
                        ),
                        0
                    );
                    assert_eq!(
                        match rt::os::epoll_wait_kevents(ep, changes, events, poll) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        1
                    );
                    assert_eq!(
                        match rt::os::epoll_wait_kevents(ep, changes, events, poll) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        0
                    );
                    assert_eq!(
                        rt::os::ep_apply(
                            ep,
                            rt::Kevent64::change(fd as u64, rt::os::EVFILT_READ, rt::os::EV_ADD, 7)
                        ),
                        0
                    );
                    for _ in 0u64..2 {
                        assert_eq!(
                            match rt::os::epoll_wait_kevents(ep, changes, events, poll) {
                                Ok(v) => v,
                                Err(e) => break 'defer_2 Err(e.into()),
                            },
                            1
                        );
                        assert_eq!(events[0].filter, rt::os::EVFILT_READ);
                        assert_eq!(events[0].udata, 7);
                    }
                    assert_eq!(
                        rt::os::ep_apply(
                            ep,
                            rt::Kevent64::change(
                                fd as u64,
                                rt::os::EVFILT_READ,
                                rt::os::EV_DELETE,
                                0
                            )
                        ),
                        0
                    );
                    // Deleting write after a write-only EV_ONESHOT has fired must remove the spent epitem.
                    // Deleting write after a write-only EV_ONESHOT has fired must remove the spent epitem.
                    assert_eq!(
                        rt::os::ep_apply(
                            ep,
                            rt::Kevent64::change(
                                fd as u64,
                                rt::os::EVFILT_WRITE,
                                rt::os::EV_ADD | rt::os::EV_ONESHOT,
                                8
                            )
                        ),
                        0
                    );
                    assert_eq!(
                        match rt::os::epoll_wait_kevents(ep, changes, events, poll) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        1
                    );
                    assert_eq!(
                        rt::os::ep_apply(
                            ep,
                            rt::Kevent64::change(
                                fd as u64,
                                rt::os::EVFILT_WRITE,
                                rt::os::EV_DELETE,
                                0
                            )
                        ),
                        0
                    );
                    assert_eq!(
                        rt::os::ep_ctl(
                            ep,
                            rt::os::EPOLL_CTL_DEL,
                            fd,
                            rt::os::ep_entry_for(rt::os::host_cpu(), 0, 0)
                        ),
                        libc::ENOENT
                    );
                    Ok(())
                };
                rt::sys::close_raw(fd);
                end_2__
            };
            rt::sys::close_raw(ep);
            end_1__
        }
    });
}

// std/os_sys_soundness_tests.blood
#[test]
#[cfg(test)]
fn epoll_delivers_pipe_epollerr_and_epollhup_with_ev_eof_to_armed_filters() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        {
            let ep = rt::raw::os::epoll_sys::epoll_create1(rt::os::EPOLL_CLOEXEC)?;
            let end_1__ = 'defer_1: {
                let changes = &mut rt::filled::<Kevent64>(rt::Kevent64::zero(), 0)[..];
                let events = &mut rt::filled::<Kevent64>(rt::Kevent64::zero(), 2)[..];
                let poll: Option<Timespec> = Some(Timespec { sec: 0, nsec: 0 });
                // Full pipe, write-only, reader closed: EPOLLERR wakes EVFILT_WRITE only.
                // Full pipe, write-only, reader closed: EPOLLERR wakes EVFILT_WRITE only.
                for &mode in [0u16, rt::os::EV_ONESHOT].iter() {
                    let mut ends = PipePair {
                        read: -1,
                        write: -1,
                    };
                    let _ = match rt::raw::sys::proc_sys::pipe(&mut ends) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    let end_3__: rt::Flow<
                        _,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_3: {
                        rt::Flow::Value({
                            let end_4__: rt::Flow<
                                _,
                                _,
                                std::convert::Infallible,
                                std::convert::Infallible,
                            > = 'defer_4: {
                                rt::Flow::Value({
                                    match rt::os::fcntl_nonblocking(ends.write, true) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_4 rt::Flow::Return(Err(e.into())),
                                    };
                                    match rt::sys::fill_until_would_block(ends.write) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_4 rt::Flow::Return(Err(e.into())),
                                    };
                                    let add = rt::Kevent64::change(
                                        ends.write as u64,
                                        rt::os::EVFILT_WRITE,
                                        rt::os::EV_ADD | mode,
                                        21,
                                    );
                                    assert_eq!(rt::os::ep_apply(ep, add), 0);
                                    assert_eq!(
                                        match rt::os::epoll_wait_kevents(ep, changes, events, poll)
                                        {
                                            Ok(v) => v,
                                            Err(e) =>
                                                break 'defer_4 rt::Flow::Return(Err(e.into())),
                                        },
                                        0
                                    );
                                    rt::sys::close_raw(ends.read);
                                    ends.read = -1;
                                    assert_eq!(
                                        match rt::os::epoll_wait_kevents(ep, changes, events, poll)
                                        {
                                            Ok(v) => v,
                                            Err(e) =>
                                                break 'defer_4 rt::Flow::Return(Err(e.into())),
                                        },
                                        1
                                    );
                                    rt::sys::assert_kevent_eof(
                                        events[0],
                                        ends.write,
                                        rt::os::EVFILT_WRITE,
                                        21,
                                    );
                                    if mode == rt::os::EV_ONESHOT {
                                        assert_eq!(
                                            match rt::os::epoll_wait_kevents(
                                                ep, changes, events, poll
                                            ) {
                                                Ok(v) => v,
                                                Err(e) =>
                                                    break 'defer_4 rt::Flow::Return(Err(e.into())),
                                            },
                                            0
                                        );
                                    }
                                })
                            };
                            rt::sys::close_raw(ends.write);
                            match end_4__ {
                                rt::Flow::Value(()) => {}
                                rt::Flow::Return(v) => break 'defer_3 rt::Flow::Return(v),
                            }
                        })
                    };
                    rt::sys::close_raw(ends.read);
                    match end_3__ {
                        rt::Flow::Value(()) => {}
                        rt::Flow::Return(v) => break 'defer_1 v,
                    }
                }
                // Empty pipe, read-only, writer closed: EPOLLHUP wakes EVFILT_READ only.
                // Empty pipe, read-only, writer closed: EPOLLHUP wakes EVFILT_READ only.
                let mut rd = PipePair {
                    read: -1,
                    write: -1,
                };
                let _ = match rt::raw::sys::proc_sys::pipe(&mut rd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let end_5__ = {
                    let end_6__ = 'defer_6: {
                        let add_rd = rt::Kevent64::change(
                            rd.read as u64,
                            rt::os::EVFILT_READ,
                            rt::os::EV_ADD,
                            22,
                        );
                        assert_eq!(rt::os::ep_apply(ep, add_rd), 0);
                        rt::sys::close_raw(rd.write);
                        rd.write = -1;
                        assert_eq!(
                            match rt::os::epoll_wait_kevents(ep, changes, events, poll) {
                                Ok(v) => v,
                                Err(e) => break 'defer_6 Err(e.into()),
                            },
                            1
                        );
                        rt::sys::assert_kevent_eof(events[0], rd.read, rt::os::EVFILT_READ, 22);
                        rt::sys::close_raw(rd.read);
                        rd.read = -1;
                        // Direct ep_tag + ep_ctl leaves interest bits 62..=63 zero and wakes both filters.
                        // Direct ep_tag + ep_ctl leaves interest bits 62..=63 zero and wakes both filters.
                        let mut raw = PipePair {
                            read: -1,
                            write: -1,
                        };
                        let _ = match rt::raw::sys::proc_sys::pipe(&mut raw) {
                            Ok(v) => v,
                            Err(e) => break 'defer_6 Err(e.into()),
                        };
                        let end_7__ = {
                            let end_8__ = 'defer_8: {
                                match rt::os::fcntl_nonblocking(raw.write, true) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_8 Err(e.into()),
                                };
                                match rt::sys::fill_until_would_block(raw.write) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_8 Err(e.into()),
                                };
                                let Some(tag) = rt::os::ep_tag(raw.write, 23) else {
                                    assert!(false);
                                    break 'defer_8 Ok(());
                                };
                                assert_eq!((tag >> 62), 0);
                                let entry =
                                    rt::os::ep_entry_for(rt::os::host_cpu(), rt::os::EPOLLOUT, tag);
                                assert_eq!(
                                    rt::os::ep_ctl(ep, rt::os::EPOLL_CTL_ADD, raw.write, entry),
                                    0
                                );
                                rt::sys::close_raw(raw.read);
                                raw.read = -1;
                                assert_eq!(
                                    match rt::os::epoll_wait_kevents(ep, changes, events, poll) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_8 Err(e.into()),
                                    },
                                    2
                                );
                                rt::sys::assert_kevent_eof(
                                    events[0],
                                    raw.write,
                                    rt::os::EVFILT_READ,
                                    23,
                                );
                                rt::sys::assert_kevent_eof(
                                    events[1],
                                    raw.write,
                                    rt::os::EVFILT_WRITE,
                                    23,
                                );
                                Ok(())
                            };
                            rt::sys::close_raw(raw.write);
                            end_8__
                        };
                        rt::sys::close_raw(raw.read);
                        end_7__
                    };
                    rt::sys::close_raw(rd.write);
                    end_6__
                };
                rt::sys::close_raw(rd.read);
                end_5__
            };
            rt::sys::close_raw(ep);
            end_1__
        }
    });
}

// std/os_sys_soundness_tests.blood
#[test]
#[cfg(test)]
fn interrupted_sleep_requests_the_remaining_interval_and_rounds_the_final_microsecond_up() {
    rt::testing::check(|| {
        let ns: u64 = 400_000_001;
        assert_eq!(rt::sys::sleep_step_us(ns, 0), 400_001);
        // A signal arrived 100 ms into the first call.
        // A signal arrived 100 ms into the first call.
        assert_eq!(rt::sys::sleep_step_us(ns, 100_000_000), 300_001);
        assert_eq!(rt::sys::sleep_step_us(ns, 400_000_000), 1);
        assert_eq!(rt::sys::sleep_step_us(ns, ns), 0);
        assert_eq!(rt::sys::sleep_step_us(ns, ns + 1), 0);
        assert_eq!(rt::sys::sleep_step_us(u64::MAX, 0), 500_000);
        Ok(())
    });
}

// std/os_sys_soundness_tests.blood
#[test]
#[cfg(test)]
fn system_and_winsock_timeouts_map_to_the_same_typed_io_failure() {
    rt::testing::check(|| {
        assert!(matches!(
            rt::sys::io_of(libc::ETIMEDOUT, "socket").kind,
            IoKind::TimedOut
        ));
        assert!(matches!(
            rt::sys::io_of(rt::sys::wsa_err_to_errno(10060), "socket").kind,
            IoKind::TimedOut
        ));
        Ok(())
    });
}

// std/os_sys_soundness_tests.blood
#[test]
#[cfg(test)]
fn closing_a_pipe_child_reports_the_first_fcntl_error_and_still_closes_and_reaps() {
    rt::testing::check(|| {
        {
            let _layer_4 = rt::sys::SystemProcess::provide();

            let mut c = rt::sys::spawn_stdin(&rt::sys::command("/bin/cat"))?;
            let pid = c.pid() as i32;
            let out_fd = match c.child.out.read {
                PipeEnd::Open(raw) => raw,
                PipeEnd::Closed => -1,
            };
            // Use an impossible descriptor rather than one another thread could have recycled.
            // Use an impossible descriptor rather than one another thread could have recycled.
            if let PipeEnd::Open(raw) = c.child.err.read {
                rt::sys::close_raw(raw);
            }
            c.child.err.read = PipeEnd::Open(i32::MAX);
            let failed = match 'try_1: {
                let _ = match rt::PipeChild::close(c) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => {
                    path == "/bin/cat" && matches!(kind, IoKind::Other(code) if code == libc::EBADF)
                }
            };
            assert!(failed);
            let closed = match 'try_2: {
                let _ = match rt::raw::os::libc::fcntl(out_fd, rt::os::F_GETFL, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code == libc::EBADF,
            };
            assert!(closed);
            let mut status = SpawnStatus { value: 0 };
            let reaped = match 'try_3: {
                let _ = match rt::raw::sys::proc_sys::wait(pid, &mut status, rt::sys::WNOHANG) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code == libc::ECHILD,
            };
            assert!(reaped);
            Ok(())
        }
    });
}

// std/os_sys_soundness_tests.blood
#[test]
#[cfg(test)]
fn std_os_environ_bytes_delegates_to_active_env_layers_without_host_entries() {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::env::Empty::provide();

            assert!(rt::os::environ_bytes().is_empty());
        }
        let fixed: EnvMap = rt::EnvMap::from_in(
            EnvCase::Exact,
            &[
                (Str::lit("OK"), Str::lit("val")),
                (Str::lit("EMPTY"), Str::new()),
                (Str::lit("EQ"), Str::lit("a=b=c")),
            ],
        )?
        .set_bytes(&[82, 65, 87], &[0xff, 0x80])?;
        {
            let _layer_2 = rt::sys::env::Fixed::provide(fixed.clone());

            let lines: Vec<Bytes> = rt::os::environ_bytes();
            assert_eq!(lines.len() as u64, 4);
            assert!(rt::bytes::eq(&lines[0], &[79, 75, 61, 118, 97, 108]));
            assert!(rt::bytes::eq(&lines[1], &[69, 77, 80, 84, 89, 61]));
            assert!(rt::bytes::eq(&lines[2], &[69, 81, 61, 97, 61, 98, 61, 99]));
            assert!(rt::bytes::eq(&lines[3], &[82, 65, 87, 61, 0xff, 0x80]));
        }
        let base: EnvMap = rt::EnvMap::from_in(
            EnvCase::Exact,
            &[
                (Str::lit("A"), Str::lit("1")),
                (Str::lit("B"), Str::lit("2")),
            ],
        )?;
        let patch: EnvPatch = rt::EnvPatch::new()
            .set("A", "9")?
            .unset("B")
            .set("C", "3")?;
        {
            let _layer_4 = rt::sys::env::Fixed::provide(base.clone());

            {
                let _layer_3 = rt::sys::env::Overlay::provide(patch.clone());

                let lines: Vec<Bytes> = rt::os::environ_bytes();
                assert_eq!(lines.len() as u64, 2);
                assert!(rt::bytes::eq(&lines[0], &[65, 61, 57]));
                assert!(rt::bytes::eq(&lines[1], &[67, 61, 51]));
            }
        }
        {
            let _layer_5 = rt::SingleVarEnv::provide();

            let lines: Vec<Bytes> = rt::os::environ_bytes();
            assert_eq!(lines.len() as u64, 1);
            assert!(rt::bytes::eq(
                &lines[0],
                &[
                    79, 78, 76, 89, 61, 115, 121, 110, 116, 104, 101, 116, 105, 99
                ]
            ));
        }
        {
            let _layer_7 = rt::sys::SystemEnv::provide();

            {
                let _layer_6 = rt::SingleVarEnv::provide();

                let lines: Vec<Bytes> = rt::os::environ_bytes();
                assert_eq!(lines.len() as u64, 1);
                assert!(rt::bytes::eq(
                    &lines[0],
                    &[
                        79, 78, 76, 89, 61, 115, 121, 110, 116, 104, 101, 116, 105, 99
                    ]
                ));
                Ok(())
            }
        }
    });
}

// std/os_sys_soundness_tests.blood
#[test]
#[cfg(test)]
fn std_os_environ_bytes_returns_empty_under_env_empty_nested_inside_systemenv() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemEnv::provide();

        {
            let _layer_1 = rt::sys::env::Empty::provide();

            assert!(rt::os::environ_bytes().is_empty());
        }
        let host_count: u64 = rt::os::environ_bytes().len() as u64;
        let raw_count: u64 = rt::sys::env::vars_bytes().len() as u64;
        assert_eq!(host_count, raw_count);
        Ok(())
    });
}

// std/os_sys_soundness_tests.blood
#[test]
#[cfg(test)]
fn std_os_argv0_bytes_returns_none_for_env_empty_env_fixed_and_layers_omitting_arg0_bytes() {
    rt::testing::check(|| {
        let empty_none: bool = {
            let _layer_1 = rt::sys::env::Empty::provide();

            matches!(rt::os::argv0_bytes(), None)
        };
        assert!(empty_none);
        let fixed_map: EnvMap = rt::EnvMap::empty();
        let fixed_none: bool = {
            let _layer_2 = rt::sys::env::Fixed::provide(fixed_map.clone());

            matches!(rt::os::argv0_bytes(), None)
        };
        assert!(fixed_none);
        let custom_none: bool = {
            let _layer_3 = rt::SingleVarEnv::provide();

            matches!(rt::os::argv0_bytes(), None)
        };
        assert!(custom_none);
        Ok(())
    });
}

// std/os_sys_soundness_tests.blood
#[test]
#[cfg(test)]
fn std_os_argv0_bytes_reads_systemenv_and_env_snapshot_identically_and_shadows_under_env_empty() {
    rt::testing::check(|| {
        let host_opt: Option<Bytes> = {
            let _layer_1 = rt::sys::SystemEnv::provide();

            rt::os::argv0_bytes()
        };
        let snapshot_opt: Option<Bytes> = {
            let _layer_2 = rt::sys::env::Snapshot::provide();

            rt::os::argv0_bytes()
        };
        let same_bytes: bool = match host_opt {
            Some(host) => match snapshot_opt {
                Some(snapshot) => {
                    !host.is_empty()
                        && host.len() == snapshot.len()
                        && rt::bytes::eq(&host, &snapshot)
                }
                None => false,
            },
            None => false,
        };
        assert!(same_bytes);
        let host_nested: bool = {
            let _layer_4 = rt::sys::SystemEnv::provide();

            let inner_none: bool = {
                let _layer_3 = rt::sys::env::Empty::provide();

                matches!(rt::os::argv0_bytes(), None)
            };
            let outer_some: bool = match rt::os::argv0_bytes() {
                Some(value) => !value.is_empty(),
                None => false,
            };
            inner_none && outer_some
        };
        assert!(host_nested);
        let snapshot_nested: bool = {
            let _layer_6 = rt::sys::env::Snapshot::provide();

            let inner_none: bool = {
                let _layer_5 = rt::sys::env::Empty::provide();

                matches!(rt::os::argv0_bytes(), None)
            };
            let outer_some: bool = match rt::os::argv0_bytes() {
                Some(value) => !value.is_empty(),
                None => false,
            };
            inner_none && outer_some
        };
        assert!(snapshot_nested);
        Ok(())
    });
}

// std/os_sys_soundness_tests.blood
#[test]
#[cfg(test)]
fn std_os_argv0_bytes_forwards_through_env_overlay_to_the_enclosing_env() {
    rt::testing::check(|| {
        let host_opt: Option<Bytes> = {
            let _layer_1 = rt::sys::SystemEnv::provide();

            rt::os::argv0_bytes()
        };
        let over_host_ok: bool = {
            let _layer_3 = rt::sys::SystemEnv::provide();

            let patch: EnvPatch = rt::EnvPatch::new();
            {
                let _layer_2 = rt::sys::env::Overlay::provide(patch.clone());

                match host_opt {
                    Some(want) => match rt::os::argv0_bytes() {
                        Some(got) => {
                            !want.is_empty()
                                && want.len() == got.len()
                                && rt::bytes::eq(&want, &got)
                        }
                        None => false,
                    },
                    None => false,
                }
            }
        };
        assert!(over_host_ok);
        let over_raw_ok: bool = {
            let _layer_5 = rt::RawArg0Env::provide();

            let patch: EnvPatch = rt::EnvPatch::new();
            {
                let _layer_4 = rt::sys::env::Overlay::provide(patch.clone());

                match rt::os::argv0_bytes() {
                    Some(value) => value.len() == 3 && rt::bytes::eq(&value, &[0x66, 0x80, 0xfe]),
                    None => false,
                }
            }
        };
        assert!(over_raw_ok);
        let over_empty_none: bool = {
            let _layer_7 = rt::sys::env::Empty::provide();

            let patch: EnvPatch = rt::EnvPatch::new();
            {
                let _layer_6 = rt::sys::env::Overlay::provide(patch.clone());

                matches!(rt::os::argv0_bytes(), None)
            }
        };
        assert!(over_empty_none);
        Ok(())
    });
}

// std/os_sys_soundness_tests.blood
#[test]
#[cfg(test)]
fn std_os_argv0_bytes_returns_a_custom_env_arg0_bytes_override_verbatim() {
    rt::testing::check(|| {
        let raw_ok: bool = {
            let _layer_1 = rt::RawArg0Env::provide();

            match rt::os::argv0_bytes() {
                Some(value) => value.len() == 3 && rt::bytes::eq(&value, &[0x66, 0x80, 0xfe]),
                None => false,
            }
        };
        assert!(raw_ok);
        let repeat_ok: bool = {
            let _layer_2 = rt::RawArg0Env::provide();

            match rt::os::argv0_bytes() {
                Some(first) => match rt::os::argv0_bytes() {
                    Some(second) => {
                        first.len() == 3
                            && second.len() == 3
                            && rt::bytes::eq(&first, &[0x66, 0x80, 0xfe])
                            && rt::bytes::eq(&second, &[0x66, 0x80, 0xfe])
                    }
                    None => false,
                },
                None => false,
            }
        };
        assert!(repeat_ok);
        Ok(())
    });
}
