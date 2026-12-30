//! `apps/bwc/parallel_tests.blood`.
#[allow(unused_imports)]
use crate::tests_bwc::*;
use crate::*;

pub(crate) fn assert_same_counts(got: Counts, want: Counts) {
    assert_eq!(got.lines, want.lines);
    assert_eq!(got.words, want.words);
    assert_eq!(got.bytes, want.bytes);
    assert_eq!(got.chars, want.chars);
    assert_eq!(got.max_line, want.max_line);
}

pub(crate) fn align_cut(d: &[u8], pos: u64, enc: Encoding) -> u64 {
    if pos == 0 || pos >= d.len() as u64 || matches!(enc, Encoding::Single) {
        return pos;
    }
    pos + leading_utf8_cont(&d[pos as usize..d.len()])
}

pub(crate) fn merge_by_tile(
    d: &[u8],
    tile: u64,
    feed_step: u64,
    w: Wants,
    enc: Encoding,
) -> Counts {
    let n: u64 = d.len() as u64;
    let mut acc: Counts = Counts::new(enc);
    let mut orig_lo: u64 = 0;
    let mut first: bool = true;
    while orig_lo < n {
        let orig_hi: u64 = n.min(orig_lo + tile);
        let lo: u64 = if first { 0 } else { align_cut(d, orig_lo, enc) };
        let hi: u64 = align_cut(d, orig_hi, enc);
        let mut s: SegmentScan = segment_scan_new(
            enc,
            if first {
                SegmentKind::Origin
            } else {
                SegmentKind::Interior
            },
            w,
        );
        let mut at: u64 = lo;
        while at < hi {
            let stop: u64 = hi.min(at + feed_step);
            segment_scan_feed(&mut s, &d[at as usize..stop as usize], w);
            at = stop;
        }
        merge_segment(&mut acc, &segment_scan_finish(s, lo, hi, w), w);
        orig_lo = orig_hi;
        first = false;
    }
    finish(&mut acc, w)
}

pub(crate) fn tricky_payload() -> Vec<u8> {
    let mut out: Bytes = Bytes::new();
    rt::push_bytes(&mut out, b"ab\tcd\te\x0bf\x08g\rhi\x0cjk ");
    rt::push_bytes(
        &mut out,
        "\u{00a0}\u{1680}\u{2000}\u{2003}\u{2007}\u{200a}\u{2028}\u{2029}".as_bytes(),
    );
    rt::push_bytes(
        &mut out,
        "\u{202f}\u{205f}\u{2060}\u{3000}x\u{4e16}\u{754c}e\u{0301}\t\u{1f680}\t\t\nend".as_bytes(),
    );
    // 7 lone continuations (> MAX_UTF8_CONT), truncated leads before word/space/tab/CR, overlongs,
    // surrogate, impossible bytes, Linux 5/6-byte extended sequences, and a trailing lead.
    rt::push_bytes(
        &mut out,
        b"\x80\x80\x80\x80\x80\x80\x80\xe2a\xe2 \xe2\t\xe2\r\xf0\x9f\x98 ",
    );
    rt::push_bytes(
        &mut out,
        b"\xc0\xaf\xe0\x80\x80\xed\xa0\x80\xfe\xff\xf8\x88\x80\x80\x80",
    );
    rt::push_bytes(&mut out, b"\xfc\x84\x80\x80\x80\x80\x80\xc2\xa0z\xe2\x80");
    out
}

pub(crate) fn file_input(path: &[u8]) -> Input {
    Input {
        path: rt::OsPath::from_bytes(path),
        stdin: false,
    }
}

pub(crate) fn reg_sized(len: u64) -> Sized {
    Sized {
        statted: true,
        regular: true,
        len,
        rest: len,
    }
}

pub(crate) fn run_sh_arg(script: &str, arg: &str) -> bool {
    let mut cmd: Command = rt::sys::command("/bin/sh");
    rt::sys::arg(&mut cmd, "-c");
    rt::sys::arg(&mut cmd, script);
    rt::sys::arg(&mut cmd, "_");
    rt::sys::arg(&mut cmd, arg);
    match 'try_3: {
        let out: Output = match rt::sys::process::run_status(&cmd) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        Ok(matches!(out.status, Exit::Code(code) if code == 0))
    } {
        Ok(v) => v,
        Err(IoError { .. }) => false,
    }
}

pub(crate) fn child_check_stdio_isolation(raw: i32, total_len: u64) -> i32 {
    let dup_ok: bool = match 'try_4: {
        let _ = match rt::host::test::trap_child::dup2(raw, 0) {
            Ok(v) => v,
            Err(e) => break 'try_4 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(Errno { .. }) => false,
    };
    if !dup_ok {
        return 2;
    }
    rt::sys::stdio::Capture::feed_text("hi there\n");
    let got = count_source(
        &Source::Stdin,
        Wants::standard(),
        Encoding::Utf8,
        Sized::missing(),
    );
    let Ok(c) = &got else {
        return 3;
    };
    if c.lines != 1 || c.words != 2 || c.bytes != 9 {
        return 4;
    }
    rt::sys::stdio::Capture::feed_text("abc\n");
    let got_c = count_source(
        &Source::Stdin,
        bytes_only(),
        Encoding::Utf8,
        reg_sized(total_len),
    );
    let Ok(cc) = &got_c else {
        return 5;
    };
    if cc.bytes != 4 {
        return 6;
    }
    rt::sys::stdio::Capture::feed_text("one\n");
    if count_all_with(
        &Options {
            want: Wants::standard(),
            inputs: Vec::new(),
        },
        StdinMode::Service,
    ) != 0
    {
        return 7;
    }
    let out = rt::sys::stdio::Capture::stdout_text();
    if !matches!(&out, Ok(txt) if txt == "      1       1       4\n") {
        return 8;
    }
    rt::sys::stdio::Capture::clear_stdout();
    rt::sys::stdio::Capture::feed_text("two three\n");
    if exec_words(&vec![Str::lit("-c"), Str::lit("-")]) != 0 {
        return 9;
    }
    let out2 = rt::sys::stdio::Capture::stdout_text();
    if !matches!(&out2, Ok(t2) if t2 == "10 -\n") {
        return 10;
    }
    if matches!(
        try_native_stdin(
            bytes_only(),
            Encoding::Utf8,
            reg_sized(total_len),
            true,
            StdinMode::Service
        ),
        Some(_)
    ) {
        return 11;
    }
    if !matches!(seek_raw(0, 0, rt::os::SEEK_CUR), Some(off) if off == 0) {
        return 12;
    }
    // Confirm fd 0 is genuinely eligible when NativeFd is enabled.
    let nat = try_native_stdin(
        bytes_only(),
        Encoding::Utf8,
        reg_sized(total_len),
        true,
        StdinMode::NativeFd,
    );
    if !matches!(nat, Some(nc) if nc.bytes == total_len) {
        return 13;
    }
    if !matches!(seek_raw(0, 0, rt::os::SEEK_CUR), Some(end) if end == total_len) {
        return 14;
    }
    0
}

