//! Translated from `std.tests.sys_stdio`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/stdio_tests.blood
#[test]
#[cfg(test)]
fn ioerror_with_path_labels_an_error_that_names_nothing_and_keeps_one_that_does() {
    rt::testing::check(|| {
        let bare: IoError = rt::sys::io_of(libc::EIO, "").with_path("<stdin>");
        assert_eq!(&*bare.path, "<stdin>");
        assert!(matches!(bare.kind, IoKind::Other(code) if code == libc::EIO));
        let named: IoError = rt::sys::io_of(libc::ENOENT, "/tmp/gone");
        assert_eq!(&*named.with_path("<stdout>").path, "/tmp/gone");
        assert!(matches!(named.with_path("<stdout>").kind, IoKind::NotFound));
        Ok(())
    });
}

// std/sys/stdio_tests.blood
#[test]
#[cfg(test)]
fn stdio_stdin_stat_returns_none_when_the_fs_layer_has_no_descriptor_zero() {
    rt::testing::check(|| {
        let _layer_1 = rt::sys::MemFs::provide();

        assert!(matches!(rt::sys::stdio::stdin_stat(), None));
        Ok(())
    });
}

// std/sys/stdio_tests.blood
#[test]
#[cfg(test)]
fn stdio_read_all_bytes_reads_every_chunk_until_the_end_of_input() {
    rt::testing::check(|| {
        let _layer_1 = rt::StdioChunks::provide();

        let got: Bytes = rt::sys::stdio::read_all_bytes(u64::MAX)?;
        assert_eq!(&*bytes_to_str(&got)?, "abcdef");
        Ok(())
    });
}

// std/sys/stdio_tests.blood
#[test]
#[cfg(test)]
fn stdio_read_all_bytes_refuses_input_past_its_cap_naming_standard_input() {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::StdioChunks::provide();

            assert_eq!(rt::sys::stdio::read_all_bytes(6)?.len() as u64, 6);
        }
        {
            let _layer_3 = rt::StdioChunks::provide();

            let refused: bool = match 'try_2: {
                let _ = match rt::sys::stdio::read_all_bytes(5) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => matches!(kind, IoKind::Invalid) && path == "<stdin>",
            };
            assert!(refused);
            Ok(())
        }
    });
}

// std/sys/stdio_tests.blood
#[test]
#[cfg(test)]
fn stdio_read_all_bytes_reads_an_empty_standard_input_as_no_bytes() {
    rt::testing::check(|| {
        let _layer_1 = rt::StdioEmpty::provide();

        assert_eq!(rt::sys::stdio::read_all_bytes(u64::MAX)?.len() as u64, 0);
        Ok(())
    });
}

// std/sys/stdio_tests.blood
#[test]
#[cfg(test)]
fn win_decode_console_units_preserves_embedded_and_leading_u_0000_without_false_eof() {
    rt::testing::check(|| {
        let mut pending: u16 = 0;
        let mut out: Bytes = Bytes::new();
        let emb: Vec<u16> = vec![0x0041, 0x0000, 0x0042, 0xD800];
        // Pass n = 3 so trailing garbage at index 3 is ignored.
        // Pass n = 3 so trailing garbage at index 3 is ignored.
        let r1: WinConsoleRead =
            rt::sys::win_decode_console_units(&emb, 3, &mut pending, &mut out)?;
        assert!(r1 == WinConsoleRead::Data(3));
        assert!(pending == 0 && out.len() == 3);
        assert!(out[0] == 0x41 && out[1] == 0x00 && out[2] == 0x42);
        let mut out_lead: Bytes = Bytes::new();
        let lead: Vec<u16> = vec![0x0000, 0x0041];
        let r2: WinConsoleRead =
            rt::sys::win_decode_console_units(&lead, 2, &mut pending, &mut out_lead)?;
        assert!(r2 == WinConsoleRead::Data(2));
        assert!(out_lead.len() == 2 && out_lead[0] == 0x00 && out_lead[1] == 0x41);
        // Single leading U+0000 still yields Data { bytes: 1 }, never Eof.
        // Single leading U+0000 still yields Data { bytes: 1 }, never Eof.
        let mut out_one: Bytes = Bytes::new();
        let one_nul: Vec<u16> = vec![0x0000];
        let r3: WinConsoleRead =
            rt::sys::win_decode_console_units(&one_nul, 1, &mut pending, &mut out_one)?;
        assert!(r3 == WinConsoleRead::Data(1));
        assert!(out_one.len() == 1 && out_one[0] == 0x00);
        Ok(())
    });
}

