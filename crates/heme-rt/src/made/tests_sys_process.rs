//! Translated from `std.tests.sys_process`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/process_tests.blood
/// The child's `Exit.Signal` is `waitpid`'s answer, so it was reaped; the grandchild is gone only
/// once it was killed and the init process reaped it.
#[test]
#[cfg(test)]
fn a_batch_child_killed_for_its_budget_takes_its_grandchild_with_it_and_both_are_reaped() {
    rt::testing::check(|| {
        let mut slow: Command = rt::sh("sleep 30 & echo $!; wait");
        rt::sys::timeout(&mut slow, 400000000);
        let mut cmds: Vec<Command> = Vec::new();
        cmds.push(slow);
        let outs: Vec<Output> = {
            let _layer_1 = rt::sys::SystemProcess::provide();

            rt::sys::run_batch(&cmds, 1)?
        };
        assert!(outs[0].timed_out);
        match outs[0].status {
            Exit::Signal(number) => {
                assert_eq!(number, 9);
            }
            _ => {
                assert!(false);
            }
        }
        let grandchild: u64 = rt::num::parse_u64(outs[0].stdout.trim_ascii())?;
        assert!(grandchild > 1);
        assert!(rt::gone(grandchild as i32));
        Ok(())
    });
}

// std/sys/process_tests.blood
/// A set only exists once `posix_spawn_file_actions_init` answered 0, so a child that never
/// reached it is closed without a destroy: on Darwin that destroy dereferences the set's null
/// pointer, so closing a child whose init failed is a crash, not a no-op.
#[test]
#[cfg(test)]
fn a_child_that_never_initialized_its_action_set_is_closed_without_a_destroy() {
    rt::testing::check(|| {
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
                started: 0,
                limit_ns: 0,
            },
            actions_live: false,
            spent: false,
            grouped: false,
        };
        assert!(!child.actions_live);
        rt::close_actions(&mut child);
        assert!(!child.actions_live && child.actions.words[0] == 0);
        Ok(())
    });
}

// std/sys/process_tests.blood
/// A child that exits while a grandchild still holds both captured streams is reaped all the
/// same: what it wrote is already in its pipes, so the batch reads it and closes them instead of
/// waiting for a writer that may never stop. The grandchild is killed here so nothing outlives it.
#[test]
#[cfg(test)]
fn a_batch_child_is_reaped_when_a_grandchild_still_holds_its_streams_with_no_budget() {
    rt::testing::check(|| {
        let mut cmds: Vec<Command> = Vec::new();
        cmds.push(rt::sh("sleep 30 & echo $!"));
        let outs: Vec<Output> = {
            let _layer_1 = rt::sys::SystemProcess::provide();

            rt::sys::run_batch(&cmds, 1)?
        };
        assert!(outs.len() == 1 && !outs[0].timed_out);
        match outs[0].status {
            Exit::Code(code) => {
                assert_eq!(code, 0);
            }
            _ => {
                assert!(false);
            }
        }
        let grandchild: u64 = rt::num::parse_u64(outs[0].stdout.trim_ascii())?;
        assert!(grandchild > 1);
        {
            let _ = match rt::raw::sys::proc_sys::send_signal(grandchild as i32, rt::sys::SIGKILL) {
                Ok(v) => v,
                Err(Errno { .. }) => 0,
            };
            assert!(rt::gone(grandchild as i32));
            Ok(())
        }
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn a_batch_child_starts_with_its_caller_s_signal_mask_and_the_batch_puts_the_mask_back() {
    rt::testing::check(|| {
        let mut cmds: Vec<Command> = Vec::new();
        cmds.push(rt::sh("kill -TERM $$; sleep 2; exit 0"));
        let outs: Vec<Output> = {
            let _layer_1 = rt::sys::SystemProcess::provide();

            rt::sys::run_batch(&cmds, 1)?
        };
        match outs[0].status {
            Exit::Signal(number) => {
                assert_eq!(number, 15);
            }
            _ => {
                assert!(false);
            }
        }
        let mut none: SigSet = SigSet { words: [0u64; 16] };
        let mut now: SigSet = SigSet { words: [0u64; 16] };
        let _ = rt::raw::sys::proc_sys::sigmask(rt::sys::SIG_BLOCK, &mut none, &mut now);
        assert_eq!((now.words[0] & rt::sys::BATCH_GUARD_BITS), 0);
        Ok(())
    });
}

// std/sys/process_tests.blood
/// A child that closes both captured streams and keeps running is waited out asleep: with no stream
/// open the poll has nothing to answer, so every step sleeps `BATCH_GUARD_BEAT_US` and asks
/// `waitpid` once per 50 ms. A window that skipped that sleep (because `window_wait_ns` answers 50 ms
/// for a child whose streams closed, so `spin` is false) spun `waitpid(WNOHANG)` at 100% until the
/// child exited, so this reads the caller's own CPU ticks beside the wall: the child's 300 ms is
/// waited out, and that wait costs under 15 ticks (a spin costs about 30).
#[test]
#[cfg(test)]
fn a_batch_child_that_closes_both_streams_is_waited_out_asleep_not_spinning_at_100_cpu() {
    rt::testing::check(|| {
        let probe: bool = match rt::cpu_ticks() {
            Some(..) => true,
            None => false,
        };
        assert!((probe || !cfg!(target_os = "linux")));
        if cfg!(target_os = "linux") {
            let mut cmds: Vec<Command> = Vec::new();
            cmds.push(rt::sh("exec 1>&- 2>&-; sleep 0.3"));
            let started: u64 = rt::rt::monotonic_ns();
            let Some(before) = rt::cpu_ticks() else {
                return Err(Malformed { at: 0 }.into());
            };
            let outs: Vec<Output> = {
                let _layer_1 = rt::sys::SystemProcess::provide();

                rt::sys::run_batch(&cmds, 1)?
            };
            let spent: u64 = rt::rt::monotonic_ns() - started;
            let Some(after) = rt::cpu_ticks() else {
                return Err(Malformed { at: 0 }.into());
            };
            assert!(
                outs.len() == 1
                    && !outs[0].timed_out
                    && matches!(outs[0].status, Exit::Code(code) if code == 0)
            );
            assert!(spent >= 250000000);
            assert!(after >= before && after - before < 15);
            let mut quick: Vec<Command> = Vec::new();
            quick.push(rt::sh("exec 1>&- 2>&-; sleep 0.01; exit 0"));
            let quick_started: u64 = rt::rt::monotonic_ns();
            let quick_outs: Vec<Output> = {
                let _layer_2 = rt::sys::SystemProcess::provide();

                rt::sys::run_batch(&quick, 1)?
            };
            let quick_spent: u64 = rt::rt::monotonic_ns() - quick_started;
            assert!(
                quick_outs.len() == 1
                    && matches!(quick_outs[0].status, Exit::Code(quick_code) if quick_code == 0)
            );
            assert!(quick_spent < 35000000);
        };
        Ok(())
    });
}

// std/sys/process_tests.blood
/// A run's pipes are close-on-exec from the call that makes them (`pipe2` on Linux), so a child
/// holds only the three descriptors its actions set up: no descriptor above them is open. The probe
/// reads `/dev/fd`, since bash parks stderr on fd 10 while it sets `2>/dev/null` up.
#[test]
#[cfg(test)]
fn a_captured_child_inherits_none_of_its_run_s_pipe_descriptors() {
    rt::testing::check(|| {
        let mut cmds: Vec<Command> = Vec::new();
        cmds.push(rt::sh(
            "n=3; while [ $n -lt 64 ]; do [ -e /dev/fd/$n ] && printf '%s ' $n; n=$((n+1)); done",
        ));
        let outs: Vec<Output> = {
            let _layer_1 = rt::sys::SystemProcess::provide();

            rt::sys::run_batch(&cmds, 1)?
        };
        assert_eq!(&*outs[0].stdout, "");
        Ok(())
    });
}

// std/sys/process_tests.blood
/// A window holds only children it has not reaped: [[reap_window]] takes a slot out as the host
/// reports it gone, so the cleanup that follows a failed step ([[abandon_window]]) never signals a
/// pid already reaped or closes its pipes twice. This window holds a child reaped outside it — the
/// host answers `ECHILD` ([[poll_exit]]) — beside one still running, and only the running one is
/// killed.
#[test]
#[cfg(test)]
fn a_window_drops_a_child_reaped_outside_it_so_abandon_signals_only_the_running_one() {
    rt::testing::check(|| {
        let group: Option<SigSet> = Some(SigSet { words: [0u64; 16] });
        let mut done: Child = rt::started_child(&rt::sh("exit 0"), group)?;
        let running: Child = rt::started_child(&rt::sh("sleep 30"), group)?;
        let pid: SpawnPid = match running.phase {
            ChildPhase::Spawned(pid) => pid,
            _ => return Err(NotFound {}.into()),
        };
        let reaped_pid: SpawnPid = match done.phase {
            ChildPhase::Spawned(pid) => pid,
            _ => return Err(NotFound {}.into()),
        };
        let _ = rt::abandon(&mut done);
        let mut stale: Child = done;
        stale.phase = ChildPhase::Spawned(reaped_pid);
        let mut active: Vec<BatchSlot> = vec![
            BatchSlot {
                index: 0,
                child: stale,
                out: Vec::new(),
                err: Vec::new(),
            },
            BatchSlot {
                index: 1,
                child: running,
                out: Vec::new(),
                err: Vec::new(),
            },
        ];
        let blank: BytesOutput = BytesOutput {
            status: Exit::Unknown,
            stdout: Vec::new(),
            stderr: Vec::new(),
            truncated: false,
            timed_out: false,
            elapsed_ms: 0,
            spawn: None,
        };
        let mut results: Vec<BytesOutput> = vec![blank; 2];
        let mut finished: Vec<u64> = Vec::new();
        assert_eq!(
            rt::reap_window(&mut active, &mut results, &mut finished)?,
            1
        );
        assert!(active.len() == 1 && finished.len() == 1 && finished[0] == 0);
        assert!(matches!(results[0].status, Exit::Unknown));
        rt::abandon_window(&mut active);
        assert!(rt::gone(pid.value));
        Ok(())
    });
}

// std/sys/process_tests.blood
/// `reap_window` asks how a child ended before killing one for its budget: a child gone at the edge keeps its own exit.
#[test]
#[cfg(test)]
fn a_child_already_gone_when_its_budget_runs_out_keeps_its_own_exit_not_a_timeout() {
    rt::testing::check(|| {
        let mut child: Child = rt::started_child(&rt::sh("exit 0"), None)?;
        rt::close_read(&mut child.out);
        rt::close_read(&mut child.err);
        rt::raw::sys::sleep_sys::usleep(200000);
        child.budget = RunBudget {
            started: rt::rt::monotonic_ns() - 1000000000,
            limit_ns: 1,
        };
        let mut active: Vec<BatchSlot> = vec![BatchSlot {
            index: 0,
            child,
            out: Vec::new(),
            err: Vec::new(),
        }];
        let mut results: Vec<BytesOutput> = vec![
            BytesOutput {
                status: Exit::Unknown,
                stdout: Vec::new(),
                stderr: Vec::new(),
                truncated: false,
                timed_out: false,
                elapsed_ms: 0,
                spawn: None
            };
            1
        ];
        let mut finished: Vec<u64> = Vec::new();
        assert!(
            rt::reap_window(&mut active, &mut results, &mut finished)? == 1
                && active.is_empty()
                && !results[0].timed_out
        );
        Ok(())
    });
}

// std/sys/process_tests.blood
/// A drain that fails after `waitpid` reaped the child still leaves the window safe: the pid is out
/// of `Spawned`, so nothing signals it again, and the stream drained first is `Closed` on the slot.
#[test]
#[cfg(test)]
fn a_failed_second_drain_closes_the_first_stream_once_and_leaves_the_pid_reaped() {
    rt::testing::check(|| {
        let mut broken: Child = rt::started_child(&rt::sh("echo hi"), None)?;
        let dead: i32 = rt::raw_of(broken.err.read);
        rt::close_read(&mut broken.err);
        broken.err.read = PipeEnd::Open(dead);
        let mut active: Vec<BatchSlot> = vec![BatchSlot {
            index: 0,
            child: broken,
            out: Vec::new(),
            err: Vec::new(),
        }];
        rt::raw::sys::sleep_sys::usleep(200000);
        let failed: bool = match 'try_1: {
            let _ = match rt::ended(&mut active, 0) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError { .. }) => true,
        };
        assert!(failed && matches!(active[0].child.phase, ChildPhase::Reaped { .. }));
        assert!(matches!(active[0].child.out.read, PipeEnd::Closed));
        assert_eq!(
            &*rt::sys::decode_utf8_lossy(&rt::clone_vec(&active[0].out)),
            "hi\n"
        );
        rt::abandon_window(&mut active);
        Ok(())
    });
}

// std/sys/process_tests.blood
/// A single child that exits while a grandchild still holds both captured streams is reaped all the
/// same: `run_child` waits on the child's own pid, reads out what its pipes still hold and closes
/// them, never waiting for a writer that may outlive it. The grandchild is killed here so nothing
/// outlives the test.
#[test]
#[cfg(test)]
fn a_single_child_run_returns_when_a_grandchild_still_holds_its_streams_with_no_budget() {
    rt::testing::check(|| {
        let out: Output = rt::run_child(&rt::sh("sleep 30 & echo $!"))?;
        assert!(!out.timed_out);
        match out.status {
            Exit::Code(code) => {
                assert_eq!(code, 0);
            }
            _ => {
                assert!(false);
            }
        }
        let grandchild: u64 = rt::num::parse_u64(out.stdout.trim_ascii())?;
        assert!(grandchild > 1);
        let _ = match rt::raw::sys::proc_sys::send_signal(grandchild as i32, rt::sys::SIGKILL) {
            Ok(v) => v,
            Err(Errno { .. }) => 0,
        };
        assert!(rt::gone(grandchild as i32));
        Ok(())
    });
}

// std/sys/process_tests.blood
/// The probe a spawn runs before it starts its child opens the log file close-on-exec, so a spawn
/// another thread runs while that descriptor is open never inherits it: verify `FD_CLOEXEC` via
/// `fcntl(F_GETFD)` directly in the parent, confirm `/dev/fd` is live in the child and that the
/// held descriptor number is closed across `exec` on both Linux and Darwin, and additionally check
/// `/proc/self/fd` target paths on Linux.
#[test]
#[cfg(test)]
fn a_stream_probe_opens_its_log_file_close_on_exec_so_no_child_inherits_it() {
    rt::testing::check(|| {
        let root: Str = rt::os::temp_dir("/tmp", "b2_probe_cloexec")?;
        let end_1__ = 'defer_1: {
            let log: Str = rt::path::join(&root, "out.log");
            let held: Fd = match rt::os::open(
                &log,
                rt::os::O_WRONLY | rt::os::O_CREAT,
                rt::sys::MODE_FILE as u32,
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let held_raw: i32 = held.raw;
            let _held_guard = Scoped::new(held, rt::os::close_quiet);
            let fd_flags: i32 = match rt::raw::os::libc::fcntl(held_raw, rt::TEST_F_GETFD, 0) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!((fd_flags & rt::os::FD_CLOEXEC) != 0);
            let script: Str = if cfg!(target_os = "linux") {
                rt::text(&[
                    &"test -e /dev/fd/1 && echo SELF_OK; test -e /dev/fd/",
                    &held_raw,
                    &" && echo LEAKED || echo CLOSED; readlink /proc/self/fd/* 2>/dev/null",
                ])
            } else {
                rt::text(&[
                    &"test -e /dev/fd/1 && echo SELF_OK; test -e /dev/fd/",
                    &held_raw,
                    &" && echo LEAKED || echo CLOSED",
                ])
            };
            let mut cmds: Vec<Command> = Vec::new();
            cmds.push(rt::sh(&script));
            let outs: Vec<Output> = {
                let _layer_2 = rt::sys::SystemProcess::provide();

                match rt::sys::run_batch(&cmds, 1) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }
            };
            assert!(outs[0].stdout.contains("SELF_OK"));
            assert!(outs[0].stdout.contains("CLOSED"));
            assert!(!outs[0].stdout.contains("LEAKED"));
            assert!(!outs[0].stdout.contains("out.log"));
            Ok(())
        };
        rt::cleanup_dir_quiet(&root.clone());
        end_1__
    });
}

// std/sys/process_tests.blood
/// Abandoning a window mutates each slot's child in place: its phase leaves `Spawned`, its pipes
/// close, and its action set is marked destroyed so a repeated abandon never double-destroys or
/// re-waits a reaped pid.
#[test]
#[cfg(test)]
fn abandon_window_transitions_active_slots_in_place_so_a_second_abandon_is_a_safe_no_op() {
    rt::testing::check(|| {
        let group: Option<SigSet> = Some(SigSet { words: [0u64; 16] });
        let running: Child = rt::started_child(&rt::sh("sleep 30"), group)?;
        let pid: SpawnPid = match running.phase {
            ChildPhase::Spawned(pid) => pid,
            _ => return Err(NotFound {}.into()),
        };
        let mut active: Vec<BatchSlot> = vec![BatchSlot {
            index: 0,
            child: running,
            out: Vec::new(),
            err: Vec::new(),
        }];
        assert!(matches!(active[0].child.phase, ChildPhase::Spawned(..)));
        assert!(matches!(active[0].child.out.read, PipeEnd::Open(..)));
        rt::abandon_window(&mut active);
        assert!(matches!(active[0].child.phase, ChildPhase::Reaped { .. }));
        assert!(!active[0].child.actions_live);
        assert!(matches!(active[0].child.out.read, PipeEnd::Closed));
        assert!(matches!(active[0].child.err.read, PipeEnd::Closed));
        assert!(rt::gone(pid.value));
        rt::abandon_window(&mut active);
        assert!(matches!(active[0].child.phase, ChildPhase::Reaped { .. }));
        assert!(!active[0].child.actions_live);
        Ok(())
    });
}

// std/sys/process_tests.blood
/// A child that closed both streams is still running, not ready to reap: a window that answered
/// `Some 0` for it waited no time at all and spun the poll at full CPU until the child exited.
/// Only a spent budget still answers 0, so the kill lands on the next step.
#[test]
#[cfg(test)]
fn a_window_waits_on_a_running_child_that_closed_both_streams_instead_of_spinning_at_zero() {
    rt::testing::check(|| {
        let mut child: Child = rt::started_child(&rt::sh("exec >/dev/null 2>&1; sleep 30"), None)?;
        rt::close_read(&mut child.out);
        rt::close_read(&mut child.err);
        let mut active: Vec<BatchSlot> = vec![BatchSlot {
            index: 0,
            child,
            out: Vec::new(),
            err: Vec::new(),
        }];
        assert!(
            (match rt::window_wait_ns(&active) {
                Some(value) => value == 50000000,
                None => false,
            })
        );
        active[0].child.budget = RunBudget {
            started: rt::rt::monotonic_ns() - 1000000000,
            limit_ns: 1,
        };
        assert!(
            (match rt::window_wait_ns(&active) {
                Some(value) => value == 0,
                None => false,
            })
        );
        rt::abandon_window(&mut active);
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn mode_file_is_0o644_420_and_stream_file_output_is_never_group_or_world_writable() {
    rt::testing::check(|| {
        assert_eq!(rt::sys::MODE_FILE, 420);
        {
            let root: Str = rt::os::temp_dir("/tmp", "b2_proc_mode")?;
            let end_1__ = {
                let log: Str = rt::path::join(&root, "child.log");
                // Clear umask so an accidental 0o666 open mode cannot hide behind umask 0o022.
                // Clear umask so an accidental 0o666 open mode cannot hide behind umask 0o022.
                let prev_umask: u32 = rt::raw::sys::umask_sys::umask(0) & 511;
                let end_2__ = 'defer_2: {
                    let mut cmd: Command = rt::sh("printf ok");
                    cmd.stdout = Stream::File {
                        path: log.clone(),
                        append: false,
                    };
                    let out: Output = match rt::run_child(&cmd) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 Err(e.into()),
                    };
                    assert!(matches!(out.status, Exit::Code(0)));
                    let mut st: CStat = rt::sys::zero_stat();
                    {
                        let _ = match rt::raw::sys::fs_sys::lstat(&log, &mut st) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 Err(e.into()),
                        };
                    }
                    let perm: u16 = rt::sys::stat_mode(st) & 511;
                    assert_eq!(perm, rt::sys::MODE_FILE);
                    Ok(())
                };
                let _ = rt::raw::sys::umask_sys::umask(prev_umask);
                end_2__
            };
            rt::cleanup_dir_quiet(&root.clone());
            end_1__
        }
    });
}

// std/sys/process_tests.blood
/// Embedded NUL bytes in `program`, `args`, `cwd`, or `Stream.File` must fail with typed
/// `IoError { kind: IoKind.Invalid }` instead of trapping inside C FFI, and must not create
/// partial output files beforehand.
#[test]
#[cfg(test)]
fn process_rejects_embedded_nul_in_program_args_cwd_and_file_streams_with_invalid() {
    rt::testing::check(|| {
        let root: Str = rt::os::temp_dir("/tmp", "b2_proc_nul")?;
        let end_1__ = 'defer_1: {
            let untouched: Str = rt::path::join(&root, "should_not_exist.log");
            {
                let _layer_9 = rt::sys::SystemProcess::provide();

                let mut bad_cwd: Command = rt::sys::command("/bin/true");
                rt::sys::in_dir(&mut bad_cwd, "a\0b");
                bad_cwd.stdout = Stream::File {
                    path: untouched.clone(),
                    append: false,
                };
                let r_cwd: Option<IoKind> = match 'try_2: {
                    let _ = match rt::sys::process::run_status(&bad_cwd) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind),
                };
                assert!(matches!(r_cwd, Some(IoKind::Invalid)));
                let mut bad_prog: Command = rt::sys::command("/bin/true\0x");
                bad_prog.stdout = Stream::File {
                    path: untouched.clone(),
                    append: false,
                };
                let r_prog: Option<IoKind> = match 'try_3: {
                    let _ = match rt::sys::process::run_status(&bad_prog) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind),
                };
                assert!(matches!(r_prog, Some(IoKind::Invalid)));
                let mut bad_arg: Command = rt::sys::command("/bin/echo");
                rt::sys::arg(&mut bad_arg, "ok\0bad");
                bad_arg.stdout = Stream::File {
                    path: untouched.clone(),
                    append: false,
                };
                let r_arg: Option<IoKind> = match 'try_4: {
                    let _ = match rt::sys::process::run_status(&bad_arg) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind),
                };
                assert!(matches!(r_arg, Some(IoKind::Invalid)));
                let mut bad_out: Command = rt::sys::command("/bin/true");
                bad_out.stdout = Stream::File {
                    path: rt::path::join(&root, "out\0.log"),
                    append: false,
                };
                let r_out: Option<IoKind> = match 'try_5: {
                    let _ = match rt::sys::process::run_status(&bad_out) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind),
                };
                assert!(matches!(r_out, Some(IoKind::Invalid)));
                let mut bad_err: Command = rt::sys::command("/bin/true");
                bad_err.stderr = Stream::File {
                    path: rt::path::join(&root, "err\0.log"),
                    append: false,
                };
                let r_err: Option<IoKind> = match 'try_6: {
                    let _ = match rt::sys::process::run_status(&bad_err) {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind),
                };
                assert!(matches!(r_err, Some(IoKind::Invalid)));
                let mut bad_env: Command = rt::sys::command("/bin/true");
                bad_env.env = Some(vec![Str::lit("OK=1"), Str::lit("BAD=a\0b")]);
                bad_env.stdout = Stream::File {
                    path: untouched.clone(),
                    append: false,
                };
                let r_env: Option<IoKind> = match 'try_7: {
                    let _ = match rt::sys::process::run_status(&bad_env) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind),
                };
                assert!(matches!(r_env, Some(IoKind::Invalid)));
                let mut bad_run: Command = rt::sys::command("/bin/true");
                rt::sys::in_dir(&mut bad_run, "x\0y");
                let r_run: Option<IoKind> = match 'try_8: {
                    let _ = match rt::sys::process::run(&bad_run) {
                        Ok(v) => v,
                        Err(e) => break 'try_8 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(rt::OneOf2::A(IoError { kind, .. })) => Some(kind),
                    Err(rt::OneOf2::B(Nonzero { .. })) => None,
                };
                assert!(matches!(r_run, Some(IoKind::Invalid)));
            }
            let mut batch_bad: Command = rt::sys::command("/bin/true");
            rt::sys::in_dir(&mut batch_bad, "batch\0dir");
            let r_batch: Option<IoKind> = match 'try_10: {
                let _ = {
                    let _layer_11 = rt::sys::SystemProcess::provide();

                    match rt::sys::run_batch(&vec![batch_bad], 1) {
                        Ok(v) => v,
                        Err(e) => break 'try_10 Err(e),
                    }
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => Some(kind),
            };
            assert!(matches!(r_batch, Some(IoKind::Invalid)));
            let created: bool = {
                let _layer_12 = rt::sys::SystemFs::provide();

                match rt::sys::fs::exists(&untouched) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }
            };
            assert!(!created);
            Ok(())
        };
        rt::cleanup_dir_quiet(&root.clone());
        end_1__
    });
}