/// Child exit sentinel when `RLIMIT_NOFILE` stays above 65,536 because `prlimit` could not lower it.
pub(crate) const EMFILE_SKIP_EXIT: i32 = 77;

pub(crate) fn child_check_emfile(path: &str, want_bytes: u64) -> i32 {
    if cfg!(target_os = "linux") && rt::os::nofile_soft_limit() > 4096 {
        let pid: u32 = rt::sys::process::pid();
        let _ = run_sh_arg(
            "PATH=/usr/bin:/bin prlimit --pid=\"$1\" --nofile=64",
            &rt::text(&[&pid]),
        );
    }
    if rt::os::nofile_soft_limit() > 65_536 {
        return EMFILE_SKIP_EXIT;
    }
    let opened = open_read_path(path.as_bytes());
    let Ok(fd) = opened else {
        return 2;
    };
    let end_5__ = 'defer_5: {
        let raw: i32 = fd.raw;
        let f_dupfd_cloexec: i32 = if cfg!(target_os = "linux") { 1030 } else { 67 };
        let mut spare1: i32 = -1;
        let mut spare2: i32 = -1;
        loop {
            match rt::host::os::libc::fcntl(raw, f_dupfd_cloexec, 3) {
                Ok(d) => {
                    spare2 = spare1;
                    spare1 = d;
                }
                Err(Errno { code }) => {
                    if code != libc::EMFILE {
                        break 'defer_5 3;
                    }
                    break;
                }
            }
        }
        if spare1 < 0 || spare2 < 0 {
            break 'defer_5 4;
        }
        let w: Wants = Wants::standard();
        let inps: Vec<Input> = vec![file_input(path.as_bytes())];
        let mut slots: Vec<FileWorkerSlot> = Vec::new();
        let mut rbuf: Bytes = Bytes::new();
        {
            let _layer_7 = rt::tasks::deterministic();

            // 0 free fds: O_PATH pin hits EMFILE; 1 free fd: /proc reopen hits EMFILE without leaking.
            let res0 = count_file_batch(&inps, w, Encoding::Single, 2, &mut slots);
            if res0.len() != 1 || !matches!(res0[0], None) {
                break 'defer_5 5;
            }
            let ser0 = count_file_bytes(
                path.as_bytes(),
                w,
                Encoding::Single,
                Sized::missing(),
                false,
                &mut rbuf,
            );
            let kept_emfile: bool = match ser0 {
                Err(IoError {
                    kind: IoKind::Other(code),
                    ..
                }) => code == libc::EMFILE,
                _ => false,
            };
            if !kept_emfile {
                break 'defer_5 6;
            }
            rt::os::close_quiet(rt::os::from_raw(spare1));
            let res1 = count_file_batch(&inps, w, Encoding::Single, 2, &mut slots);
            if res1.len() != 1 || !matches!(res1[0], None) {
                break 'defer_5 7;
            }
            let ser1 = count_file_bytes(
                path.as_bytes(),
                w,
                Encoding::Single,
                Sized::missing(),
                false,
                &mut rbuf,
            );
            if !matches!(&ser1, Ok(c1) if c1.bytes == want_bytes) {
                break 'defer_5 8;
            }
            // 2 free fds: O_PATH pin plus /proc/self/fd reopen succeeds inside the batch.
            rt::os::close_quiet(rt::os::from_raw(spare2));
            let res2 = count_file_batch(&inps, w, Encoding::Single, 2, &mut slots);
            if !(res2.len() == 1 && matches!(res2[0], Some(Ok(c2)) if c2.bytes == want_bytes)) {
                break 'defer_5 9;
            }
        }
        0
    };
    rt::os::close_quiet(fd);
    end_5__
}

#[test]
fn tile_plan_scales_across_workers_and_caps_huge_sparse_spans() {
    rt::testing::check(|| {
        assert_eq!(MAX_STRIPES, 8);
        let (t8, n8) = tile_plan(STRIPE_MIN, 8);
        assert!(n8 >= 2);
        assert!(t8 >= STRIPE_TILE_MIN);
        let (t64, n64) = tile_plan(64 * 1_048_576, 8);
        assert_eq!(t64, STRIPE_TILE);
        assert_eq!(n64, 16);
        let (t128, n128) = tile_plan(128 * 1_048_576, 8);
        assert_eq!(t128, STRIPE_TILE);
        assert_eq!(n128, 32);
        let (_th, nh) = tile_plan(rt::sys::MAX_FILE_LEN, MAX_STRIPES);
        assert!(nh <= MAX_STRIPE_TILES);
        assert!(nh >= 2);
        Ok(())
    });
}

#[test]
fn segment_merge_matches_byte_by_byte_reference_across_utf_8_invalid_bytes_and_tab_phases() {
    rt::testing::check(|| {
        let data: Vec<u8> = tricky_payload();
        let d = &data[..];
        let ml: Wants = Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: false,
            max_line: true,
        };
        let wo: Wants = Wants {
            lines: false,
            words: true,
            bytes: false,
            chars: false,
            max_line: false,
        };
        for &enc in [Encoding::Utf8, Encoding::Single].iter() {
            for &w in [all_wants(), Wants::standard(), wo, ml].iter() {
                let want: Counts = ref_counts(d, w, enc);
                for &tile in [1u64, 2u64, 3u64, 5u64, 7u64, 19u64, 64u64].iter() {
                    assert_same_counts(merge_by_tile(d, tile, 3, w, enc), want);
                }
                for cut in 0u64..=d.len() as u64 {
                    let cp: u64 = align_cut(d, cut, enc);
                    let mut s0: SegmentScan = segment_scan_new(enc, SegmentKind::Origin, w);
                    segment_scan_feed(&mut s0, &d[..cp as usize], w);
                    let mut s1: SegmentScan = segment_scan_new(enc, SegmentKind::Interior, w);
                    segment_scan_feed(&mut s1, &d[cp as usize..d.len()], w);
                    let mut acc: Counts = Counts::new(enc);
                    merge_segment(&mut acc, &segment_scan_finish(s0, 0, cp, w), w);
                    merge_segment(&mut acc, &segment_scan_finish(s1, cp, d.len() as u64, w), w);
                    assert_same_counts(finish(&mut acc, w), want);
                }
            }
        }
        let tail: &[u8] = b"ab\tcd\t\te\xe4\xb8\x96\tf";
        for pad in 0u64..8 {
            let mut line: Vec<u8> = vec![b'p'; pad as usize];
            for &b in tail.iter() {
                line.push(b);
            }
            let want: Counts = ref_counts(&line, ml, Encoding::Utf8);
            let got: Counts = merge_by_tile(&line, pad.max(1), 64, ml, Encoding::Utf8);
            assert_same_counts(got, want);
        }
        Ok(())
    });
}