// std/sys/stdio_tests.blood
#[test]
#[cfg(test)]
fn win_decode_console_units_pairs_split_surrogate_pairs_and_rejects_dangling_surrogates_at_eof() {
    rt::testing::check(|| {
        let mut pending: u16 = 0;
        let mut out: Bytes = Bytes::new();
        let c1: Vec<u16> = vec![0x0041, 0xD83D];
        let c2: Vec<u16> = vec![0xDE80, 0x0042];
        let r1: WinConsoleRead = rt::sys::win_decode_console_units(&c1, 2, &mut pending, &mut out)?;
        assert!(r1 == WinConsoleRead::Data(1) && pending == 0xD83D);
        let r2: WinConsoleRead = rt::sys::win_decode_console_units(&c2, 2, &mut pending, &mut out)?;
        assert!(r2 == WinConsoleRead::Data(5) && pending == 0);
        assert_eq!(&*bytes_to_str(&out)?, "A🚀B");
        // Trailing lone high surrogate followed by empty EOF fails Utf16Invalid.
        // Trailing lone high surrogate followed by empty EOF fails Utf16Invalid.
        let mut out_eof: Bytes = Bytes::new();
        let tail_hi: Vec<u16> = vec![0xD83D];
        let r_hi: WinConsoleRead =
            rt::sys::win_decode_console_units(&tail_hi, 1, &mut pending, &mut out_eof)?;
        assert!(r_hi == WinConsoleRead::Data(0) && pending == 0xD83D);
        let empty: Vec<u16> = Vec::new();
        let eof_failed: bool = match 'try_1: {
            let _ = match rt::sys::win_decode_console_units(&empty, 0, &mut pending, &mut out_eof) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Utf16Invalid { .. }) => true,
        };
        assert!(eof_failed);
        // Trailing high surrogate followed by Ctrl+Z (0x1A) must fail Utf16Invalid, not clean Eof.
        // Trailing high surrogate followed by Ctrl+Z (0x1A) must fail Utf16Invalid, not clean Eof.
        let ctrl_z: Vec<u16> = vec![0x001A];
        let ctrlz_failed: bool = match 'try_2: {
            let _ = match rt::sys::win_decode_console_units(&ctrl_z, 1, &mut pending, &mut out_eof)
            {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Utf16Invalid { .. }) => true,
        };
        assert!(ctrlz_failed);
        Ok(())
    });
}

// std/sys/stdio_tests.blood
#[test]
#[cfg(test)]
fn win_decode_console_units_treats_leading_ctrl_z_and_empty_read_as_eof_when_no_surrogate_is_pending()
 {
    rt::testing::check(|| {
        let mut pending: u16 = 0;
        let mut out: Bytes = Bytes::new();
        let ctrl_z: Vec<u16> = vec![0x001A, 0x000D, 0x000A];
        let r_ctrlz: WinConsoleRead =
            rt::sys::win_decode_console_units(&ctrl_z, 3, &mut pending, &mut out)?;
        assert!(r_ctrlz == WinConsoleRead::Eof && out.is_empty());
        let empty: Vec<u16> = Vec::new();
        let r_empty: WinConsoleRead =
            rt::sys::win_decode_console_units(&empty, 0, &mut pending, &mut out)?;
        assert!(r_empty == WinConsoleRead::Eof && out.is_empty());
        // Embedded 0x1A after index 0 is data, not EOF.
        // Embedded 0x1A after index 0 is data, not EOF.
        let mid_ctrlz: Vec<u16> = vec![0x0041, 0x001A, 0x0042];
        let r_mid: WinConsoleRead =
            rt::sys::win_decode_console_units(&mid_ctrlz, 3, &mut pending, &mut out)?;
        assert!(r_mid == WinConsoleRead::Data(3));
        assert!(out.len() == 3 && out[0] == 0x41 && out[1] == 0x1A && out[2] == 0x42);
        Ok(())
    });
}

