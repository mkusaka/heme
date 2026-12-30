//! `apps/bdiff/bdiff_tests.blood`.
#[allow(unused_imports)]
use crate::tests_side::*;
use crate::*;

pub(crate) fn raw_words(words: &Vec<Str>) -> Vec<Bytes> {
    let mut raw: Vec<Bytes> = Vec::with_capacity(words.len());
    for w in words.iter() {
        let mut b: Bytes = Bytes::with_capacity(w.len());
        rt::push_bytes(&mut b, w.as_bytes());
        raw.push(b);
    }
    raw
}

pub(crate) fn parse_words(words: &Vec<Str>) -> Result<Options, Fault> {
    parse_raw_words(&raw_words(words))
}

pub(crate) fn exec_words(words: &Vec<Str>) -> u8 {
    exec_raw_words(&raw_words(words))
}

pub fn parse_fails(words: &Vec<Str>) -> bool {
    match 'try_2: {
        let _ = match parse_words(words) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(Fault::Usage | Fault::Bad(..) | Fault::TooManyLabels) => true,
    }
}

/// Drive the same renderer as the CLI, fixing names and time to keep
/// byte-level assertions independent of test working directory or clock.
pub(crate) fn captured(
    a: &[u8],
    b: &[u8],
    flags: &Vec<Str>,
) -> Result<(u8, Str), rt::OneOf2<Fault, IoError>> {
    let (code, ok, text) = {
        let _layer_4 = rt::sys::stdio::Capture::provide();
        let _layer_5 = rt::sys::clock::Fixed::provide();

        let mut o = parse_words(flags).map_err(rt::OneOf2::A)?;
        o.presentation.color = o.color == ColorMode::Always;
        let pair = Pair {
            a: File {
                path: rt::OsPath::from_str("a"),
                source: Source::Disk,
                kind: FileKind::File,
                id: Identity {
                    device: 0,
                    inode: 0,
                },
                modified: Timestamp { ns: 0 },
                len: 0,
                mode: 0,
                allocated: false,
            },
            b: File {
                path: rt::OsPath::from_str("b"),
                source: Source::Disk,
                kind: FileKind::File,
                id: Identity {
                    device: 0,
                    inode: 0,
                },
                modified: Timestamp { ns: 0 },
                len: 0,
                mode: 0,
                allocated: false,
            },
            child: false,
        };
        let code = loaded(a, b, &o, &pair).map_err(rt::OneOf2::B)?;
        let bytes = take_cap();
        let (ok, text) = match 'try_3: {
            Ok((
                true,
                match bytes_to_str(&bytes) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(Malformed { .. }) => (false, Str::new()),
        };
        (code, ok, text)
    };
    assert!(ok);
    Ok((code, text))
}

pub(crate) fn rendered(
    a: &[u8],
    b: &[u8],
    flags: &Vec<Str>,
) -> Result<Str, rt::OneOf2<Fault, IoError>> {
    let (_, text) = captured(a, b, flags)?;
    Ok(text)
}

pub(crate) fn fresh_dir(tag: &str) -> Result<Str, IoError> {
    let d: TempDir = rt::TempDir::with_prefix(&rt::text(&[&"bdiff-", &tag]))?;
    Ok(rt::TempDir::keep(d))
}

#[test]
fn parse_words_reads_flags_attached_context_labels_color_output_help_and_version() {
    rt::testing::check(|| {
        let o: Options = parse_words(&vec![
            Str::lit("-u"),
            Str::lit("-U5"),
            Str::lit("--label"),
            Str::lit("old"),
            Str::lit("--label"),
            Str::lit("new"),
            Str::lit("-q"),
            Str::lit("--stat"),
            Str::lit("-a"),
            Str::lit("--color=always"),
            Str::lit("-o"),
            Str::lit("out.txt"),
            Str::lit("a.txt"),
            Str::lit("b.txt"),
        ])?;
        assert_eq!(o.context, 5);
        assert!(o.style == Style::Unified && !o.ignores());
        assert!(
            (match &o.label_a {
                Some(value) => value.eq_bytes(b"old"),
                None => false,
            })
        );
        assert!(
            (match &o.label_b {
                Some(value) => value.eq_bytes(b"new"),
                None => false,
            })
        );
        assert!(o.brief && o.stat && o.text);
        assert!(o.color == ColorMode::Always);
        assert!(
            (match &o.out {
                Some(value) => value.eq_bytes(b"out.txt"),
                None => false,
            })
        );
        assert!(
            o.operands.len() == 2
                && o.operands[0].eq_bytes(b"a.txt")
                && o.operands[1].eq_bytes(b"b.txt")
        );
        let a: Options = parse_words(&vec![
            Str::lit("--unified=0"),
            Str::lit("--color=never"),
            Str::lit("--apply"),
            Str::lit("--check"),
            Str::lit("p"),
            Str::lit("base"),
        ])?;
        assert!(a.context == 0 && a.color == ColorMode::Never && a.apply && a.check);
        assert!(parse_words(&vec![Str::lit("-h")])?.help);
        assert!(parse_words(&vec![Str::lit("--help")])?.help);
        assert!(parse_words(&vec![Str::lit("-V")])?.version);
        assert!(parse_words(&vec![Str::lit("--version")])?.version);
        assert_eq!(
            parse_words(&vec![Str::lit("--unified"), Str::lit("a"), Str::lit("b")])?
                .operands
                .len() as u64,
            2
        );
        Ok(())
    });
}

#[test]
fn parse_words_reads_normal_and_the_four_ignore_modes_alone_and_in_one_cluster() {
    rt::testing::check(|| {
        let o: Options = parse_words(&vec![
            Str::lit("-i"),
            Str::lit("-w"),
            Str::lit("-b"),
            Str::lit("-B"),
            Str::lit("--normal"),
            Str::lit("a"),
            Str::lit("b"),
        ])?;
        assert!(
            o.comparison.ignore_case
                && o.comparison.space == heme_diff_lib::Space::All
                && o.comparison.ignore_blank
                && o.style == Style::Normal
        );
        let c: Options = parse_words(&vec![
            Str::lit("-iwbB"),
            Str::lit("--ignore-case"),
            Str::lit("--ignore-all-space"),
            Str::lit("--ignore-space-change"),
            Str::lit("--ignore-blank-lines"),
            Str::lit("a"),
            Str::lit("b"),
        ])?;
        assert!(
            c.comparison.ignore_case
                && c.comparison.space == heme_diff_lib::Space::All
                && c.comparison.ignore_blank
        );
        assert!(c.style == Style::Normal);
        assert_eq!(
            parse_words(&vec![Str::lit("-U0"), Str::lit("-u")])?.context,
            3
        );
        assert!(parse_words(&vec![Str::lit("-C2")])?.style == Style::Context);
        assert!(parse_words(&vec![Str::lit("-rN")])?.new_file);
        Ok(())
    });
}

#[test]
fn parse_words_honors_so_dash_prefixed_filenames_stay_operands() {
    rt::testing::check(|| {
        let o: Options = parse_words(&vec![
            Str::lit("-U"),
            Str::lit("2"),
            Str::lit("--"),
            Str::lit("-left.txt"),
            Str::lit("--right.txt"),
        ])?;
        assert_eq!(o.context, 2);
        assert_eq!(o.operands.len() as u64, 2);
        assert!(o.operands[0].eq_bytes(b"-left.txt"));
        assert!(o.operands[1].eq_bytes(b"--right.txt"));
        let hv: Options = parse_words(&vec![Str::lit("--"), Str::lit("-h"), Str::lit("-V")])?;
        assert!(!hv.help && !hv.version);
        assert!(
            hv.operands.len() == 2
                && hv.operands[0].eq_bytes(b"-h")
                && hv.operands[1].eq_bytes(b"-V")
        );
        let clustered: Options = parse_words(&vec![
            Str::lit("-qo"),
            Str::lit("--unified"),
            Str::lit("--"),
            Str::lit("--unified"),
            Str::lit("-x"),
        ])?;
        assert!(
            clustered.brief
                && (match &clustered.out {
                    Some(value) => value.eq_bytes(b"--unified"),
                    None => false,
                })
        );
        assert!(
            clustered.operands[0].eq_bytes(b"--unified") && clustered.operands[1].eq_bytes(b"-x")
        );
        Ok(())
    });
}

#[test]
fn parse_words_rejects_unknown_flags_and_missing_or_invalid_option_values() {
    rt::testing::check(|| {
        assert!(parse_fails(&vec![Str::lit("--nope")]));
        assert!(parse_fails(&vec![Str::lit("--unified-flag")]));
        assert!(parse_fails(&vec![Str::lit("-J")]));
        assert!(parse_fails(&vec![Str::lit("-uc")]));
        assert!(parse_fails(&vec![Str::lit("-U")]));
        assert!(parse_fails(&vec![Str::lit("-U"), Str::lit("abc")]));
        assert!(parse_fails(&vec![Str::lit("--label")]));
        assert!(parse_fails(&vec![Str::lit("-o")]));
        assert!(parse_fails(&vec![Str::lit("--color=rainbow")]));
        assert!(parse_fails(&vec![Str::lit("--color=neon")]));
        Ok(())
    });
}

#[test]
fn colors_reset_before_each_newline_a_header_shaped_edit_stays_red_or_green() {
    rt::testing::check(|| {
        let got = rendered(
            b"  same\n-- old",
            b"  same\n++ new",
            &vec![
                Str::lit("-u"),
                Str::lit("-La"),
                Str::lit("-Lb"),
                Str::lit("--color=always"),
            ],
        )?;
        assert_eq!(
            &*got,
            "\x1b[1m--- a\x1b[0m\n\x1b[1m+++ b\x1b[0m\n\x1b[36m@@ -1,2 +1,2 @@\x1b[0m\n   same\n\x1b[31m--- old\x1b[0m\n\\ No newline at end of file\n\x1b[32m+++ new\x1b[0m\n\\ No newline at end of file\n"
        );
        assert_eq!(
            &*rendered(b"x\n", b"y\n", &vec![Str::lit("--color=always")])?,
            "\x1b[36m1c1\x1b[0m\n\x1b[31m< x\x1b[0m\n---\n\x1b[32m> y\x1b[0m\n"
        );
        Ok(())
    });
}

#[test]
fn normal_is_the_default_and_unified_and_context_use_different_timestamp_layouts() {
    rt::testing::check(|| {
        assert_eq!(
            &*rendered(b"a\n", b"b\n", &Vec::new())?,
            "1c1\n< a\n---\n> b\n"
        );
        assert_eq!(
            &*rendered(b"", b"x\n", &vec![Str::lit("-u"), Str::lit("-Lold")])?,
            "--- old\n+++ b\t1970-01-01 00:00:00.000000000 +0000\n@@ -0,0 +1 @@\n+x\n"
        );
        assert_eq!(
            &*rendered(b"a\nc\n", b"a\nb\nc\n", &vec![Str::lit("-c")])?,
            "*** a\tThu Jan  1 00:00:00 1970\n--- b\tThu Jan  1 00:00:00 1970\n***************\n*** 1,2 ****\n--- 1,3 ----\n  a\n+ b\n  c\n"
        );
        assert_eq!(
            &*rendered(
                b"a\nb\n",
                b"x\nb\n",
                &vec![Str::lit("-C0"), Str::lit("-LO"), Str::lit("-LN")]
            )?,
            "*** O\n--- N\n***************\n*** 1 ****\n! a\n--- 1 ----\n! x\n"
        );
        Ok(())
    });
}

#[test]
fn reverse_ed_escapes_its_own_terminator_and_rcs_preserves_a_partial_final_line() {
    rt::testing::check(|| {
        assert_eq!(
            &*rendered(b"a\nb\nc\n", b"x\nb\n.\ntail\n", &vec![Str::lit("-e")])?,
            "3c\n..\n.\ns/.//\na\ntail\n.\n1c\nx\n.\n"
        );
        assert_eq!(
            &*rendered(b"a\nb\nc\n", b"x\nb\ny", &vec![Str::lit("-n")])?,
            "d1 1\na1 1\nx\nd3 1\na3 1\ny"
        );
        let (code, out) = captured(b"a", b"a\n", &vec![Str::lit("-e")])?;
        assert!(code == 2 && out == "");
        Ok(())
    });
}

#[test]
fn apply_quiet_distinguishes_ok_mismatch_bad_and_multifile_patches() {
    rt::testing::check(|| {
        let ok = apply_quiet(b"a\nb\n", b"--- a\n+++ b\n@@ -1,2 +1,2 @@\n a\n-b\n+B\n");
        assert!(
            (match ok {
                Applied::Ok(bytes) => &bytes == b"a\nB\n",
                _ => false,
            })
        );
        let mis = apply_quiet(b"x\ny\n", b"--- a\n+++ b\n@@ -1,2 +1,2 @@\n a\n-b\n+B\n");
        assert!(matches!(mis, Applied::Mismatch));
        let bad = apply_quiet(b"a\n", b"not a patch at all\n");
        assert!(matches!(bad, Applied::Bad));
        let bad_hdr = apply_quiet(b"a\n", b"@@ -1 +1\n-a\n+b\n");
        assert!(matches!(bad_hdr, Applied::Bad));
        let multi = apply_quiet(
            b"a\n",
            b"--- a/1\n+++ b/1\n@@ -1 +1 @@\n-a\n+A\n--- a/2\n+++ b/2\n@@ -1 +1 @@\n-x\n+X\n",
        );
        assert!(matches!(multi, Applied::Multi));
        Ok(())
    });
}

#[test]
fn diff_run_apply_run_and_exec_words_cover_identical_empty_binary_dash_prefixed_files_and_epipe() {
    rt::testing::check(|| {
        {
            let _layer_7 = rt::sys::SystemFs::provide();
            let _layer_8 = rt::sys::stdio::Null::provide();
            let _layer_9 = rt::sys::SystemEnv::provide();
            let _layer_10 = rt::sys::clock::Live::provide();

            let root: Str = fresh_dir("exec")?;
            let end_6__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_6: {
                rt::Flow::Value({
                    let fa: Str = rt::text(&[&root, &"/-a.txt"]);
                    let fb: Str = rt::text(&[&root, &"/-b.txt"]);
                    let empty1: Str = rt::text(&[&root, &"/e1.txt"]);
                    let empty2: Str = rt::text(&[&root, &"/e2.txt"]);
                    let bin1: Str = rt::text(&[&root, &"/b1.bin"]);
                    let bin2: Str = rt::text(&[&root, &"/b2.bin"]);
                    let fp: Str = rt::text(&[&root, &"/p.diff"]);
                    let fo: Str = rt::text(&[&root, &"/out.txt"]);
                    match rt::sys::write_text(&fa, "one\ntwo\nthree\n") {
                        Ok(v) => v,
                        Err(e) => break 'defer_6 rt::Flow::Return(Err(e.into())),
                    };
                    match rt::sys::write_text(&fb, "one\nTWO\nthree\n") {
                        Ok(v) => v,
                        Err(e) => break 'defer_6 rt::Flow::Return(Err(e.into())),
                    };
                    match rt::sys::write_text(&empty1, "") {
                        Ok(v) => v,
                        Err(e) => break 'defer_6 rt::Flow::Return(Err(e.into())),
                    };
                    match rt::sys::write_text(&empty2, "") {
                        Ok(v) => v,
                        Err(e) => break 'defer_6 rt::Flow::Return(Err(e.into())),
                    };
                    match rt::sys::fs::write(&bin1, &vec![0, 1, 2]) {
                        Ok(v) => v,
                        Err(e) => break 'defer_6 rt::Flow::Return(Err(e.into())),
                    };
                    match rt::sys::fs::write(&bin2, &vec![0, 1, 3]) {
                        Ok(v) => v,
                        Err(e) => break 'defer_6 rt::Flow::Return(Err(e.into())),
                    };
                    // Identical, differing, empty, and binary exit codes (0 same, 1 diff, 2 error).
                    assert_eq!(exec_words(&vec![Str::lit("--"), fa.clone(), fa.clone()]), 0);
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("-q"),
                            Str::lit("--"),
                            fa.clone(),
                            fb.clone()
                        ]),
                        1
                    );
                    assert_eq!(
                        exec_words(&vec![Str::lit("--stat"), fa.clone(), fa.clone()]),
                        0
                    );
                    assert_eq!(
                        exec_words(&vec![Str::lit("--stat"), fa.clone(), fb.clone()]),
                        1
                    );
                    assert_eq!(
                        exec_words(&vec![Str::lit("--color=always"), fa.clone(), fb.clone()]),
                        1
                    );
                    assert_eq!(exec_words(&vec![empty1.clone(), empty2.clone()]), 0);
                    assert_eq!(exec_words(&vec![empty1.clone(), fa.clone()]), 1);
                    assert_eq!(exec_words(&vec![fa.clone(), empty1.clone()]), 1);
                    assert_eq!(exec_words(&vec![bin1.clone(), bin1.clone()]), 0);
                    assert_eq!(exec_words(&vec![bin1.clone(), bin2.clone()]), 1);
                    assert_eq!(
                        exec_words(&vec![Str::lit("-a"), bin1.clone(), bin2.clone()]),
                        1
                    );
                    assert_eq!(
                        exec_words(&vec![fa.clone(), rt::text(&[&root, &"/missing.txt"])]),
                        2
                    );
                    assert_eq!(exec_words(&vec![Str::lit("only_one")]), 2);
                    assert_eq!(exec_words(&vec![Str::lit("-h")]), 0);
                    assert_eq!(exec_words(&vec![Str::lit("-V")]), 0);
                    // Round-trip --apply --check and --apply -o.
                    let patch_bytes = heme_diff_lib::format_unified(
                        b"one\ntwo\nthree\n",
                        b"one\nTWO\nthree\n",
                        &fa,
                        &fb,
                        3,
                    );
                    match rt::sys::fs::write(&fp, &patch_bytes) {
                        Ok(v) => v,
                        Err(e) => break 'defer_6 rt::Flow::Return(Err(e.into())),
                    };
                    let check_opts: Options = match parse_words(&vec![
                        Str::lit("--apply"),
                        Str::lit("--check"),
                        fp.clone(),
                        fa.clone(),
                    ]) {
                        Ok(v) => v,
                        Err(e) => break 'defer_6 rt::Flow::Return(Err(e.into())),
                    };
                    assert_eq!(
                        match apply_run(&check_opts) {
                            Ok(v) => v,
                            Err(e) => break 'defer_6 rt::Flow::Return(Err(e.into())),
                        },
                        0
                    );
                    let write_opts: Options = match parse_words(&vec![
                        Str::lit("--apply"),
                        Str::lit("-o"),
                        fo.clone(),
                        fp.clone(),
                        fa.clone(),
                    ]) {
                        Ok(v) => v,
                        Err(e) => break 'defer_6 rt::Flow::Return(Err(e.into())),
                    };
                    assert_eq!(
                        match apply_run(&write_opts) {
                            Ok(v) => v,
                            Err(e) => break 'defer_6 rt::Flow::Return(Err(e.into())),
                        },
                        0
                    );
                    assert_eq!(
                        &*(match rt::sys::fs::read_text(&fo) {
                            Ok(v) => v,
                            Err(e) => break 'defer_6 rt::Flow::Return(Err(e.into())),
                        }),
                        "one\nTWO\nthree\n"
                    );
                })
            };
            let _ = rt::sys::fs::remove_tree(&root.clone());
            match end_6__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        {
            let _layer_11 = rt::sys::SystemFs::provide();
            let _layer_12 = rt::sys::stdio::BrokenPipe::provide();
            let _layer_13 = rt::sys::SystemEnv::provide();
            let _layer_14 = rt::sys::clock::Live::provide();

            assert_eq!(exec_words(&vec![Str::lit("-h")]), 2);
            assert_eq!(exec_words(&vec![Str::lit("-V")]), 2);
        }
        {
            let _layer_15 = rt::sys::SystemFs::provide();
            let _layer_16 = rt::sys::stdio::Full::provide();
            let _layer_17 = rt::sys::SystemEnv::provide();
            let _layer_18 = rt::sys::clock::Live::provide();

            assert_eq!(exec_words(&vec![Str::lit("-V")]), 2);
            Ok(())
        }
    });
}

