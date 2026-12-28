//! Translated from `std.tests.sys_process_linux_chdir`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/process/linux_chdir_tests.blood
#[test]
#[cfg(test)]
fn linux_append_path_candidates_matches_posix_spawnp_path_splitting() {
    rt::testing::check(|| {
        let mut b1: Bytes = Bytes::new();
        let mut o1: Vec<u64> = Vec::new();
        assert!(!rt::linux_append_path_candidates(
            &mut b1,
            &mut o1,
            "./tool",
            Some(b"/usr/bin")
        ));
        assert!(rt::lc_read_cstrs(&b1, &o1) == vec![Str::lit("./tool")]);
        let mut b2: Bytes = Bytes::new();
        let mut o2: Vec<u64> = Vec::new();
        assert!(rt::linux_append_path_candidates(
            &mut b2, &mut o2, "ls", None
        ));
        assert!(rt::lc_read_cstrs(&b2, &o2) == vec![Str::lit("/bin/ls"), Str::lit("/usr/bin/ls")]);
        let mut b3: Bytes = Bytes::new();
        let mut o3: Vec<u64> = Vec::new();
        assert!(rt::linux_append_path_candidates(
            &mut b3,
            &mut o3,
            "ar",
            Some(b":/opt/bin/:/usr/local/bin:")
        ));
        assert!(
            rt::lc_read_cstrs(&b3, &o3)
                == vec![
                    Str::lit("ar"),
                    Str::lit("/opt/bin/ar"),
                    Str::lit("/usr/local/bin/ar"),
                    Str::lit("ar")
                ]
        );
        let mut b4: Bytes = Bytes::new();
        let mut o4: Vec<u64> = Vec::new();
        assert!(rt::linux_append_path_candidates(
            &mut b4,
            &mut o4,
            "sh",
            Some(b"")
        ));
        assert!(rt::lc_read_cstrs(&b4, &o4) == vec![Str::lit("sh")]);
        let mut huge: Vec<u8> = Vec::new();
        for _i in 0u64..4100 {
            huge.push(97);
        }
        huge.push(58);
        huge.push(47);
        huge.push(98);
        huge.push(105);
        huge.push(110);
        let mut b5: Bytes = Bytes::new();
        let mut o5: Vec<u64> = Vec::new();
        assert!(rt::linux_append_path_candidates(
            &mut b5,
            &mut o5,
            "sh",
            Some(&huge[..huge.len()])
        ));
        assert!(rt::lc_read_cstrs(&b5, &o5) == vec![Str::lit("/bin/sh")]);
        assert!(rt::lc_sigblk_has_bit("SigBlk:\t0000000000800000", 23));
        assert!(rt::lc_sigblk_has_bit("SigBlk:\t0000000000810000", 23));
        assert!(!rt::lc_sigblk_has_bit("SigBlk:\t0000000000000000", 23));
        assert!(!rt::lc_sigblk_has_bit("SigBlk:", 23));
        assert!(!rt::lc_sigblk_has_bit("other", 23));
        Ok(())
    });
}