// std/sys/stdio_tests.blood
#[test]
#[cfg(test)]
fn stdio_write_err_bytes_preserves_raw_non_utf_8_and_nul_bytes_in_stdio_capture_and_accepts_empty_write_in_systemstdio()
 {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::stdio::Capture::provide();

            let empty: &[u8] = &[];
            rt::sys::tests::write_err_via_stdio(empty)?;
            assert_eq!(rt::sys::stdio::Capture::stderr_bytes().len() as u64, 0);
            let raw: &[u8] = &[0xff, 0x00, 0x80, 0x41];
            rt::sys::stdio::write_err_bytes(raw)?;
            rt::sys::stdio::eprintln("ok");
            let got: Vec<u8> = rt::sys::stdio::Capture::stderr_bytes();
            assert_eq!(got.len() as u64, 7);
            assert!(got[0] == 0xff && got[1] == 0x00 && got[2] == 0x80 && got[3] == 0x41);
            assert!(got[4] == 0x6f && got[5] == 0x6b && got[6] == 0x0a);
            assert!(matches!(rt::sys::stdio::Capture::stderr_text(), Err(..)));
        }
        {
            let _layer_2 = rt::sys::SystemStdio::provide();

            let empty: &[u8] = &[];
            rt::sys::stdio::write_err_bytes(empty)?;
            Ok(())
        }
    });
}

