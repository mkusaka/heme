//! Files named by scripts and operands, streaming, and failing streams.
use super::*;
use crate::fast::SliceOp;
use crate::io::{BUF, InPlace};
use std::fs::File;
use std::os::fd::{AsRawFd, FromRawFd};

/// What a run over input that arrives in `chunks` did.
struct Lockstep {
    code: u8,
    out_text: String,
    /// Standard output at the time of each read.
    snaps: Vec<String>,
    /// The watched file at the time of each read.
    file_snaps: Vec<String>,
    reads: u64,
    writes: usize,
    max_write: usize,
}

fn run_lockstep(words: &[&str], chunks: &[&str], watch: &str, fault: WriteFault) -> Lockstep {
    let sizes: Vec<usize> = chunks.iter().map(|c| c.len()).collect();
    world::with(|w| {
        w.streams(chunks.concat().as_bytes(), &sizes);
        w.watch = (!watch.is_empty()).then(|| w.path(watch.as_ref()));
        w.fault = fault;
    });
    let code = crate::start(words.iter().map(|w| w.as_bytes().to_vec()).collect());
    world::with(|w| {
        w.fault = WriteFault::None;
        Lockstep {
            code,
            out_text: String::from_utf8_lossy(&w.out).into(),
            snaps: w.snaps.clone(),
            file_snaps: w.file_snaps.clone(),
            reads: w.reads,
            writes: w.write_sizes.len(),
            max_write: w.write_sizes.iter().copied().max().unwrap_or(0),
        }
    })
}

#[track_caller]
fn assert_lockstep_snaps(words: &[&str], chunks: &[&str], want: &str, snaps: &[&str]) {
    let r = run_lockstep(words, chunks, "", WriteFault::None);
    assert_eq!((r.code, &r.out_text[..]), (0, want));
    assert_eq!(r.snaps, snaps);
}

#[track_caller]
fn assert_lockstep_fault(words: &[&str], fault: WriteFault, code: u8, reads: u64) {
    let r = run_lockstep(words, &["1\n", "2\n"], "", fault);
    assert_eq!((r.code, r.reads), (code, reads));
}

#[track_caller]
#[allow(clippy::too_many_arguments)]
fn assert_lockstep_stop(
    words: &[&str],
    chunks: &[&str],
    fault: WriteFault,
    code: u8,
    want: &str,
    reads: u64,
    writes: usize,
    max: usize,
) {
    let r = run_lockstep(words, chunks, "", fault);
    assert_eq!((r.code, &r.out_text[..]), (code, want));
    assert_eq!((r.reads, r.writes, r.max_write), (reads, writes, max));
}

#[track_caller]
fn assert_counted(words: &[&str], stdin: &str, want: &str, sizes: &[usize]) {
    let _world = world::enter();
    assert_exec_in_fs_ok(words, stdin, want);
    assert_eq!(world::with(|w| w.write_sizes.clone()), sizes);
}