// std/sys/process/linux_chdir_tests.blood
#[test]
#[cfg(test)]
fn linux_fork_exec_in_dir_spawns_in_cwd_without_mutating_parent_cwd_and_reports_errors() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        {
            let _layer_1 = rt::sys::SystemFs::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "blood-fork-cwd")?;
            let parent_before: Str = rt::sys::cwd()?;
            // 1. Capture pwd and env via PATH search inside `dir`.
            // 1. Capture pwd and env via PATH search inside `dir`.
            let mut cmd: Command = rt::sys::command("sh");
            rt::sys::in_dir(&mut cmd, &dir.clone());
            rt::sys::arg(&mut cmd, "-c");
            rt::sys::arg(&mut cmd, "printf '%s|%s' \"$(pwd -P)\" \"$K_FORK\"");
            cmd.stdout = Stream::Capture;
            cmd.stderr = Stream::MergeStdout;
            let mut child: Child = Child {
                actions: SpawnActions { words: [0u64; 12] },
                out: PipeEnds {
                    read: PipeEnd::Closed,
                    write: PipeEnd::Closed,
                },
                err: PipeEnds {
                    read: PipeEnd::Closed,
                    write: PipeEnd::Closed,
                },
                phase: ChildPhase::Built,
                budget: RunBudget {
                    started: rt::rt::monotonic_ns(),
                    limit_ns: 0,
                },
                actions_live: false,
                spent: false,
                grouped: false,
            };
            rt::pipe_into(&mut child.out, "sh")?;
            let mut pid: SpawnPid = SpawnPid { value: 0 };
            let rc: i32 = rt::linux_fork_exec_in_dir(
                &mut pid,
                child,
                &cmd,
                SpawnStdin::Null,
                false,
                SpawnGroup::OwnGroup,
                &vec![
                    Str::lit("sh"),
                    Str::lit("-c"),
                    Str::lit("printf '%s|%s' \"$(pwd -P)\" \"$K_FORK\""),
                ],
                &vec![Str::lit("PATH=/usr/bin:/bin"), Str::lit("K_FORK=ok")],
            );
            assert!(rc == 0 && pid.value > 0);
            rt::close_write(&mut child.out);
            child.phase = ChildPhase::Spawned(pid);
            child.grouped = true;
            let mut out_bytes: Vec<u8> = Vec::new();
            let mut err_bytes: Vec<u8> = Vec::new();
            rt::drain(
                &mut child,
                "sh",
                rt::sys::MAX_CAPTURE_BYTES,
                &mut out_bytes,
                &mut err_bytes,
            )?;
            let st: Exit = rt::abandon(&mut child);
            assert!(matches!(st, Exit::Code(code) if code == 0));
            assert_eq!(
                &*rt::sys::decode_utf8_lossy(&out_bytes),
                &*rt::text(&[&dir, &"|ok"])
            );
            assert_eq!(&*rt::sys::cwd()?, &*parent_before);
            // 2. Missing cwd returns ENOENT and reaps child.
            // 2. Missing cwd returns ENOENT and reaps child.
            let mut bad_cmd: Command = rt::sys::command("/bin/true");
            rt::sys::in_dir(&mut bad_cmd, &rt::text(&[&dir, &"/does-not-exist"]));
            let bad_child: Child = Child {
                actions: SpawnActions { words: [0u64; 12] },
                out: PipeEnds {
                    read: PipeEnd::Closed,
                    write: PipeEnd::Closed,
                },
                err: PipeEnds {
                    read: PipeEnd::Closed,
                    write: PipeEnd::Closed,
                },
                phase: ChildPhase::Built,
                budget: RunBudget {
                    started: rt::rt::monotonic_ns(),
                    limit_ns: 0,
                },
                actions_live: false,
                spent: false,
                grouped: false,
            };
            let mut bad_pid: SpawnPid = SpawnPid { value: 0 };
            let bad_rc: i32 = rt::linux_fork_exec_in_dir(
                &mut bad_pid,
                bad_child,
                &bad_cmd,
                SpawnStdin::Null,
                false,
                SpawnGroup::None,
                &vec![Str::lit("/bin/true")],
                &Vec::new(),
            );
            assert!(bad_rc == libc::ENOENT && bad_pid.value == 0);
            // 3. Missing binary returns ENOENT.
            // 3. Missing binary returns ENOENT.
            let mut miss_cmd: Command = rt::sys::command(&rt::text(&[&dir, &"/no-such-bin"]));
            rt::sys::in_dir(&mut miss_cmd, &dir.clone());
            let mut miss_pid: SpawnPid = SpawnPid { value: 0 };
            let miss_rc: i32 = rt::linux_fork_exec_in_dir(
                &mut miss_pid,
                bad_child,
                &miss_cmd,
                SpawnStdin::Null,
                false,
                SpawnGroup::None,
                &vec![rt::text(&[&dir, &"/no-such-bin"])],
                &Vec::new(),
            );
            assert!(miss_rc == libc::ENOENT && miss_pid.value == 0);
            // 4. Non-executable file returns EACCES (and stderr merges into stdout when share_file/MergeStdout).
            // 4. Non-executable file returns EACCES (and stderr merges into stdout when share_file/MergeStdout).
            let noexec: Str = rt::text(&[&dir, &"/noexec"]);
            rt::sys::fs::write(
                &noexec.clone(),
                &vec![35, 33, 47, 98, 105, 110, 47, 115, 104, 10],
            )?;
            let mut ne_cmd: Command = rt::sys::command("./noexec");
            rt::sys::in_dir(&mut ne_cmd, &dir.clone());
            let mut ne_pid: SpawnPid = SpawnPid { value: 0 };
            let ne_rc: i32 = rt::linux_fork_exec_in_dir(
                &mut ne_pid,
                bad_child,
                &ne_cmd,
                SpawnStdin::Null,
                false,
                SpawnGroup::None,
                &vec![Str::lit("./noexec")],
                &Vec::new(),
            );
            assert!(ne_rc == libc::EACCES && ne_pid.value == 0);
            // 5. Detached session (setsid) and independent Stream.Null outputs exit 0; SpawnStdin.Pipe delivers input and closes CLOEXEC pipe.
            // 5. Detached session (setsid) and independent Stream.Null outputs exit 0; SpawnStdin.Pipe delivers input and closes CLOEXEC pipe.
            let mut pin: PipeEnds = PipeEnds {
                read: PipeEnd::Closed,
                write: PipeEnd::Closed,
            };
            rt::pipe_into(&mut pin, "cat")?;
            let mut extra: PipeEnds = PipeEnds {
                read: PipeEnd::Closed,
                write: PipeEnd::Closed,
            };
            rt::pipe_into(&mut extra, "cat")?;
            let extra_rd: i32 = rt::raw_of(extra.read);
            let mut pipe_cmd: Command = rt::sys::command("/bin/sh");
            rt::sys::in_dir(&mut pipe_cmd, &dir.clone());
            pipe_cmd.stdout = Stream::Capture;
            pipe_cmd.stderr = Stream::Null;
            let mut pipe_child: Child = Child {
                actions: SpawnActions { words: [0u64; 12] },
                out: PipeEnds {
                    read: PipeEnd::Closed,
                    write: PipeEnd::Closed,
                },
                err: PipeEnds {
                    read: PipeEnd::Closed,
                    write: PipeEnd::Closed,
                },
                phase: ChildPhase::Built,
                budget: RunBudget {
                    started: rt::rt::monotonic_ns(),
                    limit_ns: 0,
                },
                actions_live: false,
                spent: false,
                grouped: false,
            };
            rt::pipe_into(&mut pipe_child.out, "/bin/sh")?;
            let mut pipe_pid: SpawnPid = SpawnPid { value: 0 };
            let pipe_script: Str = rt::text(&[
                &"read line; if [ -e /proc/self/fd/",
                &extra_rd,
                &" ]; then echo leaked; else echo \"$line:closed\"; fi",
            ]);
            let pipe_rc: i32 = rt::linux_fork_exec_in_dir(
                &mut pipe_pid,
                pipe_child,
                &pipe_cmd,
                SpawnStdin::Pipe(rt::raw_of(pin.read)),
                false,
                SpawnGroup::Raw {
                    own_group: true,
                    reset_sigpipe: true,
                    detached: true,
                },
                &vec![Str::lit("/bin/sh"), Str::lit("-c"), pipe_script],
                &vec![Str::lit("PATH=/usr/bin:/bin")],
            );
            assert!(pipe_rc == 0 && pipe_pid.value > 0);
            rt::close_read(&mut pin);
            let _ = rt::raw::os::libc::write(rt::raw_of(pin.write), b"hi\n");
            rt::close_write(&mut pin);
            rt::close_read(&mut extra);
            rt::close_write(&mut extra);
            rt::close_write(&mut pipe_child.out);
            pipe_child.phase = ChildPhase::Spawned(pipe_pid);
            pipe_child.grouped = true;
            let mut po: Vec<u8> = Vec::new();
            let mut pe: Vec<u8> = Vec::new();
            rt::drain(
                &mut pipe_child,
                "/bin/sh",
                rt::sys::MAX_CAPTURE_BYTES,
                &mut po,
                &mut pe,
            )?;
            let pst: Exit = rt::abandon(&mut pipe_child);
            assert!(matches!(pst, Exit::Code(dc) if dc == 0));
            assert_eq!(&*rt::sys::decode_utf8_lossy(&po), "hi:closed\n");
            // 6. PATH search returns ENOENT when no match exists in PATH.
            // 6. PATH search returns ENOENT when no match exists in PATH.
            let mut nomatch_cmd: Command = rt::sys::command("blood_definitely_missing_bin_278");
            rt::sys::in_dir(&mut nomatch_cmd, &dir.clone());
            let mut nm_pid: SpawnPid = SpawnPid { value: 0 };
            assert_eq!(
                rt::linux_fork_exec_in_dir(
                    &mut nm_pid,
                    bad_child,
                    &nomatch_cmd,
                    SpawnStdin::Null,
                    false,
                    SpawnGroup::None,
                    &vec![Str::lit("blood_definitely_missing_bin_278")],
                    &Vec::new()
                ),
                libc::ENOENT
            );
            // 7. Masked signal set propagates to child matching `posix_spawnp` (SIGXCPU=24 -> bit 23).
            // 7. Masked signal set propagates to child matching `posix_spawnp` (SIGXCPU=24 -> bit 23).
            let sig_bit: u64 = 23;
            let mut mask: SigSet = SigSet { words: [0u64; 16] };
            mask.words[0] = 1u64 << sig_bit;
            let probe_argv: Vec<Str> = vec![
                Str::lit("/bin/sh"),
                Str::lit("-c"),
                Str::lit("exec grep '^SigBlk:' /proc/self/status"),
            ];
            let probe_env: Vec<Str> = vec![Str::lit("PATH=/usr/bin:/bin")];
            let mut m_cmd: Command = rt::sys::command("/bin/sh");
            rt::sys::in_dir(&mut m_cmd, &dir.clone());
            m_cmd.stdout = Stream::Capture;
            let mut m_child: Child = Child {
                actions: SpawnActions { words: [0u64; 12] },
                out: PipeEnds {
                    read: PipeEnd::Closed,
                    write: PipeEnd::Closed,
                },
                err: PipeEnds {
                    read: PipeEnd::Closed,
                    write: PipeEnd::Closed,
                },
                phase: ChildPhase::Built,
                budget: RunBudget {
                    started: rt::rt::monotonic_ns(),
                    limit_ns: 0,
                },
                actions_live: false,
                spent: false,
                grouped: false,
            };
            rt::pipe_into(&mut m_child.out, "/bin/sh")?;
            let mut m_pid: SpawnPid = SpawnPid { value: 0 };
            let m_rc: i32 = rt::linux_fork_exec_in_dir(
                &mut m_pid,
                m_child,
                &m_cmd,
                SpawnStdin::Null,
                false,
                SpawnGroup::Masked(mask),
                &rt::clone_vec(&probe_argv),
                &rt::clone_vec(&probe_env),
            );
            assert!(m_rc == 0 && m_pid.value > 0);
            rt::close_write(&mut m_child.out);
            m_child.phase = ChildPhase::Spawned(m_pid);
            m_child.grouped = true;
            let mut mo: Vec<u8> = Vec::new();
            let mut me: Vec<u8> = Vec::new();
            rt::drain(
                &mut m_child,
                "/bin/sh",
                rt::sys::MAX_CAPTURE_BYTES,
                &mut mo,
                &mut me,
            )?;
            let _ = rt::abandon(&mut m_child);
            let fork_blk: Str = Str::from(rt::sys::decode_utf8_lossy(&mo).trim_ascii());
            let mut s_child: Child = Child {
                actions: SpawnActions { words: [0u64; 12] },
                out: PipeEnds {
                    read: PipeEnd::Closed,
                    write: PipeEnd::Closed,
                },
                err: PipeEnds {
                    read: PipeEnd::Closed,
                    write: PipeEnd::Closed,
                },
                phase: ChildPhase::Built,
                budget: RunBudget {
                    started: rt::rt::monotonic_ns(),
                    limit_ns: 0,
                },
                actions_live: false,
                spent: false,
                grouped: false,
            };
            rt::pipe_into(&mut s_child.out, "/bin/sh")?;
            assert_eq!(
                rt::raw::sys::proc_sys::actions_init(&mut s_child.actions),
                0
            );
            s_child.actions_live = true;
            assert_eq!(
                {
                    let from = rt::raw_of(s_child.out.write);
                    rt::raw::sys::proc_sys::actions_dup(&mut s_child.actions, from, 1)
                },
                0
            );
            let mut s_pid: SpawnPid = SpawnPid { value: 0 };
            let s_rc: i32 = rt::spawn_in(
                &mut s_pid,
                "/bin/sh",
                s_child.actions,
                SpawnGroup::Masked(mask),
                &probe_argv,
                &probe_env,
            );
            rt::close_actions(&mut s_child);
            assert!(s_rc == 0 && s_pid.value > 0);
            rt::close_write(&mut s_child.out);
            s_child.phase = ChildPhase::Spawned(s_pid);
            s_child.grouped = true;
            let mut so: Vec<u8> = Vec::new();
            let mut se: Vec<u8> = Vec::new();
            rt::drain(
                &mut s_child,
                "/bin/sh",
                rt::sys::MAX_CAPTURE_BYTES,
                &mut so,
                &mut se,
            )?;
            let _ = rt::abandon(&mut s_child);
            let spawn_blk: Str = Str::from(rt::sys::decode_utf8_lossy(&so).trim_ascii());
            assert_eq!(&*fork_blk, &*spawn_blk);
            let check_msg: Str = if rt::lc_sigblk_has_bit(&fork_blk, sig_bit) {
                Str::lit("ok")
            } else {
                fork_blk.clone()
            };
            assert_eq!(&*check_msg, "ok");
            let _ = rt::os::remove_all(&dir);
            Ok(())
        }
    });
}