#[test]
fn streaming_compare_covers_multi_chunk_identical_late_mismatch_and_directory_error() {
    rt::testing::check(|| {
        {
            let _layer_21 = rt::sys::SystemFs::provide();
            let _layer_22 = rt::sys::stdio::Null::provide();
            let _layer_23 = rt::sys::SystemEnv::provide();
            let _layer_24 = rt::sys::clock::Live::provide();

            let root: Str = fresh_dir("stream")?;
            let end_19__ = 'defer_19: {
                let mut base_buf: Bytes = Bytes::with_capacity(140000);
                for _ in 0..2000u64 {
                    rt::push_bytes(
                        &mut base_buf,
                        "same line padding across 128 KiB streaming chunk boundary 0123456789\n"
                            .as_bytes(),
                    );
                }
                let n: u64 = base_buf.len() as u64;
                assert!(n > COMPARE_CHUNK);
                let fa: Str = rt::text(&[&root, &"/a.txt"]);
                let fb: Str = rt::text(&[&root, &"/b.txt"]);
                let fc: Str = rt::text(&[&root, &"/c.txt"]);
                let sub: Str = rt::text(&[&root, &"/sub"]);
                let va: Vec<u8> = base_buf;
                match rt::sys::fs::write(&fa, &va) {
                    Ok(v) => v,
                    Err(e) => break 'defer_19 Err(e.into()),
                };
                let raw_b = match rt::sys::fs::read(&fa) {
                    Ok(v) => v,
                    Err(e) => break 'defer_19 Err(e.into()),
                };
                match rt::sys::fs::write(&fb, &raw_b) {
                    Ok(v) => v,
                    Err(e) => break 'defer_19 Err(e.into()),
                };
                let mut raw_c = match rt::sys::fs::read(&fa) {
                    Ok(v) => v,
                    Err(e) => break 'defer_19 Err(e.into()),
                };
                raw_c[(n - 2) as usize] = 88;
                match rt::sys::fs::write(&fc, &raw_c) {
                    Ok(v) => v,
                    Err(e) => break 'defer_19 Err(e.into()),
                };
                match rt::sys::fs::make_dir_all(&sub) {
                    Ok(v) => v,
                    Err(e) => break 'defer_19 Err(e.into()),
                };
                assert_eq!(exec_words(&vec![fa.clone(), fb.clone()]), 0);
                assert_eq!(exec_words(&vec![Str::lit("-q"), fa.clone(), fb.clone()]), 0);
                assert_eq!(exec_words(&vec![fa.clone(), fc.clone()]), 1);
                assert_eq!(exec_words(&vec![Str::lit("-q"), fa.clone(), fc.clone()]), 1);
                assert_eq!(exec_words(&vec![fa.clone(), sub.clone()]), 2);
                assert_eq!(exec_words(&vec![sub.clone(), fa.clone()]), 2);
                // Same-length binary files differing only past COMPARE_CHUNK.
                let mut b1 = match rt::sys::fs::read(&fa) {
                    Ok(v) => v,
                    Err(e) => break 'defer_19 Err(e.into()),
                };
                b1[10] = 0;
                let ba_p: Str = rt::text(&[&root, &"/bin_a.bin"]);
                let bb_p: Str = rt::text(&[&root, &"/bin_b.bin"]);
                match rt::sys::fs::write(&ba_p, &b1) {
                    Ok(v) => v,
                    Err(e) => break 'defer_19 Err(e.into()),
                };
                let mut b2 = match rt::sys::fs::read(&ba_p) {
                    Ok(v) => v,
                    Err(e) => break 'defer_19 Err(e.into()),
                };
                b2[(n - 2) as usize] = 89;
                match rt::sys::fs::write(&bb_p, &b2) {
                    Ok(v) => v,
                    Err(e) => break 'defer_19 Err(e.into()),
                };
                assert_eq!(exec_words(&vec![ba_p.clone(), ba_p.clone()]), 0);
                assert_eq!(
                    exec_words(&vec![Str::lit("-q"), ba_p.clone(), bb_p.clone()]),
                    1
                );
                assert_eq!(exec_words(&vec![ba_p.clone(), bb_p.clone()]), 1);
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&root.clone());
            end_19__
        }
    });
}

#[test]
fn equal_binary_bytes_are_identical_a_and_q_override_binary_notices() {
    rt::testing::check(|| {
        let a: Vec<u8> = vec![0, 1, 2, 255];
        let b: Vec<u8> = vec![0, 1, 3, 255];
        let (same, empty) = captured(&a, &a, &Vec::new())?;
        assert!(same == 0 && empty == "");
        let (different, notice) = captured(&a, &b, &Vec::new())?;
        assert!(different == 1 && notice == "Binary files a and b differ\n");
        assert_eq!(
            &*rendered(&a, &b, &vec![Str::lit("-q")])?,
            "Files a and b differ\n"
        );
        assert_eq!(
            &*rendered(b"a\x00\n", b"b\x00\n", &vec![Str::lit("-a")])?,
            "1c1\n< a\x00\n---\n> b\x00\n"
        );
        Ok(())
    });
}

#[test]
fn empty_label_is_preserved_and_3_label_flags_fail_with_exit_2() {
    rt::testing::check(|| {
        let e: Options = parse_words(&vec![
            Str::lit("--label"),
            Str::new(),
            Str::lit("--label"),
            Str::new(),
            Str::lit("a.txt"),
            Str::lit("b.txt"),
        ])?;
        assert!(
            (match &e.label_a {
                Some(value) => value.eq_bytes(b""),
                None => false,
            })
        );
        assert!(
            (match &e.label_b {
                Some(value) => value.eq_bytes(b""),
                None => false,
            })
        );
        let one: Options = parse_words(&vec![
            Str::lit("--label"),
            Str::new(),
            Str::lit("a.txt"),
            Str::lit("b.txt"),
        ])?;
        assert!(
            (match &one.label_a {
                Some(value) => value.eq_bytes(b""),
                None => false,
            })
        );
        assert!(matches!(one.label_b, None));
        assert!(parse_fails(&vec![
            Str::lit("--label"),
            Str::lit("x"),
            Str::lit("--label"),
            Str::lit("y"),
            Str::lit("--label"),
            Str::lit("z"),
            Str::lit("a.txt"),
            Str::lit("b.txt")
        ]));
        {
            let _layer_25 = rt::sys::SystemFs::provide();
            let _layer_26 = rt::sys::stdio::Null::provide();
            let _layer_27 = rt::sys::SystemEnv::provide();
            let _layer_28 = rt::sys::clock::Live::provide();

            assert_eq!(
                exec_words(&vec![
                    Str::lit("--label"),
                    Str::lit("x"),
                    Str::lit("--label"),
                    Str::lit("y"),
                    Str::lit("--label"),
                    Str::lit("z"),
                    Str::lit("a.txt"),
                    Str::lit("b.txt")
                ]),
                2
            );
            Ok(())
        }
    });
}

#[test]
fn stdin_dash_operand_works_for_diff_stat_and_apply_and_rejects_apply() {
    rt::testing::check(|| {
        let _layer_32 = rt::sys::SystemFs::provide();
        let _layer_33 = rt::sys::SystemEnv::provide();
        let _layer_34 = rt::sys::clock::Live::provide();

        let dir: Str = fresh_dir("stdin_dash")?;
        let end_29__ = 'defer_29: {
            let same_f: Str = rt::text(&[&dir, &"/same.txt"]);
            let diff_f: Str = rt::text(&[&dir, &"/diff.txt"]);
            let patch_f: Str = rt::text(&[&dir, &"/p.patch"]);
            let trunc_f: Str = rt::text(&[&dir, &"/trunc.patch"]);
            let out_f: Str = rt::text(&[&dir, &"/out.txt"]);
            match rt::sys::fs::write(&same_f, &"a\nb\n".as_bytes().to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_29 Err(e.into()),
            };
            match rt::sys::fs::write(&diff_f, &"a\nc\n".as_bytes().to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_29 Err(e.into()),
            };
            match rt::sys::fs::write(
                &patch_f,
                &"--- a\n+++ b\n@@ -1,2 +1,2 @@\n a\n-b\n+c\n"
                    .as_bytes()
                    .to_vec(),
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_29 Err(e.into()),
            };
            match rt::sys::fs::write(
                &trunc_f,
                &"--- a\n+++ b\n@@ -1,2 +1,2 @@\n a\n-b\n+c"
                    .as_bytes()
                    .to_vec(),
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_29 Err(e.into()),
            };
            {
                let _layer_30 = rt::sys::stdio::Capture::provide();

                rt::sys::stdio::Capture::feed_text("a\nb\n");
                assert_eq!(exec_words(&vec![Str::lit("-"), same_f.clone()]), 0);
                rt::sys::stdio::Capture::feed_text("a\nb\n");
                assert_eq!(exec_words(&vec![same_f.clone(), Str::lit("-")]), 0);
                rt::sys::stdio::Capture::feed_text("a\nb\n");
                assert_eq!(exec_words(&vec![Str::lit("-"), diff_f.clone()]), 1);
                rt::sys::stdio::Capture::feed_text("a\nb\n");
                assert_eq!(exec_words(&vec![diff_f.clone(), Str::lit("-")]), 1);
                rt::sys::stdio::Capture::feed_text("a\nb\n");
                assert_eq!(exec_words(&vec![Str::lit("-"), Str::lit("-")]), 0);
                rt::sys::stdio::Capture::feed_text("a\nb\n");
                assert_eq!(
                    exec_words(&vec![Str::lit("--stat"), Str::lit("-"), diff_f.clone()]),
                    1
                );
                rt::sys::stdio::Capture::feed_text("a\nb\n");
                assert_eq!(
                    exec_words(&vec![Str::lit("--stat"), Str::lit("-"), Str::lit("-")]),
                    0
                );
                rt::sys::stdio::Capture::feed_text("a\nb\n");
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--apply"),
                        Str::lit("-o"),
                        out_f.clone(),
                        patch_f.clone(),
                        Str::lit("-")
                    ]),
                    0
                );
                assert_eq!(
                    exec_words(&vec![Str::lit("--apply"), Str::lit("-"), Str::lit("-")]),
                    2
                );
                assert_eq!(
                    exec_words(&vec![Str::lit("--apply"), trunc_f.clone(), same_f.clone()]),
                    2
                );
            }
            let applied_base = match rt::sys::fs::read(&out_f) {
                Ok(v) => v,
                Err(e) => break 'defer_29 Err(e.into()),
            };
            assert!(&applied_base == b"a\nc\n");
            let out_f2: Str = rt::text(&[&dir, &"/out2.txt"]);
            {
                let _layer_31 = rt::sys::stdio::Capture::provide();

                rt::sys::stdio::Capture::feed_text("--- a\n+++ b\n@@ -1,2 +1,2 @@\n a\n-b\n+c\n");
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--apply"),
                        Str::lit("-o"),
                        out_f2.clone(),
                        Str::lit("-"),
                        same_f.clone()
                    ]),
                    0
                );
            }
            let applied_patch = match rt::sys::fs::read(&out_f2) {
                Ok(v) => v,
                Err(e) => break 'defer_29 Err(e.into()),
            };
            assert!(&applied_patch == b"a\nc\n");
            Ok(())
        };
        let _ = rt::sys::fs::remove_tree(&dir);
        end_29__
    });
}

pub(crate) fn cap_eq(want: &str) -> bool {
    let got: Vec<u8> = take_cap();
    &got == want.as_bytes()
}

pub(crate) fn take_cap() -> Vec<u8> {
    let data: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
    rt::sys::stdio::Capture::clear_stdout();
    data
}

#[test]
fn s_q_binary_parity_empty_o_rejection_and_streaming_stat_match_gnu_diff() {
    rt::testing::check(|| {
        {
            let _layer_38 = rt::sys::SystemFs::provide();
            let _layer_39 = rt::sys::SystemEnv::provide();
            let _layer_40 = rt::sys::stdio::Capture::provide();
            let _layer_41 = rt::sys::clock::Live::provide();

            let root: Str = fresh_dir("parity")?;
            let end_35__ = 'defer_35: {
                let fa: Str = rt::text(&[&root, &"/a.txt"]);
                let fb: Str = rt::text(&[&root, &"/b.txt"]);
                let fc: Str = rt::text(&[&root, &"/c.txt"]);
                let b1: Str = rt::text(&[&root, &"/b1.bin"]);
                let b2: Str = rt::text(&[&root, &"/b2.bin"]);
                let b3: Str = rt::text(&[&root, &"/b3.bin"]);
                let fp: Str = rt::text(&[&root, &"/p.diff"]);
                match rt::sys::write_text(&fa, "one\ntwo\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_35 Err(e.into()),
                };
                match rt::sys::write_text(&fb, "one\ntwo\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_35 Err(e.into()),
                };
                match rt::sys::write_text(&fc, "one\nthree\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_35 Err(e.into()),
                };
                match rt::sys::fs::write(&b1, &vec![0, 1, 2]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_35 Err(e.into()),
                };
                match rt::sys::fs::write(&b2, &vec![0, 1, 3]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_35 Err(e.into()),
                };
                match rt::sys::fs::write(&b3, &vec![0, 1, 3, 4]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_35 Err(e.into()),
                };
                match rt::sys::write_text(
                    &fp,
                    "--- a\n+++ b\n@@ -1,2 +1,2 @@\n one\n-two\n+three\n",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_35 Err(e.into()),
                };
                // -s and --report-identical-files
                let (qfa, qfb) = (fmt_shell(fa.as_bytes()), fmt_shell(fb.as_bytes()));
                let (qb1, qb2, qb3) = (
                    fmt_shell(b1.as_bytes()),
                    fmt_shell(b2.as_bytes()),
                    fmt_shell(b3.as_bytes()),
                );
                assert_eq!(exec_words(&vec![Str::lit("-s"), fa.clone(), fb.clone()]), 0);
                assert!(cap_eq(&rt::text(&[
                    &"Files ",
                    &qfa,
                    &" and ",
                    &qfb,
                    &" are identical\n"
                ])));
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--report-identical-files"),
                        Str::lit("--label"),
                        Str::lit("LA"),
                        Str::lit("--label"),
                        Str::lit("LB"),
                        fa.clone(),
                        fa.clone()
                    ]),
                    0
                );
                assert!(cap_eq("Files LA and LB are identical\n"));
                assert_eq!(
                    exec_words(&vec![Str::lit("-s"), Str::lit("-"), Str::lit("-")]),
                    0
                );
                assert!(cap_eq("Files - and - are identical\n"));
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-s"),
                        Str::lit("-q"),
                        b1.clone(),
                        b1.clone()
                    ]),
                    0
                );
                assert!(cap_eq(&rt::text(&[
                    &"Files ",
                    &qb1,
                    &" and ",
                    &qb1,
                    &" are identical\n"
                ])));
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--stat"),
                        Str::lit("-s"),
                        b1.clone(),
                        b1.clone()
                    ]),
                    0
                );
                assert!(cap_eq(&rt::text(&[
                    &"Files ",
                    &qb1,
                    &" and ",
                    &qb1,
                    &" are identical\n"
                ])));
                // -q always prints `Files ... differ` even for binary files; -u prints `Binary files ...`.
                assert_eq!(exec_words(&vec![Str::lit("-q"), b1.clone(), b2.clone()]), 1);
                assert!(cap_eq(&rt::text(&[
                    &"Files ",
                    &qb1,
                    &" and ",
                    &qb2,
                    &" differ\n"
                ])));
                assert_eq!(exec_words(&vec![Str::lit("-q"), b1.clone(), b3.clone()]), 1);
                assert!(cap_eq(&rt::text(&[
                    &"Files ",
                    &qb1,
                    &" and ",
                    &qb3,
                    &" differ\n"
                ])));
                assert_eq!(exec_words(&vec![Str::lit("-u"), b1.clone(), b2.clone()]), 1);
                assert!(cap_eq(&rt::text(&[
                    &"Binary files ",
                    &qb1,
                    &" and ",
                    &qb2,
                    &" differ\n"
                ])));
                // --apply -o "" rejects empty output path instead of dumping to stdout.
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--apply"),
                        Str::lit("-o"),
                        Str::new(),
                        fp.clone(),
                        fa.clone()
                    ]),
                    2
                );
                assert_eq!(take_cap().len() as u64, 0);
                // Streaming --stat over > COMPARE_CHUNK identical file.
                let mut big = Bytes::with_capacity(140000);
                for _ in 0..2000u64 {
                    rt::push_bytes(
                        &mut big,
                        "same line padding across 128 KiB streaming chunk boundary 0123456789\n"
                            .as_bytes(),
                    );
                }
                let big_a: Str = rt::text(&[&root, &"/big_a.txt"]);
                let big_b: Str = rt::text(&[&root, &"/big_b.txt"]);
                match rt::sys::fs::write(&big_a, &big) {
                    Ok(v) => v,
                    Err(e) => break 'defer_35 Err(e.into()),
                };
                match rt::sys::fs::write(
                    &big_b,
                    &(match rt::sys::fs::read(&big_a) {
                        Ok(v) => v,
                        Err(e) => break 'defer_35 Err(e.into()),
                    }),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_35 Err(e.into()),
                };
                assert_eq!(
                    exec_words(&vec![Str::lit("--stat"), big_a.clone(), big_b.clone()]),
                    0
                );
                assert!(cap_eq(&rt::text(&[
                    &big_a,
                    &" -> ",
                    &big_b,
                    &": +0 -0 (2000 unchanged)\n"
                ])));
                // Streaming --strip-trailing-cr preserves post-strip prefix/suffix tie-break past COMPARE_CHUNK.
                let mut cr_a_buf = Bytes::with_capacity(131072);
                let mut cr_b_buf = Bytes::with_capacity(131075);
                rt::push_bytes(&mut cr_b_buf, "x\r\n".as_bytes());
                for _ in 0..65536u64 {
                    rt::push_bytes(&mut cr_a_buf, "x\n".as_bytes());
                    rt::push_bytes(&mut cr_b_buf, "x\n".as_bytes());
                }
                let cr_a: Str = rt::text(&[&root, &"/cr_a.txt"]);
                let cr_b: Str = rt::text(&[&root, &"/cr_b.txt"]);
                match rt::sys::fs::write(&cr_a, &cr_a_buf) {
                    Ok(v) => v,
                    Err(e) => break 'defer_35 Err(e.into()),
                };
                match rt::sys::fs::write(&cr_b, &cr_b_buf) {
                    Ok(v) => v,
                    Err(e) => break 'defer_35 Err(e.into()),
                };
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--strip-trailing-cr"),
                        cr_a.clone(),
                        cr_b.clone()
                    ]),
                    1
                );
                assert!(cap_eq("65536a65537\n> x\n"));
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&root.clone());
            end_35__
        }
    });
}

#[test]
fn ignore_modes_align_normalized_lines_but_print_original_bytes() {
    rt::testing::check(|| {
        assert_eq!(
            &*rendered(
                b"A\nX\n",
                b"a\nY\n",
                &vec![Str::lit("-ui"), Str::lit("-La"), Str::lit("-Lb")]
            )?,
            "--- a\n+++ b\n@@ -1,2 +1,2 @@\n A\n-X\n+Y\n"
        );
        assert_eq!(&*rendered(b"a b\n", b"a\tb\n", &vec![Str::lit("-w")])?, "");
        assert_eq!(&*rendered(b"a \n", b"a\n", &vec![Str::lit("-b")])?, "");
        assert!(rendered(b"A\n", b" A\n", &vec![Str::lit("-b")])? != "");
        assert_eq!(
            &*rendered(b"a\n\nb\n", b"a\nb\n", &vec![Str::lit("-B")])?,
            ""
        );
        assert!(rendered(b"a\n\nb\n", b"a\nc\n", &vec![Str::lit("-uB")])?.contains("-\n-b\n+c\n"));
        assert_eq!(
            &*rendered(
                b"a\n\nb\n",
                b"a\nx\nb\n",
                &vec![Str::lit("-uB"), Str::lit("-La"), Str::lit("-Lb")]
            )?,
            "--- a\n+++ b\n@@ -1,3 +1,3 @@\n a\n-\n+x\n b\n"
        );
        assert_eq!(
            &*rendered(
                b"a\n\nb\n",
                b"a\nx\nb\n",
                &vec![Str::lit("--normal"), Str::lit("-B")]
            )?,
            "2c2\n< \n---\n> x\n"
        );
        assert_eq!(
            &*rendered(
                b"a\nx\nb\n\nc\n",
                b"a\ny\nb\nc\n",
                &vec![Str::lit("-uB"), Str::lit("-La"), Str::lit("-Lb")]
            )?,
            "--- a\n+++ b\n@@ -1,5 +1,4 @@\n a\n-x\n+y\n b\n-\n c\n"
        );
        assert_eq!(
            &*rendered(
                b"a\nx\nb\n\nc\n",
                b"a\ny\nb\nc\n",
                &vec![Str::lit("--normal"), Str::lit("-B")]
            )?,
            "2c2\n< x\n---\n> y\n"
        );
        assert_eq!(&*rendered(b"a", b"a\n", &vec![Str::lit("-b")])?, "");
        assert_eq!(&*rendered(b"a", b"a\n", &vec![Str::lit("-w")])?, "");
        assert!(rendered(b"a", b"a\n", &vec![Str::lit("-i")])? != "");
        assert!(rendered(b"a\n\n", b"a", &vec![Str::lit("-b")])? != "");
        assert_eq!(
            &*rendered(b"a\nb\n", b"a\nc\n", &vec![Str::lit("--normal")])?,
            "2c2\n< b\n---\n> c\n"
        );
        assert_eq!(
            &*rendered(
                b"A\nX\n",
                b"a\nY\n",
                &vec![Str::lit("--normal"), Str::lit("-i")]
            )?,
            "2c2\n< X\n---\n> Y\n"
        );
        assert_eq!(&*rendered(b"a\n", b"x\na\n", &Vec::new())?, "0a1\n> x\n");
        assert_eq!(&*rendered(b"a\n", b"a\nx\n", &Vec::new())?, "1a2\n> x\n");
        assert_eq!(&*rendered(b"x\na\n", b"a\n", &Vec::new())?, "1d0\n< x\n");
        Ok(())
    });
}