// std/sys/stdio_tests.blood
#[test]
#[cfg(test)]
fn std_sys_stdio_and_capturecontrol_are_shareable_across_pooltasks_fork_workers() {
    rt::testing::check(|| {
        {
            let _layer_2 = rt::sys::stdio::Null::provide();

            let (ok, tty) = rt::sys::tests::stdio_fork_probe(b"discard");
            assert!(ok && !tty);
            let null_ok: bool = rt::tasks::scope(|scope_1__| {
                let r: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = scope_1__
                    .fork(move || -> Result<_, std::convert::Infallible> {
                        let mut buf: Bytes = Bytes::new();
                        let n: u64 = rt::sys::stdio::read_in(&mut buf).ok().unwrap_or(99);
                        rt::sys::stdio::eprintln("drop");
                        Ok(n == 0 && !rt::sys::stdio::is_tty(0))
                    });
                r.join().ok().unwrap_or(false)
            });
            assert!(null_ok);
        }
        {
            let _layer_3 = rt::sys::stdio::Null::provide();

            let (ok, tty) = rt::sys::tests::stdio_fork_probe(b"sim");
            assert!(ok && !tty);
        }
        {
            let _layer_6 = rt::sys::stdio::BrokenPipe::provide();

            let bp_ok: bool = rt::tasks::scope(|scope_4__| {
                let t: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = scope_4__
                    .fork(move || -> Result<_, std::convert::Infallible> {
                        let failed: bool = match 'try_5: {
                            match rt::sys::stdio::write_out(b"x") {
                                Ok(v) => v,
                                Err(e) => break 'try_5 Err(e),
                            };
                            Ok(false)
                        } {
                            Ok(v) => v,
                            Err(IoError { kind, path }) => {
                                matches!(kind, IoKind::BrokenPipe) && path == "<stdout>"
                            }
                        };
                        let err_ok: bool = rt::sys::stdio::write_err_bytes(b"e").is_ok();
                        Ok(failed && err_ok)
                    });
                t.join().ok().unwrap_or(false)
            });
            assert!(bp_ok);
        }
        {
            let _layer_9 = rt::sys::stdio::Full::provide();

            let (ok, tty) = rt::sys::tests::stdio_fork_probe(b"full");
            assert!(!ok && !tty);
            let full_ok: bool = rt::tasks::scope(|scope_7__| {
                let t: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = scope_7__.fork(move || -> Result<_, std::convert::Infallible> {
let failed: bool = match 'try_8: {
match rt::sys::stdio::write_out(b"x") { Ok(v) => v, Err(e) => break 'try_8 Err(e) };
Ok(false)
} { Ok(v) => v, Err(IoError { kind, path }) => matches!(kind, IoKind::Other(code) if code == libc::ENOSPC && path == "<stdout>"), };
let err_ok: bool = rt::sys::stdio::write_err_bytes(b"ok").is_ok();
rt::sys::stdio::eprintln("still-ok");
let mut buf: Bytes = Bytes::new();
let n: u64 = rt::sys::stdio::read_in(&mut buf).ok().unwrap_or(99);
Ok(failed && err_ok && n == 0)
});
                t.join().ok().unwrap_or(false)
            });
            assert!(full_ok);
        }
        {
            let _layer_16 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed_text("hello");
            rt::sys::stdio::Capture::set_tty(true);
            let (ok_a, ok_b, ok_c, ok_d): (bool, bool, bool, bool) =
                rt::tasks::scope(|scope_10__| {
                    let a: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = scope_10__
                        .fork(move || -> Result<_, std::convert::Infallible> {
                            let mut wrote: bool = true;
                            for _i in 0u64..16 {
                                if rt::sys::stdio::write_out(b"AAAA").is_err() {
                                    wrote = false;
                                    break;
                                }
                            }
                            rt::sys::stdio::eprintln("err-a");
                            Ok(wrote)
                        });
                    let b: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = scope_10__
                        .fork(move || -> Result<_, std::convert::Infallible> {
                            let mut wrote: bool = true;
                            for _i in 0u64..16 {
                                if rt::sys::stdio::write_out(b"BBBB").is_err() {
                                    wrote = false;
                                    break;
                                }
                            }
                            Ok(wrote && rt::sys::stdio::write_err_bytes(b"EB").is_ok())
                        });
                    let c: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = scope_10__
                        .fork(move || -> Result<_, std::convert::Infallible> {
                            let mut wrote: bool = true;
                            for _i in 0u64..16 {
                                if rt::sys::stdio::write_out(b"CCCC").is_err() {
                                    wrote = false;
                                    break;
                                }
                            }
                            rt::sys::stdio::eprintln("err-c");
                            Ok(wrote)
                        });
                    let d: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = scope_10__
                        .fork(move || -> Result<_, std::convert::Infallible> {
                            let mut wrote: bool = true;
                            for _i in 0u64..16 {
                                if rt::sys::stdio::write_out(b"DDDD").is_err() {
                                    wrote = false;
                                    break;
                                }
                            }
                            Ok(wrote
                                && rt::sys::stdio::is_tty(1)
                                && rt::sys::stdio::Capture::stdin_left() == 5)
                        });
                    (
                        a.join().ok().unwrap_or(false),
                        b.join().ok().unwrap_or(false),
                        c.join().ok().unwrap_or(false),
                        d.join().ok().unwrap_or(false),
                    )
                });
            assert!(ok_a && ok_b && ok_c && ok_d);
            let (ok_z, tty_z) = rt::sys::tests::stdio_fork_probe(b"Z");
            assert!(ok_z && tty_z);
            let out: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
            assert_eq!(out.len() as u64, 257);
            assert_eq!(rt::sys::tests::stdio_count_byte(&out, b'A'), 64);
            assert_eq!(rt::sys::tests::stdio_count_byte(&out, b'B'), 64);
            assert_eq!(rt::sys::tests::stdio_count_byte(&out, b'C'), 64);
            assert_eq!(rt::sys::tests::stdio_count_byte(&out, b'D'), 64);
            assert_eq!(rt::sys::tests::stdio_count_byte(&out, b'Z'), 1);
            let err_s: Str = rt::sys::stdio::Capture::stderr_text()?;
            assert!(
                err_s.len() == 14
                    && err_s.contains("err-a\n")
                    && err_s.contains("err-c\n")
                    && err_s.contains("EB")
            );
            let read_s: Str = rt::tasks::scope(|scope_15__| {
                let f: rt::tasks::Task<'_, Result<Str, std::convert::Infallible>> = scope_15__
                    .fork(move || -> Result<_, std::convert::Infallible> {
                        rt::sys::stdio::Capture::feed_text("-world");
                        let got: Bytes = rt::sys::stdio::read_all_bytes(64)
                            .ok()
                            .unwrap_or_else(|| Bytes::new());
                        Ok(rt::text::from_utf8_lossy(&got))
                    });
                f.join().ok().unwrap_or_default()
            });
            assert!(read_s == "hello-world" && rt::sys::stdio::Capture::stdin_left() == 0);
        }
        {
            let _layer_18 = rt::sys::SystemStdio::provide();

            let sys_ok: bool = rt::tasks::scope(|scope_17__| {
                let t: rt::tasks::Task<'_, Result<bool, std::convert::Infallible>> = scope_17__
                    .fork(move || -> Result<_, std::convert::Infallible> {
                        let empty: &[u8] = &[];
                        let wo: bool = rt::sys::stdio::write_out(empty).is_ok();
                        let we: bool = rt::sys::stdio::write_err_bytes(empty).is_ok();
                        Ok(wo && we && !rt::sys::stdio::is_tty(-1))
                    });
                t.join().ok().unwrap_or(false)
            });
            assert!(sys_ok);
            Ok(())
        }
    });
}

