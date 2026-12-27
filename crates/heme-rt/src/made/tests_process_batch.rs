//! Translated from `std.tests.process_batch`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/process_batch_tests.blood
#[test]
#[cfg(test)]
fn run_batch_runs_16_children_four_at_a_time_and_answers_in_input_order() {
    rt::testing::check(|| {
        let mut cmds: Vec<Command> = Vec::new();
        for i in 0u64..16 {
            let code: u64 = i % 3;
            cmds.push(rt::process_batch_tests::sh(&rt::text(&[
                &"echo out",
                &i,
                &"; echo err",
                &i,
                &" 1>&2; exit ",
                &code,
            ])));
        }
        let outs: Vec<Output> = {
            let _layer_2 = rt::sys::SystemProcess::provide();

            rt::sys::run_batch(&cmds, 4)?
        };
        assert_eq!(outs.len() as u64, 16);
        for i in 0u64..16 {
            assert_eq!(&*outs[i as usize].stdout, &*rt::text(&[&"out", &i, &"\n"]));
            assert_eq!(&*outs[i as usize].stderr, &*rt::text(&[&"err", &i, &"\n"]));
            match outs[i as usize].status {
                Exit::Code(code) => {
                    assert_eq!(code as u64, i % 3);
                }
                _ => {
                    assert!(false);
                }
            }
        }
        Ok(())
    });
}

// std/process_batch_tests.blood
#[test]
#[cfg(test)]
fn run_batch_runs_16_children_at_once() {
    rt::testing::check(|| {
        let mut cmds: Vec<Command> = Vec::new();
        for i in 0u64..16 {
            cmds.push(rt::process_batch_tests::sh(&rt::text(&[
                &"sleep 0.3; echo ",
                &i,
            ])));
        }
        let started: u64 = rt::rt::monotonic_ns();
        let outs: Vec<Output> = {
            let _layer_2 = rt::sys::SystemProcess::provide();

            rt::sys::run_batch(&cmds, 16)?
        };
        let spent: u64 = rt::rt::monotonic_ns() - started;
        assert_eq!(outs.len() as u64, 16);
        assert_eq!(&*outs[15].stdout, "15\n");
        assert!(spent < 3000000000);
        Ok(())
    });
}

// std/process_batch_tests.blood
#[test]
#[cfg(test)]
fn run_batch_reports_a_sigkilled_child_as_exit_signal_never_as_success() {
    rt::testing::check(|| {
        let mut cmds: Vec<Command> = Vec::new();
        cmds.push(rt::process_batch_tests::sh("exit 0"));
        cmds.push(rt::process_batch_tests::sh("kill -9 $$"));
        let outs: Vec<Output> = {
            let _layer_1 = rt::sys::SystemProcess::provide();

            rt::sys::run_batch(&cmds, 2)?
        };
        match outs[0].status {
            Exit::Code(code) => {
                assert_eq!(code, 0);
            }
            _ => {
                assert!(false);
            }
        }
        match outs[1].status {
            Exit::Signal(number) => {
                {
                    assert_eq!(number, 9);
                };
                Ok(())
            }
            _ => {
                {
                    assert!(false);
                };
                Ok(())
            }
        }
    });
}

// std/process_batch_tests.blood
#[test]
#[cfg(test)]
fn run_batch_kills_a_child_past_its_budget_and_reports_the_signal() {
    rt::testing::check(|| {
        let mut slow: Command = rt::sys::command("/bin/sleep");
        rt::sys::arg(&mut slow, "30");
        rt::sys::timeout(&mut slow, 300000000);
        let mut cmds: Vec<Command> = Vec::new();
        cmds.push(slow);
        let started: u64 = rt::rt::monotonic_ns();
        let outs: Vec<Output> = {
            let _layer_1 = rt::sys::SystemProcess::provide();

            rt::sys::run_batch(&cmds, 1)?
        };
        assert!(rt::rt::monotonic_ns() - started < 10000000000);
        match outs[0].status {
            Exit::Signal(number) => {
                {
                    assert_eq!(number, 9);
                };
                Ok(())
            }
            _ => {
                {
                    assert!(false);
                };
                Ok(())
            }
        }
    });
}