#[test]
fn count_range_segments_handles_tiny_tiles_mid_scalar_base_offsets_and_size_mismatches() {
    rt::testing::check(|| {
        let all: Wants = all_wants();
        let data: Vec<u8> = tricky_payload();
        let d = &data[..];
        let n: u64 = d.len() as u64;
        {
            let _layer_17 = rt::sys::SystemFs::provide();
            let _layer_18 = rt::sys::SystemEnv::provide();

            let td: TempDir = rt::TempDir::with_prefix("bwc-seg")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let path: Str = rt::path::join(&rt::TempDir::path(td), "mix.bin");
            rt::sys::fs::write(&path, &data)?;
            let fd: Fd = open_read_path(path.as_bytes())?;
            let end_14__ = 'defer_14: {
                let raw: i32 = fd.raw;
                assert!(matches!(
                    count_range_segments(-1, 0, n, all, Encoding::Utf8, 4, 7),
                    None
                ));
                assert!(matches!(
                    count_range_segments(raw, 10, 5, all, Encoding::Utf8, 4, 7),
                    None
                ));
                assert!(matches!(
                    count_range_segments(raw, 0, n, all, Encoding::Utf8, 4, 0),
                    None
                ));
                assert!(matches!(
                    count_range_segments(raw, 0, n + 8, all, Encoding::Utf8, 4, 7),
                    None
                ));
                assert!(matches!(
                    count_range_segments(raw, 0, n - 1, all, Encoding::Utf8, 4, 7),
                    None
                ));
                // Offset 19 lands on the continuation byte of U+00A0 (C2 A0).
                assert_eq!(d[19], 0xa0);
                for &base in [0u64, 19u64].iter() {
                    let want: Counts =
                        ref_counts(&d[base as usize..n as usize], all, Encoding::Utf8);
                    for &tile in [1u64, 3u64, 17u64].iter() {
                        let got = count_range_segments(raw, base, n, all, Encoding::Utf8, 4, tile);
                        assert!(matches!(got, Some(_)));
                        if let Some(c) = got {
                            assert_same_counts(c, want);
                        }
                    }
                }
                assert_eq!(
                    match fd.lseek(0, rt::os::SEEK_CUR) {
                        Ok(v) => v,
                        Err(e) => break 'defer_14 Err(e.into()),
                    },
                    0
                );
                Ok(())
            };
            rt::sys::close_quiet(fd);
            end_14__
        }
    });
}

#[test]
fn count_seekable_fd_parallel_counts_from_current_offset_advances_to_eof_and_rejects_eof() {
    rt::testing::check(|| {
        let all: Wants = all_wants();
        let total_len: u64 = STRIPE_MIN + 4096;
        let mut blk: Vec<u8> = vec![b'a'; 65_536];
        blk[7] = b'\t';
        blk[100] = b' ';
        {
            let _layer_23 = rt::sys::SystemFs::provide();
            let _layer_24 = rt::sys::SystemEnv::provide();

            let td: TempDir = rt::TempDir::with_prefix("bwc-stdin-par")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let root: Str = rt::TempDir::path(td);
            let path: Str = rt::path::join(&root, "big.bin");
            {
                let wf: Fd = rt::sys::fs::open(&path, OpenHow::ReadWriteCreate)?;
                let _wf_guard = Scoped::new(wf, rt::sys::close_quiet);
                for _i in 0u64..(STRIPE_MIN / 65_536) {
                    rt::os::write_all(wf, &blk)?;
                }
                rt::os::write_all(wf, &(&blk)[..4096])?;
            }
            let fd: Fd = open_read_path(path.as_bytes())?;
            let end_20__ = 'defer_20: {
                let raw: i32 = fd.raw;
                let dfd: Fd = match open_read_path(root.as_bytes()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_20 Err(e.into()),
                };
                let end_21__ = 'defer_21: {
                    let mid: u64 = 123;
                    let _ = match fd.lseek(mid as i64, rt::os::SEEK_SET) {
                        Ok(v) => v,
                        Err(e) => break 'defer_21 Err(e.into()),
                    };
                    {
                        let _layer_22 = rt::tasks::deterministic();

                        assert!(matches!(
                            count_seekable_fd_parallel(raw, all, Encoding::Utf8),
                            None
                        ));
                    }
                    assert_eq!(
                        match fd.lseek(0, rt::os::SEEK_CUR) {
                            Ok(v) => v,
                            Err(e) => break 'defer_21 Err(e.into()),
                        },
                        mid
                    );
                    {
                        assert!(matches!(
                            count_seekable_fd_parallel(dfd.raw, all, Encoding::Utf8),
                            None
                        ));
                        if rt::os::cpu_count() > 1 && rt::tasks::width() > 1 {
                            let got = count_seekable_fd_parallel(raw, all, Encoding::Utf8);
                            let want =
                                count_stripe(raw, mid, total_len, total_len, all, Encoding::Utf8);
                            assert!(matches!(got, Some(_)));
                            assert!(matches!(want, Some(_)));
                            if let Some(gc) = got
                                && let Some(wc) = want
                            {
                                assert_same_counts(gc, wc);
                            }
                            assert_eq!(
                                match fd.lseek(0, rt::os::SEEK_CUR) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_21 Err(e.into()),
                                },
                                total_len
                            );
                            assert!(matches!(
                                count_seekable_fd_parallel(raw, all, Encoding::Utf8),
                                None
                            ));
                            assert_eq!(
                                match fd.lseek(0, rt::os::SEEK_CUR) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_21 Err(e.into()),
                                },
                                total_len
                            );
                        }
                        let near_end: u64 = total_len - 100;
                        let _ = match fd.lseek(near_end as i64, rt::os::SEEK_SET) {
                            Ok(v) => v,
                            Err(e) => break 'defer_21 Err(e.into()),
                        };
                        assert!(matches!(
                            count_seekable_fd_parallel(raw, all, Encoding::Utf8),
                            None
                        ));
                        assert_eq!(
                            match fd.lseek(0, rt::os::SEEK_CUR) {
                                Ok(v) => v,
                                Err(e) => break 'defer_21 Err(e.into()),
                            },
                            near_end
                        );
                        Ok(())
                    }
                };
                rt::sys::close_quiet(dfd);
                end_21__
            };
            rt::sys::close_quiet(fd);
            end_20__
        }
    });
}