// std/sys/process/linux_chdir_tests.blood
#[test]
#[cfg(test)]
fn std_sys_actions_dir_rejects_embedded_nul_bytes_with_einval_on_linux_and_macos() {
    rt::testing::check(|| {
        let mut actions = SpawnActions { words: [0u64; 12] };
        assert_eq!(rt::raw::sys::proc_sys::actions_init(&mut actions), 0);
        let end_1__ = {
            assert_eq!(rt::sys::actions_dir(&mut actions, "dir/a\0b"), libc::EINVAL);
            assert_eq!(rt::sys::actions_dir(&mut actions, "\0"), libc::EINVAL);
            assert_eq!(rt::sys::actions_dir(&mut actions, "a\0"), libc::EINVAL);
            let rc = rt::sys::actions_dir(&mut actions, ".");
            assert!((rc == 0 || rc == libc::ENOSYS));
            Ok(())
        };
        let _ = rt::raw::sys::proc_sys::actions_destroy(&mut actions);
        end_1__
    });
}

// std/sys/process/linux_chdir_tests.blood
#[test]
#[cfg(test)]
fn std_os_enametoolong_and_etimedout_match_linux_fallback_values() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        assert_eq!(libc::ENAMETOOLONG, 36);
        assert_eq!(libc::ETIMEDOUT, 110);
        Ok(())
    });
}