#[test]
fn b_stat_omits_only_wholly_blank_changes_even_next_to_a_visible_replacement() {
    rt::testing::check(|| {
        let a = "top\n\nhere\nold\nkeep\nend\n";
        let b = "top\nhere\nnew\nkeep\n\nend\n";
        let (code, summary) = captured(
            a.as_bytes(),
            b.as_bytes(),
            &vec![Str::lit("-B"), Str::lit("--stat")],
        )?;
        assert!(code == 1 && summary == "a -> b: +1 -1 (5 unchanged)\n");
        assert_eq!(
            &*rendered(a.as_bytes(), b.as_bytes(), &vec![Str::lit("--stat")])?,
            "a -> b: +2 -2 (4 unchanged)\n"
        );
        assert_eq!(
            &*rendered(
                a.as_bytes(),
                b.as_bytes(),
                &vec![Str::lit("-uB"), Str::lit("--stat")]
            )?,
            &*summary
        );
        // The blank line belongs to the same replacement as "new".
        assert_eq!(
            &*rendered(
                b"a\nold\nb\n",
                b"a\nnew\n\nb\n",
                &vec![Str::lit("-B"), Str::lit("--stat")]
            )?,
            "a -> b: +2 -1 (2 unchanged)\n"
        );
        let (same, ignored) = captured(
            b"a\n \t\nb\n",
            b"a\nb\n",
            &vec![Str::lit("-bB"), Str::lit("--stat")],
        )?;
        assert!(same == 0 && ignored == "a -> b: +0 -0 (3 unchanged)\n");
        // -B ignores only wholly blank hunks after alignment, never by stripping blanks first.
        let blank_swaps: [(Str, Str); 3] = [
            (Str::lit("x\n\n\na\ny\n"), Str::lit("x\na\n\n\ny\n")),
            (Str::lit("\n\nx\n"), Str::lit("x\n\n\n")),
            (Str::lit("\n\n\na\n"), Str::lit("a\n\n\n")),
        ];
        for (lhs, rhs) in blank_swaps.iter() {
            let (c_norm, out_norm) =
                captured(lhs.as_bytes(), rhs.as_bytes(), &vec![Str::lit("-B")])?;
            let (c_min, _) = captured(
                lhs.as_bytes(),
                rhs.as_bytes(),
                &vec![Str::lit("-B"), Str::lit("-d")],
            )?;
            let (c_brief, _) = captured(
                lhs.as_bytes(),
                rhs.as_bytes(),
                &vec![Str::lit("-B"), Str::lit("-q")],
            )?;
            let (c_stat, _) = captured(
                lhs.as_bytes(),
                rhs.as_bytes(),
                &vec![Str::lit("-B"), Str::lit("--stat")],
            )?;
            let (c_col, _) = captured(
                lhs.as_bytes(),
                rhs.as_bytes(),
                &vec![
                    Str::lit("-B"),
                    Str::lit("-y"),
                    Str::lit("--suppress-common-lines"),
                ],
            )?;
            assert!(
                c_norm == 1
                    && out_norm != ""
                    && c_min == 1
                    && c_brief == 1
                    && c_stat == 1
                    && c_col == 1
            );
        }
        Ok(())
    });
}

#[test]
fn a_recursive_comparison_merges_sorted_names_preserves_options_and_includes_absent_files_with_n() {
    rt::testing::check(|| {
        let _layer_44 = rt::sys::SystemFs::provide();
        let _layer_45 = rt::sys::SystemEnv::provide();
        let _layer_46 = rt::sys::stdio::Capture::provide();
        let _layer_47 = rt::sys::clock::Live::provide();

        let root = fresh_dir("tree")?;
        let end_43__ = 'defer_43: {
            let a: Str = rt::text(&[&root, &"/a"]);
            let b: Str = rt::text(&[&root, &"/b"]);
            match rt::sys::fs::make_dir_all(&rt::text(&[&a, &"/sub"])) {
                Ok(v) => v,
                Err(e) => break 'defer_43 Err(e.into()),
            };
            match rt::sys::fs::make_dir_all(&rt::text(&[&b, &"/sub"])) {
                Ok(v) => v,
                Err(e) => break 'defer_43 Err(e.into()),
            };
            match rt::sys::write_text(&rt::text(&[&a, &"/sub/z"]), "old\n") {
                Ok(v) => v,
                Err(e) => break 'defer_43 Err(e.into()),
            };
            match rt::sys::write_text(&rt::text(&[&b, &"/sub/z"]), "new\n") {
                Ok(v) => v,
                Err(e) => break 'defer_43 Err(e.into()),
            };
            match rt::sys::write_text(&rt::text(&[&a, &"/first"]), "gone\n") {
                Ok(v) => v,
                Err(e) => break 'defer_43 Err(e.into()),
            };
            match rt::sys::write_text(&rt::text(&[&b, &"/z"]), "new\n") {
                Ok(v) => v,
                Err(e) => break 'defer_43 Err(e.into()),
            };
            assert_eq!(exec_words(&vec![Str::lit("-q"), a.clone(), b.clone()]), 1);
            let a_sub: Str = rt::path::join_in(rt::path::host_flavor(), &a, "sub");
            let b_sub: Str = rt::path::join_in(rt::path::host_flavor(), &b, "sub");
            assert!(cap_eq(&rt::text(&[
                &"Only in ",
                &a,
                &": first\nCommon subdirectories: ",
                &a_sub,
                &" and ",
                &b_sub,
                &"\nOnly in ",
                &b,
                &": z\n"
            ])));
            assert_eq!(
                exec_words(&vec![
                    Str::lit("-rN"),
                    Str::lit("-L"),
                    Str::lit("A"),
                    Str::lit("-L"),
                    Str::lit("B"),
                    a.clone(),
                    b.clone()
                ]),
                1
            );
            assert!(cap_eq(
                "diff -rN -L A -L B A B\n1d0\n< gone\ndiff -rN -L A -L B A B\n1c1\n< old\n---\n> new\ndiff -rN -L A -L B A B\n0a1\n> new\n"
            ));
            assert_eq!(exec_words(&vec![rt::text(&[&a, &"/sub/z"]), b.clone()]), 1);
            assert!(cap_eq("1c1\n< old\n---\n> new\n"));
            Ok(())
        };
        let _ = rt::sys::fs::remove_tree(&root);
        end_43__
    });
}

#[test]
fn n_treats_a_missing_basename_inside_a_directory_operand_as_empty() {
    rt::testing::check(|| {
        let _layer_49 = rt::sys::SystemFs::provide();
        let _layer_50 = rt::sys::SystemEnv::provide();
        let _layer_51 = rt::sys::stdio::Capture::provide();
        let _layer_52 = rt::sys::clock::Live::provide();

        let root = fresh_dir("dir_new_file")?;
        let end_48__ = 'defer_48: {
            let dir: Str = rt::text(&[&root, &"/dir"]);
            let sub: Str = rt::text(&[&root, &"/sub"]);
            let file: Str = rt::text(&[&sub, &"/item.txt"]);
            let empty: Str = rt::text(&[&sub, &"/empty.txt"]);
            match rt::sys::fs::make_dir_all(&dir) {
                Ok(v) => v,
                Err(e) => break 'defer_48 Err(e.into()),
            };
            match rt::sys::fs::make_dir_all(&sub) {
                Ok(v) => v,
                Err(e) => break 'defer_48 Err(e.into()),
            };
            match rt::sys::write_text(&file, "hi\n") {
                Ok(v) => v,
                Err(e) => break 'defer_48 Err(e.into()),
            };
            match rt::sys::write_text(&empty, "") {
                Ok(v) => v,
                Err(e) => break 'defer_48 Err(e.into()),
            };
            let flavor = rt::path::host_flavor();
            let missing: Str = rt::path::join_in(flavor, &dir, "item.txt");
            assert_eq!(exec_words(&vec![dir.clone(), file.clone()]), 2);
            assert_eq!(exec_words(&vec![file.clone(), dir.clone()]), 2);
            assert_eq!(
                exec_words(&vec![Str::lit("-N"), dir.clone(), Str::lit("-")]),
                2
            );
            assert!(cap_eq(""));
            assert_eq!(
                exec_words(&vec![Str::lit("-N"), dir.clone(), file.clone()]),
                1
            );
            assert!(cap_eq("0a1\n> hi\n"));
            assert_eq!(
                exec_words(&vec![Str::lit("-N"), file.clone(), dir.clone()]),
                1
            );
            assert!(cap_eq("1d0\n< hi\n"));
            assert_eq!(
                exec_words(&vec![
                    Str::lit("-q"),
                    Str::lit("-N"),
                    dir.clone(),
                    file.clone()
                ]),
                1
            );
            assert!(cap_eq(&rt::text(&[
                &"Files ",
                &fmt_shell_in(missing.as_bytes(), flavor),
                &" and ",
                &fmt_shell_in(file.as_bytes(), flavor),
                &" differ\n"
            ])));
            let epoch = match timestamp(Timestamp { ns: 0 }, false) {
                Ok(v) => v,
                Err(e) => break 'defer_48 Err(e.into()),
            };
            let missing_hdr = fmt_name_in(missing.as_bytes(), flavor);
            assert_eq!(
                exec_words(&vec![
                    Str::lit("-u"),
                    Str::lit("-N"),
                    dir.clone(),
                    file.clone()
                ]),
                1
            );
            let unified = match bytes_to_str(&take_cap()) {
                Ok(v) => v,
                Err(e) => break 'defer_48 Err(e.into()),
            };
            assert!(unified.starts_with(&*rt::text(&[
                &"--- ",
                &missing_hdr,
                &"\t",
                &epoch,
                &"\n"
            ])));
            assert!(unified.ends_with("\n@@ -0,0 +1 @@\n+hi\n"));
            assert_eq!(
                exec_words(&vec![Str::lit("-N"), dir.clone(), empty.clone()]),
                0
            );
            assert!(cap_eq(""));
            assert_eq!(
                exec_words(&vec![Str::lit("-N"), empty.clone(), dir.clone()]),
                0
            );
            assert!(cap_eq(""));
            assert_eq!(
                exec_words(&vec![
                    Str::lit("-q"),
                    Str::lit("-N"),
                    dir.clone(),
                    empty.clone()
                ]),
                0
            );
            assert!(cap_eq(""));
            Ok(())
        };
        let _ = rt::sys::fs::remove_tree(&root);
        end_48__
    });
}

#[test]
fn raw_non_utf_8_operands_labels_and_o_output_path_preserve_exact_bytes() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        {
            let _layer_54 = rt::sys::SystemFs::provide();
            let _layer_55 = rt::sys::SystemEnv::provide();
            let _layer_56 = rt::sys::stdio::Capture::provide();
            let _layer_57 = rt::sys::clock::Live::provide();

            let root: Str = fresh_dir("rawpaths")?;
            let end_53__ = 'defer_53: {
                let dir: DirFd = match rt::DirFd::open_dir(&root) {
                    Ok(v) => v,
                    Err(e) => break 'defer_53 Err(e.into()),
                };
                let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
                let dir = &mut *dir_scope;
                let mut la: Bytes = Bytes::new();
                rt::push_bytes(&mut la, "bad_".as_bytes());
                rt::push_byte(&mut la, 0xFF);
                rt::push_bytes(&mut la, "_a".as_bytes());
                let mut lb: Bytes = Bytes::new();
                rt::push_bytes(&mut lb, "bad_".as_bytes());
                rt::push_byte(&mut lb, 0xFE);
                rt::push_bytes(&mut lb, "_b".as_bytes());
                let mut lo: Bytes = Bytes::new();
                rt::push_bytes(&mut lo, "bad_".as_bytes());
                rt::push_byte(&mut lo, 0x80);
                rt::push_bytes(&mut lo, "_o".as_bytes());
                let mut lp: Bytes = Bytes::new();
                rt::push_bytes(&mut lp, "bad_".as_bytes());
                rt::push_byte(&mut lp, 0xC3);
                rt::push_bytes(&mut lp, "_p".as_bytes());
                {
                    let fda: Fd = match dir.open_at_bytes(
                        &la,
                        rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
                        420,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_53 Err(e.into()),
                    };
                    let _fda_guard = Scoped::new(fda, rt::os::close_quiet);
                    match rt::os::write_all(fda, b"one\ntwo\n") {
                        Ok(v) => v,
                        Err(e) => break 'defer_53 Err(e.into()),
                    };
                }
                {
                    let fdb: Fd = match dir.open_at_bytes(
                        &lb,
                        rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
                        420,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_53 Err(e.into()),
                    };
                    let _fdb_guard = Scoped::new(fdb, rt::os::close_quiet);
                    match rt::os::write_all(fdb, b"one\nthree\n") {
                        Ok(v) => v,
                        Err(e) => break 'defer_53 Err(e.into()),
                    };
                }
                let mut pa: Bytes = Bytes::new();
                rt::push_bytes(&mut pa, root.as_bytes());
                rt::push_byte(&mut pa, b'/');
                rt::push_bytes(&mut pa, &la);
                let mut pb: Bytes = Bytes::new();
                rt::push_bytes(&mut pb, root.as_bytes());
                rt::push_byte(&mut pb, b'/');
                rt::push_bytes(&mut pb, &lb);
                let mut po: Bytes = Bytes::new();
                rt::push_bytes(&mut po, root.as_bytes());
                rt::push_byte(&mut po, b'/');
                rt::push_bytes(&mut po, &lo);
                let mut pp: Bytes = Bytes::new();
                rt::push_bytes(&mut pp, root.as_bytes());
                rt::push_byte(&mut pp, b'/');
                rt::push_bytes(&mut pp, &lp);
                let mut uargs: Vec<Bytes> = Vec::new();
                let mut fl_u: Bytes = Bytes::new();
                rt::push_bytes(&mut fl_u, "-u".as_bytes());
                uargs.push(fl_u);
                let mut label = Bytes::new();
                rt::push_bytes(&mut label, "-L".as_bytes());
                uargs.push(rt::clone_vec(&label));
                uargs.push(rt::clone_vec(&pa));
                uargs.push(label);
                uargs.push(rt::clone_vec(&pb));
                uargs.push(rt::clone_vec(&pa));
                uargs.push(rt::clone_vec(&pb));
                assert_eq!(exec_raw_words(&uargs), 1);
                let patch_bytes: Vec<u8> = take_cap();
                let mut hdr: Bytes = Bytes::new();
                rt::push_bytes(&mut hdr, "--- ".as_bytes());
                rt::push_bytes(&mut hdr, &pa);
                rt::push_byte(&mut hdr, b'\n');
                rt::push_bytes(&mut hdr, "+++ ".as_bytes());
                rt::push_bytes(&mut hdr, &pb);
                rt::push_byte(&mut hdr, b'\n');
                assert!(patch_bytes.len() > hdr.len());
                assert!(&(&patch_bytes)[..hdr.len()] == &hdr);
                {
                    let fdp: Fd = match dir.open_at_bytes(
                        &lp,
                        rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
                        420,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_53 Err(e.into()),
                    };
                    let _fdp_guard = Scoped::new(fdp, rt::os::close_quiet);
                    match rt::os::write_all(fdp, &patch_bytes) {
                        Ok(v) => v,
                        Err(e) => break 'defer_53 Err(e.into()),
                    };
                }
                let mut aargs: Vec<Bytes> = Vec::new();
                let mut fl_ap: Bytes = Bytes::new();
                rt::push_bytes(&mut fl_ap, "--apply".as_bytes());
                let mut fl_o: Bytes = Bytes::new();
                rt::push_bytes(&mut fl_o, "-o".as_bytes());
                aargs.push(fl_ap);
                aargs.push(fl_o);
                aargs.push(rt::clone_vec(&po));
                aargs.push(rt::clone_vec(&pp));
                aargs.push(rt::clone_vec(&pa));
                assert_eq!(exec_raw_words(&aargs), 0);
                let mut got_o: Bytes = Bytes::with_capacity(64);
                {
                    let fdo: Fd = match dir.open_at_bytes(&lo, rt::os::O_RDONLY, 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_53 Err(e.into()),
                    };
                    let _fdo_guard = Scoped::new(fdo, rt::os::close_quiet);
                    let _ = match rt::sys::fs::read_some(fdo, &mut got_o) {
                        Ok(v) => v,
                        Err(e) => break 'defer_53 Err(e.into()),
                    };
                }
                assert!(&got_o == b"one\nthree\n");
                let _ = dir.unlink_at_bytes(&la, 0);
                let _ = dir.unlink_at_bytes(&lb, 0);
                let _ = dir.unlink_at_bytes(&lo, 0);
                let _ = dir.unlink_at_bytes(&lp, 0);
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&root.clone());
            end_53__
        }
    });
}

#[test]
fn linux_proc_pseudo_files_with_zero_st_size_are_read_instead_of_assumed_identical() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        {
            let _layer_59 = rt::sys::SystemFs::provide();
            let _layer_60 = rt::sys::stdio::Null::provide();
            let _layer_61 = rt::sys::SystemEnv::provide();
            let _layer_62 = rt::sys::clock::Live::provide();

            let root: Str = fresh_dir("proc")?;
            let end_58__ = 'defer_58: {
                let empty: Str = rt::text(&[&root, &"/empty"]);
                let copy_f: Str = rt::text(&[&root, &"/proc_version"]);
                match rt::sys::write_text(&empty, "") {
                    Ok(v) => v,
                    Err(e) => break 'defer_58 Err(e.into()),
                };
                let pv = match rt::sys::fs::read("/proc/version") {
                    Ok(v) => v,
                    Err(e) => break 'defer_58 Err(e.into()),
                };
                assert!(!pv.is_empty());
                match rt::sys::fs::write(&copy_f, &pv) {
                    Ok(v) => v,
                    Err(e) => break 'defer_58 Err(e.into()),
                };
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-q"),
                        Str::lit("/proc/version"),
                        empty.clone()
                    ]),
                    1
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-u"),
                        Str::lit("/proc/version"),
                        empty.clone()
                    ]),
                    1
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-q"),
                        Str::lit("/proc/version"),
                        copy_f.clone()
                    ]),
                    0
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-s"),
                        Str::lit("/proc/version"),
                        copy_f.clone()
                    ]),
                    0
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-u"),
                        Str::lit("/proc/version"),
                        copy_f.clone()
                    ]),
                    0
                );
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&root.clone());
            end_58__
        }
    });
}