fn fork_child() -> Result<i32, Errno> {
    // SAFETY: nextest runs one test per process; the harness thread only waits.
    unsafe { rt::host::test::trap_child::fork() }
}

#[test]
fn count_source_and_count_all_with_read_injected_stdio_instead_of_large_regular_fd_0() {
    rt::testing::check(|| {
        let total_len: u64 = STRIPE_MIN + 4096;
        {
            let _layer_28 = rt::sys::SystemFs::provide();
            let _layer_29 = rt::sys::SystemEnv::provide();

            let td: TempDir = rt::TempDir::with_prefix("bwc-stdio-iso")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let path: Str = rt::path::join(&rt::TempDir::path(td), "big.bin");
            {
                let wf: Fd = rt::sys::fs::open(&path, OpenHow::ReadWriteCreate)?;
                let end_25__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_25: {
                    rt::Flow::Value({
                        match rt::sys::fs::truncate(wf, total_len - 1) {
                            Ok(v) => v,
                            Err(e) => break 'defer_25 rt::Flow::Return(Err(e.into())),
                        };
                        let _ = match wf.lseek((total_len - 1) as i64, rt::os::SEEK_SET) {
                            Ok(v) => v,
                            Err(e) => break 'defer_25 rt::Flow::Return(Err(e.into())),
                        };
                        match rt::os::write_all(wf, b"\n") {
                            Ok(v) => v,
                            Err(e) => break 'defer_25 rt::Flow::Return(Err(e.into())),
                        };
                    })
                };
                rt::sys::close_quiet(wf);
                match end_25__ {
                    rt::Flow::Value(()) => {}
                    rt::Flow::Return(v) => return v,
                }
            }
            let fd: Fd = open_read_path(path.as_bytes())?;
            let end_26__ = 'defer_26: {
                let raw: i32 = fd.raw;
                let pid: i32 = match fork_child() {
                    Ok(v) => v,
                    Err(e) => break 'defer_26 Err(e.into()),
                };
                if pid == 0 {
                    let _ = rt::host::test::trap_child::alarm(10);
                    let rc: i32 = {
                        let _layer_27 = rt::sys::stdio::Capture::provide();

                        child_check_stdio_isolation(raw, total_len)
                    };
                    rt::host::sys::proc_sys::_exit(rc);
                }
                let status: i32 = match rt::test::wait_status(pid) {
                    Ok(v) => v,
                    Err(e) => break 'defer_26 Err(e.into()),
                };
                assert_eq!((status & 127), 0);
                assert_eq!(((status >> 8) & 255), 0);
                Ok(())
            };
            rt::sys::close_quiet(fd);
            end_26__
        }
    });
}

#[test]
fn plan_file_batch_stops_at_stdin_fd_aliases_missing_non_regular_and_large_barriers() {
    rt::testing::check(|| {
        let barriers: Vec<Input> = vec![
            Input {
                path: rt::OsPath::from_str("-"),
                stdin: true,
            },
            file_input(b"/dev/stdin"),
            file_input(b"/dev/stdout"),
            file_input(b"/dev/stderr"),
            file_input(b"/dev/fd/0"),
            file_input(b"/dev/fd/3"),
            file_input(b"/dev/fd/\xff"),
            file_input(b"/proc/self/fd/0"),
            file_input(b"/proc/thread-self/fd/0"),
        ];
        for bar in barriers {
            let inps: Vec<Input> = vec![file_input(b"a"), file_input(b"b"), bar, file_input(b"c")];
            let szs: Vec<Sized> = vec![reg_sized(10), reg_sized(20), reg_sized(5), reg_sized(7)];
            let (end_i, bytes) = plan_file_batch(&inps, &szs, 0);
            assert_eq!(end_i, 2);
            assert_eq!(bytes, 30);
            let (at_bar, bar_bytes) = plan_file_batch(&inps, &szs, 2);
            assert_eq!(at_bar, 2);
            assert_eq!(bar_bytes, 0);
        }
        let bad_sizes: [Sized; 3] = [
            Sized::missing(),
            Sized {
                statted: true,
                regular: false,
                len: 0,
                rest: 0,
            },
            reg_sized(STRIPE_MIN),
        ];
        for &bs in bad_sizes.iter() {
            let inps: Vec<Input> = vec![file_input(b"a"), file_input(b"stop"), file_input(b"b")];
            let szs: Vec<Sized> = vec![reg_sized(12), bs, reg_sized(8)];
            let (end_i, bytes) = plan_file_batch(&inps, &szs, 0);
            assert_eq!(end_i, 1);
            assert_eq!(bytes, 12);
        }
        // Literal `-- -`, non-prefix `/dev/fdextra`, and `STRIPE_MIN - 1` remain batchable.
        let ok_inps: Vec<Input> = vec![
            file_input(b"-"),
            file_input(b"/dev/fdextra"),
            file_input(b"big"),
        ];
        let ok_szs: Vec<Sized> = vec![reg_sized(1), reg_sized(2), reg_sized(STRIPE_MIN - 1)];
        let (ok_end, ok_bytes) = plan_file_batch(&ok_inps, &ok_szs, 0);
        assert_eq!(ok_end, 3);
        assert_eq!(ok_bytes, STRIPE_MIN + 2);
        // Bounded by BATCH_MAX_BYTES and BATCH_MAX_FILES.
        let mut cap_inps: Vec<Input> = Vec::new();
        let mut cap_szs: Vec<Sized> = Vec::new();
        for _i in 0u64..10 {
            cap_inps.push(file_input(b"x"));
            cap_szs.push(reg_sized(STRIPE_MIN / 2));
        }
        let (b_end, b_bytes) = plan_file_batch(&cap_inps, &cap_szs, 0);
        assert_eq!(b_end, BATCH_MAX_BYTES / (STRIPE_MIN / 2));
        assert_eq!(b_bytes, BATCH_MAX_BYTES);
        let mut many_inps: Vec<Input> = Vec::new();
        let mut many_szs: Vec<Sized> = Vec::new();
        for _i in 0u64..(BATCH_MAX_FILES + 5) {
            many_inps.push(file_input(b"y"));
            many_szs.push(reg_sized(1));
        }
        let (m_end, m_bytes) = plan_file_batch(&many_inps, &many_szs, 0);
        assert_eq!(m_end, BATCH_MAX_FILES);
        assert_eq!(m_bytes, BATCH_MAX_FILES);
        Ok(())
    });
}