// std/process_batch_tests.blood
#[test]
#[cfg(test)]
fn run_batch_each_reports_a_command_that_cannot_start_and_still_fills_every_slot() {
    rt::testing::check(|| {
        let mut cmds: Vec<Command> = Vec::new();
        cmds.push(rt::process_batch_tests::sh("echo one"));
        cmds.push(rt::sys::command("/no-such-dir/b2-batch-missing"));
        let mut out: Vec<Output> = Vec::new();
        let mut p: BatchProgress = rt::sys::batch_progress();
        let answer: Option<IoError> = {
            let _layer_1 = rt::sys::SystemProcess::provide();

            rt::sys::run_batch_each(
                &cmds,
                2,
                &mut out,
                &mut p,
                |cur: &BatchProgress, _o: &Output| {
                    cur.completed <= cur.total && cur.order.len() as u64 == cur.completed
                },
            )
        };
        // Both slots are answered, the one that never started included: it read `Exit.Unknown` in the
        // callback like any other, so its index is in `order` and its output sits beside its sibling's.
        // Both slots are answered, the one that never started included: it read `Exit.Unknown` in the
        // callback like any other, so its index is in `order` and its output sits beside its sibling's.
        assert_eq!(out.len() as u64, 2);
        match out[0].status {
            Exit::Code(code) => {
                assert_eq!(code, 0);
            }
            _ => {
                assert!(false);
            }
        }
        assert_eq!(&*out[0].stdout, "one\n");
        assert!(matches!(out[1].status, Exit::Unknown));
        assert_eq!(&*out[1].stdout, "");
        assert_eq!(p.total, 2);
        assert_eq!(p.completed, 2);
        assert_eq!(p.order.len() as u64, 2);
        assert_eq!(p.order[0] + p.order[1], 1);
        assert_eq!(p.failed, 1);
        assert!(!p.stopped_early);
        // The failed slot's error is still the run's answer, answered after the batch ran.
        // The failed slot's error is still the run's answer, answered after the batch ran.
        match answer {
            Some(value) => {
                {
                    assert!(value.kind == IoKind::NotFound);
                };
                Ok(())
            }
            None => {
                {
                    assert!(false);
                };
                Ok(())
            }
        }
    });
}

// std/process_batch_tests.blood
#[test]
#[cfg(test)]
fn run_batch_each_stops_before_launching_the_next_command_after_a_spawn_failure() {
    rt::testing::check(|| {
        // A command that cannot start is a finished slot, not a window fault: its `on_done` runs
        // before the next queued command launches, so a fail-fast callback keeps a missing program
        // from spending a neighbour's run. Serial width puts the two slots in that order.
        // A command that cannot start is a finished slot, not a window fault: its `on_done` runs
        // before the next queued command launches, so a fail-fast callback keeps a missing program
        // from spending a neighbour's run. Serial width puts the two slots in that order.
        {
            let _layer_2 = rt::sys::SystemFs::provide();
            let _layer_3 = rt::sys::SystemProcess::provide();

            let dir: Str = rt::os::temp_dir("/tmp", "b2_batch_fail_fast")?;
            let end_1__ = 'defer_1: {
                let marker: Str = rt::path::join(&dir, "should-not-run");
                let mut script: Str = Str::lit("printf x > ");
                script.push_str(&marker);
                let cmds: Vec<Command> = vec![
                    rt::sys::command("/no-such-dir/b2-batch-missing"),
                    rt::process_batch_tests::sh(&script),
                ];
                let mut out: Vec<Output> = Vec::new();
                let mut p: BatchProgress = rt::sys::batch_progress();
                let answer: Option<IoError> = rt::sys::run_batch_each(
                    &cmds,
                    1,
                    &mut out,
                    &mut p,
                    |cur: &BatchProgress, _o: &Output| cur.failed == 0,
                );
                // The failed slot is reported and stops the batch before its neighbour could start.
                // The failed slot is reported and stops the batch before its neighbour could start.
                assert_eq!(out.len() as u64, 2);
                assert!(matches!(out[1].status, Exit::Unknown));
                assert_eq!(&*out[1].stdout, "");
                assert_eq!(p.total, 2);
                assert_eq!(p.completed, 1);
                assert_eq!(p.failed, 1);
                assert!(p.stopped_early);
                assert!(p.order.len() == 1 && p.order[0] == 0);
                assert!(
                    !(match rt::sys::fs::exists(&marker) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    })
                );
                match answer {
                    Some(value) => {
                        {
                            assert!(value.kind == IoKind::NotFound);
                        };
                        Ok(())
                    }
                    None => {
                        {
                            assert!(false);
                        };
                        Ok(())
                    }
                }
            };
            let _ = rt::os::remove_all(&dir).ok();
            end_1__
        }
    });
}