#[test]
fn bdiff_apply_rejects_eof_append_on_unterminated_base_check_usage_lists_0_1_2_and_stat_rejects_o()
{
    rt::testing::check(|| {
        assert!(usage().contains("exit 0, 1, or 2"));
        {
            let _layer_64 = rt::sys::SystemFs::provide();
            let _layer_65 = rt::sys::stdio::Null::provide();
            let _layer_66 = rt::sys::SystemEnv::provide();
            let _layer_67 = rt::sys::clock::Live::provide();

            let root: Str = fresh_dir("eof_append_nonl")?;
            let end_63__ = 'defer_63: {
                let base_f: Str = rt::text(&[&root, &"/base"]);
                let patch_f: Str = rt::text(&[&root, &"/p.diff"]);
                let out_f: Str = rt::text(&[&root, &"/out.txt"]);
                match rt::sys::write_text(&base_f, "a") {
                    Ok(v) => v,
                    Err(e) => break 'defer_63 Err(e.into()),
                };
                match rt::sys::write_text(&patch_f, "--- a\n+++ b\n@@ -1,0 +2 @@\n+b\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_63 Err(e.into()),
                };
                assert_eq!(
                    exec_words(&vec![Str::lit("--apply"), patch_f.clone(), base_f.clone()]),
                    2
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--apply"),
                        Str::lit("--check"),
                        patch_f.clone(),
                        base_f.clone()
                    ]),
                    2
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--apply"),
                        Str::lit("-o"),
                        out_f.clone(),
                        patch_f.clone(),
                        base_f.clone()
                    ]),
                    2
                );
                assert_eq!(
                    &*(match rt::sys::fs::read_text(&base_f) {
                        Ok(v) => v,
                        Err(e) => break 'defer_63 Err(e.into()),
                    }),
                    "a"
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--stat"),
                        Str::lit("-o"),
                        out_f.clone(),
                        base_f.clone(),
                        base_f.clone()
                    ]),
                    2
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-o"),
                        out_f.clone(),
                        base_f.clone(),
                        base_f.clone()
                    ]),
                    2
                );
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&root.clone());
            end_63__
        }
    });
}

#[test]
fn columns_clip_to_the_page_preserve_tabs_and_mark_mismatched_terminators() {
    rt::testing::check(|| {
        assert_eq!(
            &*rendered(
                b"a\nabcdefghij\n\n",
                b"a\nABCDEFGHIJ\n\n",
                &vec![Str::lit("-yW20")]
            )?,
            "a\ta\nabcde |\tABCDE\n\n"
        );
        assert_eq!(
            &*rendered(b"x\n", b"y", &vec![Str::lit("-yW20")])?,
            "x     /\ty\n"
        );
        assert_eq!(
            &*rendered(b"x", b"y\n", &vec![Str::lit("-yW20")])?,
            "x     \\\ty\n"
        );
        assert_eq!(
            &*rendered(b"abcdefg\tX\n", b"abcdefg\tY\n", &vec![Str::lit("-ytW20")])?,
            "abcdefg  |  abcdefg \n"
        );
        assert_eq!(
            &*rendered(
                b"abc\n",
                b"abc\n",
                &vec![Str::lit("-yW20"), Str::lit("--left-column")]
            )?,
            "abc   (\n"
        );
        assert_eq!(
            &*rendered(
                b"a\n",
                b"a\nb\n",
                &vec![Str::lit("-yW20"), Str::lit("--suppress-common-lines")]
            )?,
            "      >\tb\n"
        );
        Ok(())
    });
}

#[test]
fn bdiff_no_dereference_distinguishes_non_utf_8_symlink_targets_on_linux() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        {
            let _layer_69 = rt::sys::SystemFs::provide();
            let _layer_70 = rt::sys::stdio::Capture::provide();
            let _layer_71 = rt::sys::SystemEnv::provide();
            let _layer_72 = rt::sys::SystemProcess::provide();
            let _layer_73 = rt::sys::clock::Live::provide();

            let root: Str = fresh_dir("raw_symlinks")?;
            let end_68__ = 'defer_68: {
                // Create real ext4 symlinks pointing to target_\xff vs target_\xfe (both would lossy-decode to target_\u{FFFD}).
                let script = "ln -s \"$(printf 'target_\\377')\" \"$1/link_a\" && ln -s \"$(printf 'target_\\376')\" \"$1/link_b\" && ln -s \"$(printf 'target_\\377')\" \"$1/link_c\"";
                let mut cmd: Command = rt::sys::command("/bin/sh");
                rt::sys::arg(&mut cmd, "-c");
                rt::sys::arg(&mut cmd, script);
                rt::sys::arg(&mut cmd, "sh");
                rt::sys::arg(&mut cmd, &root.clone());
                let out: Output = match rt::sys::process::run_status(&cmd) {
                    Ok(v) => v,
                    Err(e) => break 'defer_68 Err(e.into()),
                };
                assert!(out.status == Exit::Code(0));
                let la = rt::text(&[&root, &"/link_a"]);
                let lb = rt::text(&[&root, &"/link_b"]);
                let lc = rt::text(&[&root, &"/link_c"]);
                // Different raw non-UTF-8 targets -> exit 1 and report differing symbolic links.
                rt::sys::stdio::Capture::clear_stdout();
                assert_eq!(
                    exec_words(&vec![Str::lit("--no-dereference"), la.clone(), lb.clone()]),
                    1
                );
                let mut qr = Str::new();
                push_c_quoted(&mut qr, root.as_bytes(), Quote::Single, PathFlavor::Posix);
                let qroot = &qr[1..qr.len() - 1];
                let mut want = rt::text(&[
                    &"Symbolic links '",
                    &qroot,
                    &"/link_a' -> 'target_\\377' and ",
                ]);
                want.push_str(&rt::text(&[
                    &"'",
                    &qroot,
                    &"/link_b' -> 'target_\\376' differ\n",
                ]));
                assert!(cap_eq(&want));
                // Identical raw non-UTF-8 targets -> exit 0 (and -s reports identical).
                rt::sys::stdio::Capture::clear_stdout();
                assert_eq!(
                    exec_words(&vec![Str::lit("--no-dereference"), la.clone(), lc.clone()]),
                    0
                );
                assert_eq!(take_cap().len() as u64, 0);
                rt::sys::stdio::Capture::clear_stdout();
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--no-dereference"),
                        Str::lit("-s"),
                        la.clone(),
                        lc.clone()
                    ]),
                    0
                );
                assert!(cap_eq(&rt::text(&[
                    &"Files ",
                    &fmt_shell(la.as_bytes()),
                    &" and ",
                    &fmt_shell(lc.as_bytes()),
                    &" are identical\n"
                ])));
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&root.clone());
            end_68__
        }
    });
}

#[test]
fn bdiff_no_dereference_quotes_symlink_paths_and_targets_like_gnu_diff_in_c_locale() {
    rt::testing::check(|| {
        {
            let _layer_75 = rt::sys::SystemFs::provide();
            let _layer_76 = rt::sys::stdio::Capture::provide();
            let _layer_77 = rt::sys::SystemEnv::provide();
            let _layer_78 = rt::sys::clock::Live::provide();

            let root = fresh_dir("symlink_quote")?;
            let end_74__ = 'defer_74: {
                let la = rt::text(&[&root, &"/name 'a"]);
                let lb = rt::text(&[&root, &"/name_b"]);
                match rt::os::symlink("it's \"quoted\"\\ok", &la) {
                    Ok(v) => v,
                    Err(e) => break 'defer_74 Err(e.into()),
                };
                match rt::os::symlink("a\tb\nc\rd\x07\x1b\x7f", &lb) {
                    Ok(v) => v,
                    Err(e) => break 'defer_74 Err(e.into()),
                };
                let mut qr = Str::new();
                push_c_quoted(&mut qr, root.as_bytes(), Quote::Single, PathFlavor::Posix);
                let qroot = &qr[1..qr.len() - 1];
                let mut want = rt::text(&[
                    &"Symbolic links '",
                    &qroot,
                    &"/name \\'a' -> 'it\\'s \"quoted\"\\\\ok' and ",
                ]);
                want.push_str(&rt::text(&[
                    &"'",
                    &qroot,
                    &"/name_b' -> 'a\\tb\\nc\\rd\\a\\033\\177' differ\n",
                ]));
                assert_eq!(
                    exec_words(&vec![Str::lit("--no-dereference"), la.clone(), lb.clone()]),
                    1
                );
                assert!(cap_eq(&want));
                // GNU diff prints the same message under -q and ignores -L labels on symlink pairs.
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-q"),
                        Str::lit("--no-dereference"),
                        Str::lit("-L"),
                        Str::lit("L1"),
                        Str::lit("-L"),
                        Str::lit("L2"),
                        la,
                        lb
                    ]),
                    1
                );
                assert!(cap_eq(&want));
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&root);
            end_74__
        }
    });
}

#[test]
fn context_diff_headers_use_iso_timestamps_in_non_c_lc_time_locales() {
    rt::testing::check(|| {
        {
            let _layer_82 = rt::sys::SystemFs::provide();
            let _layer_83 = rt::sys::SystemEnv::provide();
            let _layer_84 = rt::sys::clock::Fixed::provide();

            let root = fresh_dir("ctx_time")?;
            let end_79__ = 'defer_79: {
                let fa = rt::text(&[&root, &"/a.txt"]);
                let fb = rt::text(&[&root, &"/b.txt"]);
                match rt::sys::write_text(&fa, "a\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_79 Err(e.into()),
                };
                match rt::sys::write_text(&fb, "b\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_79 Err(e.into()),
                };
                let ta = (match rt::sys::fs::stat(&fa) {
                    Ok(v) => v,
                    Err(e) => break 'defer_79 Err(e.into()),
                })
                .modified;
                let tb = (match rt::sys::fs::stat(&fb) {
                    Ok(v) => v,
                    Err(e) => break 'defer_79 Err(e.into()),
                })
                .modified;
                let ctime_a = match timestamp(ta, true) {
                    Ok(v) => v,
                    Err(e) => break 'defer_79 Err(e.into()),
                };
                let ctime_b = match timestamp(tb, true) {
                    Ok(v) => v,
                    Err(e) => break 'defer_79 Err(e.into()),
                };
                let iso_a = match timestamp(ta, false) {
                    Ok(v) => v,
                    Err(e) => break 'defer_79 Err(e.into()),
                };
                let iso_b = match timestamp(tb, false) {
                    Ok(v) => v,
                    Err(e) => break 'defer_79 Err(e.into()),
                };
                assert_eq!(ctime_a.len() as u64, 24);
                assert_eq!(iso_a.len() as u64, 35);
                assert!(&iso_a[29..35] == " +0000");
                let ha = fmt_name_in(fa.as_bytes(), rt::path::host_flavor());
                let hb = fmt_name_in(fb.as_bytes(), rt::path::host_flavor());
                let body = "***************\n*** 1 ****\n! a\n--- 1 ----\n! b\n";
                let want_ctime = rt::text(&[
                    &"*** ", &ha, &"\t", &ctime_a, &"\n--- ", &hb, &"\t", &ctime_b, &"\n", &body,
                ]);
                let want_iso = rt::text(&[
                    &"*** ", &ha, &"\t", &iso_a, &"\n--- ", &hb, &"\t", &iso_b, &"\n", &body,
                ]);
                {
                    let _layer_80 = rt::sys::env::Test::provide();
                    let _layer_81 = rt::sys::stdio::Capture::provide();

                    rt::sys::env::Test::unset("LC_ALL");
                    rt::sys::env::Test::unset("LC_TIME");
                    rt::sys::env::Test::unset("LANG");
                    assert_eq!(exec_words(&vec![Str::lit("-c"), fa.clone(), fb.clone()]), 1);
                    assert!(cap_eq(&want_ctime));
                    rt::sys::env::Test::set("LANG", "C.UTF-8");
                    assert_eq!(exec_words(&vec![Str::lit("-c"), fa.clone(), fb.clone()]), 1);
                    assert!(cap_eq(&want_iso));
                    rt::sys::env::Test::set("LC_TIME", "C");
                    assert_eq!(exec_words(&vec![Str::lit("-c"), fa.clone(), fb.clone()]), 1);
                    assert!(cap_eq(&want_ctime));
                    rt::sys::env::Test::set("LC_TIME", "C.UTF-8");
                    rt::sys::env::Test::set("LC_ALL", "POSIX");
                    assert_eq!(exec_words(&vec![Str::lit("-c"), fa.clone(), fb.clone()]), 1);
                    assert!(cap_eq(&want_ctime));
                    // Empty overrides fall through to LANG; -L suppresses only its own timestamp.
                    rt::sys::env::Test::set("LC_ALL", "");
                    rt::sys::env::Test::set("LC_TIME", "");
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("-c"),
                            Str::lit("-L"),
                            Str::lit("left"),
                            fa,
                            fb
                        ]),
                        1
                    );
                    assert!(cap_eq(&rt::text(&[
                        &"*** left\n--- ",
                        &hb,
                        &"\t",
                        &iso_b,
                        &"\n",
                        &body
                    ])));
                    Ok(())
                }
            };
            let _ = rt::sys::fs::remove_tree(&root);
            end_79__
        }
    });
}

#[test]
fn parallel_prefix_stops_at_the_earliest_changed_chunk_and_never_skips_a_short_read() {
    rt::testing::check(|| {
        let _layer_88 = rt::sys::SystemFs::provide();
        let _layer_89 = rt::sys::SystemEnv::provide();

        let root = fresh_dir("prefix")?;
        let end_85__ = 'defer_85: {
            let n = 9 * SCAN_CHUNK + 17;
            let mut data: Vec<u8> = vec![b'a'; n as usize];
            match rt::sys::fs::write(&rt::text(&[&root, &"/a"]), &rt::clone_vec(&data)) {
                Ok(v) => v,
                Err(e) => break 'defer_85 Err(e.into()),
            };
            data[(7 * SCAN_CHUNK) as usize] = b'x';
            data[(3 * SCAN_CHUNK - 1) as usize] = b'y';
            match rt::sys::fs::write(&rt::text(&[&root, &"/b"]), &data) {
                Ok(v) => v,
                Err(e) => break 'defer_85 Err(e.into()),
            };
            let a = match open_arg_read(&rt::OsPath::from_str(&rt::text(&[&root, &"/a"]))) {
                Ok(v) => v,
                Err(e) => break 'defer_85 Err(e.into()),
            };
            let end_86__ = 'defer_86: {
                let b = match open_arg_read(&rt::OsPath::from_str(&rt::text(&[&root, &"/b"]))) {
                    Ok(v) => v,
                    Err(e) => break 'defer_86 Err(e.into()),
                };
                let end_87__ = {
                    let x = a.raw;
                    let y = b.raw;
                    assert_eq!(parallel_prefix(x, y, SCAN_CHUNK, n, 4), 2 * SCAN_CHUNK);
                    assert_eq!(parallel_prefix(x, y, 3 * SCAN_CHUNK, n, 3), 7 * SCAN_CHUNK);
                    assert_eq!(parallel_prefix(x, x, SCAN_CHUNK, n, 4), n);
                    assert_eq!(parallel_prefix(x, x, SCAN_CHUNK, n + 1, 4), 9 * SCAN_CHUNK);
                    Ok(())
                };
                rt::sys::close_quiet(b);
                end_87__
            };
            rt::sys::close_quiet(a);
            end_86__
        };
        let _ = rt::sys::fs::remove_tree(&root.clone());
        end_85__
    });
}

pub(crate) fn fmt_name_in(path: &[u8], flavor: PathFlavor) -> Str {
    let mut buf = Bytes::new();
    push_name_in(&mut buf, path, flavor);
    match bytes_to_str(&buf) {
        Ok(v) => v,
        Err(Malformed { .. }) => {
            assert!(false);
            Str::new()
        }
    }
}

pub(crate) fn fmt_preamble_in(
    a: &[u8],
    b: &[u8],
    flags: &Vec<Str>,
    child: bool,
    flavor: PathFlavor,
) -> Result<Str, rt::OneOf2<Fault, IoError>> {
    {
        let _layer_90 = rt::sys::clock::Fixed::provide();

        let o = parse_words(flags).map_err(rt::OneOf2::A)?;
        let pair = Pair {
            a: File {
                path: rt::OsPath::from_bytes(a),
                source: Source::Disk,
                kind: FileKind::File,
                id: Identity {
                    device: 0,
                    inode: 0,
                },
                modified: Timestamp { ns: 0 },
                len: 0,
                mode: 0,
                allocated: false,
            },
            b: File {
                path: rt::OsPath::from_bytes(b),
                source: Source::Disk,
                kind: FileKind::File,
                id: Identity {
                    device: 0,
                    inode: 0,
                },
                modified: Timestamp { ns: 0 },
                len: 0,
                mode: 0,
                allocated: false,
            },
            child,
        };
        let mut buf = Bytes::new();
        push_preamble(&mut buf, &o, &pair, flavor).map_err(rt::OneOf2::B)?;
        Ok(bytes_to_str(&buf).unwrap_or_default())
    }
}

#[test]
fn windows_diff_headers_emit_forward_slashes_while_preserving_c_quoting_and_posix_backslashes() {
    rt::testing::check(|| {
        let win = PathFlavor::Windows;
        let px = PathFlavor::Posix;
        // Top-level, nested, spaces, and UTF-8 ('ą' = 0xC4 0x85 -> \304\205).
        assert_eq!(&*fmt_name_in(b"a\\top.txt", win), "a/top.txt");
        assert_eq!(&*fmt_name_in(b"a\\sub\\deep.txt", win), "a/sub/deep.txt");
        assert_eq!(
            &*fmt_name_in(b"a\\dir A\\file name.txt", win),
            "\"a/dir A/file name.txt\""
        );
        assert_eq!(
            &*fmt_name_in("a\\dir A\\sub ą\\f.txt".as_bytes(), win),
            "\"a/dir A/sub \\304\\205/f.txt\""
        );
        // POSIX literal backslashes stay escaped, never rewritten to '/'.
        assert_eq!(
            &*fmt_name_in(b"a/dir\\name.txt", px),
            "\"a/dir\\\\name.txt\""
        );
        assert_eq!(
            &*fmt_name_in("a/sub\\ą.txt".as_bytes(), px),
            "\"a/sub\\\\\\304\\205.txt\""
        );
        // Recursive entry joining under Windows collapses trailing '\\' and emits '/' headers.
        let a_deep = entry(
            &entry(
                &entry(&rt::OsPath::from_str("a\\\\"), b"dir A", win),
                "sub ą".as_bytes(),
                win,
            ),
            b"f.txt",
            win,
        );
        let b_deep = entry(
            &entry(
                &entry(&rt::OsPath::from_str("b\\\\"), b"dir A", win),
                "sub ą".as_bytes(),
                win,
            ),
            b"f.txt",
            win,
        );
        let ts_u = "1970-01-01 00:00:00.000000000 +0000";
        let ts_c = "Thu Jan  1 00:00:00 1970";
        assert_eq!(
            &*fmt_preamble_in(
                a_deep.view_of(),
                b_deep.view_of(),
                &vec![Str::lit("-ru")],
                true,
                win
            )?,
            &*rt::text(&[
                &"diff -ru \"a/dir A/sub \\304\\205/f.txt\" \"b/dir A/sub \\304\\205/f.txt\"\n--- \"a/dir A/sub \\304\\205/f.txt\"\t",
                &ts_u,
                &"\n+++ \"b/dir A/sub \\304\\205/f.txt\"\t",
                &ts_u,
                &"\n"
            ])
        );
        assert_eq!(
            &*fmt_preamble_in(
                b"a\\sub\\f.txt",
                b"b\\sub\\f.txt",
                &vec![Str::lit("-rc")],
                true,
                win
            )?,
            &*rt::text(&[
                &"diff -rc a/sub/f.txt b/sub/f.txt\n*** a/sub/f.txt\t",
                &ts_c,
                &"\n--- b/sub/f.txt\t",
                &ts_c,
                &"\n"
            ])
        );
        assert_eq!(
            &*fmt_preamble_in(
                b"a\\file.txt",
                b"b\\file.txt",
                &vec![Str::lit("-u")],
                false,
                win
            )?,
            &*rt::text(&[
                &"--- a/file.txt\t",
                &ts_u,
                &"\n+++ b/file.txt\t",
                &ts_u,
                &"\n"
            ])
        );
        // Explicit -L labels keep literal backslashes untouched even on Windows.
        assert_eq!(
            &*fmt_preamble_in(
                b"a\\f",
                b"b\\f",
                &vec![
                    Str::lit("-ru"),
                    Str::lit("-L"),
                    Str::lit("old\\lbl"),
                    Str::lit("-L"),
                    Str::lit("new\\lbl")
                ],
                true,
                win
            )?,
            "diff -ru -L 'old\\lbl' -L 'new\\lbl' \"old\\\\lbl\" \"new\\\\lbl\"\n--- old\\lbl\n+++ new\\lbl\n"
        );
        // POSIX recursive entry with trailing '\\' keeps literal backslashes intact.
        let px_path = entry(&rt::OsPath::from_str("a\\\\"), b"f.txt", px);
        assert_eq!(&*fmt_name_in(px_path.view_of(), px), "\"a\\\\\\\\/f.txt\"");
        Ok(())
    });
}