#[test]
fn count_file_batch_preserves_distinct_counts_and_defers_dirs_and_writerless_fifos() {
    rt::testing::check(|| {
        assert!(supports_file_batch(Os::Linux) && !supports_file_batch(Os::MacOs));
        assert!(!supports_file_batch(Os::Windows) && !supports_file_batch(Os::Wasm));
        {
            let _layer_38 = rt::sys::SystemFs::provide();
            let _layer_39 = rt::sys::SystemEnv::provide();
            let _layer_40 = rt::sys::SystemProcess::provide();

            let td: TempDir = rt::TempDir::with_prefix("bwc-batch-dir")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let root: Str = rt::TempDir::path(td);
            let sub: Str = rt::path::join(&root, "dir");
            rt::sys::fs::make_dir_all(&sub)?;
            let fifo: Str = rt::path::join(&root, "pipe");
            assert!(run_sh_arg("PATH=/usr/bin:/bin mkfifo \"$1\"", &fifo));
            let w: Wants = Wants::standard();
            let mut inps: Vec<Input> = Vec::new();
            let mut wants: Vec<Counts> = Vec::new();
            for i in 0u64..6 {
                let p: Str = rt::path::join(&root, &rt::text(&[&"f", &i, &".txt"]));
                let mut body: Str = Str::new();
                for j in 0u64..=i {
                    body.push_str(&rt::text(&[&"tok", &i, &"-", &j, &" extra\n"]));
                }
                rt::sys::write_text(&p, &body)?;
                inps.push(file_input(p.as_bytes()));
                wants.push(counts_of(&body, w, Encoding::Single));
            }
            inps.push(file_input(rt::path::join(&root, "nope.txt").as_bytes()));
            inps.push(file_input(sub.as_bytes()));
            inps.push(file_input(fifo.as_bytes()));
            let mut slots: Vec<FileWorkerSlot> = Vec::new();
            let res = count_file_batch(&inps, w, Encoding::Single, 4, &mut slots);
            assert_eq!(res.len() as u64, 9);
            if !cfg!(target_os = "linux") {
                for &entry in res.iter() {
                    assert!(matches!(entry, None));
                }
                let mut rbuf: Bytes = Bytes::new();
                assert!(matches!(
                    count_file_bytes_batch(inps[0].path.view_of(), w, Encoding::Single, &mut rbuf),
                    None
                ));
                return Ok(());
            }
            for i in 0u64..6 {
                assert!(matches!(res[i as usize], Some(Ok(_))));
                if let Some(Ok(c)) = res[i as usize] {
                    assert_same_counts(c, wants[i as usize]);
                }
            }
            assert!(matches!(res[6], None));
            let mut rbuf: Bytes = Bytes::new();
            let mp = inps[6].path.view_of();
            let miss =
                count_file_bytes(mp, w, Encoding::Single, Sized::missing(), false, &mut rbuf);
            assert!(matches!(
                miss,
                Err(IoError {
                    kind: IoKind::NotFound,
                    ..
                })
            ));
            assert!(matches!(res[7], None));
            assert!(matches!(res[8], None));
            // Reuse slots on a reversed slice to verify no stale outcomes leak across batches.
            let rev: Vec<Input> = vec![
                file_input(inps[5].path.view_of()),
                file_input(inps[0].path.view_of()),
            ];
            let res2 = count_file_batch(&rev, w, Encoding::Single, 2, &mut slots);
            assert_eq!(res2.len() as u64, 2);
            assert!(matches!(res2[0], Some(Ok(_))));
            if let Some(Ok(c0)) = res2[0] {
                assert_same_counts(c0, wants[5]);
            }
            assert!(matches!(res2[1], Some(Ok(_))));
            if let Some(Ok(c1)) = res2[1] {
                assert_same_counts(c1, wants[0]);
            };
            Ok(())
        }
    });
}

#[test]
fn count_file_batch_defers_emfile_to_serial_retry_in_an_isolated_child() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        // Return status out of the block so `td`'s `defer` runs before `std.r#test.skip` (which does not unwind).
        let status: i32 = {
            let _layer_41 = rt::sys::SystemFs::provide();
            let _layer_42 = rt::sys::SystemEnv::provide();
            let _layer_43 = rt::sys::SystemProcess::provide();

            let td: TempDir = rt::TempDir::with_prefix("bwc-emfile")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let path: Str = rt::path::join(&rt::TempDir::path(td), "one.txt");
            let body: Str = Str::lit("alpha beta\n");
            rt::sys::write_text(&path, &body)?;
            let pid: i32 = fork_child()?;
            if pid == 0 {
                let _ = rt::host::test::trap_child::alarm(10);
                rt::host::sys::proc_sys::_exit(child_check_emfile(&path, body.len() as u64));
            }
            rt::test::wait_status(pid)?
        };
        assert_eq!((status & 127), 0);
        let code: i32 = (status >> 8) & 255;
        if code == EMFILE_SKIP_EXIT {
            eprintln!("Skipped: RLIMIT_NOFILE > 65536 and prlimit could not lower it");
            return Ok(());
        }
        assert_eq!(code, 0);
        Ok(())
    });
}