// std/process_batch_tests.blood
#[test]
#[cfg(test)]
fn run_batch_with_no_commands_answers_nothing() {
    rt::testing::check(|| {
        let cmds: Vec<Command> = Vec::new();
        let outs: Vec<Output> = {
            let _layer_1 = rt::sys::SystemProcess::provide();

            rt::sys::run_batch(&cmds, 0)?
        };
        assert_eq!(outs.len() as u64, 0);
        Ok(())
    });
}

// std/process_batch_tests.blood
#[test]
#[cfg(test)]
fn the_hex_writers_share_one_digit_bytes_push_hex_and_push_hex_u64_agree() {
    rt::testing::check(|| {
        let mut b: Bytes = Bytes::new();
        rt::bytes::bytes_::push_hex(&mut b, 255, 4, Case::Upper);
        rt::bytes::bytes_::push_hex(&mut b, 171, 2, Case::Lower);
        rt::bytes::bytes_::push_hex(&mut b, 0, 0, Case::Lower);
        rt::bytes::bytes_::push_hex(&mut b, 18446744073709551615, 0, Case::Upper);
        rt::bytes::bytes_::push_hex(&mut b, 1, 18, Case::Lower);
        let mut t: Str = Str::new();
        t.push_str(&bytes_to_str(&b)?);
        assert_eq!(&*t, "00FFab0FFFFFFFFFFFFFFFF000000000000000001");
        let mut s: Str = Str::new();
        rt::text::push_hex_u64(&mut s, 31, 20);
        assert_eq!(&*s, "0000000000000000001f");
        assert!(
            rt::enc::hex_digit_in(11, Case::Upper) == b'B' && rt::enc::hex_digit_lower(11) == b'b'
        );
        Ok(())
    });
}

// std/process_batch_tests.blood
#[test]
#[cfg(test)]
fn run_batch_8_way_stress_beats_serial_and_preserves_order_and_nonzero_codes() {
    rt::testing::check(|| {
        let mut serial_cmds: Vec<Command> = Vec::new();
        for i in 0u64..4 {
            serial_cmds.push(rt::process_batch_tests::sh(&rt::text(&[
                &"sleep 0.12; echo s",
                &i,
            ])));
        }
        let s0: u64 = rt::rt::monotonic_ns();
        let s_outs: Vec<Output> = {
            let _layer_2 = rt::sys::SystemProcess::provide();

            rt::sys::run_batch(&serial_cmds, 1)?
        };
        let serial_4_ns: u64 = rt::rt::monotonic_ns() - s0;
        assert_eq!(s_outs.len() as u64, 4);
        let mut par_cmds: Vec<Command> = Vec::new();
        for i in 0u64..16 {
            let code: u64 = i % 5;
            par_cmds.push(rt::process_batch_tests::sh(&rt::text(&[
                &"sleep 0.12; echo out",
                &i,
                &"; echo err",
                &i,
                &" 1>&2; exit ",
                &code,
            ])));
        }
        let p0: u64 = rt::rt::monotonic_ns();
        let outs: Vec<Output> = {
            let _layer_4 = rt::sys::SystemProcess::provide();

            rt::sys::run_batch(&par_cmds, 8)?
        };
        let par_16_ns: u64 = rt::rt::monotonic_ns() - p0;
        assert_eq!(outs.len() as u64, 16);
        for i in 0u64..16 {
            assert_eq!(&*outs[i as usize].stdout, &*rt::text(&[&"out", &i, &"\n"]));
            assert_eq!(&*outs[i as usize].stderr, &*rt::text(&[&"err", &i, &"\n"]));
            match outs[i as usize].status {
                Exit::Code(code) => {
                    assert_eq!(code as u64, i % 5);
                }
                _ => {
                    assert!(false);
                }
            }
        }
        if rt::os::cpu_count() >= 4 {
            assert!(par_16_ns < serial_4_ns * 2);
        };
        Ok(())
    });
}