#[test]
fn exec_words_resolves_color_via_std_sys_colormode_for_always_never_auto_tty_and_env_vars() {
    rt::testing::check(|| {
        {
            let _layer_94 = rt::sys::SystemFs::provide();
            let _layer_95 = rt::sys::SystemEnv::provide();
            let _layer_96 = rt::sys::clock::Live::provide();

            let root = fresh_dir("color")?;
            let end_91__ = 'defer_91: {
                let fa: Str = rt::text(&[&root, &"/a.txt"]);
                let fb: Str = rt::text(&[&root, &"/b.txt"]);
                match rt::sys::write_text(&fa, "x\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                match rt::sys::write_text(&fb, "y\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_91 Err(e.into()),
                };
                let plain = "1c1\n< x\n---\n> y\n";
                let colored = "\x1b[36m1c1\x1b[0m\n\x1b[31m< x\x1b[0m\n---\n\x1b[32m> y\x1b[0m\n";
                {
                    let _layer_92 = rt::sys::env::Test::provide();
                    let _layer_93 = rt::sys::stdio::Capture::provide();

                    // Pipe (non-TTY): omitted, --color=auto, bare --color, and --color=never stay plain; --color=always colors.
                    rt::sys::stdio::Capture::set_tty(false);
                    assert!(exec_words(&vec![fa.clone(), fb.clone()]) == 1 && cap_eq(plain));
                    assert!(
                        exec_words(&vec![Str::lit("--color=auto"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(plain)
                    );
                    assert!(
                        exec_words(&vec![Str::lit("--color"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(plain)
                    );
                    assert!(
                        exec_words(&vec![Str::lit("--color=never"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(plain)
                    );
                    assert!(
                        exec_words(&vec![Str::lit("--color=always"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(colored)
                    );
                    // FORCE_COLOR and CLICOLOR_FORCE enable auto on a pipe ("0" does not); never and default still stay plain.
                    rt::sys::env::Test::set("FORCE_COLOR", "0");
                    assert!(
                        exec_words(&vec![Str::lit("--color=auto"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(plain)
                    );
                    rt::sys::env::Test::set("FORCE_COLOR", "1");
                    assert!(
                        exec_words(&vec![Str::lit("--color=auto"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(colored)
                    );
                    assert!(
                        exec_words(&vec![Str::lit("--color"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(colored)
                    );
                    assert!(
                        exec_words(&vec![Str::lit("--color=never"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(plain)
                    );
                    assert!(exec_words(&vec![fa.clone(), fb.clone()]) == 1 && cap_eq(plain));
                    rt::sys::env::Test::unset("FORCE_COLOR");
                    rt::sys::env::Test::set("CLICOLOR_FORCE", "1");
                    assert!(
                        exec_words(&vec![Str::lit("--color=auto"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(colored)
                    );
                    assert!(
                        exec_words(&vec![Str::lit("--color=never"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(plain)
                    );
                    rt::sys::env::Test::unset("CLICOLOR_FORCE");
                    // TTY: auto colors by default; never and omitted default stay plain.
                    rt::sys::stdio::Capture::set_tty(true);
                    assert!(
                        exec_words(&vec![Str::lit("--color=auto"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(colored)
                    );
                    assert!(
                        exec_words(&vec![Str::lit("--color=never"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(plain)
                    );
                    assert!(exec_words(&vec![fa.clone(), fb.clone()]) == 1 && cap_eq(plain));
                    // TERM=dumb disables auto on a TTY; always and FORCE_COLOR override it.
                    rt::sys::env::Test::set("TERM", "dumb");
                    assert!(
                        exec_words(&vec![Str::lit("--color=auto"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(plain)
                    );
                    assert!(
                        exec_words(&vec![Str::lit("--color=always"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(colored)
                    );
                    rt::sys::env::Test::set("FORCE_COLOR", "1");
                    assert!(
                        exec_words(&vec![Str::lit("--color=auto"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(colored)
                    );
                    rt::sys::env::Test::unset("FORCE_COLOR");
                    rt::sys::env::Test::set("TERM", "xterm-256color");
                    assert!(
                        exec_words(&vec![Str::lit("--color=auto"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(colored)
                    );
                    // CLICOLOR=0 disables auto on a TTY; always and CLICOLOR_FORCE override it.
                    rt::sys::env::Test::set("CLICOLOR", "0");
                    assert!(
                        exec_words(&vec![Str::lit("--color=auto"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(plain)
                    );
                    assert!(
                        exec_words(&vec![Str::lit("--color=always"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(colored)
                    );
                    rt::sys::env::Test::set("CLICOLOR_FORCE", "1");
                    assert!(
                        exec_words(&vec![Str::lit("--color=auto"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(colored)
                    );
                    rt::sys::env::Test::unset("CLICOLOR_FORCE");
                    rt::sys::env::Test::set("CLICOLOR", "1");
                    assert!(
                        exec_words(&vec![Str::lit("--color=auto"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(colored)
                    );
                    // Non-empty NO_COLOR beats TTY, FORCE_COLOR, and CLICOLOR_FORCE; empty NO_COLOR is ignored; always wins.
                    rt::sys::env::Test::set("NO_COLOR", "");
                    assert!(
                        exec_words(&vec![Str::lit("--color=auto"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(colored)
                    );
                    rt::sys::env::Test::set("NO_COLOR", "1");
                    assert!(
                        exec_words(&vec![Str::lit("--color=auto"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(plain)
                    );
                    rt::sys::env::Test::set("FORCE_COLOR", "1");
                    assert!(
                        exec_words(&vec![Str::lit("--color=auto"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(plain)
                    );
                    rt::sys::env::Test::set("CLICOLOR_FORCE", "1");
                    assert!(
                        exec_words(&vec![Str::lit("--color=auto"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(plain)
                    );
                    assert!(
                        exec_words(&vec![Str::lit("--color=always"), fa.clone(), fb.clone()]) == 1
                            && cap_eq(colored)
                    );
                    Ok(())
                }
            };
            let _ = rt::sys::fs::remove_tree(&root);
            end_91__
        }
    });
}

#[test]
fn qi_compares_unequal_length_lf_filled_files_past_the_brief_probe_without_underflow() {
    rt::testing::check(|| {
        let _layer_98 = rt::sys::SystemFs::provide();
        let _layer_99 = rt::sys::SystemEnv::provide();
        let _layer_100 = rt::sys::stdio::Capture::provide();
        let _layer_101 = rt::sys::clock::Live::provide();

        let root = fresh_dir("qi_prefix")?;
        let end_97__ = 'defer_97: {
            let fa: Str = rt::text(&[&root, &"/a.txt"]);
            let fb: Str = rt::text(&[&root, &"/b.txt"]);
            match rt::sys::fs::write(&fa, &vec![b'\n'; 8192]) {
                Ok(v) => v,
                Err(e) => break 'defer_97 Err(e.into()),
            };
            match rt::sys::fs::write(&fb, &vec![b'\n'; 8193]) {
                Ok(v) => v,
                Err(e) => break 'defer_97 Err(e.into()),
            };
            assert_eq!(
                exec_words(&vec![Str::lit("-qi"), fa.clone(), fb.clone()]),
                1
            );
            let (qfa, qfb) = (fmt_shell(fa.as_bytes()), fmt_shell(fb.as_bytes()));
            assert!(cap_eq(&rt::text(&[
                &"Files ",
                &qfa,
                &" and ",
                &qfb,
                &" differ\n"
            ])));
            assert_eq!(
                exec_words(&vec![Str::lit("-qi"), fb.clone(), fa.clone()]),
                1
            );
            assert!(cap_eq(&rt::text(&[
                &"Files ",
                &qfb,
                &" and ",
                &qfa,
                &" differ\n"
            ])));
            Ok(())
        };
        let _ = rt::sys::fs::remove_tree(&root);
        end_97__
    });
}

pub(crate) fn append_bytes(path: &str, data: &[u8]) -> Result<(), Errno> {
    let fd: Fd = rt::os::open(path, rt::os::O_WRONLY | rt::os::O_APPEND, 0)?;
    let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
    rt::os::write_all(fd, data)
}

#[test]
fn compare_files_refreshes_descriptor_lengths_when_a_file_grows_after_inspect() {
    rt::testing::check(|| {
        {
            let _layer_103 = rt::sys::SystemFs::provide();
            let _layer_104 = rt::sys::SystemEnv::provide();
            let _layer_105 = rt::sys::stdio::Capture::provide();
            let _layer_106 = rt::sys::clock::Live::provide();

            let root = fresh_dir("grow_after_inspect")?;
            let end_102__ = 'defer_102: {
                let fa: Str = rt::text(&[&root, &"/a.txt"]);
                let fb: Str = rt::text(&[&root, &"/b.txt"]);
                match rt::sys::write_text(&fa, "same\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_102 Err(e.into()),
                };
                match rt::sys::write_text(&fb, "same\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_102 Err(e.into()),
                };
                let pair = Pair {
                    a: inspect(rt::OsPath::from_str(&fa), false),
                    b: inspect(rt::OsPath::from_str(&fb), false),
                    child: false,
                };
                assert!(pair.a.len == 5 && pair.b.len == 5);
                match append_bytes(&fb, b"extra\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_102 Err(e.into()),
                };
                let normal = match parse_words(&vec![fa.clone(), fb.clone()]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_102 Err(e.into()),
                };
                let brief = match parse_words(&vec![Str::lit("-q"), fa.clone(), fb.clone()]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_102 Err(e.into()),
                };
                assert_eq!(
                    match compare_files(&normal, &pair) {
                        Ok(v) => v,
                        Err(e) => break 'defer_102 Err(e.into()),
                    },
                    1
                );
                assert!(cap_eq("1a2\n> extra\n"));
                assert_eq!(
                    match compare_files(&brief, &pair) {
                        Ok(v) => v,
                        Err(e) => break 'defer_102 Err(e.into()),
                    },
                    1
                );
                assert!(cap_eq(&rt::text(&[
                    &"Files ",
                    &fmt_shell(fa.as_bytes()),
                    &" and ",
                    &fmt_shell(fb.as_bytes()),
                    &" differ\n"
                ])));
                // Also verify growth on the left descriptor refreshes after inspect.
                match append_bytes(&fa, b"extra\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_102 Err(e.into()),
                };
                let pair_left = Pair {
                    a: inspect(rt::OsPath::from_str(&fa), false),
                    b: inspect(rt::OsPath::from_str(&fb), false),
                    child: false,
                };
                assert!(pair_left.a.len == 11 && pair_left.b.len == 11);
                match append_bytes(&fa, b"more\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_102 Err(e.into()),
                };
                assert_eq!(
                    match compare_files(&normal, &pair_left) {
                        Ok(v) => v,
                        Err(e) => break 'defer_102 Err(e.into()),
                    },
                    1
                );
                assert!(cap_eq("3d2\n< more\n"));
                assert_eq!(
                    match compare_files(&brief, &pair_left) {
                        Ok(v) => v,
                        Err(e) => break 'defer_102 Err(e.into()),
                    },
                    1
                );
                assert!(cap_eq(&rt::text(&[
                    &"Files ",
                    &fmt_shell(fa.as_bytes()),
                    &" and ",
                    &fmt_shell(fb.as_bytes()),
                    &" differ\n"
                ])));
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&root);
            end_102__
        }
    });
}

pub struct FailWriteFs {
    kind: IoKind,
}
impl FailWriteFs {
    pub fn provide(kind: IoKind) -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self { kind });
        rt::sys::FS.provide(layer)
    }
}
impl rt::sys::Fs for FailWriteFs {
    fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
        rt::sys::fs::read(path)
    }
    /// Appends the whole file at `path` to `into`, so a caller reading many files reuses one
    /// buffer. A failure leaves the bytes and length of `into` as they were; its capacity may
    /// have grown.
    fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
        rt::sys::fs::read_into(path, into)
    }
    fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
        rt::sys::fs::read_text(path)
    }
    /// Replaces `path` with `bytes`. Under [[std.sys.SystemFs]], delegates to
    /// [[std.os.save_atomic]]: writes a sibling temporary file, flushes file data to stable
    /// storage (`fsync` or its platform equivalent), atomically renames it over `path`, and syncs
    /// the parent directory. On POSIX, replacing an existing regular file preserves its `0777`
    /// mode bits; creating a new file uses mode `0600` masked by `umask`.
    ///
    /// [[std.sys.Fs.write_atomic]] also uses a sibling temporary file and atomic rename, but omits
    /// `fsync`, so use it for fast atomic replacement when power-loss durability is not required.
    /// [[std.sys.Fs.open]] (or [[std.sys.Fs.open_mode_os]]) with [[std.sys.Fs.write_all]] streams
    /// directly without temporary files or `fsync`. Use [[std.sys.Fs.write_durable]] for explicit
    /// [[std.os.SyncMode]] control.
    fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
        rt::sys::fs::write(path, bytes)
    }
    /// What `dir` holds, without `.`, `..` or names that aren't UTF-8. [[std.sys.SystemFs]] sorts it
    /// by name.
    fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
        rt::sys::fs::list(dir)
    }
    /// Lists `dir` as [[std.sys.Fs.list]] does, plus the raw bytes of any entry name that is not
    /// valid UTF-8 (`invalid`). UTF-8-only virtual layers inherit empty `invalid` via `list`.
    fn list_lossless(&self, dir: &str) -> Result<DirListing, IoError> {
        rt::sys::fs::list_lossless(dir)
    }
    /// Metadata for `path` itself, the entry a symbolic link is rather than its target (`lstat`):
    /// a link answers `kind = FileKind.Symlink`, so a caller tells the two apart. [[std.sys.Fs.lstat]]
    /// spells the same guarantee for code where the `lstat` answer is the point.
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        rt::sys::fs::stat(path)
    }
    /// The metadata of the file open as `fd` (`fstat`), in the shape `stat` answers for a path.
    /// A caller can compare its file_id with the path's without closing the descriptor.
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        rt::sys::fs::stat_fd(fd)
    }
    /// Initial byte reservation hint (at most `READ_BACKED_PREALLOC_CAP`) for
    /// [[std.sys.Fs.read_regular_bounded_fd]] on regular files larger than `READ_PREALLOC_CAP`.
    /// Defaults to `READ_PREALLOC_CAP` (and `priv` keeps it out of the public surface and implicit
    /// `..` forwarding); [[std.sys.SystemFs]] answers the block-backed `fstat` hint.
    fn read_prealloc_fd(&self, _fd: Fd) -> u64 {
        rt::sys::fs::read_prealloc_fd(_fd)
    }
    fn remove(&self, path: &str) -> Result<(), IoError> {
        rt::sys::fs::remove(path)
    }
    fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        rt::sys::fs::rename(from, to)
    }
    /// Creates `path` atomically with permission bits `mode` (masked by umask; e.g. `0o700` = `448`
    /// for private scratch directories). In-memory/simulated layers ignore POSIX mode bits.
    fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
        rt::sys::fs::create_dir_mode(path, mode)
    }
    fn read_link(&self, path: &str) -> Result<Str, IoError> {
        rt::sys::fs::read_link(path)
    }
    /// Resolves `path` against the working directory, expanding symbolic links and folding `.`
    /// and `..`. Missing trailing components stay folded after their resolved prefix; an empty
    /// path or a missing component before `..` fails `NotFound`, a non-directory parent
    /// (including before `..`) fails `NotDir`, and a symlink cycle fails `ELOOP`. If the path
    /// or a link in its final component ends in a separator or a `.` component, resolving
    /// an existing non-directory fails `NotDir`.
    fn resolve(&self, path: &str) -> Result<Str, IoError> {
        rt::sys::fs::resolve(path)
    }
    /// Whether anything stands at `path` (`lstat`, so a dangling symlink counts). A missing
    /// entry, or a parent that is no directory, answers `false`; any other failure fails.
    fn exists(&self, path: &str) -> Result<bool, IoError> {
        rt::sys::fs::exists(path)
    }
    /// Makes the directory `path` and every missing one above it, like `mkdir -p`. A directory
    /// or symlink already standing at a step is fine; anything else in the way fails `Exists`.
    fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
        rt::sys::fs::make_dir_all(path)
    }
    /// Removes the file, link or whole directory tree at `path`, like `rm -r`, unlinking a
    /// symlink and never following it. A `path` that is already gone is done, not a failure.
    /// When removing an entry inside a directory fails, `IoError.path` names that entry.
    fn remove_tree(&self, path: &str) -> Result<(), IoError> {
        rt::sys::fs::remove_tree(path)
    }
    /// Opens `path` as `how` asks (permission bits `0644` when it creates the file). The
    /// descriptor is close-on-exec, and `close` is the only way to give it back.
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        rt::sys::fs::open(path, how)
    }
    /// Reads once from `fd` onto the end of `into` (`std.bytes.Bytes.read_from_fd`): how many
    /// bytes landed, `0` at end of file.
    fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
        rt::sys::fs::read_some(fd, into)
    }
    fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
        if !bytes.is_empty() {
            rt::sys::fs::write_all(fd, &bytes[..1])?;
        }
        Err(rt::sys::io(self.kind, ""))
    }
    /// Flushes `fd`'s written bytes as `how` asks (`std.os.sync_as`).
    fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
        rt::sys::fs::sync(fd, how)
    }
    /// Takes the advisory lock `how` names on `fd`, or releases it (`Unlock`). A whole-file lock
    /// request replaces the previous whole-file mode for the same open file description; repeating
    /// a held mode does not stack another lock. Conversion between shared and exclusive need not be
    /// atomic: on Linux and Windows the previous lock may be released before the new mode is
    /// acquired, and if acquiring the new mode then fails, the previous lock is not restored. All
    /// byte-range modes (`Range*`, including `RangeTestExclusive` and `RangeUnlock`) require
    /// `len > 0` and `start + len <= std.sys.MAX_FILE_LEN`; `len == 0` or a range past
    /// `std.sys.MAX_FILE_LEN` fails with `IoKind.Invalid` (`EINVAL`). On Windows, byte-range modes
    /// overlapping the reserved sentinel byte `0x7FFF_FFFF_0000_0000` also fail with
    /// `IoKind.Invalid` (`EINVAL`). To test a whole-file lock without waiting, open the file again
    /// and lock that descriptor with `.ExclusiveNonBlocking`: `IoKind.WouldBlock` means someone
    /// holds it.
    fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
        rt::sys::fs::lock(fd, how)
    }
    /// The size in bytes of the file open as `fd` (`fstat`).
    fn size(&self, fd: Fd) -> Result<u64, IoError> {
        rt::sys::fs::size(fd)
    }
    /// Appends up to `len` bytes of the file open as `fd`, from file offset `at`, to `into`
    /// (`pread`, so the descriptor's own offset is neither read nor moved): how many landed,
    /// fewer than `len` only at end of file. A failure leaves `into` as it was.
    fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
        rt::sys::fs::read_at(fd, at, len, into)
    }
    /// Writes all of `bytes` to the file open as `fd` starting at file offset `at` (`pwrite`, so
    /// the descriptor's own offset is neither read nor moved), returning `bytes.len` once all bytes
    /// have landed. Rejects `at > MAX_FILE_LEN`, `at + bytes.len > MAX_FILE_LEN`, `OpenHow.Append`
    /// (`Invalid` / `EINVAL`), and read-only descriptors (`io_of(EBADF)`).
    fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
        rt::sys::fs::write_at(fd, at, bytes)
    }
    /// Cuts or extends the file open as `fd` to exactly `len` bytes (`ftruncate`); an
    /// extension reads back as zeros.
    fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
        rt::sys::fs::truncate(fd, len)
    }
    /// Returns `(pid, nonce)` to seed exclusive sibling temp filenames beside `leaf` in
    /// [[std.sys.Fs.write_atomic]]: real `(getpid, temp_nonce)` on host filesystems and
    /// deterministic `(0, 0)` on virtual or simulated filesystems.
    fn temp_seed(&self, leaf: &str) -> (i32, u64) {
        rt::sys::fs::temp_seed(leaf)
    }
    /// Copies the regular file at `from` to `to` under `opts`, answering the bytes copied.
    /// Never follows symlinks at either end, rejects self-copy/hardlinks, and publishes atomically.
    fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
        rt::sys::fs::copy_file_with(from, to, opts)
    }
    /// Opaque [[std.sys.NativeFileFd]] witness carrying a non-owning borrow of `fd` when it names
    /// a real OS descriptor handled by [[std.sys.SystemFs]] (`Some`), or `None` for virtual,
    /// in-memory or simulated layers whose descriptors are not kernel file descriptors.
    fn native_fd(&self, fd: Fd) -> Option<NativeFileFd> {
        rt::sys::fs::native_fd(fd)
    }
    /// Whether the caller may create, write, rename and remove entries directly beneath
    /// this directory and its pinned subdirectories using native descriptor-relative calls.
    /// A reopened directory must match the still-open `dir` by file identity. Forwarding
    /// [[std.sys.Fs.native_fd]] alone leaves these mutations under layer control.
    fn allow_native_child_mutations(&self, _dir: Fd) -> bool {
        rt::sys::fs::allow_native_child_mutations(_dir)
    }
    /// Sealed token gating the file-watcher helpers (`std.sys.pal_watch_*`), which call the system
    /// directly with paths and descriptor numbers of the caller's choosing. Defaults to `None` (and
    /// `priv` prevents external calls and implicit `..` forwarding), so a layer that narrows
    /// `std.sys.Fs` turns them off; only [[std.sys.SystemFs]] returns `Some`.
    fn native_watch_token(&self) -> Option<NativeWatchToken> {
        rt::sys::fs::native_watch_token()
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        rt::sys::fs::close(fd)
    }
    /// Opens lossless `OsPath` `path` as `how` asks with explicit POSIX permission bits `mode`
    /// when creating a new file (ignored on virtual/in-memory layers).
    fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
        rt::sys::fs::open_mode_os(path, how, mode)
    }
    /// Appends the whole file at lossless `OsPath` `path` to `into`.
    fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
        rt::sys::fs::read_into_os(path, into)
    }
    /// Durably writes `bytes` to lossless `OsPath` `path` (`save_atomic`).
    fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
        rt::sys::fs::write_os(path, bytes)
    }
    /// Metadata for lossless `OsPath` `path` itself without following a final symbolic link (`lstat`).
    fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        rt::sys::fs::stat_os(path)
    }
    /// Metadata for lossless `OsPath` `path` following symbolic links (`stat`).
    fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        rt::sys::fs::stat_follow_os(path)
    }
    /// Whether anything stands at lossless `OsPath` `path` (`lstat`, so a dangling symlink counts).
    fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
        rt::sys::fs::exists_os(path)
    }
    /// Removes the file, symlink, or empty directory at lossless `OsPath` `path`.
    fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::remove_os(path)
    }
    /// Atomically renames lossless `OsPath` `from` over `to`.
    fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::rename_os(from, to)
    }
    /// Hard-links lossless `OsPath` `from` to `to`, failing `Exists` if `to` already exists.
    fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::link_os(from, to)
    }
    /// Creates a symbolic link at `link` pointing to `target` (`symlinkat(2)` on POSIX). Fails
    /// `ENOSYS` on Windows, WASM, and virtual layers unless overridden (implemented by
    /// [[std.sys.MemFs]] and [[std.sys.SimFs]]).
    fn symlink(&self, _target: &str, link: &str) -> Result<(), IoError> {
        rt::sys::fs::symlink(_target, link)
    }
    /// Creates directory at lossless `OsPath` `path` with permission bits `mode`.
    fn create_dir_mode_os(&self, path: &OsPath, mode: u32) -> Result<(), IoError> {
        rt::sys::fs::create_dir_mode_os(path, mode)
    }
    /// Flushes directory metadata at lossless `OsPath` `dir` (`""` means working directory `"."`).
    fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::sync_dir_os(dir)
    }
    /// Maps regular file at lossless `OsPath` `path` read-only as a linear `std.ReadMap`.
    fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
        rt::sys::fs::mmap_ro_os(path)
    }
    /// Maps the regular file already open as `fd` read-only over that descriptor, without
    /// re-resolving any path (no TOCTOU): `SystemFs` maps it directly with one `fstat`, while
    /// `MemFs`/`SimFs` answer an owned point-in-time snapshot of the open descriptor's bytes.
    fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
        rt::sys::fs::mmap_ro_fd(fd)
    }
    /// Maps the shared-memory regular file already open as `fd` read-only as an aliasing-safe
    /// `std.SharedReadMap`: another process may write the pages concurrently, so reads go only
    /// through bounds-checked atomic loads (`load_u32_le`, `load_u64_le`, `copy_out`).
    fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
        rt::sys::fs::mmap_shm_ro_fd(fd)
    }
    /// Reads once from `fd` onto the end of `into`, appending at most `max_bytes` bytes even when
    /// `into` holds more spare capacity. When `max_bytes == 0`, returns `0` immediately without
    /// reserving capacity or issuing a read (pass `max_bytes > 0` to distinguish a zero cap from
    /// EOF). On [[std.sys.SystemFs]], the single read requests
    /// `min(max_bytes, max(spare, std.sys.READ_SPARE), std.os.IO_MAX)` bytes (never reserving an
    /// unbounded `max_bytes` upfront and never consuming more than `max_bytes` from a non-seekable
    /// stream), reusing existing spare capacity without allocating when it already covers the
    /// request, retrying `EINTR`, and leaving `into`'s length and existing bytes unchanged on EOF
    /// or error (capacity may have grown). [[std.sys.SimFs]] and [[std.sys.MemFs]] read at most
    /// `min(max_bytes, std.sys.READ_SPARE)` bytes and advance the descriptor cursor by the exact
    /// count returned. Layers that do not override this op fail `std.os.ENOTSUP` (even when
    /// `max_bytes == 0`) rather than calling [[std.sys.Fs.read_some]] and truncating, which would
    /// discard unread bytes from a non-seekable stream.
    fn read_some_max(&self, _fd: Fd, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
        rt::sys::fs::read_some_max(_fd, _into, _max_bytes)
    }
    /// Atomically exchanges the directory entries at `from` and `to` without following a trailing
    /// symbolic link on either path (`renameat2(RENAME_EXCHANGE)` on Linux,
    /// `renameatx_np(RENAME_SWAP)` on macOS). Both paths must already exist on the same filesystem
    /// and may differ in kind (for example a regular file and a directory, or a file and a
    /// symbolic link). Exchanging an existing path with itself is a no-op; a missing path leaves
    /// the other untouched and fails `NotFound`. Never simulates exchange with a non-atomic
    /// multi-step rename: [[std.sys.SystemFs]] fails `std.os.ENOTSUP` on Windows, `std.os.ENOSYS`
    /// on WASM, and propagates unsupported-filesystem errors unchanged. Layers that do not
    /// override this op fail `std.os.ENOTSUP`.
    fn exchange(&self, _from: &str, _to: &str) -> Result<(), IoError> {
        rt::sys::fs::exchange(_from, _to)
    }
    /// Sets access and modification timestamps on `path`, following a trailing symbolic link
    /// (`utimensat(AT_FDCWD, path, times, 0)` on POSIX; `SetFileInformationByHandle(FileBasicInfo)`
    /// on Windows). Because [[std.sys.Stat]] exposes only `modified`, [[std.sys.MemFs]] and
    /// [[std.sys.SimFs]] accept `atime` and store only `mtime`. Both virtual layers use a
    /// deterministic counter updated only by `set_times*`, not wall-clock writes or truncates.
    /// Fails `ENOSYS` on WASM and on layers that do not override this op.
    fn set_times(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
        rt::sys::fs::set_times(path, _atime, _mtime)
    }
    /// Sets access and modification timestamps on `path` without following a trailing symbolic link
    /// (`utimensat(AT_FDCWD, path, times, AT_SYMLINK_NOFOLLOW)` on POSIX; `FILE_FLAG_OPEN_REPARSE_POINT`
    /// on Windows), so dangling symbolic links succeed. Fails `ENOSYS` on WASM and on layers that
    /// do not override this op.
    fn set_times_nofollow(
        &self,
        path: &str,
        _atime: FileTime,
        _mtime: FileTime,
    ) -> Result<(), IoError> {
        rt::sys::fs::set_times_nofollow(path, _atime, _mtime)
    }
    /// Sets access and modification timestamps on open descriptor `fd` (`futimens(2)` on POSIX;
    /// `SetFileInformationByHandle(FileBasicInfo)` with a `ReOpenFile` fallback on Windows). Works
    /// on read-only and directory descriptors on POSIX, Windows, [[std.sys.MemFs]], and
    /// [[std.sys.SimFs]]. Fails `ENOSYS` on WASM and on layers that do not override this op.
    fn set_times_fd(&self, _fd: Fd, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
        rt::sys::fs::set_times_fd(_fd, _atime, _mtime)
    }
}

pub struct FailCloseFs {
    kind: IoKind,
}
impl FailCloseFs {
    pub fn provide(kind: IoKind) -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self { kind });
        rt::sys::FS.provide(layer)
    }
}
impl rt::sys::Fs for FailCloseFs {
    fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
        rt::sys::fs::read(path)
    }
    fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
        rt::sys::fs::read_into(path, into)
    }
    fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
        rt::sys::fs::read_text(path)
    }
    fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
        rt::sys::fs::write(path, bytes)
    }
    fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
        rt::sys::fs::list(dir)
    }
    fn list_lossless(&self, dir: &str) -> Result<DirListing, IoError> {
        rt::sys::fs::list_lossless(dir)
    }
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        rt::sys::fs::stat(path)
    }
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        rt::sys::fs::stat_fd(fd)
    }
    fn read_prealloc_fd(&self, _fd: Fd) -> u64 {
        rt::sys::fs::read_prealloc_fd(_fd)
    }
    fn remove(&self, path: &str) -> Result<(), IoError> {
        rt::sys::fs::remove(path)
    }
    fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        rt::sys::fs::rename(from, to)
    }
    fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
        rt::sys::fs::create_dir_mode(path, mode)
    }
    fn read_link(&self, path: &str) -> Result<Str, IoError> {
        rt::sys::fs::read_link(path)
    }
    fn resolve(&self, path: &str) -> Result<Str, IoError> {
        rt::sys::fs::resolve(path)
    }
    fn exists(&self, path: &str) -> Result<bool, IoError> {
        rt::sys::fs::exists(path)
    }
    fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
        rt::sys::fs::make_dir_all(path)
    }
    fn remove_tree(&self, path: &str) -> Result<(), IoError> {
        rt::sys::fs::remove_tree(path)
    }
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        rt::sys::fs::open(path, how)
    }
    fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
        rt::sys::fs::read_some(fd, into)
    }
    /// Writes all of `bytes` to `fd`.
    fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::fs::write_all(fd, bytes)
    }
    fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
        rt::sys::fs::sync(fd, how)
    }
    fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
        rt::sys::fs::lock(fd, how)
    }
    fn size(&self, fd: Fd) -> Result<u64, IoError> {
        rt::sys::fs::size(fd)
    }
    fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
        rt::sys::fs::read_at(fd, at, len, into)
    }
    fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
        rt::sys::fs::write_at(fd, at, bytes)
    }
    fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
        rt::sys::fs::truncate(fd, len)
    }
    fn temp_seed(&self, leaf: &str) -> (i32, u64) {
        rt::sys::fs::temp_seed(leaf)
    }
    fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
        rt::sys::fs::copy_file_with(from, to, opts)
    }
    fn native_fd(&self, fd: Fd) -> Option<NativeFileFd> {
        rt::sys::fs::native_fd(fd)
    }
    fn allow_native_child_mutations(&self, _dir: Fd) -> bool {
        rt::sys::fs::allow_native_child_mutations(_dir)
    }
    fn native_watch_token(&self) -> Option<NativeWatchToken> {
        rt::sys::fs::native_watch_token()
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        rt::sys::fs::close_quiet(fd);
        Err(rt::sys::io(self.kind, ""))
    }
    fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
        rt::sys::fs::open_mode_os(path, how, mode)
    }
    fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
        rt::sys::fs::read_into_os(path, into)
    }
    fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
        rt::sys::fs::write_os(path, bytes)
    }
    fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        rt::sys::fs::stat_os(path)
    }
    fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        rt::sys::fs::stat_follow_os(path)
    }
    fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
        rt::sys::fs::exists_os(path)
    }
    fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::remove_os(path)
    }
    fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::rename_os(from, to)
    }
    fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::link_os(from, to)
    }
    fn symlink(&self, _target: &str, link: &str) -> Result<(), IoError> {
        rt::sys::fs::symlink(_target, link)
    }
    fn create_dir_mode_os(&self, path: &OsPath, mode: u32) -> Result<(), IoError> {
        rt::sys::fs::create_dir_mode_os(path, mode)
    }
    fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::sync_dir_os(dir)
    }
    fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
        rt::sys::fs::mmap_ro_os(path)
    }
    fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
        rt::sys::fs::mmap_ro_fd(fd)
    }
    fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
        rt::sys::fs::mmap_shm_ro_fd(fd)
    }
    fn read_some_max(&self, _fd: Fd, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
        rt::sys::fs::read_some_max(_fd, _into, _max_bytes)
    }
    fn exchange(&self, _from: &str, _to: &str) -> Result<(), IoError> {
        rt::sys::fs::exchange(_from, _to)
    }
    fn set_times(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
        rt::sys::fs::set_times(path, _atime, _mtime)
    }
    fn set_times_nofollow(
        &self,
        path: &str,
        _atime: FileTime,
        _mtime: FileTime,
    ) -> Result<(), IoError> {
        rt::sys::fs::set_times_nofollow(path, _atime, _mtime)
    }
    fn set_times_fd(&self, _fd: Fd, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
        rt::sys::fs::set_times_fd(_fd, _atime, _mtime)
    }
}

pub struct RedirectStdioFs {
    alias: Str,
    dest: Str,
}
impl RedirectStdioFs {
    pub fn provide(alias: Str, dest: Str) -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self { alias, dest });
        rt::sys::FS.provide(layer)
    }
}
impl rt::sys::Fs for RedirectStdioFs {
    fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
        rt::sys::fs::read(path)
    }
    fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
        rt::sys::fs::read_into(path, into)
    }
    fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
        rt::sys::fs::read_text(path)
    }
    fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
        rt::sys::fs::write(path, bytes)
    }
    fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
        rt::sys::fs::list(dir)
    }
    fn list_lossless(&self, dir: &str) -> Result<DirListing, IoError> {
        rt::sys::fs::list_lossless(dir)
    }
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        rt::sys::fs::stat(path)
    }
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        rt::sys::fs::stat_fd(fd)
    }
    fn read_prealloc_fd(&self, _fd: Fd) -> u64 {
        rt::sys::fs::read_prealloc_fd(_fd)
    }
    fn remove(&self, path: &str) -> Result<(), IoError> {
        rt::sys::fs::remove(path)
    }
    fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        rt::sys::fs::rename(from, to)
    }
    fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
        rt::sys::fs::create_dir_mode(path, mode)
    }
    fn read_link(&self, path: &str) -> Result<Str, IoError> {
        rt::sys::fs::read_link(path)
    }
    fn resolve(&self, path: &str) -> Result<Str, IoError> {
        rt::sys::fs::resolve(path)
    }
    fn exists(&self, path: &str) -> Result<bool, IoError> {
        rt::sys::fs::exists(path)
    }
    fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
        rt::sys::fs::make_dir_all(path)
    }
    fn remove_tree(&self, path: &str) -> Result<(), IoError> {
        rt::sys::fs::remove_tree(path)
    }
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        rt::sys::fs::open(path, how)
    }
    fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
        rt::sys::fs::read_some(fd, into)
    }
    fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::fs::write_all(fd, bytes)
    }
    fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
        rt::sys::fs::sync(fd, how)
    }
    fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
        rt::sys::fs::lock(fd, how)
    }
    fn size(&self, fd: Fd) -> Result<u64, IoError> {
        rt::sys::fs::size(fd)
    }
    fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
        rt::sys::fs::read_at(fd, at, len, into)
    }
    fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
        rt::sys::fs::write_at(fd, at, bytes)
    }
    fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
        rt::sys::fs::truncate(fd, len)
    }
    fn temp_seed(&self, leaf: &str) -> (i32, u64) {
        rt::sys::fs::temp_seed(leaf)
    }
    fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
        rt::sys::fs::copy_file_with(from, to, opts)
    }
    fn native_fd(&self, fd: Fd) -> Option<NativeFileFd> {
        rt::sys::fs::native_fd(fd)
    }
    fn allow_native_child_mutations(&self, _dir: Fd) -> bool {
        rt::sys::fs::allow_native_child_mutations(_dir)
    }
    fn native_watch_token(&self) -> Option<NativeWatchToken> {
        rt::sys::fs::native_watch_token()
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        rt::sys::fs::close(fd)
    }
    fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
        if matches!(how, OpenHow::CreateNew) {
            return Err(rt::sys::io_of(libc::EACCES, ""));
        }
        if matches!(how, OpenHow::WriteOnly) && path.eq_bytes(self.alias.as_bytes()) {
            return rt::sys::fs::open_mode_os(&rt::OsPath::from_str(&self.dest), how, mode);
        }
        rt::sys::fs::open_mode_os(path, how, mode)
    }
    fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
        rt::sys::fs::read_into_os(path, into)
    }
    fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
        rt::sys::fs::write_os(path, bytes)
    }
    fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        rt::sys::fs::stat_os(path)
    }
    fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        if path.eq_bytes(self.alias.as_bytes()) {
            return rt::sys::fs::stat_follow_os(&rt::OsPath::from_str(&self.dest));
        }
        rt::sys::fs::stat_follow_os(path)
    }
    fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
        rt::sys::fs::exists_os(path)
    }
    fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::remove_os(path)
    }
    fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::rename_os(from, to)
    }
    fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::link_os(from, to)
    }
    fn symlink(&self, _target: &str, link: &str) -> Result<(), IoError> {
        rt::sys::fs::symlink(_target, link)
    }
    fn create_dir_mode_os(&self, path: &OsPath, mode: u32) -> Result<(), IoError> {
        rt::sys::fs::create_dir_mode_os(path, mode)
    }
    fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::sync_dir_os(dir)
    }
    fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
        rt::sys::fs::mmap_ro_os(path)
    }
    fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
        rt::sys::fs::mmap_ro_fd(fd)
    }
    fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
        rt::sys::fs::mmap_shm_ro_fd(fd)
    }
    fn read_some_max(&self, _fd: Fd, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
        rt::sys::fs::read_some_max(_fd, _into, _max_bytes)
    }
    fn exchange(&self, _from: &str, _to: &str) -> Result<(), IoError> {
        rt::sys::fs::exchange(_from, _to)
    }
    fn set_times(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
        rt::sys::fs::set_times(path, _atime, _mtime)
    }
    fn set_times_nofollow(
        &self,
        path: &str,
        _atime: FileTime,
        _mtime: FileTime,
    ) -> Result<(), IoError> {
        rt::sys::fs::set_times_nofollow(path, _atime, _mtime)
    }
    fn set_times_fd(&self, _fd: Fd, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
        rt::sys::fs::set_times_fd(_fd, _atime, _mtime)
    }
}

