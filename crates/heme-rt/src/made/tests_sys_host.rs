//! Translated from `std.tests.sys_host`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn env_reads_a_set_variable_refuses_a_nul_name_and_reads_no_argument_past_the_last() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::SystemEnv::provide();

        assert!(matches!(rt::sys::env::var("PATH"), Some(_)));
        assert!(matches!(
            rt::sys::env::var("BLOOD_SYS_HOST_TESTS_UNSET_VAR"),
            None
        ));
        assert!(matches!(rt::sys::env::var("PA\0TH"), None));
        assert!(matches!(rt::sys::env::arg(1000000), None));
        Ok(())
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn env_snapshot_reads_the_environ_snapshot_and_never_a_later_setenv() {
    rt::testing::check(|| {
        let key: Str = Str::lit("BLOOD_SYS_HOST_TESTS_SNAPSHOT_LATE_VAR");
        let path: Option<Str> = {
            let _layer_1 = rt::sys::env::Snapshot::provide();

            rt::sys::env::var("PATH")
        };
        assert!(matches!(path, Some(_)));
        assert!(
            path == {
                let _layer_3 = rt::sys::SystemEnv::provide();

                rt::sys::env::var("PATH")
            }
        );
        {
            let _layer_4 = rt::sys::env::Snapshot::provide();

            assert!(rt::sys::env::var("PATH") == path);
            assert!(matches!(
                rt::sys::env::var("BLOOD_SYS_HOST_TESTS_UNSET_VAR"),
                None
            ));
            assert!(matches!(rt::sys::env::var(""), None));
            assert!(matches!(rt::sys::env::var("PA\0TH"), None));
            assert!(matches!(rt::sys::env::var("PATH="), None));
            assert!(matches!(rt::sys::env::var("PAT"), None));
            assert!(matches!(rt::sys::env::arg(1000000), None));
        }
        {
            let _ = rt::raw::sys::snapshot_env_test_sys::setenv(&key, "late", 1);
            let end_5__ = {
                assert!(
                    {
                        let _layer_7 = rt::sys::SystemEnv::provide();

                        rt::sys::env::var(&key)
                    } == Some(Str::lit("late"))
                );
                assert!(matches!(
                    {
                        let _layer_8 = rt::sys::env::Snapshot::provide();

                        rt::sys::env::var(&key)
                    },
                    None
                ));
                Ok(())
            };
            let _ = rt::raw::sys::snapshot_env_test_sys::unsetenv(&key);
            end_5__
        }
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn fs_opens_writes_syncs_locks_reads_back_and_closes_a_file_by_descriptor() {
    rt::testing::check(|| {
        let root: Str = rt::os::temp_dir("/tmp", "b2_sys_host_fs")?;
        let file: Str = rt::path::join(&root, "f.bin");
        {
            let _layer_5 = rt::sys::SystemFs::provide();

            let w: Fd = rt::sys::fs::open(&file, OpenHow::Truncate)?;
            let failed: Option<IoError> = match 'try_1: {
                match rt::sys::fs::lock(w, FlockMode::Exclusive) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                match rt::sys::fs::write_all(w, b"hello") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                match rt::sys::fs::sync(w, SyncMode::Ordered) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                match rt::sys::fs::lock(w, FlockMode::Unlock) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => Some(rt::sys::io(kind, &path)),
            };
            rt::sys::fs::close(w)?;
            if let Some(value) = &failed {
                return Err(value.clone().into());
            }
            let a: Fd = rt::sys::fs::open(&file, OpenHow::Append)?;
            let appended: Option<IoError> = match 'try_2: {
                match rt::sys::fs::write_all(a, b" world") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => Some(rt::sys::io(kind, &path)),
            };
            rt::sys::fs::close(a)?;
            if let Some(value) = &appended {
                return Err(value.clone().into());
            }
            let r: Fd = rt::sys::fs::open(&file, OpenHow::Read)?;
            let mut got: Bytes = Bytes::with_capacity(16);
            let n: u64 = match rt::sys::fs::read_some(r, &mut got) {
                Ok(v) => v,
                Err(IoError { .. }) => 0,
            };
            let end: u64 = match rt::sys::fs::read_some(r, &mut got) {
                Ok(v) => v,
                Err(IoError { .. }) => 99,
            };
            rt::sys::fs::close(r)?;
            assert!(n == 11 && end == 0);
            assert_eq!(&*bytes_to_str(&got)?, "hello world");
            assert_eq!(&*rt::sys::fs::read_text(&file)?, "hello world");
            assert!(
                (match 'try_3: {
                    rt::os::into_raw(match rt::sys::fs::open(&file, OpenHow::CreateNew) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    });
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::Exists,
                })
            );
            assert!(
                (match 'try_4: {
                    rt::os::into_raw(
                        match rt::sys::fs::open(&rt::path::join(&root, "missing"), OpenHow::Read) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        },
                    );
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, path }) =>
                        kind == IoKind::NotFound && path.ends_with("missing"),
                })
            );
        }
        rt::os::remove_all(&root)?;
        Ok(())
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn empty_fs_opens_nothing_and_denies_every_write_open() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::fs::Empty::provide();

        assert!(
            (match 'try_1: {
                rt::os::into_raw(match rt::sys::fs::open("a", OpenHow::Read) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                });
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::NotFound,
            })
        );
        assert!(
            (match 'try_2: {
                rt::os::into_raw(match rt::sys::fs::open("a", OpenHow::Truncate) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                });
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Denied,
            })
        );
        Ok(())
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn tty_answers_enotty_for_a_descriptor_that_is_no_terminal() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::SystemFs::provide();
        let _layer_4 = rt::sys::tty::Live::provide();

        let f: Fd = rt::sys::fs::open(&rt::os::NULL_DEVICE, OpenHow::Read)?;
        let size_kind: IoKind = match 'try_1: {
            match rt::sys::tty::winsize(f) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(IoKind::Invalid)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind,
        };
        let raw_kind: IoKind = match 'try_2: {
            match rt::sys::tty::raw_mode(f) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(IoKind::Invalid)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind,
        };
        rt::sys::fs::close(f)?;
        let expected = if cfg!(target_os = "linux") {
            libc::ENOTTY
        } else {
            19
        };
        assert!(size_kind == IoKind::Other(expected));
        assert!(raw_kind == IoKind::Other(expected));
        Ok(())
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn process_names_its_own_program_and_a_fake_process_has_none() {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::SystemProcess::provide();

            assert!(!rt::sys::process::self_path()?.is_empty());
        }
        {
            let _layer_3 = rt::sys::process::Test::provide();

            assert!(
                (match 'try_2: {
                    match rt::sys::process::self_path() {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::NotFound,
                })
            );
            rt::sys::process::exit(3);
            Ok(())
        }
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn the_host_bundle_provides_every_capability_at_once() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::SystemFs::provide();
        let _layer_2 = rt::sys::clock::Live::provide();
        let _layer_3 = rt::sys::SystemProcess::provide();
        let _layer_4 = rt::sys::poll::Live::provide();
        let _layer_5 = rt::sys::SystemEnv::provide();
        let _layer_6 = rt::sys::SystemStdio::provide();
        let _layer_7 = rt::sys::random::Live::provide();

        assert!(matches!(rt::sys::env::var("PATH"), Some(_)));
        rt::sys::stdio::write_out(b"")?;
        assert!(rt::sys::clock::now() > 0);
        assert!(rt::sys::clock::wall().ns > 0);
        assert!(rt::sys::fs::stat(".")?.kind == FileKind::Dir);
        assert_eq!(rt::sys::random::bytes(4)?.len() as u64, 4);
        let cmd: Command = { rt::sys::command("true") };
        let out: Output = rt::sys::process::run_status(&cmd)?;
        assert!(out.status == Exit::Code(0));
        let mut poller: Poller = rt::sys::poll::open()?;
        rt::sys::poll::close(&mut poller)?;
        Ok(())
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn epipe_maps_to_iokind_brokenpipe_in_io_of_show_and_closed_pipe_writes() {
    rt::testing::check(|| {
        let err: IoError = rt::sys::io_of(libc::EPIPE, "out");
        assert!(err.kind == IoKind::BrokenPipe);
        assert_eq!(&*rt::shown_text(&IoKind::BrokenPipe), "Broken pipe");
        assert_eq!(&*rt::shown_text(&err), "out: Broken pipe");
        {
            let _layer_3 = rt::sys::SystemProcess::provide();
            let _layer_4 = rt::sys::SystemFs::provide();

            rt::sys::process::ignore_sigpipe();
            let mut fds: PipePair = PipePair {
                read: -1,
                write: -1,
            };
            let _ = rt::raw::sys::pipe_sys::pipe(&mut fds)?;
            let r: Fd = rt::os::from_raw(fds.read);
            let w: Fd = rt::os::from_raw(fds.write);
            let close_r_err: Option<IoError> = match 'try_1: {
                match rt::sys::fs::close(r) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => Some(rt::sys::io(kind, &path)),
            };
            let got: Option<IoKind> = if matches!(close_r_err, None) {
                match 'try_2: {
                    match rt::sys::fs::write_all(w, b"x") {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind),
                }
            } else {
                None
            };
            rt::sys::fs::close(w)?;
            if let Some(value) = &close_r_err {
                return Err(value.clone().into());
            }
            assert!(matches!(got, Some(IoKind::BrokenPipe)));
            Ok(())
        }
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn eagain_ewouldblock_and_winsock_wsaewouldblock_map_to_iokind_wouldblock() {
    rt::testing::check(|| {
        // UCRT `EAGAIN` is 11 like Linux; Winsock's 10035 folds into it through `wsa_err_to_errno`.
        // UCRT `EAGAIN` is 11 like Linux; Winsock's 10035 folds into it through `wsa_err_to_errno`.
        let eagain: i32 = if cfg!(target_os = "linux") { 11 } else { 35 };
        assert_eq!(libc::EAGAIN, eagain);
        let err: IoError = rt::sys::io_of(libc::EAGAIN, "sock");
        assert!(err == rt::sys::io(IoKind::WouldBlock, "sock"));
        assert!(rt::sys::io_of(rt::sys::wsa_err_to_errno(10035), "").kind == IoKind::WouldBlock);
        assert_eq!(
            &*rt::shown_text(&err),
            "sock: Resource temporarily unavailable"
        );
        Ok(())
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn close_quiet_closes_linear_fd_via_defer_on_normal_and_error_return_and_ignores_close_failures() {
    rt::testing::check(|| {
        {
            let _layer_2 = rt::sys::MemFs::provide();

            rt::sys::write_text("/probe", "abc")?;
            let mut raw_ok: i32 = -1;
            rt::sys_host_tests::defer_close_probe("/probe", false, &mut raw_ok)?;
            assert!(raw_ok >= 0);
            let stale_ok: Fd = rt::os::from_raw(raw_ok);
            assert!(rt::sys::fs::stat_fd(stale_ok).is_err());
            rt::sys::close_quiet(stale_ok);
            let mut raw_err: i32 = -1;
            let got_err: Option<IoKind> = match 'try_1: {
                match rt::sys_host_tests::defer_close_probe("/probe", true, &mut raw_err) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => Some(kind),
            };
            assert!(got_err == Some(IoKind::Denied));
            assert!(raw_err >= 0);
            let stale_err: Fd = rt::os::from_raw(raw_err);
            assert!(rt::sys::fs::stat_fd(stale_err).is_err());
            rt::sys::close_quiet(stale_err);
        }
        {
            let _layer_5 = rt::StdinMissing::provide();

            {
                let _layer_4 = rt::StdinStubFs::provide();

                let mut raw_stub: i32 = -1;
                let preserved: Option<IoKind> = match 'try_3: {
                    match rt::sys_host_tests::defer_close_probe("/any", true, &mut raw_stub) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind),
                };
                assert_eq!(raw_stub, 7);
                assert!(preserved == Some(IoKind::Denied));
            }
        }
        {
            let _layer_6 = rt::sys::fs::Empty::provide();

            rt::sys::close_quiet(rt::os::from_raw(99));
        }
        {
            let _layer_8 = rt::sys::SystemFs::provide();

            let mut r1: i32 = -1;
            rt::sys_host_tests::defer_close_probe(&rt::os::NULL_DEVICE, false, &mut r1)?;
            assert!(r1 >= 0);
            let mut r2: i32 = -1;
            let k: Option<IoKind> = match 'try_7: {
                match rt::sys_host_tests::defer_close_probe(&rt::os::NULL_DEVICE, true, &mut r2) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => Some(kind),
            };
            assert!(r2 >= 0 && k == Some(IoKind::Denied));
            rt::sys::close_quiet(rt::os::from_raw(-1));
            Ok(())
        }
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn host_is_windows_honors_target_os_and_os_windows_nt_under_fake_env() {
    rt::testing::check(|| {
        assert!({
            let _layer_1 = rt::WinFakeEnv::provide();

            rt::sys::host_is_windows()
        });
        assert!(
            {
                let _layer_3 = rt::PosixFakeEnv::provide();

                rt::sys::host_is_windows()
            } == false
        );
        Ok(())
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn stdin_stat_and_stdin_size_inspect_descriptor_0_without_closing_it() {
    rt::testing::check(|| {
        let ts: Timestamp = Timestamp { ns: 123 };
        {
            let _layer_2 = rt::StdinFile::provide();

            {
                let _layer_1 = rt::StdinStubFs::provide();

                let want: Stat = Stat {
                    kind: FileKind::File,
                    len: 4096,
                    modified: ts,
                    inode: 77,
                    inode_hi: 0,
                    mode: 0,
                    dev: 0,
                    changed: Timestamp { ns: 0 },
                    nlink: 0,
                };
                assert!(rt::sys::stdin_stat() == Some(want));
                assert_eq!(rt::sys::stdin_size(), 4096);
            }
        }
        {
            let _layer_4 = rt::StdinPipe::provide();

            {
                let _layer_3 = rt::StdinStubFs::provide();

                let want: Stat = Stat {
                    kind: FileKind::Other,
                    len: 4096,
                    modified: ts,
                    inode: 78,
                    inode_hi: 0,
                    mode: 0,
                    dev: 0,
                    changed: Timestamp { ns: 0 },
                    nlink: 0,
                };
                assert!(rt::sys::stdin_stat() == Some(want));
                assert_eq!(rt::sys::stdin_size(), 0);
            }
        }
        {
            let _layer_6 = rt::StdinDir::provide();

            {
                let _layer_5 = rt::StdinStubFs::provide();

                let want: Stat = Stat {
                    kind: FileKind::Dir,
                    len: 128,
                    modified: ts,
                    inode: 79,
                    inode_hi: 0,
                    mode: 0,
                    dev: 0,
                    changed: Timestamp { ns: 0 },
                    nlink: 0,
                };
                assert!(rt::sys::stdin_stat() == Some(want));
                assert_eq!(rt::sys::stdin_size(), 0);
            }
        }
        {
            let _layer_8 = rt::StdinMissing::provide();

            {
                let _layer_7 = rt::StdinStubFs::provide();

                assert!(matches!(rt::sys::stdin_stat(), None));
                assert_eq!(rt::sys::stdin_size(), 0);
            }
        }
        {
            let _layer_9 = rt::sys::fs::Empty::provide();

            assert!(matches!(rt::sys::stdin_stat(), None));
            assert_eq!(rt::sys::stdin_size(), 0);
        }
        {
            let _layer_10 = rt::sys::SystemFs::provide();

            let first: Option<Stat> = rt::sys::stdin_stat();
            let second: Option<Stat> = rt::sys::stdin_stat();
            assert!(first == second);
            let want: u64 = if let Some(st) = first
                && matches!(st.kind, FileKind::File)
            {
                st.len
            } else {
                0
            };
            assert_eq!(rt::sys::stdin_size(), want);
            Ok(())
        }
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn std_sys_host_directory_helpers_resolve_posix_xdg_and_windows_environment_fallbacks() {
    rt::testing::check(|| {
        let p: PathFlavor = PathFlavor::Posix;
        let w: PathFlavor = PathFlavor::Windows;
        {
            let _layer_1 = rt::sys::env::Test::provide();

            // Empty environment: optionals return None, temp_dir falls back cleanly.
            // Empty environment: optionals return None, temp_dir falls back cleanly.
            assert!(matches!(rt::sys::home_dir_for(p), None));
            assert!(matches!(rt::sys::home_dir_for(w), None));
            assert!(matches!(rt::sys::cache_dir_for(p), None));
            assert!(matches!(rt::sys::cache_dir_for(w), None));
            assert!(matches!(rt::sys::config_dir_for(p), None));
            assert!(matches!(rt::sys::config_dir_for(w), None));
            assert!(matches!(rt::sys::state_dir_for(p), None));
            assert!(matches!(rt::sys::state_dir_for(w), None));
            assert_eq!(&*rt::sys::temp_dir_for(p), "/tmp");
            assert_eq!(&*rt::sys::temp_dir_for(w), "C:\\Windows\\Temp");
            // POSIX: HOME + XDG overrides (relative XDG values ignored per XDG spec).
            // POSIX: HOME + XDG overrides (relative XDG values ignored per XDG spec).
            rt::sys::env::Test::set("HOME", "/home/alice");
            assert!(rt::sys::home_dir_for(p) == Some(Str::lit("/home/alice")));
            assert!(rt::sys::cache_dir_for(p) == Some(Str::lit("/home/alice/.cache")));
            assert!(rt::sys::config_dir_for(p) == Some(Str::lit("/home/alice/.config")));
            assert!(rt::sys::state_dir_for(p) == Some(Str::lit("/home/alice/.local/state")));
            rt::sys::env::Test::set("XDG_CACHE_HOME", "relative/cache");
            assert!(rt::sys::cache_dir_for(p) == Some(Str::lit("/home/alice/.cache")));
            rt::sys::env::Test::set("XDG_CACHE_HOME", "/var/cache/alice");
            rt::sys::env::Test::set("XDG_CONFIG_HOME", "/etc/alice");
            rt::sys::env::Test::set("XDG_STATE_HOME", "/var/lib/alice");
            assert!(rt::sys::cache_dir_for(p) == Some(Str::lit("/var/cache/alice")));
            assert!(rt::sys::config_dir_for(p) == Some(Str::lit("/etc/alice")));
            assert!(rt::sys::state_dir_for(p) == Some(Str::lit("/var/lib/alice")));
            rt::sys::env::Test::set("TMPDIR", "/var/tmp///");
            assert_eq!(&*rt::sys::temp_dir_for(p), "/var/tmp");
            rt::sys::env::Test::set("TMPDIR", "/");
            assert_eq!(&*rt::sys::temp_dir_for(p), "/");
            // Windows: USERPROFILE -> HOME, LOCALAPPDATA / APPDATA, TEMP -> TMP -> TMPDIR -> %SystemRoot%\Temp.
            // Windows: USERPROFILE -> HOME, LOCALAPPDATA / APPDATA, TEMP -> TMP -> TMPDIR -> %SystemRoot%\Temp.
            assert!(rt::sys::home_dir_for(w) == Some(Str::lit("/home/alice")));
            rt::sys::env::Test::set("USERPROFILE", "C:\\Users\\Alice");
            assert!(rt::sys::home_dir_for(w) == Some(Str::lit("C:\\Users\\Alice")));
            assert!(rt::sys::cache_dir_for(w) == Some(Str::lit("C:\\Users\\Alice\\.cache")));
            assert!(rt::sys::config_dir_for(w) == Some(Str::lit("C:\\Users\\Alice\\.config")));
            assert!(matches!(rt::sys::state_dir_for(w), None));
            rt::sys::env::Test::set("LOCALAPPDATA", "C:\\Users\\Alice\\AppData\\Local");
            assert!(
                rt::sys::cache_dir_for(w) == Some(Str::lit("C:\\Users\\Alice\\AppData\\Local"))
            );
            assert!(
                rt::sys::config_dir_for(w) == Some(Str::lit("C:\\Users\\Alice\\AppData\\Local"))
            );
            assert!(
                rt::sys::state_dir_for(w) == Some(Str::lit("C:\\Users\\Alice\\AppData\\Local"))
            );
            rt::sys::env::Test::set("APPDATA", "C:\\Users\\Alice\\AppData\\Roaming");
            assert!(
                rt::sys::config_dir_for(w) == Some(Str::lit("C:\\Users\\Alice\\AppData\\Roaming"))
            );
            rt::sys::env::Test::set("TMPDIR", "");
            rt::sys::env::Test::set("SystemRoot", "D:\\Win\\");
            assert_eq!(&*rt::sys::temp_dir_for(w), "D:\\Win\\Temp");
            rt::sys::env::Test::set("TMPDIR", "E:\\t3\\");
            assert_eq!(&*rt::sys::temp_dir_for(w), "E:\\t3");
            rt::sys::env::Test::set("TMP", "E:\\t2\\");
            assert_eq!(&*rt::sys::temp_dir_for(w), "E:\\t2");
            rt::sys::env::Test::set("TEMP", "E:\\t1\\");
            assert_eq!(&*rt::sys::temp_dir_for(w), "E:\\t1");
            // Top-level host wrappers delegate to host_flavor().
            // Top-level host wrappers delegate to host_flavor().
            let hf: PathFlavor = rt::path::host_flavor();
            assert!(rt::sys::home_dir() == rt::sys::home_dir_for(hf));
            assert!(rt::sys::cache_dir() == rt::sys::cache_dir_for(hf));
            assert!(rt::sys::config_dir() == rt::sys::config_dir_for(hf));
            assert!(rt::sys::state_dir() == rt::sys::state_dir_for(hf));
            assert_eq!(&*rt::sys::temp_dir(), &*rt::sys::temp_dir_for(hf));
            Ok(())
        }
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn std_sys_shell_command_for_builds_bin_sh_on_posix_and_cmd_exe_d_s_c_on_windows() {
    rt::testing::check(|| {
        let p: PathFlavor = PathFlavor::Posix;
        let w: PathFlavor = PathFlavor::Windows;
        {
            let _layer_1 = rt::sys::env::Test::provide();

            let pcmd: Command = rt::sys::shell_command_for(p, "echo \"hi world\"");
            assert_eq!(&*pcmd.program, "/bin/sh");
            assert!(
                pcmd.args
                    == vec![
                        Str::lit("-c"),
                        Str::lit("--"),
                        Str::lit("echo \"hi world\"")
                    ]
            );
            assert!(matches!(pcmd.raw_win_args, None));
            assert!(
                rt::sys::shell_command_for(p, "-x").args
                    == vec![Str::lit("-c"), Str::lit("--"), Str::lit("-x")]
            );
            // Windows default fallback without ComSpec/SystemRoot.
            // Windows default fallback without ComSpec/SystemRoot.
            let wdef: Command = rt::sys::shell_command_for(w, "echo \"hi world\"");
            assert_eq!(&*wdef.program, "C:\\Windows\\System32\\cmd.exe");
            assert!(
                wdef.args
                    == vec![
                        Str::lit("/d"),
                        Str::lit("/s"),
                        Str::lit("/c"),
                        Str::lit("echo \"hi world\"")
                    ]
            );
            assert!(wdef.raw_win_args == Some(Str::lit("/d /s /c \"echo \"hi world\"\"")));
            assert_eq!(
                &*rt::sys::win_command_line_for(&wdef),
                "C:\\Windows\\System32\\cmd.exe /d /s /c \"echo \"hi world\"\""
            );
            // Windows %SystemRoot% fallback when ComSpec unset.
            // Windows %SystemRoot% fallback when ComSpec unset.
            rt::sys::env::Test::set("SystemRoot", "D:\\Windows\\");
            let wroot: Command = rt::sys::shell_command_for(w, "dir");
            assert_eq!(&*wroot.program, "D:\\Windows\\System32\\cmd.exe");
            // Relative or bare-rooted ComSpec / SystemRoot are ignored so cmd.exe never resolves from CWD.
            // Relative or bare-rooted ComSpec / SystemRoot are ignored so cmd.exe never resolves from CWD.
            rt::sys::env::Test::set("ComSpec", ".\\evil.exe");
            rt::sys::env::Test::set("SystemRoot", "relative\\win");
            assert_eq!(
                &*rt::sys::shell_command_for(w, "dir").program,
                "C:\\Windows\\System32\\cmd.exe"
            );
            rt::sys::env::Test::set("ComSpec", "\\bare\\cmd.exe");
            rt::sys::env::Test::set("SystemRoot", "\\bare\\win");
            assert_eq!(
                &*rt::sys::shell_command_for(w, "dir").program,
                "C:\\Windows\\System32\\cmd.exe"
            );
            // Windows fully-qualified %ComSpec% wins over %SystemRoot%.
            // Windows fully-qualified %ComSpec% wins over %SystemRoot%.
            rt::sys::env::Test::set("ComSpec", "C:\\Custom Shell\\cmd.exe");
            let wcom: Command = rt::sys::shell_command_for(w, "echo ok");
            assert_eq!(&*wcom.program, "C:\\Custom Shell\\cmd.exe");
            assert_eq!(
                &*rt::sys::win_command_line_for(&wcom),
                "\"C:\\Custom Shell\\cmd.exe\" /d /s /c \"echo ok\""
            );
            assert!(
                rt::sys::shell_command("echo 1")
                    == rt::sys::shell_command_for(rt::path::host_flavor(), "echo 1")
            );
            Ok(())
        }
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn std_sys_shell_command_runs_a_posix_script_starting_with_a_dash() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::SystemEnv::provide();
        let _layer_2 = rt::sys::SystemProcess::provide();

        let mut dash_cmd = rt::sys::shell_command("-x");
        dash_cmd.env = Some(vec![Str::lit("PATH=/nonexistent")]);
        let dash_out = rt::sys::run_bytes(&dash_cmd, 0)?;
        assert!(matches!(dash_out.status, Exit::Code(127)));
        let ok_out = rt::sys::run_bytes(&rt::sys::shell_command("echo hi"), 0)?;
        assert!(matches!(ok_out.status, Exit::Code(0)));
        assert_eq!(&*rt::sys::decode_utf8_lossy(&ok_out.stdout), "hi\n");
        Ok(())
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn std_sys_which_for_blocks_cwd_hijack_and_bat_cmd_on_windows_and_checks_execute_bits_on_posix() {
    rt::testing::check(|| {
        let p: PathFlavor = PathFlavor::Posix;
        let w: PathFlavor = PathFlavor::Windows;
        {
            let _layer_1 = rt::sys::env::Test::provide();
            let _layer_2 = rt::WhichFsTapeMem::provide();
            let _layer_3 = rt::WhichStubFs::provide();

            // POSIX fixtures: non-executable file (0o100644), directory, executable file (0o100755), symlink to exec, dangling link.
            // POSIX fixtures: non-executable file (0o100644), directory, executable file (0o100755), symlink to exec, dangling link.
            rt::which_fs_tape::add("/bin/noexec", FileKind::File, 33188, "");
            rt::which_fs_tape::add("/bin/adir", FileKind::Dir, 16877, "");
            rt::which_fs_tape::add("/usr/bin/noexec", FileKind::File, 33261, "");
            rt::which_fs_tape::add("/opt/real_clang", FileKind::File, 33261, "");
            rt::which_fs_tape::add(
                "/usr/bin/clang",
                FileKind::Symlink,
                41471,
                "/opt/real_clang",
            );
            rt::which_fs_tape::add(
                "/usr/bin/dangling",
                FileKind::Symlink,
                41471,
                "/opt/missing",
            );
            rt::sys::env::Test::set("PATH", ":.:rel:/bin:/usr/bin");
            assert!(
                rt::sys::which_for(p, "noexec", WhichMode::BinaryOnly)
                    == Some(Str::lit("/usr/bin/noexec"))
            );
            assert!(matches!(
                rt::sys::which_for(p, "adir", WhichMode::BinaryOnly),
                None
            ));
            assert!(
                rt::sys::which_for(p, "clang", WhichMode::BinaryOnly)
                    == Some(Str::lit("/usr/bin/clang"))
            );
            assert!(matches!(
                rt::sys::which_for(p, "dangling", WhichMode::BinaryOnly),
                None
            ));
            assert!(matches!(
                rt::sys::which_for(p, "/bin/noexec", WhichMode::BinaryOnly),
                None
            ));
            assert!(
                rt::sys::which_for(p, "/usr/bin/noexec", WhichMode::BinaryOnly)
                    == Some(Str::lit("/usr/bin/noexec"))
            );
            // Windows fixtures: malicious CWD/bare-rooted/drive-relative entries MUST be ignored.
            // Windows fixtures: malicious CWD/bare-rooted/drive-relative entries MUST be ignored.
            rt::which_fs_tape::add(".\\git.exe", FileKind::File, 0, "");
            rt::which_fs_tape::add("\\bin\\git.exe", FileKind::File, 0, "");
            rt::which_fs_tape::add("C:rel\\git.exe", FileKind::File, 0, "");
            rt::which_fs_tape::add("C:\\Program Files;v2\\Git\\git.exe", FileKind::File, 0, "");
            rt::which_fs_tape::add("C:\\Tools\\deploy.cmd", FileKind::File, 0, "");
            rt::which_fs_tape::add("C:\\Tools\\run.bat", FileKind::File, 0, "");
            rt::which_fs_tape::add("C:\\Tools\\evil.vbs", FileKind::File, 0, "");
            rt::which_fs_tape::add("C:\\Tools\\evil.js", FileKind::File, 0, "");
            rt::which_fs_tape::add("C:\\Tools\\evil.wsf", FileKind::File, 0, "");
            rt::which_fs_tape::add("C:\\Tools\\evil.msc", FileKind::File, 0, "");
            rt::which_fs_tape::add("C:\\Tools\\notes.txt", FileKind::File, 0, "");
            rt::which_fs_tape::add("C:\\Tools\\run.bat::$DATA", FileKind::File, 0, "");
            rt::which_fs_tape::add("C:\\Tools\\clang-23.1.exe", FileKind::File, 0, "");
            rt::sys::env::Test::set(
                "PATH",
                ".;\\bin;C:rel;\"C:\\Program Files;v2\\Git\";C:\\Tools",
            );
            rt::sys::env::Test::set("PATHEXT", ".COM;.EXE;.BAT;.CMD;.VBS;.JS;.WSF;.MSC");
            // Skips '.', '\bin', 'C:rel' and finds real git.exe inside quoted semicolon dir.
            // Skips '.', '\bin', 'C:rel' and finds real git.exe inside quoted semicolon dir.
            assert!(
                rt::sys::which_for(w, "git", WhichMode::BinaryOnly)
                    == Some(Str::lit("C:\\Program Files;v2\\Git\\git.exe"))
            );
            assert!(
                rt::sys::which_for(w, "clang-23.1", WhichMode::BinaryOnly)
                    == Some(Str::lit("C:\\Tools\\clang-23.1.exe"))
            );
            // BinaryOnly allowlist refuses .bat, .cmd, .vbs, .js, .wsf, .msc, .txt, trailing dot/space, and ADS.
            // BinaryOnly allowlist refuses .bat, .cmd, .vbs, .js, .wsf, .msc, .txt, trailing dot/space, and ADS.
            assert!(matches!(
                rt::sys::which_for(w, "deploy", WhichMode::BinaryOnly),
                None
            ));
            assert!(matches!(
                rt::sys::which_for(w, "run.bat", WhichMode::BinaryOnly),
                None
            ));
            assert!(matches!(
                rt::sys::which_for(w, "C:\\Tools\\run.bat. ", WhichMode::BinaryOnly),
                None
            ));
            assert!(matches!(
                rt::sys::which_for(w, "evil", WhichMode::BinaryOnly),
                None
            ));
            assert!(matches!(
                rt::sys::which_for(w, "C:\\Tools\\evil.vbs", WhichMode::BinaryOnly),
                None
            ));
            assert!(matches!(
                rt::sys::which_for(w, "C:\\Tools\\evil.js", WhichMode::BinaryOnly),
                None
            ));
            assert!(matches!(
                rt::sys::which_for(w, "C:\\Tools\\evil.wsf", WhichMode::BinaryOnly),
                None
            ));
            assert!(matches!(
                rt::sys::which_for(w, "C:\\Tools\\evil.msc", WhichMode::BinaryOnly),
                None
            ));
            assert!(matches!(
                rt::sys::which_for(w, "C:\\Tools\\notes.txt", WhichMode::BinaryOnly),
                None
            ));
            assert!(matches!(
                rt::sys::which_for(w, "run.bat::$DATA", WhichMode::BinaryOnly),
                None
            ));
            assert!(matches!(
                rt::sys::which_for(w, "C:\\Tools\\run.bat::$DATA", WhichMode::BinaryOnly),
                None
            ));
            assert!(matches!(
                rt::sys::which_for(w, "C:\\Tools\\run.bat::$DATA", WhichMode::AllowScripts),
                None
            ));
            // AllowScripts finds .cmd and .bat.
            // AllowScripts finds .cmd and .bat.
            assert!(
                rt::sys::which_for(w, "deploy", WhichMode::AllowScripts)
                    == Some(Str::lit("C:\\Tools\\deploy.cmd"))
            );
            assert!(
                rt::sys::which_for(w, "run", WhichMode::AllowScripts)
                    == Some(Str::lit("C:\\Tools\\run.bat"))
            );
            Ok(())
        }
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn tty_prompt_no_echo_handles_line_endings_edits_signals_bounds_and_always_restores() {
    rt::testing::check(|| {
        assert!(rt::sys_host_tests::check_prompt_ok(
            b"secret\n",
            "Password: ",
            64,
            "secret"
        )?);
        assert!(rt::sys_host_tests::check_prompt_ok(
            b"secret\r",
            "Password: ",
            64,
            "secret"
        )?);
        assert!(rt::sys_host_tests::check_prompt_ok(
            b"secret\r\n",
            "Password: ",
            64,
            "secret"
        )?);
        assert!(rt::sys_host_tests::check_prompt_ok(b"\n", "", 64, "")?);
        assert!(rt::sys_host_tests::check_prompt_ok(b"\r", "", 64, "")?);
        assert!(rt::sys_host_tests::check_prompt_ok(b"\r\n", "", 64, "")?);
        assert!(rt::sys_host_tests::check_prompt_ok(
            b"\x7f\x08ab\x7fc\x08d\x7f\x7fe\n",
            "PW: ",
            64,
            "e"
        )?);
        assert!(rt::sys_host_tests::check_prompt_ok(
            b"abcd\n", "PW: ", 4, "abcd"
        )?);
        assert!(rt::sys_host_tests::check_prompt_ok(
            b"abcd\x7fe\n",
            "PW: ",
            4,
            "abce"
        )?);
        assert!(rt::sys_host_tests::check_prompt_ok(b"\n", "PW: ", 0, "")?);
        // Huge max_bytes must not pre-allocate max_bytes upfront.
        // Huge max_bytes must not pre-allocate max_bytes upfront.
        {
            let _layer_1 = rt::sys::stdio::Capture::provide();
            let _layer_2 = rt::MockTty::provide();

            rt::sys::stdio::Capture::feed(b"ok\n");
            let got: Bytes = rt::sys::tty::prompt_no_echo("PW: ", u64::MAX)?;
            assert!(bytes_to_str(&got)? == "ok" && got.capacity() <= 256);
            let snap: MockTtyState = rt::mock_tty_control::snapshot();
            assert!(snap.raw_calls == 1 && snap.restore_calls == 1);
        }
        assert!(rt::sys_host_tests::check_prompt_err(
            b"abcde\n",
            "PW: ",
            4,
            IoKind::Invalid
        )?);
        assert!(rt::sys_host_tests::check_prompt_err(
            b"a\n",
            "PW: ",
            0,
            IoKind::Invalid
        )?);
        assert!(rt::sys_host_tests::check_prompt_err(
            b"ab\x03cd\n",
            "PW: ",
            64,
            IoKind::Other(libc::EINTR)
        )?);
        assert!(rt::sys_host_tests::check_prompt_err(
            b"\x04",
            "PW: ",
            64,
            IoKind::UnexpectedEof
        )?);
        assert!(rt::sys_host_tests::check_prompt_err(
            b"ab\x04",
            "PW: ",
            64,
            IoKind::UnexpectedEof
        )?);
        assert!(rt::sys_host_tests::check_prompt_err(
            b"",
            "PW: ",
            64,
            IoKind::UnexpectedEof
        )?);
        assert!(rt::sys_host_tests::check_prompt_err(
            b"partial",
            "PW: ",
            64,
            IoKind::UnexpectedEof
        )?);
        // raw_mode failure leaves stderr untouched and never calls restore.
        // raw_mode failure leaves stderr untouched and never calls restore.
        {
            let _layer_4 = rt::sys::stdio::Capture::provide();
            let _layer_5 = rt::MockTty::provide();

            rt::mock_tty_control::set_fail_raw(Some(libc::ENOTTY));
            let err: Option<IoError> = match 'try_3: {
                let _ = match rt::sys::tty::prompt_no_echo("PW: ", 16) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => Some(rt::sys::io(kind, &path)),
            };
            assert!(
                matches!(&err, Some(e) if e.kind == IoKind::Other(libc::ENOTTY) && e.path == "<stdin>")
            );
            let snap: MockTtyState = rt::mock_tty_control::snapshot();
            assert!(snap.raw_calls == 1 && snap.restore_calls == 0);
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
        }
        // write_err_bytes failure still restores and does not emit a dangling newline.
        // write_err_bytes failure still restores and does not emit a dangling newline.
        {
            let _layer_7 = rt::ErrWriteFailStdio::provide();
            let _layer_8 = rt::MockTty::provide();

            let err: Option<IoKind> = match 'try_6: {
                let _ = match rt::sys::tty::prompt_no_echo("PW: ", 16) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => Some(kind),
            };
            assert!(matches!(err, Some(IoKind::BrokenPipe)));
            let snap: MockTtyState = rt::mock_tty_control::snapshot();
            assert!(snap.raw_calls == 1 && snap.restore_calls == 1);
        }
        // restore failure on success path surfaces the error and is not retried twice.
        // restore failure on success path surfaces the error and is not retried twice.
        {
            let _layer_10 = rt::sys::stdio::Capture::provide();
            let _layer_11 = rt::MockTty::provide();

            rt::mock_tty_control::set_fail_restore(Some(libc::EIO));
            rt::sys::stdio::Capture::feed(b"ok\n");
            let err: Option<IoError> = match 'try_9: {
                let _ = match rt::sys::tty::prompt_no_echo("PW: ", 16) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => Some(rt::sys::io(kind, &path)),
            };
            assert!(
                matches!(&err, Some(e) if e.kind == IoKind::Other(libc::EIO) && e.path == "<stdin>")
            );
            let snap: MockTtyState = rt::mock_tty_control::snapshot();
            assert!(snap.raw_calls == 1 && snap.restore_calls == 1);
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "PW: ");
        }
        // Byte-by-byte delivery: stops immediately on '\r' without blocking for '\n', and restores on read error.
        // Byte-by-byte delivery: stops immediately on '\r' without blocking for '\n', and restores on read error.
        {
            let _layer_13 = rt::StepStdio::provide();
            let _layer_14 = rt::MockTty::provide();

            rt::step_stdio_control::feed(b"ab\x7fc\r\nnext");
            let got: Bytes = rt::sys::tty::prompt_no_echo("PW: ", 16)?;
            assert!(bytes_to_str(&got)? == "ac" && rt::step_stdio_control::reads_pos() == 5);
            rt::mock_tty_control::reset();
            rt::step_stdio_control::feed(b"abc");
            rt::step_stdio_control::fail_with(2, libc::EIO);
            let err: Option<IoKind> = match 'try_12: {
                let _ = match rt::sys::tty::prompt_no_echo("PW: ", 16) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => Some(kind),
            };
            assert!(err == Some(IoKind::Other(libc::EIO)));
            let snap: MockTtyState = rt::mock_tty_control::snapshot();
            assert!(snap.raw_calls == 1 && snap.restore_calls == 1);
            Ok(())
        }
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn std_sys_tty_live_raw_mode_and_restore_reject_negative_fd_pipe_and_regular_file() {
    rt::testing::check(|| {
        {
            let _layer_4 = rt::sys::tty::Live::provide();

            let bad: Fd = rt::os::from_raw(-1);
            let rk: IoKind = match 'try_1: {
                let _ = match rt::sys::tty::raw_mode(bad) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(IoKind::Invalid)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind,
            };
            let tk: IoKind = match 'try_2: {
                match rt::sys::tty::restore(bad, rt::sys_host_tests::mock_tty_zero_mode()) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(IoKind::Invalid)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind,
            };
            let wk = match 'try_3: {
                let _ = match rt::sys::tty::winsize(bad) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(IoKind::Invalid)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind,
            };
            assert!(rk == IoKind::Other(libc::EBADF));
            assert!(tk == IoKind::Other(libc::EBADF));
            assert!(wk == IoKind::Other(libc::EBADF));
        }
        let root: Str = rt::os::temp_dir("/tmp", "b2_tty_reg")?;
        let end_5__ = 'defer_5: {
            let file: Str = rt::path::join(&root, "plain");
            {
                let _layer_8 = rt::sys::SystemFs::provide();
                let _layer_9 = rt::sys::tty::Live::provide();

                let w: Fd = match rt::sys::fs::open(&file, OpenHow::Truncate) {
                    Ok(v) => v,
                    Err(e) => break 'defer_5 Err(e.into()),
                };
                let _w_guard = Scoped::new(w, rt::sys::close_quiet);
                let reg_k: IoKind = match 'try_6: {
                    let _ = match rt::sys::tty::raw_mode(w) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    Ok(IoKind::Invalid)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind,
                };
                assert!(reg_k == IoKind::Other(libc::ENOTTY));
                let mut fds: PipePair = PipePair {
                    read: -1,
                    write: -1,
                };
                let _ = match rt::raw::sys::pipe_sys::pipe(&mut fds) {
                    Ok(v) => v,
                    Err(e) => break 'defer_5 Err(e.into()),
                };
                let pr: Fd = rt::os::from_raw(fds.read);
                let pw: Fd = rt::os::from_raw(fds.write);
                let _pr_guard = Scoped::new(pr, rt::sys::close_quiet);
                let _pw_guard = Scoped::new(pw, rt::sys::close_quiet);
                let pipe_k: IoKind = match 'try_7: {
                    let _ = match rt::sys::tty::raw_mode(pr) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    };
                    Ok(IoKind::Invalid)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind,
                };
                assert!(pipe_k == IoKind::Other(libc::ENOTTY));
                Ok(())
            }
        };
        let _ = rt::os::remove_all(&root);
        end_5__
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn tty_prompt_no_echo_drains_overflow_before_restore_grows_with_zeroize_and_handles_utf_8_backspace()
 {
    rt::testing::check(|| {
        // UTF-8 scalar backspace (2-byte, 3-byte, 4-byte, lone continuation).
        // UTF-8 scalar backspace (2-byte, 3-byte, 4-byte, lone continuation).
        assert!(rt::sys_host_tests::check_prompt_ok(
            b"\xC3\xA9\x7fe\n",
            "PW: ",
            64,
            "e"
        )?);
        assert!(rt::sys_host_tests::check_prompt_ok(
            b"a\xE2\x82\xAC\x7fb\n",
            "PW: ",
            64,
            "ab"
        )?);
        assert!(rt::sys_host_tests::check_prompt_ok(
            b"a\xF0\x9F\x98\x80\x08b\n",
            "PW: ",
            64,
            "ab"
        )?);
        assert!(rt::sys_host_tests::check_prompt_ok(
            b"\x80\x7fx\n",
            "PW: ",
            64,
            "x"
        )?);
        assert!(rt::sys_host_tests::check_prompt_ok(
            b"a\x80\x7fb\n",
            "PW: ",
            64,
            "ab"
        )?);
        {
            let _layer_1 = rt::sys::stdio::Capture::provide();
            let _layer_2 = rt::MockTty::provide();

            rt::sys::stdio::Capture::feed(b"\xC3\xA9\x80\x7f\n");
            let got_e: Bytes = rt::sys::tty::prompt_no_echo("PW: ", 64)?;
            assert!(rt::bytes::eq(&got_e, b"\xC3\xA9"));
            assert_eq!(rt::mock_tty_control::snapshot().restore_calls, 1);
        }
        {
            let _layer_3 = rt::sys::stdio::Capture::provide();
            let _layer_4 = rt::MockTty::provide();

            rt::sys::stdio::Capture::feed(b"a\xC0\x80\x7f\n");
            let got_ov: Bytes = rt::sys::tty::prompt_no_echo("PW: ", 64)?;
            assert!(rt::bytes::eq(&got_ov, b"a\xC0"));
            assert_eq!(rt::mock_tty_control::snapshot().restore_calls, 1);
        }
        {
            let _layer_5 = rt::sys::stdio::Capture::provide();
            let _layer_6 = rt::MockTty::provide();

            rt::sys::stdio::Capture::feed(b"\xED\xA0\x80\x7f\n");
            let got_sur: Bytes = rt::sys::tty::prompt_no_echo("PW: ", 64)?;
            assert!(rt::bytes::eq(&got_sur, b"\xED\xA0"));
            assert_eq!(rt::mock_tty_control::snapshot().restore_calls, 1);
        }
        // Overflow drains byte-by-byte until terminator before restore runs, and ignores backspaces while over.
        // Overflow drains byte-by-byte until terminator before restore runs, and ignores backspaces while over.
        {
            let _layer_11 = rt::StepStdio::provide();
            let _layer_12 = rt::MockTty::provide();

            rt::step_stdio_control::feed(b"abcdef\nnext");
            let err: Option<IoKind> = match 'try_7: {
                let _ = match rt::sys::tty::prompt_no_echo("PW: ", 3) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => Some(kind),
            };
            assert!(matches!(err, Some(IoKind::Invalid)));
            assert_eq!(rt::step_stdio_control::reads_pos(), 7);
            let snap: MockTtyState = rt::mock_tty_control::snapshot();
            assert!(snap.raw_calls == 1 && snap.restore_calls == 1);
            rt::mock_tty_control::reset();
            rt::step_stdio_control::feed(b"abcd\x7f\x7f\r");
            let err_bs: Option<IoKind> = match 'try_8: {
                let _ = match rt::sys::tty::prompt_no_echo("PW: ", 3) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => Some(kind),
            };
            assert!(matches!(err_bs, Some(IoKind::Invalid)));
            assert_eq!(rt::step_stdio_control::reads_pos(), 7);
            assert_eq!(rt::mock_tty_control::snapshot().restore_calls, 1);
            rt::mock_tty_control::reset();
            rt::step_stdio_control::feed(b"abcde");
            let err_eof: Option<IoKind> = match 'try_9: {
                let _ = match rt::sys::tty::prompt_no_echo("PW: ", 3) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => Some(kind),
            };
            assert!(matches!(err_eof, Some(IoKind::UnexpectedEof)));
            assert_eq!(rt::step_stdio_control::reads_pos(), 5);
            assert_eq!(rt::mock_tty_control::snapshot().restore_calls, 1);
            rt::mock_tty_control::reset();
            rt::step_stdio_control::feed(b"abcde\x03f\n");
            let err_cc: Option<IoKind> = match 'try_10: {
                let _ = match rt::sys::tty::prompt_no_echo("PW: ", 3) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => Some(kind),
            };
            assert!(err_cc == Some(IoKind::Other(libc::EINTR)));
            assert_eq!(rt::step_stdio_control::reads_pos(), 6);
            assert_eq!(rt::mock_tty_control::snapshot().restore_calls, 1);
        }
        // Explicit zeroizing-growth path past initial 256-byte capacity (300-byte password with max_bytes = 600).
        // Explicit zeroizing-growth path past initial 256-byte capacity (300-byte password with max_bytes = 600).
        let mut long_pw: Bytes = Bytes::with_capacity(300);
        for i in 0u64..300 {
            rt::push_byte(&mut long_pw, (65 + (i % 26)) as u8);
        }
        let mut long_in: Bytes = Bytes::with_capacity(301);
        rt::push_bytes(&mut long_in, &long_pw);
        rt::push_byte(&mut long_in, 10);
        assert!(rt::sys_host_tests::check_prompt_ok(
            &long_in,
            "PW: ",
            600,
            &bytes_to_str(&long_pw)?
        )?);
        let mut long_cc: Bytes = Bytes::with_capacity(301);
        rt::push_bytes(&mut long_cc, &long_pw);
        rt::push_byte(&mut long_cc, 3);
        assert!(rt::sys_host_tests::check_prompt_err(
            &long_cc,
            "PW: ",
            600,
            IoKind::Other(libc::EINTR)
        )?);
        let mut over_in: Bytes = Bytes::with_capacity(602);
        for i in 0u64..601 {
            rt::push_byte(&mut over_in, (97 + (i % 26)) as u8);
        }
        rt::push_byte(&mut over_in, 10);
        assert!(rt::sys_host_tests::check_prompt_err(
            &over_in,
            "PW: ",
            600,
            IoKind::Invalid
        )?);
        // Error path where restore also fails keeps the primary error and skips the trailing newline.
        // Error path where restore also fails keeps the primary error and skips the trailing newline.
        {
            let _layer_16 = rt::sys::stdio::Capture::provide();
            let _layer_17 = rt::MockTty::provide();

            rt::mock_tty_control::set_fail_restore(Some(libc::EIO));
            rt::sys::stdio::Capture::feed(b"ab\x03");
            let err: Option<IoKind> = match 'try_15: {
                let _ = match rt::sys::tty::prompt_no_echo("PW: ", 16) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => Some(kind),
            };
            assert!(err == Some(IoKind::Other(libc::EINTR)));
            assert_eq!(rt::mock_tty_control::snapshot().restore_calls, 1);
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "PW: ");
        }
        // Trailing newline write failure on the success path surfaces BrokenPipe after restore.
        // Trailing newline write failure on the success path surfaces BrokenPipe after restore.
        {
            let _layer_19 = rt::NewlineFailStdio::provide();
            let _layer_20 = rt::MockTty::provide();

            rt::newline_fail_stdio_control::feed(b"secret\n");
            let err: Option<IoKind> = match 'try_18: {
                let _ = match rt::sys::tty::prompt_no_echo("PW: ", 16) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => Some(kind),
            };
            assert!(matches!(err, Some(IoKind::BrokenPipe)));
            assert_eq!(rt::mock_tty_control::snapshot().restore_calls, 1);
            assert_eq!(rt::newline_fail_stdio_control::err_write_count(), 2);
            Ok(())
        }
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn tty_raw_mode_bitmask_helpers_match_linux_cfmakeraw_and_win32_console_masks() {
    rt::testing::check(|| {
        let mut ff: SockValue = SockValue { bytes: [0xFF; 128] };
        rt::linux_termios_make_raw(&mut ff);
        assert_eq!(!rt::SockValue::load_u32_le(ff, 0), 0x05EB);
        assert_eq!(!rt::SockValue::load_u32_le(ff, 4), 0x0001);
        assert_eq!(!rt::SockValue::load_u32_le(ff, 8), 0x0100);
        assert_eq!(!rt::SockValue::load_u32_le(ff, 12), 0x804B);
        assert_eq!(ff.bytes[16], 0xFF);
        assert_eq!(ff.bytes[17 + 6], 1);
        assert_eq!(ff.bytes[17 + 5], 0);
        let mut zz: SockValue = SockValue { bytes: [0u8; 128] };
        rt::linux_termios_make_raw(&mut zz);
        assert_eq!(rt::SockValue::load_u32_le(zz, 8), 0x0030);
        assert_eq!(zz.bytes[17 + 6], 1);
        assert_eq!(zz.bytes[17 + 5], 0);
        let packed: TtyMode = rt::sock_value_to_tty_mode(ff);
        let unpacked: SockValue = rt::tty_mode_to_sock_value(packed);
        assert!(rt::bytes::eq(&ff.bytes[..72], &unpacked.bytes[..72]));
        let win_cooked: u32 = rt::sys::WIN_ENABLE_PROCESSED_INPUT
            | rt::sys::WIN_ENABLE_LINE_INPUT
            | rt::sys::WIN_ENABLE_ECHO_INPUT
            | rt::sys::WIN_ENABLE_WINDOW_INPUT
            | rt::sys::WIN_ENABLE_EXTENDED_FLAGS;
        let win_raw = rt::sys::win_tty_raw_input_mode(win_cooked);
        let clear_bits = rt::sys::WIN_ENABLE_PROCESSED_INPUT
            | rt::sys::WIN_ENABLE_LINE_INPUT
            | rt::sys::WIN_ENABLE_ECHO_INPUT;
        let vt = rt::sys::WIN_ENABLE_VIRTUAL_TERMINAL_INPUT;
        assert_eq!((win_raw & clear_bits), 0);
        assert_eq!((win_raw & vt), vt);
        assert_eq!(
            win_raw,
            (rt::sys::WIN_ENABLE_WINDOW_INPUT | rt::sys::WIN_ENABLE_EXTENDED_FLAGS | vt)
        );
        assert_eq!(rt::sys::win_tty_raw_input_mode(0x01F7), 0x03F0);
        assert_eq!(rt::sys::win_tty_raw_input_mode(0), vt);
        assert_eq!(rt::sys::win_tty_raw_input_mode(0x03F0), 0x03F0);
        // Legacy console fallback clears only a newly added VT bit on ERROR_INVALID_PARAMETER.
        // Legacy console fallback clears only a newly added VT bit on ERROR_INVALID_PARAMETER.
        let fb = rt::win_tty_raw_fallback_mode(0x01F7, 0x03F0, rt::WIN_ERR_INVALID_PARAMETER);
        assert!(matches!(fb, Some(v) if v == 0x01F0));
        assert!(matches!(
            rt::win_tty_raw_fallback_mode(0x03F7, 0x03F0, rt::WIN_ERR_INVALID_PARAMETER),
            None
        ));
        assert!(matches!(
            rt::win_tty_raw_fallback_mode(0x01F7, 0x03F0, rt::WIN_ERR_INVALID_HANDLE),
            None
        ));
        assert!(matches!(
            rt::win_tty_raw_fallback_mode(0x01F7, 0x03F0, rt::WIN_ERR_ACCESS_DENIED),
            None
        ));
        assert!(matches!(
            rt::win_tty_raw_fallback_mode(0x01F7, 0x03F0, 0),
            None
        ));
        Ok(())
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn win_tty_winsize_from_info_decodes_srwindow_and_rejects_negative_or_inverted_rects() {
    rt::testing::check(|| {
        let basic = WinConsoleScreenBufferInfo {
            size_x: 120,
            size_y: 9001,
            cur_x: 0,
            cur_y: 0,
            attrs: 7,
            win_left: 0,
            win_top: 0,
            win_right: 119,
            win_bottom: 29,
            max_x: 120,
            max_y: 30,
        };
        let got_basic = rt::win_tty_winsize_from_info(basic);
        assert!(matches!(got_basic, Some(ws) if ws.rows == 30));
        assert!(matches!(got_basic, Some(ws) if ws.cols == 120));
        assert!(matches!(got_basic, Some(ws) if ws.x_pixels == 0));
        assert!(matches!(got_basic, Some(ws) if ws.y_pixels == 0));
        let mut scrolled = rt::win_tty_screen_buffer_info_zero();
        scrolled.win_left = 10;
        scrolled.win_top = 50;
        scrolled.win_right = 89;
        scrolled.win_bottom = 73;
        let got_scrolled = rt::win_tty_winsize_from_info(scrolled);
        assert!(matches!(got_scrolled, Some(ws) if ws.rows == 24));
        assert!(matches!(got_scrolled, Some(ws) if ws.cols == 80));
        let mut one = rt::win_tty_screen_buffer_info_zero();
        one.win_left = 5;
        one.win_top = 5;
        one.win_right = 5;
        one.win_bottom = 5;
        let got_one = rt::win_tty_winsize_from_info(one);
        assert!(matches!(got_one, Some(ws) if ws.rows == 1));
        assert!(matches!(got_one, Some(ws) if ws.cols == 1));
        let mut max_span = rt::win_tty_screen_buffer_info_zero();
        max_span.win_right = 32767;
        max_span.win_bottom = 32767;
        let got_max = rt::win_tty_winsize_from_info(max_span);
        assert!(matches!(got_max, Some(ws) if ws.rows == 32768));
        assert!(matches!(got_max, Some(ws) if ws.cols == 32768));
        let mut inv_x = rt::win_tty_screen_buffer_info_zero();
        inv_x.win_left = 10;
        inv_x.win_right = 9;
        assert!(matches!(rt::win_tty_winsize_from_info(inv_x), None));
        let mut inv_y = rt::win_tty_screen_buffer_info_zero();
        inv_y.win_top = 10;
        inv_y.win_bottom = 9;
        assert!(matches!(rt::win_tty_winsize_from_info(inv_y), None));
        let mut neg_x = rt::win_tty_screen_buffer_info_zero();
        neg_x.win_left = -1;
        neg_x.win_right = 79;
        assert!(matches!(rt::win_tty_winsize_from_info(neg_x), None));
        let mut neg_y = rt::win_tty_screen_buffer_info_zero();
        neg_y.win_top = -1;
        neg_y.win_bottom = 23;
        assert!(matches!(rt::win_tty_winsize_from_info(neg_y), None));
        let mut wide_neg = rt::win_tty_screen_buffer_info_zero();
        wide_neg.win_left = -32768;
        wide_neg.win_right = 32767;
        assert!(matches!(rt::win_tty_winsize_from_info(wide_neg), None));
        assert_eq!(
            rt::win_tty_winsize_errno(rt::WIN_ERR_INVALID_HANDLE),
            libc::ENOTTY
        );
        assert_eq!(
            rt::win_tty_winsize_errno(rt::WIN_ERR_INVALID_FUNCTION),
            libc::ENOTTY
        );
        assert_eq!(
            rt::win_tty_winsize_errno(rt::WIN_ERR_FILE_NOT_FOUND),
            libc::ENOTTY
        );
        assert_eq!(
            rt::win_tty_winsize_errno(rt::WIN_ERR_ACCESS_DENIED),
            libc::EACCES
        );
        Ok(())
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn win_tty_winsize_returns_enosys_off_windows_and_ebadf_enotty_for_non_consoles_on_windows() {
    rt::testing::check(|| {
        let err_neg = rt::win_tty_test_winsize_errno(-1);
        {
            assert!(err_neg == Some(libc::ENOSYS));
            Ok(())
        }
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn std_sys_tty_live_raw_mode_and_restore_round_trip_on_a_linux_pty() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        {
            let _layer_3 = rt::sys::tty::Live::provide();

            let master_raw: i32 =
                rt::raw::os::libc::open("/dev/ptmx", rt::os::O_RDWR | rt::os::O_CLOEXEC, 0)?;
            let master: Fd = rt::os::from_raw(master_raw);
            let end_1__ = 'defer_1: {
                let mut ctl: SockValue = SockValue { bytes: [0u8; 128] };
                let _ = match rt::raw::os::libc::ioctl(master_raw, 0x4004_5431, &mut ctl) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }; // TIOCSPTLCK (unlock)
                let _ = match rt::raw::os::libc::ioctl(master_raw, 0x8004_5430, &mut ctl) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }; // TIOCGPTN
                let pty_path: Str = rt::text(&[&"/dev/pts/", &rt::SockValue::load_u32_le(ctl, 0)]);
                let slave_raw: i32 = match rt::raw::os::libc::open(
                    &pty_path,
                    rt::os::O_RDWR | 0x100 | rt::os::O_CLOEXEC,
                    0,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let slave: Fd = rt::os::from_raw(slave_raw);
                let end_2__ = 'defer_2: {
                    let before: SockValue = match rt::tty_test_read_linux_termios(slave_raw) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let saved: TtyMode = match rt::sys::tty::raw_mode(slave) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let during: SockValue = match rt::tty_test_read_linux_termios(slave_raw) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    match rt::sys::tty::restore(slave, saved) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let after: SockValue = match rt::tty_test_read_linux_termios(slave_raw) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let lflag_during: u32 = rt::SockValue::load_u32_le(during, 12);
                    assert_eq!((lflag_during & 0x804B), 0); // ISIG | ICANON | ECHO | ECHONL | IEXTEN cleared
                    assert_eq!((rt::SockValue::load_u32_le(during, 4) & 0x0001), 0); // OPOST cleared
                    assert_eq!((rt::SockValue::load_u32_le(during, 8) & 0x0130), 0x0030); // CS8 set, PARENB cleared
                    assert!(during.bytes[17 + 6] == 1 && during.bytes[17 + 5] == 0); // VMIN=1, VTIME=0
                    assert!(rt::bytes::eq(&before.bytes[..72], &after.bytes[..72]));
                    Ok(())
                };
                let _ = rt::os::close(slave);
                end_2__
            };
            let _ = rt::os::close(master);
            end_1__
        }
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn prompt_no_echo_on_reads_without_echo_on_a_live_linux_pty_and_restores_termios() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        {
            let _layer_3 = rt::sys::tty::Live::provide();
            let _layer_4 = rt::TtyTestPtyStdio::provide();

            let master_raw: i32 =
                rt::raw::os::libc::open("/dev/ptmx", rt::os::O_RDWR | rt::os::O_CLOEXEC, 0)?;
            let master: Fd = rt::os::from_raw(master_raw);
            let end_1__ = 'defer_1: {
                let mut ctl: SockValue = SockValue { bytes: [0u8; 128] };
                let _ = match rt::raw::os::libc::ioctl(master_raw, 0x4004_5431, &mut ctl) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let _ = match rt::raw::os::libc::ioctl(master_raw, 0x8004_5430, &mut ctl) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let pty_path: Str = rt::text(&[&"/dev/pts/", &rt::SockValue::load_u32_le(ctl, 0)]);
                let slave_raw: i32 = match rt::raw::os::libc::open(
                    &pty_path,
                    rt::os::O_RDWR | 0x100 | rt::os::O_CLOEXEC,
                    0,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let slave: Fd = rt::os::from_raw(slave_raw);
                let end_2__ = 'defer_2: {
                    let before: SockValue = match rt::tty_test_read_linux_termios(slave_raw) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    rt::tty_test_tty_test_pty_stdio_control::setup(
                        master_raw,
                        slave_raw,
                        b"s3cr3tx\x7f\r",
                    );
                    let secret: Bytes = match rt::prompt_no_echo_on(slave, "PW: ", 64, "<pty>") {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    assert_eq!(
                        &*(match bytes_to_str(&secret) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        }),
                        "s3cr3t"
                    );
                    assert_eq!(
                        &*(match rt::tty_test_tty_test_pty_stdio_control::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        }),
                        "PW: \n"
                    );
                    // Confirm zero bytes were echoed back to the PTY master.
                    // Confirm zero bytes were echoed back to the PTY master.
                    let mut avail: SockValue = SockValue { bytes: [0u8; 128] };
                    let _ = match rt::raw::os::libc::ioctl(master_raw, rt::os::FIONREAD, &mut avail)
                    {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    assert_eq!(rt::SockValue::load_u32_le(avail, 0), 0);
                    let after: SockValue = match rt::tty_test_read_linux_termios(slave_raw) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    assert!(rt::bytes::eq(&before.bytes[..72], &after.bytes[..72]));
                    Ok(())
                };
                let _ = rt::os::close(slave);
                end_2__
            };
            let _ = rt::os::close(master);
            end_1__
        }
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn win_volatile_zero_u16_vec_wipes_u16_buffer_and_tty_write_err_no_sigpipe_survives_closed_pipe_under_sig_dfl()
 {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        {
            let _layer_3 = rt::sys::SystemFs::provide();
            let _layer_4 = rt::TtyTestRawErrStdio::provide();

            let prev_handler: u64 =
                rt::raw::sys::proc_sys::signal(rt::sys::SIGPIPE, rt::os::SIG_DFL);
            let end_1__ = 'defer_1: {
                let mut fds: PipePair = PipePair {
                    read: -1,
                    write: -1,
                };
                let _ = match rt::raw::sys::tty_test_pipe_sys::pipe(&mut fds) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let pr: Fd = rt::os::from_raw(fds.read);
                let pw: Fd = rt::os::from_raw(fds.write);
                let _pw_guard = Scoped::new(pw, rt::sys::close_quiet);
                match rt::sys::fs::close(pr) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                rt::raw_err_fd_control::set_fd(fds.write);
                let empty: SigSet = SigSet { words: [0u64; 16] };
                let mut before: SigSet = SigSet { words: [0u64; 16] };
                assert_eq!(
                    rt::raw::sys::tty_pipe_sys::pthread_sigmask(
                        rt::sys::SIG_BLOCK,
                        empty,
                        &mut before
                    ),
                    0
                );
                let was_blocked: bool = (before.words[0] & rt::TTY_SIGPIPE_BIT) != 0;
                let got: Option<IoKind> = match 'try_2: {
                    match rt::tty_write_err_no_sigpipe(b"PW: ") {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind),
                };
                assert!(matches!(got, Some(IoKind::BrokenPipe)));
                let mut after: SigSet = SigSet { words: [0u64; 16] };
                assert_eq!(
                    rt::raw::sys::tty_pipe_sys::pthread_sigmask(
                        rt::sys::SIG_BLOCK,
                        empty,
                        &mut after
                    ),
                    0
                );
                assert!(((after.words[0] & rt::TTY_SIGPIPE_BIT) != 0) == was_blocked);
                if !was_blocked {
                    assert!(
                        !(match rt::tty_sigpipe_pending() {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        })
                    );
                };
                Ok(())
            };
            let _ = rt::raw::sys::proc_sys::signal(rt::sys::SIGPIPE, prev_handler);
            end_1__
        }
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn stdio_nosigpipe_refcount_transitions_serialize_ownership_and_overflow() {
    rt::testing::check(|| {
        // Unowned initial state -> failed enter leaves depth at 0.
        // Unowned initial state -> failed enter leaves depth at 0.
        let mut st = StdioNosigpipeState {
            depth: 0,
            owned: false,
        };
        assert!(!rt::stdio_nosigpipe_try_fast_enter(&mut st)?);
        assert!(st.depth == 0 && !st.owned);
        // Thread A acquires (0 -> 1, prev == 0 -> owned), Thread B enters (1 -> 2),
        // Thread A exits first (2 -> 1, must NOT restore), Thread B exits last (1 -> 0, restores).
        // Thread A acquires (0 -> 1, prev == 0 -> owned), Thread B enters (1 -> 2),
        // Thread A exits first (2 -> 1, must NOT restore), Thread B exits last (1 -> 0, restores).
        rt::stdio_nosigpipe_commit_enter(&mut st, true);
        assert!(st.depth == 1 && st.owned);
        assert!(rt::stdio_nosigpipe_try_fast_enter(&mut st)?);
        assert!(st.depth == 2 && st.owned);
        assert!(!rt::stdio_nosigpipe_step_exit(&mut st));
        assert!(st.depth == 1 && st.owned);
        assert!(rt::stdio_nosigpipe_step_exit(&mut st));
        assert!(st.depth == 0 && !st.owned);
        // Unmatched exit at depth 0 is a no-op without underflow.
        // Unmatched exit at depth 0 is a no-op without underflow.
        assert!(!rt::stdio_nosigpipe_step_exit(&mut st));
        assert!(st.depth == 0 && !st.owned);
        // When F_GETNOSIGPIPE was already set (owned == false), neither exit clears it.
        // When F_GETNOSIGPIPE was already set (owned == false), neither exit clears it.
        assert!(!rt::stdio_nosigpipe_try_fast_enter(&mut st)?);
        rt::stdio_nosigpipe_commit_enter(&mut st, false);
        assert!(rt::stdio_nosigpipe_try_fast_enter(&mut st)?);
        assert!(!rt::stdio_nosigpipe_step_exit(&mut st));
        assert!(!rt::stdio_nosigpipe_step_exit(&mut st));
        assert!(st.depth == 0 && !st.owned);
        // Depth overflow at std.u32.MAX fails with ERANGE without wrapping.
        // Depth overflow at std.u32.MAX fails with ERANGE without wrapping.
        let mut full = StdioNosigpipeState {
            depth: u32::MAX,
            owned: true,
        };
        let ov_code: Option<i32> = match 'try_1: {
            let _ = match rt::stdio_nosigpipe_try_fast_enter(&mut full) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(Errno { code }) => Some(code),
        };
        assert!(ov_code == Some(libc::ERANGE));
        assert_eq!(full.depth, u32::MAX);
        assert!(full.owned);
        Ok(())
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn stdio_nosigpipe_keeps_stdout_and_stderr_signal_table_slots_independent() {
    rt::testing::check(|| {
        assert_eq!(rt::stdio_output_fd(StdioOutput::Stdout), 1);
        assert_eq!(rt::stdio_output_fd(StdioOutput::Stderr), 2);
        assert_eq!(&*rt::stdio_output_label(StdioOutput::Stdout), "<stdout>");
        assert_eq!(&*rt::stdio_output_label(StdioOutput::Stderr), "<stderr>");
        rt::with_nosigpipe_test_table(|tbl| -> Result<_, Errno> {
            let spill = WinConsoleSpill {
                packed: 0x0041_4202,
                handle: 0x1234_5678,
            };
            rt::win_console_spill_store(tbl, spill);
            let zero = StdioNosigpipeState {
                depth: 0,
                owned: false,
            };
            let out_two = StdioNosigpipeState {
                depth: 2,
                owned: true,
            };
            let err_one = StdioNosigpipeState {
                depth: 1,
                owned: false,
            };
            assert!(rt::stdio_nosigpipe_load(tbl, StdioOutput::Stdout) == zero);
            assert!(rt::stdio_nosigpipe_load(tbl, StdioOutput::Stderr) == zero);
            let mut out_st = rt::stdio_nosigpipe_load(tbl, StdioOutput::Stdout);
            assert!(!rt::stdio_nosigpipe_try_fast_enter(&mut out_st)?);
            rt::stdio_nosigpipe_commit_enter(&mut out_st, true);
            assert!(rt::stdio_nosigpipe_try_fast_enter(&mut out_st)?);
            rt::stdio_nosigpipe_store(tbl, StdioOutput::Stdout, out_st);
            assert!(rt::stdio_nosigpipe_load(tbl, StdioOutput::Stdout) == out_two);
            assert!(rt::stdio_nosigpipe_load(tbl, StdioOutput::Stderr) == zero);
            let mut err_st = rt::stdio_nosigpipe_load(tbl, StdioOutput::Stderr);
            assert!(!rt::stdio_nosigpipe_try_fast_enter(&mut err_st)?);
            rt::stdio_nosigpipe_commit_enter(&mut err_st, false);
            rt::stdio_nosigpipe_store(tbl, StdioOutput::Stderr, err_st);
            assert!(rt::stdio_nosigpipe_load(tbl, StdioOutput::Stdout) == out_two);
            assert!(rt::stdio_nosigpipe_load(tbl, StdioOutput::Stderr) == err_one);
            let mut out_exit = rt::stdio_nosigpipe_load(tbl, StdioOutput::Stdout);
            assert!(!rt::stdio_nosigpipe_step_exit(&mut out_exit));
            rt::stdio_nosigpipe_store(tbl, StdioOutput::Stdout, out_exit);
            assert!(rt::stdio_nosigpipe_step_exit(&mut out_exit));
            rt::stdio_nosigpipe_store(tbl, StdioOutput::Stdout, out_exit);
            assert!(rt::stdio_nosigpipe_load(tbl, StdioOutput::Stdout) == zero);
            assert!(rt::stdio_nosigpipe_load(tbl, StdioOutput::Stderr) == err_one);
            let mut err_exit = rt::stdio_nosigpipe_load(tbl, StdioOutput::Stderr);
            assert!(!rt::stdio_nosigpipe_step_exit(&mut err_exit));
            rt::stdio_nosigpipe_store(tbl, StdioOutput::Stderr, err_exit);
            assert!(rt::stdio_nosigpipe_load(tbl, StdioOutput::Stderr) == zero);
            assert!(rt::win_console_spill_load(tbl) == spill);
            Ok(())
        })?;
        Ok(())
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn stdio_write_err_bytes_no_sigpipe_and_tty_write_err_no_sigpipe_bypass_fd_2_on_non_system_layers()
{
    rt::testing::check(|| {
        assert!(rt::check_no_sigpipe_non_system_layers()?);
        {
            let (status, out) = rt::test::child_report(|| {
                let code = rt::child_check_no_sigpipe_closed_fd(StdioOutput::Stderr);
                if code != 0 {
                    rt::raw::sys::proc_sys::_exit(code);
                }
            })?;
            rt::assert_child_ok(status, &out);
            Ok(())
        }
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn stdio_write_out_no_sigpipe_bypasses_fd_1_and_signal_mask_on_non_system_layers() {
    rt::testing::check(|| {
        let results = rt::run_write_out_no_sigpipe_non_system_layers()?;
        assert_eq!(&*results.capture_out, "ab");
        assert_eq!(&*results.capture_err, "");
        assert!(results.null_ok);
        assert_eq!(&*results.nested_out, "in");
        assert_eq!(&*results.forwarded_out, "fwd");
        assert!(results.broken_pipe_ok);
        assert!(results.full_ok);
        {
            let (status, out) = rt::test::child_report(|| {
                let code = rt::child_check_no_sigpipe_closed_fd(StdioOutput::Stdout);
                if code != 0 {
                    rt::raw::sys::proc_sys::_exit(code);
                }
            })?;
            rt::assert_child_ok(status, &out);
            Ok(())
        }
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn systemstdio_write_err_bytes_no_sigpipe_survives_closed_stderr_pipe_under_sig_dfl_and_restores_guard()
 {
    rt::testing::check(|| {
        let (status, out) = rt::test::child_report(|| {
            let code = rt::child_check_system_stdio_broken_pipe(StdioOutput::Stderr);
            if code != 0 {
                rt::raw::sys::proc_sys::_exit(code);
            }
        })?;
        rt::assert_child_ok(status, &out);
        Ok(())
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn systemstdio_write_out_no_sigpipe_survives_closed_stdout_pipe_and_restores_guard() {
    rt::testing::check(|| {
        let (status, out) = rt::test::child_report(|| {
            let code = rt::child_check_system_stdio_broken_pipe(StdioOutput::Stdout);
            if code != 0 {
                rt::raw::sys::proc_sys::_exit(code);
            }
        })?;
        rt::assert_child_ok(status, &out);
        Ok(())
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn systemstdio_write_out_no_sigpipe_writes_raw_bytes_to_an_open_stdout_pipe() {
    rt::testing::check(|| {
        let (status, out) = rt::test::child_report(|| {
            let code = rt::child_check_write_out_no_sigpipe_open_pipe();
            if code != 0 {
                rt::raw::sys::proc_sys::_exit(code);
            }
        })?;
        rt::assert_child_ok(status, &out);
        Ok(())
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn darwin_stdio_nosigpipe_guards_keep_fd_1_and_fd_2_independent() {
    rt::testing::check(|| {
        if !cfg!(target_os = "macos") {
            return Ok(());
        }
        {
            let (status, out) = rt::test::child_report(|| {
                let code = rt::child_check_darwin_nosigpipe_independent_fds();
                if code != 0 {
                    rt::raw::sys::proc_sys::_exit(code);
                }
            })?;
            rt::assert_child_ok(status, &out);
            Ok(())
        }
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn stdio_read_in_max_caps_capture_returns_zero_on_empty_layers_defaults_enotsup_and_forwards_via() {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed_text("abcdefghij");
            let mut buf: Bytes = Bytes::new();
            assert_eq!(rt::sys::stdio::read_in_max(&mut buf, 0)?, 0);
            assert!(
                buf.is_empty()
                    && buf.capacity() == 0
                    && rt::sys::stdio::Capture::stdin_left() == 10
            );
            assert_eq!(rt::sys::stdio::read_in_max(&mut buf, 4)?, 4);
            assert!(&buf == b"abcd" && rt::sys::stdio::Capture::stdin_left() == 6);
            assert_eq!(rt::sys::stdio::read_in_max(&mut buf, 3)?, 3);
            assert!(&buf == b"abcdefg" && rt::sys::stdio::Capture::stdin_left() == 3);
            assert_eq!(rt::sys::stdio::read_in_max(&mut buf, 3)?, 3);
            assert!(&buf == b"abcdefghij" && rt::sys::stdio::Capture::stdin_left() == 0);
            assert_eq!(rt::sys::stdio::read_in_max(&mut buf, 16)?, 0);
            assert!(&buf == b"abcdefghij");
            // `u64.MAX` caps to READ_SPARE without huge reservation.
            // `u64.MAX` caps to READ_SPARE without huge reservation.
            let big: Vec<u8> = vec![b'z'; (rt::sys::READ_SPARE + 5) as usize];
            rt::sys::stdio::Capture::feed(&big);
            let mut bbuf: Bytes = Bytes::new();
            assert_eq!(
                rt::sys::stdio::read_in_max(&mut bbuf, u64::MAX)?,
                rt::sys::READ_SPARE
            );
            assert!(
                bbuf.capacity() as u64 == rt::sys::READ_SPARE
                    && rt::sys::stdio::Capture::stdin_left() == 5
            );
            assert_eq!(rt::sys::stdio::read_in_max(&mut bbuf, u64::MAX)?, 5);
            assert_eq!(rt::sys::stdio::read_in_max(&mut bbuf, 8)?, 0);
        }
        {
            let _layer_2 = rt::sys::stdio::Null::provide();

            let mut b: Bytes = Bytes::new();
            assert!(rt::sys::stdio::read_in_max(&mut b, 0)? == 0 && b.capacity() == 0);
            assert!(rt::sys::stdio::read_in_max(&mut b, 16)? == 0 && b.capacity() == 0);
        }
        {
            let _layer_3 = rt::sys::stdio::BrokenPipe::provide();

            let mut b: Bytes = Bytes::new();
            assert!(rt::sys::stdio::read_in_max(&mut b, 0)? == 0 && b.capacity() == 0);
            assert!(rt::sys::stdio::read_in_max(&mut b, 16)? == 0 && b.capacity() == 0);
        }
        {
            let _layer_4 = rt::sys::stdio::Full::provide();

            let mut b: Bytes = Bytes::new();
            assert!(rt::sys::stdio::read_in_max(&mut b, 0)? == 0 && b.capacity() == 0);
            assert!(rt::sys::stdio::read_in_max(&mut b, 16)? == 0 && b.capacity() == 0);
        }
        // Unoverridden layer fails ENOTSUP naming "<stdin>" for both > 0 and 0, even inside Capture.
        // Unoverridden layer fails ENOTSUP naming "<stdin>" for both > 0 and 0, even inside Capture.
        {
            let _layer_6 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed_text("outer");
            {
                let _layer_5 = rt::NoReadInMaxStdio::provide();

                let mut keep: Bytes = Bytes::new();
                rt::push_bytes(&mut keep, "keep".as_bytes());
                rt::assert_stdin_errno(
                    &rt::stdio_err_pair(&rt::sys::stdio::read_in_max(&mut keep, 4)),
                    libc::ENOTSUP,
                );
                rt::assert_stdin_errno(
                    &rt::stdio_err_pair(&rt::sys::stdio::read_in_max(&mut keep, 0)),
                    libc::ENOTSUP,
                );
                assert!(&keep == b"keep");
            }
            assert_eq!(rt::sys::stdio::Capture::stdin_left(), 5);
        }
        // Wrapping layer with `..` forwards read_in_max to outer Capture instead of hitting ENOTSUP.
        // Wrapping layer with `..` forwards read_in_max to outer Capture instead of hitting ENOTSUP.
        {
            let _layer_8 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed_text("hello");
            {
                let _layer_7 = rt::ForwardReadInMaxStdio::provide();

                let mut buf: Bytes = Bytes::new();
                assert!(rt::sys::stdio::read_in_max(&mut buf, 2)? == 2 && &buf == b"he");
                assert!(rt::sys::stdio::read_in_max(&mut buf, 0)? == 0 && &buf == b"he");
            }
            assert_eq!(rt::sys::stdio::Capture::stdin_left(), 3);
        }
        // SystemStdio.read_in_max(0) returns 0 immediately without blocking or reserving.
        // SystemStdio.read_in_max(0) returns 0 immediately without blocking or reserving.
        {
            let _layer_9 = rt::sys::SystemStdio::provide();

            let mut z: Bytes = Bytes::new();
            assert!(rt::sys::stdio::read_in_max(&mut z, 0)? == 0 && z.capacity() == 0);
            Ok(())
        }
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn stdio_read_in_max_and_read_all_bytes_cap_reads_on_a_posix_pipe_without_overreading() {
    rt::testing::check(|| {
        {
            let mut fds: PipePair = PipePair {
                read: -1,
                write: -1,
            };
            let _ = rt::raw::sys::tty_test_pipe_sys::pipe(&mut fds)?;
            let rfd: Fd = rt::os::from_raw(fds.read);
            let end_1__ = 'defer_1: {
                let r_raw: i32 = rfd.raw;
                let mut buf: Bytes = Bytes::new();
                {
                    let wfd: Fd = rt::os::from_raw(fds.write);
                    let _wfd_guard = Scoped::new(wfd, rt::os::close_quiet);
                    assert!(
                        (match rt::sys_read_stdin_fd_max(r_raw, &mut buf, 0) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }) == 0
                            && buf.capacity() == 0
                    );
                    match rt::os::write_all(wfd, b"abcdefghij") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    };
                    assert!(
                        (match rt::sys_read_stdin_fd_max(r_raw, &mut buf, 0) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }) == 0
                            && buf.capacity() == 0
                    );
                    assert_eq!(
                        match rt::sys_read_stdin_fd_max(r_raw, &mut buf, 4) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        },
                        4
                    );
                    assert!(&buf == b"abcd" && (buf.capacity() as u64) < rt::sys::READ_SPARE);
                    assert!(
                        (match rt::sys_read_stdin_fd_max(r_raw, &mut buf, 3) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }) == 3
                            && &buf == b"abcdefg"
                    );
                    assert!(
                        (match rt::sys_read_stdin_fd_max(r_raw, &mut buf, 100) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 Err(e.into()),
                        }) == 3
                            && &buf == b"abcdefghij"
                    );
                }
                assert_eq!(
                    match rt::sys_read_stdin_fd_max(r_raw, &mut buf, 16) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    },
                    0
                );
                // u64.MAX caps reservation to READ_SPARE on an empty buffer.
                // u64.MAX caps reservation to READ_SPARE on an empty buffer.
                let mut hfds: PipePair = PipePair {
                    read: -1,
                    write: -1,
                };
                let _ = match rt::raw::sys::tty_test_pipe_sys::pipe(&mut hfds) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let hrfd: Fd = rt::os::from_raw(hfds.read);
                let end_2__ = 'defer_2: {
                    {
                        let hwfd: Fd = rt::os::from_raw(hfds.write);
                        let _hwfd_guard = Scoped::new(hwfd, rt::os::close_quiet);
                        match rt::os::write_all(hwfd, b"xyz") {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        };
                    }
                    let mut hbuf: Bytes = Bytes::new();
                    assert_eq!(
                        match rt::sys_read_stdin_fd_max(hrfd.raw, &mut hbuf, u64::MAX) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        },
                        3
                    );
                    assert!(hbuf.capacity() as u64 == rt::sys::READ_SPARE && &hbuf == b"xyz");
                    // Pre-allocated spare reuse (both < READ_SPARE and > READ_SPARE asks) does 0 heap allocs;
                    // keep the synchronous pipe write <= 2048 bytes so it never deadlocks on a 4 KiB pipe.
                    // Pre-allocated spare reuse (both < READ_SPARE and > READ_SPARE asks) does 0 heap allocs;
                    // keep the synchronous pipe write <= 2048 bytes so it never deadlocks on a 4 KiB pipe.
                    let mut pfds: PipePair = PipePair {
                        read: -1,
                        write: -1,
                    };
                    let _ = match rt::raw::sys::tty_test_pipe_sys::pipe(&mut pfds) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    let prfd: Fd = rt::os::from_raw(pfds.read);
                    let end_3__ = 'defer_3: {
                        {
                            let pwfd: Fd = rt::os::from_raw(pfds.write);
                            let _pwfd_guard = Scoped::new(pwfd, rt::os::close_quiet);
                            let bulk: Vec<u8> = vec![b'A'; 1024];
                            match rt::os::write_all(pwfd, &bulk) {
                                Ok(v) => v,
                                Err(e) => break 'defer_3 Err(e.into()),
                            };
                        }
                        let mut pbuf: Bytes = Bytes::with_capacity(8192);
                        rt::push_bytes(&mut pbuf, "pre:".as_bytes());
                        let a0: u64 = heap_allocs();
                        assert_eq!(
                            match rt::sys_read_stdin_fd_max(prfd.raw, &mut pbuf, 4) {
                                Ok(v) => v,
                                Err(e) => break 'defer_3 Err(e.into()),
                            },
                            4
                        );
                        assert!(
                            heap_allocs() == a0 && pbuf.capacity() == 8192 && &pbuf == b"pre:AAAA"
                        );
                        let a1: u64 = heap_allocs();
                        assert_eq!(
                            match rt::sys_read_stdin_fd_max(prfd.raw, &mut pbuf, 6000) {
                                Ok(v) => v,
                                Err(e) => break 'defer_3 Err(e.into()),
                            },
                            1020
                        );
                        assert!(
                            heap_allocs() == a1 && pbuf.capacity() == 8192 && pbuf.len() == 1028
                        );
                        // EBADF names "<stdin>" and leaves `into` untouched; max_bytes == 0 short-circuits.
                        // EBADF names "<stdin>" and leaves `into` untouched; max_bytes == 0 short-circuits.
                        let mut keep: Bytes = Bytes::new();
                        rt::push_bytes(&mut keep, "keep".as_bytes());
                        assert!(
                            (match rt::sys_read_stdin_fd_max(-1, &mut keep, 0) {
                                Ok(v) => v,
                                Err(e) => break 'defer_3 Err(e.into()),
                            }) == 0
                                && &keep == b"keep"
                        );
                        rt::assert_stdin_errno(
                            &rt::stdio_err_pair(&rt::sys_read_stdin_fd_max(-1, &mut keep, 8)),
                            libc::EBADF,
                        );
                        assert!(&keep == b"keep");
                        // End-to-end read_all_bytes(5) on a 20-byte pipe leaves bytes 6..20 strictly unread.
                        // End-to-end read_all_bytes(5) on a 20-byte pipe leaves bytes 6..20 strictly unread.
                        let mut cfds: PipePair = PipePair {
                            read: -1,
                            write: -1,
                        };
                        let _ = match rt::raw::sys::tty_test_pipe_sys::pipe(&mut cfds) {
                            Ok(v) => v,
                            Err(e) => break 'defer_3 Err(e.into()),
                        };
                        let crfd: Fd = rt::os::from_raw(cfds.read);
                        let end_4__ = 'defer_4: {
                            {
                                let cwfd: Fd = rt::os::from_raw(cfds.write);
                                let _cwfd_guard = Scoped::new(cwfd, rt::os::close_quiet);
                                match rt::os::write_all(cwfd, b"0123456789abcdefghij") {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_4 Err(e.into()),
                                };
                            }
                            let c_raw: i32 = crfd.raw;
                            {
                                let _layer_5 = rt::PipeFdStdio::provide(c_raw);

                                rt::assert_stdin_invalid(&rt::read_all_err_pair(5));
                            }
                            let mut rest: Bytes = Bytes::new();
                            assert_eq!(
                                match rt::sys_read_stdin_fd_max(c_raw, &mut rest, 64) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_4 Err(e.into()),
                                },
                                14
                            );
                            assert!(&rest == b"6789abcdefghij");
                            // Exact-cap 5-byte pipe succeeds with cap == 5.
                            // Exact-cap 5-byte pipe succeeds with cap == 5.
                            let mut efds: PipePair = PipePair {
                                read: -1,
                                write: -1,
                            };
                            let _ = match rt::raw::sys::tty_test_pipe_sys::pipe(&mut efds) {
                                Ok(v) => v,
                                Err(e) => break 'defer_4 Err(e.into()),
                            };
                            let erfd: Fd = rt::os::from_raw(efds.read);
                            let end_6__ = 'defer_6: {
                                {
                                    let ewfd: Fd = rt::os::from_raw(efds.write);
                                    let _ewfd_guard = Scoped::new(ewfd, rt::os::close_quiet);
                                    match rt::os::write_all(ewfd, b"hello") {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_6 Err(e.into()),
                                    };
                                }
                                {
                                    let _layer_7 = rt::PipeFdStdio::provide(erfd.raw);

                                    let exact: Bytes = match rt::sys::stdio::read_all_bytes(5) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_6 Err(e.into()),
                                    };
                                    assert!(&exact == b"hello" && exact.capacity() == 5);
                                    Ok(())
                                }
                            };
                            rt::os::close_quiet(erfd);
                            end_6__
                        };
                        rt::os::close_quiet(crfd);
                        end_4__
                    };
                    rt::os::close_quiet(prfd);
                    end_3__
                };
                rt::os::close_quiet(hrfd);
                end_2__
            };
            rt::os::close_quiet(rfd);
            end_1__
        }
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn stdio_read_all_bytes_bounds_peak_storage_bytes_consumed_overflow_and_edge_caps() {
    rt::testing::check(|| {
        // cap == 0 on empty succeeds with cap 0; on non-empty consumes at most 1 probe byte.
        // cap == 0 on empty succeeds with cap 0; on non-empty consumes at most 1 probe byte.
        {
            let _layer_1 = rt::sys::stdio::Capture::provide();

            let empty: Bytes = rt::sys::stdio::read_all_bytes(0)?;
            assert!(empty.is_empty() && empty.capacity() == 0);
            rt::sys::stdio::Capture::feed_text("abcdef");
            rt::assert_stdin_invalid(&rt::read_all_err_pair(0));
            assert_eq!(rt::sys::stdio::Capture::stdin_left(), 5);
        }
        // cap == 5 on 5 bytes succeeds; on 100 bytes and 16 KiB leaves index 6 onward unread.
        // cap == 5 on 5 bytes succeeds; on 100 bytes and 16 KiB leaves index 6 onward unread.
        {
            let _layer_2 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed_text("hello");
            let exact: Bytes = rt::sys::stdio::read_all_bytes(5)?;
            assert!(
                &exact == b"hello"
                    && exact.capacity() == 5
                    && rt::sys::stdio::Capture::stdin_left() == 0
            );
            let hundred: Vec<u8> = vec![b'a'; 100];
            rt::sys::stdio::Capture::feed(&hundred);
            rt::assert_stdin_invalid(&rt::read_all_err_pair(5));
            assert_eq!(rt::sys::stdio::Capture::stdin_left(), 94);
        }
        {
            let _layer_3 = rt::sys::stdio::Capture::provide();

            let big: Vec<u8> = vec![b'b'; 16384];
            rt::sys::stdio::Capture::feed(&big);
            rt::assert_stdin_invalid(&rt::read_all_err_pair(5));
            assert_eq!(rt::sys::stdio::Capture::stdin_left(), 16378);
        }
        // cap == u64.MAX on 3 bytes does not overflow or allocate huge capacity.
        // cap == u64.MAX on 3 bytes does not overflow or allocate huge capacity.
        {
            let _layer_4 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed_text("xyz");
            let got: Bytes = rt::sys::stdio::read_all_bytes(u64::MAX)?;
            assert!(&got == b"xyz" && got.capacity() as u64 == rt::sys::READ_SPARE);
        }
        // Scripted/recording Stdio verifies exact ask cap, bytes pulled, and peak buffer capacity.
        // Scripted/recording Stdio verifies exact ask cap, bytes pulled, and peak buffer capacity.
        {
            let _layer_5 = rt::RecordingStdio::provide();

            let s200: Vec<u8> = vec![b'c'; 200];
            rt::recording_stdio_control::reset(&s200, 100);
            rt::assert_stdin_invalid(&rt::read_all_err_pair(10));
            assert!(rt::recording_stdio_control::max_ask() <= 10);
            assert_eq!(rt::recording_stdio_control::pulled(), 11);
            assert_eq!(rt::recording_stdio_control::peak_cap(), 10);
            assert_eq!(rt::recording_stdio_control::left(), 189);
            // cap == READ_SPARE (4096): exact succeeds with cap 4096; +1 fails without over-growing.
            // cap == READ_SPARE (4096): exact succeeds with cap 4096; +1 fails without over-growing.
            let s4096: Vec<u8> = vec![b'd'; rt::sys::READ_SPARE as usize];
            rt::recording_stdio_control::reset(&s4096, rt::sys::READ_SPARE);
            let g4096: Bytes = rt::sys::stdio::read_all_bytes(rt::sys::READ_SPARE)?;
            assert!(
                g4096.len() as u64 == rt::sys::READ_SPARE
                    && g4096.capacity() as u64 == rt::sys::READ_SPARE
            );
            assert!(
                rt::recording_stdio_control::peak_cap() == rt::sys::READ_SPARE
                    && rt::recording_stdio_control::pulled() == rt::sys::READ_SPARE
            );
            let s4097: Vec<u8> = vec![b'd'; (rt::sys::READ_SPARE + 1) as usize];
            rt::recording_stdio_control::reset(&s4097, rt::sys::READ_SPARE);
            rt::assert_stdin_invalid(&rt::read_all_err_pair(rt::sys::READ_SPARE));
            assert_eq!(rt::recording_stdio_control::peak_cap(), rt::sys::READ_SPARE);
            assert_eq!(
                rt::recording_stdio_control::pulled(),
                rt::sys::READ_SPARE + 1
            );
            assert_eq!(rt::recording_stdio_control::left(), 0);
            // cap == 5000 (> READ_SPARE): growth clamps to 5000 instead of doubling to 8192.
            // cap == 5000 (> READ_SPARE): growth clamps to 5000 instead of doubling to 8192.
            let s5000: Vec<u8> = vec![b'e'; 5000];
            rt::recording_stdio_control::reset(&s5000, rt::sys::READ_SPARE);
            let g5000: Bytes = rt::sys::stdio::read_all_bytes(5000)?;
            assert!(
                g5000.len() == 5000
                    && g5000.capacity() == 5000
                    && rt::recording_stdio_control::peak_cap() == 5000
            );
            let s10000: Vec<u8> = vec![b'e'; 10000];
            rt::recording_stdio_control::reset(&s10000, rt::sys::READ_SPARE);
            rt::assert_stdin_invalid(&rt::read_all_err_pair(5000));
            assert_eq!(rt::recording_stdio_control::peak_cap(), 5000);
            assert_eq!(rt::recording_stdio_control::pulled(), 5001);
            assert_eq!(rt::recording_stdio_control::left(), 4999);
        }
        // Unoverridden layer fails ENOTSUP (does not fall back to read_in, which returns EIO).
        // Unoverridden layer fails ENOTSUP (does not fall back to read_in, which returns EIO).
        {
            let _layer_6 = rt::NoReadInMaxStdio::provide();

            rt::assert_stdin_errno(&rt::read_all_err_pair(10), libc::ENOTSUP);
        }
        // Misbehaving layer pushing past cap is still rejected (whether it reports 32 or 0).
        // Misbehaving layer pushing past cap is still rejected (whether it reports 32 or 0).
        {
            let _layer_7 = rt::OverPushStdio::provide(false);

            rt::assert_stdin_invalid(&rt::read_all_err_pair(5));
        }
        {
            let _layer_8 = rt::OverPushStdio::provide(true);

            rt::assert_stdin_invalid(&rt::read_all_err_pair(5));
        }
        // Windows console UTF-16 budget ensures 3 * k + 1 <= max_bytes and clamps at WIN_CONSOLE_CHUNK_WCHARS.
        // Windows console UTF-16 budget ensures 3 * k + 1 <= max_bytes and clamps at WIN_CONSOLE_CHUNK_WCHARS.
        assert_eq!(rt::win_console_max_wchars(0), 0);
        assert_eq!(rt::win_console_max_wchars(1), 0);
        assert_eq!(rt::win_console_max_wchars(2), 0);
        assert_eq!(rt::win_console_max_wchars(3), 0);
        assert_eq!(rt::win_console_max_wchars(4), 1);
        assert_eq!(rt::win_console_max_wchars(6), 1);
        assert_eq!(rt::win_console_max_wchars(7), 2);
        assert_eq!(rt::win_console_max_wchars(10), 3);
        assert_eq!(
            rt::win_console_max_wchars(49153),
            rt::WIN_CONSOLE_CHUNK_WCHARS
        );
        assert_eq!(
            rt::win_console_max_wchars(u64::MAX),
            rt::WIN_CONSOLE_CHUNK_WCHARS
        );
        for &mb in [
            4u64, 5u64, 6u64, 7u64, 9u64, 10u64, 100u64, 4096u64, 49153u64,
        ]
        .iter()
        {
            let k: u64 = rt::win_console_max_wchars(mb);
            assert!(k >= 1 && k * 3 + 1 <= mb);
        }
        // Redirected Windows ReadFile failure helper preserves ERROR_MORE_DATA bytes and EOF codes.
        // Redirected Windows ReadFile failure helper preserves ERROR_MORE_DATA bytes and EOF codes.
        assert!(rt::sys::win_read_fail_bytes(234, 7) == Some(7));
        assert!(rt::sys::win_read_fail_bytes(234, 0) == None);
        assert!(rt::sys::win_read_fail_bytes(109, 0) == Some(0));
        assert!(rt::sys::win_read_fail_bytes(38, 0) == Some(0));
        assert!(rt::sys::win_read_fail_bytes(232, 0) == Some(0));
        assert!(rt::sys::win_read_fail_bytes(233, 0) == Some(0));
        assert!(rt::sys::win_read_fail_bytes(5, 0) == None);
        Ok(())
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn win_console_spill_and_read_all_bytes_handle_1_3_byte_caps_and_4093_4100_boundaries() {
    rt::testing::check(|| {
        let empty_spill: WinConsoleSpill = WinConsoleSpill {
            packed: 0,
            handle: 0,
        };
        let mut st: WinConsoleSpill = empty_spill;
        let mut out: Bytes = Bytes::new();
        // 4-byte emoji split 1 + 2 + 1 with unused lanes zeroed on every step.
        // 4-byte emoji split 1 + 2 + 1 with unused lanes zeroed on every step.
        assert_eq!(
            rt::win_console_spill_commit(&mut st, 11, b"\xF0\x9F\x98\x80", 1, &mut out)?,
            1
        );
        assert!(&out == b"\xF0" && (st.packed & 0xFF) == 3 && st.handle == 11);
        assert!(
            rt::win_console_spill_drain(&mut st, 11, 0, &mut out) == 0 && (st.packed & 0xFF) == 3
        );
        assert_eq!(rt::win_console_spill_drain(&mut st, 11, 2, &mut out), 2);
        assert!(&out == b"\xF0\x9F\x98" && st.packed == rt::win_console_spill_pack(1, 0x80, 0, 0));
        assert_eq!(rt::win_console_spill_drain(&mut st, 11, 5, &mut out), 1);
        assert!(&out == b"\xF0\x9F\x98\x80" && st == empty_spill);
        // Handle switch drops stale buffered bytes without leaking them into the new handle.
        // Handle switch drops stale buffered bytes without leaking them into the new handle.
        let mut switched: Bytes = Bytes::new();
        assert_eq!(
            rt::win_console_spill_commit(&mut st, 11, b"\xC3\xA9", 1, &mut switched)?,
            1
        );
        assert!(
            rt::win_console_spill_drain(&mut st, 22, 4, &mut switched) == 0 && st == empty_spill
        );
        assert!(&switched == b"\xC3");
        // 3-byte euro split 2 + 1; malformed len > 3 clears; rem > 3 fails EIO.
        // 3-byte euro split 2 + 1; malformed len > 3 clears; rem > 3 fails EIO.
        let mut euro: Bytes = Bytes::new();
        assert_eq!(
            rt::win_console_spill_commit(&mut st, 7, b"\xE2\x82\xAC", 2, &mut euro)?,
            2
        );
        assert!(
            rt::win_console_spill_drain(&mut st, 7, 2, &mut euro) == 1
                && &euro == b"\xE2\x82\xAC"
                && st == empty_spill
        );
        st = WinConsoleSpill {
            packed: 4,
            handle: 7,
        };
        assert!(rt::win_console_spill_drain(&mut st, 7, 1, &mut euro) == 0 && st == empty_spill);
        let over_err: bool = match 'try_1: {
            let _ = match rt::win_console_spill_commit(&mut st, 7, b"abcde", 1, &mut euro) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Errno { code }) => code == libc::EIO,
        };
        assert!(over_err);
        // End-to-end read_in + read_in_max + read_all_bytes over simulated UTF-16 Windows console.
        // End-to-end read_in + read_in_max + read_all_bytes over simulated UTF-16 Windows console.
        {
            let _layer_5 = rt::SimWinConsoleStdio::provide();

            // read_in drains spill left by read_in_max(1) on "😀" without a second ReadConsoleW.
            // read_in drains spill left by read_in_max(1) on "😀" without a second ReadConsoleW.
            let emoji_a: Vec<u16> = vec![0xD83D, 0xDE00, 0x0041];
            rt::sim_win_console_control::reset(&emoji_a, 1);
            let mut eb: Bytes = Bytes::new();
            assert!(
                rt::sys::stdio::read_in_max(&mut eb, 1)? == 1
                    && rt::sim_win_console_control::reads() == 1
            );
            assert!(
                rt::sys::stdio::read_in(&mut eb)? == 3 && rt::sim_win_console_control::reads() == 1
            );
            assert!(
                rt::sys::stdio::read_in(&mut eb)? == 1 && rt::sim_win_console_control::reads() == 2
            );
            assert!(&eb == b"\xF0\x9F\x98\x80A");
            // cap == 0 on empty and on Ctrl+Z (0x1A) EOF succeeds with cap 0.
            // cap == 0 on empty and on Ctrl+Z (0x1A) EOF succeeds with cap 0.
            let no_units: Vec<u16> = Vec::new();
            rt::sim_win_console_control::reset(&no_units, 1);
            let z0: Bytes = rt::sys::stdio::read_all_bytes(0)?;
            assert!(z0.is_empty() && z0.capacity() == 0);
            let ctrl_z: Vec<u16> = vec![0x001A];
            rt::sim_win_console_control::reset(&ctrl_z, 1);
            let z1: Bytes = rt::sys::stdio::read_all_bytes(0)?;
            assert!(z1.is_empty() && z1.capacity() == 0);
            // Mixed 1/2/3/4-byte scalars ("aé€😀" = 10 UTF-8 bytes) at caps 0..=5 and exact 10.
            // Mixed 1/2/3/4-byte scalars ("aé€😀" = 10 UTF-8 bytes) at caps 0..=5 and exact 10.
            let mixed: Vec<u16> = vec![0x0061, 0x00E9, 0x20AC, 0xD83D, 0xDE00];
            let mixed_utf8: &[u8] = b"a\xC3\xA9\xE2\x82\xAC\xF0\x9F\x98\x80";
            for cap in 0u64..6 {
                rt::sim_win_console_control::reset(&mixed, 1);
                rt::assert_stdin_invalid(&rt::read_all_err_pair(cap));
                let tail: Bytes = rt::sys::stdio::read_all_bytes(u64::MAX)?;
                assert!(&tail == &mixed_utf8[(cap + 1) as usize..mixed_utf8.len()]);
            }
            rt::sim_win_console_control::reset(&mixed, 1);
            assert!(&rt::sys::stdio::read_all_bytes(10)? == mixed_utf8);
            // Exact-cap on 1-, 2-, 3-, and 4-byte single scalars plus cap = exact - 1 refusal.
            // Exact-cap on 1-, 2-, 3-, and 4-byte single scalars plus cap = exact - 1 refusal.
            let s1: Vec<u16> = vec![0x0041];
            rt::sim_win_console_control::reset(&s1, 1);
            assert!(&rt::sys::stdio::read_all_bytes(1)? == b"A");
            rt::sim_win_console_control::reset(&s1, 1);
            rt::assert_stdin_invalid(&rt::read_all_err_pair(0));
            let s2: Vec<u16> = vec![0x00E9];
            rt::sim_win_console_control::reset(&s2, 1);
            assert!(&rt::sys::stdio::read_all_bytes(2)? == b"\xC3\xA9");
            rt::sim_win_console_control::reset(&s2, 1);
            rt::assert_stdin_invalid(&rt::read_all_err_pair(1));
            let s3: Vec<u16> = vec![0x20AC];
            rt::sim_win_console_control::reset(&s3, 1);
            assert!(&rt::sys::stdio::read_all_bytes(3)? == b"\xE2\x82\xAC");
            rt::sim_win_console_control::reset(&s3, 1);
            rt::assert_stdin_invalid(&rt::read_all_err_pair(2));
            let s4: Vec<u16> = vec![0xD83D, 0xDE00];
            rt::sim_win_console_control::reset(&s4, 1);
            assert!(&rt::sys::stdio::read_all_bytes(4)? == b"\xF0\x9F\x98\x80");
            rt::sim_win_console_control::reset(&s4, 1);
            rt::assert_stdin_invalid(&rt::read_all_err_pair(3));
            // 4093..4100 boundary: 4093 ASCII 'a' + "é" (2) + "€" (3) + "😀" (4) = 4102 UTF-8 bytes.
            // 4093..4100 boundary: 4093 ASCII 'a' + "é" (2) + "€" (3) + "😀" (4) = 4102 UTF-8 bytes.
            let mut long_u16: Vec<u16> = vec![0x0061; 4093];
            long_u16.push(0x00E9);
            long_u16.push(0x20AC);
            long_u16.push(0xD83D);
            long_u16.push(0xDE00);
            let mut long_utf8: Bytes = Bytes::with_capacity(4102);
            for _i in 0u64..4093 {
                rt::push_byte(&mut long_utf8, b'a');
            }
            rt::push_bytes(&mut long_utf8, b"\xC3\xA9\xE2\x82\xAC\xF0\x9F\x98\x80");
            rt::sim_win_console_control::reset(&long_u16, 1);
            assert!(&rt::sys::stdio::read_all_bytes(u64::MAX)? == &long_utf8);
            rt::sim_win_console_control::reset(&long_u16, 1);
            assert!(&rt::sys::stdio::read_all_bytes(4102)? == &long_utf8);
            for cap in 4093u64..4101 {
                rt::sim_win_console_control::reset(&long_u16, 1);
                rt::assert_stdin_invalid(&rt::read_all_err_pair(cap));
                let tail: Bytes = rt::sys::stdio::read_all_bytes(u64::MAX)?;
                assert!(&tail == &(&long_utf8)[(cap + 1) as usize..4102]);
            }
            Ok(())
        }
    });
}

// std/sys_host_tests.blood
#[test]
#[cfg(test)]
fn signal_table_keeps_stdout_and_stderr_nosigpipe_slots_8_aligned_and_disjoint() {
    rt::testing::check(|| {
        assert_eq!(rt::sys::SIG_TBL_STDIO_NOSIGPIPE_SLOT_BYTES, 8);
        assert_eq!(
            rt::sys::SIG_TBL_STDOUT_NOSIGPIPE,
            rt::sys::SIG_TBL_SIGPIPE + rt::sys::SIG_TBL_SIGPIPE_BYTES
        );
        assert_eq!(rt::sys::SIG_TBL_STDOUT_NOSIGPIPE, 3488);
        assert_eq!(rt::sys::SIG_TBL_STDOUT_NOSIGPIPE % 8, 0);
        assert_eq!(
            rt::sys::SIG_TBL_STDERR_NOSIGPIPE,
            rt::sys::SIG_TBL_STDOUT_NOSIGPIPE + rt::sys::SIG_TBL_STDIO_NOSIGPIPE_SLOT_BYTES
        );
        assert_eq!(rt::sys::SIG_TBL_STDERR_NOSIGPIPE, 3496);
        assert_eq!(rt::sys::SIG_TBL_STDERR_NOSIGPIPE % 8, 0);
        assert_eq!(
            rt::sys::SIG_TBL_WIN_CONSOLE,
            rt::sys::SIG_TBL_STDERR_NOSIGPIPE + rt::sys::SIG_TBL_STDIO_NOSIGPIPE_SLOT_BYTES
        );
        assert_eq!(rt::sys::SIG_TBL_WIN_CONSOLE, 3504);
        assert_eq!(rt::sys::SIG_TBL_WIN_CONSOLE % 8, 0);
        assert_eq!(
            rt::sys::SIG_TBL_WIN_CONSOLE_OUT,
            rt::sys::SIG_TBL_WIN_CONSOLE + rt::sys::SIG_TBL_WIN_CONSOLE_BYTES
        );
        assert_eq!(rt::sys::SIG_TBL_WIN_CONSOLE_OUT, 3520);
        assert_eq!(rt::sys::SIG_TBL_WIN_CONSOLE_OUT % 8, 0);
        assert_eq!(rt::sys::SIG_TBL_WIN_CONSOLE_OUT_SLOT_BYTES, 16);
        assert_eq!(rt::sys::SIG_TBL_WIN_CONSOLE_OUT_SLOTS, 3);
        assert_eq!(rt::sys::SIG_TBL_WIN_CONSOLE_OUT_BYTES, 48);
        assert_eq!(rt::sys::SIG_TBL_BYTES, 3568);
        assert_eq!(rt::sys::SIG_TBL_BYTES % 8, 0);
        assert_eq!(rt::sys::SIG_TBL_WORDS * 8, rt::sys::SIG_TBL_BYTES);
        Ok(())
    });
}