// std/process_batch_tests.blood
#[test]
#[cfg(test)]
fn run_batch_each_invokes_the_progress_callback_once_per_child() {
    rt::testing::check(|| {
        let mut cmds: Vec<Command> = Vec::new();
        for i in 0u64..8 {
            let code: u64 = i % 2;
            cmds.push(rt::process_batch_tests::sh(&rt::text(&[
                &"echo cb", &i, &"; exit ", &code,
            ])));
        }
        let mut p: BatchProgress = rt::sys::batch_progress();
        let mut outs: Vec<Output> = Vec::new();
        assert!(
            ({
                let _layer_2 = rt::sys::SystemProcess::provide();

                rt::sys::run_batch_each(
                    &cmds,
                    4,
                    &mut outs,
                    &mut p,
                    |cur: &BatchProgress, _o: &Output| {
                        cur.completed <= cur.total && cur.order.len() as u64 == cur.completed
                    },
                )
            })
            .is_none()
        );
        assert_eq!(outs.len() as u64, 8);
        assert_eq!(p.total, 8);
        assert_eq!(p.completed, 8);
        assert_eq!(p.failed, 4);
        assert!(!p.stopped_early);
        let sum1: u64 = {
            let (mut i, mut acc): (u64, u64) = (0, 0);
            loop {
                if i >= p.order.len() as u64 {
                    break acc;
                } else {
                    {
                        (i, acc) = (i + 1, acc + p.order[i as usize]);
                        continue;
                    };
                }
            }
        };
        assert_eq!(sum1, 28);
        assert_eq!(&*outs[7].stdout, "cb7\n");
        let mut fail_fast_cmds: Vec<Command> = Vec::new();
        for i in 0u64..6 {
            let code: u64 = if i == 1 { 2 } else { 0 };
            fail_fast_cmds.push(rt::process_batch_tests::sh(&rt::text(&[&"exit ", &code])));
        }
        let mut p_ff: BatchProgress = rt::sys::batch_progress();
        let mut ff_outs: Vec<Output> = Vec::new();
        assert!(
            ({
                let _layer_5 = rt::sys::SystemProcess::provide();

                rt::sys::run_batch_each(
                    &fail_fast_cmds,
                    1,
                    &mut ff_outs,
                    &mut p_ff,
                    |cur: &BatchProgress, _o: &Output| cur.failed == 0,
                )
            })
            .is_none()
        );
        assert_eq!(ff_outs.len() as u64, 6);
        assert!(p_ff.stopped_early);
        assert_eq!(p_ff.completed, 2);
        assert_eq!(p_ff.failed, 1);
        assert!(matches!(ff_outs[2].status, Exit::Unknown));
        Ok(())
    });
}

// std/process_batch_tests.blood
#[test]
#[cfg(test)]
fn run_batch_preserves_multi_byte_utf_8_split_across_8192_byte_pipe_chunks() {
    rt::testing::check(|| {
        let mut cmds: Vec<Command> = Vec::new();
        cmds.push(rt::process_batch_tests::sh(
            "printf '%8190s' '' | tr ' ' a; printf '\\360\\237\\215\\216z'",
        ));
        let outs: Vec<Output> = {
            let _layer_1 = rt::sys::SystemProcess::provide();

            rt::sys::run_batch(&cmds, 1)?
        };
        assert_eq!(outs.len() as u64, 1);
        let s = &outs[0].stdout;
        assert_eq!(s.len() as u64, 8195);
        assert_eq!(s.as_bytes()[8190], 240);
        assert_eq!(s.as_bytes()[8191], 159);
        assert_eq!(s.as_bytes()[8192], 141);
        assert_eq!(s.as_bytes()[8193], 142);
        assert_eq!(s.as_bytes()[8194], b'z');
        Ok(())
    });
}