#[test]
fn apply_o_stages_atomically_preserves_mode_and_propagates_fs_close_errors() {
    rt::testing::check(|| {
        {
            let _layer_119 = rt::sys::SystemFs::provide();
            let _layer_120 = rt::sys::SystemEnv::provide();
            let _layer_121 = rt::sys::stdio::Capture::provide();
            let _layer_122 = rt::sys::clock::Live::provide();

            let root = fresh_dir("apply_atomic")?;
            let end_107__ = 'defer_107: {
                let target = rt::text(&[&root, &"/base.txt"]);
                let patch = rt::text(&[&root, &"/change.patch"]);
                match rt::sys::write_text(&target, "a\nb\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_107 Err(e.into()),
                };
                match rt::sys::write_text(&patch, "--- a\n+++ b\n@@ -1,2 +1,2 @@\n a\n-b\n+B\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_107 Err(e.into()),
                };
                let enospc = IoKind::Other(libc::ENOSPC);
                let eio = IoKind::Other(libc::EIO);
                // Partial write failure leaves the in-place target intact and removes the staging file.
                let w_rc = {
                    let _layer_108 = FailWriteFs::provide(enospc);

                    exec_words(&vec![
                        Str::lit("--apply"),
                        Str::lit("-o"),
                        target.clone(),
                        patch.clone(),
                        target.clone(),
                    ])
                };
                assert_eq!(w_rc, 2);
                assert!(
                    &match rt::sys::fs::read(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_107 Err(e.into()),
                    } == b"a\nb\n"
                );
                assert_eq!(
                    (match rt::sys::fs::list(&root) {
                        Ok(v) => v,
                        Err(e) => break 'defer_107 Err(e.into()),
                    })
                    .len() as u64,
                    2
                );
                // Close failure on the staging file fails before rename and leaves no leftover temp file.
                let c_rc = {
                    let _layer_109 = FailCloseFs::provide(eio);

                    exec_words(&vec![
                        Str::lit("--apply"),
                        Str::lit("-o"),
                        target.clone(),
                        patch.clone(),
                        target.clone(),
                    ])
                };
                assert_eq!(c_rc, 2);
                assert!(
                    &match rt::sys::fs::read(&target) {
                        Ok(v) => v,
                        Err(e) => break 'defer_107 Err(e.into()),
                    } == b"a\nb\n"
                );
                assert_eq!(
                    (match rt::sys::fs::list(&root) {
                        Ok(v) => v,
                        Err(e) => break 'defer_107 Err(e.into()),
                    })
                    .len() as u64,
                    2
                );
                // Directory destination fails cleanly without leaving a staging file.
                let sub = rt::text(&[&root, &"/sub"]);
                match rt::sys::fs::make_dir_all(&sub) {
                    Ok(v) => v,
                    Err(e) => break 'defer_107 Err(e.into()),
                };
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--apply"),
                        Str::lit("-o"),
                        sub.clone(),
                        patch.clone(),
                        target.clone()
                    ]),
                    2
                );
                assert_eq!(
                    (match rt::sys::fs::list(&root) {
                        Ok(v) => v,
                        Err(e) => break 'defer_107 Err(e.into()),
                    })
                    .len() as u64,
                    3
                );
                // New output file uses 0666 masked by umask (matching a freshly opened 0666 file).
                let out_new = rt::text(&[&root, &"/new.txt"]);
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("--apply"),
                        Str::lit("-o"),
                        out_new.clone(),
                        patch.clone(),
                        target.clone()
                    ]),
                    0
                );
                assert!(
                    &match rt::sys::fs::read(&out_new) {
                        Ok(v) => v,
                        Err(e) => break 'defer_107 Err(e.into()),
                    } == b"a\nB\n"
                );
                {
                    let probe = rt::text(&[&root, &"/umask_probe"]);
                    let pfd = match rt::os::open(
                        &probe,
                        rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
                        438,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_107 Err(e.into()),
                    };
                    rt::os::close_quiet(pfd);
                    let want_new_mode = (match rt::sys::fs::stat_os(&rt::OsPath::from_str(&probe)) {
                        Ok(v) => v,
                        Err(e) => break 'defer_107 Err(e.into()),
                    })
                    .mode & 511;
                    let got_new_mode = (match rt::sys::fs::stat_os(&rt::OsPath::from_str(&out_new))
                    {
                        Ok(v) => v,
                        Err(e) => break 'defer_107 Err(e.into()),
                    })
                    .mode
                        & 511;
                    assert_eq!(got_new_mode, want_new_mode);
                    // Existing regular-file 0777 mode bits (executable and private) survive in-place apply.
                    for &mode in [489u32, 384u32].iter() {
                        let mf = rt::text(&[&root, &"/mode_", &mode, &".txt"]);
                        match rt::sys::write_text(&mf, "a\nb\n") {
                            Ok(v) => v,
                            Err(e) => break 'defer_107 Err(e.into()),
                        };
                        let mfd = match rt::os::open(&mf, rt::os::O_RDONLY, 0) {
                            Ok(v) => v,
                            Err(e) => break 'defer_107 Err(e.into()),
                        };
                        let chmod_res = rt::os::fchmod(mfd.raw, mode);
                        rt::os::close_quiet(mfd);
                        let _ = match chmod_res {
                            Ok(v) => v,
                            Err(e) => break 'defer_107 Err(e.into()),
                        };
                        assert_eq!(
                            exec_words(&vec![
                                Str::lit("--apply"),
                                Str::lit("-o"),
                                mf.clone(),
                                patch.clone(),
                                mf.clone()
                            ]),
                            0
                        );
                        assert!(
                            &match rt::sys::fs::read(&mf) {
                                Ok(v) => v,
                                Err(e) => break 'defer_107 Err(e.into()),
                            } == b"a\nB\n"
                        );
                        let got = (match rt::sys::fs::stat_os(&rt::OsPath::from_str(&mf)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_107 Err(e.into()),
                        })
                        .mode
                            & 511;
                        assert_eq!(got as u32, mode);
                    }
                    // Special files (/dev/null) and descriptor paths (/dev/fd/N) write directly and check close.
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("--apply"),
                            Str::lit("-o"),
                            Str::lit("/dev/null"),
                            patch.clone(),
                            target.clone()
                        ]),
                        0
                    );
                    let dev_rc = {
                        let _layer_111 = FailCloseFs::provide(eio);

                        exec_words(&vec![
                            Str::lit("--apply"),
                            Str::lit("-o"),
                            Str::lit("/dev/null"),
                            patch.clone(),
                            target.clone(),
                        ])
                    };
                    assert_eq!(dev_rc, 2);
                    // Symlinks: to .Other writes through, to .Dir fails, dangling is replaced without creating target.
                    let null_lk = rt::text(&[&root, &"/null_lk"]);
                    let dir_lk = rt::text(&[&root, &"/dir_lk"]);
                    let dang_lk = rt::text(&[&root, &"/dang_lk"]);
                    let dang_dst = rt::text(&[&root, &"/dang_dst"]);
                    match rt::os::symlink("/dev/null", &null_lk) {
                        Ok(v) => v,
                        Err(e) => break 'defer_107 Err(e.into()),
                    };
                    match rt::os::symlink(&sub, &dir_lk) {
                        Ok(v) => v,
                        Err(e) => break 'defer_107 Err(e.into()),
                    };
                    match rt::os::symlink(&dang_dst, &dang_lk) {
                        Ok(v) => v,
                        Err(e) => break 'defer_107 Err(e.into()),
                    };
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("--apply"),
                            Str::lit("-o"),
                            null_lk.clone(),
                            patch.clone(),
                            target.clone()
                        ]),
                        0
                    );
                    assert!(matches!(
                        (match rt::sys::fs::stat_os(&rt::OsPath::from_str(&null_lk)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_107 Err(e.into()),
                        })
                        .kind,
                        FileKind::Symlink
                    ));
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("--apply"),
                            Str::lit("-o"),
                            dir_lk,
                            patch.clone(),
                            target.clone()
                        ]),
                        2
                    );
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("--apply"),
                            Str::lit("-o"),
                            dang_lk.clone(),
                            patch.clone(),
                            target.clone()
                        ]),
                        0
                    );
                    assert!(matches!(
                        (match rt::sys::fs::stat_os(&rt::OsPath::from_str(&dang_lk)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_107 Err(e.into()),
                        })
                        .kind,
                        FileKind::File
                    ));
                    assert!(
                        !(match rt::sys::fs::exists_os(&rt::OsPath::from_str(&dang_dst)) {
                            Ok(v) => v,
                            Err(e) => break 'defer_107 Err(e.into()),
                        })
                    );
                    assert!(
                        &match rt::sys::fs::read(&dang_lk) {
                            Ok(v) => v,
                            Err(e) => break 'defer_107 Err(e.into()),
                        } == b"a\nB\n"
                    );
                    // Canonical and non-canonical descriptor paths write directly; Linux truncates longer files.
                    let fd_out = rt::text(&[&root, &"/fd_out.txt"]);
                    let wfd = match rt::os::open(
                        &fd_out,
                        rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
                        420,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_107 Err(e.into()),
                    };
                    let end_112__ = 'defer_112: {
                        let wn = wfd.raw;
                        let mut spellings: Vec<Str> = vec![
                            rt::text(&[&"/dev/fd/", &wn]),
                            rt::text(&[&"/dev/./fd/", &wn]),
                            rt::text(&[&"//dev/fd/", &wn]),
                        ];
                        if cfg!(target_os = "linux") {
                            spellings.push(rt::text(&[
                                &"/proc/",
                                &rt::os::current_pid(),
                                &"/fd/",
                                &wn,
                            ]));
                        }
                        for sp in spellings.iter() {
                            if cfg!(target_os = "linux") {
                                let _ = match wfd.lseek(0, rt::os::SEEK_SET) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_112 Err(e.into()),
                                };
                                match rt::os::write_all(wfd, b"0123456789") {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_112 Err(e.into()),
                                };
                            } else {
                                match rt::sys::fs::truncate(wfd, 0) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_112 Err(e.into()),
                                };
                                let _ = match wfd.lseek(0, rt::os::SEEK_SET) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_112 Err(e.into()),
                                };
                            }
                            assert_eq!(
                                exec_words(&vec![
                                    Str::lit("--apply"),
                                    Str::lit("-o"),
                                    rt::owned(&sp),
                                    patch.clone(),
                                    target.clone()
                                ]),
                                0
                            );
                            assert!(
                                &match rt::sys::fs::read(&fd_out) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_112 Err(e.into()),
                                } == b"a\nB\n"
                            );
                        }
                        // Subpaths through a directory descriptor and `..` escapes still stage atomically.
                        if cfg!(target_os = "linux") {
                            let dfd = match rt::DirFd::open_dir(&root) {
                                Ok(v) => v,
                                Err(e) => break 'defer_112 Err(e.into()),
                            };
                            let mut dfd_scope = Scoped::new(dfd, rt::DirFd::close_quiet);
                            let dfd = &mut *dfd_scope;
                            let dn = dfd.borrow_dir().raw_fd();
                            let via_new = rt::text(&[&"/dev/fd/", &dn, &"/via_new.txt"]);
                            assert_eq!(
                                exec_words(&vec![
                                    Str::lit("--apply"),
                                    Str::lit("-o"),
                                    via_new,
                                    patch.clone(),
                                    target.clone()
                                ]),
                                0
                            );
                            assert!(
                                &match rt::sys::fs::read(&rt::text(&[&root, &"/via_new.txt"])) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_112 Err(e.into()),
                                } == b"a\nB\n"
                            );
                            let via_long_real = rt::text(&[&root, &"/via_long.txt"]);
                            let via_long = rt::text(&[&"/proc/self/fd/", &dn, &"/via_long.txt"]);
                            match rt::sys::write_text(&via_long_real, "0123456789") {
                                Ok(v) => v,
                                Err(e) => break 'defer_112 Err(e.into()),
                            };
                            let fail_rc = {
                                let _layer_114 = FailWriteFs::provide(enospc);

                                exec_words(&vec![
                                    Str::lit("--apply"),
                                    Str::lit("-o"),
                                    via_long.clone(),
                                    patch.clone(),
                                    target.clone(),
                                ])
                            };
                            assert_eq!(fail_rc, 2);
                            assert!(
                                &match rt::sys::fs::read(&via_long_real) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_112 Err(e.into()),
                                } == b"0123456789"
                            );
                            assert_eq!(
                                exec_words(&vec![
                                    Str::lit("--apply"),
                                    Str::lit("-o"),
                                    via_long,
                                    patch.clone(),
                                    target.clone()
                                ]),
                                0
                            );
                            assert!(
                                &match rt::sys::fs::read(&via_long_real) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_112 Err(e.into()),
                                } == b"a\nB\n"
                            );
                            let via_up =
                                rt::text(&[&"/proc/self/fd/../../..", &root, &"/via_up.txt"]);
                            assert_eq!(
                                exec_words(&vec![
                                    Str::lit("--apply"),
                                    Str::lit("-o"),
                                    via_up,
                                    patch.clone(),
                                    target.clone()
                                ]),
                                0
                            );
                            assert!(
                                &match rt::sys::fs::read(&rt::text(&[&root, &"/via_up.txt"])) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_112 Err(e.into()),
                                } == b"a\nB\n"
                            );
                            // /dev/std* symlinks live on /dev (not procfs); keep them direct without touching /dev.
                            for &sp in [
                                "/dev/stdin",
                                "/dev/stdout",
                                "/dev/stderr",
                                "/dev/./stdout",
                                "//dev/stdout",
                            ]
                            .iter()
                            {
                                assert!(is_linux_stdio_link(
                                    match rt::sys::fs::stat_os(&rt::OsPath::from_str(sp)) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_112 Err(e.into()),
                                    }
                                ));
                            }
                            assert!(!is_linux_stdio_link(
                                match rt::sys::fs::stat_os(&rt::OsPath::from_str(&null_lk)) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_112 Err(e.into()),
                                }
                            ));
                            for &sp in ["/dev/stdout", "/dev/./stdout", "//dev/stdout"].iter() {
                                match rt::sys::write_text(&via_long_real, "0123456789") {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_112 Err(e.into()),
                                };
                                let rc = {
                                    let _layer_117 = RedirectStdioFs::provide(
                                        rt::owned(&sp),
                                        via_long_real.clone(),
                                    );

                                    exec_words(&vec![
                                        Str::lit("--apply"),
                                        Str::lit("-o"),
                                        rt::owned(&sp),
                                        patch.clone(),
                                        target.clone(),
                                    ])
                                };
                                assert_eq!(rc, 0);
                                assert!(
                                    &match rt::sys::fs::read(&via_long_real) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_112 Err(e.into()),
                                    } == b"a\nB\n"
                                );
                            }
                            // An ordinary symlink to a regular file still attempts AtomicFile (.CreateNew -> EACCES).
                            let ord_rc = {
                                let _layer_118 = RedirectStdioFs::provide(
                                    null_lk.clone(),
                                    via_long_real.clone(),
                                );

                                exec_words(&vec![
                                    Str::lit("--apply"),
                                    Str::lit("-o"),
                                    null_lk.clone(),
                                    patch.clone(),
                                    target.clone(),
                                ])
                            };
                            assert_eq!(ord_rc, 2);
                        };
                        Ok(())
                    };
                    rt::os::close_quiet(wfd);
                    end_112__
                }
            };
            let _ = rt::sys::fs::remove_tree(&root);
            end_107__
        }
    });
}