#[test]
fn file_routing_r_r_cursors_w_w_s_w_and_dev_std_work_hermetically() {
    {
        let _world = world::enter();
        write_text("/rn.txt", "R1\n");
        let bre = cfg();
        assert_sed("r /rn.txt\nN", "a\n", "a\nR1\n", bre);
        assert_sed("r /rn.txt\nN", "a\nb\n", "R1\na\nb\n", bre);
        assert_sed(
            "r /rn.txt\nN;s/\\n/ /",
            "a\nb\nc\n",
            "R1\na b\nc\nR1\n",
            bre,
        );
    }

    {
        let _world = world::enter();
        assert_exec_in_fs_ok(&["s/foo/bar/g"], "foo one\nfoo two", "bar one\nbar two");
        assert_exec_in_fs_ok(&["1!G;h;$!d"], "1\n2\n3\n", "3\n2\n1\n");

        write_text("/data.txt", "alpha\nbeta\n");
        assert_exec_in_fs_ok(&["-f", "-", "/data.txt"], "s/a/A/g\n", "AlphA\nbetA\n");

        write_text("/inc.txt", "INC\n");
        write_text("/rlines.txt", "R1\nR2\n");
        write_text("/f1.txt", "one\n");
        write_text("/f2.txt", "two");
        write_text(
            "/prog.sed",
            "F\n1,2R /rlines.txt\n1r /inc.txt\n2r /no_such_r.txt\ns/o/O/w /sub.txt\nw /all.txt\nw /dev/stderr\n",
        );

        let (cm, om, em) = exec_in_fs(&["-f", "/prog.sed", "/f1.txt", "-", "/f2.txt"], "mid\n");
        assert_eq!(cm, 0);
        assert_eq!(om, "/f1.txt\nOne\nR1\nINC\n-\nmid\nR2\n/f2.txt\ntwO");
        assert_eq!(em, "One\nmid\ntwO");
        assert_eq!(read_text("/sub.txt"), "One\ntwO");
        assert_eq!(read_text("/all.txt"), "One\nmid\ntwO");

        assert_exec_in_fs_ok(
            &["-n", "N;W /first.txt\nw /dev/stdout"],
            "L1\nL2\n",
            "L1\nL2\n",
        );
        assert_eq!(read_text("/first.txt"), "L1\n");

        make_dir_all("/adir");
        let (cef, oef, eef) = exec_in_fs(&["s/one/ONE/g", "/missing.txt", "/adir", "/f1.txt"], "");
        assert_eq!(cef, 2);
        assert_eq!(oef, "ONE\n");
        assert!(eef.contains("can't read /missing.txt"));
        assert!(eef.contains("can't read /adir"));

        let (cev, oev, eev) = exec_in_fs(&["F", "/missing.txt", "/adir", "/f1.txt"], "");
        assert_eq!(cev, 2);
        assert_eq!(oev, "/f1.txt\none\n");
        assert!(eev.contains("can't read /missing.txt"));
        assert!(eev.contains("can't read /adir"));

        let (cfe, _, efe) = exec_in_fs(&["-f", "/no_such_script.sed", "/f1.txt"], "");
        assert_eq!(cfe, 4);
        assert!(efe.contains("couldn't open file /no_such_script.sed"));
        let (cwe, _, ewe) = exec_in_fs(&["w /no_such_dir/out.txt", "/f1.txt"], "");
        assert_eq!(cwe, 4);
        assert!(ewe.contains("couldn't open file /no_such_dir/out.txt"));

        let raw_in = b"\xff\xfeok\n\x80\xc3\x28";
        write_text("/raw.bin", raw_in);
        assert_exec_bytes_stderr(&["-n", "w /dev/stderr", "/raw.bin"], b"", raw_in);
        let want_first = b"\xff\xfeok\n";
        assert_exec_bytes_stderr(&["-n", "1W /dev/stderr", "/raw.bin"], b"", want_first);
        let want_sub = b"\xff\xfeOK\n";
        assert_exec_bytes_stderr(&["-n", "s/ok/OK/w /dev/stderr", "/raw.bin"], b"", want_sub);

        write_text("/c1.txt", "first");
        write_text("/c2.txt", "second");
        assert_exec_bytes_stderr(
            &["-n", "w /dev/stderr", "/c1.txt", "/c2.txt"],
            b"",
            b"first\nsecond",
        );

        let nul_in = b"a1\0\xff2\0tail";
        assert_exec_bytes_stderr(&["-n", "-z", "w /dev/stderr"], nul_in, nul_in);

        assert_exec_in_fs_ok(&["-n", "s/a/1/;p;s/1/2/;w /dev/stdout"], "a\n", "1\n2\n");
        assert_exec_in_fs_ok(&["w /dev/stdout"], "a\nb", "a\na\nb\nb");

        write_text("/nums", "1\n2\n3\n");
        write_text("/letters", "A\nB\n");
        assert_exec_in_fs_ok(
            &["-e", "1R /nums", "-e", "2R /nums"],
            "x\ny\n",
            "x\n1\ny\n2\n",
        );
        assert_exec_in_fs_ok(
            &["-s", "R /nums\nR /letters\nR /nums", "/letters", "/letters"],
            "",
            "A\n1\nA\n2\nB\n3\nB\nA\n1\nA\n2\nB\n3\nB\n",
        );

        write_text("/empty.txt", "");
        write_text("/one.txt", "x");
        assert_exec_in_fs_ok(&["R /empty.txt"], "hi", "hi");
        assert_exec_in_fs_ok(&["R /missing.txt"], "hi", "hi");
        assert_exec_in_fs_ok(&["R /one.txt"], "hi", "hi\nx");
        assert_exec_in_fs_ok(&["r /empty.txt"], "hi", "hi\n");
    }

    {
        let _world = world::enter();
        write_text("/in.txt", "hi\n");
        world::with(|w| w.fail_stderr = true);
        assert_eq!(exec_code(&["-n", "w /dev/stderr", "/in.txt"]), 4);
    }
}