#[test]
fn multi_file_parallel_batch_covers_64_operands_errors_stdin_barrier_and_broken_pipe() {
    rt::testing::check(|| {
        {
            let _layer_56 = rt::sys::SystemFs::provide();
            let _layer_57 = rt::sys::SystemEnv::provide();

            let td: TempDir = rt::TempDir::with_prefix("bwc-batch")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let root: Str = rt::TempDir::path(td);
            let sub: Str = rt::path::join(&root, "dir");
            rt::sys::fs::make_dir_all(&sub)?;
            let mut args: Vec<Str> = Vec::new();
            let mut want_out: Bytes = Bytes::new();
            let mut total: Counts = Counts::new(Encoding::Single);
            let w: Wants = Wants::standard();
            let stdin_body: Str = Str::lit("in one\n");
            for i in 0u64..64 {
                let p: Str = rt::path::join(&root, &rt::text(&[&"f", &i, &".txt"]));
                let mut body: Str = Str::new();
                for _r in 0u64..=(i % 5) {
                    body.push_str(&rt::text(&[&"w", &i, &" "]));
                }
                for _l in 0u64..=(i % 3) {
                    body.push_str("x\n");
                }
                rt::sys::write_text(&p, &body)?;
                let c: Counts = counts_of(&body, w, Encoding::Single);
                add(&mut total, c);
                push_row(&mut want_out, w, c, 7, p.as_bytes());
                args.push(p);
                if i == 29 {
                    args.push(rt::path::join(&root, "missing.txt"));
                    args.push(sub.clone());
                    push_row(
                        &mut want_out,
                        w,
                        Counts::new(Encoding::Single),
                        7,
                        sub.as_bytes(),
                    );
                    args.push(Str::lit("-"));
                    let sc: Counts = counts_of(&stdin_body, w, Encoding::Single);
                    add(&mut total, sc);
                    push_row(&mut want_out, w, sc, 7, b"-");
                }
            }
            assert!(args.len() as u64 >= PAR_STAT_MIN_FILES);
            push_row(&mut want_out, w, total, 7, b"total");
            {
                let _layer_47 = rt::sys::stdio::Capture::provide();

                rt::sys::stdio::Capture::feed_text(&stdin_body);
                assert_eq!(exec_words(&args), 1);
                assert_eq!(
                    &*rt::sys::stdio::Capture::stdout_text()?,
                    &*bytes_to_str(&want_out)?
                );
                let err: Str = rt::text::from_utf8_lossy(&rt::sys::stdio::Capture::stderr_bytes());
                assert!(rt::text::find(&err, "missing.txt")? < rt::text::find(&err, &sub)?);
            }
            {
                let _layer_48 = rt::sys::stdio::BrokenPipe::provide();

                assert_eq!(exec_words(&args), 0);
            }
            // Let f0.txt's initial flush succeed, then fail the second write_out (f1..f29 batch flush)
            // with EPIPE: must return 0 without reporting missing.txt or sub, or reading stdin.
            let st1 = std::sync::Arc::new(rt::sync::Mutex::new(PipeBreakState {
                writes: 0,
                rejected: Str::new(),
            }));
            let mut st1_scope = Scoped::new(st1, drop);
            let st1 = &mut *st1_scope;
            {
                let _layer_50 = rt::sys::stdio::Capture::provide();

                rt::sys::stdio::Capture::feed_text(&stdin_body);
                let rc: u8 = {
                    let _layer_49 = BreakPipeAfterStdio::provide(1, st1.clone());

                    exec_words(&args)
                };
                assert_eq!(rc, 0);
                let out: Str = rt::sys::stdio::Capture::stdout_text()?;
                assert!(out.contains("f0.txt") && !out.contains("f1.txt"));
                assert_eq!(rt::sys::stdio::Capture::stderr_bytes().len() as u64, 0);
                assert_eq!(
                    rt::sys::stdio::Capture::stdin_left(),
                    stdin_body.len() as u64
                );
            }
            let (w1, rej1) = pipe_break_snapshot(st1);
            assert!(
                w1 == 2
                    && rej1.contains("f1.txt")
                    && rej1.contains("f29.txt")
                    && !rej1.contains("f30.txt")
            );
            // After missing.txt sets `bad`, a later EPIPE on the post-stdin batch (f30..f63) preserves exit 1.
            let st_bad = std::sync::Arc::new(rt::sync::Mutex::new(PipeBreakState {
                writes: 0,
                rejected: Str::new(),
            }));
            let mut st_bad_scope = Scoped::new(st_bad, drop);
            let st_bad = &mut *st_bad_scope;
            {
                let _layer_52 = rt::sys::stdio::Capture::provide();

                rt::sys::stdio::Capture::feed_text(&stdin_body);
                let rc: u8 = {
                    let _layer_51 = BreakPipeAfterStdio::provide(3, st_bad.clone());

                    exec_words(&args)
                };
                assert_eq!(rc, 1);
            }
            let (wb, rejb) = pipe_break_snapshot(st_bad);
            assert!(wb == 4 && rejb.contains("f30.txt"));
            // All-valid run exceeding BATCH_MAX_FILES (no error operand to trigger a pre-error flush):
            // on multi-worker Linux, write #2 must be the end-of-batch flush of the first 256 f1.txt rows,
            // stopping strictly before the trailing f2.txt.
            if supports_file_batch(target_os()) && rt::os::cpu_count() > 1 && rt::tasks::width() > 1
            {
                let f0: Str = rt::path::join(&root, "f0.txt");
                let f1: Str = rt::path::join(&root, "f1.txt");
                let f2: Str = rt::path::join(&root, "f2.txt");
                // Each rendered f1 row is `f1.len() + 16` bytes (width 4 for 2,580 total bytes);
                // ensure the whole 256-row batch fits under OUT_BUF_BYTES so line-449 end-of-batch flush fires.
                if (f1.len() as u64 + 16) * BATCH_MAX_FILES < OUT_BUF_BYTES {
                    let mut valid_args: Vec<Str> = vec![f0];
                    for _k in 0u64..BATCH_MAX_FILES {
                        valid_args.push(f1.clone());
                    }
                    valid_args.push(f2.clone());
                    let st2 = std::sync::Arc::new(rt::sync::Mutex::new(PipeBreakState {
                        writes: 0,
                        rejected: Str::new(),
                    }));
                    let mut st2_scope = Scoped::new(st2, drop);
                    let st2 = &mut *st2_scope;
                    {
                        let _layer_55 = rt::sys::stdio::Capture::provide();

                        let rc: u8 = {
                            let _layer_54 = BreakPipeAfterStdio::provide(1, st2.clone());

                            exec_words(&valid_args)
                        };
                        assert_eq!(rc, 0);
                        assert_eq!(rt::sys::stdio::Capture::stderr_bytes().len() as u64, 0);
                    }
                    let (w2, rej2) = pipe_break_snapshot(st2);
                    assert!(
                        w2 == 2
                            && rt::text::count(&rej2, &f1) == BATCH_MAX_FILES
                            && !rej2.contains(&*f2)
                    );
                }
            };
            Ok(())
        }
    });
}

pub(crate) fn proc_state(pid: i32) -> u8 {
    let Ok(fd) = open_read_flags(
        rt::text(&[&"/proc/", &pid, &"/stat"]).as_bytes(),
        rt::os::O_RDONLY,
    ) else {
        return 0;
    };
    let mut buf: Bytes = Bytes::with_capacity(256);
    let got: u64 = rt::bytes::bytes_::read_from_fd(&mut buf, fd, 256)
        .ok()
        .unwrap_or(0);
    rt::os::close_quiet(fd);
    let mut rp: u64 = got;
    for k in 0u64..got {
        if buf[k as usize] == b')' {
            rp = k;
        }
    }
    if rp + 2 < got {
        buf[(rp + 2) as usize]
    } else {
        0
    }
}