// std/sys/process/linux_chdir_tests.blood
#[test]
#[cfg(test)]
fn fork_read_caller_path_preserves_raw_non_utf_8_path_bytes_in_isolated_child() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        {
            let pid = rt::raw::sys::tree_probe_sys::fork();
            assert!(pid >= 0);
            if pid == 0 {
                let _ = rt::raw::sys::tree_probe_sys::alarm(5);
                // Hand raw non-UTF-8 bytes straight to setenv(3) via the sibling std bridge; never read as UTF-8.
                // Hand raw non-UTF-8 bytes straight to setenv(3) via the sibling std bridge; never read as UTF-8.
                let want: &[u8] = &[
                    b'p', b'/', b'x', 0xFF, 0x80, b'y', b':', b'/', b'b', b'i', b'n',
                ];
                let raw_ok = rt::raw::sys::tree_probe_sys::setenv("PATH", &rt::os_word(want), 1)
                    == 0
                    && (match rt::fork_read_caller_path() {
                        Some(got) => rt::bytes::eq(&got, want),
                        None => false,
                    });
                let empty_ok = rt::raw::sys::tree_probe_sys::setenv("PATH", "", 1) == 0
                    && (match rt::fork_read_caller_path() {
                        Some(empty) => empty.is_empty(),
                        None => false,
                    });
                let code = if !raw_ok && !empty_ok {
                    43
                } else if !raw_ok {
                    41
                } else if !empty_ok {
                    42
                } else {
                    0
                };
                rt::raw::sys::proc_sys::_exit(code);
            }
            let (waited, status) = rt::wait_proc_child(pid)?;
            assert_eq!(waited, pid);
            assert_eq!((status & 127), 0);
            assert_eq!(((status >> 8) & 255), 0);
            Ok(())
        }
    });
}