#[test]
fn separate_file_mode_isolates_hold_state_preserves_exit_codes_on_quit_and_bounds_lookahead() {
    let sep_cfg = Cfg {
        separate: true,
        files: 2,
        ..cfg()
    };
    assert!(matches!(
        plan_of("1q", sep_cfg),
        Some(Plan::Slice {
            op: SliceOp::Quit(_),
            ..
        })
    ));
    assert!(matches!(
        plan_of("1q 0", sep_cfg),
        Some(Plan::Slice {
            op: SliceOp::Quit(_),
            ..
        })
    ));
    assert!(matches!(
        plan_of("1q 5", sep_cfg),
        Some(Plan::Slice {
            op: SliceOp::Quit(_),
            ..
        })
    ));

    {
        let _world = world::enter();
        write_text("/f1.txt", "abc");
        write_text("/f2.txt", "def\n");
        assert_exec_in_fs_ok(&["-s", "-n", "-e", "/abc/h", "-e", "/def/{g;p}"], "", "");
        assert_exec_in_fs_ok(
            &[
                "-s",
                "-n",
                "-e",
                "/abc/h",
                "-e",
                "/def/{g;p}",
                "/f1.txt",
                "/f2.txt",
            ],
            "",
            "\n",
        );
        let (c2, o2, e2) = exec_in_fs(
            &[
                "-s",
                "-n",
                "-e",
                "/abc/h",
                "-e",
                "/def/{G;p}",
                "/f1.txt",
                "/f2.txt",
            ],
            "",
        );
        let (c4, o4, e4) = exec_in_fs(&["-n", "-e", "/def/{G;p}", "/f2.txt"], "");
        assert_eq!(c2, 0);
        assert_eq!(e2, "");
        assert_eq!(o2, "def\n\n");
        assert_eq!(o2, o4);
        assert_eq!(c4, 0);
        assert_eq!(e4, "");
        assert_exec_in_fs_ok(
            &[
                "-s",
                "-n",
                "-e",
                "/abc/h",
                "-e",
                "/def/{x;p}",
                "/f1.txt",
                "/f2.txt",
            ],
            "",
            "\n",
        );

        write_text("/a.txt", "a1\na2\n");
        write_text("/b.txt", "b1\nb2\n");
        write_text("/one.txt", "only\n");
        write_text("/nonl.txt", "nonl");
        write_text("/empty.txt", "");

        let (cf1, of1, ef1) = exec_in_fs(
            &["-s", "1q", "/missing.txt", "/a.txt", "/later_missing.txt"],
            "",
        );
        assert_eq!(cf1, 2);
        assert_eq!(of1, "a1\n");
        assert!(ef1.contains("can't read /missing.txt"));
        assert!(!ef1.contains("/later_missing.txt"));
        let miss_q = [
            ("1q 0", "/a.txt", "a1\n"),
            ("2q", "/one.txt", "only\n"),
            ("q", "/a.txt", "a1\n"),
            ("1Q", "/a.txt", ""),
            ("1Q 0", "/a.txt", ""),
        ];
        for (sc, f, want) in miss_q {
            assert_exec_in_fs_err(
                &["-s", sc, "/missing.txt", f],
                "",
                2,
                want,
                "can't read /missing.txt",
            );
        }
        assert_exec_in_fs_err(
            &["-s", "-u", "1q", "/missing.txt", "/a.txt"],
            "",
            2,
            "a1\n",
            "can't read /missing.txt",
        );
        assert_exec_in_fs_err(
            &["-s", "-u", "1q 0", "/missing.txt", "/a.txt"],
            "",
            2,
            "a1\n",
            "can't read /missing.txt",
        );

        let (c5_ok, o5_ok, e5_ok) = exec_in_fs(&["-s", "1q 5", "/a.txt"], "");
        assert_eq!(c5_ok, 5);
        assert_eq!(o5_ok, "a1\n");
        assert_eq!(e5_ok, "");
        assert_exec_in_fs_err(
            &["-s", "1q 5", "/missing.txt", "/a.txt"],
            "",
            5,
            "a1\n",
            "can't read /missing.txt",
        );
        assert_exec_in_fs_err(
            &["-s", "-u", "1q 5", "/missing.txt", "/a.txt"],
            "",
            5,
            "a1\n",
            "can't read /missing.txt",
        );

        let q_no_open = [
            ("1p;1q", "/one.txt", "only\n"),
            ("1p;1q", "/nonl.txt", "nonl\n"),
            ("1p;1q", "/a.txt", "a1\n"),
            ("$p;$q", "/a.txt", "a2\n"),
        ];
        for (sc, f, want) in q_no_open {
            assert_exec_in_fs_ok(&["-s", "-n", sc, f, "/missing.txt"], "", want);
        }
        assert_exec_in_fs_ok(&["-s", "1Q", "/one.txt", "/missing.txt"], "", "");

        let ls = run_lockstep(
            &["-s", "-n", "1p;1q", "/one.txt", "-"],
            &["stdin\n"],
            "",
            WriteFault::None,
        );
        assert_eq!(ls.code, 0);
        assert_eq!(ls.out_text, "only\n");
        assert_eq!(ls.reads, 0);

        assert_exec_in_fs_ok(&["-s", "-n", "$p", "/a.txt", "/b.txt"], "", "a2\nb2\n");
        assert_exec_in_fs_ok(&["-s", "-n", "$p", "/nonl.txt", "/b.txt"], "", "nonl\nb2\n");
        assert_exec_in_fs_err(
            &["-s", "-n", "$p", "/a.txt", "/missing.txt"],
            "",
            2,
            "a2\n",
            "can't read /missing.txt",
        );
        assert_exec_in_fs_err(
            &["-s", "1q", "/empty.txt", "/missing.txt"],
            "",
            2,
            "",
            "can't read /missing.txt",
        );
        assert_exec_in_fs_ok(
            &["-s", "n;s/^/>/", "/one.txt", "/b.txt"],
            "",
            "only\nb1\n>b2\n",
        );
        assert_exec_in_fs_ok(
            &["-s", "N;s/\\n/:/", "/one.txt", "/b.txt"],
            "",
            "only\nb1:b2\n",
        );

        assert_exec_in_fs_ok(&["-n", "$p", "/a.txt", "/empty.txt"], "", "a2\n");
        assert_exec_in_fs_ok(&["-n", "$p", "/nonl.txt", "/empty.txt"], "", "nonl");
        assert_exec_in_fs_err(
            &["-n", "$p;$q", "/a.txt", "/missing.txt"],
            "",
            2,
            "a2\n",
            "can't read /missing.txt",
        );
    }
}