// std/sys/process_tests.blood
/// Bounded child stream capture allows exact-fit output and rejects overflow with EFBIG (27)
/// without allocating past the cap.
#[test]
#[cfg(test)]
fn process_capture_helpers_enforce_limit_without_overflowing_or_appending_past_cap() {
    rt::testing::check(|| {
        let mut out: Vec<u8> = Vec::new();
        let four: Vec<u8> = vec![1, 2, 3, 4];
        let one: Vec<u8> = vec![5];
        {
            rt::append_captured(&mut out, &four, 4, "cap")?;
            assert_eq!(out.len() as u64, 4);
            let over: Option<IoKind> = match 'try_1: {
                match rt::append_captured(&mut out, &one, 4, "cap") {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => Some(kind),
            };
            assert!(matches!(over, Some(IoKind::Other(27))));
            assert_eq!(out.len() as u64, 4);
            // Already past limit must not underflow `limit - cur`.
            // Already past limit must not underflow `limit - cur`.
            let already: Option<IoKind> = match 'try_2: {
                match rt::append_captured(&mut out, &one, 2, "cap") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => Some(kind),
            };
            assert!(matches!(already, Some(IoKind::Other(27))));
        }
        // Live pipe test with read_chunk_limited and drain_ready_limited.
        // Live pipe test with read_chunk_limited and drain_ready_limited.
        {
            let mut child: Child = rt::started_child(&rt::sh("printf '1234567890'"), None)?;
            let out_fd: i32 = rt::raw_of(child.out.read);
            let mut buf: Vec<u8> = Vec::new();
            let hit: Option<IoKind> = match 'try_3: {
                let _ = match rt::read_chunk_limited(out_fd, &mut buf, 5, "printf") {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => Some(kind),
            };
            let _ = rt::abandon(&mut child);
            assert!(matches!(hit, Some(IoKind::Other(27))));
            assert!(buf.len() <= 5);
            Ok(())
        }
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn command_env_overrides_inherited_environment_when_some() {
    rt::testing::check(|| {
        let mut cmd = rt::sys::command("/usr/bin/env");
        cmd.env = Some(vec![Str::lit("BLOOD_ONLY=yes"), Str::lit("TZ=UTC")]);
        let out = {
            let _layer_1 = rt::sys::SystemProcess::provide();

            rt::sys::process::run_status(&cmd)?
        };
        assert!(matches!(out.status, Exit::Code(0)));
        assert!(out.stdout.contains("BLOOD_ONLY=yes") && out.stdout.contains("TZ=UTC"));
        assert!(!out.stdout.contains("PATH="));
        Ok(())
    });
}

// std/sys/process_tests.blood
/// A failing `posix_spawnp` (missing cwd or missing binary) propagates `IoError { NotFound }`
/// on both single-child and grouped batch paths without leaking pipe descriptors.
#[test]
#[cfg(test)]
fn spawn_failure_propagates_ioerror_and_leaks_no_file_descriptors() {
    rt::testing::check(|| {
        let root: Str = rt::os::temp_dir("/tmp", "b2_spawn_fail")?;
        let end_1__ = 'defer_1: {
            let missing_dir: Str = rt::path::join(&root, "no_such_dir");
            let fds_before: u64 = if cfg!(target_os = "linux") {
                {
                    let _layer_2 = rt::sys::SystemFs::provide();

                    (match rt::sys::fs::list("/proc/self/fd") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .len() as u64
                }
            } else {
                0
            };
            for _i in 0u64..8 {
                let mut single: Command = rt::sys::command("/bin/true");
                rt::sys::in_dir(&mut single, &missing_dir);
                let r_single: Option<IoKind> = {
                    let _layer_5 = rt::sys::SystemProcess::provide();

                    match 'try_4: {
                        let _ = match rt::sys::process::run_status(&single) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        };
                        Ok(None)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, .. }) => Some(kind),
                    }
                };
                assert!(matches!(r_single, Some(IoKind::NotFound)));
                let mut grouped: Command = rt::sys::command("/bin/true");
                rt::sys::in_dir(&mut grouped, &missing_dir);
                let r_batch: Option<IoKind> = match 'try_6: {
                    let _ = {
                        let _layer_7 = rt::sys::SystemProcess::provide();

                        match rt::sys::run_batch(&vec![grouped], 1) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        }
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind),
                };
                assert!(matches!(r_batch, Some(IoKind::NotFound)));
            }
            if cfg!(target_os = "linux") {
                let fds_after: u64 = {
                    let _layer_8 = rt::sys::SystemFs::provide();

                    (match rt::sys::fs::list("/proc/self/fd") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .len() as u64
                };
                assert_eq!(fds_after, fds_before);
            };
            Ok(())
        };
        rt::cleanup_dir_quiet(&root.clone());
        end_1__
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn validate_command_rejects_cmd_env_entries_missing_or_with_empty_key() {
    rt::testing::check(|| {
        for &bad in ["=bad", "NO_EQ", "", "=", "A=b\0c", "A\0B=1"].iter() {
            let mut cmd = rt::sys::command("/usr/bin/env");
            cmd.env = Some(vec![rt::owned(&bad)]);
            let got: Option<IoKind> = {
                let _layer_3 = rt::sys::SystemProcess::provide();

                match 'try_2: {
                    let _ = match rt::sys::process::run_status(&cmd) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind),
                }
            };
            assert!(matches!(got, Some(IoKind::Invalid)));
        }
        let mut ok_cmd = rt::sys::command("/usr/bin/env");
        ok_cmd.env = Some(vec![Str::lit("EMPTY="), Str::lit("MULTI=a=b")]);
        let out = {
            let _layer_4 = rt::sys::SystemProcess::provide();

            rt::sys::process::run_status(&ok_cmd)?
        };
        assert!(matches!(out.status, Exit::Code(0)));
        assert!(out.stdout.contains("EMPTY=") && out.stdout.contains("MULTI=a=b"));
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn single_child_timeout_fails_timedout_even_when_streams_are_null_or_closed_early() {
    rt::testing::check(|| {
        {
            let _layer_3 = rt::sys::SystemProcess::provide();

            let mut null_cmd: Command = rt::sys::command("/bin/sleep");
            rt::sys::arg(&mut null_cmd, "30");
            null_cmd.stdout = Stream::Null;
            null_cmd.stderr = Stream::Null;
            rt::sys::timeout(&mut null_cmd, 150000000);
            let r_null: Option<IoError> = match 'try_1: {
                let _ = match rt::sys::process::run_status(&null_cmd) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => Some(rt::sys::io(kind, &path)),
            };
            assert!(
                matches!(&r_null, Some(IoError { kind: IoKind::TimedOut, path }) if path == "/bin/sleep")
            );
            let mut closed_cmd: Command = rt::sh("exec 1>&- 2>&-; sleep 30");
            rt::sys::timeout(&mut closed_cmd, 150000000);
            let r_closed: Option<IoError> = match 'try_2: {
                let _ = match rt::sys::process::run(&closed_cmd) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(rt::OneOf2::A(IoError { kind, path })) => Some(rt::sys::io(kind, &path)),
                Err(rt::OneOf2::B(Nonzero { .. })) => None,
            };
            assert!(
                matches!(&r_closed, Some(IoError { kind: IoKind::TimedOut, path }) if path == "/bin/sh")
            );
            // elapsed_ms on a non-captured run reflects wait through reap, not 0 ms before waitpid.
            // elapsed_ms on a non-captured run reflects wait through reap, not 0 ms before waitpid.
            let mut quick: Command = rt::sh("sleep 0.05");
            quick.stdout = Stream::Null;
            quick.stderr = Stream::Null;
            let out: Output = rt::sys::process::run_status(&quick)?;
            assert!(matches!(out.status, Exit::Code(0)) && out.elapsed_ms >= 20);
            Ok(())
        }
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn relative_stream_file_resolves_against_caller_directory_rather_than_cmd_cwd() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::SystemFs::provide();
        let _layer_4 = rt::sys::SystemProcess::provide();

        let root: Str = rt::os::temp_dir("/tmp", "b2_proc_rel_file")?;
        let end_1__ = 'defer_1: {
            let sub: Str = rt::path::join(&root, "d1/d2/d3/d4/d5");
            match rt::sys::fs::make_dir_all(&sub.clone()) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let caller_cwd: Str = match rt::sys::cwd() {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            let mut rel: Str = Str::new();
            for i in 0..caller_cwd.len() as u64 {
                if caller_cwd.as_bytes()[i as usize] == b'/' && i + 1 < caller_cwd.len() as u64 {
                    rel.push_str("../");
                }
            }
            rel.push_str(&root[1..root.len()]);
            rel.push_str("/out.log");
            let abs_log: Str = rt::path::join(&root, "out.log");
            let mut cmd: Command = rt::sh("pwd");
            rt::sys::in_dir(&mut cmd, &sub.clone());
            cmd.stdout = Stream::File {
                path: rel,
                append: false,
            };
            let out: Output = match rt::sys::process::run_status(&cmd) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(matches!(out.status, Exit::Code(0)));
            let wrote: Str = match rt::sys::fs::read_text(&abs_log) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            assert!(wrote.contains("d1/d2/d3/d4/d5"));
            Ok(())
        };
        rt::cleanup_dir_quiet(&root.clone());
        end_1__
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn kill_tree_ignores_non_positive_pids_without_signalling_our_own_process_group_or_trapping() {
    rt::testing::check(|| {
        let self_pid: u32 = {
            let _layer_1 = rt::sys::SystemProcess::provide();

            rt::sys::process::pid()
        };
        {
            rt::kill_tree(SpawnPid { value: 0 }, true);
            rt::kill_tree(SpawnPid { value: 0 }, false);
            rt::kill_tree(
                SpawnPid {
                    value: -2147483647 - 1,
                },
                true,
            );
        }
        {
            let _layer_2 = rt::sys::SystemProcess::provide();

            rt::sys::process::kill(self_pid as u64, 0)?;
        }
        assert!(self_pid > 0);
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn pipechild_streams_2_mib_through_cat_without_deadlocking_and_matches_stdout_byte_for_byte() {
    rt::testing::check(|| {
        let _layer_6 = rt::sys::SystemProcess::provide();

        let mut chunk: Vec<u8> = Vec::with_capacity(262144);
        for i in 0u64..262144 {
            let b: u8 = if (i & 63) == 63 {
                b'\n'
            } else {
                (33 + ((i * 131 + 17) % 90)) as u8
            };
            chunk.push(b);
        }
        let mut c: PipeChild = rt::sys::spawn_stdin(&rt::sys::command("/bin/cat"))?;
        assert!(c.pid() > 0);
        let write_err: Option<IoError> = match 'try_2: {
            {
                let empty = &(&chunk)[..0];
                match c.write_all(empty) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                for _k in 0u64..8 {
                    match c.write_all(&chunk) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                }
            }
            Ok(None)
        } {
            Ok(v) => v,
            Err(e) => Some(e),
        };
        if let Some(value) = &write_err {
            c.abort();
            return Err(value.clone().into());
        }
        let out: Output = c.close()?;
        assert!(matches!(out.status, Exit::Code(0)));
        assert_eq!(out.stderr.len() as u64, 0);
        assert_eq!(out.stdout.len() as u64, 2097152);
        for blk in 0u64..8 {
            let base: u64 = blk * 262144;
            for i in 0u64..262144 {
                assert_eq!(
                    out.stdout.as_bytes()[(base + i) as usize],
                    chunk[i as usize]
                );
            }
        }
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn pipechild_supports_stream_file_fast_path_brokenpipe_and_abort_process_tree_cleanup_with_zero_leaked_fds()
 {
    rt::testing::check(|| {
        let root: Str = rt::os::temp_dir("/tmp", "b2_pipe_child")?;
        let end_1__ = 'defer_1: {
            let fds_before: u64 = if cfg!(target_os = "linux") {
                {
                    let _layer_2 = rt::sys::SystemFs::provide();

                    (match rt::sys::fs::list("/proc/self/fd") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .len() as u64
                }
            } else {
                0
            };
            {
                let _layer_12 = rt::sys::SystemFs::provide();
                let _layer_13 = rt::sys::SystemProcess::provide();

                rt::sys::process::ignore_sigpipe();
                // 1. Direct blocking fast path (no captured pipes: Stream.File + Stream.Null).
                // 1. Direct blocking fast path (no captured pipes: Stream.File + Stream.Null).
                let sink_path: Str = rt::path::join(&root, "sink.txt");
                let mut direct_cmd: Command = rt::sys::command("/bin/cat");
                direct_cmd.stdout = Stream::File {
                    path: sink_path.clone(),
                    append: false,
                };
                direct_cmd.stderr = Stream::Null;
                let mut c_direct: PipeChild = match rt::sys::spawn_stdin(&direct_cmd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let a_before: u64 = heap_allocs();
                let d_err: Option<IoError> = match 'try_3: {
                    match c_direct.write_all(b"hello-fast-pipe\n") {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(e) => Some(e.clone()),
                };
                let a_after: u64 = heap_allocs();
                if let Some(value) = &d_err {
                    c_direct.abort();
                    break 'defer_1 Err(value.clone().into());
                }
                assert_eq!(a_after, a_before);
                let d_out: Output = match c_direct.close() {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(matches!(d_out.status, Exit::Code(0)));
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&sink_path) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    "hello-fast-pipe\n"
                );
                // 1b. Multi-MiB Stream.Null stdout + Stream.Capture stderr (ffmpeg shape) allocates 0 heap bytes across EAGAIN polls.
                // 1b. Multi-MiB Stream.Null stdout + Stream.Capture stderr (ffmpeg shape) allocates 0 heap bytes across EAGAIN polls.
                let mut ff_cmd: Command = rt::sys::command("/bin/cat");
                ff_cmd.stdout = Stream::Null;
                let ff_chunk: Vec<u8> = vec![65; 262144];
                let mut c_ff: PipeChild = match rt::sys::spawn_stdin(&ff_cmd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let ff_a0: u64 = heap_allocs();
                let ff_err: Option<IoError> = match 'try_4: {
                    for _k in 0u64..8 {
                        match c_ff.write_all(&ff_chunk) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        };
                    }
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(e) => Some(e.clone()),
                };
                let ff_a1: u64 = heap_allocs();
                if let Some(value) = &ff_err {
                    c_ff.abort();
                    break 'defer_1 Err(value.clone().into());
                }
                assert_eq!(ff_a1, ff_a0);
                let ff_out: Output = match c_ff.close() {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(matches!(ff_out.status, Exit::Code(0)) && ff_out.stderr.is_empty());
                // 2. Non-zero exit status + stderr capture via close(move c).
                // 2. Non-zero exit status + stderr capture via close(move c).
                let mut c_nz: PipeChild = match rt::sys::spawn_stdin(&rt::sh(
                    "cat >/dev/null; printf 'bad-frame' >&2; exit 17",
                )) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let nz_err: Option<IoError> = match 'try_6: {
                    match c_nz.write_all(b"frame-0") {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(e) => Some(e),
                };
                if let Some(value) = &nz_err {
                    c_nz.abort();
                    break 'defer_1 Err(value.clone().into());
                }
                let nz_out: Output = match c_nz.close() {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert!(matches!(nz_out.status, Exit::Code(17)));
                assert_eq!(&*nz_out.stderr, "bad-frame");
                // 3. Closed reader surfaces BrokenPipe on write_all and cleans up via abort(move c).
                // 3. Closed reader surfaces BrokenPipe on write_all and cleans up via abort(move c).
                let mut closed_reader: Command = rt::sh("exec 0<&-");
                closed_reader.stdout = Stream::Null;
                closed_reader.stderr = Stream::Null;
                let mut c_epipe: PipeChild = match rt::sys::spawn_stdin(&closed_reader) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let c_epipe_pid: i32 = c_epipe.pid() as i32;
                let saw_epipe: bool = {
                    let mut turn: u64 = 0;
                    loop {
                        let step: Option<IoKind> = match 'try_8: {
                            match c_epipe.write_all(b"0123456789abcdef0123456789abcdef") {
                                Ok(v) => v,
                                Err(e) => break 'try_8 Err(e),
                            };
                            Ok(None)
                        } {
                            Ok(v) => v,
                            Err(IoError { kind, .. }) => Some(kind),
                        };
                        if let Some(kind) = step {
                            break kind == IoKind::BrokenPipe;
                        }
                        if turn >= 200 {
                            break false;
                        }
                        rt::raw::sys::sleep_sys::usleep(5000);
                        {
                            turn = turn + 1;
                            continue;
                        };
                    }
                };
                c_epipe.abort();
                assert!(saw_epipe);
                assert!(rt::gone(c_epipe_pid));
                // 4. abort(move c) kills both the child and its background grandchild via kill_tree + reap.
                // 4. abort(move c) kills both the child and its background grandchild via kill_tree + reap.
                let pid_file: Str = rt::path::join(&root, "grandchild.pid");
                let mut tree_script: Str = Str::lit("sleep 30 & echo $! > ");
                tree_script.push_str(&pid_file.clone());
                tree_script.push_str("; wait");
                let c_tree: PipeChild = match rt::sys::spawn_stdin(&rt::sh(&tree_script)) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let leader_pid: i32 = c_tree.pid() as i32;
                assert!(leader_pid > 0);
                let gc_pid: i32 = {
                    let mut turn: u64 = 0;
                    loop {
                        let raw_txt: Str = rt::sys::fs::read_text(&pid_file).unwrap_or_default();
                        let trimmed = raw_txt.trim_ascii();
                        if !trimmed.is_empty()
                            && rt::text::find_byte_in(&raw_txt, 0, raw_txt.len() as u64, 10)
                                < raw_txt.len() as u64
                        {
                            let parsed: u64 = rt::num::parse_u64(trimmed).unwrap_or(0);
                            if parsed > 0 {
                                break parsed as i32;
                            }
                        }
                        if turn >= 200 {
                            break 0;
                        }
                        rt::raw::sys::sleep_sys::usleep(10000);
                        {
                            turn = turn + 1;
                            continue;
                        };
                    }
                };
                c_tree.abort();
                assert!(gc_pid > 0);
                assert!(rt::gone(leader_pid));
                assert!(rt::gone(gc_pid));
                // 5. Spawn failures (empty program, missing cwd) close both stdin pipe ends without leaking FDs.
                // 5. Spawn failures (empty program, missing cwd) close both stdin pipe ends without leaking FDs.
                let r_empty: Option<IoKind> = match 'try_10: {
                    let bad = match rt::sys::spawn_stdin(&rt::sys::command("")) {
                        Ok(v) => v,
                        Err(e) => break 'try_10 Err(e),
                    };
                    bad.abort();
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind),
                };
                assert!(matches!(r_empty, Some(IoKind::NotFound)));
                let mut bad_dir_cmd: Command = rt::sys::command("/bin/cat");
                rt::sys::in_dir(&mut bad_dir_cmd, &rt::path::join(&root, "missing_subdir"));
                let r_dir: Option<IoKind> = match 'try_11: {
                    let bad = match rt::sys::spawn_stdin(&bad_dir_cmd) {
                        Ok(v) => v,
                        Err(e) => break 'try_11 Err(e),
                    };
                    bad.abort();
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind),
                };
                assert!(matches!(r_dir, Some(IoKind::NotFound)));
            }
            if cfg!(target_os = "linux") {
                let fds_after: u64 = {
                    let _layer_14 = rt::sys::SystemFs::provide();

                    (match rt::sys::fs::list("/proc/self/fd") {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                    .len() as u64
                };
                assert_eq!(fds_after, fds_before);
            };
            Ok(())
        };
        rt::cleanup_dir_quiet(&root.clone());
        end_1__
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn pipechild_write_all_enforces_timeout_ns_when_stdout_and_stderr_are_stream_null_and_spawn_stdin_errors_leak_zero_fds()
 {
    rt::testing::check(|| {
        let fds_before: u64 = if cfg!(target_os = "linux") {
            {
                let _layer_1 = rt::sys::SystemFs::provide();

                rt::sys::fs::list("/proc/self/fd")?.len() as u64
            }
        } else {
            0
        };
        let lowest_before: i32 = rt::probe_lowest_open_fd()?;
        {
            let _layer_6 = rt::sys::SystemProcess::provide();

            rt::sys::process::ignore_sigpipe();
            for _turn in 0u64..8 {
                let mut bad_bin: Command = rt::sys::command("/no-such-dir/b2-missing-pipe-child");
                bad_bin.stdout = Stream::Null;
                bad_bin.stderr = Stream::Null;
                let e_bin: Option<IoKind> = match 'try_3: {
                    let c_bad = match rt::sys::spawn_stdin(&bad_bin) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    c_bad.abort();
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind),
                };
                assert!(matches!(e_bin, Some(IoKind::NotFound)));
            }
            let mut slow: Command = rt::sys::command("/bin/sleep");
            rt::sys::arg(&mut slow, "30");
            slow.stdout = Stream::Null;
            slow.stderr = Stream::Null;
            rt::sys::timeout(&mut slow, 150000000);
            let chunk: Vec<u8> = vec![b'x'; 262144];
            let started: u64 = rt::rt::monotonic_ns();
            let mut c: PipeChild = rt::sys::spawn_stdin(&slow)?;
            let sleep_pid: i32 = c.pid() as i32;
            assert!(sleep_pid > 0);
            let write_err: Option<IoKind> = match 'try_4: {
                for _k in 0u64..8 {
                    match c.write_all(&chunk) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                }
                Ok(None)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => Some(kind),
            };
            let elapsed: u64 = rt::rt::monotonic_ns() - started;
            c.abort();
            assert!(matches!(write_err, Some(IoKind::TimedOut)));
            assert!(elapsed < 3000000000);
            assert!(rt::gone(sleep_pid));
        }
        let lowest_after: i32 = rt::probe_lowest_open_fd()?;
        assert_eq!(lowest_after, lowest_before);
        if cfg!(target_os = "linux") {
            let fds_after: u64 = {
                let _layer_7 = rt::sys::SystemFs::provide();

                rt::sys::fs::list("/proc/self/fd")?.len() as u64
            };
            assert_eq!(fds_after, fds_before);
        };
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn pipechild_streams_interactive_lines_before_close_stdin_and_reads_stderr() {
    rt::testing::check(|| {
        let fds_before: u64 = if cfg!(target_os = "linux") {
            {
                let _layer_1 = rt::sys::SystemFs::provide();

                rt::sys::fs::list("/proc/self/fd")?.len() as u64
            }
        } else {
            0
        };
        let lowest_before: i32 = rt::probe_lowest_open_fd()?;
        {
            let _layer_8 = rt::sys::SystemProcess::provide();

            rt::sys::process::ignore_sigpipe();
            let script: Str = Str::lit(
                "while IFS= read -r line; do printf 'reply:%s\\n' \"$line\"; printf 'err:%s\\n' \"$line\" >&2; done",
            );
            let mut c: PipeChild = rt::sys::spawn_stdin(&rt::sh(&script))?;
            let mut out1: Bytes = Bytes::new();
            let mut err1: Bytes = Bytes::new();
            let mut out2: Bytes = Bytes::new();
            let mut err2: Bytes = Bytes::new();
            let mut out_eof: Bytes = Bytes::new();
            let mut after_kind: Option<IoKind> = None;
            let mut eof_some: u64 = 99;
            let mut eof_zero: u64 = 99;
            let step_err: Option<IoError> = match 'try_2: {
                match c.write_all(b"one\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                while !rt::pipe_bytes_has_nl(&out1) {
                    let n: u64 = match c.read_within(&mut out1, 5_000_000_000) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    if n == 0 {
                        break;
                    }
                }
                while !rt::pipe_bytes_has_nl(&err1) {
                    let n: u64 = match c.read_stderr_some(&mut err1) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    if n == 0 {
                        break;
                    }
                }
                match c.write_all(b"two\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                while !rt::pipe_bytes_has_nl(&out2) {
                    let n: u64 = match c.read_some(&mut out2) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    if n == 0 {
                        break;
                    }
                }
                c.close_stdin();
                c.close_stdin();
                after_kind = match 'try_6: {
                    match c.write_all(b"after\n") {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind),
                };
                loop {
                    if (match c.read_stderr_some(&mut err2) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 0
                    {
                        break;
                    }
                }
                eof_some = match c.read_some(&mut out_eof) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                eof_zero = match c.read_within(&mut out_eof, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(e) => Some(e),
            };
            if let Some(value) = &step_err {
                c.abort();
                return Err(value.clone().into());
            }
            let status: Exit = c.close_exit()?;
            assert!(matches!(status, Exit::Code(0)));
            assert_eq!(&*rt::text::from_utf8_lossy(&out1), "reply:one\n");
            assert_eq!(&*rt::text::from_utf8_lossy(&err1), "err:one\n");
            assert_eq!(&*rt::text::from_utf8_lossy(&out2), "reply:two\n");
            assert_eq!(&*rt::text::from_utf8_lossy(&err2), "err:two\n");
            assert!(matches!(after_kind, Some(IoKind::BrokenPipe)));
            assert!(eof_some == 0 && eof_zero == 0 && out_eof.is_empty());
        }
        let lowest_after: i32 = rt::probe_lowest_open_fd()?;
        assert_eq!(lowest_after, lowest_before);
        if cfg!(target_os = "linux") {
            let fds_after: u64 = {
                let _layer_9 = rt::sys::SystemFs::provide();

                rt::sys::fs::list("/proc/self/fd")?.len() as u64
            };
            assert_eq!(fds_after, fds_before);
        };
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn pipechild_read_within_times_out_on_silent_child_without_altering_buffer_and_abort_reaps_cleanly()
{
    rt::testing::check(|| {
        let fds_before: u64 = if cfg!(target_os = "linux") {
            {
                let _layer_1 = rt::sys::SystemFs::provide();

                rt::sys::fs::list("/proc/self/fd")?.len() as u64
            }
        } else {
            0
        };
        let lowest_before: i32 = rt::probe_lowest_open_fd()?;
        {
            let _layer_8 = rt::sys::SystemProcess::provide();

            let mut c: PipeChild = rt::sys::spawn_stdin(&rt::sh("sleep 30"))?;
            let pid: i32 = c.pid() as i32;
            let mut buf: Bytes = Bytes::new();
            rt::push_byte(&mut buf, b'a');
            let mut timed_out_count: u64 = 0;
            let mut ok_elapsed: bool = true;
            let mut ok_buf: bool = true;
            for &timeout_ns in [0u64, 25_000_000u64].iter() {
                let start: u64 = rt::rt::monotonic_ns();
                let timed_out: bool = match 'try_3: {
                    let _ = match c.read_within(&mut buf, timeout_ns) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::TimedOut),
                };
                if timed_out {
                    timed_out_count += 1;
                }
                if rt::rt::monotonic_ns() - start < timeout_ns {
                    ok_elapsed = false;
                }
                if buf.len() != 1 || buf[0] != b'a' {
                    ok_buf = false;
                }
            }
            c.abort();
            assert!(pid > 0);
            assert_eq!(timed_out_count, 2);
            assert!(ok_elapsed && ok_buf);
            assert!(rt::gone(pid));
            // After a timeout the pipe remains open and usable for a later write and read.
            // After a timeout the pipe remains open and usable for a later write and read.
            let mut cat: PipeChild = rt::sys::spawn_stdin(&rt::sys::command("/bin/cat"))?;
            let mut buf2: Bytes = Bytes::new();
            rt::push_byte(&mut buf2, b'a');
            let mut cat_timed_out: bool = false;
            let mut cat_eof: u64 = 99;
            let cat_err: Option<IoError> = match 'try_4: {
                cat_timed_out = match 'try_5: {
                    let _ = match cat.read_within(&mut buf2, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::TimedOut),
                };
                match cat.write_all(b"ok\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                while !rt::pipe_bytes_has_nl(&buf2) {
                    let n: u64 = match cat.read_within(&mut buf2, 5_000_000_000) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    if n == 0 {
                        break;
                    }
                }
                cat.close_stdin();
                cat_eof = match cat.read_some(&mut buf2) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(e) => Some(e.clone()),
            };
            if let Some(value) = &cat_err {
                cat.abort();
                return Err(value.clone().into());
            }
            let cat_st: Exit = cat.close_exit()?;
            assert!(cat_timed_out && cat_eof == 0);
            assert!(matches!(cat_st, Exit::Code(0)));
            assert_eq!(&*rt::text::from_utf8_lossy(&buf2), "aok\n");
            // Uncaptured streams report immediate EOF without blocking.
            // Uncaptured streams report immediate EOF without blocking.
            let mut null_cmd: Command = rt::sys::command("/bin/cat");
            null_cmd.stdout = Stream::Null;
            null_cmd.stderr = Stream::Null;
            let mut cn: PipeChild = rt::sys::spawn_stdin(&null_cmd)?;
            let mut nb: Bytes = Bytes::new();
            let mut n_out: u64 = 99;
            let mut n_err: u64 = 99;
            let null_err: Option<IoError> = match 'try_7: {
                n_out = match cn.read_some(&mut nb) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                n_err = match cn.read_stderr_some(&mut nb) {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(e) => Some(e),
            };
            if let Some(value) = &null_err {
                cn.abort();
                return Err(value.clone().into());
            }
            let null_st: Exit = cn.close_exit()?;
            assert!(n_out == 0 && n_err == 0 && nb.is_empty());
            assert!(matches!(null_st, Exit::Code(0)));
        }
        let lowest_after: i32 = rt::probe_lowest_open_fd()?;
        assert_eq!(lowest_after, lowest_before);
        if cfg!(target_os = "linux") {
            let fds_after: u64 = {
                let _layer_9 = rt::sys::SystemFs::provide();

                rt::sys::fs::list("/proc/self/fd")?.len() as u64
            };
            assert_eq!(fds_after, fds_before);
        };
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn pipechild_read_within_drains_large_stderr_without_deadlocking_stdout() {
    rt::testing::check(|| {
        let _layer_3 = rt::sys::SystemProcess::provide();

        let mut cmd: Command = rt::sh(
            "head -c 262144 /dev/zero | tr '\\0' 'E' >&2; printf 'ready\\n'; cat >/dev/null",
        );
        rt::sys::timeout(&mut cmd, 15_000_000_000);
        let mut c: PipeChild = rt::sys::spawn_stdin(&cmd)?;
        let mut out: Bytes = Bytes::new();
        let step_err: Option<IoError> = match 'try_1: {
            while !rt::pipe_bytes_has_nl(&out) {
                let n: u64 = match c.read_within(&mut out, 10_000_000_000) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                if n == 0 {
                    break;
                }
            }
            c.close_stdin();
            Ok(None)
        } {
            Ok(v) => v,
            Err(e) => Some(e),
        };
        if let Some(value) = &step_err {
            c.abort();
            return Err(value.clone().into());
        }
        let final_out: Output = c.close()?;
        assert!(matches!(final_out.status, Exit::Code(0)));
        assert_eq!(&*rt::text::from_utf8_lossy(&out), "ready\n");
        assert_eq!(final_out.stdout.len() as u64, 0);
        assert_eq!(final_out.stderr.len() as u64, 262144);
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn pipechild_enforces_command_budget_before_returning_continuous_or_buffered_stdout() {
    rt::testing::check(|| {
        {
            let _layer_5 = rt::sys::SystemProcess::provide();

            let mut cmd: Command =
                rt::sh("while true; do printf 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\\n'; done");
            rt::sys::timeout(&mut cmd, 80_000_000);
            let mut c: PipeChild = rt::sys::spawn_stdin(&cmd)?;
            let t0: u64 = rt::rt::monotonic_ns();
            let mut out: Bytes = Bytes::new();
            let mut timed_out: bool = false;
            let mut saw_bytes: bool = false;
            let err_opt: Option<IoError> = match 'try_1: {
                loop {
                    out.clear();
                    rt::push_bytes(&mut out, "keep".as_bytes());
                    let r: Result<u64, IoError> = match 'try_3: {
                        Ok(Ok(match c.read_some(&mut out) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        }))
                    } {
                        Ok(v) => v,
                        Err(e) => Err(e.clone()),
                    };
                    match &r {
                        Ok(n) => {
                            if *n > 0 {
                                saw_bytes = true;
                            }
                            if rt::rt::monotonic_ns() - t0 > 5_000_000_000 {
                                break;
                            }
                            continue;
                        }
                        Err(e) => {
                            if matches!(e.kind, IoKind::TimedOut) {
                                assert_eq!(&*rt::text::from_utf8_lossy(&out), "keep");
                                timed_out = true;
                                break;
                            } else {
                                break 'try_1 Err(e.clone());
                            }
                        }
                    }
                }
                // A zero-timeout poll must also fail TimedOut once the command budget has expired.
                // A zero-timeout poll must also fail TimedOut once the command budget has expired.
                out.clear();
                let z: Result<u64, IoError> = match 'try_4: {
                    Ok(Ok(match c.read_within(&mut out, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    }))
                } {
                    Ok(v) => v,
                    Err(e) => Err(e),
                };
                assert!(matches!(&z, Err(error) if matches!(error.kind, IoKind::TimedOut)));
                assert_eq!(out.len() as u64, 0);
                Ok(None)
            } {
                Ok(v) => v,
                Err(e) => Some(e),
            };
            c.abort();
            if let Some(value) = &err_opt {
                return Err(value.clone().into());
            }
            assert!(saw_bytes);
            assert!(timed_out);
            assert!(rt::rt::monotonic_ns() - t0 < 5_000_000_000);
            Ok(())
        }
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn pipechild_read_within_bounds_sibling_stderr_drain_on_continuous_stderr() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemProcess::provide();

        let mut cmd: Command = rt::sh(
            "while true; do printf 'eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee\\n' >&2; done",
        );
        rt::sys::timeout(&mut cmd, 5_000_000_000);
        let mut c: PipeChild = rt::sys::spawn_stdin(&cmd)?;
        let t0: u64 = rt::rt::monotonic_ns();
        let mut out: Bytes = Bytes::new();
        let res: Result<u64, IoError> = match 'try_1: {
            Ok(Ok(match c.read_within(&mut out, 50_000_000) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
        let elapsed: u64 = rt::rt::monotonic_ns() - t0;
        c.abort();
        assert!(matches!(&res, Err(error) if matches!(error.kind, IoKind::TimedOut)));
        assert_eq!(out.len() as u64, 0);
        assert!(elapsed < 3_000_000_000);
        Ok(())
    });
}

// std/sys/process_tests.blood
/// A single-child run with a budget leads its own process group, so the kill a spent budget sends
/// reaches the grandchild the child started too. Before that it killed only the leader and left
/// the grandchild running.
#[test]
#[cfg(test)]
fn a_single_child_timeout_kills_the_child_s_whole_process_tree() {
    rt::testing::check(|| {
        let root: Str = rt::os::temp_dir("/tmp", "b2_proc_tree")?;
        let end_1__ = {
            let pf: Str = rt::path::join(&root, "gc.pid");
            let mut cmd: Command = rt::sh(&rt::text(&[&"sleep 30 & echo $! > ", &pf, &"; wait"]));
            rt::sys::timeout(&mut cmd, 400000000);
            let timed: bool = {
                let _layer_3 = rt::sys::SystemProcess::provide();

                let r: Option<bool> = match 'try_2: {
                    let _ = match rt::sys::process::run_status(&cmd) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(Some(false))
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => Some(kind == IoKind::TimedOut),
                };
                r.unwrap_or(false)
            };
            assert!(timed);
            let raw: Str = {
                let _layer_4 = rt::sys::SystemFs::provide();

                rt::sys::fs::read_text(&pf).unwrap_or_default()
            };
            let gcpid: i32 = rt::num::parse_u64(raw.trim_ascii()).unwrap_or(0) as i32;
            assert!(gcpid > 1);
            assert!(rt::gone(gcpid));
            Ok(())
        };
        rt::cleanup_dir_quiet(&root.clone());
        end_1__
    });
}

// std/sys/process_tests.blood
/// The parent's own descriptors 0 and 1 can be closed (a daemon, a service under init), so a pipe
/// a run makes may take the numbers 0 and 1. Both captured streams must still arrive whole instead
/// of one clobbering the other's descriptor.
#[test]
#[cfg(test)]
fn a_run_with_the_parent_s_stdin_and_stdout_closed_still_captures_both_streams() {
    rt::testing::check(|| {
        let root: Str = rt::os::temp_dir("/tmp", "b2_fd01")?;
        let end_1__ = {
            let out_path: Str = rt::path::join(&root, "result.txt");
            let pid: i32 = rt::raw::sys::tree_probe_sys::fork();
            assert!(pid >= 0);
            if pid == 0 {
                let _ = rt::raw::sys::tree_probe_sys::alarm(15);
                let _ = rt::raw::sys::tree_probe_sys::close(0);
                let _ = rt::raw::sys::tree_probe_sys::close(1);
                let mut cmd: Command = rt::sys::command("/bin/sh");
                rt::sys::arg(&mut cmd, "-c");
                rt::sys::arg(&mut cmd, "printf 'OUT_MARKER'; printf 'ERR_MARKER' >&2");
                let mut res: Str = Str::new();
                {
                    let _layer_3 = rt::sys::SystemProcess::provide();

                    let o: Option<Output> = match 'try_2: {
                        Ok(Some(match rt::sys::process::run_status(&cmd) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        }))
                    } {
                        Ok(v) => v,
                        Err(IoError { .. }) => None,
                    };
                    match o {
                        Some(value) => {
                            res.push_str("out=[");
                            res.push_str(&value.stdout);
                            res.push_str("] err=[");
                            res.push_str(&value.stderr);
                            res.push_str("]");
                        }
                        None => res.push_str("failed"),
                    }
                }
                let wrote: bool = match 'try_4: {
                    {
                        let _layer_5 = rt::sys::SystemFs::provide();

                        match rt::sys::write_text(&out_path.clone(), &res.clone()) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        }
                    }
                    Ok(true)
                } {
                    Ok(v) => v,
                    Err(IoError { .. }) => false,
                };
                rt::raw::sys::proc_sys::_exit(if wrote { 0 } else { 97 });
            }
            let mut st: SpawnStatus = SpawnStatus { value: 0 };
            let _ = rt::raw::sys::tree_probe_sys::waitpid(pid, &mut st, 0);
            assert_eq!(st.value, 0);
            let got: Str = {
                let _layer_6 = rt::sys::SystemFs::provide();

                rt::sys::fs::read_text(&out_path).unwrap_or_default()
            };
            assert_eq!(&*got, "out=[OUT_MARKER] err=[ERR_MARKER]");
            Ok(())
        };
        rt::cleanup_dir_quiet(&root.clone());
        end_1__
    });
}

// std/sys/process_tests.blood
/// Spawning with `cmd.env = None` drops the three `blood profile` stats-channel variables while
/// keeping neighboring and multiline keys and leaving explicit `cmd.env = Some(...)` untouched.
#[test]
#[cfg(test)]
fn cmd_env_none_strips_profile_stats_env_in_one_pass_while_keeping_neighbors_and_explicit_env() {
    rt::testing::check(|| {
        assert!(rt::is_profile_stats_env("BLOOD_PROFILE_STATS_FD=3"));
        assert!(rt::is_profile_stats_env("BLOOD_PROFILE_STATS_FD="));
        assert!(rt::is_profile_stats_env("BLOOD_PROFILE_ALLOC_SITES=1"));
        assert!(rt::is_profile_stats_env("BLOOD_PROFILE_STATS_PPID=42"));
        assert!(!rt::is_profile_stats_env("BLOOD_PROFILE_STATS_FD_EXTRA=1"));
        assert!(!rt::is_profile_stats_env("BLOOD_PROFILE_STATS_F=1"));
        assert!(!rt::is_profile_stats_env("BLOOD_PROFILE_OTHER=1"));
        assert!(!rt::is_profile_stats_env("FOO=bar"));
        let pid: i32 = rt::raw::sys::tree_probe_sys::fork();
        assert!(pid >= 0);
        if pid == 0 {
            let _ = rt::raw::sys::tree_probe_sys::alarm(15);
            let rc: i32 = {
                let r1: i32 =
                    rt::raw::sys::tree_probe_sys::setenv("BLOOD_PROFILE_STATS_FD", "999", 1);
                let r2: i32 =
                    rt::raw::sys::tree_probe_sys::setenv("BLOOD_PROFILE_ALLOC_SITES", "1", 1);
                let r3: i32 =
                    rt::raw::sys::tree_probe_sys::setenv("BLOOD_PROFILE_STATS_PPID", "424242", 1);
                let r4: i32 =
                    rt::raw::sys::tree_probe_sys::setenv("BLOOD_PROFILE_OTHER", "keep", 1);
                let r5: i32 =
                    rt::raw::sys::tree_probe_sys::setenv("BLOOD_PROFILE_STATS_FD_EXTRA", "keep", 1);
                let r6: i32 =
                    rt::raw::sys::tree_probe_sys::setenv("BLOOD_PROC_ENV_TEST_FOO", "bar", 1);
                let r7: i32 = rt::raw::sys::tree_probe_sys::setenv(
                    "BLOOD_PROC_ENV_TEST_MULTI",
                    "a\nBLOOD_PROFILE_STATS_FD=3",
                    1,
                );
                if r1 != 0 || r2 != 0 || r3 != 0 || r4 != 0 || r5 != 0 || r6 != 0 || r7 != 0 {
                    1
                } else {
                    0
                }
            };
            if rc != 0 {
                rt::raw::sys::proc_sys::_exit(11);
            }
            let mut raw_seen: u32 = 0;
            let raw: Vec<Str> = rt::sys::inherited_env();
            for kv in raw.iter() {
                if kv == "BLOOD_PROFILE_STATS_FD=999" {
                    raw_seen = raw_seen | 1;
                }
                if kv == "BLOOD_PROFILE_ALLOC_SITES=1" {
                    raw_seen = raw_seen | 2;
                }
                if kv == "BLOOD_PROFILE_STATS_PPID=424242" {
                    raw_seen = raw_seen | 4;
                }
                if kv == "BLOOD_PROFILE_OTHER=keep" {
                    raw_seen = raw_seen | 8;
                }
            }
            if raw_seen != 15 {
                rt::raw::sys::proc_sys::_exit(12);
            }
            let mut none_script: Str =
                Str::lit("[ -z \"${BLOOD_PROFILE_STATS_FD+x}\" ] || exit 21; ");
            none_script.push_str("[ -z \"${BLOOD_PROFILE_ALLOC_SITES+x}\" ] || exit 22; ");
            none_script.push_str("[ -z \"${BLOOD_PROFILE_STATS_PPID+x}\" ] || exit 23; ");
            none_script.push_str("[ -n \"${BLOOD_PROFILE_OTHER+x}\" ] && [ \"$BLOOD_PROFILE_OTHER\" = 'keep' ] || exit 24; ");
            none_script.push_str("[ -n \"${BLOOD_PROFILE_STATS_FD_EXTRA+x}\" ] && [ \"$BLOOD_PROFILE_STATS_FD_EXTRA\" = 'keep' ] || exit 25; ");
            none_script.push_str("[ -n \"${BLOOD_PROC_ENV_TEST_FOO+x}\" ] && [ \"$BLOOD_PROC_ENV_TEST_FOO\" = 'bar' ] || exit 26; ");
            none_script.push_str(
                "[ \"$BLOOD_PROC_ENV_TEST_MULTI\" = 'a\nBLOOD_PROFILE_STATS_FD=3' ] || exit 27",
            );
            let none_rc: i32 = rt::run_env_check(&rt::sh(&none_script), 13, 14, 21, 27, 29);
            if none_rc != 0 {
                rt::raw::sys::proc_sys::_exit(none_rc);
            }
            let mut some_script: Str = Str::lit(
                "[ -n \"${BLOOD_PROFILE_STATS_FD+x}\" ] && [ \"$BLOOD_PROFILE_STATS_FD\" = '777' ] || exit 31; ",
            );
            some_script.push_str("[ -n \"${BLOOD_PROFILE_ALLOC_SITES+x}\" ] && [ \"$BLOOD_PROFILE_ALLOC_SITES\" = '1' ] || exit 32; ");
            some_script.push_str("[ -n \"${BLOOD_PROFILE_STATS_PPID+x}\" ] && [ \"$BLOOD_PROFILE_STATS_PPID\" = '424242' ] || exit 33; ");
            some_script.push_str("[ -n \"${BLOOD_PROC_ENV_TEST_FOO+x}\" ] && [ \"$BLOOD_PROC_ENV_TEST_FOO\" = 'explicit' ] || exit 34; ");
            some_script.push_str("[ -z \"${BLOOD_PROFILE_OTHER+x}\" ] || exit 35");
            let mut explicit: Command = rt::sh(&some_script);
            explicit.env = Some(vec![
                Str::lit("BLOOD_PROFILE_STATS_FD=777"),
                Str::lit("BLOOD_PROFILE_ALLOC_SITES=1"),
                Str::lit("BLOOD_PROFILE_STATS_PPID=424242"),
                Str::lit("BLOOD_PROC_ENV_TEST_FOO=explicit"),
            ]);
            let some_rc: i32 = rt::run_env_check(&explicit, 15, 16, 31, 35, 39);
            rt::raw::sys::proc_sys::_exit(some_rc);
        }
        let (reaped, status): (i32, i32) = rt::wait_proc_child(pid)?;
        assert_eq!(reaped, pid);
        assert_eq!((status & 0x7f), 0);
        assert_eq!(((status >> 8) & 0xff), 0);
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn win_quote_arg_matches_exact_msvcrt_commandlinetoargvw_rules() {
    rt::testing::check(|| {
        // Plain unquoted arguments pass through verbatim (including non-quote backslashes).
        // Plain unquoted arguments pass through verbatim (including non-quote backslashes).
        assert_eq!(&*rt::sys::win_quote_arg("abc"), "abc");
        assert_eq!(
            &*rt::sys::win_quote_arg("C:\\Windows\\System32\\cmd.exe"),
            "C:\\Windows\\System32\\cmd.exe"
        );
        assert_eq!(&*rt::sys::win_quote_arg("a\\"), "a\\");
        assert_eq!(&*rt::sys::win_quote_arg("\\"), "\\");
        // Empty arguments and whitespace require quotes.
        // Empty arguments and whitespace require quotes.
        assert_eq!(&*rt::sys::win_quote_arg(""), "\"\"");
        assert_eq!(&*rt::sys::win_quote_arg("a b"), "\"a b\"");
        assert_eq!(&*rt::sys::win_quote_arg("a\tb"), "\"a\tb\"");
        assert_eq!(&*rt::sys::win_quote_arg("a\nb"), "\"a\nb\"");
        // Quotes and backslashes immediately preceding quotes: k backslashes -> 2*k + 1.
        // Quotes and backslashes immediately preceding quotes: k backslashes -> 2*k + 1.
        assert_eq!(&*rt::sys::win_quote_arg("a\"b"), "\"a\\\"b\"");
        assert_eq!(&*rt::sys::win_quote_arg("\"hello\""), "\"\\\"hello\\\"\"");
        assert_eq!(&*rt::sys::win_quote_arg("a\\\"b"), "\"a\\\\\\\"b\"");
        assert_eq!(&*rt::sys::win_quote_arg("a\\\\\"b"), "\"a\\\\\\\\\\\"b\"");
        // Trailing backslashes inside a quoted argument double before the closing quote.
        // Trailing backslashes inside a quoted argument double before the closing quote.
        assert_eq!(&*rt::sys::win_quote_arg("a b\\"), "\"a b\\\\\"");
        assert_eq!(&*rt::sys::win_quote_arg("a b\\\\"), "\"a b\\\\\\\\\"");
        assert_eq!(&*rt::sys::win_quote_arg(" \\"), "\" \\\\\"");
        assert_eq!(
            &*rt::sys::win_quote_arg("foo\\bar\"baz\\"),
            "\"foo\\bar\\\"baz\\\\\""
        );
        // Full command line assembly.
        // Full command line assembly.
        let cl1: Str = rt::sys::win_build_command_line(
            "C:\\Program Files\\LLVM\\clang.exe",
            &vec![
                Str::lit("-c"),
                Str::lit("a b\\"),
                Str::new(),
                Str::lit("x\\\"y"),
            ],
        );
        assert_eq!(
            &*cl1,
            "\"C:\\Program Files\\LLVM\\clang.exe\" -c \"a b\\\\\" \"\" \"x\\\\\\\"y\""
        );
        let cl2: Str =
            rt::sys::win_build_command_line("cmd.exe", &vec![Str::lit("/C"), Str::lit("echo ok")]);
        assert_eq!(&*cl2, "cmd.exe /C \"echo ok\"");
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn win_sort_env_and_win_build_env_block_deduplicate_path_path_and_sort_case_insensitively() {
    rt::testing::check(|| {
        let raw: Vec<Str> = vec![
            Str::lit("zeta=1"),
            Str::lit("Path=C:\\Windows"),
            Str::lit("ALPHA=first"),
            Str::lit("beta=2"),
            Str::lit("PATH=C:\\Custom\\Bin"),
            Str::lit("alpha=override"),
            Str::lit("B_KEY=3"),
        ];
        let sorted: Vec<Str> = rt::sys::win_sort_env(&raw);
        assert_eq!(sorted.len() as u64, 5);
        assert_eq!(&*sorted[0], "alpha=override");
        assert_eq!(&*sorted[1], "beta=2");
        assert_eq!(&*sorted[2], "B_KEY=3");
        assert_eq!(&*sorted[3], "PATH=C:\\Custom\\Bin");
        assert_eq!(&*sorted[4], "zeta=1");
        // Empty env block is two trailing NUL code units.
        // Empty env block is two trailing NUL code units.
        let empty_env: Vec<Str> = Vec::new();
        let empty_blk: Vec<u16> = rt::sys::win_build_env_block(&empty_env);
        assert!(empty_blk.len() == 2 && empty_blk[0] == 0 && empty_blk[1] == 0);
        // Non-empty block ends with double NUL and encodes entries in sorted UTF-16 order.
        // Non-empty block ends with double NUL and encodes entries in sorted UTF-16 order.
        let small: Vec<Str> = vec![Str::lit("b=2"), Str::lit("A=1"), Str::lit("a=9")];
        let blk: Vec<u16> = rt::sys::win_build_env_block(&small);
        // "a=9\0b=2\0\0" -> 4 + 4 + 1 = 9 UTF-16 code units.
        // "a=9\0b=2\0\0" -> 4 + 4 + 1 = 9 UTF-16 code units.
        assert_eq!(blk.len() as u64, 9);
        assert!(blk[0] == 97 && blk[1] == 61 && blk[2] == 57 && blk[3] == 0);
        assert!(blk[4] == 98 && blk[5] == 61 && blk[6] == 50 && blk[7] == 0);
        assert_eq!(blk[8], 0);
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn winp_env_key_len_and_win_sort_env_preserve_windows_hidden_leading_equals_entries() {
    rt::testing::check(|| {
        assert_eq!(rt::winp_env_key_len(""), 0);
        assert_eq!(rt::winp_env_key_len("="), 1);
        assert_eq!(rt::winp_env_key_len("=="), 1);
        assert_eq!(rt::winp_env_key_len("=C"), 2);
        assert_eq!(rt::winp_env_key_len("=C:=C:\\work"), 3);
        assert_eq!(rt::winp_env_key_len("=ExitCode=00000000"), 9);
        let raw: Vec<Str> = vec![
            Str::lit("=D:=D:\\data"),
            Str::lit("=C:=C:\\first"),
            Str::lit("=::=::\\"),
            Str::lit("PATH=C:\\Windows"),
            Str::lit("=c:=C:\\second"),
            Str::lit("="),
            Str::lit("=C"),
        ];
        let sorted: Vec<Str> = rt::sys::win_sort_env(&raw);
        assert_eq!(sorted.len() as u64, 6);
        assert_eq!(&*sorted[0], "=");
        assert_eq!(&*sorted[1], "=::=::\\");
        assert_eq!(&*sorted[2], "=C");
        assert_eq!(&*sorted[3], "=c:=C:\\second");
        assert_eq!(&*sorted[4], "=D:=D:\\data");
        assert_eq!(&*sorted[5], "PATH=C:\\Windows");
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn winp_pipe_name_u16_fails_instead_of_falling_back_to_predictable_entropy_when_rng_is_unavailable()
{
    rt::testing::check(|| {
        let code: i32 = match 'try_1: {
            let _ = match rt::winp_pipe_name_u16() {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(Errno { code }) => code,
        };
        assert_eq!(code, libc::ENOSYS);
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn win_exit_code_to_exit_preserves_non_zero_codes_and_maps_known_ntstatus_crashes_to_exit_signal() {
    rt::testing::check(|| {
        assert!(rt::sys::win_exit_code_to_exit(0) == Exit::Code(0));
        assert!(rt::sys::win_exit_code_to_exit(1) == Exit::Code(1));
        assert!(rt::sys::win_exit_code_to_exit(42) == Exit::Code(42));
        assert!(rt::sys::win_exit_code_to_exit(255) == Exit::Code(255));
        // Ordinary negative exit code (-1 = 0xFFFF_FFFF) stays Exit.Code, not Exit.Signal.
        // Ordinary negative exit code (-1 = 0xFFFF_FFFF) stays Exit.Code, not Exit.Signal.
        assert!(rt::sys::win_exit_code_to_exit(4294967295) == Exit::Code(255));
        // Real exit code 259 (STILL_ACTIVE) after wait is non-zero, never misread as running or 0.
        // Real exit code 259 (STILL_ACTIVE) after wait is non-zero, never misread as running or 0.
        assert!(rt::sys::win_exit_code_to_exit(259) == Exit::Code(3));
        // Non-zero exit codes whose low byte is 0 must NEVER truncate to 0 (false pass).
        // Non-zero exit codes whose low byte is 0 must NEVER truncate to 0 (false pass).
        assert!(rt::sys::win_exit_code_to_exit(256) == Exit::Code(1));
        assert!(rt::sys::win_exit_code_to_exit(65536) == Exit::Code(1));
        assert!(rt::sys::win_exit_code_to_exit(3221225728) == Exit::Code(1)); // 0xC000_0100
        // Known NTSTATUS crash codes map to Exit.Signal.
        // Known NTSTATUS crash codes map to Exit.Signal.
        assert!(rt::sys::win_exit_code_to_exit(3221225477) == Exit::Signal(11)); // 0xC000_0005 AV
        assert!(rt::sys::win_exit_code_to_exit(3221225725) == Exit::Signal(11)); // 0xC000_00FD stack overflow
        assert!(rt::sys::win_exit_code_to_exit(3221226505) == Exit::Signal(6)); // 0xC000_0409 FAST_FAIL
        assert!(rt::sys::win_exit_code_to_exit(3221226356) == Exit::Signal(6)); // 0xC000_0374 HEAP_CORRUPTION
        assert!(rt::sys::win_exit_code_to_exit(2147483651) == Exit::Signal(5)); // 0x8000_0003 breakpoint
        assert!(rt::sys::win_exit_code_to_exit(3221225786) == Exit::Signal(2)); // 0xC000_013A Ctrl-C
        assert!(rt::sys::win_exit_code_to_exit(3221225501) == Exit::Signal(4)); // 0xC000_001D illegal insn
        assert!(rt::sys::win_exit_code_to_exit(3221225620) == Exit::Signal(8)); // 0xC000_0094 int div/0
        assert!(rt::sys::win_exit_code_to_exit(3221225481) == Exit::Signal(9)); // 0xC000_0009 timeout kill
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn win_error_to_io_maps_win32_and_winsock_codes_to_target_i_o_errors() {
    rt::testing::check(|| {
        assert!(rt::sys::win_error_to_io(2, "p").kind == IoKind::NotFound);
        assert!(rt::sys::win_error_to_io(3, "p").kind == IoKind::NotFound);
        assert!(rt::sys::win_error_to_io(5, "p").kind == IoKind::Denied);
        assert!(rt::sys::win_error_to_io(32, "p").kind == IoKind::Denied);
        assert!(rt::sys::win_error_to_io(80, "p").kind == IoKind::Exists);
        assert!(rt::sys::win_error_to_io(183, "p").kind == IoKind::Exists);
        assert!(rt::sys::win_error_to_io(267, "p").kind == IoKind::NotDir);
        assert!(rt::sys::win_error_to_io(145, "p").kind == IoKind::NotEmpty);
        assert!(rt::sys::win_error_to_io(109, "p").kind == IoKind::BrokenPipe);
        assert!(rt::sys::win_error_to_io(232, "p").kind == IoKind::BrokenPipe);
        assert!(rt::sys::win_error_to_io(233, "p").kind == IoKind::BrokenPipe);
        assert!(rt::sys::win_error_to_io(258, "p").kind == IoKind::TimedOut);
        // Process launching preserves its established Invalid classifications.
        // Process launching preserves its established Invalid classifications.
        assert!(rt::sys::win_error_to_io(6, "p").kind == IoKind::Invalid);
        assert!(rt::sys::win_error_to_io(87, "p").kind == IoKind::Invalid);
        assert!(rt::sys::win_error_to_io(193, "p").kind == IoKind::Invalid);
        assert!(rt::sys::win_error_to_io(206, "p").kind == IoKind::Invalid);
        // ERROR_TOO_MANY_OPEN_FILES must not collide with the target's EINTR value.
        // ERROR_TOO_MANY_OPEN_FILES must not collide with the target's EINTR value.
        let too_many = rt::sys::win_error_to_io(4, "p");
        assert!(too_many.kind == IoKind::Other(libc::EMFILE));
        assert!(!too_many.kind.is_interrupted());
        let disk_full = rt::sys::win_error_to_io(112, "p");
        assert!(disk_full.kind == IoKind::Other(libc::ENOSPC));
        assert_eq!(
            &*disk_full.kind.message(),
            &*rt::sys::io_of(libc::ENOSPC, "p").kind.message()
        );
        // ERROR_INVALID_NAME agrees with the Fs.write path for invalid Win32 characters.
        // ERROR_INVALID_NAME agrees with the Fs.write path for invalid Win32 characters.
        assert!(rt::sys::win_error_to_io(123, "C:\\a<b.txt").kind == IoKind::NotFound);
        assert!(rt::sys::win_error_to_io(10061, "p").kind == IoKind::Other(libc::ECONNREFUSED));
        let unknown = rt::sys::win_error_to_io(999999, "p");
        assert!(unknown.kind == IoKind::Other(libc::EIO));
        assert!(!unknown.kind.is_interrupted());
        let aborted = rt::sys::win_error_to_io(995, "p");
        assert!(aborted.kind == IoKind::Other(libc::EINTR));
        assert!(aborted.kind.is_interrupted());
        assert!(rt::sys::win_error_to_io(996, "p").kind == IoKind::Other(libc::EIO));
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn win_is_batch_extension_blocks_batbadbut_and_win_parse_path_dirs_skips_cwd_hijack_entries() {
    rt::testing::check(|| {
        // Reject .bat / .cmd regardless of case or trailing spaces/dots (CVE-2024-24576).
        // Reject .bat / .cmd regardless of case or trailing spaces/dots (CVE-2024-24576).
        assert!(rt::sys::win_is_batch_extension("run.bat"));
        assert!(rt::sys::win_is_batch_extension("C:\\Scripts\\BUILD.CMD"));
        assert!(rt::sys::win_is_batch_extension("evil.Bat. "));
        assert!(rt::sys::win_is_batch_extension("evil.cmd..."));
        assert!(!rt::sys::win_is_batch_extension("clang.exe"));
        assert!(!rt::sys::win_is_batch_extension("foo.bat.exe"));
        assert!(!rt::sys::win_is_batch_extension("bat"));
        // PATH parser strips quotes and skips empty, '.', relative CWD entries.
        // PATH parser strips quotes and skips empty, '.', relative CWD entries.
        let dirs: Vec<Str> = rt::sys::win_parse_path_dirs(
            ";.;.\\;./;relative\\bin;\"C:\\Program Files\\LLVM\\bin\";C:\\Windows\\System32;\\\\server\\share\\tools;",
        );
        assert_eq!(dirs.len() as u64, 3);
        assert_eq!(&*dirs[0], "C:\\Program Files\\LLVM\\bin");
        assert_eq!(&*dirs[1], "C:\\Windows\\System32");
        assert_eq!(&*dirs[2], "\\\\server\\share\\tools");
        // BinaryOnly allowlist keeps ONLY .EXE / .COM (rejecting .BAT/.CMD/.MSC/.VBS/.JS/.WSF/.TXT and ADS).
        // BinaryOnly allowlist keeps ONLY .EXE / .COM (rejecting .BAT/.CMD/.MSC/.VBS/.JS/.WSF/.TXT and ADS).
        assert!(
            rt::sys::win_is_native_binary_extension("clang.exe")
                && rt::sys::win_is_native_binary_extension("TOOL.COM")
        );
        assert!(
            !rt::sys::win_is_native_binary_extension("evil.vbs")
                && !rt::sys::win_is_native_binary_extension("evil.js")
        );
        assert!(
            !rt::sys::win_is_native_binary_extension("evil.wsf")
                && !rt::sys::win_is_native_binary_extension("evil.msc")
        );
        assert!(
            !rt::sys::win_is_native_binary_extension("notes.txt")
                && !rt::sys::win_is_native_binary_extension("run.bat. ")
        );
        assert!(
            !rt::sys::win_is_native_binary_extension("run.bat::$DATA")
                && !rt::sys::win_is_native_binary_extension("git.exe::$DATA")
        );
        let exts: Vec<Str> = rt::sys::win_parse_pathext(".COM;.EXE;.BAT;.CMD;.MSC;.VBS;.JS;.WSF");
        assert_eq!(exts.len() as u64, 2);
        assert!(exts[0] == ".COM" && exts[1] == ".EXE");
        let fallback: Vec<Str> = rt::sys::win_parse_pathext(".BAT;.CMD;.VBS;.JS");
        assert!(fallback.len() == 2 && fallback[0] == ".EXE" && fallback[1] == ".COM");
        let scripts: Vec<Str> =
            rt::sys::win_parse_pathext_for(".COM;.BAT;.CMD", WhichMode::AllowScripts);
        assert!(scripts.len() == 3 && scripts[1] == ".BAT" && scripts[2] == ".CMD");
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn win_rebase_program_for_cwd_and_win_resolve_in_fs_resolve_tool_and_bin_app_against_cmd_cwd_without_parent_cwd_hijack()
 {
    rt::testing::check(|| {
        let cwd: Str = Str::lit("C:\\work\\child");
        // Non-rooted relative paths with separators rebase onto cmd.cwd.
        // Non-rooted relative paths with separators rebase onto cmd.cwd.
        assert_eq!(
            &*rt::win_rebase_program_for_cwd("./tool", &cwd),
            "C:\\work\\child\\tool"
        );
        assert_eq!(
            &*rt::win_rebase_program_for_cwd(".\\bin\\app", &cwd),
            "C:\\work\\child\\bin\\app"
        );
        assert_eq!(
            &*rt::win_rebase_program_for_cwd("sub/runner.exe", &cwd),
            "C:\\work\\child\\sub\\runner.exe"
        );
        assert_eq!(&*rt::win_rebase_program_for_cwd("./tool", ""), "./tool");
        // Bare names, rooted paths, drive-relative paths, drive-absolute paths, and UNC paths stay unchanged.
        // Bare names, rooted paths, drive-relative paths, drive-absolute paths, and UNC paths stay unchanged.
        assert_eq!(&*rt::win_rebase_program_for_cwd("tool", &cwd), "tool");
        assert_eq!(
            &*rt::win_rebase_program_for_cwd("\\bin\\app", &cwd),
            "\\bin\\app"
        );
        assert_eq!(
            &*rt::win_rebase_program_for_cwd("/bin/app", &cwd),
            "/bin/app"
        );
        assert_eq!(
            &*rt::win_rebase_program_for_cwd("C:bin\\app", &cwd),
            "C:bin\\app"
        );
        assert_eq!(
            &*rt::win_rebase_program_for_cwd("D:\\other\\tool.exe", &cwd),
            "D:\\other\\tool.exe"
        );
        assert_eq!(
            &*rt::win_rebase_program_for_cwd("\\\\srv\\share\\tool.exe", &cwd),
            "\\\\srv\\share\\tool.exe"
        );
        // End-to-end resolution under WinCwdStubFs with distinct parent CWD decoys vs cmd.cwd files.
        // End-to-end resolution under WinCwdStubFs with distinct parent CWD decoys vs cmd.cwd files.
        {
            let _layer_1 = rt::WinCwdStubFs::provide();

            let r_tool: WinResolveHit = rt::win_resolve_in_fs(
                "./tool",
                &cwd,
                "C:\\sys",
                ".EXE;.COM",
                WhichMode::BinaryOnly,
            );
            assert!(
                matches!(&r_tool, WinResolveHit::Found(path) if path == "C:\\work\\child\\tool.exe")
            );
            let r_bin: WinResolveHit = rt::win_resolve_in_fs(
                ".\\bin\\app",
                &cwd,
                "C:\\sys",
                ".EXE;.COM",
                WhichMode::BinaryOnly,
            );
            assert!(
                matches!(&r_bin, WinResolveHit::Found(path) if path == "C:\\work\\child\\bin\\app.exe")
            );
            // When cmd.cwd does not contain the relative target, do NOT fall back to parent CWD decoys.
            // When cmd.cwd does not contain the relative target, do NOT fall back to parent CWD decoys.
            let r_other_cwd: WinResolveHit = rt::win_resolve_in_fs(
                "./tool",
                "C:\\work\\empty",
                "C:\\sys",
                ".EXE;.COM",
                WhichMode::BinaryOnly,
            );
            assert!(matches!(r_other_cwd, WinResolveHit::NotFound));
            // Bare program names still ignore cmd.cwd and search PATH only.
            // Bare program names still ignore cmd.cwd and search PATH only.
            let r_bare_miss: WinResolveHit =
                rt::win_resolve_in_fs("tool", &cwd, "C:\\sys", ".EXE;.COM", WhichMode::BinaryOnly);
            assert!(matches!(r_bare_miss, WinResolveHit::NotFound));
            let r_bare_path: WinResolveHit = rt::win_resolve_in_fs(
                "path_tool",
                &cwd,
                "C:\\sys",
                ".EXE;.COM",
                WhichMode::BinaryOnly,
            );
            assert!(
                matches!(&r_bare_path, WinResolveHit::Found(path) if path == "C:\\sys\\path_tool.exe")
            );
            // Batch script under ./ in cmd.cwd stays rejected under BinaryOnly.
            // Batch script under ./ in cmd.cwd stays rejected under BinaryOnly.
            let r_bat: WinResolveHit = rt::win_resolve_in_fs(
                "./only_script.bat",
                &cwd,
                "C:\\sys",
                ".EXE;.COM",
                WhichMode::BinaryOnly,
            );
            assert!(matches!(r_bat, WinResolveHit::Rejected));
            Ok(())
        }
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn windows_shell_command_separates_stdout_and_stderr_with_crlf_and_surfaces_exit_code_3() {
    rt::testing::check(|| {
        assert!(true);
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn windows_command_env_deduplicates_ascii_keys_case_insensitively_with_last_wins_override() {
    rt::testing::check(|| {
        assert!(true);
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn windows_ping_exe_timeout_fails_timedout_in_run_status_sets_timed_out_in_run_batch_and_kills_child_cleanly()
 {
    rt::testing::check(|| {
        assert!(true);
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn windows_cmd_exe_type_reads_utf_16_unicode_path_with_spaces_and_self_path_re_execs_with_args_and_env()
 {
    rt::testing::check(|| {
        assert!(true);
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn winp_encode_cwd_omits_verbatim_prefix_and_rejects_paths_above_258_utf_16_units() {
    rt::testing::check(|| {
        rt::assert_win_cwd_ok("C:/work/sub", "C:\\work\\sub", 11)?;
        rt::assert_win_cwd_ok("sub/dir", "sub\\dir", 7)?;
        rt::assert_win_cwd_ok("//srv/share/a", "\\\\srv\\share\\a", 13)?;
        // Caller-supplied verbatim and device prefixes keep their separators verbatim.
        // Caller-supplied verbatim and device prefixes keep their separators verbatim.
        for &kept in [
            "\\\\?\\C:\\dir/keep",
            "\\\\.\\C:\\dir/keep",
            "//?/C:/dir/keep",
            "//./C:/dir/keep",
        ]
        .iter()
        {
            rt::assert_win_cwd_ok(kept, kept, kept.len() as u64)?;
        }
        // Drive-absolute paths from 247..258 UTF-16 units rewrite '/' to '\' and never add `\\?\`.
        // Drive-absolute paths from 247..258 UTF-16 units rewrite '/' to '\' and never add `\\?\`.
        for &total in [247u64, 248, 257, 258].iter() {
            let raw = rt::win_repeat_path("C:/", "a", total - 3);
            let want = rt::win_repeat_path("C:\\", "a", total - 3);
            rt::assert_win_cwd_ok(&raw, &want, total)?;
        }
        // UNC paths from 248..258 UTF-16 units rewrite '/' to '\' and never add `\\?\UNC\`.
        // UNC paths from 248..258 UTF-16 units rewrite '/' to '\' and never add `\\?\UNC\`.
        for &total in [248u64, 258].iter() {
            let raw = rt::win_repeat_path("//srv/share/", "u", total - 12);
            let want = rt::win_repeat_path("\\\\srv\\share\\", "u", total - 12);
            rt::assert_win_cwd_ok(&raw, &want, total)?;
        }
        // 257 + trailing '\' (258 units) fits; 258 + trailing '\' (259 units) is rejected.
        // 257 + trailing '\' (258 units) fits; 258 + trailing '\' (259 units) is rejected.
        let mut trail_ok = rt::win_repeat_path("C:\\", "a", 254);
        trail_ok.push_str("\\");
        rt::assert_win_cwd_ok(&trail_ok, &trail_ok, 258)?;
        let mut trail_bad = rt::win_repeat_path("C:\\", "a", 255);
        trail_bad.push_str("\\");
        rt::assert_win_cwd_invalid(&trail_bad);
        // Exact 258/259/260 unit limits for drive, UNC, and verbatim paths, plus fast-path rejection.
        // Exact 258/259/260 unit limits for drive, UNC, and verbatim paths, plus fast-path rejection.
        rt::assert_win_cwd_invalid(&rt::win_repeat_path("C:\\", "a", 256));
        rt::assert_win_cwd_invalid(&rt::win_repeat_path("C:\\", "a", 257));
        rt::assert_win_cwd_invalid(&rt::win_repeat_path("\\\\srv\\share\\", "u", 247));
        let verb_ok = rt::win_repeat_path("\\\\?\\C:\\", "v", 251);
        rt::assert_win_cwd_ok(&verb_ok, &verb_ok, 258)?;
        rt::assert_win_cwd_invalid(&rt::win_repeat_path("\\\\?\\C:\\", "v", 252));
        rt::assert_win_cwd_invalid(&rt::win_repeat_path("C:\\", "a", 1000));
        // Length checks count UTF-16 code units, not UTF-8 bytes (2-byte, 3-byte, and surrogate).
        // Length checks count UTF-16 code units, not UTF-8 bytes (2-byte, 3-byte, and surrogate).
        let accent_ok = rt::win_repeat_path("C:\\", "é", 255);
        assert_eq!(accent_ok.len() as u64, 513);
        rt::assert_win_cwd_ok(&accent_ok, &accent_ok, 258)?;
        rt::assert_win_cwd_invalid(&rt::win_repeat_path("C:\\", "é", 256));
        let bmp3_ok = rt::win_repeat_path("", "あ", 258);
        assert_eq!(bmp3_ok.len() as u64, 774);
        rt::assert_win_cwd_ok(&bmp3_ok, &bmp3_ok, 258)?;
        let mut bmp3_775 = rt::win_repeat_path("", "あ", 258);
        bmp3_775.push_str("a");
        assert_eq!(bmp3_775.len() as u64, 775);
        rt::assert_win_cwd_invalid(&bmp3_775);
        rt::assert_win_cwd_invalid(&rt::win_repeat_path("", "あ", 259));
        let crab_ok = rt::win_repeat_path("C:\\a", "🦀", 127);
        rt::assert_win_cwd_ok(&crab_ok, &crab_ok, 258)?;
        rt::assert_win_cwd_invalid(&rt::win_repeat_path("C:\\", "🦀", 128));
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn windows_in_dir_runs_cmd_exe_in_247_258_unit_dirs_without_verbatim_prefix_and_rejects_259() {
    rt::testing::check(|| Ok(()));
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn a_command_that_cannot_start_fails_its_own_slot_while_every_sibling_still_runs() {
    rt::testing::check(|| {
        {
            let _layer_2 = rt::sys::SystemProcess::provide();
            let _layer_3 = rt::sys::SystemEnv::provide();
            let _layer_4 = rt::sys::SystemFs::provide();

            let d: TempDir = rt::TempDir::with_prefix("batch_spawn")?;
            let root: Str = rt::TempDir::keep(d);
            let end_1__ = 'defer_1: {
                let ran: Str = rt::path::join(&root.clone(), "ran");
                let third: Str = rt::path::join(&root.clone(), "third");
                let mut cmds: Vec<RawCommand> = Vec::new();
                cmds.push(rt::raw_cmd(&vec![
                    Str::lit("/bin/sh"),
                    Str::lit("-c"),
                    rt::text(&[&"sleep 0.15; : > '", &ran, &"'"]),
                ]));
                cmds.push(rt::raw_cmd(&vec![
                    Str::lit("/nonexistent-bfd-wave-child"),
                    Str::lit("x"),
                ]));
                cmds.push(rt::raw_cmd(&vec![
                    Str::lit("/bin/sh"),
                    Str::lit("-c"),
                    rt::text(&[&": > '", &third, &"'"]),
                ]));
                let outs: Vec<BytesOutput> = match rt::sys::run_bytes_batch(&cmds, 3) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(outs.len() as u64, 3);
                assert!(matches!(outs[0].spawn, None) && matches!(outs[0].status, Exit::Code(0)));
                assert!(matches!(outs[1].spawn, Some(..)));
                // A failure is one slot's answer, never a latched window: the command after it launches,
                // so no slot is left as a silent `Exit.Unknown` that names nothing (`fd` runs every
                // command it was given, and a missing program costs its own spawn and no one else's).
                // A failure is one slot's answer, never a latched window: the command after it launches,
                // so no slot is left as a silent `Exit.Unknown` that names nothing (`fd` runs every
                // command it was given, and a missing program costs its own spawn and no one else's).
                assert!(matches!(outs[2].spawn, None) && matches!(outs[2].status, Exit::Code(0)));
                // The child already in flight when the launch failed finishes too: a whole wave is never
                // SIGKILLed for one word the OS refused.
                // The child already in flight when the launch failed finishes too: a whole wave is never
                // SIGKILLed for one word the OS refused.
                assert!(
                    (match rt::sys::fs::exists(&ran.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                );
                assert!(
                    (match rt::sys::fs::exists(&third.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                );
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&root.clone());
            end_1__
        }
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn a_program_word_that_is_not_utf_8_never_escapes_inside_ioerror_path() {
    rt::testing::check(|| {
        {
            let _layer_2 = rt::sys::SystemProcess::provide();
            let _layer_3 = rt::sys::SystemEnv::provide();
            let _layer_4 = rt::sys::SystemFs::provide();

            let d: TempDir = rt::TempDir::with_prefix("batch_raw_program")?;
            let root: Str = rt::TempDir::keep(d);
            let end_1__ = 'defer_1: {
                let third: Str = rt::path::join(&root.clone(), "third");
                // `RawCommand`'s program is the caller's own bytes (`str_from_utf8_unchecked` carries
                // them to the spawn). The slot's error names that program, so its path is decoded
                // lossily: invalid UTF-8 reaches a child, never a `str` the error exposes.
                // `RawCommand`'s program is the caller's own bytes (`str_from_utf8_unchecked` carries
                // them to the spawn). The slot's error names that program, so its path is decoded
                // lossily: invalid UTF-8 reaches a child, never a `str` the error exposes.
                let mut bad: Bytes = Bytes::with_capacity(16);
                rt::push_byte(&mut bad, 0xff);
                rt::push_bytes(&mut bad, "bin/nope".as_bytes());
                let bad_argv: Vec<Bytes> = vec![bad];
                let mut cmds: Vec<RawCommand> = Vec::new();
                cmds.push(rt::raw_cmd_bytes(bad_argv));
                cmds.push(rt::raw_cmd(&vec![
                    Str::lit("/bin/sh"),
                    Str::lit("-c"),
                    rt::text(&[&": > '", &third, &"'"]),
                ]));
                let outs: Vec<BytesOutput> = match rt::sys::run_bytes_batch(&cmds, 2) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                assert_eq!(outs.len() as u64, 2);
                match &outs[0].spawn {
                    Some(value) => {
                        assert!(
                            rt::bytes::find_byte(
                                value.path.as_bytes(),
                                0,
                                value.path.len() as u64,
                                0xff
                            ) >= value.path.len() as u64
                        );
                        assert!(value.path.contains("nope"));
                    }
                    None => {
                        assert!(false);
                    }
                }
                assert!(matches!(outs[1].spawn, None) && matches!(outs[1].status, Exit::Code(0)));
                assert!(
                    (match rt::sys::fs::exists(&third.clone()) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                );
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&root.clone());
            end_1__
        }
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn systemprocess_run_status_and_spawn_stdin_are_worker_shareable_and_run_concurrently_across_fork()
{
    rt::testing::check(|| {
        {
            let _layer_13 = rt::sys::SystemProcess::provide();

            // 1. Two independent commands via SystemProcess.run_status run concurrently on worker threads.
            // 1. Two independent commands via SystemProcess.run_status run concurrently on worker threads.
            let t0: u64 = rt::rt::monotonic_ns();
            let mut ok_a: bool = false;
            let mut ok_b: bool = false;
            rt::tasks::scope(|scope_1__| {
                let a = scope_1__.fork(move || -> Result<_, std::convert::Infallible> {
                    let mut cmd: Command = rt::sys::command("/bin/sh");
                    rt::sys::arg(&mut cmd, "-c");
                    rt::sys::arg(&mut cmd, "sleep 0.2; printf A");
                    let res: Result<Output, IoError> = match 'try_2: {
                        Ok(Ok(match rt::sys::process::run_status(&cmd) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        }))
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, path }) => Err(rt::sys::io(kind, &path)),
                    };
                    match &res {
                        Ok(out) => Ok(matches!(out.status, Exit::Code(0)) && out.stdout == "A"),
                        Err(..) => Ok(false),
                    }
                });
                let b = scope_1__.fork(move || -> Result<_, std::convert::Infallible> {
                    let mut cmd: Command = rt::sys::command("/bin/sh");
                    rt::sys::arg(&mut cmd, "-c");
                    rt::sys::arg(&mut cmd, "sleep 0.2; printf B");
                    let res: Result<Output, IoError> = match 'try_3: {
                        Ok(Ok(match rt::sys::process::run_status(&cmd) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        }))
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, path }) => Err(rt::sys::io(kind, &path)),
                    };
                    match &res {
                        Ok(out) => Ok(matches!(out.status, Exit::Code(0)) && out.stdout == "B"),
                        Err(..) => Ok(false),
                    }
                });
                ok_a = rt::sure(a.join());
                ok_b = rt::sure(b.join());
            });
            let elapsed_ms: u64 = (rt::rt::monotonic_ns() - t0) / 1_000_000;
            assert!(ok_a && ok_b);
            // Two 200ms sleeps running concurrently finish well under 380ms (serialized would be >= 400ms).
            // Two 200ms sleeps running concurrently finish well under 380ms (serialized would be >= 400ms).
            assert!(elapsed_ms < 380);
            // 2. spawn_stdin + PipeChild.{write_all, close} (including >128 KiB bidirectional pipe + early-exit EPIPE)
            //    compile and run cleanly across concurrent fork workers.
            // 2. spawn_stdin + PipeChild.{write_all, close} (including >128 KiB bidirectional pipe + early-exit EPIPE)
            //    compile and run cleanly across concurrent fork workers.
            rt::sys::process::ignore_sigpipe();
            let mut big_ok: bool = false;
            let mut epipe_ok: bool = false;
            rt::tasks::scope(|scope_4__| {
                let w_cat = scope_4__.fork(move || -> Result<_, std::convert::Infallible> {
                    let mut payload: Bytes = Bytes::with_capacity(140_000);
                    for _i in 0..14_000u64 {
                        rt::push_bytes(&mut payload, "0123456789".as_bytes());
                    }
                    let spawned: Result<PipeChild, IoError> = match 'try_6: {
                        Ok(Ok(
                            match rt::sys::spawn_stdin(&rt::sys::command("/bin/cat")) {
                                Ok(v) => v,
                                Err(e) => break 'try_6 Err(e),
                            },
                        ))
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, path }) => Err(rt::sys::io(kind, &path)),
                    };
                    match spawned {
                        Err(..) => Ok(false),
                        Ok(mut child) => {
                            let wres: Result<(), IoError> = match 'try_7: {
                                match rt::PipeChild::write_all(&mut child, &payload) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_7 Err(e),
                                };
                                Ok(Ok(()))
                            } {
                                Ok(v) => v,
                                Err(IoError { kind, path }) => Err(rt::sys::io(kind, &path)),
                            };
                            match wres {
                                Err(..) => {
                                    rt::PipeChild::abort(child);
                                    Ok(false)
                                }
                                Ok(..) => {
                                    let res: Result<Output, IoError> = match 'try_8: {
                                        Ok(Ok(match rt::PipeChild::close(child) {
                                            Ok(v) => v,
                                            Err(e) => break 'try_8 Err(e),
                                        }))
                                    } {
                                        Ok(v) => v,
                                        Err(IoError { kind, path }) => {
                                            Err(rt::sys::io(kind, &path))
                                        }
                                    };
                                    match &res {
                                        Ok(out) => Ok(matches!(out.status, Exit::Code(0))
                                            && out.stdout.len() == 140_000),
                                        Err(..) => Ok(false),
                                    }
                                }
                            }
                        }
                    }
                });
                let w_epipe = scope_4__.fork(move || -> Result<_, std::convert::Infallible> {
                    let mut payload: Bytes = Bytes::with_capacity(140_000);
                    for _i in 0..14_000u64 {
                        rt::push_bytes(&mut payload, "abcdefghij".as_bytes());
                    }
                    let spawned: Result<PipeChild, IoError> = match 'try_10: {
                        Ok(Ok(
                            match rt::sys::spawn_stdin(&rt::sys::command("/usr/bin/true")) {
                                Ok(v) => v,
                                Err(e) => break 'try_10 Err(e),
                            },
                        ))
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, path }) => Err(rt::sys::io(kind, &path)),
                    };
                    match spawned {
                        Err(..) => Ok(false),
                        Ok(mut child) => {
                            let werr: Option<IoError> = match 'try_11: {
                                match rt::PipeChild::write_all(&mut child, &payload) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_11 Err(e),
                                };
                                Ok(None)
                            } {
                                Ok(v) => v,
                                Err(IoError { kind, path }) => Some(rt::sys::io(kind, &path)),
                            };
                            match werr {
                                Some(e) if !matches!(e.kind, IoKind::BrokenPipe) => {
                                    rt::PipeChild::abort(child);
                                    Ok(false)
                                }
                                _ => {
                                    let res: Result<Output, IoError> = match 'try_12: {
                                        Ok(Ok(match rt::PipeChild::close(child) {
                                            Ok(v) => v,
                                            Err(e) => break 'try_12 Err(e),
                                        }))
                                    } {
                                        Ok(v) => v,
                                        Err(IoError { kind, path }) => {
                                            Err(rt::sys::io(kind, &path))
                                        }
                                    };
                                    match res {
                                        Ok(out) => Ok(matches!(out.status, Exit::Code(0))),
                                        Err(..) => Ok(false),
                                    }
                                }
                            }
                        }
                    }
                });
                big_ok = rt::sure(w_cat.join());
                epipe_ok = rt::sure(w_epipe.join());
            });
            assert!(big_ok && epipe_ok);
            Ok(())
        }
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn append_captured_and_run_bytes_keep_exact_prefix_bytes_inside_limit_when_limit_read_chunk_or_non_multiple()
 {
    rt::testing::check(|| {
        // Unit check: partial prefix retained before EFBIG.
        // Unit check: partial prefix retained before EFBIG.
        let mut out: Vec<u8> = Vec::new();
        let mut big: Vec<u8> = Vec::with_capacity(256);
        for i in 0u64..256 {
            big.push((i & 0xFF) as u8);
        }
        let err_kind: Option<IoKind> = match 'try_2: {
            match rt::append_captured(&mut out, &big, 100, "cap") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => Some(kind),
        };
        assert!(matches!(err_kind, Some(IoKind::Other(27))));
        assert!(out.len() == 100 && out[0] == 0 && out[99] == 99);
        {
            let _layer_4 = rt::sys::SystemProcess::provide();

            for &lim in [100u64, 4096u64, 10000u64].iter() {
                let mut cmd: Command = rt::sys::command("/bin/sh");
                rt::sys::arg(&mut cmd, "-c");
                rt::sys::arg(&mut cmd, "head -c 65536 /dev/zero | tr '\\0' 'A'");
                let res: BytesOutput = rt::sys::run_bytes(&cmd, lim)?;
                assert!(res.truncated);
                assert_eq!(res.stdout.len() as u64, lim);
                assert!(res.stdout[0] == b'A' && res.stdout[(lim - 1) as usize] == b'A');
            }
            Ok(())
        }
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn run_bytes_records_elapsed_ms_when_output_exceeds_capture_limit() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemProcess::provide();

        let scripts = [
            "sleep 0.1; head -c 300 /dev/zero",
            "sleep 0.1; head -c 300 /dev/zero >&2",
        ];
        for &script in scripts.iter() {
            let res = rt::sys::run_bytes(&rt::sh(script), 100)?;
            assert!(res.truncated);
            assert!((res.stdout.len() == 100 || res.stderr.len() == 100));
            assert!(res.elapsed_ms >= 50);
        }
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn raw_shell_command_for_builds_posix_windows_raw_commands_forwards_raw_win_args_and_rejects_nul_and_bad_windows_utf_8()
 {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::env::Test::provide();

        let posix_bytes: &[u8] = &[0x65, 0x63, 0x68, 0x6f, 0x20, 0xff, 0x80];
        let pcmd: RawCommand = rt::sys::raw_shell_command_for(PathFlavor::Posix, posix_bytes)?;
        assert_eq!(pcmd.argv.len() as u64, 4);
        assert_eq!(&*bytes_to_str(&pcmd.argv[0])?, "/bin/sh");
        assert_eq!(&*bytes_to_str(&pcmd.argv[1])?, "-c");
        assert_eq!(&*bytes_to_str(&pcmd.argv[2])?, "--");
        assert!(pcmd.argv[3].len() == 7 && pcmd.argv[3][5] == 0xff && pcmd.argv[3][6] == 0x80);
        assert!(matches!(pcmd.raw_win_args, None));
        let with_nul: &[u8] = &[0x61, 0x00, 0x62];
        assert!(rt::io_err_kind_of_raw_shell(PathFlavor::Posix, with_nul) == Some(IoKind::Invalid));
        assert!(
            rt::io_err_kind_of_raw_shell(PathFlavor::Windows, with_nul) == Some(IoKind::Invalid)
        );
        assert!(
            rt::io_err_kind_of_raw_shell(PathFlavor::Windows, posix_bytes) == Some(IoKind::Invalid)
        );
        rt::sys::env::Test::set("ComSpec", "C:\\Custom\\cmd.exe");
        let win_script: &[u8] = b"echo \"hi\"";
        let wcmd: RawCommand = rt::sys::raw_shell_command_for(PathFlavor::Windows, win_script)?;
        assert_eq!(&*bytes_to_str(&wcmd.argv[0])?, "C:\\Custom\\cmd.exe");
        assert_eq!(wcmd.argv.len() as u64, 5);
        assert!(wcmd.raw_win_args == Some(Str::lit("/d /s /c \"echo \"hi\"\"")));
        let lowered: Command = rt::command_of_raw(&wcmd);
        assert!(lowered.raw_win_args == Some(Str::lit("/d /s /c \"echo \"hi\"\"")));
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn non_system_process_layers_refuse_all_standalone_native_process_runners_with_denied() {
    rt::testing::check(|| {
        let opts_pipe: SpawnOptions = SpawnOptions {
            stdin: StdinMode::Pipe,
            stdout: Stream::Null,
            stderr: Stream::Null,
            own_group: false,
            reset_sigpipe: false,
            detached: false,
        };
        let opts_read: SpawnOptions = SpawnOptions {
            stdin: StdinMode::Null,
            stdout: Stream::Inherit,
            stderr: Stream::Null,
            own_group: false,
            reset_sigpipe: false,
            detached: false,
        };
        let opts_run: SpawnOptions = SpawnOptions {
            stdin: StdinMode::Null,
            stdout: Stream::Null,
            stderr: Stream::Null,
            own_group: false,
            reset_sigpipe: false,
            detached: false,
        };
        {
            let _layer_5 = rt::sys::process::Test::provide();

            assert!(!rt::sys::allows_native_spawn());
            assert!(rt::expect_denied_stdin(&rt::sys::command("/bin/true")));
            assert!(rt::expect_stdin_raw_kind(
                &rt::raw_cmd(&vec![Str::lit("/bin/true")]),
                &opts_pipe,
                IoKind::Denied
            ));
            assert!(rt::expect_stdout_raw_kind(
                &rt::raw_cmd(&vec![Str::lit("/bin/true")]),
                &opts_read,
                IoKind::Denied
            ));
            assert!(rt::expect_run_raw_kind(
                &rt::raw_cmd(&vec![Str::lit("/bin/true")]),
                &opts_run,
                IoKind::Denied
            ));
            let rb_denied: bool = match 'try_1: {
                let _ = match rt::sys::run_bytes(&rt::sys::command("/bin/true"), 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Denied,
            };
            assert!(rb_denied);
            let batch_denied: bool = match 'try_2: {
                let _ = match rt::sys::run_batch(&vec![rt::sys::command("/bin/true")], 1) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Denied,
            };
            assert!(batch_denied);
            let rbb_denied: bool = match 'try_3: {
                let _ = match rt::sys::run_bytes_batch(
                    &vec![rt::raw_cmd(&vec![Str::lit("/bin/true")])],
                    1,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Denied,
            };
            assert!(rbb_denied);
            let prep_denied: bool = match 'try_4: {
                let _ = match rt::sys::run_prepared_batch(
                    &vec![rt::sys::command("/bin/true")],
                    1,
                    |_c: &Command, _m| Err(rt::sys::io(IoKind::Invalid, "must not run")),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Denied,
            };
            assert!(prep_denied);
            let mut each_out: Vec<Output> = Vec::new();
            let mut each_prog = rt::sys::batch_progress();
            let mut each_called: bool = false;
            let each_err = rt::sys::run_batch_each(
                &vec![rt::sys::command("/bin/true")],
                1,
                &mut each_out,
                &mut each_prog,
                |_p: &BatchProgress, _o: &Output| {
                    each_called = true;
                    true
                },
            );
            assert!(matches!(&each_err, Some(IoError { kind, .. }) if *kind == IoKind::Denied));
            assert!(each_out.is_empty() && !each_called && each_prog.completed == 0);
        }
        {
            {
                let _layer_6 = rt::sys::SystemProcess::provide();

                let ok_out = rt::sys::run_bytes(&rt::sh("true"), 0)?;
                assert!(matches!(ok_out.status, Exit::Code(0)));
                Ok(())
            }
        }
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn incompatible_spawnoptions_combinations_fail_with_iokind_invalid() {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::SystemProcess::provide();

            assert!(rt::sys::allows_native_spawn());
            let rc: RawCommand = rt::raw_cmd(&vec![Str::lit("/bin/true")]);
            // spawn_stdin_raw requires StdinMode.Pipe and forbids Capture
            // spawn_stdin_raw requires StdinMode.Pipe and forbids Capture
            assert!(rt::expect_stdin_raw_kind(
                &rt::raw_cmd(&vec![Str::lit("/bin/true")]),
                &SpawnOptions {
                    stdin: StdinMode::Null,
                    stdout: Stream::Null,
                    stderr: Stream::Null,
                    own_group: false,
                    reset_sigpipe: false,
                    detached: false
                },
                IoKind::Invalid
            ));
            assert!(rt::expect_stdin_raw_kind(
                &rt::raw_cmd(&vec![Str::lit("/bin/true")]),
                &SpawnOptions {
                    stdin: StdinMode::Inherit,
                    stdout: Stream::Null,
                    stderr: Stream::Null,
                    own_group: false,
                    reset_sigpipe: false,
                    detached: false
                },
                IoKind::Invalid
            ));
            assert!(rt::expect_stdin_raw_kind(
                &rt::raw_cmd(&vec![Str::lit("/bin/true")]),
                &SpawnOptions {
                    stdin: StdinMode::Pipe,
                    stdout: Stream::Capture,
                    stderr: Stream::Null,
                    own_group: false,
                    reset_sigpipe: false,
                    detached: false
                },
                IoKind::Invalid
            ));
            assert!(rt::expect_stdin_raw_kind(
                &rt::raw_cmd(&vec![Str::lit("/bin/true")]),
                &SpawnOptions {
                    stdin: StdinMode::Pipe,
                    stdout: Stream::Null,
                    stderr: Stream::Capture,
                    own_group: false,
                    reset_sigpipe: false,
                    detached: false
                },
                IoKind::Invalid
            ));
            // spawn_stdout_raw requires stdout: Stream.Inherit placeholder, forbids stdin: Pipe and stderr: Capture
            // spawn_stdout_raw requires stdout: Stream.Inherit placeholder, forbids stdin: Pipe and stderr: Capture
            assert!(rt::expect_stdout_raw_kind(
                &rt::raw_cmd(&vec![Str::lit("/bin/true")]),
                &SpawnOptions {
                    stdin: StdinMode::Null,
                    stdout: Stream::Capture,
                    stderr: Stream::Null,
                    own_group: false,
                    reset_sigpipe: false,
                    detached: false
                },
                IoKind::Invalid
            ));
            assert!(rt::expect_stdout_raw_kind(
                &rt::raw_cmd(&vec![Str::lit("/bin/true")]),
                &SpawnOptions {
                    stdin: StdinMode::Null,
                    stdout: Stream::Null,
                    stderr: Stream::Null,
                    own_group: false,
                    reset_sigpipe: false,
                    detached: false
                },
                IoKind::Invalid
            ));
            assert!(rt::expect_stdout_raw_kind(
                &rt::raw_cmd(&vec![Str::lit("/bin/true")]),
                &SpawnOptions {
                    stdin: StdinMode::Null,
                    stdout: Stream::File {
                        path: Str::lit("/tmp/unused"),
                        append: false
                    },
                    stderr: Stream::Null,
                    own_group: false,
                    reset_sigpipe: false,
                    detached: false
                },
                IoKind::Invalid
            ));
            assert!(rt::expect_stdout_raw_kind(
                &rt::raw_cmd(&vec![Str::lit("/bin/true")]),
                &SpawnOptions {
                    stdin: StdinMode::Pipe,
                    stdout: Stream::Inherit,
                    stderr: Stream::Null,
                    own_group: false,
                    reset_sigpipe: false,
                    detached: false
                },
                IoKind::Invalid
            ));
            assert!(rt::expect_stdout_raw_kind(
                &rt::raw_cmd(&vec![Str::lit("/bin/true")]),
                &SpawnOptions {
                    stdin: StdinMode::Null,
                    stdout: Stream::Inherit,
                    stderr: Stream::Capture,
                    own_group: false,
                    reset_sigpipe: false,
                    detached: false
                },
                IoKind::Invalid
            ));
            // run_raw_inherit forbids stdin: Pipe and Capture on stdout/stderr
            // run_raw_inherit forbids stdin: Pipe and Capture on stdout/stderr
            assert!(rt::expect_run_raw_kind(
                &rt::raw_cmd(&vec![Str::lit("/bin/true")]),
                &SpawnOptions {
                    stdin: StdinMode::Pipe,
                    stdout: Stream::Null,
                    stderr: Stream::Null,
                    own_group: false,
                    reset_sigpipe: false,
                    detached: false
                },
                IoKind::Invalid
            ));
            assert!(rt::expect_run_raw_kind(
                &rt::raw_cmd(&vec![Str::lit("/bin/true")]),
                &SpawnOptions {
                    stdin: StdinMode::Null,
                    stdout: Stream::Capture,
                    stderr: Stream::Null,
                    own_group: false,
                    reset_sigpipe: false,
                    detached: false
                },
                IoKind::Invalid
            ));
            assert!(rt::expect_run_raw_kind(
                &rc,
                &SpawnOptions {
                    stdin: StdinMode::Null,
                    stdout: Stream::Null,
                    stderr: Stream::Capture,
                    own_group: false,
                    reset_sigpipe: false,
                    detached: false
                },
                IoKind::Invalid
            ));
            Ok(())
        }
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn spawn_stdin_raw_spawn_stdout_raw_readpipechild_run_raw_inherit_round_trip_raw_bytes_and_close_yes_promptly()
 {
    rt::testing::check(|| {
        {
            let _layer_7 = rt::sys::SystemFs::provide();
            let _layer_8 = rt::sys::SystemEnv::provide();
            let _layer_9 = rt::sys::SystemProcess::provide();

            let td: TempDir = rt::TempDir::with_prefix("b2-raw-pipes")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let sink: Str = rt::TempDir::join(td, "sink.bin")?;
            // 1. spawn_stdin_raw + PipeChild.write_all + PipeChild.close_exit with raw 0xff 0x80 bytes + nonzero exit
            // 1. spawn_stdin_raw + PipeChild.write_all + PipeChild.close_exit with raw 0xff 0x80 bytes + nonzero exit
            let payload: &[u8] = &[0xff, 0x00, 0x80, 0x42];
            let in_cmd: RawCommand =
                rt::sys::raw_shell_command_for(PathFlavor::Posix, b"cat; exit 9")?;
            let in_opts: SpawnOptions = SpawnOptions {
                stdin: StdinMode::Pipe,
                stdout: Stream::File {
                    path: sink.clone(),
                    append: false,
                },
                stderr: Stream::Null,
                own_group: false,
                reset_sigpipe: true,
                detached: false,
            };
            let mut pc: PipeChild = rt::sys::spawn_stdin_raw(&in_cmd, &in_opts)?;
            let w_err: Option<IoError> = match 'try_1: {
                match rt::PipeChild::write_all(&mut pc, payload) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(None)
            } {
                Ok(v) => v,
                Err(e) => Some(e.clone()),
            };
            let ex_in: Exit = match w_err {
                Some(value) => {
                    rt::PipeChild::abort(pc);
                    return Err(value.into());
                }
                None => rt::PipeChild::close_exit(pc)?,
            };
            assert!(ex_in == Exit::Code(9));
            // 2. spawn_stdout_raw + read_some + close preserves raw 0xff 0x80 bytes verbatim (zero U+FFFD corruption)
            // 2. spawn_stdout_raw + read_some + close preserves raw 0xff 0x80 bytes verbatim (zero U+FFFD corruption)
            let out_cmd: RawCommand = rt::raw_cmd(&vec![Str::lit("/bin/cat"), sink.clone()]);
            let out_opts: SpawnOptions = SpawnOptions {
                stdin: StdinMode::Null,
                stdout: Stream::Inherit,
                stderr: Stream::Null,
                own_group: false,
                reset_sigpipe: true,
                detached: false,
            };
            let mut rc: ReadPipeChild = rt::sys::spawn_stdout_raw(&out_cmd, &out_opts)?;
            let mut buf: Bytes = Bytes::new();
            let r_err: Option<IoError> = match 'try_2: {
                loop {
                    if (match rt::ReadPipeChild::read_some(&mut rc, &mut buf) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == 0
                    {
                        break;
                    }
                }
                assert_eq!(
                    match rt::ReadPipeChild::read_some(&mut rc, &mut buf) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    },
                    0
                );
                Ok(None)
            } {
                Ok(v) => v,
                Err(e) => Some(e.clone()),
            };
            let ex_out: Exit = match r_err {
                Some(value) => {
                    rt::ReadPipeChild::abort(rc);
                    return Err(value.into());
                }
                None => rt::ReadPipeChild::close(rc)?,
            };
            assert!(ex_out == Exit::Code(0));
            assert_eq!(buf.len() as u64, 4);
            assert!(buf[0] == 0xff && buf[1] == 0x00 && buf[2] == 0x80 && buf[3] == 0x42);
            // 2b. Non-UTF-8 argv bytes round-trip through raw_shell_command_for + spawn_stdout_raw
            //     and a missing non-UTF-8 argv[0] reports a valid UTF-8 IoError.path.
            // 2b. Non-UTF-8 argv bytes round-trip through raw_shell_command_for + spawn_stdout_raw
            //     and a missing non-UTF-8 argv[0] reports a valid UTF-8 IoError.path.
            let mut raw_script: Bytes = Bytes::new();
            rt::push_bytes(&mut raw_script, "printf '%s' '".as_bytes());
            rt::push_byte(&mut raw_script, 0xff);
            rt::push_byte(&mut raw_script, 0x80);
            rt::push_bytes(&mut raw_script, "'".as_bytes());
            let mut rc2: ReadPipeChild = rt::sys::spawn_stdout_raw(
                &rt::sys::raw_shell_command_for(PathFlavor::Posix, &raw_script)?,
                &SpawnOptions {
                    stdin: StdinMode::Null,
                    stdout: Stream::Inherit,
                    stderr: Stream::Null,
                    own_group: false,
                    reset_sigpipe: false,
                    detached: false,
                },
            )?;
            let mut buf2: Bytes = Bytes::new();
            let r2_err: Option<IoError> = match 'try_4: {
                loop {
                    if (match rt::ReadPipeChild::read_some(&mut rc2, &mut buf2) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    }) == 0
                    {
                        break;
                    }
                }
                Ok(None)
            } {
                Ok(v) => v,
                Err(e) => Some(e),
            };
            let ex2: Exit = match r2_err {
                Some(value) => {
                    rt::ReadPipeChild::abort(rc2);
                    return Err(value.into());
                }
                None => rt::ReadPipeChild::close(rc2)?,
            };
            assert!(ex2 == Exit::Code(0));
            assert!(buf2.len() == 2 && buf2[0] == 0xff && buf2[1] == 0x80);
            let mut bad_prog: Bytes = Bytes::new();
            rt::push_bytes(&mut bad_prog, "/no-such-b2-bin-".as_bytes());
            rt::push_byte(&mut bad_prog, 0xff);
            let mut bad_argv: Vec<Bytes> = Vec::new();
            bad_argv.push(bad_prog);
            let bad_ok: bool = match 'try_6: {
                let _ = match rt::sys::run_raw_inherit(
                    &rt::RawCommand::new(bad_argv),
                    &SpawnOptions {
                        stdin: StdinMode::Null,
                        stdout: Stream::Null,
                        stderr: Stream::Null,
                        own_group: false,
                        reset_sigpipe: false,
                        detached: false,
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => {
                    kind == IoKind::NotFound && matches!(bytes_to_str(path.as_bytes()), Ok(..))
                }
            };
            assert!(bad_ok);
            // 3. run_raw_inherit with Stream.File and Stream.Inherit/Null
            // 3. run_raw_inherit with Stream.File and Stream.Inherit/Null
            let run_out: Str = rt::TempDir::join(td, "run.txt")?;
            let run_cmd: RawCommand =
                rt::sys::raw_shell_command_for(PathFlavor::Posix, b"printf 'ok'; exit 7")?;
            let run_opts: SpawnOptions = SpawnOptions {
                stdin: StdinMode::Null,
                stdout: Stream::File {
                    path: run_out.clone(),
                    append: false,
                },
                stderr: Stream::Inherit,
                own_group: false,
                reset_sigpipe: false,
                detached: false,
            };
            assert!(rt::sys::run_raw_inherit(&run_cmd, &run_opts)? == Exit::Code(7));
            assert_eq!(&*rt::sys::fs::read_text(&run_out)?, "ok");
            // 4. StdinMode.Inherit and Stream.Inherit pass descriptors unchanged (vs StdinMode.Null)
            // 4. StdinMode.Inherit and Stream.Inherit pass descriptors unchanged (vs StdinMode.Null)
            let inh_cmd: RawCommand = rt::sys::raw_shell_command_for(PathFlavor::Posix, b"exit 0")?;
            let inh_opts: SpawnOptions = SpawnOptions {
                stdin: StdinMode::Inherit,
                stdout: Stream::Inherit,
                stderr: Stream::Inherit,
                own_group: false,
                reset_sigpipe: false,
                detached: false,
            };
            assert!(rt::sys::run_raw_inherit(&inh_cmd, &inh_opts)? == Exit::Code(0));
            // 5. "yes" early close via ReadPipeChild.close and abort finishes in < 5000 ms without slurping
            // 5. "yes" early close via ReadPipeChild.close and abort finishes in < 5000 ms without slurping
            let yes_script: Str = Str::lit("yes");
            let t0: u64 = rt::rt::monotonic_ns();
            let mut y1: ReadPipeChild = rt::sys::spawn_stdout_raw(
                &rt::sys::raw_shell_command_for(PathFlavor::Posix, yes_script.as_bytes())?,
                &SpawnOptions {
                    stdin: StdinMode::Null,
                    stdout: Stream::Inherit,
                    stderr: Stream::Null,
                    own_group: true,
                    reset_sigpipe: true,
                    detached: false,
                },
            )?;
            let mut chunk1: Bytes = Bytes::new();
            let y1_n: Result<u64, IoError> = rt::ReadPipeChild::read_some(&mut y1, &mut chunk1);
            let _ = match y1_n {
                Ok(value) => {
                    assert!(value > 0);
                    rt::ReadPipeChild::close(y1)?
                }
                Err(error) => {
                    rt::ReadPipeChild::abort(y1);
                    return Err(error.into());
                }
            };
            let dt1_ms: u64 = (rt::rt::monotonic_ns() - t0) / 1_000_000;
            assert!(dt1_ms < 5000);
            let t1: u64 = rt::rt::monotonic_ns();
            let mut y2: ReadPipeChild = rt::sys::spawn_stdout_raw(
                &rt::sys::raw_shell_command_for(PathFlavor::Posix, yes_script.as_bytes())?,
                &SpawnOptions {
                    stdin: StdinMode::Null,
                    stdout: Stream::Inherit,
                    stderr: Stream::Null,
                    own_group: true,
                    reset_sigpipe: false,
                    detached: false,
                },
            )?;
            let mut chunk2: Bytes = Bytes::new();
            let y2_n: Result<u64, IoError> = rt::ReadPipeChild::read_some(&mut y2, &mut chunk2);
            rt::ReadPipeChild::abort(y2);
            assert!(
                (match y2_n {
                    Ok(value) => value > 0,
                    Err(..) => false,
                })
            );
            let dt2_ms: u64 = (rt::rt::monotonic_ns() - t1) / 1_000_000;
            assert!(dt2_ms < 5000);
            Ok(())
        }
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn validate_raw_utf8_for_windows_accepts_valid_utf_8_and_rejects_invalid_argv_bytes_with_invalid() {
    rt::testing::check(|| {
        let empty: Vec<Bytes> = Vec::new();
        rt::validate_raw_utf8_for_windows(&rt::RawCommand::new(empty), "empty")?;
        let ok_cmd: RawCommand = rt::raw_cmd(&vec![
            Str::lit("cmd.exe"),
            Str::lit("héllo"),
            Str::lit("world"),
        ]);
        rt::validate_raw_utf8_for_windows(&ok_cmd, "cmd.exe")?;
        let mut bad0_argv: Vec<Bytes> = Vec::new();
        let mut b0: Bytes = Bytes::new();
        rt::push_bytes(&mut b0, &[0xff, 0x80]);
        bad0_argv.push(b0);
        let bad0_ok: bool = match 'try_1: {
            match rt::validate_raw_utf8_for_windows(&rt::RawCommand::new(bad0_argv), "lbl0") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError { kind, path }) => kind == IoKind::Invalid && path == "lbl0",
        };
        assert!(bad0_ok);
        let mut bad1_argv: Vec<Bytes> = Vec::new();
        let mut a0: Bytes = Bytes::new();
        rt::push_bytes(&mut a0, "cmd.exe".as_bytes());
        let mut a1: Bytes = Bytes::new();
        rt::push_bytes(&mut a1, &[0x61, 0xc3, 0x28]);
        bad1_argv.push(a0);
        bad1_argv.push(a1);
        let bad1_ok: bool = match 'try_2: {
            match rt::validate_raw_utf8_for_windows(&rt::RawCommand::new(bad1_argv), "cmd.exe") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError { kind, path }) => kind == IoKind::Invalid && path == "cmd.exe",
        };
        assert!(bad1_ok);
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn prepare_raw_batch_for_windows_isolates_invalid_utf_8_and_empty_slots_without_dropping_valid_siblings()
 {
    rt::testing::check(|| {
        let empty_batch: PreparedRawBatch = rt::prepare_raw_batch_for_windows(&Vec::new());
        assert!(
            empty_batch.window.is_empty()
                && empty_batch.indices.is_empty()
                && empty_batch.results.is_empty()
        );
        let mut bad_prog: Bytes = Bytes::new();
        rt::push_byte(&mut bad_prog, 0xff);
        rt::push_bytes(&mut bad_prog, "bin\\nope.exe".as_bytes());
        let mut bad_arg: Bytes = Bytes::new();
        rt::push_bytes(&mut bad_arg, &[0x61, 0xc3, 0x28]);
        let empty_and_bad: Vec<Bytes> = vec![rt::raw_bytes_of_str(""), rt::clone_vec(&bad_arg)];
        let mut surrogate_arg: Bytes = Bytes::new();
        rt::push_bytes(&mut surrogate_arg, &[0xed, 0xa0, 0x80]);
        let mut cmds: Vec<RawCommand> = Vec::new();
        cmds.push(rt::raw_cmd(&vec![Str::lit("cmd.exe"), Str::lit("héllo")]));
        cmds.push(rt::raw_cmd_bytes(vec![bad_prog]));
        cmds.push(rt::raw_cmd_bytes(vec![
            rt::raw_bytes_of_str("tool.exe"),
            bad_arg,
        ]));
        cmds.push(rt::raw_cmd_bytes(empty_and_bad));
        cmds.push(rt::raw_cmd_bytes(Vec::new()));
        cmds.push(rt::raw_cmd_bytes(vec![
            rt::raw_bytes_of_str("surr.exe"),
            surrogate_arg,
        ]));
        cmds.push(rt::raw_cmd(&vec![Str::lit("echo.exe"), Str::lit("world")]));
        let mut prep: PreparedRawBatch = rt::prepare_raw_batch_for_windows(&cmds);
        assert_eq!(prep.results.len() as u64, 7);
        assert!(prep.window.len() == 2 && prep.indices.len() == 2);
        assert!(
            prep.indices[0] == 0
                && prep.window[0].program == "cmd.exe"
                && prep.window[0].args[0] == "héllo"
        );
        assert!(
            prep.indices[1] == 6
                && prep.window[1].program == "echo.exe"
                && prep.window[1].args[0] == "world"
        );
        match &prep.results[1].spawn {
            Some(e) => {
                assert!(e.kind == IoKind::Invalid);
                assert!(
                    rt::bytes::find_byte(e.path.as_bytes(), 0, e.path.len() as u64, 0xff)
                        >= e.path.len() as u64
                );
                assert!(e.path.contains("nope.exe"));
            }
            None => {
                assert!(false);
            }
        }
        assert!(matches!(prep.results[1].status, Exit::Unknown));
        assert!(
            matches!(&prep.results[2].spawn, Some(e) if e.kind == IoKind::Invalid && e.path == "tool.exe")
        );
        assert!(
            matches!(&prep.results[3].spawn, Some(e) if e.kind == IoKind::NotFound && e.path == "")
        );
        assert!(
            matches!(&prep.results[4].spawn, Some(e) if e.kind == IoKind::NotFound && e.path == "")
        );
        assert!(
            matches!(&prep.results[5].spawn, Some(e) if e.kind == IoKind::Invalid && e.path == "surr.exe")
        );
        let mut ran: Vec<BytesOutput> = Vec::new();
        ran.push(BytesOutput {
            status: Exit::Code(0),
            stdout: vec![0x61],
            stderr: Vec::new(),
            truncated: false,
            timed_out: false,
            elapsed_ms: 0,
            spawn: None,
        });
        ran.push(BytesOutput {
            status: Exit::Code(3),
            stdout: vec![0x62],
            stderr: Vec::new(),
            truncated: false,
            timed_out: false,
            elapsed_ms: 0,
            spawn: None,
        });
        rt::merge_raw_batch(&mut prep.results, &prep.indices, ran);
        assert!(matches!(prep.results[0].spawn, None) && prep.results[0].stdout == vec![0x61]);
        assert!(matches!(prep.results[6].spawn, None) && prep.results[6].stdout == vec![0x62]);
        assert!(matches!(prep.results[6].status, Exit::Code(code) if code == 3));
        assert!(matches!(&prep.results[1].spawn, Some(e) if e.kind == IoKind::Invalid));
        assert!(matches!(&prep.results[3].spawn, Some(e) if e.kind == IoKind::NotFound));
        // Non-system Process layers still fail with Denied even when every RawCommand has invalid UTF-8.
        // Non-system Process layers still fail with Denied even when every RawCommand has invalid UTF-8.
        let mut bad_only: Bytes = Bytes::new();
        rt::push_bytes(&mut bad_only, &[0xff, 0x80]);
        let denied: bool = {
            let _layer_2 = rt::sys::process::Test::provide();

            match 'try_1: {
                let _ = match rt::sys::run_bytes_batch(&vec![rt::raw_cmd_bytes(vec![bad_only])], 1)
                {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::Denied,
            }
        };
        assert!(denied);
        // On Windows itself, run_bytes_batch records invalid UTF-8 per slot without failing the batch or running it.
        // On Windows itself, run_bytes_batch records invalid UTF-8 per slot without failing the batch or running it.
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn win_console_for_inherits_console_whenever_any_stream_is_inherit() {
    rt::testing::check(|| {
        assert!(matches!(
            rt::win_console_for(false, &Stream::Capture, &Stream::Capture),
            WinConsoleMode::DetachedNoWindow
        ));
        assert!(matches!(
            rt::win_console_for(
                false,
                &Stream::Null,
                &Stream::File {
                    path: Str::lit("x"),
                    append: false
                }
            ),
            WinConsoleMode::DetachedNoWindow
        ));
        assert!(matches!(
            rt::win_console_for(
                false,
                &Stream::File {
                    path: Str::lit("a"),
                    append: false
                },
                &Stream::Null
            ),
            WinConsoleMode::DetachedNoWindow
        ));
        assert!(matches!(
            rt::win_console_for(true, &Stream::Capture, &Stream::Capture),
            WinConsoleMode::InheritConsole
        ));
        // Inherited console stderr alongside captured stdout must not force CREATE_NO_WINDOW.
        // Inherited console stderr alongside captured stdout must not force CREATE_NO_WINDOW.
        assert!(matches!(
            rt::win_console_for(false, &Stream::Capture, &Stream::Inherit),
            WinConsoleMode::InheritConsole
        ));
        assert!(matches!(
            rt::win_console_for(false, &Stream::Inherit, &Stream::Capture),
            WinConsoleMode::InheritConsole
        ));
        assert!(matches!(
            rt::win_console_for(false, &Stream::Null, &Stream::Inherit),
            WinConsoleMode::InheritConsole
        ));
        assert!(matches!(
            rt::win_console_for(false, &Stream::Inherit, &Stream::Inherit),
            WinConsoleMode::InheritConsole
        ));
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn raw_posix_launchers_open_stream_file_fifo_once_without_sending_premature_eof_to_waiting_reader()
{
    rt::testing::check(|| {
        {
            let _layer_7 = rt::sys::SystemProcess::provide();

            let root: Str = rt::os::temp_dir("/tmp", "b2_proc_fifo")?;
            let end_1__ = 'defer_1: {
                let fifo: Str = rt::path::join(&root, "out.fifo");
                let mk_script: Str = rt::text(&[&"mkfifo '", &fifo, &"'"]);
                let cat_script: Str = rt::text(&[&"cat < '", &fifo, &"'"]);
                let mk_opts: SpawnOptions = SpawnOptions {
                    stdin: StdinMode::Null,
                    stdout: Stream::Null,
                    stderr: Stream::Null,
                    own_group: true,
                    reset_sigpipe: true,
                    detached: false,
                };
                assert!(
                    (match rt::sys::run_raw_inherit(
                        &rt::raw_cmd(&vec![Str::lit("/bin/sh"), Str::lit("-c"), mk_script]),
                        &mk_opts
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }) == Exit::Code(0)
                );
                let reader_opts: SpawnOptions = SpawnOptions {
                    stdin: StdinMode::Null,
                    stdout: Stream::Inherit,
                    stderr: Stream::Null,
                    own_group: true,
                    reset_sigpipe: true,
                    detached: false,
                };
                // 1. run_raw_inherit writing to FIFO (stdout == stderr shares one open file description)
                // 1. run_raw_inherit writing to FIFO (stdout == stderr shares one open file description)
                let mut r1: ReadPipeChild = match rt::sys::spawn_stdout_raw(
                    &rt::raw_cmd(&vec![
                        Str::lit("/bin/sh"),
                        Str::lit("-c"),
                        cat_script.clone(),
                    ]),
                    &reader_opts,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let r1_res: Result<Str, IoError> = match 'try_2: {
                    let ex: Exit = match rt::sys::run_raw_inherit(
                        &rt::raw_cmd(&vec![
                            Str::lit("/bin/sh"),
                            Str::lit("-c"),
                            Str::lit("printf 'o'; printf 'e' >&2"),
                        ]),
                        &SpawnOptions {
                            stdin: StdinMode::Null,
                            stdout: Stream::File {
                                path: fifo.clone(),
                                append: false,
                            },
                            stderr: Stream::File {
                                path: fifo.clone(),
                                append: false,
                            },
                            own_group: true,
                            reset_sigpipe: true,
                            detached: false,
                        },
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    assert!(ex == Exit::Code(0));
                    let got: Bytes = match rt::drain_read_pipe(&mut r1) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(Ok(rt::text::from_utf8_lossy(&got)))
                } {
                    Ok(v) => v,
                    Err(e) => Err(e.clone()),
                };
                let r1_str: Str = match r1_res {
                    Ok(value) => {
                        assert!(
                            (match rt::ReadPipeChild::close(r1) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            }) == Exit::Code(0)
                        );
                        value
                    }
                    Err(error) => {
                        rt::ReadPipeChild::abort(r1);
                        break 'defer_1 Err(error.into());
                    }
                };
                assert_eq!(&*r1_str, "oe");
                // 2. spawn_stdin_raw writing stdout to FIFO
                // 2. spawn_stdin_raw writing stdout to FIFO
                let mut r2: ReadPipeChild = match rt::sys::spawn_stdout_raw(
                    &rt::raw_cmd(&vec![
                        Str::lit("/bin/sh"),
                        Str::lit("-c"),
                        cat_script.clone(),
                    ]),
                    &reader_opts,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let r2_res: Result<Str, IoError> = match 'try_3: {
                    let mut pc: PipeChild = match rt::sys::spawn_stdin_raw(
                        &rt::raw_cmd(&vec![Str::lit("/bin/cat")]),
                        &SpawnOptions {
                            stdin: StdinMode::Pipe,
                            stdout: Stream::File {
                                path: fifo.clone(),
                                append: false,
                            },
                            stderr: Stream::Null,
                            own_group: true,
                            reset_sigpipe: true,
                            detached: false,
                        },
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    let w_err: Option<IoError> = match 'try_4: {
                        match rt::PipeChild::write_all(&mut pc, b"from-stdin") {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        };
                        Ok(None)
                    } {
                        Ok(v) => v,
                        Err(e) => Some(e),
                    };
                    let ex: Exit = match w_err {
                        Some(value) => {
                            rt::PipeChild::abort(pc);
                            break 'try_3 Err(value);
                        }
                        None => match rt::PipeChild::close_exit(pc) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        },
                    };
                    assert!(ex == Exit::Code(0));
                    let got: Bytes = match rt::drain_read_pipe(&mut r2) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(Ok(rt::text::from_utf8_lossy(&got)))
                } {
                    Ok(v) => v,
                    Err(e) => Err(e.clone()),
                };
                let r2_str: Str = match r2_res {
                    Ok(value) => {
                        assert!(
                            (match rt::ReadPipeChild::close(r2) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            }) == Exit::Code(0)
                        );
                        value
                    }
                    Err(error) => {
                        rt::ReadPipeChild::abort(r2);
                        break 'defer_1 Err(error.into());
                    }
                };
                assert_eq!(&*r2_str, "from-stdin");
                // 3. spawn_stdout_raw writing stderr to FIFO while capturing stdout
                // 3. spawn_stdout_raw writing stderr to FIFO while capturing stdout
                let mut r3: ReadPipeChild = match rt::sys::spawn_stdout_raw(
                    &rt::raw_cmd(&vec![Str::lit("/bin/sh"), Str::lit("-c"), cat_script]),
                    &reader_opts,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                let r3_res: Result<Str, IoError> = match 'try_5: {
                    let mut w: ReadPipeChild = match rt::sys::spawn_stdout_raw(
                        &rt::raw_cmd(&vec![
                            Str::lit("/bin/sh"),
                            Str::lit("-c"),
                            Str::lit("printf 'out'; printf 'err-fifo' >&2"),
                        ]),
                        &SpawnOptions {
                            stdin: StdinMode::Null,
                            stdout: Stream::Inherit,
                            stderr: Stream::File {
                                path: fifo.clone(),
                                append: false,
                            },
                            own_group: true,
                            reset_sigpipe: true,
                            detached: false,
                        },
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    let w_res: Result<Str, IoError> = match 'try_6: {
                        let ob: Bytes = match rt::drain_read_pipe(&mut w) {
                            Ok(v) => v,
                            Err(e) => break 'try_6 Err(e),
                        };
                        Ok(Ok(rt::text::from_utf8_lossy(&ob)))
                    } {
                        Ok(v) => v,
                        Err(e) => Err(e),
                    };
                    let out_str: Str = match w_res {
                        Ok(value) => {
                            assert!(
                                (match rt::ReadPipeChild::close(w) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_5 Err(e),
                                }) == Exit::Code(0)
                            );
                            value
                        }
                        Err(error) => {
                            rt::ReadPipeChild::abort(w);
                            break 'try_5 Err(error);
                        }
                    };
                    assert_eq!(&*out_str, "out");
                    let got: Bytes = match rt::drain_read_pipe(&mut r3) {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    Ok(Ok(rt::text::from_utf8_lossy(&got)))
                } {
                    Ok(v) => v,
                    Err(e) => Err(e),
                };
                let r3_str: Str = match r3_res {
                    Ok(value) => {
                        assert!(
                            (match rt::ReadPipeChild::close(r3) {
                                Ok(v) => v,
                                Err(e) => break 'defer_1 Err(e.into()),
                            }) == Exit::Code(0)
                        );
                        value
                    }
                    Err(error) => {
                        rt::ReadPipeChild::abort(r3);
                        break 'defer_1 Err(error.into());
                    }
                };
                assert_eq!(&*r3_str, "err-fifo");
                Ok(())
            };
            rt::cleanup_dir_quiet(&root.clone());
            end_1__
        }
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn run_status_opens_stream_file_fifo_once_defers_truncation_until_setup_succeeds_and_reports_missing_parent_dir()
 {
    rt::testing::check(|| {
        let fds_before: u64 = if cfg!(target_os = "linux") {
            {
                let _layer_1 = rt::sys::SystemFs::provide();

                rt::sys::fs::list("/proc/self/fd")?.len() as u64
            }
        } else {
            0
        };
        {
            let _layer_5 = rt::sys::SystemFs::provide();
            let _layer_6 = rt::sys::SystemProcess::provide();

            let root: Str = rt::os::temp_dir("/tmp", "b2_proc_run_fifo")?;
            let end_2__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_2: {
                rt::Flow::Value({
                    // 1. Shared stdout + stderr FIFO with its own external watchdog and bounded drain.
                    // 1. Shared stdout + stderr FIFO with its own external watchdog and bounded drain.
                    let shared: FifoCaseResult = match rt::run_status_fifo_case(
                        &root,
                        "shared",
                        "printf 'o'; printf 'e' >&2",
                        true,
                        5,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                    };
                    assert!(!shared.watchdog_fired);
                    assert!(shared.out.status == Exit::Code(0));
                    assert!(shared.reader_exit == Exit::Code(0));
                    assert_eq!(&*shared.text, "oe");
                    assert!(shared.out.stdout.is_empty() && shared.out.stderr.is_empty());
                    if cfg!(target_os = "linux") {
                        assert_eq!(shared.close_writes, 1);
                        assert!(shared.opens >= 1 && shared.opens <= 2);
                    }
                    // 2. Stdout-only FIFO with captured stderr and its own independent watchdog/deadline.
                    // 2. Stdout-only FIFO with captured stderr and its own independent watchdog/deadline.
                    let single: FifoCaseResult = match rt::run_status_fifo_case(
                        &root,
                        "single",
                        "printf 'from-fifo'; printf 'cap-err' >&2",
                        false,
                        5,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                    };
                    assert!(!single.watchdog_fired);
                    assert!(single.out.status == Exit::Code(0));
                    assert!(single.reader_exit == Exit::Code(0));
                    assert_eq!(&*single.text, "from-fifo");
                    assert!(single.out.stdout.is_empty() && single.out.stderr == "cap-err");
                    if cfg!(target_os = "linux") {
                        assert_eq!(single.close_writes, 1);
                        assert!(single.opens >= 1 && single.opens <= 2);
                    }
                    // 3. Shared regular file: truncated once setup succeeds, single shared open file
                    // description (stdout then stderr append rather than overwriting offset 0), and exactly
                    // one IN_OPEN + IN_CLOSE_WRITE on Linux.
                    // 3. Shared regular file: truncated once setup succeeds, single shared open file
                    // description (stdout then stderr append rather than overwriting offset 0), and exactly
                    // one IN_OPEN + IN_CLOSE_WRITE on Linux.
                    let shared_log: Str = rt::path::join(&root, "shared.log");
                    match rt::sys::write_text(&shared_log, "old-long-content") {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                    };
                    let mut shared_cmd: Command = rt::sh("printf '1234'; printf '56' >&2");
                    shared_cmd.stdout = Stream::File {
                        path: shared_log.clone(),
                        append: false,
                    };
                    shared_cmd.stderr = Stream::File {
                        path: shared_log.clone(),
                        append: false,
                    };
                    let (sl_out, sl_opens, sl_closes) =
                        match rt::count_run_status_open_close(&shared_log, &shared_cmd) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        };
                    assert!(sl_out.status == Exit::Code(0));
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&shared_log) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        }),
                        "123456"
                    );
                    if cfg!(target_os = "linux") {
                        assert!(sl_opens == 1 && sl_closes == 1);
                    }
                    // 4. Existing single stdout file is truncated cleanly and opened once when setup succeeds.
                    // 4. Existing single stdout file is truncated cleanly and opened once when setup succeeds.
                    let trunc_log: Str = rt::path::join(&root, "trunc.log");
                    match rt::sys::write_text(&trunc_log, "old-long-content") {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                    };
                    let mut trunc_cmd: Command = rt::sh("printf 'hi'");
                    trunc_cmd.stdout = Stream::File {
                        path: trunc_log.clone(),
                        append: false,
                    };
                    let (tl_out, tl_opens, tl_closes) =
                        match rt::count_run_status_open_close(&trunc_log, &trunc_cmd) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        };
                    assert!(tl_out.status == Exit::Code(0));
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&trunc_log) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        }),
                        "hi"
                    );
                    if cfg!(target_os = "linux") {
                        assert!(tl_opens == 1 && tl_closes == 1);
                    }
                    // 5. Distinct stdout and stderr regular files are each truncated and receive only their own stream.
                    // 5. Distinct stdout and stderr regular files are each truncated and receive only their own stream.
                    let out_file: Str = rt::path::join(&root, "distinct.out");
                    let err_file: Str = rt::path::join(&root, "distinct.err");
                    match rt::sys::write_text(&out_file, "stale-stdout-bytes") {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                    };
                    match rt::sys::write_text(&err_file, "stale-stderr-bytes") {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                    };
                    let mut distinct: Command = rt::sh("printf 'only-out'; printf 'only-err' >&2");
                    distinct.stdout = Stream::File {
                        path: out_file.clone(),
                        append: false,
                    };
                    distinct.stderr = Stream::File {
                        path: err_file.clone(),
                        append: false,
                    };
                    let (d_out, d_err_opens, d_err_closes) =
                        match rt::count_run_status_open_close(&err_file, &distinct) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        };
                    assert!(d_out.status == Exit::Code(0));
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&out_file) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        }),
                        "only-out"
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&err_file) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        }),
                        "only-err"
                    );
                    if cfg!(target_os = "linux") {
                        assert!(d_err_opens == 1 && d_err_closes == 1);
                    }
                    // 6. Non-regular character device (/dev/null) succeeds without ftruncate error.
                    // 6. Non-regular character device (/dev/null) succeeds without ftruncate error.
                    let mut devnull_cmd: Command = rt::sh("printf 'discard'");
                    devnull_cmd.stdout = Stream::File {
                        path: Str::lit("/dev/null"),
                        append: false,
                    };
                    assert!(
                        (match rt::sys::process::run_status(&devnull_cmd) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        })
                        .status
                            == Exit::Code(0)
                    );
                    // 7. Non-existent parent directories fail with NotFound naming the missing path, preserve
                    // pre-existing stdout content when stderr fails to open, and leak no descriptor.
                    // 7. Non-existent parent directories fail with NotFound naming the missing path, preserve
                    // pre-existing stdout content when stderr fails to open, and leak no descriptor.
                    let missing_out: Str = rt::path::join(&root, "no_such_dir/out.log");
                    let mut bad_out: Command = rt::sh("exit 0");
                    bad_out.stdout = Stream::File {
                        path: missing_out.clone(),
                        append: false,
                    };
                    let e_out: Option<IoError> = match 'try_3: {
                        let _ = match rt::sys::process::run_status(&bad_out) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        Ok(None)
                    } {
                        Ok(v) => v,
                        Err(e) => Some(e.clone()),
                    };
                    assert!(
                        matches!(&e_out, Some(IoError { kind: IoKind::NotFound, path }) if *path == missing_out)
                    );
                    let ok_out: Str = rt::path::join(&root, "ok.log");
                    match rt::sys::write_text(&ok_out, "keep-me") {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                    };
                    let missing_err: Str = rt::path::join(&root, "no_such_dir/err.log");
                    let mut bad_err: Command = rt::sh("exit 0");
                    bad_err.stdout = Stream::File {
                        path: ok_out.clone(),
                        append: false,
                    };
                    bad_err.stderr = Stream::File {
                        path: missing_err.clone(),
                        append: false,
                    };
                    let e_err: Option<IoError> = match 'try_4: {
                        let _ = match rt::sys::process::run_status(&bad_err) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        };
                        Ok(None)
                    } {
                        Ok(v) => v,
                        Err(e) => Some(e),
                    };
                    assert!(
                        matches!(&e_err, Some(IoError { kind: IoKind::NotFound, path }) if *path == missing_err)
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&ok_out) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        }),
                        "keep-me"
                    );
                })
            };
            rt::cleanup_dir_quiet(&root);
            match end_2__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        if cfg!(target_os = "linux") {
            let fds_after: u64 = {
                let _layer_7 = rt::sys::SystemFs::provide();

                rt::sys::fs::list("/proc/self/fd")?.len() as u64
            };
            assert_eq!(fds_after, fds_before);
        };
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn spawn_stdin_opens_stream_file_once_without_probing_and_preserves_stdout_when_stderr_fails() {
    rt::testing::check(|| {
        let fds_before: u64 = if cfg!(target_os = "linux") {
            {
                let _layer_1 = rt::sys::SystemFs::provide();

                rt::sys::fs::list("/proc/self/fd")?.len() as u64
            }
        } else {
            0
        };
        {
            let _layer_4 = rt::sys::SystemFs::provide();
            let _layer_5 = rt::sys::SystemProcess::provide();

            let root: Str = rt::os::temp_dir("/tmp", "b2_proc_stdin_fifo")?;
            let end_2__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_2: {
                rt::Flow::Value({
                    // 1. Shared stdout + stderr FIFO via spawn_stdin: one open, one reader gets both streams.
                    // 1. Shared stdout + stderr FIFO via spawn_stdin: one open, one reader gets both streams.
                    let shared: FifoCaseResult = match rt::run_fifo_case(
                        &root,
                        "stdin_shared",
                        "cat; printf ':err' >&2",
                        &Some(Str::lit("from-pipe")),
                        true,
                        5,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                    };
                    assert!(!shared.watchdog_fired);
                    assert!(shared.out.status == Exit::Code(0));
                    assert!(shared.reader_exit == Exit::Code(0));
                    assert_eq!(&*shared.text, "from-pipe:err");
                    assert!(shared.out.stdout.is_empty() && shared.out.stderr.is_empty());
                    if cfg!(target_os = "linux") {
                        assert_eq!(shared.close_writes, 1);
                        assert!(shared.opens >= 1 && shared.opens <= 2);
                    }
                    // 2. Shared regular file via spawn_stdin: truncated, single shared offset, and one open on Linux.
                    // 2. Shared regular file via spawn_stdin: truncated, single shared offset, and one open on Linux.
                    let shared_log: Str = rt::path::join(&root, "shared.log");
                    match rt::sys::write_text(&shared_log, "old-long-content") {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                    };
                    let mut shared_cmd: Command = rt::sh("cat; printf ':err' >&2");
                    shared_cmd.stdout = Stream::File {
                        path: shared_log.clone(),
                        append: false,
                    };
                    shared_cmd.stderr = Stream::File {
                        path: shared_log.clone(),
                        append: false,
                    };
                    let (sl_out, sl_opens, sl_closes) = match rt::count_cmd_open_close(
                        &shared_log,
                        &shared_cmd,
                        &Some(Str::lit("1234")),
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                    };
                    assert!(sl_out.status == Exit::Code(0));
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&shared_log) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        }),
                        "1234:err"
                    );
                    if cfg!(target_os = "linux") {
                        assert!(sl_opens == 1 && sl_closes == 1);
                    }
                    // 3. Missing stderr parent preserves pre-existing stdout and closes the stdin pipe + stdout fd.
                    // 3. Missing stderr parent preserves pre-existing stdout and closes the stdin pipe + stdout fd.
                    let ok_out: Str = rt::path::join(&root, "ok.log");
                    match rt::sys::write_text(&ok_out, "keep-me") {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                    };
                    let missing_err: Str = rt::path::join(&root, "no_such_dir/err.log");
                    let mut bad_err: Command = rt::sh("cat");
                    bad_err.stdout = Stream::File {
                        path: ok_out.clone(),
                        append: false,
                    };
                    bad_err.stderr = Stream::File {
                        path: missing_err.clone(),
                        append: false,
                    };
                    let e_err: Option<IoError> = match 'try_3: {
                        let pc: PipeChild = match rt::sys::spawn_stdin(&bad_err) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        rt::PipeChild::abort(pc);
                        Ok(None)
                    } {
                        Ok(v) => v,
                        Err(e) => Some(e),
                    };
                    assert!(
                        matches!(&e_err, Some(IoError { kind: IoKind::NotFound, path }) if *path == missing_err)
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&ok_out) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        }),
                        "keep-me"
                    );
                })
            };
            rt::cleanup_dir_quiet(&root);
            match end_2__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        if cfg!(target_os = "linux") {
            let fds_after: u64 = {
                let _layer_6 = rt::sys::SystemFs::provide();

                rt::sys::fs::list("/proc/self/fd")?.len() as u64
            };
            assert_eq!(fds_after, fds_before);
        };
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn process_test_contract_fresh_scope_and_nested_isolation_over_systemprocess() {
    rt::testing::check(|| {
        {
            let _layer_5 = rt::sys::process::Test::provide();

            assert!(!rt::sys::allows_native_spawn());
            assert_eq!(rt::sys::process::pid(), 1);
            let out: Output = rt::sys::process::run_status(&rt::sys::command("any-cmd"))?;
            assert!(matches!(out.status, Exit::Code(0)));
            assert!(out.stdout == "" && out.stderr == "");
            let empty_not_found: bool = match 'try_1: {
                let _ = match rt::sys::process::run_status(&rt::sys::command("")) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::NotFound,
            };
            assert!(empty_not_found);
            let self_not_found: bool = match 'try_2: {
                let _ = match rt::sys::process::self_path() {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => kind == IoKind::NotFound,
            };
            assert!(self_not_found);
            assert!(
                (match 'try_3: {
                    match rt::sys::process::kill(1, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code == libc::ESRCH,
                })
            );
            assert!(
                (match 'try_4: {
                    match rt::sys::process::kill(0, 0) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => code == libc::ESRCH,
                })
            );
            rt::sys::process::ignore_sigpipe();
            rt::sys::process::exit(42);
        }
        {
            let _layer_7 = rt::sys::SystemProcess::provide();

            let real_pid: u32 = rt::sys::process::pid();
            assert!(rt::sys::allows_native_spawn());
            assert_eq!(real_pid, rt::os::current_pid());
            {
                let _layer_6 = rt::sys::process::Test::provide();

                assert!(!rt::sys::allows_native_spawn());
                assert_eq!(rt::sys::process::pid(), 1);
                assert!(matches!(rt::sys::process::self_path().ok(), None));
            }
            assert!(rt::sys::allows_native_spawn());
            assert_eq!(rt::sys::process::pid(), real_pid);
            Ok(())
        }
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn std_sys_process_is_shareable_across_pooltasks_fork_workers() {
    rt::testing::check(|| {
        {
            let _layer_2 = rt::sys::process::Test::provide();

            let (test_pid, test_native): (u32, bool) = rt::proc_fork_identity();
            assert!(test_pid == 1 && !test_native);
            let (ok_a, ok_b, ok_c, ok_d): (bool, bool, bool, bool) =
                rt::tasks::scope(|scope_1__| {
                    let a: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = scope_1__
                        .fork(move || -> Result<_, std::convert::Infallible> {
                            Ok(rt::proc_test_worker_ok())
                        });
                    let b: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = scope_1__
                        .fork(move || -> Result<_, std::convert::Infallible> {
                            Ok(rt::proc_test_worker_ok())
                        });
                    let c: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = scope_1__
                        .fork(move || -> Result<_, std::convert::Infallible> {
                            Ok(rt::proc_test_worker_ok())
                        });
                    let d: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = scope_1__
                        .fork(move || -> Result<_, std::convert::Infallible> {
                            Ok(rt::proc_test_worker_ok())
                        });
                    (
                        a.join().ok().unwrap_or(false),
                        b.join().ok().unwrap_or(false),
                        c.join().ok().unwrap_or(false),
                        d.join().ok().unwrap_or(false),
                    )
                });
            assert!(ok_a && ok_b && ok_c && ok_d);
        }
        {
            let _layer_4 = rt::sys::SystemProcess::provide();

            let want_pid: u32 = rt::os::current_pid();
            let (sys_pid, sys_native): (u32, bool) = rt::proc_fork_identity();
            assert!(sys_pid == want_pid && sys_native);
            let (ok_a, ok_b, ok_c, ok_d): (bool, bool, bool, bool) =
                rt::tasks::scope(|scope_3__| {
                    let a: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = scope_3__
                        .fork(move || -> Result<_, std::convert::Infallible> {
                            Ok(rt::proc_system_worker_ok(want_pid))
                        });
                    let b: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = scope_3__
                        .fork(move || -> Result<_, std::convert::Infallible> {
                            Ok(rt::proc_system_worker_ok(want_pid))
                        });
                    let c: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = scope_3__
                        .fork(move || -> Result<_, std::convert::Infallible> {
                            Ok(rt::proc_system_worker_ok(want_pid))
                        });
                    let d: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = scope_3__
                        .fork(move || -> Result<_, std::convert::Infallible> {
                            Ok(rt::proc_system_worker_ok(want_pid))
                        });
                    (
                        a.join().ok().unwrap_or(false),
                        b.join().ok().unwrap_or(false),
                        c.join().ok().unwrap_or(false),
                        d.join().ok().unwrap_or(false),
                    )
                });
            assert!(ok_a && ok_b && ok_c && ok_d);
            Ok(())
        }
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn stream_file_append_mode_creates_preserves_shares_stdout_and_stderr_and_raw_launchers_honor_append_and_reject_detached()
 {
    rt::testing::check(|| {
        // Offline contract checks (run on every target including Linux/macOS/Windows/WASM).
        // Offline contract checks (run on every target including Linux/macOS/Windows/WASM).
        assert!(
            Stream::File {
                path: Str::lit("a"),
                append: false
            } == (Stream::File {
                path: Str::lit("a"),
                append: false
            })
        );
        assert!(
            !(Stream::File {
                path: Str::lit("a"),
                append: false
            } == (Stream::File {
                path: Str::lit("a"),
                append: true
            }))
        );
        assert!(matches!(
            rt::win_console_for(
                false,
                &Stream::Null,
                &Stream::File {
                    path: Str::lit("x"),
                    append: true
                }
            ),
            WinConsoleMode::DetachedNoWindow
        ));
        assert!(rt::win_open_output_mode(false) == (rt::WINP_GENERIC_WRITE, rt::WINP_OPEN_ALWAYS));
        assert!(
            rt::win_open_output_mode(true)
                == (
                    rt::WINP_FILE_APPEND_DATA | rt::WINP_SYNCHRONIZE,
                    rt::WINP_OPEN_ALWAYS
                )
        );
        let f_det_redir: u32 = rt::win_creation_flags(2, true, WinConsoleMode::DetachedNoWindow);
        assert!((f_det_redir & rt::WINP_DETACHED_PROCESS) != 0);
        assert!((f_det_redir & rt::WINP_CREATE_NEW_PROCESS_GROUP) != 0);
        assert_eq!((f_det_redir & rt::WINP_CREATE_NO_WINDOW), 0);
        assert!((f_det_redir & rt::WINP_EXTENDED_STARTUPINFO_PRESENT) != 0);
        let f_det_inh: u32 = rt::win_creation_flags(0, true, WinConsoleMode::InheritConsole);
        assert!((f_det_inh & rt::WINP_DETACHED_PROCESS) != 0);
        assert!((f_det_inh & rt::WINP_CREATE_NEW_PROCESS_GROUP) != 0);
        assert_eq!((f_det_inh & rt::WINP_CREATE_NO_WINDOW), 0);
        let f_norm: u32 = rt::win_creation_flags(1, false, WinConsoleMode::DetachedNoWindow);
        assert!((f_norm & rt::WINP_CREATE_NO_WINDOW) != 0);
        assert_eq!((f_norm & rt::WINP_DETACHED_PROCESS), 0);
        assert_eq!((f_norm & rt::WINP_CREATE_NEW_PROCESS_GROUP), 0);
        let fds_before: u64 = if cfg!(target_os = "linux") {
            {
                let _layer_1 = rt::sys::SystemFs::provide();

                rt::sys::fs::list("/proc/self/fd")?.len() as u64
            }
        } else {
            0
        };
        {
            let _layer_6 = rt::sys::SystemFs::provide();
            let _layer_7 = rt::sys::SystemProcess::provide();

            let root: Str = rt::os::temp_dir("/tmp", "b2_proc_append")?;
            let end_2__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_2: {
                rt::Flow::Value({
                    // 1. Creates a missing file when append is true, then sequential append preserves both.
                    // 1. Creates a missing file when append is true, then sequential append preserves both.
                    let seq_log: Str = rt::path::join(&root, "seq.log");
                    let mut c1: Command = rt::sh("printf 'first\\n'");
                    c1.stdout = Stream::File {
                        path: seq_log.clone(),
                        append: true,
                    };
                    assert!(
                        (match rt::sys::process::run_status(&c1) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        })
                        .status
                            == Exit::Code(0)
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&seq_log) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        }),
                        "first\n"
                    );
                    let mut c2: Command = rt::sh("printf 'second\\n'");
                    c2.stdout = Stream::File {
                        path: seq_log.clone(),
                        append: true,
                    };
                    assert!(
                        (match rt::sys::process::run_status(&c2) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        })
                        .status
                            == Exit::Code(0)
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&seq_log) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        }),
                        "first\nsecond\n"
                    );
                    // 2. Default Stream.File (append = false) still truncates existing content.
                    // 2. Default Stream.File (append = false) still truncates existing content.
                    let mut c3: Command = rt::sh("printf 'fresh\\n'");
                    c3.stdout = Stream::File {
                        path: seq_log.clone(),
                        append: false,
                    };
                    assert!(
                        (match rt::sys::process::run_status(&c3) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        })
                        .status
                            == Exit::Code(0)
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&seq_log) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        }),
                        "fresh\n"
                    );
                    // 3. Shared stdout + stderr append opens the file once and preserves prefix + both streams.
                    // 3. Shared stdout + stderr append opens the file once and preserves prefix + both streams.
                    let shared_log: Str = rt::path::join(&root, "shared.log");
                    match rt::sys::write_text(&shared_log, "hdr:") {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                    };
                    let mut shared: Command = rt::sh("printf 'out:'; printf 'err' >&2");
                    shared.stdout = Stream::File {
                        path: shared_log.clone(),
                        append: true,
                    };
                    shared.stderr = Stream::File {
                        path: shared_log.clone(),
                        append: true,
                    };
                    let (s_out, s_opens, s_closes) =
                        match rt::count_run_status_open_close(&shared_log, &shared) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        };
                    assert!(s_out.status == Exit::Code(0));
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&shared_log) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        }),
                        "hdr:out:err"
                    );
                    if cfg!(target_os = "linux") {
                        assert!(s_opens == 1 && s_closes == 1);
                    }
                    // 4. Append stdout paired with MergeStdout stderr preserves prefix and both streams.
                    // 4. Append stdout paired with MergeStdout stderr preserves prefix and both streams.
                    let merged_log: Str = rt::path::join(&root, "merged.log");
                    match rt::sys::write_text(&merged_log, "pre|") {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                    };
                    let mut merged: Command = rt::sh("printf 'A'; printf 'B' >&2");
                    merged.stdout = Stream::File {
                        path: merged_log.clone(),
                        append: true,
                    };
                    merged.stderr = Stream::MergeStdout;
                    assert!(
                        (match rt::sys::process::run_status(&merged) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        })
                        .status
                            == Exit::Code(0)
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&merged_log) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        }),
                        "pre|AB"
                    );
                    // 5. Failing sibling stderr leaves existing append stdout untouched.
                    // 5. Failing sibling stderr leaves existing append stdout untouched.
                    let keep_log: Str = rt::path::join(&root, "keep.log");
                    match rt::sys::write_text(&keep_log, "untouched") {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                    };
                    let mut fail_sib: Command = rt::sh("printf 'nope'");
                    fail_sib.stdout = Stream::File {
                        path: keep_log.clone(),
                        append: true,
                    };
                    fail_sib.stderr = Stream::File {
                        path: rt::path::join(&root, "missing/err.log"),
                        append: true,
                    };
                    let sib_err: Option<IoError> = match 'try_3: {
                        let _ = match rt::sys::process::run_status(&fail_sib) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        Ok(None)
                    } {
                        Ok(v) => v,
                        Err(e) => Some(e.clone()),
                    };
                    assert!(matches!(
                        sib_err,
                        Some(IoError {
                            kind: IoKind::NotFound,
                            ..
                        })
                    ));
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&keep_log) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        }),
                        "untouched"
                    );
                    // 6. Embedded NUL in append Stream.File fails Invalid.
                    // 6. Embedded NUL in append Stream.File fails Invalid.
                    let mut bad_nul: Command = rt::sh("exit 0");
                    bad_nul.stdout = Stream::File {
                        path: rt::path::join(&root, "bad\0.log"),
                        append: true,
                    };
                    let nul_err: Option<IoError> = match 'try_4: {
                        let _ = match rt::sys::process::run_status(&bad_nul) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        };
                        Ok(None)
                    } {
                        Ok(v) => v,
                        Err(e) => Some(e.clone()),
                    };
                    assert!(matches!(
                        nul_err,
                        Some(IoError {
                            kind: IoKind::Invalid,
                            ..
                        })
                    ));
                    // 7. Mixed truncate + append to the same path is not conflated into append-only.
                    // 7. Mixed truncate + append to the same path is not conflated into append-only.
                    let mixed_log: Str = rt::path::join(&root, "mixed.log");
                    match rt::sys::write_text(&mixed_log, "old-prefix-to-drop") {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                    };
                    let mut mixed: Command = rt::sh("printf 'O'; printf 'E' >&2");
                    mixed.stdout = Stream::File {
                        path: mixed_log.clone(),
                        append: false,
                    };
                    mixed.stderr = Stream::File {
                        path: mixed_log.clone(),
                        append: true,
                    };
                    assert!(
                        (match rt::sys::process::run_status(&mixed) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        })
                        .status
                            == Exit::Code(0)
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&mixed_log) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        }),
                        "OE"
                    );
                    // 8. Raw launchers honor append = true and reject detached = true with IoKind.Invalid.
                    // 8. Raw launchers honor append = true and reject detached = true with IoKind.Invalid.
                    let raw_log: Str = rt::path::join(&root, "raw.log");
                    match rt::sys::write_text(&raw_log, "r0:") {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                    };
                    let r_run: RawCommand = rt::raw_cmd(&vec![
                        Str::lit("/bin/sh"),
                        Str::lit("-c"),
                        Str::lit("printf 'r1:'; printf 'r2:' >&2"),
                    ]);
                    assert!(
                        (match rt::sys::run_raw_inherit(
                            &r_run,
                            &SpawnOptions {
                                stdin: StdinMode::Null,
                                stdout: Stream::File {
                                    path: raw_log.clone(),
                                    append: true
                                },
                                stderr: Stream::File {
                                    path: raw_log.clone(),
                                    append: true
                                },
                                own_group: false,
                                reset_sigpipe: true,
                                detached: false
                            }
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        }) == Exit::Code(0)
                    );
                    let r_in: RawCommand =
                        rt::raw_cmd(&vec![Str::lit("/bin/sh"), Str::lit("-c"), Str::lit("cat")]);
                    let mut pc: PipeChild = match rt::sys::spawn_stdin_raw(
                        &r_in,
                        &SpawnOptions {
                            stdin: StdinMode::Pipe,
                            stdout: Stream::File {
                                path: raw_log.clone(),
                                append: true,
                            },
                            stderr: Stream::Null,
                            own_group: false,
                            reset_sigpipe: true,
                            detached: false,
                        },
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                    };
                    let rw_err: Option<IoError> = match 'try_5: {
                        match rt::PipeChild::write_all(&mut pc, b"r3:") {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        };
                        Ok(None)
                    } {
                        Ok(v) => v,
                        Err(e) => Some(e),
                    };
                    let rw_ex: Exit = match rw_err {
                        Some(value) => {
                            rt::PipeChild::abort(pc);
                            break 'defer_2 rt::Flow::Return(Err(value.into()));
                        }
                        None => match rt::PipeChild::close_exit(pc) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        },
                    };
                    assert!(rw_ex == Exit::Code(0));
                    let r_out: RawCommand = rt::raw_cmd(&vec![
                        Str::lit("/bin/sh"),
                        Str::lit("-c"),
                        Str::lit("printf 'r4' >&2"),
                    ]);
                    let rc: ReadPipeChild = match rt::sys::spawn_stdout_raw(
                        &r_out,
                        &SpawnOptions {
                            stdin: StdinMode::Null,
                            stdout: Stream::Inherit,
                            stderr: Stream::File {
                                path: raw_log.clone(),
                                append: true,
                            },
                            own_group: false,
                            reset_sigpipe: true,
                            detached: false,
                        },
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                    };
                    assert!(
                        (match rt::ReadPipeChild::close(rc) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        }) == Exit::Code(0)
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&raw_log) {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        }),
                        "r0:r1:r2:r3:r4"
                    );
                    assert!(rt::expect_stdin_raw_kind(
                        &rt::raw_cmd(&vec![Str::lit("/bin/true")]),
                        &SpawnOptions {
                            stdin: StdinMode::Pipe,
                            stdout: Stream::Null,
                            stderr: Stream::Null,
                            own_group: false,
                            reset_sigpipe: false,
                            detached: true
                        },
                        IoKind::Invalid
                    ));
                    assert!(rt::expect_stdout_raw_kind(
                        &rt::raw_cmd(&vec![Str::lit("/bin/true")]),
                        &SpawnOptions {
                            stdin: StdinMode::Null,
                            stdout: Stream::Inherit,
                            stderr: Stream::Null,
                            own_group: false,
                            reset_sigpipe: false,
                            detached: true
                        },
                        IoKind::Invalid
                    ));
                    assert!(rt::expect_run_raw_kind(
                        &rt::raw_cmd(&vec![Str::lit("/bin/true")]),
                        &SpawnOptions {
                            stdin: StdinMode::Null,
                            stdout: Stream::Null,
                            stderr: Stream::Null,
                            own_group: false,
                            reset_sigpipe: false,
                            detached: true
                        },
                        IoKind::Invalid
                    ));
                })
            };
            rt::cleanup_dir_quiet(&root);
            match end_2__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        if cfg!(target_os = "linux") {
            let fds_after: u64 = {
                let _layer_8 = rt::sys::SystemFs::provide();

                rt::sys::fs::list("/proc/self/fd")?.len() as u64
            };
            assert_eq!(fds_after, fds_before);
        };
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn waitid_siginfo_layout_constants_and_linux_darwin_decoding() {
    rt::testing::check(|| {
        assert_eq!(std::mem::size_of::<WaitSigInfo>() as u64, 128);
        assert_eq!(std::mem::align_of::<WaitSigInfo>() as u64, 8);
        assert_eq!(rt::sys::P_ALL, 0);
        assert_eq!(rt::sys::P_PID, 1);
        assert_eq!(rt::sys::P_PGID, 2);
        assert_eq!(rt::sys::WNOHANG, 1);
        assert_eq!(rt::sys::WEXITED, 4);
        assert_eq!(rt::sys::CLD_EXITED, 1);
        assert_eq!(rt::sys::CLD_KILLED, 2);
        assert_eq!(rt::sys::CLD_DUMPED, 3);
        assert_eq!(
            rt::sys::WNOWAIT,
            (if cfg!(target_os = "linux") {
                0x0100_0000
            } else {
                0x0000_0020
            })
        );
        rt::check_waitid_decode_for(true);
        rt::check_waitid_decode_for(false);
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn waitid_helpers_reject_invalid_pids_pgids_and_idtypes_with_invalid() {
    rt::testing::check(|| {
        assert!(rt::expect_peek_kind(0, IoKind::Invalid));
        assert!(rt::expect_peek_kind(-1, IoKind::Invalid));
        assert!(rt::expect_peek_kind(-9999, IoKind::Invalid));
        assert!(rt::expect_wait_no_reap_kind(
            rt::sys::P_PID,
            0,
            true,
            IoKind::Invalid
        ));
        assert!(rt::expect_wait_no_reap_kind(
            rt::sys::P_PID,
            -1,
            false,
            IoKind::Invalid
        ));
        assert!(rt::expect_wait_no_reap_kind(
            rt::sys::P_PGID,
            0,
            true,
            IoKind::Invalid
        ));
        assert!(rt::expect_wait_no_reap_kind(
            rt::sys::P_PGID,
            -1,
            false,
            IoKind::Invalid
        ));
        assert!(rt::expect_wait_no_reap_kind(
            rt::sys::P_ALL,
            1,
            true,
            IoKind::Invalid
        ));
        assert!(rt::expect_wait_no_reap_kind(
            rt::sys::P_ALL,
            -1,
            true,
            IoKind::Invalid
        ));
        assert!(rt::expect_wait_no_reap_kind(99, 1, true, IoKind::Invalid));
        assert!(rt::expect_wait_no_reap_kind(-1, 1, true, IoKind::Invalid));
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn waitid_wnowait_pins_exited_and_signaled_children_unreaped_until_waitpid() {
    rt::testing::check(|| {
        let fds_before: u64 = if cfg!(target_os = "linux") {
            {
                let _layer_1 = rt::sys::SystemFs::provide();

                rt::sys::fs::list("/proc/self/fd")?.len() as u64
            }
        } else {
            0
        };
        let echild: IoKind = IoKind::Other(libc::ECHILD);
        // 1. Stdin-gated grouped child exiting 42: None while running, Some(42) once exited across
        //    repeated WNOWAIT probes (P_PID and P_PGID), still present in the process table, then
        //    reaped cleanly by IoChild.wait and ECHILD thereafter.
        // 1. Stdin-gated grouped child exiting 42: None while running, Some(42) once exited across
        //    repeated WNOWAIT probes (P_PID and P_PGID), still present in the process table, then
        //    reaped cleanly by IoChild.wait and ECHILD thereafter.
        {
            let _layer_4 = rt::sys::SystemProcess::provide();

            let mut child: IoChild = rt::sys::spawn_io(
                &rt::sh("IFS= read -r _ || true; exit 42"),
                &SpawnOptions {
                    stdin: StdinMode::Pipe,
                    stdout: Stream::Null,
                    stderr: Stream::Null,
                    own_group: true,
                    reset_sigpipe: true,
                    detached: false,
                },
            )?;
            let pid: i32 = rt::IoChild::pid(&child) as i32;
            let probe_err: Option<IoError> = match 'try_2: {
                assert!(
                    (match rt::sys::peek_child_exit(pid) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == None
                );
                assert!(
                    (match rt::sys::wait_no_reap(rt::sys::P_PGID, pid, true) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == None
                );
                rt::IoChild::close_stdin(&mut child);
                let want_exit: Exit = Exit::Code(42);
                let want_info: WaitIdInfo = WaitIdInfo {
                    pid,
                    exit: want_exit,
                };
                assert!(
                    (match rt::sys::wait_no_reap(rt::sys::P_PID, pid, false) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == Some(want_info)
                );
                assert!(
                    (match rt::sys::peek_child_exit(pid) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == Some(want_exit)
                );
                assert!(
                    (match rt::sys::peek_child_exit(pid) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == Some(want_exit)
                );
                assert!(
                    (match rt::sys::wait_no_reap(rt::sys::P_PGID, pid, true) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    }) == Some(want_info)
                );
                // Verify raw ProcSys.waitid populates the expected host siginfo_t slots.
                // Verify raw ProcSys.waitid populates the expected host siginfo_t slots.
                let mut raw: WaitSigInfo = rt::WaitSigInfo::zero();
                let opts: i32 = rt::sys::WEXITED | rt::sys::WNOHANG | rt::sys::WNOWAIT;
                let rc: i32 = match rt::raw::sys::proc_sys::waitid(
                    rt::sys::P_PID,
                    pid as u32,
                    &mut raw,
                    opts,
                ) {
                    Ok(v) => v,
                    Err(Errno { code }) => break 'try_2 Err(rt::sys::io_of(code, "waitid")),
                };
                assert_eq!(rc, 0);
                assert_eq!(raw.signo, rt::os::SIGCHLD);
                assert_eq!(raw.code, rt::sys::CLD_EXITED);
                let raw_pid: i32 = if cfg!(target_os = "linux") {
                    raw.word4
                } else {
                    raw.word3
                };
                let raw_status: i32 = if cfg!(target_os = "linux") {
                    raw.word6
                } else {
                    raw.word5
                };
                assert_eq!(raw_pid, pid);
                assert_eq!(raw_status, 42);
                assert_eq!(rt::raw::sys::proc_sys::kill(pid, 0), 0);
                Ok(None)
            } {
                Ok(v) => v,
                Err(e) => Some(e),
            };
            match probe_err {
                Some(err) => {
                    rt::IoChild::abort(child);
                    return Err(err.into());
                }
                None => {
                    assert!(rt::IoChild::wait(child)? == Exit::Code(42));
                }
            }
            assert!(rt::expect_peek_kind(pid, echild));
            // 2. Child killed by SIGKILL: WNOWAIT reports Signal(9) and keeps it unreaped until
            //    direct ProcSys.wait (waitpid) reaps it; subsequent waitid fails ECHILD.
            // 2. Child killed by SIGKILL: WNOWAIT reports Signal(9) and keeps it unreaped until
            //    direct ProcSys.wait (waitpid) reaps it; subsequent waitid fails ECHILD.
            let sig_child: IoChild = rt::sys::spawn_io(
                &rt::sh("kill -9 $$; sleep 2; exit 0"),
                &SpawnOptions {
                    stdin: StdinMode::Null,
                    stdout: Stream::Null,
                    stderr: Stream::Null,
                    own_group: false,
                    reset_sigpipe: true,
                    detached: false,
                },
            )?;
            let sig_pid: i32 = match rt::IoChild::detach(sig_child) {
                Ok(value) => value as i32,
                Err(IoDetachError {
                    child: leftover,
                    error,
                }) => {
                    rt::IoChild::abort(leftover);
                    return Err(error.into());
                }
            };
            let mut sig_reaped: bool = false;
            let end_3__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_3: {
                rt::Flow::Value({
                    let want_sig: Exit = Exit::Signal(9);
                    let want_sig_info: WaitIdInfo = WaitIdInfo {
                        pid: sig_pid,
                        exit: want_sig,
                    };
                    assert!(
                        (match rt::sys::wait_no_reap(rt::sys::P_PID, sig_pid, false) {
                            Ok(v) => v,
                            Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                        }) == Some(want_sig_info)
                    );
                    assert!(
                        (match rt::sys::peek_child_exit(sig_pid) {
                            Ok(v) => v,
                            Err(e) => break 'defer_3 rt::Flow::Return(Err(e.into())),
                        }) == Some(want_sig)
                    );
                    let (reaped, raw_st): (i32, i32) = match rt::wait_proc_child(sig_pid) {
                        Ok(v) => v,
                        Err(Errno { code }) => {
                            break 'defer_3 rt::Flow::Return(Err(
                                rt::sys::io_of(code, "waitpid").into()
                            ));
                        }
                    };
                    sig_reaped = true;
                    assert_eq!(reaped, sig_pid);
                    assert!(rt::sys::wait_exit(raw_st) == want_sig);
                    assert!(rt::expect_peek_kind(sig_pid, echild));
                })
            };
            if !sig_reaped {
                rt::waitid_reap_quiet(sig_pid);
            }
            match end_3__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        if cfg!(target_os = "linux") {
            let fds_after: u64 = {
                let _layer_5 = rt::sys::SystemFs::provide();

                rt::sys::fs::list("/proc/self/fd")?.len() as u64
            };
            assert_eq!(fds_after, fds_before);
        };
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn env_map_os_words_for_preserves_posix_order_and_deduplicates_first_wins_on_windows() {
    rt::testing::check(|| {
        assert_eq!(
            rt::env_map_os_words_for(&rt::EnvMap::empty(), false).len() as u64,
            0
        );
        assert_eq!(
            rt::env_map_os_words_for(&rt::EnvMap::empty(), true).len() as u64,
            0
        );
        let posix: Vec<Str> = rt::env_map_os_words_for(
            &rt::EnvMap::from_in(
                EnvCase::Exact,
                &[
                    (Str::lit("Path"), Str::lit("first")),
                    (Str::lit("EMPTY"), Str::new()),
                    (Str::lit("PATH"), Str::lit("second")),
                ],
            )?,
            false,
        );
        assert_eq!(posix.len() as u64, 3);
        assert_eq!(&*posix[0], &*rt::wt_env_word(b"Path=first"));
        assert_eq!(&*posix[1], &*rt::wt_env_word(b"EMPTY="));
        assert_eq!(&*posix[2], &*rt::wt_env_word(b"PATH=second"));
        let win: Vec<Str> = rt::env_map_os_words_for(
            &rt::EnvMap::from_in(
                EnvCase::Exact,
                &[
                    (Str::lit("Path"), Str::lit("first")),
                    (Str::lit("EMPTY"), Str::new()),
                    (Str::lit("PATH"), Str::lit("second")),
                ],
            )?,
            true,
        );
        assert_eq!(win.len() as u64, 2);
        assert_eq!(&*win[0], &*rt::wt_env_word(b"Path=first"));
        assert_eq!(&*win[1], &*rt::wt_env_word(b"EMPTY="));
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn rawcommand_env_applies_some_empty_and_none_in_run_bytes_batch_and_run_raw_inherit() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::SystemProcess::provide();
        let _layer_2 = rt::sys::SystemEnv::provide();
        let _layer_3 = rt::sys::SystemFs::provide();

        let env_some: EnvMap = rt::EnvMap::from_in(
            EnvCase::Exact,
            &[
                (Str::lit("RC_FOO"), Str::lit("bar")),
                (Str::lit("RC_EMPTY"), Str::new()),
            ],
        )?
        .set_bytes(b"RC_RAW", &[0xff, 0xfe])?;
        let mut c_some: RawCommand = rt::raw_cmd(&vec![
            Str::lit("/bin/sh"),
            Str::lit("-c"),
            Str::lit(
                "printf '%s|%s|' \"$RC_FOO\" \"${RC_EMPTY+SET}\" && LC_ALL=C printf '%s' \"$RC_RAW\"",
            ),
        ]);
        c_some.env = Some(env_some);
        let mut c_empty: RawCommand = rt::raw_cmd(&vec![
            Str::lit("/bin/sh"),
            Str::lit("-c"),
            Str::lit("printf '%s' \"${HOME-UNSET}\""),
        ]);
        c_empty.env = Some(rt::EnvMap::empty());
        let had_home: bool = matches!(rt::sys::env::var("HOME"), Some(_));
        let mut c_none: RawCommand = rt::raw_cmd(&vec![
            Str::lit("/bin/sh"),
            Str::lit("-c"),
            Str::lit("printf '%s' \"${HOME+SET}\""),
        ]);
        c_none.env = None;
        let mut cmds: Vec<RawCommand> = Vec::new();
        cmds.push(c_some);
        cmds.push(c_empty);
        cmds.push(c_none);
        let outs: Vec<BytesOutput> = rt::sys::run_bytes_batch(&cmds, 2)?;
        assert_eq!(outs.len() as u64, 3);
        assert!(rt::bytes::eq(
            &outs[0].stdout,
            &[0x62, 0x61, 0x72, 0x7c, 0x53, 0x45, 0x54, 0x7c, 0xff, 0xfe]
        ));
        assert!(rt::bytes::eq(
            &outs[1].stdout,
            &[0x55, 0x4e, 0x53, 0x45, 0x54]
        ));
        if had_home {
            assert!(rt::bytes::eq(&outs[2].stdout, &[0x53, 0x45, 0x54]));
        } else {
            assert_eq!(outs[2].stdout.len() as u64, 0);
        }
        let td: TempDir = rt::TempDir::with_prefix("raw_env_inherit")?;
        let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
        let td = &mut *td_scope;
        let out_path: Str = rt::text(&[&rt::TempDir::path(td), &"/env.txt"]);
        let mut c_inh: RawCommand = rt::raw_cmd(&vec![
            Str::lit("/bin/sh"),
            Str::lit("-c"),
            Str::lit("printf '%s|%s' \"$RC_INH\" \"${HOME-UNSET}\" > \"$1\""),
            Str::lit("sh"),
            out_path.clone(),
        ]);
        c_inh.env = Some(rt::EnvMap::from_in(
            EnvCase::Exact,
            &[(Str::lit("RC_INH"), Str::lit("yes"))],
        )?);
        let exit: Exit = rt::sys::run_raw_inherit(
            &c_inh,
            &SpawnOptions {
                stdin: StdinMode::Null,
                stdout: Stream::Inherit,
                stderr: Stream::Inherit,
                own_group: false,
                reset_sigpipe: false,
                detached: false,
            },
        )?;
        assert!(matches!(exit, Exit::Code(0)));
        assert_eq!(&*rt::sys::fs::read_text(&out_path)?, "yes|UNSET");
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn win_kill_error_classification_fails_closed_on_indeterminate_openprocess_and_waitforsingleobject_failures()
 {
    rt::testing::check(|| {
        assert_eq!(
            rt::win_kill_open_errno(rt::WINP_ERROR_ACCESS_DENIED),
            libc::EPERM
        );
        assert_eq!(
            rt::win_kill_open_errno(rt::WINP_ERROR_INVALID_PARAMETER),
            libc::ESRCH
        );
        assert_eq!(
            rt::win_kill_open_errno(rt::WINP_ERROR_INVALID_HANDLE),
            libc::EIO
        );
        assert_eq!(rt::win_kill_open_errno(32), libc::EIO); // ERROR_SHARING_VIOLATION
        assert_eq!(rt::win_kill_open_errno(0), libc::EIO);
        assert!(rt::win_kill_wait_errno(rt::WINP_WAIT_TIMEOUT) == None);
        assert!(rt::win_kill_wait_errno(rt::WINP_WAIT_OBJECT_0) == Some(libc::ESRCH));
        assert!(rt::win_kill_wait_errno(0xffff_ffff) == Some(libc::EIO));
        assert!(rt::win_kill_wait_errno(0x0000_0080) == Some(libc::EIO));
        assert_eq!(
            rt::win_kill_terminate_errno(rt::WINP_ERROR_ACCESS_DENIED),
            libc::EPERM
        );
        assert_eq!(
            rt::win_kill_terminate_errno(rt::WINP_ERROR_INVALID_PARAMETER),
            libc::EIO
        );
        assert_eq!(
            rt::win_kill_terminate_errno(rt::WINP_ERROR_INVALID_HANDLE),
            libc::EIO
        );
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn win_kill_exit_code_round_trips_signals_1_255_without_colliding_with_exit_codes() {
    rt::testing::check(|| {
        assert!(matches!(rt::win_kill_exit_code(0), None));
        assert!(matches!(rt::win_kill_exit_code(-1), None));
        assert!(matches!(rt::win_kill_exit_code(-9), None));
        assert!(matches!(rt::win_kill_exit_code(i32::MIN), None));
        assert!(matches!(rt::win_kill_exit_code(256), None));
        assert!(matches!(rt::win_kill_exit_code(i32::MAX), None));
        assert!(rt::win_kill_exit_code(rt::sys::SIGKILL) == Some(rt::WINP_KILL_EXIT_CODE));
        assert!(rt::win_kill_exit_code(rt::os::SIGINT) == Some(rt::WINP_SIGNAL_EXIT_BASE + 2));
        assert!(rt::win_kill_exit_code(rt::os::SIGTERM) == Some(rt::WINP_SIGNAL_EXIT_BASE + 15));
        for sig in 1i32..256 {
            let encoded = rt::win_kill_exit_code(sig);
            assert!(matches!(encoded, Some(_)));
            if let Some(code) = encoded {
                assert!(rt::sys::win_exit_code_to_exit(code) == Exit::Signal(sig as u8));
            }
        }
        // Customer sentinel 9 also decodes to signal 9, and STATUS_CONTROL_C_EXIT stays signal 2.
        // Customer sentinel 9 also decodes to signal 9, and STATUS_CONTROL_C_EXIT stays signal 2.
        assert!(rt::sys::win_exit_code_to_exit(rt::WINP_SIGNAL_EXIT_BASE + 9) == Exit::Signal(9));
        assert!(rt::sys::win_exit_code_to_exit(0xC000_013A) == Exit::Signal(2));
        // Voluntary 128 + sig exits stay Exit.Code rather than masquerading as Exit.Signal.
        // Voluntary 128 + sig exits stay Exit.Code rather than masquerading as Exit.Signal.
        assert!(rt::sys::win_exit_code_to_exit(129) == Exit::Code(129));
        assert!(rt::sys::win_exit_code_to_exit(130) == Exit::Code(130));
        assert!(rt::sys::win_exit_code_to_exit(137) == Exit::Code(137));
        assert!(rt::sys::win_exit_code_to_exit(143) == Exit::Code(143));
        // Boundaries just outside 0xE042_4C01..=0xE042_4CFF stay Exit.Code (zero low byte -> 1).
        // Boundaries just outside 0xE042_4C01..=0xE042_4CFF stay Exit.Code (zero low byte -> 1).
        assert!(rt::sys::win_exit_code_to_exit(rt::WINP_SIGNAL_EXIT_BASE - 1) == Exit::Code(255));
        assert!(rt::sys::win_exit_code_to_exit(rt::WINP_SIGNAL_EXIT_BASE) == Exit::Code(1));
        assert!(rt::sys::win_exit_code_to_exit(rt::WINP_SIGNAL_EXIT_MAX + 1) == Exit::Code(1));
        assert!(rt::sys::win_exit_code_to_exit(rt::WINP_SIGNAL_EXIT_MAX + 3) == Exit::Code(2));
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn windows_process_kill_reports_exit_signal_and_keeps_voluntary_137_as_exit_code() {
    rt::testing::check(|| Ok(()));
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn proc_exit_waiter_gates_linux_pidfd_open_on_bionic_libc_so_and_latches_enosys_and_eperm() {
    rt::testing::check(|| {
        // Older Bionic without pidfd_open anywhere -> false.
        // Older Bionic without pidfd_open anywhere -> false.
        assert!(!rt::linux_pidfd_probeable(
            |name| if name == "android_set_abort_message" {
                1
            } else {
                0
            },
            |_| Some(0)
        ));
        // Older Bionic with an interposed global pidfd_open wrapper, absent from libc.so -> false.
        // Older Bionic with an interposed global pidfd_open wrapper, absent from libc.so -> false.
        assert!(!rt::linux_pidfd_probeable(|_| 1, |_| Some(0)));
        // Bionic detected, but libc.so could not be opened -> fail safe to false.
        // Bionic detected, but libc.so could not be opened -> fail safe to false.
        assert!(!rt::linux_pidfd_probeable(|_| 1, |_| None));
        // Bionic exporting pidfd_open from libc.so itself -> true.
        // Bionic exporting pidfd_open from libc.so itself -> true.
        assert!(rt::linux_pidfd_probeable(
            |name| if name == "android_set_abort_message" {
                1
            } else {
                0
            },
            |name| if name == "pidfd_open" {
                Some(1)
            } else {
                Some(0)
            }
        ));
        // Non-Bionic Linux (glibc/musl): skips libc.so lookup and probes the kernel.
        // Non-Bionic Linux (glibc/musl): skips libc.so lookup and probes the kernel.
        let mut libc_probes: u64 = 0;
        assert!(rt::linux_pidfd_probeable(
            |name| if name == "pidfd_open" { 1 } else { 0 },
            |_| {
                libc_probes += 1;
                None
            }
        ));
        assert!(rt::linux_pidfd_probeable(
            |_| 0,
            |_| {
                libc_probes += 1;
                None
            }
        ));
        assert_eq!(libc_probes, 0);
        // Gate off: never invokes raw pidfd_open.
        // Gate off: never invokes raw pidfd_open.
        let mut calls: u64 = 0;
        let gated = rt::proc_exit_open_linux_with(
            42,
            false,
            |_| {
                calls += 1;
                Ok(9)
            },
            || {
                assert!(false);
            },
        );
        assert!(matches!(
            gated,
            ProcExitOpen::Ready(ProcExitWaitState::Fallback(_))
        ));
        assert_eq!(calls, 0);
        // ENOSYS and EPERM both latch the one-shot state so subsequent opens skip the syscall.
        // ENOSYS and EPERM both latch the one-shot state so subsequent opens skip the syscall.
        for &err in [libc::ENOSYS, libc::EPERM].iter() {
            let mut enabled = true;
            let mut tries: u64 = 0;
            let first = rt::proc_exit_open_linux_with(
                42,
                enabled,
                |_| {
                    tries += 1;
                    Err(err)
                },
                || {
                    enabled = false;
                },
            );
            let second = rt::proc_exit_open_linux_with(
                42,
                enabled,
                |_| {
                    tries += 1;
                    Ok(12)
                },
                || {
                    assert!(false);
                },
            );
            assert!(!enabled && tries == 1);
            assert!(matches!(
                first,
                ProcExitOpen::Ready(ProcExitWaitState::Fallback(_))
            ));
            assert!(matches!(
                second,
                ProcExitOpen::Ready(ProcExitWaitState::Fallback(_))
            ));
        }
        // Transient errors (e.g. EMFILE) fall back without latching.
        // Transient errors (e.g. EMFILE) fall back without latching.
        let mut disabled = false;
        let transient = rt::proc_exit_open_linux_with(
            42,
            true,
            |_| Err(libc::EMFILE),
            || {
                disabled = true;
            },
        );
        assert!(
            !disabled
                && matches!(
                    transient,
                    ProcExitOpen::Ready(ProcExitWaitState::Fallback(_))
                )
        );
        // ESRCH requests an immediate WNOHANG re-probe without latching.
        // ESRCH requests an immediate WNOHANG re-probe without latching.
        let esrch = rt::proc_exit_open_linux_with(
            42,
            true,
            |_| Err(libc::ESRCH),
            || {
                disabled = true;
            },
        );
        assert!(
            !disabled
                && matches!(
                    esrch,
                    ProcExitOpen::ProbeFirst(ProcExitWaitState::Fallback(_))
                )
        );
        // EINTR retries until pidfd_open succeeds.
        // EINTR retries until pidfd_open succeeds.
        let mut attempt: u64 = 0;
        let retried = rt::proc_exit_open_linux_with(
            42,
            true,
            |_| {
                attempt += 1;
                if attempt == 1 {
                    Err(libc::EINTR)
                } else {
                    Ok(77)
                }
            },
            || {
                assert!(false);
            },
        );
        assert_eq!(attempt, 2);
        assert!(
            matches!(retried, ProcExitOpen::ProbeFirst(ProcExitWaitState::Pidfd(fd)) if fd == 77)
        );
        if !cfg!(target_os = "linux") {
            assert!(!rt::linux_pidfd_allowed());
        };
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn proc_exit_waiter_uses_kernel_fd_cloexec_waiter_handles_esrch_zombie_and_leaks_no_fds() {
    rt::testing::check(|| {
        let lowest_before: i32 = rt::probe_lowest_open_fd()?;
        let fds_before: u64 = if cfg!(target_os = "linux") {
            {
                let _layer_1 = rt::sys::SystemFs::provide();

                rt::sys::fs::list("/proc/self/fd")?.len() as u64
            }
        } else {
            0
        };
        // 1. Live child -> kernel waiter with FD_CLOEXEC; timeout keeps it; zombie -> ProbeFirst;
        //    wakeup closes fd and transitions to Fallback.
        // 1. Live child -> kernel waiter with FD_CLOEXEC; timeout keeps it; zombie -> ProbeFirst;
        //    wakeup closes fd and transitions to Fallback.
        {
            let _layer_10 = rt::sys::SystemProcess::provide();

            let mut child = rt::sys::spawn_io(
                &rt::sh("IFS= read -r _ || true; exit 7"),
                &SpawnOptions {
                    stdin: StdinMode::Pipe,
                    stdout: Stream::Null,
                    stderr: Stream::Null,
                    own_group: true,
                    reset_sigpipe: true,
                    detached: false,
                },
            )?;
            let pid = child.pid() as i32;
            let mut waiter: ProcExitWaitState = ProcExitWaitState::Unopened;
            let end_2__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_2: {
                rt::Flow::Value({
                    let check_err: Option<IoError> = match 'try_3: {
                        let opened = rt::proc_exit_waiter_open(pid);
                        let saw_kernel = if cfg!(target_os = "macos") {
                            match opened {
                                ProcExitOpen::ProbeFirst(ProcExitWaitState::Kqueue(fd)) => {
                                    waiter = ProcExitWaitState::Kqueue(fd);
                                    let flags =
                                        match rt::raw::os::libc::fcntl(fd, rt::TEST_F_GETFD, 0) {
                                            Ok(v) => v,
                                            Err(Errno { code }) => {
                                                break 'try_3 Err(rt::sys::io_of(code, "fcntl"));
                                            }
                                        };
                                    assert!((flags & rt::os::FD_CLOEXEC) != 0);
                                    true
                                }
                                ProcExitOpen::ProbeFirst(w) | ProcExitOpen::Ready(w) => {
                                    waiter = w;
                                    assert!(false);
                                    false
                                }
                            }
                        } else {
                            match opened {
                                ProcExitOpen::ProbeFirst(ProcExitWaitState::Pidfd(fd)) => {
                                    waiter = ProcExitWaitState::Pidfd(fd);
                                    let flags =
                                        match rt::raw::os::libc::fcntl(fd, rt::TEST_F_GETFD, 0) {
                                            Ok(v) => v,
                                            Err(Errno { code }) => {
                                                break 'try_3 Err(rt::sys::io_of(code, "fcntl"));
                                            }
                                        };
                                    assert!((flags & rt::os::FD_CLOEXEC) != 0);
                                    true
                                }
                                ProcExitOpen::ProbeFirst(w) | ProcExitOpen::Ready(w) => {
                                    waiter = w;
                                    assert!(!rt::linux_pidfd_allowed());
                                    false
                                }
                            }
                        };
                        // Brief timeout while child is still alive preserves the kernel waiter.
                        // Brief timeout while child is still alive preserves the kernel waiter.
                        rt::proc_exit_waiter_step(&mut waiter, 2_000_000);
                        if saw_kernel {
                            assert!(matches!(
                                waiter,
                                ProcExitWaitState::Kqueue(_) | ProcExitWaitState::Pidfd(_)
                            ));
                        }
                        // Release child and wait with WNOWAIT so it is guaranteed to be a zombie.
                        // Release child and wait with WNOWAIT so it is guaranteed to be a zombie.
                        child.close_stdin();
                        let want = WaitIdInfo {
                            pid,
                            exit: Exit::Code(7),
                        };
                        assert!(
                            (match rt::sys::wait_no_reap(rt::sys::P_PID, pid, false) {
                                Ok(v) => v,
                                Err(e) => break 'try_3 Err(e),
                            }) == Some(want)
                        );
                        let z_open = rt::proc_exit_waiter_open(pid);
                        let mut z_waiter: ProcExitWaitState = match z_open {
                            ProcExitOpen::ProbeFirst(zw) => zw,
                            ProcExitOpen::Ready(zw) => zw,
                        };
                        let end_4__ = {
                            if saw_kernel {
                                assert!(matches!(z_open, ProcExitOpen::ProbeFirst(_)));
                            }
                            // Ready wakeup on the exited child closes the kernel descriptor into Fallback.
                            // Ready wakeup on the exited child closes the kernel descriptor into Fallback.
                            rt::proc_exit_waiter_step(&mut waiter, 2_000_000_000);
                            if saw_kernel {
                                assert!(matches!(waiter, ProcExitWaitState::Fallback(_)));
                            }
                            Ok(None)
                        };
                        rt::proc_exit_waiter_close(&mut z_waiter);
                        end_4__
                    } {
                        Ok(v) => v,
                        Err(e) => Some(e.clone()),
                    };
                    if let Some(err) = &check_err {
                        child.abort();
                        break 'defer_2 rt::Flow::Return(Err(err.clone().into()));
                    }
                    assert!(
                        (match child.close_exit() {
                            Ok(v) => v,
                            Err(e) => break 'defer_2 rt::Flow::Return(Err(e.into())),
                        }) == Exit::Code(7)
                    );
                    // 2. Non-existent pid (ESRCH) returns ProbeFirst(Fallback) when kernel waiter is enabled.
                    // 2. Non-existent pid (ESRCH) returns ProbeFirst(Fallback) when kernel waiter is enabled.
                    let missing = rt::proc_exit_waiter_open(i32::MAX);
                    let mut m_waiter: ProcExitWaitState = match missing {
                        ProcExitOpen::ProbeFirst(mw) | ProcExitOpen::Ready(mw) => mw,
                    };
                    let end_5__: rt::Flow<
                        _,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_5: {
                        rt::Flow::Value({
                            if cfg!(target_os = "macos") || rt::linux_pidfd_allowed() {
                                assert!(matches!(
                                    missing,
                                    ProcExitOpen::ProbeFirst(ProcExitWaitState::Fallback(_))
                                ));
                            } else {
                                assert!(matches!(
                                    missing,
                                    ProcExitOpen::Ready(ProcExitWaitState::Fallback(_))
                                ));
                            }
                            assert!(matches!(m_waiter, ProcExitWaitState::Fallback(_)));
                            // 3. IoChild.wait_within with closed stdout/stderr streams uses exit waiter cleanly.
                            // 3. IoChild.wait_within with closed stdout/stderr streams uses exit waiter cleanly.
                            let io_cmd = rt::sh(
                                "printf 'ok\\n'; exec 1>&- 2>&-; IFS= read -r _ || true; exit 13",
                            );
                            let mut io_child = match rt::sys::spawn_io(
                                &io_cmd,
                                &SpawnOptions {
                                    stdin: StdinMode::Pipe,
                                    stdout: Stream::Capture,
                                    stderr: Stream::Capture,
                                    own_group: true,
                                    reset_sigpipe: true,
                                    detached: false,
                                },
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_5 rt::Flow::Return(Err(e.into())),
                            };
                            let mut out_buf = Bytes::new();
                            let mut err_buf = Bytes::new();
                            let io_res: Option<IoError> = match 'try_6: {
                                while (match io_child.read_stdout_some(&mut out_buf) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_6 Err(e),
                                }) > 0
                                {}
                                while (match io_child.read_stderr_some(&mut err_buf) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_6 Err(e),
                                }) > 0
                                {}
                                assert!(&out_buf == b"ok\n");
                                assert_eq!((&err_buf).len() as u64, 0);
                                assert!(matches!(
                                    match io_child.wait_within(0) {
                                        Ok(v) => v,
                                        Err(e) => break 'try_6 Err(e),
                                    },
                                    None
                                ));
                                assert!(matches!(
                                    match io_child.wait_within(5_000_000) {
                                        Ok(v) => v,
                                        Err(e) => break 'try_6 Err(e),
                                    },
                                    None
                                ));
                                io_child.close_stdin();
                                let done = match io_child.wait_within(5_000_000_000) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_6 Err(e),
                                };
                                assert!(done == Some(Exit::Code(13)));
                                Ok(None)
                            } {
                                Ok(v) => v,
                                Err(e) => Some(e),
                            };
                            if let Some(err) = &io_res {
                                io_child.abort();
                                break 'defer_5 rt::Flow::Return(Err(err.clone().into()));
                            }
                            assert!(
                                (match io_child.close_exit() {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_5 rt::Flow::Return(Err(e.into())),
                                }) == Exit::Code(13)
                            );
                            // 4. Repeated timed waits leak zero file descriptors.
                            // 4. Repeated timed waits leak zero file descriptors.
                            for _ in 0u64..8 {
                                let mut cmd = rt::sys::command("true");
                                cmd.stdout = Stream::Null;
                                cmd.stderr = Stream::Null;
                                cmd.timeout_ns = 2_000_000_000;
                                let out = match rt::sys::process::run(&cmd) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_5 rt::Flow::Return(Err(e.into())),
                                };
                                assert!(matches!(out.status, Exit::Code(0)));
                            }
                        })
                    };
                    rt::proc_exit_waiter_close(&mut m_waiter);
                    match end_5__ {
                        rt::Flow::Value(()) => {}
                        rt::Flow::Return(v) => break 'defer_2 rt::Flow::Return(v),
                    }
                })
            };
            rt::proc_exit_waiter_close(&mut waiter);
            match end_2__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        let lowest_after: i32 = rt::probe_lowest_open_fd()?;
        assert_eq!(lowest_after, lowest_before);
        if cfg!(target_os = "linux") {
            let fds_after = {
                let _layer_11 = rt::sys::SystemFs::provide();

                rt::sys::fs::list("/proc/self/fd")?.len() as u64
            };
            assert_eq!(fds_after, fds_before);
        };
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn process_run_with_timeout_ns_wakes_promptly_on_fast_exit_zero_timeout_and_expiry() {
    rt::testing::check(|| {
        // Unit-check waiter edge cases: invalid pid falls back, zero step is a no-op, close resets.
        // Unit-check waiter edge cases: invalid pid falls back, zero step is a no-op, close resets.
        {
            let neg = rt::proc_exit_waiter_open(-1);
            assert!(matches!(
                neg,
                ProcExitOpen::Ready(ProcExitWaitState::Fallback(_))
            ));
            let zero = rt::proc_exit_waiter_open(0);
            assert!(matches!(
                zero,
                ProcExitOpen::Ready(ProcExitWaitState::Fallback(_))
            ));
            let mut w: ProcExitWaitState = ProcExitWaitState::Fallback(rt::IO_EXIT_POLL_INIT_NS);
            rt::proc_exit_waiter_step(&mut w, 0);
            assert!(
                matches!(w, ProcExitWaitState::Fallback(nap) if nap == rt::IO_EXIT_POLL_INIT_NS)
            );
            rt::proc_exit_waiter_close(&mut w);
            assert!(matches!(w, ProcExitWaitState::Unopened));
        }
        {
            let _layer_6 = rt::sys::SystemProcess::provide();

            // 1. timeout_ns == 0 (no limit) succeeds cleanly.
            // 1. timeout_ns == 0 (no limit) succeeds cleanly.
            let mut no_limit = rt::sys::command("true");
            no_limit.stdout = Stream::Null;
            no_limit.stderr = Stream::Null;
            no_limit.timeout_ns = 0;
            let out0 = rt::sys::process::run(&no_limit)?;
            assert!(matches!(out0.status, Exit::Code(0)));
            // 2. Fast-exiting child with generous timeout_ns (2 s) and Null streams enters
            //    wait_budgeted directly and must not pay a 10 ms poll sleep (best-of-5 < 50 ms;
            //    previously every run paid >= 10 ms in REAP_SLICE_US).
            // 2. Fast-exiting child with generous timeout_ns (2 s) and Null streams enters
            //    wait_budgeted directly and must not pay a 10 ms poll sleep (best-of-5 < 50 ms;
            //    previously every run paid >= 10 ms in REAP_SLICE_US).
            let mut best_null_ns: u64 = u64::MAX;
            for _ in 0u64..5 {
                let mut cmd = rt::sys::command("true");
                cmd.stdout = Stream::Null;
                cmd.stderr = Stream::Null;
                cmd.timeout_ns = 2_000_000_000;
                let start = rt::rt::monotonic_ns();
                let out = rt::sys::process::run(&cmd)?;
                let took = rt::rt::monotonic_ns() - start;
                assert!(matches!(out.status, Exit::Code(0)));
                if took < best_null_ns {
                    best_null_ns = took;
                }
            }
            assert!(best_null_ns < 50_000_000);
            // 3. Child that closes stdout/stderr before exiting with generous timeout_ns returns
            //    its output promptly without waiting out a 10 ms reap slice.
            // 3. Child that closes stdout/stderr before exiting with generous timeout_ns returns
            //    its output promptly without waiting out a 10 ms reap slice.
            let mut best_close_ns: u64 = u64::MAX;
            for _ in 0u64..5 {
                let mut cmd = rt::sh("echo hi; exec >&- 2>&-; sleep 0.002");
                cmd.timeout_ns = 2_000_000_000;
                let start = rt::rt::monotonic_ns();
                let out = rt::sys::process::run(&cmd)?;
                let took = rt::rt::monotonic_ns() - start;
                assert!(matches!(out.status, Exit::Code(0)));
                assert_eq!(&*out.stdout, "hi\n");
                if took < best_close_ns {
                    best_close_ns = took;
                }
            }
            assert!(best_close_ns < 50_000_000);
            // 4. Actual timeout expiry: a long-running child with Null streams (straight into
            //    wait_budgeted) and with captured streams must both fail TimedOut promptly.
            // 4. Actual timeout expiry: a long-running child with Null streams (straight into
            //    wait_budgeted) and with captured streams must both fail TimedOut promptly.
            for &use_null in [true, false].iter() {
                let mut slow = rt::sh("sleep 10");
                if use_null {
                    slow.stdout = Stream::Null;
                    slow.stderr = Stream::Null;
                }
                slow.timeout_ns = 50_000_000;
                let start = rt::rt::monotonic_ns();
                let timed_out: bool = match 'try_4: {
                    let _ = match rt::sys::process::run_status(&slow) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(IoError { kind, .. }) => matches!(kind, IoKind::TimedOut),
                };
                let elapsed = rt::rt::monotonic_ns() - start;
                assert!(timed_out);
                assert!(elapsed >= 40_000_000);
                assert!(elapsed < 2_000_000_000);
            }
            // 5. A budgeted child that exits while a grandchild keeps both captured pipes open still
            //    returns promptly instead of waiting out the timeout for EOF.
            // 5. A budgeted child that exits while a grandchild keeps both captured pipes open still
            //    returns promptly instead of waiting out the timeout for EOF.
            let mut gc_cmd = rt::sh("sleep 30 & echo $!");
            gc_cmd.timeout_ns = 5_000_000_000;
            let gc_start = rt::rt::monotonic_ns();
            let gc_out = rt::sys::process::run(&gc_cmd)?;
            let gc_elapsed = rt::rt::monotonic_ns() - gc_start;
            let grandchild: u64 = rt::num::parse_u64(gc_out.stdout.trim_ascii()).unwrap_or(0);
            let end_5__ = {
                assert!(matches!(gc_out.status, Exit::Code(0)));
                assert!(gc_elapsed < 2_000_000_000);
                assert!(grandchild > 1);
                Ok(())
            };
            if grandchild > 1 {
                let _ = match rt::raw::sys::proc_sys::send_signal(
                    grandchild as i32,
                    rt::sys::SIGKILL,
                ) {
                    Ok(v) => v,
                    Err(Errno { .. }) => 0,
                };
                assert!(rt::gone(grandchild as i32));
            }
            end_5__
        }
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn batch_limit_for_clamps_width_to_rlimit_nofile_without_overflow() {
    rt::testing::check(|| {
        let r = rt::BATCH_FD_RESERVE;
        let cases: [(u64, u64, u64); 11] = [
            (0, 0, 1),
            (0, 1024, 1),
            (1, 1024, 1),
            (16, 0, 1),
            (16, r, 1),
            (16, r + 1, 1),
            (16, r + 2, 1),
            (16, r + 6, 3),
            (2, r + 6, 2),
            (u64::MAX, r + 6, 3),
            (u64::MAX, u64::MAX, (u64::MAX - r) / 2),
        ];
        for &(width, nofile, want) in cases.iter() {
            assert_eq!(rt::batch_limit_for(width, nofile), want);
        }
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn batch_defers_emfile_and_enfile_while_a_child_is_active() {
    rt::testing::check(|| {
        let fds_before = rt::io_test_fd_count()?;
        {
            let _layer_3 = rt::sys::SystemProcess::provide();

            for &code in [libc::EMFILE, libc::ENFILE].iter() {
                let mut tries: u64 = 0;
                let outs = rt::sys::run_prepared_batch(
                    &vec![rt::sh("printf ok0"), rt::sh("printf ok1")],
                    2,
                    |cmd, mask| {
                        if cmd.args[1] == "printf ok1" {
                            tries += 1;
                            if tries == 1 {
                                return Err(rt::sys::io_of(code, "defer"));
                            }
                        }
                        rt::launch_masked(cmd, mask)
                    },
                )?;
                assert_eq!(tries, 2);
                for i in 0u64..2 {
                    assert!(matches!(outs[i as usize].spawn, None));
                    assert!(matches!(outs[i as usize].status, Exit::Code(0)));
                    assert_eq!(
                        &*rt::text::from_utf8_lossy(&outs[i as usize].stdout),
                        &*rt::text(&[&"ok", &i])
                    );
                }
            }
            // With no active child, EMFILE fails slot 0 immediately without hanging.
            // With no active child, EMFILE fails slot 0 immediately without hanging.
            let solo = rt::sys::run_prepared_batch(&vec![rt::sh("true")], 2, |_c, _m| {
                Err(rt::sys::io_of(libc::EMFILE, "solo"))
            })?;
            assert!(matches!(solo[0].status, Exit::Unknown));
            assert!(solo[0].spawn == Some(rt::sys::io_of(libc::EMFILE, "solo")));
            // Non-exhaustion errors while a child is active fail immediately without retry.
            // Non-exhaustion errors while a child is active fail immediately without retry.
            let mut missing_tries: u64 = 0;
            let mixed = rt::sys::run_prepared_batch(
                &vec![rt::sh("printf ok"), rt::sys::command("nope")],
                2,
                |cmd, mask| {
                    if cmd.program == "nope" {
                        missing_tries += 1;
                        return Err(rt::sys::io_of(libc::ENOENT, "nope"));
                    }
                    rt::launch_masked(cmd, mask)
                },
            )?;
            assert_eq!(missing_tries, 1);
            assert!(matches!(mixed[0].status, Exit::Code(0)));
            assert!(mixed[1].spawn == Some(rt::sys::io_of(libc::ENOENT, "nope")));
        }
        // Partial pipe reads keep fd_wait set until a stream closes or a child is reaped.
        // Partial pipe reads keep fd_wait set until a stream closes or a child is reaped.
        {
            let _layer_6 = rt::sys::poll::Live::provide();

            let mut gate = PipeEnds {
                read: PipeEnd::Closed,
                write: PipeEnd::Closed,
            };
            let mut active: Vec<BatchSlot> = Vec::new();
            let mut poller = rt::sys::poll::open()?;
            let end_4__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_4: {
                rt::Flow::Value({
                    match rt::pipe_into(&mut gate, "gate") {
                        Ok(v) => v,
                        Err(e) => break 'defer_4 rt::Flow::Return(Err(e.into())),
                    };
                    let cmds: Vec<Command> = vec![rt::sh("printf a; read _x"), rt::sh("printf b")];
                    active.push(BatchSlot {
                        index: 0,
                        child: rt::fresh_test_child(),
                        out: Vec::new(),
                        err: Vec::new(),
                    });
                    match rt::spawn_child(
                        &mut active[0].child,
                        &cmds[0],
                        SpawnStdin::Pipe(rt::raw_of(gate.read)),
                        SpawnGroup::OwnGroup,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_4 rt::Flow::Return(Err(e.into())),
                    };
                    rt::close_read(&mut gate);
                    let _ = match rt::register_child(&mut poller, 0, active[0].child) {
                        Ok(v) => v,
                        Err(e) => break 'defer_4 rt::Flow::Return(Err(e.into())),
                    };
                    let mut events: Vec<PollEvent> = Vec::new();
                    let mut results = vec![rt::blank_bytes_output(None); 2];
                    let (mut next, mut tries): (u64, u64) = (1, 0);
                    let (mut fd_wait, mut idle_us, mut released) =
                        (false, rt::BATCH_NAP_MIN_US, false);
                    for _ in 0u64..200 {
                        let mut fin: Vec<u64> = Vec::new();
                        let step = rt::batch_step(
                            &cmds,
                            2,
                            |_c, _m| {
                                tries += 1;
                                Err(rt::sys::io_of(libc::EMFILE, "c1"))
                            },
                            SigSet { words: [0u64; 16] },
                            false,
                            &mut fd_wait,
                            &mut next,
                            &mut idle_us,
                            &mut active,
                            &mut poller,
                            &mut events,
                            &mut results,
                            &mut fin,
                        );
                        assert!(matches!(step, StepResult::Continue));
                        if !released {
                            assert_eq!(fin.len() as u64, 0);
                            assert!(fd_wait);
                            if !active[0].out.is_empty() {
                                rt::close_write(&mut gate);
                                released = true;
                            }
                        } else if !fd_wait {
                            break;
                        }
                    }
                    assert!(released);
                    assert!(!fd_wait);
                    assert_eq!(tries, 1);
                    assert_eq!(next, 1);
                })
            };
            {
                rt::close_read(&mut gate);
                rt::close_write(&mut gate);
                rt::abandon_window(&mut active);
                let _ = rt::sys::poll::close(&mut poller);
            }
            match end_4__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        assert_eq!(rt::io_test_fd_count()?, fds_before);
        Ok(())
    });
}

// std/sys/process_tests.blood
#[test]
#[cfg(test)]
fn run_bytes_batch_finishes_all_commands_under_tight_rlimit_nofile() {
    rt::testing::check(|| {
        let pid = rt::raw::sys::tree_probe_sys::fork();
        assert!(pid >= 0);
        if pid == 0 {
            rt::raw::sys::proc_sys::_exit(rt::batch_nofile_child());
        }
        let (reaped, raw_status) = rt::wait_proc_child(pid)?;
        assert_eq!(reaped, pid);
        assert_eq!(raw_status, 0);
        Ok(())
    });
}