pub(crate) fn wait_proc_sleeping(pid: i32) -> bool {
    for _i in 0u64..2500 {
        let st: u8 = proc_state(pid);
        if st == b'S' {
            return true;
        }
        if st == 0 || st == b'Z' || st == b'X' {
            return false;
        }
        rt::sys::clock::sleep(rt::Duration { ns: 2 * 1_000_000 });
    }
    false
}

pub(crate) fn child_check_fd0_aliases(raw: i32, first: &str, sym: &str) -> i32 {
    if matches!(rt::host::test::trap_child::dup2(raw, 0), Err(_)) {
        return 2;
    }
    let lw: Wants = Wants {
        lines: true,
        words: false,
        bytes: false,
        chars: false,
        max_line: false,
    };
    let (second, tot) = if cfg!(target_os = "linux") {
        (Str::lit("16"), Str::lit("33"))
    } else {
        (Str::lit(" 0"), Str::lit("17"))
    };
    for alias in [Str::lit("/dev/./fd/0"), rt::owned(&sym)].iter() {
        if !matches!(seek_raw(0, 0, rt::os::SEEK_SET), Some(0)) {
            return 3;
        }
        rt::sys::stdio::Capture::clear_stdout();
        let inps: Vec<Input> = vec![
            file_input(first.as_bytes()),
            file_input(alias.as_bytes()),
            file_input(alias.as_bytes()),
        ];
        if count_all_with(
            &Options {
                want: lw,
                inputs: inps,
            },
            StdinMode::Service,
        ) != 0
        {
            return 4;
        }
        let want: Str = rt::text(&[
            &"      1 ",
            &first,
            &"\n     16 ",
            &alias,
            &"\n     ",
            &second,
            &" ",
            &alias,
            &"\n     ",
            &tot,
            &" total\n",
        ]);
        if !matches!(rt::sys::stdio::Capture::stdout_text(), Ok(txt) if txt == want) {
            return 5;
        }
    }
    0
}

#[test]
fn alternate_fd_0_spellings_and_symlinks_match_platform_open_file_description_semantics() {
    rt::testing::check(|| {
        let mut data: Vec<u8> = vec![b'a'; 1_048_576];
        for k in 0u64..16 {
            data[((k + 1) * 65_536 - 1) as usize] = b'\n';
        }
        {
            let _layer_64 = rt::sys::SystemFs::provide();
            let _layer_65 = rt::sys::SystemEnv::provide();

            let td: TempDir = rt::TempDir::with_prefix("bwc-fd0-alias")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let root: Str = rt::TempDir::path(td);
            let first: Str = rt::path::join(&root, "first.txt");
            let big: Str = rt::path::join(&root, "big.bin");
            let sym: Str = rt::path::join(&root, "fd0_link");
            rt::sys::write_text(&first, "head\n")?;
            rt::sys::fs::write(&big, &data)?;
            rt::sys::fs::symlink("/dev/fd/0", &sym)?;
            let fd: Fd = open_read_path(big.as_bytes())?;
            let end_62__ = 'defer_62: {
                let raw: i32 = fd.raw;
                let pid: i32 = match fork_child() {
                    Ok(v) => v,
                    Err(e) => break 'defer_62 Err(e.into()),
                };
                if pid == 0 {
                    let _ = rt::host::test::trap_child::alarm(10);
                    let rc: i32 = {
                        let _layer_63 = rt::sys::stdio::Capture::provide();

                        child_check_fd0_aliases(raw, &first, &sym)
                    };
                    rt::host::sys::proc_sys::_exit(rc);
                }
                let status: i32 = match rt::test::wait_status(pid) {
                    Ok(v) => v,
                    Err(e) => break 'defer_62 Err(e.into()),
                };
                assert!((status & 127) == 0 && ((status >> 8) & 255) == 0);
                Ok(())
            };
            rt::sys::close_quiet(fd);
            end_62__
        }
    });
}

#[test]
fn count_file_batch_does_not_complete_a_waiting_fifo_writer_rendezvous() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        {
            let _layer_67 = rt::sys::SystemFs::provide();
            let _layer_68 = rt::sys::SystemEnv::provide();
            let _layer_69 = rt::sys::SystemProcess::provide();
            let _layer_70 = rt::sys::clock::Live::provide();

            let td: TempDir = rt::TempDir::with_prefix("bwc-fifo-wait")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let fifo: Str = rt::path::join(&rt::TempDir::path(td), "pipe");
            assert!(run_sh_arg("PATH=/usr/bin:/bin mkfifo \"$1\"", &fifo));
            let pid: i32 = fork_child()?;
            if pid == 0 {
                let _ = rt::host::test::trap_child::alarm(10);
                let rc: i32 = match open_read_flags(fifo.as_bytes(), rt::os::O_WRONLY) {
                    Ok(wf) => {
                        let wr = rt::os::write_all(wf, b"alpha beta\ngamma\n");
                        rt::os::close_quiet(wf);
                        if matches!(wr, Ok(_)) { 0 } else { 3 }
                    }
                    Err(_) => 2,
                };
                rt::host::sys::proc_sys::_exit(rc);
            }
            let mut reaped: bool = false;
            let end_66__ = 'defer_66: {
                let _ = rt::host::test::trap_child::alarm(15);
                assert!(wait_proc_sleeping(pid));
                let w: Wants = Wants::standard();
                {
                    let inps: Vec<Input> = vec![file_input(fifo.as_bytes())];
                    let mut slots: Vec<FileWorkerSlot> = Vec::new();
                    let res = count_file_batch(&inps, w, Encoding::Single, 2, &mut slots);
                    assert!(res.len() == 1 && matches!(res[0], None));
                    let mut st: SpawnStatus = SpawnStatus { value: 0 };
                    let alive: i32 =
                        match rt::host::test::trap_child::wait(pid, &mut st, rt::sys::WNOHANG) {
                            Ok(v) => v,
                            Err(e) => break 'defer_66 Err(e.into()),
                        };
                    if alive > 0 {
                        reaped = true;
                    }
                    assert!(alive == 0 && proc_state(pid) == b'S');
                    let mut rbuf: Bytes = Bytes::new();
                    let c: Counts = match count_file_bytes(
                        fifo.as_bytes(),
                        w,
                        Encoding::Single,
                        Sized::missing(),
                        false,
                        &mut rbuf,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_66 Err(e.into()),
                    };
                    assert!(c.lines == 2 && c.words == 3 && c.bytes == 17);
                }
                let status: i32 = match rt::test::wait_status(pid) {
                    Ok(v) => v,
                    Err(e) => break 'defer_66 Err(e.into()),
                };
                reaped = true;
                assert!((status & 127) == 0 && ((status >> 8) & 255) == 0);
                Ok(())
            };
            {
                let _ = rt::host::test::trap_child::alarm(0);
                if !reaped {
                    let _ = rt::host::sys::proc_sys::kill(pid, rt::sys::SIGKILL);
                    let _ = rt::test::wait_status(pid);
                }
            }
            end_66__
        }
    });
}