#[test]
fn probe_regular_and_compare_open_files_honor_seek_cur_shared_ofds_and_pipe_aliases() {
    rt::testing::check(|| {
        {
            let _layer_129 = rt::sys::SystemFs::provide();
            let _layer_130 = rt::sys::SystemEnv::provide();
            let _layer_131 = rt::sys::stdio::Capture::provide();
            let _layer_132 = rt::sys::clock::Live::provide();

            let root = fresh_dir("seek_cur")?;
            let end_123__ = 'defer_123: {
                let full = rt::text(&[&root, &"/full.txt"]);
                let tail = rt::text(&[&root, &"/tail.txt"]);
                match rt::sys::write_text(&full, "HEAD\ntail\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_123 Err(e.into()),
                };
                match rt::sys::write_text(&tail, "tail\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_123 Err(e.into()),
                };
                let pair = Pair {
                    a: inspect(rt::OsPath::from_str(&full), false),
                    b: inspect(rt::OsPath::from_str(&tail), false),
                    child: false,
                };
                let normal = match parse_words(&vec![full.clone(), tail.clone()]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_123 Err(e.into()),
                };
                let brief = match parse_words(&vec![Str::lit("-q"), full.clone(), tail.clone()]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_123 Err(e.into()),
                };
                let stat_o =
                    match parse_words(&vec![Str::lit("--stat"), full.clone(), full.clone()]) {
                        Ok(v) => v,
                        Err(e) => break 'defer_123 Err(e.into()),
                    };
                let side_o = match parse_words(&vec![Str::lit("-y"), full.clone(), full.clone()]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_123 Err(e.into()),
                };
                let side_q = match parse_words(&vec![
                    Str::lit("-y"),
                    Str::lit("-q"),
                    full.clone(),
                    full.clone(),
                ]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_123 Err(e.into()),
                };
                let fd_a = match open_arg_read(&pair.a.path) {
                    Ok(v) => v,
                    Err(e) => break 'defer_123 Err(e.into()),
                };
                let end_124__ = 'defer_124: {
                    let fd_b = match open_arg_read(&pair.b.path) {
                        Ok(v) => v,
                        Err(e) => break 'defer_124 Err(e.into()),
                    };
                    let end_125__ = 'defer_125: {
                        assert!(probe_regular(fd_a, pair.a.id.device).scan_len == Some(10));
                        let _ = match fd_a.lseek(5, rt::os::SEEK_SET) {
                            Ok(v) => v,
                            Err(e) => break 'defer_125 Err(e.into()),
                        };
                        assert!(matches!(
                            probe_regular(fd_a, pair.a.id.device).scan_len,
                            None
                        ));
                        assert_eq!(
                            match fd_a.lseek(0, rt::os::SEEK_CUR) {
                                Ok(v) => v,
                                Err(e) => break 'defer_125 Err(e.into()),
                            },
                            5
                        );
                        // Non-zero cursor compares only the remaining tail and advances to EOF (normal and -q).
                        assert_eq!(
                            match compare_open_files(&normal, &pair, fd_a, fd_b) {
                                Ok(v) => v,
                                Err(e) => break 'defer_125 Err(e.into()),
                            },
                            0
                        );
                        assert!(cap_eq(""));
                        assert_eq!(
                            match fd_a.lseek(0, rt::os::SEEK_CUR) {
                                Ok(v) => v,
                                Err(e) => break 'defer_125 Err(e.into()),
                            },
                            10
                        );
                        let _ = match fd_a.lseek(5, rt::os::SEEK_SET) {
                            Ok(v) => v,
                            Err(e) => break 'defer_125 Err(e.into()),
                        };
                        let _ = match fd_b.lseek(0, rt::os::SEEK_SET) {
                            Ok(v) => v,
                            Err(e) => break 'defer_125 Err(e.into()),
                        };
                        assert_eq!(
                            match compare_open_files(&brief, &pair, fd_a, fd_b) {
                                Ok(v) => v,
                                Err(e) => break 'defer_125 Err(e.into()),
                            },
                            0
                        );
                        assert!(cap_eq(""));
                        assert_eq!(
                            match fd_a.lseek(0, rt::os::SEEK_CUR) {
                                Ok(v) => v,
                                Err(e) => break 'defer_125 Err(e.into()),
                            },
                            10
                        );
                        // Cursor already at EOF compares as empty rather than rewinding to byte 0.
                        let _ = match fd_b.lseek(0, rt::os::SEEK_SET) {
                            Ok(v) => v,
                            Err(e) => break 'defer_125 Err(e.into()),
                        };
                        assert_eq!(
                            match compare_open_files(&normal, &pair, fd_a, fd_b) {
                                Ok(v) => v,
                                Err(e) => break 'defer_125 Err(e.into()),
                            },
                            1
                        );
                        assert!(cap_eq("0a1\n> tail\n"));
                        // Same OFD on both sides at equal SEEK_CUR: short-circuits or reads once for --stat/-y.
                        let same_pair = Pair {
                            a: inspect(rt::OsPath::from_str(&full), false),
                            b: inspect(rt::OsPath::from_str(&full), false),
                            child: false,
                        };
                        let _ = match fd_a.lseek(5, rt::os::SEEK_SET) {
                            Ok(v) => v,
                            Err(e) => break 'defer_125 Err(e.into()),
                        };
                        assert_eq!(
                            match compare_open_files(&normal, &same_pair, fd_a, fd_a) {
                                Ok(v) => v,
                                Err(e) => break 'defer_125 Err(e.into()),
                            },
                            0
                        );
                        assert_eq!(
                            match compare_open_files(&brief, &same_pair, fd_a, fd_a) {
                                Ok(v) => v,
                                Err(e) => break 'defer_125 Err(e.into()),
                            },
                            0
                        );
                        assert!(
                            cap_eq("")
                                && (match fd_a.lseek(0, rt::os::SEEK_CUR) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_125 Err(e.into()),
                                }) == 5
                        );
                        for mode_o in [stat_o, side_o, side_q].iter() {
                            let _ = match fd_a.lseek(5, rt::os::SEEK_SET) {
                                Ok(v) => v,
                                Err(e) => break 'defer_125 Err(e.into()),
                            };
                            assert_eq!(
                                match compare_open_files(mode_o, &same_pair, fd_a, fd_a) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_125 Err(e.into()),
                                },
                                0
                            );
                            assert_eq!(
                                match fd_a.lseek(0, rt::os::SEEK_CUR) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_125 Err(e.into()),
                                },
                                10
                            );
                            let _ = take_cap();
                        }
                        {
                            // A stat-vs-fstat device mismatch (macOS devfs /dev/fd/N) streams from offset 0 to EOF.
                            let other_dev = if pair.a.id.device == 1 { 2u64 } else { 1 };
                            let fd_full = match open_arg_read(&pair.a.path) {
                                Ok(v) => v,
                                Err(e) => break 'defer_125 Err(e.into()),
                            };
                            let _fd_full_guard = Scoped::new(fd_full, rt::os::close_quiet);
                            let _ = match fd_a.lseek(0, rt::os::SEEK_SET) {
                                Ok(v) => v,
                                Err(e) => break 'defer_125 Err(e.into()),
                            };
                            assert!(matches!(probe_regular(fd_a, other_dev).scan_len, None));
                            let dev_pair = Pair {
                                a: File {
                                    path: rt::OsPath::from_str(&full),
                                    source: Source::Disk,
                                    id: Identity {
                                        device: other_dev,
                                        inode: pair.a.id.inode,
                                    },
                                    len: 10,
                                    kind: FileKind::File,
                                    modified: Timestamp { ns: 0 },
                                    mode: 0,
                                    allocated: false,
                                },
                                b: inspect(rt::OsPath::from_str(&full), false),
                                child: false,
                            };
                            assert_eq!(
                                match compare_open_files(&normal, &dev_pair, fd_a, fd_full) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_125 Err(e.into()),
                                },
                                0
                            );
                            assert_eq!(
                                match fd_a.lseek(0, rt::os::SEEK_CUR) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_125 Err(e.into()),
                                },
                                10
                            );
                            // Distinct aliases for the same pipe keep the pre-open same-inode shortcut without draining.
                            if cfg!(target_os = "linux") || cfg!(target_os = "macos") {
                                let mut pp = PipePair {
                                    read: -1,
                                    write: -1,
                                };
                                let _ = match rt::host::sys::proc_sys::pipe(&mut pp) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_125 Err(e.into()),
                                };
                                let pr = rt::os::from_raw(pp.read);
                                let _pr_guard = Scoped::new(pr, rt::os::close_quiet);
                                {
                                    let pw = rt::os::from_raw(pp.write);
                                    let _pw_guard = Scoped::new(pw, rt::os::close_quiet);
                                    match rt::os::write_all(pw, b"hi\n") {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_125 Err(e.into()),
                                    };
                                }
                                let p1 = rt::text(&[&"/dev/fd/", &pp.read]);
                                let p2 = if cfg!(target_os = "linux") {
                                    rt::text(&[&"/proc/self/fd/", &pp.read])
                                } else {
                                    rt::text(&[&"/dev/./fd/", &pp.read])
                                };
                                assert_eq!(exec_words(&vec![p1.clone(), p2.clone()]), 0);
                                assert_eq!(exec_words(&vec![Str::lit("-q"), p1, p2]), 0);
                                let rem = match read_full_fd(pr, "<pipe>", 0) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_125 Err(e.into()),
                                };
                                assert!(&rem == b"hi\n");
                            }
                        }
                        if cfg!(target_os = "macos") {
                            // macOS /dev/fd/N (and symlinks to it) share the caller's OFD and report devfs st_dev.
                            let pa = rt::text(&[&"/dev/fd/", &fd_a.raw]);
                            let fd_a2 = match open_arg_read(&pair.a.path) {
                                Ok(v) => v,
                                Err(e) => break 'defer_125 Err(e.into()),
                            };
                            let end_127__: rt::Flow<
                                _,
                                _,
                                std::convert::Infallible,
                                std::convert::Infallible,
                            > = 'defer_127: {
                                rt::Flow::Value({
                                    let pa2 = rt::text(&[&"/dev/fd/", &fd_a2.raw]);
                                    let sym_a = rt::text(&[&root, &"/sym_a"]);
                                    let sym_a2 = rt::text(&[&root, &"/sym_a2"]);
                                    match rt::os::symlink(&pa, &sym_a) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_127 rt::Flow::Return(Err(e.into())),
                                    };
                                    match rt::os::symlink(&pa2, &sym_a2) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_127 rt::Flow::Return(Err(e.into())),
                                    };
                                    let _ = match fd_a.lseek(0, rt::os::SEEK_SET) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_127 rt::Flow::Return(Err(e.into())),
                                    };
                                    assert!(matches!(
                                        probe_regular(
                                            fd_a,
                                            inspect(rt::OsPath::from_str(&sym_a), false).id.device
                                        )
                                        .scan_len,
                                        None
                                    ));
                                    assert_eq!(exec_words(&vec![sym_a.clone(), full.clone()]), 0);
                                    assert_eq!(
                                        match fd_a.lseek(0, rt::os::SEEK_CUR) {
                                            Ok(v) => v,
                                            Err(e) =>
                                                break 'defer_127 rt::Flow::Return(Err(e.into())),
                                        },
                                        10
                                    );
                                    for p in [pa.clone(), sym_a.clone()].iter() {
                                        let _ = match fd_a.lseek(5, rt::os::SEEK_SET) {
                                            Ok(v) => v,
                                            Err(e) => {
                                                break 'defer_127 rt::Flow::Return(Err(e.into()));
                                            }
                                        };
                                        assert_eq!(
                                            exec_words(&vec![rt::owned(&p), tail.clone()]),
                                            0
                                        );
                                        assert_eq!(
                                            match fd_a.lseek(0, rt::os::SEEK_CUR) {
                                                Ok(v) => v,
                                                Err(e) =>
                                                    break 'defer_127 rt::Flow::Return(
                                                        Err(e.into())
                                                    ),
                                            },
                                            10
                                        );
                                        let _ = match fd_a.lseek(5, rt::os::SEEK_SET) {
                                            Ok(v) => v,
                                            Err(e) => {
                                                break 'defer_127 rt::Flow::Return(Err(e.into()));
                                            }
                                        };
                                        assert_eq!(
                                            exec_words(&vec![
                                                Str::lit("-q"),
                                                rt::owned(&p),
                                                tail.clone()
                                            ]),
                                            0
                                        );
                                        assert_eq!(
                                            match fd_a.lseek(0, rt::os::SEEK_CUR) {
                                                Ok(v) => v,
                                                Err(e) =>
                                                    break 'defer_127 rt::Flow::Return(
                                                        Err(e.into())
                                                    ),
                                            },
                                            10
                                        );
                                    }
                                    // Same OFD via distinct alias or --stat/-y returns 0; distinct offsets return 1.
                                    let _ = match fd_a.lseek(0, rt::os::SEEK_SET) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_127 rt::Flow::Return(Err(e.into())),
                                    };
                                    assert_eq!(exec_words(&vec![pa.clone(), sym_a.clone()]), 0);
                                    assert_eq!(
                                        exec_words(&vec![
                                            Str::lit("--stat"),
                                            pa.clone(),
                                            pa.clone()
                                        ]),
                                        0
                                    );
                                    let _ = match fd_a.lseek(0, rt::os::SEEK_SET) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_127 rt::Flow::Return(Err(e.into())),
                                    };
                                    assert_eq!(
                                        exec_words(&vec![
                                            Str::lit("-y"),
                                            pa.clone(),
                                            sym_a.clone()
                                        ]),
                                        0
                                    );
                                    let _ = match fd_a.lseek(0, rt::os::SEEK_SET) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_127 rt::Flow::Return(Err(e.into())),
                                    };
                                    assert_eq!(
                                        exec_words(&vec![
                                            Str::lit("-y"),
                                            Str::lit("-q"),
                                            pa.clone(),
                                            pa.clone()
                                        ]),
                                        0
                                    );
                                    let _ = match fd_a.lseek(5, rt::os::SEEK_SET) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_127 rt::Flow::Return(Err(e.into())),
                                    };
                                    assert_eq!(exec_words(&vec![sym_a, sym_a2]), 1);
                                    let _ = take_cap();
                                })
                            };
                            rt::os::close_quiet(fd_a2);
                            match end_127__ {
                                rt::Flow::Value(()) => {}
                                rt::Flow::Return(v) => break 'defer_125 v,
                            }
                        };
                        Ok(())
                    };
                    rt::os::close_quiet(fd_b);
                    end_125__
                };
                rt::os::close_quiet(fd_a);
                end_124__
            };
            let _ = rt::sys::fs::remove_tree(&root);
            end_123__
        }
    });
}