#[test]
fn unbuffered_streaming_lockstep_flushing_write_faults_and_chunked_long_lines_work_cleanly() {
    {
        let _world = world::enter();
        world::with(|w| w.fault = WriteFault::BrokenPipe);
        write_text("/in.txt", "alpha\nbeta\n");
        assert_eq!(exec_code(&["--help"]), 0);
        assert_eq!(exec_code(&["--version"]), 0);
        assert_eq!(exec_code(&["s/a/A/g", "/in.txt"]), 0);
        assert_eq!(exec_code(&["G", "/in.txt"]), 0);
        assert_eq!(exec_code(&["q 5", "/in.txt"]), 0);
        assert_eq!(exec_code(&["-n", "w /dev/stdout", "/in.txt"]), 0);
        assert_eq!(exec_code(&["-i", "w /dev/stdout\ns/a/A/g", "/in.txt"]), 0);
        assert_eq!(read_text("/in.txt"), "AlphA\nbetA\n");
    }

    {
        let _world = world::enter();
        world::with(|w| w.fault = WriteFault::Full);
        write_text("/in.txt", "alpha\nbeta\n");
        assert_eq!(exec_code(&["--help"]), 4);
        assert_eq!(exec_code(&["--version"]), 4);
        assert_eq!(exec_code(&["s/a/A/g", "/in.txt"]), 4);
        assert_eq!(exec_code(&["G", "/in.txt"]), 4);
        assert_eq!(exec_code(&["-n", "w /dev/stdout", "/in.txt"]), 4);
    }

    {
        let _world = world::enter();
        world::with(|w| w.fail_read = true);
        assert_eq!(exec_code(&["s/a/A/g"]), 4);
        assert_eq!(exec_code(&["G"]), 4);
        assert_eq!(exec_code(&["-f", "-"]), 4);
    }

    let one6 = [6];
    let two3 = [2, 2, 2];
    assert_counted(&["-n", "p"], "a\nb\nc\n", "a\nb\nc\n", &one6);
    assert_counted(&["-u", "-n", "p"], "a\nb\nc\n", "a\nb\nc\n", &two3);
    assert_counted(&["s/a/A/g"], "a\nb\na\n", "A\nb\nA\n", &one6);
    assert_counted(&["-u", "s/a/A/g"], "a\nb\na\n", "A\nb\nA\n", &two3);

    {
        let _world = world::enter();
        assert_lockstep_snaps(
            &["-u", "1a\\X"],
            &["1\n", "2\n"],
            "1\nX\n2\n",
            &["", "1\nX\n", "1\nX\n2\n"],
        );
        write_text("/inc.txt", "R\n");
        assert_lockstep_snaps(
            &["-u", "1r /inc.txt"],
            &["1\n", "2\n"],
            "1\nR\n2\n",
            &["", "1\nR\n", "1\nR\n2\n"],
        );
        assert_exec_in_fs_ok(&["-u", "1a\\X\nQ"], "1\n2\n", "");
        assert_lockstep_snaps(
            &["-u", "n"],
            &["1\n", "2\n"],
            "1\n2\n",
            &["", "1\n", "1\n2\n"],
        );
        assert_lockstep_snaps(
            &["-u", "-n", "p;N"],
            &["1\n", "2\n"],
            "1\n",
            &["", "1\n", "1\n"],
        );
        assert_lockstep_snaps(
            &["-u", "-n", "N;P;D"],
            &["1\n", "2\n", "3\n"],
            "1\n2\n",
            &["", "", "1\n", "1\n2\n"],
        );
        assert_lockstep_snaps(
            &["-u", "/1/c\\X"],
            &["1\n", "2\n"],
            "X\n2\n",
            &["", "X\n", "X\n2\n"],
        );

        let rw = run_lockstep(
            &["-u", "-n", "w /w_unbuf.txt"],
            &["1\n", "2\n"],
            "/w_unbuf.txt",
            WriteFault::None,
        );
        assert_eq!(rw.code, 0);
        assert_eq!(rw.file_snaps, ["", "1\n", "1\n2\n"]);
        assert_eq!(read_text("/w_unbuf.txt"), "1\n2\n");
        let rwb = run_lockstep(
            &["-n", "w /w_buf.txt"],
            &["1\n", "2\n"],
            "/w_buf.txt",
            WriteFault::None,
        );
        assert_eq!(rwb.code, 0);
        assert_eq!(rwb.file_snaps.len(), 3);
        assert_eq!(rwb.file_snaps[1], "");
        assert_eq!(read_text("/w_buf.txt"), "1\n2\n");

        assert_lockstep_fault(&["-u", "n"], WriteFault::Full, 4, 1);
        assert_lockstep_fault(&["-u", "-n", "p;N"], WriteFault::Full, 4, 1);
        assert_lockstep_fault(&["-u", "n"], WriteFault::BrokenPipe, 0, 1);
        assert_lockstep_fault(&["-u", "-n", "p;N"], WriteFault::BrokenPipe, 0, 1);

        assert_lockstep_stop(
            &["-n", ":a;p;ba"],
            &["a\n", "b\n"],
            WriteFault::BrokenPipe,
            0,
            "",
            1,
            1,
            BUF,
        );
        assert_lockstep_stop(
            &["-u", "-n", ":a;p;ba"],
            &["a\n", "b\n"],
            WriteFault::BrokenPipe,
            0,
            "",
            1,
            1,
            2,
        );
        assert_lockstep_stop(
            &["-u", "-n", ":a;p;ba"],
            &["a\n"],
            WriteFault::BrokenAfter(6),
            0,
            "a\na\na\n",
            1,
            4,
            2,
        );
        assert_lockstep_stop(
            &["-n", ":a;p;ba"],
            &["a\n"],
            WriteFault::Full,
            4,
            "",
            1,
            1,
            BUF,
        );

        let ltu = run_lockstep(
            &["-u", "-n", ":a;p;s/x//;ta"],
            &["xxx\n"],
            "",
            WriteFault::None,
        );
        assert_eq!(ltu.code, 0);
        assert_eq!(ltu.out_text, "xxx\nxx\nx\n\n");
        assert_eq!(ltu.writes, 4);
        let ltb = run_lockstep(&["-n", ":a;p;s/x//;ta"], &["xxx\n"], "", WriteFault::None);
        assert_eq!(ltb.code, 0);
        assert_eq!(ltb.out_text, "xxx\nxx\nx\n\n");
        assert_eq!(ltb.writes, 1);

        assert_lockstep_stop(
            &["-u", "-n", ":a;p;Ta"],
            &["a\n"],
            WriteFault::BrokenPipe,
            0,
            "",
            1,
            1,
            2,
        );

        let ldu = run_lockstep(
            &["-u", "-n", "s/x/1\\n2\\n3/;P;D"],
            &["x\n"],
            "",
            WriteFault::None,
        );
        assert_eq!(ldu.code, 0);
        assert_eq!(ldu.out_text, "1\n2\n3\n");
        assert_eq!(ldu.writes, 3);
        assert_lockstep_stop(
            &["-u", "-n", "s/x/1\\n2\\n3/;P;D"],
            &["x\n", "y\n"],
            WriteFault::BrokenPipe,
            0,
            "",
            1,
            1,
            2,
        );

        assert!(matches!(
            plan_of("s/NEEDLE/X/g", cfg()),
            Some(Plan::LiteralChain)
        ));
        assert!(matches!(
            plan_of("s/NEEDLE/X/g", Cfg { sep: 0, ..cfg() }),
            Some(Plan::LiteralChain)
        ));
        let pad = keep("a".repeat(200_000));
        let total = &format!("{pad}{pad}{pad}NEEDLE\ntailNEEDLE");
        let vm_out = run_vm_str("s/NEEDLE/X/g", total, cfg());
        let l1 = run_lockstep(
            &["s/NEEDLE/X/g"],
            &[pad, pad, pad, "NEEDLE\ntailNEEDLE"],
            "",
            WriteFault::None,
        );
        assert_eq!(l1.code, 0);
        assert_eq!(l1.out_text, vm_out);

        let l2 = run_lockstep(
            &["s/NEEDLE/X/g"],
            &["\nNEEDLE", "aaa", "\ntail", "NEEDLE\n", "end"],
            "",
            WriteFault::None,
        );
        assert_eq!(l2.code, 0);
        assert_eq!(l2.out_text, "\nXaaa\ntailX\nend");
        assert_eq!(l2.writes, 1);
        let lz = run_lockstep(
            &["-z", "s/NEEDLE/X/g"],
            &["\x00NEEDLE", "a\na", "\x00tail", "NEEDLE\x00", "end"],
            "",
            WriteFault::None,
        );
        assert_eq!(lz.code, 0);
        assert_eq!(lz.out_text, "\x00Xa\na\x00tailX\x00end");
        assert_eq!(lz.writes, 1);

        let no_nl = &format!("{pad}{pad}{pad}NEEDLE");
        let vm_no_nl = run_vm_str("s/NEEDLE/X/g", no_nl, cfg());
        let l3 = run_lockstep(
            &["s/NEEDLE/X/g"],
            &[pad, pad, pad, "NEEDLE"],
            "",
            WriteFault::None,
        );
        assert_eq!(l3.code, 0);
        assert_eq!(l3.out_text, vm_no_nl);
    }
}