// std/sys/process/linux_chdir_tests.blood
#[test]
#[cfg(test)]
fn linux_cwd_fallback_preserves_stream_file_when_descriptor_setup_hits_emfile() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        let fds_before = rt::io_test_fd_count()?;
        let root = rt::os::temp_dir("/tmp", "blood_fork_cwd_emfile")?;
        let end_1__ = 'defer_1: {
            let sentinel = "IMPORTANT_DATA_LONG";
            let pipe_out = rt::path::join(&root, "pipe.out");
            let null_out = rt::path::join(&root, "null.out");
            let null_pipe_out = rt::path::join(&root, "null_pipe.out");
            let lift_read_out = rt::path::join(&root, "lift_read.out");
            let lift_write_out = rt::path::join(&root, "lift_write.out");
            let empty_prog_out = rt::path::join(&root, "empty_prog.out");
            let ok_out = rt::path::join(&root, "ok.out");
            {
                let _layer_2 = rt::sys::SystemFs::provide();

                match rt::sys::write_text(&pipe_out, sentinel) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::write_text(&null_out, sentinel) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::write_text(&null_pipe_out, sentinel) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::write_text(&lift_read_out, sentinel) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::write_text(&lift_write_out, sentinel) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::write_text(&empty_prog_out, sentinel) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::write_text(&ok_out, sentinel) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }
            }
            let pid = rt::raw::sys::tree_probe_sys::fork();
            assert!(pid >= 0);
            if pid == 0 {
                let code = rt::linux_fork_emfile_child(
                    &root,
                    &pipe_out,
                    &null_out,
                    &null_pipe_out,
                    &lift_read_out,
                    &lift_write_out,
                );
                rt::raw::sys::proc_sys::_exit(code);
            }
            let (reaped, raw_status) = match rt::wait_proc_child(pid) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert_eq!(reaped, pid);
            assert_eq!(raw_status, 0);
            {
                let _layer_3 = rt::sys::SystemFs::provide();

                assert_eq!(
                    &*(match rt::sys::fs::read_text(&pipe_out) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    AsRef::<str>::as_ref(&sentinel)
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&null_out) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    AsRef::<str>::as_ref(&sentinel)
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&null_pipe_out) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    AsRef::<str>::as_ref(&sentinel)
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&lift_read_out) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    AsRef::<str>::as_ref(&sentinel)
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&lift_write_out) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    AsRef::<str>::as_ref(&sentinel)
                );
            }
            // Empty program name fails before truncating an existing Stream.File target.
            // Empty program name fails before truncating an existing Stream.File target.
            {
                let mut empty_cmd = rt::sys::command("");
                rt::sys::in_dir(&mut empty_cmd, &root);
                empty_cmd.stdout = Stream::File {
                    path: empty_prog_out.clone(),
                    append: false,
                };
                empty_cmd.stderr = Stream::Null;
                let mut empty_child = rt::fresh_test_child();
                let empty_missing = match 'try_4: {
                    match rt::spawn_child_with_mode(
                        &mut empty_child,
                        &empty_cmd,
                        SpawnStdin::Null,
                        SpawnGroup::None,
                        SpawnCwdMode::LinuxFork,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => kind == IoKind::NotFound,
                };
                let _ = rt::abandon(&mut empty_child);
                assert!(empty_missing);
            }
            {
                let _layer_5 = rt::sys::SystemFs::provide();

                assert_eq!(
                    &*(match rt::sys::fs::read_text(&empty_prog_out) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    AsRef::<str>::as_ref(&sentinel)
                );
            }
            // Normal fallback success still truncates a longer existing file and leaks no descriptors.
            // Normal fallback success still truncates a longer existing file and leaks no descriptors.
            {
                let mut ok_cmd = rt::sys::command("/bin/sh");
                rt::sys::in_dir(&mut ok_cmd, &root);
                rt::sys::arg(&mut ok_cmd, "-c");
                rt::sys::arg(&mut ok_cmd, "printf 'hi'");
                ok_cmd.stdout = Stream::File {
                    path: ok_out.clone(),
                    append: false,
                };
                ok_cmd.stderr = Stream::Null;
                let mut ok_child = rt::fresh_test_child();
                match rt::spawn_child_with_mode(
                    &mut ok_child,
                    &ok_cmd,
                    SpawnStdin::Null,
                    SpawnGroup::None,
                    SpawnCwdMode::LinuxFork,
                ) {
                    Ok(()) => {}
                    Err(IoError { kind, path }) => {
                        let _ = rt::abandon(&mut ok_child);
                        break 'defer_1 Err(rt::sys::io(kind, &path).into());
                    }
                };
                let spawned_pid = match ok_child.phase {
                    ChildPhase::Spawned(p) => p.value,
                    ChildPhase::Built | ChildPhase::Reaped { .. } => -1,
                };
                assert!(spawned_pid > 0);
                let (ok_reaped, ok_status) = match rt::wait_proc_child(spawned_pid) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(ok_reaped, spawned_pid);
                assert_eq!(ok_status, 0);
            }
            {
                let _layer_6 = rt::sys::SystemFs::provide();

                assert_eq!(
                    &*(match rt::sys::fs::read_text(&ok_out) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "hi"
                );
            }
            assert_eq!(
                match rt::io_test_fd_count() {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                fds_before
            );
            Ok(())
        };
        rt::cleanup_dir_quiet(&root);
        end_1__
    });
}