/// Waits until the parent clears `O_NONBLOCK` on the shared pipe read description (Linux has no
/// pollable event for `F_SETFL`), then writes the trailing chunk and closes `write_fd`.
pub(crate) fn child_write_after_blocking(read_fd: i32, write_fd: i32) -> i32 {
    let mut rc: i32 = 2;
    for _i in 0u64..4000 {
        let fl: i32 = match rt::host::os::libc::fcntl(read_fd, rt::os::F_GETFL, 0) {
            Ok(v) => v,
            Err(_) => {
                rc = 3;
                break;
            }
        };
        if (fl & rt::os::O_NONBLOCK) == 0 {
            let wr = rt::os::write_raw_all(write_fd, b"gamma\n");
            rc = if matches!(wr, Ok(_)) { 0 } else { 4 };
            break;
        }
        rt::sys::clock::sleep(rt::Duration { ns: 1 * 1_000_000 });
    }
    rt::os::close_quiet(rt::os::from_raw(write_fd));
    rc
}

#[test]
fn count_batch_fd_defers_initial_wouldblock_and_clears_o_nonblock_mid_stream() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        {
            let _layer_74 = rt::sys::clock::Live::provide();

            let mut pair: PipePair = PipePair {
                read: -1,
                write: -1,
            };
            let _ = rt::host::test::trap_child::pipe(&mut pair)?;
            let rfd: Fd = rt::os::from_raw(pair.read);
            let _rfd_guard = Scoped::new(rfd, rt::os::close_quiet);
            let mut w_open: bool = true;
            let end_72__ = 'defer_72: {
                match rt::os::fcntl_nonblocking(pair.read, true) {
                    Ok(v) => v,
                    Err(e) => break 'defer_72 Err(e.into()),
                };
                let w: Wants = Wants::standard();
                let mut buf: Bytes = Bytes::with_capacity(READ_CHUNK as usize);
                // Initial EAGAIN before any byte is read defers to serial retry and keeps O_NONBLOCK.
                assert!(matches!(
                    count_batch_fd(rfd, w, Encoding::Single, &mut buf),
                    None
                ));
                assert!(
                    ((match rt::host::os::libc::fcntl(pair.read, rt::os::F_GETFL, 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_72 Err(e.into()),
                    }) & rt::os::O_NONBLOCK)
                        != 0
                );
                // Mid-stream EAGAIN clears O_NONBLOCK once and finishes reading without losing bytes.
                match rt::os::write_raw_all(pair.write, b"alpha beta\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_72 Err(e.into()),
                };
                let pid: i32 = match fork_child() {
                    Ok(v) => v,
                    Err(e) => break 'defer_72 Err(e.into()),
                };
                if pid == 0 {
                    let _ = rt::host::test::trap_child::alarm(10);
                    rt::host::sys::proc_sys::_exit(child_write_after_blocking(
                        pair.read, pair.write,
                    ));
                }
                w_open = false;
                rt::os::close_quiet(rt::os::from_raw(pair.write));
                let mut reaped: bool = false;
                let end_73__ = 'defer_73: {
                    let _ = rt::host::test::trap_child::alarm(15);
                    let got = count_batch_fd(rfd, w, Encoding::Single, &mut buf);
                    let Some(Ok(c)) = got else {
                        assert!(false);
                        break 'defer_73 Ok(());
                    };
                    assert!(c.lines == 2 && c.words == 3 && c.bytes == 17);
                    assert_eq!(
                        ((match rt::host::os::libc::fcntl(pair.read, rt::os::F_GETFL, 0) {
                            Ok(v) => v,
                            Err(e) => break 'defer_73 Err(e.into()),
                        }) & rt::os::O_NONBLOCK),
                        0
                    );
                    let status: i32 = match rt::test::wait_status(pid) {
                        Ok(v) => v,
                        Err(e) => break 'defer_73 Err(e.into()),
                    };
                    reaped = true;
                    assert!((status & 127) == 0 && ((status >> 8) & 255) == 0);
                    Ok(())
                };
                {
                    let _ = rt::host::test::trap_child::alarm(0);
                    if !reaped {
                        let _ = rt::host::sys::proc_sys::kill(pid, rt::sys::SIGKILL);
                        let _ = rt::test::wait_status(pid);
                    }
                }
                end_73__
            };
            if w_open {
                rt::os::close_quiet(rt::os::from_raw(pair.write));
            }
            end_72__
        }
    });
}

#[derive(Clone, Debug)]
pub(crate) struct PipeBreakState {
    pub(crate) writes: u64,
    pub(crate) rejected: Str,
}

pub(crate) fn pipe_break_snapshot(
    state: &std::sync::Arc<rt::sync::Mutex<PipeBreakState>>,
) -> (u64, Str) {
    (|st: &mut PipeBreakState| (st.writes, st.rejected.clone()))(&mut *state.lock())
}

/// Forwards the first `allow` `write_out` calls to the outer `Stdio`, then fails with `EPIPE`
/// while recording the first rejected payload so tests can verify exact flush boundaries.
pub struct BreakPipeAfterStdio {
    allow: u64,
    state: std::sync::Arc<rt::sync::Mutex<PipeBreakState>>,
}
impl BreakPipeAfterStdio {
    pub fn provide(
        allow: u64,
        state: std::sync::Arc<rt::sync::Mutex<PipeBreakState>>,
    ) -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self { allow, state });
        rt::sys::STDIO.provide(layer)
    }
}
impl rt::sys::Stdio for BreakPipeAfterStdio {
    fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
        rt::sys::stdio::read_in(into)
    }
    fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
        let reject: bool = (|st: &mut PipeBreakState| -> bool {
            st.writes += 1;
            if st.writes > self.allow {
                if st.writes == self.allow + 1 {
                    st.rejected = rt::text::from_utf8_lossy(bytes);
                }
                true
            } else {
                false
            }
        })(&mut *self.state.lock());
        if reject {
            return Err(rt::sys::io_of(libc::EPIPE, "<stdout>"));
        }
        rt::sys::stdio::write_out(bytes)
    }
    fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::stdio::write_err_bytes(bytes)
    }
    fn eprintln(&self, s: &str) {
        rt::sys::stdio::eprintln(s);
    }
    fn is_tty(&self, fd: i32) -> bool {
        rt::sys::stdio::is_tty(fd)
    }
}