/// An output on a descriptor nothing is open on.
fn stale_output(fd: i32) -> Output {
    // SAFETY: closing or writing to an unused descriptor fails; no other owner is affected.
    Output::to_file(unsafe { File::from_raw_fd(fd) })
}

/// Blood's `OutWriter.close`: flush, sync and close.
fn close_writer_result(out: Output) -> (u8, String) {
    match InPlace::finish(out) {
        Ok(()) => (0, String::new()),
        Err(e) => (e.code, e.msg),
    }
}

#[test]
fn outwriter_writefiletable_and_systemsedhost_enforce_flush_close_and_id_bounds() {
    {
        let _world = world::enter();
        // Blood reports a bad file number as an error. Here the numbers index a `Vec` that the
        // parser filled along with them, so a bad one cannot be made up by a script.
        let files = WriteFiles::open(&[], false).unwrap();
        let bad = std::panic::catch_unwind(|| files.is_stdout(usize::MAX));
        assert!(bad.is_err());

        assert!(Output::stdout().is_stdout());
    }

    {
        let _world = world::enter();
        crate::sys::write_stderr(b"").unwrap();
        crate::sys::write_stderr(b"err-line\n").unwrap();
        assert_eq!(world::with(|w| w.err.clone()), b"err-line\n");
    }

    {
        let _world = world::enter();
        let path = |name: &str| world::path(name.as_ref());
        let mut out = Output::to_file(File::create(path("/buffered.txt")).unwrap());
        out.write(b"hello\n").unwrap();
        assert_eq!(close_writer_result(out).0, 0);
        assert_eq!(read_text("/buffered.txt"), "hello\n");

        // Text is buffered, so the failure shows when the file is closed, and it is closed.
        write_text("/ro.txt", "");
        let read_only = File::open(path("/ro.txt")).unwrap();
        let fd = read_only.as_raw_fd();
        let mut out = Output::to_file(read_only);
        out.write(b"hi\n").unwrap();
        assert_eq!(close_writer_result(out), (4, "write error".into()));
        // SAFETY: this only asks about a number that is not used any more.
        assert_eq!(unsafe { libc::fcntl(fd, libc::F_GETFD) }, -1);

        let mut out = stale_output(9999);
        out.write(b"hi\n").unwrap();
        assert_eq!(close_writer_result(out), (4, "write error".into()));

        // With nothing to write the first call that fails is the sync, which Blood's writer for
        // a plain descriptor leaves out.
        assert_eq!(
            close_writer_result(stale_output(9998)),
            (4, "sync error".into())
        );
        // SAFETY: as in `stale_output`.
        let stale = unsafe { File::from_raw_fd(9998) };
        assert!(crate::sys::close_temp(stale).is_err());
    }
}