// std/sys/stdio_tests.blood
#[test]
#[cfg(test)]
fn stdio_write_out_or_broken_pipe_separates_epipe_from_other_i_o_errors() {
    rt::testing::check(|| {
        assert!(matches!(
            rt::sys::io_of(libc::EPIPE, "").kind,
            IoKind::BrokenPipe
        ));
        {
            let _layer_1 = rt::sys::stdio::Null::provide();

            assert!(rt::sys::stdio::write_out_or_broken_pipe(b"hello\n")?);
        }
        {
            let _layer_2 = rt::sys::stdio::BrokenPipe::provide();

            assert!(!rt::sys::stdio::write_out_or_broken_pipe(b"hello\n")?);
        }
        {
            let _layer_4 = rt::StdioFail::provide(IoKind::Other(libc::EPIPE));

            let propagated: bool = match 'try_3: {
                let _ = match rt::sys::stdio::write_out_or_broken_pipe(b"hello\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => {
                    matches!(kind, IoKind::Other(code) if code == libc::EPIPE && path == "")
                }
            };
            assert!(propagated);
        }
        {
            let _layer_6 = rt::StdioFail::provide(IoKind::Other(libc::ENOSPC));

            let propagated: bool = match 'try_5: {
                let _ = match rt::sys::stdio::write_out_or_broken_pipe(b"hello\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => {
                    matches!(kind, IoKind::Other(code) if code == libc::ENOSPC && path == "")
                }
            };
            assert!(propagated);
        }
        {
            let _layer_8 = rt::StdioFail::provide(IoKind::NotFound);

            let propagated: bool = match 'try_7: {
                let _ = match rt::sys::stdio::write_out_or_broken_pipe(b"hello\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_7 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => matches!(kind, IoKind::NotFound) && path == "",
            };
            assert!(propagated);
        }
        {
            let _layer_10 = rt::StdioFail::provide(IoKind::Denied);

            let propagated: bool = match 'try_9: {
                let _ = match rt::sys::stdio::write_out_or_broken_pipe(b"hello\n") {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => matches!(kind, IoKind::Denied) && path == "",
            };
            assert!(propagated);
            Ok(())
        }
    });
}

