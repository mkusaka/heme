//! Translated from `std.tests.sys_process_spawn`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/process/spawn_tests.blood
#[test]
#[cfg(test)]
fn raw_launchers_preserve_stream_file_when_a_sibling_open_fails() {
    rt::testing::check(|| {
        let fds_before = rt::io_test_fd_count()?;
        {
            let _layer_4 = rt::sys::SystemFs::provide();
            let _layer_5 = rt::sys::SystemProcess::provide();

            let root = rt::os::temp_dir("/tmp", "blood_raw_trunc_sib")?;
            let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
                rt::Flow::Value({
                    let sentinel = "IMPORTANT_DATA_LONG";
                    let existing_out = rt::path::join(&root, "existing.out");
                    let missing_err = rt::path::join(&root, "no_such_subdir/err.txt");
                    // stdout is opened before stderr, so a failing stderr open must leave stdout intact.
                    // stdout is opened before stderr, so a failing stderr open must leave stdout intact.
                    match rt::sys::write_text(&existing_out, sentinel) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    let run_opts = rt::spawn_test_options(
                        StdinMode::Null,
                        rt::spawn_test_file(&existing_out),
                        rt::spawn_test_file(&missing_err),
                    );
                    let run_bad_stderr: Option<IoError> = match 'try_2: {
                        let _ = match rt::sys::run_raw_inherit(
                            &rt::raw_cmd(&vec![
                                Str::lit("/bin/sh"),
                                Str::lit("-c"),
                                Str::lit("printf 'hi'"),
                            ]),
                            &run_opts,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        Ok(None)
                    } {
                        Ok(v) => v,
                        Err(e) => Some(e.clone()),
                    };
                    assert!(
                        matches!(&run_bad_stderr, Some(IoError { kind: IoKind::NotFound, path }) if *path == missing_err)
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&existing_out) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        }),
                        AsRef::<str>::as_ref(&sentinel)
                    );
                    let in_opts = rt::spawn_test_options(
                        StdinMode::Pipe,
                        rt::spawn_test_file(&existing_out),
                        rt::spawn_test_file(&missing_err),
                    );
                    let in_bad_stderr: Option<IoError> = match 'try_3: {
                        let pc = match rt::sys::spawn_stdin_raw(
                            &rt::raw_cmd(&vec![
                                Str::lit("/bin/sh"),
                                Str::lit("-c"),
                                Str::lit("cat"),
                            ]),
                            &in_opts,
                        ) {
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
                        matches!(&in_bad_stderr, Some(IoError { kind: IoKind::NotFound, path }) if *path == missing_err)
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&existing_out) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        }),
                        AsRef::<str>::as_ref(&sentinel)
                    );
                })
            };
            rt::cleanup_dir_quiet(&root);
            match end_1__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        assert_eq!(rt::io_test_fd_count()?, fds_before);
        Ok(())
    });
}

// std/sys/process/spawn_tests.blood
#[test]
#[cfg(test)]
fn spawn_stdout_raw_and_spawn_stdin_raw_preserve_stream_file_when_pipe_creation_hits_emfile() {
    rt::testing::check(|| {
        let root = rt::os::temp_dir("/tmp", "blood_raw_trunc_emfile")?;
        let end_1__ = 'defer_1: {
            let sentinel = "IMPORTANT_DATA_LONG";
            let out_file = rt::path::join(&root, "stdin_out.txt");
            let err_file = rt::path::join(&root, "stdout_err.txt");
            {
                let _layer_2 = rt::sys::SystemFs::provide();

                match rt::sys::write_text(&out_file, sentinel) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                };
                match rt::sys::write_text(&err_file, sentinel) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                }
            }
            let pid = rt::raw::sys::tree_probe_sys::fork();
            assert!(pid >= 0);
            if pid == 0 {
                let code = rt::raw_stream_emfile_child(&out_file, &err_file);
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
                    &*(match rt::sys::fs::read_text(&err_file) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    AsRef::<str>::as_ref(&sentinel)
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&out_file) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 Err(e.into()),
                    }),
                    AsRef::<str>::as_ref(&sentinel)
                );
                Ok(())
            }
        };
        rt::cleanup_dir_quiet(&root);
        end_1__
    });
}