pub(crate) fn assert_ws_pair(a: &[u8], b: &[u8]) {
    let spaces: [heme_diff_lib::Space; 3] = [
        heme_diff_lib::Space::All,
        heme_diff_lib::Space::Change,
        heme_diff_lib::Space::Trailing,
    ];
    for &sp in spaces.iter() {
        let o0 = heme_diff_lib::Options {
            space: sp,
            ignore_case: false,
            ignore_blank: false,
            algorithm: heme_diff_lib::Algorithm::Standard,
        };
        let o1 = heme_diff_lib::Options {
            space: sp,
            ignore_case: true,
            ignore_blank: false,
            algorithm: heme_diff_lib::Algorithm::Standard,
        };
        assert!(same_lines_ws(a, b, sp) == heme_diff_lib::same_lines(a, b, o0));
        assert!(same_lines_ws_ic(a, b, sp) == heme_diff_lib::same_lines(a, b, o1));
    }
}

#[test]
fn fast_scan_whitespace_crlf_and_column_helpers_match_exact_semantics() {
    rt::testing::check(|| {
        let pad = "abcdefghijklmnopqrstuvwxyz0123456789";
        let ws_cases: [(Str, Str); 10] = [
            (Str::new(), Str::new()),
            (Str::new(), Str::lit("\n")),
            (Str::lit("foo"), Str::lit("foo\n")),
            (Str::lit("foo\n"), Str::lit("foo\n\n")),
            (Str::lit("foo  \n"), Str::lit("foo\n")),
            (Str::lit("a  b\tc\r\n"), Str::lit("a\tb c\n")),
            (Str::lit("  lead\n"), Str::lit("lead\n")),
            (Str::lit("foo\n  "), Str::lit("foo\n")),
            (
                rt::text(&[&pad, &"  tok\n", &pad, &"\tEND   \n"]),
                rt::text(&[&pad, &" tok\n", &pad, &" end\n"]),
            ),
            (rt::text(&[&pad, &"a  "]), rt::text(&[&pad, &"a   \n"])),
        ];
        for (x, y) in ws_cases.iter() {
            assert_ws_pair(x.as_bytes(), y.as_bytes());
            assert_ws_pair(y.as_bytes(), x.as_bytes());
        }
        assert!(same_without_crlf(
            rt::text(&[&pad, &"\r\n", &pad, &"\n"]).as_bytes(),
            rt::text(&[&pad, &"\n", &pad, &"\r\n"]).as_bytes()
        ));
        assert!(
            !same_without_crlf(
                rt::text(&[&pad, &"\r\r\n"]).as_bytes(),
                rt::text(&[&pad, &"\r\n"]).as_bytes()
            ) && !same_without_crlf(b"a\r", b"a")
        );
        let mut big = Bytes::new();
        for _ in 0u64..300 {
            rt::push_bytes(&mut big, rt::text(&[&pad, &"\n"]).as_bytes());
        }
        let (ok, nl) = eq_and_count_nl(&big, &big);
        assert!(ok && nl == 300);
        let mut mut_big = rt::clone_vec(&big);
        let ms = &mut mut_big[..];
        ms[170] = b'Z';
        let (ok2, _) = eq_and_count_nl(&big, &mut_big);
        assert!(!ok2);
        let mut no_tab = Bytes::new();
        let layout = Columns {
            width: 10,
            mark: 12,
            right: 16,
            expand: false,
            color: false,
        };
        let _ = write_spare(&mut no_tab, 64, |sw: &mut SpareWriter| {
            pad_spare(sw, 3, layout.right, true)
        });
        assert!(&no_tab == b"\t\t");
        assert!(
            all_printable(pad.as_bytes())
                && !all_printable(rt::text(&[&pad, &"\t"]).as_bytes())
                && !all_printable(rt::text(&[&pad, &"\x7f"]).as_bytes())
        );
        assert!(!all_printable(b"short\x00"));
        Ok(())
    });
}

#[test]
fn q_s_and_binary_notices_shell_quote_filenames_with_spaces_or_metacharacters() {
    rt::testing::check(|| {
        {
            let _layer_138 = rt::sys::SystemFs::provide();
            let _layer_139 = rt::sys::SystemEnv::provide();
            let _layer_140 = rt::sys::stdio::Capture::provide();
            let _layer_141 = rt::sys::clock::Live::provide();

            let root = fresh_dir("quote_brief")?;
            let end_136__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_136: {
                rt::Flow::Value({
                    let a = rt::text(&[&root, &"/a"]);
                    let c = rt::text(&[&root, &"/c"]);
                    let a_and_b = rt::text(&[&root, &"/a and b"]);
                    let b_and_c = rt::text(&[&root, &"/b and c"]);
                    let ab = rt::text(&[&root, &"/a b"]);
                    let cd = rt::text(&[&root, &"/c d"]);
                    let apos = rt::text(&[&root, &"/it's"]);
                    let meta = rt::text(&[&root, &"/it's=x"]);
                    let bin_a = rt::text(&[&root, &"/bin a"]);
                    let bin_b = rt::text(&[&root, &"/bin b"]);
                    for p in [
                        a.clone(),
                        a_and_b.clone(),
                        ab.clone(),
                        cd.clone(),
                        apos.clone(),
                        meta.clone(),
                    ]
                    .iter()
                    {
                        match rt::sys::write_text(p, "one\n") {
                            Ok(v) => v,
                            Err(e) => break 'defer_136 rt::Flow::Return(Err(e.into())),
                        };
                    }
                    match rt::sys::write_text(&c, "two\n") {
                        Ok(v) => v,
                        Err(e) => break 'defer_136 rt::Flow::Return(Err(e.into())),
                    };
                    match rt::sys::write_text(&b_and_c, "two\n") {
                        Ok(v) => v,
                        Err(e) => break 'defer_136 rt::Flow::Return(Err(e.into())),
                    };
                    match rt::sys::fs::write(&bin_a, &vec![0, 1]) {
                        Ok(v) => v,
                        Err(e) => break 'defer_136 rt::Flow::Return(Err(e.into())),
                    };
                    match rt::sys::fs::write(&bin_b, &vec![0, 2]) {
                        Ok(v) => v,
                        Err(e) => break 'defer_136 rt::Flow::Return(Err(e.into())),
                    };
                    let (qa, qc) = (fmt_shell(a.as_bytes()), fmt_shell(c.as_bytes()));
                    assert_eq!(exec_words(&vec![Str::lit("-q"), a.clone(), c.clone()]), 1);
                    assert!(cap_eq(&rt::text(&[
                        &"Files ",
                        &qa,
                        &" and ",
                        &qc,
                        &" differ\n"
                    ])));
                    assert_eq!(
                        exec_words(&vec![Str::lit("-q"), a_and_b.clone(), c.clone()]),
                        1
                    );
                    assert!(cap_eq(&rt::text(&[
                        &"Files ",
                        &fmt_shell(a_and_b.as_bytes()),
                        &" and ",
                        &qc,
                        &" differ\n"
                    ])));
                    assert_eq!(
                        exec_words(&vec![Str::lit("-q"), a.clone(), b_and_c.clone()]),
                        1
                    );
                    assert!(cap_eq(&rt::text(&[
                        &"Files ",
                        &qa,
                        &" and ",
                        &fmt_shell(b_and_c.as_bytes()),
                        &" differ\n"
                    ])));
                    assert_eq!(exec_words(&vec![Str::lit("-s"), ab.clone(), cd.clone()]), 0);
                    assert!(cap_eq(&rt::text(&[
                        &"Files ",
                        &fmt_shell(ab.as_bytes()),
                        &" and ",
                        &fmt_shell(cd.as_bytes()),
                        &" are identical\n"
                    ])));
                    assert_eq!(exec_words(&vec![bin_a.clone(), bin_b.clone()]), 1);
                    assert!(cap_eq(&rt::text(&[
                        &"Binary files ",
                        &fmt_shell(bin_a.as_bytes()),
                        &" and ",
                        &fmt_shell(bin_b.as_bytes()),
                        &" differ\n"
                    ])));
                    assert_eq!(
                        exec_words(&vec![Str::lit("-q"), apos.clone(), c.clone()]),
                        1
                    );
                    assert!(cap_eq(&rt::text(&[
                        &"Files ",
                        &fmt_shell(apos.as_bytes()),
                        &" and ",
                        &qc,
                        &" differ\n"
                    ])));
                    assert_eq!(
                        exec_words(&vec![Str::lit("-q"), meta.clone(), c.clone()]),
                        1
                    );
                    assert!(cap_eq(&rt::text(&[
                        &"Files ",
                        &fmt_shell(meta.as_bytes()),
                        &" and ",
                        &qc,
                        &" differ\n"
                    ])));
                    // Explicit -L labels stay verbatim, matching GNU diff 3.12.
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("-q"),
                            Str::lit("-L"),
                            Str::lit("my label"),
                            Str::lit("-L"),
                            Str::lit("other"),
                            a.clone(),
                            c.clone()
                        ]),
                        1
                    );
                    assert!(cap_eq("Files my label and other differ\n"));
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("-s"),
                            Str::lit("-L"),
                            Str::lit("my label"),
                            Str::lit("-L"),
                            Str::lit("other label"),
                            ab,
                            cd
                        ]),
                        0
                    );
                    assert!(cap_eq("Files my label and other label are identical\n"));
                })
            };
            let _ = rt::sys::fs::remove_tree(&root);
            match end_136__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        // Native Windows backslashes are path separators, not shell escapes; POSIX keeps quoting them.
        let win = PathFlavor::Windows;
        let px = PathFlavor::Posix;
        assert_eq!(&*fmt_shell_in(b"C:\\dir\\a.txt", win), "C:\\dir\\a.txt");
        assert_eq!(&*fmt_shell_in(b"dir\\a.txt", win), "dir\\a.txt");
        assert_eq!(&*fmt_shell_in(b"dir\\a.txt", px), "'dir\\a.txt'");
        assert_eq!(&*fmt_shell_in(b"dir\\a b.txt", win), "'dir\\a b.txt'");
        assert_eq!(&*fmt_shell_in(b"dir\\it's", win), "\"dir\\it's\"");
        assert_eq!(&*fmt_shell_in(b"dir\\it's", px), "'dir\\it'\\''s'");
        assert_eq!(&*fmt_shell_in(b"dir\\'a", win), "\"dir\\'a\"");
        assert_eq!(&*fmt_shell_in(b"dir\\\"a", win), "'dir\\\"a'");
        assert_eq!(&*fmt_shell_in(b"dir\\it's$x", win), "'dir\\it'\\''s$x'");
        // Trailing and doubled backslashes (including UNC prefixes) fall back to single quotes when
        // paired with an apostrophe, while plain Windows paths without apostrophes stay unquoted.
        assert_eq!(
            &*fmt_shell_in(b"\\\\server\\share\\it's", win),
            "'\\\\server\\share\\it'\\''s'"
        );
        assert_eq!(&*fmt_shell_in(b"dir\\\\it's", win), "'dir\\\\it'\\''s'");
        assert_eq!(&*fmt_shell_in(b"dir\\it's\\", win), "'dir\\it'\\''s\\'");
        assert_eq!(
            &*fmt_shell_in(b"\\\\server\\share\\a.txt", win),
            "\\\\server\\share\\a.txt"
        );
        assert_eq!(&*fmt_shell_in(b"dir\\a\\", win), "dir\\a\\");
        // Fixed-string POSIX assertions keep quoting verified independently of TMPDIR/TEMP.
        assert_eq!(&*fmt_shell_in(b"a", px), "a");
        assert_eq!(&*fmt_shell_in(b"a and b", px), "'a and b'");
        assert_eq!(&*fmt_shell_in(b"it's", px), "\"it's\"");
        assert_eq!(&*fmt_shell_in(b"it's=x", px), "'it'\\''s=x'");
        assert_eq!(&*fmt_shell_in(b"~a/it's", px), "'~a/it'\\''s'");
        assert_eq!(&*fmt_shell_in(b"a#b/it's", px), "'a#b/it'\\''s'");
        Ok(())
    });
}

pub(crate) fn fmt_shell(path: &[u8]) -> Str {
    fmt_shell_in(path, rt::path::host_flavor())
}

pub(crate) fn fmt_shell_in(path: &[u8], flavor: PathFlavor) -> Str {
    let mut buf = Bytes::new();
    push_shell_quoted(&mut buf, path, flavor);
    bytes_to_str(&buf).unwrap_or_default()
}