// std/sys/stdio_tests.blood
#[test]
#[cfg(test)]
fn stdio_write_out_or_broken_pipe_preserves_eio_and_path() {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::stdio::Null::provide();

            assert!(rt::sys::stdio::write_out_or_broken_pipe(b"")?);
        }
        {
            let _layer_3 = rt::StdioEioWithPath::provide();

            let preserved: bool = match 'try_2: {
                let _ = match rt::sys::stdio::write_out_or_broken_pipe(b"payload") {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, path }) => {
                    matches!(kind, IoKind::Other(code) if code == libc::EIO)
                        && path == "/dev/stdout"
                }
            };
            assert!(preserved);
            Ok(())
        }
    });
}

// std/sys/stdio_tests.blood
#[test]
#[cfg(test)]
fn stdio_write_out_or_broken_pipe_returns_false_on_a_real_closed_os_pipe_and_handles_raw_non_utf_8_bytes()
 {
    rt::testing::check(|| {
        let raw: [u8; 4] = [0xFF, 0x00, 0xFE, 0x0A];
        {
            let _layer_1 = rt::sys::stdio::BrokenPipe::provide();

            assert!(!rt::sys::stdio::write_out_or_broken_pipe(&raw)?);
        }
        {
            let _layer_2 = rt::sys::stdio::Null::provide();

            assert!(rt::sys::stdio::write_out_or_broken_pipe(&raw)?);
        }
        {
            let status = rt::test::run_child(|| {
                let ok = {
                    let _layer_4 = rt::sys::SystemProcess::provide();
                    let _layer_5 = rt::sys::SystemStdio::provide();

                    rt::sys::process::ignore_sigpipe();
                    let mut fds = PipePair {
                        read: -1,
                        write: -1,
                    };
                    match 'try_3: {
                        let _ = match rt::raw::test::trap_child::pipe(&mut fds) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(rt::OneOf2::A(e)),
                        };
                        rt::os::close_quiet(rt::os::from_raw(fds.read));
                        let dup_ok = rt::raw::test::trap_child::dup2(fds.write, 1).is_ok();
                        if fds.write != 1 {
                            rt::os::close_quiet(rt::os::from_raw(fds.write));
                        }
                        Ok(if !dup_ok {
                            false
                        } else {
                            !(match rt::sys::stdio::write_out_or_broken_pipe(&raw) {
                                Ok(v) => v,
                                Err(e) => break 'try_3 Err(rt::OneOf2::B(e)),
                            })
                        })
                    } {
                        Ok(v) => v,
                        Err(rt::OneOf2::A(Errno { .. })) => false,
                        Err(rt::OneOf2::B(IoError { .. })) => false,
                    }
                };
                if !ok {
                    rt::raw::sys::proc_sys::_exit(42);
                }
            })?;
            let exited = (status & 127) == 0;
            let code = (status >> 8) & 255;
            assert!(exited && code == 0);
            Ok(())
        }
    });
}

// std/sys/stdio_tests.blood
#[test]
#[cfg(test)]
fn systemstdio_skips_enter_blocking_on_is_tty_and_zero_length_calls() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::SystemStdio::provide();

        let rc: i32 = rt::tasks::scope(|scope_1__| {
            let t = scope_1__.fork(move || -> Result<_, std::convert::Infallible> {
                Ok(rt::sys::tests::stdio_check_skipped_entries())
            });
            match t.join() {
                Ok(code) => code,
                Err(_) => -1,
            }
        });
        if rt::rt::pool_width() >= 2 {
            assert_eq!(rc, 0);
            Ok(())
        } else {
            assert!((rc == 0 || rc == 100));
            Ok(())
        }
    });
}