// std/process_batch_tests.blood
#[test]
#[cfg(test)]
fn run_batch_timeout_kills_child_promptly_even_if_grandchild_holds_pipe_open() {
    rt::testing::check(|| {
        let mut slow: Command = rt::process_batch_tests::sh("(sleep 2) & sleep 30");
        rt::sys::timeout(&mut slow, 250000000);
        let mut cmds: Vec<Command> = Vec::new();
        cmds.push(slow);
        let started: u64 = rt::rt::monotonic_ns();
        let outs: Vec<Output> = {
            let _layer_1 = rt::sys::SystemProcess::provide();

            rt::sys::run_batch(&cmds, 1)?
        };
        let spent: u64 = rt::rt::monotonic_ns() - started;
        assert!(spent < 1500000000);
        match outs[0].status {
            Exit::Signal(number) => {
                {
                    assert_eq!(number, 9);
                };
                Ok(())
            }
            _ => {
                {
                    assert!(false);
                };
                Ok(())
            }
        }
    });
}

// std/process_batch_tests.blood
#[test]
#[cfg(test)]
fn t_8_way_load_leaks_zero_file_descriptors_and_zero_zombie_children() {
    rt::testing::check(|| {
        let fd_before: i32 = rt::process_batch_tests::probe_lowest_fd()?;
        let mut cmds: Vec<Command> = Vec::new();
        for i in 0u64..24 {
            let code: u64 = i % 4;
            cmds.push(rt::process_batch_tests::sh(&rt::text(&[
                &"echo line",
                &i,
                &"; echo err",
                &i,
                &" 1>&2; exit ",
                &code,
            ])));
        }
        cmds.push(rt::process_batch_tests::sh("kill -9 $$"));
        let mut slow: Command = rt::sys::command("/bin/sleep");
        rt::sys::arg(&mut slow, "30");
        rt::sys::timeout(&mut slow, 150000000);
        cmds.push(slow);
        let outs: Vec<Output> = {
            let _layer_2 = rt::sys::SystemProcess::provide();

            rt::sys::run_batch(&cmds, 8)?
        };
        assert_eq!(outs.len() as u64, 26);
        match outs[24].status {
            Exit::Signal(number) => {
                assert_eq!(number, 9);
            }
            _ => {
                assert!(false);
            }
        }
        match outs[25].status {
            Exit::Signal(number) => {
                assert_eq!(number, 9);
            }
            _ => {
                assert!(false);
            }
        }
        let mut bad_cmds: Vec<Command> = Vec::new();
        bad_cmds.push(rt::process_batch_tests::sh("sleep 0.05"));
        bad_cmds.push(rt::sys::command("/no-such-dir/b2-fd-leak-check"));
        let _ = match 'try_3: {
            let _ = {
                let _layer_4 = rt::sys::SystemProcess::provide();

                match rt::sys::run_batch(&bad_cmds, 4) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }
            };
            Ok(0u64)
        } {
            Ok(v) => v,
            Err(IoError { .. }) => 1,
        };
        let fd_after: i32 = rt::process_batch_tests::probe_lowest_fd()?;
        assert!(fd_after <= fd_before);
        let mut st: SpawnStatus = SpawnStatus { value: 0 };
        let no_zombies: bool = match 'try_5: {
            let got: i32 = match rt::raw::sys::proc_sys::wait(-1, &mut st, rt::sys::WNOHANG) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(got == 0 && false)
        } {
            Ok(v) => v,
            Err(Errno { code }) => code == libc::ECHILD,
        };
        assert!(no_zombies);
        Ok(())
    });
}

// std/process_batch_tests.blood
#[test]
#[cfg(test)]
fn run_batch_marks_the_child_it_killed_for_its_budget_timed_out_and_a_real_kill_is_not() {
    rt::testing::check(|| {
        let mut slow: Command = rt::sys::command("/bin/sleep");
        rt::sys::arg(&mut slow, "30");
        rt::sys::timeout(&mut slow, 300000000);
        let mut cmds: Vec<Command> = Vec::new();
        cmds.push(slow);
        cmds.push(rt::process_batch_tests::sh("kill -9 $$"));
        cmds.push(rt::process_batch_tests::sh("exit 0"));
        let outs: Vec<Output> = {
            let _layer_1 = rt::sys::SystemProcess::provide();

            rt::sys::run_batch(&cmds, 3)?
        };
        assert_eq!(outs.len() as u64, 3);
        assert!(outs[0].timed_out);
        assert!(!outs[1].timed_out && !outs[2].timed_out);
        match outs[0].status {
            Exit::Signal(number) => {
                {
                    assert_eq!(number, 9);
                };
                Ok(())
            }
            _ => {
                {
                    assert!(false);
                };
                Ok(())
            }
        }
    });
}