// std/sys/process/spawn_tests.blood
#[test]
#[cfg(test)]
fn raw_launchers_truncate_on_success_share_one_file_and_accept_dev_null() {
    rt::testing::check(|| {
        let fds_before = rt::io_test_fd_count()?;
        {
            let _layer_3 = rt::sys::SystemFs::provide();
            let _layer_4 = rt::sys::SystemProcess::provide();

            let root = rt::os::temp_dir("/tmp", "blood_raw_trunc_ok")?;
            let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
                rt::Flow::Value({
                    let sentinel = "IMPORTANT_DATA_LONG";
                    let target = rt::path::join(&root, "target.txt");
                    let devnull = "/dev/null";
                    // run_raw_inherit: truncate, shared stdout+stderr, and /dev/null.
                    // run_raw_inherit: truncate, shared stdout+stderr, and /dev/null.
                    match rt::sys::write_text(&target, sentinel) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    let run_ok = rt::spawn_test_options(
                        StdinMode::Null,
                        rt::spawn_test_file(&target),
                        Stream::Null,
                    );
                    assert!(
                        (match rt::sys::run_raw_inherit(
                            &rt::raw_cmd(&vec![
                                Str::lit("/bin/sh"),
                                Str::lit("-c"),
                                Str::lit("printf 'hi'")
                            ]),
                            &run_ok
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        }) == Exit::Code(0)
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&target) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        }),
                        "hi"
                    );
                    match rt::sys::write_text(&target, sentinel) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    let run_shared = rt::spawn_test_options(
                        StdinMode::Null,
                        rt::spawn_test_file(&target),
                        rt::spawn_test_file(&target),
                    );
                    let run_shared_cmd = rt::raw_cmd(&vec![
                        Str::lit("/bin/sh"),
                        Str::lit("-c"),
                        Str::lit("printf '1234'; printf '56' >&2"),
                    ]);
                    assert!(
                        (match rt::sys::run_raw_inherit(&run_shared_cmd, &run_shared) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        }) == Exit::Code(0)
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&target) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        }),
                        "123456"
                    );
                    let run_null = rt::spawn_test_options(
                        StdinMode::Null,
                        rt::spawn_test_file(devnull),
                        rt::spawn_test_file(devnull),
                    );
                    assert!(
                        (match rt::sys::run_raw_inherit(
                            &rt::raw_cmd(&vec![
                                Str::lit("/bin/sh"),
                                Str::lit("-c"),
                                Str::lit("printf 'discard'")
                            ]),
                            &run_null
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        }) == Exit::Code(0)
                    );
                    // spawn_stdin_raw: truncate, shared stdout+stderr, and /dev/null.
                    // spawn_stdin_raw: truncate, shared stdout+stderr, and /dev/null.
                    match rt::sys::write_text(&target, sentinel) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    let in_ok = rt::spawn_test_options(
                        StdinMode::Pipe,
                        rt::spawn_test_file(&target),
                        Stream::Null,
                    );
                    let pc_short = match rt::sys::spawn_stdin_raw(
                        &rt::raw_cmd(&vec![Str::lit("/bin/sh"), Str::lit("-c"), Str::lit("cat")]),
                        &in_ok,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    assert!(
                        (match rt::write_and_close_pipe(pc_short, b"hi") {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        }) == Exit::Code(0)
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&target) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        }),
                        "hi"
                    );
                    match rt::sys::write_text(&target, sentinel) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    let in_shared = rt::spawn_test_options(
                        StdinMode::Pipe,
                        rt::spawn_test_file(&target),
                        rt::spawn_test_file(&target),
                    );
                    let in_shared_cmd = rt::raw_cmd(&vec![
                        Str::lit("/bin/sh"),
                        Str::lit("-c"),
                        Str::lit("cat; printf ':err' >&2"),
                    ]);
                    let pc_shared = match rt::sys::spawn_stdin_raw(&in_shared_cmd, &in_shared) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    assert!(
                        (match rt::write_and_close_pipe(pc_shared, b"1234") {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        }) == Exit::Code(0)
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&target) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        }),
                        "1234:err"
                    );
                    let in_null = rt::spawn_test_options(
                        StdinMode::Pipe,
                        rt::spawn_test_file(devnull),
                        Stream::Null,
                    );
                    let pc_null = match rt::sys::spawn_stdin_raw(
                        &rt::raw_cmd(&vec![
                            Str::lit("/bin/sh"),
                            Str::lit("-c"),
                            Str::lit("printf 'discard'"),
                        ]),
                        &in_null,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    assert!(
                        (match rt::PipeChild::close_exit(pc_null) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        }) == Exit::Code(0)
                    );
                    // spawn_stdout_raw: truncate stderr and accept /dev/null.
                    // spawn_stdout_raw: truncate stderr and accept /dev/null.
                    match rt::sys::write_text(&target, sentinel) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    let out_ok = rt::spawn_test_options(
                        StdinMode::Null,
                        Stream::Inherit,
                        rt::spawn_test_file(&target),
                    );
                    let out_cmd = rt::raw_cmd(&vec![
                        Str::lit("/bin/sh"),
                        Str::lit("-c"),
                        Str::lit("printf 'ok'; printf 'hi' >&2"),
                    ]);
                    let mut rc_short = match rt::sys::spawn_stdout_raw(&out_cmd, &out_ok) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    let read_result: Result<Bytes, IoError> = match 'try_2: {
                        Ok(Ok(match rt::drain_read_pipe(&mut rc_short) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        }))
                    } {
                        Ok(v) => v,
                        Err(e) => Err(e),
                    };
                    let captured = match read_result {
                        Ok(bytes) => {
                            assert!(
                                (match rt::ReadPipeChild::close(rc_short) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                                }) == Exit::Code(0)
                            );
                            bytes
                        }
                        Err(value) => {
                            rt::ReadPipeChild::abort(rc_short);
                            break 'defer_1 rt::Flow::Return(Err(value.into()));
                        }
                    };
                    assert_eq!(
                        &*(match bytes_to_str(&captured) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        }),
                        "ok"
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&target) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        }),
                        "hi"
                    );
                    let out_null = rt::spawn_test_options(
                        StdinMode::Null,
                        Stream::Inherit,
                        rt::spawn_test_file(devnull),
                    );
                    let rc_null = match rt::sys::spawn_stdout_raw(
                        &rt::raw_cmd(&vec![
                            Str::lit("/bin/sh"),
                            Str::lit("-c"),
                            Str::lit("printf 'discard' >&2"),
                        ]),
                        &out_null,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                    };
                    assert!(
                        (match rt::ReadPipeChild::close(rc_null) {
                            Ok(v) => v,
                            Err(e) => break 'defer_1 rt::Flow::Return(Err(e.into())),
                        }) == Exit::Code(0)
                    );
                })
            };
            rt::cleanup_dir_quiet(&root);
            match end_1__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        assert_eq!(rt::io_test_fd_count()?, fds_before);
        Ok(())
    });
}
