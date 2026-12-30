//! `apps/bhash/bhash_tests.blood`.
use crate::*;

pub(crate) fn to_str_lossless(b: &Bytes) -> Str {
    match bytes_to_str(b) {
        Ok(v) => v,
        Err(Malformed { .. }) => Str::lit("<non-utf8>"),
    }
}

pub(crate) fn file_src(p: &str) -> Source {
    Source::File(bytes_from_slice(p.as_bytes()))
}

pub(crate) fn source_is_file(src: &Source, want: &str) -> bool {
    match src {
        Source::Stdin => false,
        Source::File(path) => path == want.as_bytes(),
    }
}

pub(crate) fn parse_words(words: &Vec<Str>) -> Result<Options, Fault> {
    let mut raw: Vec<Bytes> = Vec::with_capacity(words.len());
    for w in words.iter() {
        raw.push(bytes_from_slice(w.as_bytes()));
    }
    parse_raw_words(&raw)
}

pub fn exec_words_at(base: &DirFd, words: &Vec<Str>) -> u8 {
    let mut raw: Vec<Bytes> = Vec::with_capacity(words.len());
    for w in words.iter() {
        raw.push(bytes_from_slice(w.as_bytes()));
    }
    exec_raw_words_at(base, &raw)
}

pub(crate) fn exec_words(words: &Vec<Str>) -> u8 {
    let mut raw: Vec<Bytes> = Vec::with_capacity(words.len());
    for w in words.iter() {
        raw.push(bytes_from_slice(w.as_bytes()));
    }
    exec_raw_words(&raw)
}

pub(crate) fn escape_name(name: &str) -> Str {
    let mut out: Bytes = Bytes::with_capacity(name.len());
    push_escaped_bytes(&mut out, name.as_bytes());
    to_str_lossless(&out)
}

pub(crate) fn unescape_name(name: &str) -> Option<Str> {
    match unescape_bytes(name.as_bytes()) {
        None => None,
        Some(raw) => Some(to_str_lossless(&raw)),
    }
}

pub(crate) fn verdict_line(path: &str, status: &str) -> Str {
    let mut out: Bytes = Bytes::with_capacity(path.len() + status.len() + 4);
    format_verdict_into(&mut out, path.as_bytes(), status);
    to_str_lossless(&out)
}

pub fn digest_bytes(alg: Alg, d: &[u8]) -> [u8; 32] {
    digest_slice(alg, d)
}

pub fn hex_digest(alg: Alg, d: &[u8]) -> Str {
    rt::enc::hex_32(digest_bytes(alg, d))
}

pub fn sha_hex(s: &str) -> Str {
    let d: Vec<u8> = s.as_bytes().to_vec();
    hex_digest(Alg::Sha256, &d)
}

pub fn b3_hex(s: &str) -> Str {
    let d: Vec<u8> = s.as_bytes().to_vec();
    hex_digest(Alg::Blake3, &d)
}

/// `n` bytes of the official BLAKE3 test input: `i % 251`.
pub fn pattern(n: u64) -> Vec<u8> {
    let mut v: Vec<u8> = Vec::new();
    for i in 0..n {
        v.push((i % 251) as u8);
    }
    v
}

/// The digest of `d` fed in `size`-byte pieces, the way `digest_source` feeds a file.
pub fn chunked(alg: Alg, d: &[u8], size: u64) -> [u8; 32] {
    match alg {
        Alg::Blake3 => {
            let mut h: Blake3 = rt::Blake3::new();
            let mut at: u64 = 0;
            loop {
                if at == d.len() as u64 {
                    break;
                }
                let end: u64 = if d.len() as u64 - at < size {
                    d.len() as u64
                } else {
                    at + size
                };
                h.update(&d[at as usize..end as usize]);
                at = end;
            }
            h.finish()
        }
        Alg::Sha256 => {
            let mut h: Sha256 = rt::Sha256::new();
            let mut at: u64 = 0;
            loop {
                if at == d.len() as u64 {
                    break;
                }
                let end: u64 = if d.len() as u64 - at < size {
                    d.len() as u64
                } else {
                    at + size
                };
                h.update(&d[at as usize..end as usize]);
                at = end;
            }
            h.finish()
        }
    }
}

#[test]
fn sha256_matches_the_nist_vectors_including_a_two_block_padding_edge() {
    rt::testing::check(|| {
        assert_eq!(
            &*sha_hex(""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            &*sha_hex("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            &*sha_hex("abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        Ok(())
    });
}

#[test]
fn blake3_matches_the_official_vectors_one_shot_and_multi_chunk() {
    rt::testing::check(|| {
        assert_eq!(
            &*b3_hex(""),
            "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
        );
        assert_eq!(
            &*b3_hex("abc"),
            "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85"
        );
        let input: Vec<u8> = pattern(1024);
        assert_eq!(
            &*hex_digest(Alg::Blake3, &input),
            "42214739f095a406f3fc83deb889744ac00df831c10daa55189b5d121c855af7"
        );
        Ok(())
    });
}

#[test]
fn streaming_equals_one_shot_across_block_and_chunk_boundaries() {
    rt::testing::check(|| {
        let input: Vec<u8> = pattern(200000);
        let one: Str = rt::enc::hex_32(digest_bytes(Alg::Blake3, &input));
        let sha: Str = rt::enc::hex_32(digest_bytes(Alg::Sha256, &input));
        for &size in [1u64, 63, 64, 65, 1023, 1024, 1025, 7777, 65536, 262144].iter() {
            assert_eq!(&*rt::enc::hex_32(chunked(Alg::Blake3, &input, size)), &*one);
            assert_eq!(&*rt::enc::hex_32(chunked(Alg::Sha256, &input, size)), &*sha);
        }
        Ok(())
    });
}

#[test]
fn parse_line_bytes_accepts_gnu_bsd_uppercase_hex_and_leading_whitespace() {
    rt::testing::check(|| {
        let line: Str =
            Str::lit("BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD  abc");
        if let Some(rec) = parse_line_bytes(line.as_bytes()) {
            assert_eq!(
                &*rt::enc::hex_32(rec.want),
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
            );
            assert_eq!(&*to_str_lossless(&rec.path), "abc");
        } else {
            assert!(false);
        }
        if let Some(rec) = parse_line_bytes(
            b" \tba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  spaced star",
        ) {
            assert_eq!(&*to_str_lossless(&rec.path), "spaced star");
        } else {
            assert!(false);
        }
        if let Some(rec) = parse_line_bytes(
            b"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad *binary",
        ) {
            assert_eq!(&*to_str_lossless(&rec.path), "binary");
            Ok(())
        } else {
            assert!(false);
            Ok(())
        }
    });
}

#[test]
fn parse_line_bytes_rejects_short_non_hex_badly_separated_and_empty_path_lines() {
    rt::testing::check(|| {
        assert!(matches!(parse_line_bytes(b""), None));
        assert!(matches!(
            parse_line_bytes(
                b"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015a  abc"
            ),
            None
        ));
        assert!(matches!(
            parse_line_bytes(
                b"zz7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  abc"
            ),
            None
        ));
        assert!(matches!(
            parse_line_bytes(
                b"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad abc"
            ),
            None
        ));
        assert!(matches!(
            parse_line_bytes(b"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  "),
            None
        ));
        Ok(())
    });
}

#[test]
fn a_parsed_digest_matches_only_its_own_record() {
    rt::testing::check(|| {
        let input: Vec<u8> = "abc".as_bytes().to_vec();
        let d: [u8; 32] = digest_bytes(Alg::Sha256, &input);
        assert!(digests_equal(d, d));
        assert!(!digests_equal([0u8; 32], d));
        Ok(())
    });
}

/// The 64 hex digits of SHA-256("abc"), so a record test needs no hashing.
pub(crate) const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

pub(crate) const EMPTY_SHA: &str =
    "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

/// The path a record names, or `<none>` when the line is not a record.
pub fn path_of(line: &str) -> Str {
    match parse_line_bytes(line.as_bytes()) {
        Some(rec) => to_str_lossless(&rec.path),
        None => Str::lit("<none>"),
    }
}

/// `1` when the record's tag names BLAKE3, `2` when it names SHA-256, `0` for a plain record.
pub fn tag_alg_of(line: &str) -> u8 {
    match parse_line_bytes(line.as_bytes()) {
        Some(rec) => match rec.alg {
            Some(a) => {
                if matches!(a, Alg::Blake3) {
                    1
                } else {
                    2
                }
            }
            None => 0,
        },
        None => 3,
    }
}

#[test]
fn parse_line_bytes_reads_bhash_s_own_bsd_tag_and_the_algorithm_it_names() {
    rt::testing::check(|| {
        assert_eq!(&*path_of(&rt::text(&[&"BLAKE3 (abc) = ", &ABC])), "abc");
        assert_eq!(
            &*path_of(&rt::text(&[&"SHA256 (dir/a b) = ", &ABC])),
            "dir/a b"
        );
        assert_eq!(tag_alg_of(&rt::text(&[&"BLAKE3 (abc) = ", &ABC])), 1);
        assert_eq!(tag_alg_of(&rt::text(&[&"SHA256 (abc) = ", &ABC])), 2);
        assert_eq!(tag_alg_of(&rt::text(&[&ABC, &"  abc"])), 0);
        assert_eq!(&*path_of(&rt::text(&[&ABC, &"  -"])), "-");
        assert_eq!(&*path_of("BLAKE3 (abc) = deadbeef"), "<none>");
        assert_eq!(&*path_of(&rt::text(&[&"MD5 (abc) = ", &ABC])), "<none>");
        assert_eq!(&*path_of(&rt::text(&[&"BLAKE3 () = ", &ABC])), "<none>");
        Ok(())
    });
}

#[test]
fn an_escaped_name_is_read_back_to_the_bytes_it_names() {
    rt::testing::check(|| {
        let mark: Str = Str::lit("\\");
        assert_eq!(&*path_of(&rt::text(&[&mark, &ABC, &"  a\\\\b"])), "a\\b");
        assert_eq!(&*path_of(&rt::text(&[&mark, &ABC, &"  a\\nb"])), "a\nb");
        assert_eq!(
            &*path_of(&rt::text(&[&mark, &"BLAKE3 (a\\nb) = ", &ABC])),
            "a\nb"
        );
        assert_eq!(&*path_of(&rt::text(&[&mark, &ABC, &"  plain"])), "plain");
        Ok(())
    });
}

#[test]
fn a_name_with_a_backslash_or_a_newline_asks_for_gnu_s_escape_marker() {
    rt::testing::check(|| {
        assert!(!needs_escape_bytes(b"plain"));
        assert!(!needs_escape_bytes(b"a-b_c.d"));
        assert!(needs_escape_bytes(b"a\\b"));
        assert!(needs_escape_bytes(b"a\nb"));
        assert_eq!(&*escape_name("a\\b"), "a\\\\b");
        assert_eq!(&*escape_name("a\nb"), "a\\nb");
        assert!(unescape_name("a\\\\b") == Some(Str::lit("a\\b")));
        assert!(unescape_name("a\\nb") == Some(Str::lit("a\nb")));
        assert!(unescape_name("plain") == Some(Str::lit("plain")));
        assert!(matches!(unescape_name("a\\xb"), None));
        assert!(matches!(unescape_name("trail\\"), None));
        Ok(())
    });
}

#[test]
fn carriage_return_in_a_filename_is_escaped_and_round_trips_through_c_parsing() {
    rt::testing::check(|| {
        assert!(needs_escape_bytes(b"end\r"));
        assert!(needs_escape_bytes(b"mid\rcr"));
        assert!(needs_escape_bytes(b"both\r\n"));
        assert_eq!(&*escape_name("end\r"), "end\\r");
        assert_eq!(&*escape_name("mid\rcr"), "mid\\rcr");
        assert_eq!(&*escape_name("both\r\n"), "both\\r\\n");
        assert!(unescape_name("end\\r") == Some(Str::lit("end\r")));
        assert!(unescape_name("both\\r\\n") == Some(Str::lit("both\r\n")));
        // A literal backslash before 'r' stays escaped through round-trip.
        assert_eq!(&*escape_name("a\\rb"), "a\\\\rb");
        assert!(unescape_name("a\\\\rb") == Some(Str::lit("a\\rb")));
        let mark: Str = Str::lit("\\");
        assert_eq!(&*path_of(&rt::text(&[&mark, &ABC, &"  end\\r"])), "end\r");
        assert_eq!(
            &*path_of(&rt::text(&[&mark, &"SHA256 (end\\r) = ", &ABC])),
            "end\r"
        );
        let list_text: Str = rt::text(&[&mark, &ABC, &"  end\\r\r\n"]);
        let ls: Vec<Str> = rt::text::lines(&list_text);
        assert_eq!(ls.len() as u64, 1);
        assert_eq!(&*path_of(&ls[0]), "end\r");
        Ok(())
    });
}

#[test]
fn verdict_line_escapes_backslash_newline_and_carriage_return_to_block_verdict_injection() {
    rt::testing::check(|| {
        assert_eq!(&*verdict_line("plain", "OK"), "plain: OK\n");
        assert_eq!(
            &*verdict_line("a\\b", "FAILED open or read"),
            "\\a\\\\b: FAILED open or read\n"
        );
        let forged: Str = verdict_line("evil\nfake: OK", "FAILED");
        assert_eq!(&*forged, "\\evil\\nfake: OK: FAILED\n");
        assert_eq!(rt::text::lines(&forged).len() as u64, 1);
        assert_eq!(&*verdict_line("end\r", "OK"), "\\end\\r: OK\n");
        Ok(())
    });
}

pub(crate) fn fresh_dir(tag: &str) -> Result<Str, IoError> {
    let d: TempDir = rt::TempDir::with_prefix(&rt::text(&[&"bhash-", &tag]))?;
    Ok(rt::TempDir::keep(d))
}

pub(crate) fn parse_fault_tag(words: &Vec<Str>) -> u8 {
    match 'try_8: {
        let _ = match parse_words(words) {
            Ok(v) => v,
            Err(e) => break 'try_8 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(Fault::Help) => 1,
        Err(Fault::Version) => 2,
        Err(Fault::Usage) => 3,
        Err(Fault::BrokenPipe) => 4,
        Err(Fault::StdoutIo(..)) => 5,
    }
}

#[test]
fn parse_words_resolves_algorithm_order_flags_vs_help_version_and_bad_input() {
    rt::testing::check(|| {
        let a: Options = parse_words(&vec![
            Str::lit("--sha256"),
            Str::lit("--blake3"),
            Str::lit("-a"),
            Str::lit("sha256"),
            Str::lit("-cq"),
            Str::lit("--tag"),
            Str::lit("--"),
            Str::lit("-f"),
        ])?;
        assert!(
            matches!(a.alg, Alg::Sha256)
                && matches!(a.mode, Mode::Check)
                && a.quiet
                && a.tag
                && a.files.len() == 1
        );
        assert!(source_is_file(&a.files[0], "-f"));
        let b: Options = parse_words(&vec![Str::lit("--algorithm=sha256"), Str::lit("--blake3")])?;
        assert!(matches!(b.alg, Alg::Blake3));
        assert_eq!(
            parse_fault_tag(&vec![Str::lit("-a"), Str::lit("md5"), Str::lit("--blake3")]),
            3
        );
        assert_eq!(parse_fault_tag(&vec![Str::lit("-h")]), 1);
        assert_eq!(parse_fault_tag(&vec![Str::lit("--help")]), 1);
        assert_eq!(parse_fault_tag(&vec![Str::lit("-V")]), 2);
        assert_eq!(parse_fault_tag(&vec![Str::lit("--version")]), 2);
        assert_eq!(
            parse_fault_tag(&vec![Str::lit("-V"), Str::lit("-a"), Str::lit("md5")]),
            2
        );
        assert_eq!(
            parse_fault_tag(&vec![Str::lit("--version"), Str::lit("--bogus")]),
            2
        );
        assert_eq!(
            parse_fault_tag(&vec![Str::lit("-V"), Str::lit("--bogus")]),
            2
        );
        assert_eq!(parse_fault_tag(&vec![Str::lit("-V"), Str::lit("-a")]), 2);
        assert_eq!(parse_fault_tag(&vec![Str::lit("-V"), Str::lit("-h")]), 2);
        assert_eq!(parse_fault_tag(&vec![Str::lit("-h"), Str::lit("-V")]), 1);
        assert_eq!(parse_fault_tag(&vec![Str::lit("-cV")]), 2);
        assert_eq!(parse_fault_tag(&vec![Str::lit("-V"), Str::lit("-V")]), 2);
        assert_eq!(parse_fault_tag(&vec![Str::lit("-a"), Str::lit("-V")]), 3);
        assert_eq!(
            parse_fault_tag(&vec![Str::lit("--bogus"), Str::lit("--version")]),
            3
        );
        let mixed: Options = parse_words(&vec![
            Str::lit("-ca"),
            Str::lit("sha256"),
            Str::lit("-"),
            Str::lit("--"),
            Str::lit("-"),
            Str::lit("-h"),
            Str::lit("-V"),
        ])?;
        assert!(
            matches!(mixed.alg, Alg::Sha256)
                && matches!(mixed.mode, Mode::Check)
                && mixed.files.len() == 4
        );
        assert!(matches!(mixed.files[0], Source::Stdin));
        assert!(source_is_file(&mixed.files[1], "-"));
        assert!(source_is_file(&mixed.files[2], "-h"));
        assert!(source_is_file(&mixed.files[3], "-V"));
        // Non-UTF-8 flag fails with Usage, while non-UTF-8 positional preserves exact bytes.
        let mut bad_flag: Vec<Bytes> = Vec::new();
        bad_flag.push(bytes_from_slice(b"--\xff"));
        assert!(
            (match 'try_9: {
                let _ = match parse_raw_words(&bad_flag) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Fault::Usage) => true,
                Err(Fault::Help | Fault::Version | Fault::BrokenPipe | Fault::StdoutIo(..)) =>
                    false,
            })
        );
        let mut raw_pos: Vec<Bytes> = Vec::new();
        raw_pos.push(bytes_from_slice(b"bad_\xff_\x80.bin"));
        let rp: Options = parse_raw_words(&raw_pos)?;
        assert_eq!(rp.files.len() as u64, 1);
        if let Source::File(path) = &rp.files[0] {
            assert!(path == b"bad_\xff_\x80.bin");
            Ok(())
        } else {
            assert!(false);
            Ok(())
        }
    });
}

#[test]
fn exec_words_handles_missing_directory_exit_2_c_exit_codes_quiet_epipe_and_enospc() {
    rt::testing::check(|| {
        {
            let _layer_13 = rt::sys::SystemFs::provide();
            let _layer_14 = rt::sys::SystemEnv::provide();
            let _layer_15 = rt::sys::stdio::Null::provide();

            let dir: Str = fresh_dir("cli")?;
            let end_10__ = 'defer_10: {
                let ok_file: Str = rt::text(&[&dir, &"/ok.txt"]);
                let sub_dir: Str = rt::text(&[&dir, &"/sub"]);
                let missing: Str = rt::text(&[&dir, &"/nope.txt"]);
                match rt::sys::fs::write(&ok_file, &"abc".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_10 Err(e.into()),
                };
                match rt::sys::fs::make_dir_all(&sub_dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_10 Err(e.into()),
                };
                assert_eq!(exec_words(&vec![Str::lit("-h")]), 0);
                assert_eq!(exec_words(&vec![Str::lit("-V")]), 0);
                assert_eq!(exec_words(&vec![Str::lit("--bogus")]), 2);
                assert_eq!(exec_words(&vec![Str::lit("--sha256"), ok_file.clone()]), 0);
                assert_eq!(exec_words(&vec![Str::lit("-")]), 0);
                assert_eq!(exec_words(&vec![missing.clone()]), 2);
                assert_eq!(exec_words(&vec![sub_dir.clone()]), 2);
                assert_eq!(exec_words(&vec![ok_file.clone(), missing.clone()]), 2);
                // Check mode: 0 all ok, 1 mismatch/missing-target/malformed/empty, 2 missing/dir list.
                // Non-UTF-8 garbage lines are treated as malformed lines (1), matching GNU `sha256sum -c`,
                // so valid checksum records naming raw non-UTF-8 OS files verify cleanly.
                let good_list: Str = rt::text(&[&dir, &"/good.sha"]);
                let bad_digest: Str = rt::text(&[&dir, &"/bad.sha"]);
                let miss_target: Str = rt::text(&[&dir, &"/miss.sha"]);
                let dir_target: Str = rt::text(&[&dir, &"/dirtarget.sha"]);
                let malformed_list: Str = rt::text(&[&dir, &"/malformed.sha"]);
                let empty_list: Str = rt::text(&[&dir, &"/empty.sha"]);
                let non_utf8_garbage: Str = rt::text(&[&dir, &"/badutf8.sha"]);
                match rt::sys::fs::write(
                    &good_list,
                    &rt::text(&[&ABC, &"  ", &ok_file, &"\n"])
                        .as_bytes()
                        .to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_10 Err(e.into()),
                };
                match rt::sys::fs::write(
                    &bad_digest,
                    &rt::text(&[
                        &"0000000000000000000000000000000000000000000000000000000000000000  ",
                        &ok_file,
                        &"\n",
                    ])
                    .as_bytes()
                    .to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_10 Err(e.into()),
                };
                match rt::sys::fs::write(
                    &miss_target,
                    &rt::text(&[&ABC, &"  ", &missing, &"\n"])
                        .as_bytes()
                        .to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_10 Err(e.into()),
                };
                match rt::sys::fs::write(
                    &dir_target,
                    &rt::text(&[&ABC, &"  ", &sub_dir, &"\n"])
                        .as_bytes()
                        .to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_10 Err(e.into()),
                };
                match rt::sys::fs::write(
                    &malformed_list,
                    &"not a checksum line\n".as_bytes().to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_10 Err(e.into()),
                };
                match rt::sys::fs::write(&empty_list, &"\n".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_10 Err(e.into()),
                };
                let raw_bad: Vec<u8> = vec![0xff, 0xfe, 10];
                match rt::sys::fs::write(&non_utf8_garbage, &raw_bad) {
                    Ok(v) => v,
                    Err(e) => break 'defer_10 Err(e.into()),
                };
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-c"),
                        Str::lit("--sha256"),
                        good_list.clone()
                    ]),
                    0
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-cq"),
                        Str::lit("--sha256"),
                        good_list.clone()
                    ]),
                    0
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-c"),
                        Str::lit("--sha256"),
                        bad_digest.clone()
                    ]),
                    1
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-c"),
                        Str::lit("--sha256"),
                        miss_target.clone()
                    ]),
                    1
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-c"),
                        Str::lit("--sha256"),
                        dir_target.clone()
                    ]),
                    1
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-c"),
                        Str::lit("--sha256"),
                        malformed_list.clone()
                    ]),
                    1
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-c"),
                        Str::lit("--sha256"),
                        empty_list.clone()
                    ]),
                    1
                );
                assert_eq!(exec_words(&vec![Str::lit("-c"), missing.clone()]), 2);
                assert_eq!(exec_words(&vec![Str::lit("-c"), sub_dir.clone()]), 2);
                assert_eq!(
                    exec_words(&vec![Str::lit("-c"), non_utf8_garbage.clone()]),
                    1
                );
                // Exit 2 (unreadable list) takes precedence over exit 1 (mismatch).
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-c"),
                        Str::lit("--sha256"),
                        bad_digest.clone(),
                        missing.clone()
                    ]),
                    2
                );
                // Quiet EPIPE -> exit 0 for help/version/hash, preserves -c status; ENOSPC -> exit 2.
                {
                    let _layer_11 = rt::sys::stdio::BrokenPipe::provide();

                    assert_eq!(exec_words(&vec![Str::lit("-h")]), 0);
                    assert_eq!(exec_words(&vec![Str::lit("-V")]), 0);
                    assert_eq!(exec_words(&vec![Str::lit("-")]), 0);
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("-c"),
                            Str::lit("--sha256"),
                            good_list.clone()
                        ]),
                        0
                    );
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("-c"),
                            Str::lit("--sha256"),
                            bad_digest.clone()
                        ]),
                        1
                    );
                }
                {
                    let _layer_12 = rt::sys::stdio::Full::provide();

                    assert_eq!(exec_words(&vec![Str::lit("-h")]), 2);
                    assert_eq!(exec_words(&vec![Str::lit("-V")]), 2);
                    assert_eq!(exec_words(&vec![Str::lit("-")]), 2);
                    assert_eq!(
                        exec_words(&vec![
                            Str::lit("-c"),
                            Str::lit("--sha256"),
                            good_list.clone()
                        ]),
                        2
                    );
                    Ok(())
                }
            };
            let _ = rt::sys::fs::remove_tree(&dir);
            end_10__
        }
    });
}

#[test]
fn digest_source_with_reuses_one_buffer_cleanly_across_empty_small_and_multi_block_files() {
    rt::testing::check(|| {
        let _layer_17 = rt::sys::SystemFs::provide();
        let _layer_18 = rt::sys::SystemEnv::provide();
        let _layer_19 = rt::sys::stdio::Null::provide();

        let dir: Str = fresh_dir("reuse")?;
        let end_16__ = 'defer_16: {
            let p0: Str = rt::text(&[&dir, &"/empty.bin"]);
            let p1: Str = rt::text(&[&dir, &"/edge55.bin"]);
            let p2: Str = rt::text(&[&dir, &"/edge56.bin"]);
            let p3: Str = rt::text(&[&dir, &"/edge64.bin"]);
            let p4: Str = rt::text(&[&dir, &"/big.bin"]);
            let v1: Vec<u8> = pattern(55);
            let v2: Vec<u8> = pattern(56);
            let v3: Vec<u8> = pattern(64);
            let v4: Vec<u8> = pattern(300000);
            let w1: Str = rt::enc::hex_32(digest_bytes(Alg::Sha256, &v1));
            let w2: Str = rt::enc::hex_32(digest_bytes(Alg::Sha256, &v2));
            let w3: Str = rt::enc::hex_32(digest_bytes(Alg::Sha256, &v3));
            let w4_sha: Str = rt::enc::hex_32(digest_bytes(Alg::Sha256, &v4));
            let w4_b3: Str = rt::enc::hex_32(digest_bytes(Alg::Blake3, &v4));
            match rt::sys::fs::write(&p0, &Vec::new()) {
                Ok(v) => v,
                Err(e) => break 'defer_16 Err(e.into()),
            };
            match rt::sys::fs::write(&p1, &v1) {
                Ok(v) => v,
                Err(e) => break 'defer_16 Err(e.into()),
            };
            match rt::sys::fs::write(&p2, &v2) {
                Ok(v) => v,
                Err(e) => break 'defer_16 Err(e.into()),
            };
            match rt::sys::fs::write(&p3, &v3) {
                Ok(v) => v,
                Err(e) => break 'defer_16 Err(e.into()),
            };
            match rt::sys::fs::write(&p4, &v4) {
                Ok(v) => v,
                Err(e) => break 'defer_16 Err(e.into()),
            };
            let dfd: DirFd = match rt::DirFd::open_dir(&dir) {
                Ok(v) => v,
                Err(e) => break 'defer_16 Err(e.into()),
            };
            let mut dfd_scope = Scoped::new(dfd, rt::DirFd::close_quiet);
            let dfd = &mut *dfd_scope;
            let mut buf: Bytes = Bytes::with_capacity(READ_CHUNK as usize);
            assert_eq!(
                &*rt::enc::hex_32(
                    match digest_source_with(dfd, &file_src(&p0), Alg::Sha256, &mut buf) {
                        Ok(v) => v,
                        Err(e) => break 'defer_16 Err(e.into()),
                    }
                ),
                &*sha_hex("")
            );
            assert_eq!(
                &*rt::enc::hex_32(
                    match digest_source_with(dfd, &file_src(&p4), Alg::Sha256, &mut buf) {
                        Ok(v) => v,
                        Err(e) => break 'defer_16 Err(e.into()),
                    }
                ),
                &*w4_sha
            );
            assert_eq!(
                &*rt::enc::hex_32(
                    match digest_source_with(dfd, &file_src(&p1), Alg::Sha256, &mut buf) {
                        Ok(v) => v,
                        Err(e) => break 'defer_16 Err(e.into()),
                    }
                ),
                &*w1
            );
            assert_eq!(
                &*rt::enc::hex_32(
                    match digest_source_with(dfd, &file_src(&p2), Alg::Sha256, &mut buf) {
                        Ok(v) => v,
                        Err(e) => break 'defer_16 Err(e.into()),
                    }
                ),
                &*w2
            );
            assert_eq!(
                &*rt::enc::hex_32(
                    match digest_source_with(dfd, &file_src(&p3), Alg::Sha256, &mut buf) {
                        Ok(v) => v,
                        Err(e) => break 'defer_16 Err(e.into()),
                    }
                ),
                &*w3
            );
            assert_eq!(
                &*rt::enc::hex_32(
                    match digest_source_with(dfd, &file_src(&p4), Alg::Blake3, &mut buf) {
                        Ok(v) => v,
                        Err(e) => break 'defer_16 Err(e.into()),
                    }
                ),
                &*w4_b3
            );
            assert_eq!(buf.capacity() as u64, READ_CHUNK);
            assert_eq!(
                exec_words(&vec![Str::lit("--sha256"), p0, p1, p2, p3, p4]),
                0
            );
            Ok(())
        };
        let _ = rt::sys::fs::remove_tree(&dir);
        end_16__
    });
}

#[test]
fn parse_line_bytes_rejects_malformed_backslash_escapes_and_embedded_nul_bytes_reject_file_kind_blocks_dir_only()
 {
    rt::testing::check(|| {
        let mark: Str = Str::lit("\\");
        assert!(matches!(
            parse_line_bytes(rt::text(&[&mark, &ABC, &"  a\\xbc"]).as_bytes()),
            None
        ));
        assert!(matches!(
            parse_line_bytes(rt::text(&[&mark, &ABC, &"  abc\\"]).as_bytes()),
            None
        ));
        assert!(matches!(
            parse_line_bytes(rt::text(&[&mark, &"SHA256 (a\\xbc) = ", &ABC]).as_bytes()),
            None
        ));
        assert!(matches!(
            parse_line_bytes(rt::text(&[&mark, &"BLAKE3 (abc\\) = ", &ABC]).as_bytes()),
            None
        ));
        assert!(matches!(
            parse_line_bytes(rt::text(&[&ABC, &"  a\u{0}b"]).as_bytes()),
            None
        ));
        assert!(matches!(
            parse_line_bytes(rt::text(&[&"SHA256 (a\u{0}b) = ", &ABC]).as_bytes()),
            None
        ));
        assert_eq!(
            &*path_of(&rt::text(&[&ABC, &" *with space.bin"])),
            "with space.bin"
        );
        let dir_bad: bool = match 'try_20: {
            match reject_file_kind("d", FileKind::Dir) {
                Ok(v) => v,
                Err(e) => break 'try_20 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => matches!(kind, IoKind::IsDir),
        };
        assert!(dir_bad);
        reject_file_kind("p", FileKind::Other)?;
        reject_file_kind("f", FileKind::File)?;
        Ok(())
    });
}

#[test]
fn c_ignores_comments_verifies_via_stdin_rejects_when_reading_list_from_stdin_enforces_explicit_alg_on_bsd_tags_and_allows()
 {
    rt::testing::check(|| {
        let def: Options = parse_words(&vec![Str::lit("-c")])?;
        assert!(!def.alg_explicit);
        let exp: Options = parse_words(&vec![Str::lit("-c"), Str::lit("--sha256")])?;
        assert!(exp.alg_explicit);
        let exp_b3: Options =
            parse_words(&vec![Str::lit("-c"), Str::lit("-a"), Str::lit("blake3")])?;
        assert!(exp_b3.alg_explicit);
        {
            let _layer_24 = rt::sys::SystemFs::provide();
            let _layer_25 = rt::sys::SystemEnv::provide();
            let _layer_26 = rt::sys::stdio::Null::provide();

            let dir: Str = fresh_dir("fixes")?;
            let end_21__ = 'defer_21: {
                let f: Str = rt::text(&[&dir, &"/abc.txt"]);
                match rt::sys::fs::write(&f, &"abc".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_21 Err(e.into()),
                };
                let b3_abc: Str = b3_hex("abc");
                let sha_alpha: Str = sha_hex("alpha");
                let commented: Str = rt::text(&[&dir, &"/commented.sha"]);
                let only_comments: Str = rt::text(&[&dir, &"/only_comments.sha"]);
                let indented_comment: Str = rt::text(&[&dir, &"/indented.sha"]);
                let leading_ws_ok: Str = rt::text(&[&dir, &"/leadws.sha"]);
                match rt::sys::fs::write(
                    &commented,
                    &rt::text(&[&"# header\n", &ABC, &"  ", &f, &"\n# trailer\n"])
                        .as_bytes()
                        .to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_21 Err(e.into()),
                };
                match rt::sys::fs::write(&only_comments, &"# only comment\n".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_21 Err(e.into()),
                };
                match rt::sys::fs::write(
                    &indented_comment,
                    &rt::text(&[&"  # indented\n", &ABC, &"  ", &f, &"\n"])
                        .as_bytes()
                        .to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_21 Err(e.into()),
                };
                match rt::sys::fs::write(
                    &leading_ws_ok,
                    &rt::text(&[&"  ", &ABC, &"  ", &f, &"\n"])
                        .as_bytes()
                        .to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_21 Err(e.into()),
                };
                assert_eq!(
                    exec_words(&vec![Str::lit("-c"), Str::lit("--sha256"), commented]),
                    0
                );
                assert_eq!(
                    exec_words(&vec![Str::lit("-c"), Str::lit("--sha256"), only_comments]),
                    1
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-c"),
                        Str::lit("--sha256"),
                        indented_comment
                    ]),
                    1
                );
                assert_eq!(
                    exec_words(&vec![Str::lit("-c"), Str::lit("--sha256"), leading_ws_ok]),
                    0
                );
                let mixed: Str = rt::text(&[&dir, &"/mixed.tag"]);
                let sha_tag: Str = rt::text(&[&dir, &"/sha.tag"]);
                let b3_tag: Str = rt::text(&[&dir, &"/b3.tag"]);
                match rt::sys::fs::write(
                    &mixed,
                    &rt::text(&[
                        &"SHA256 (",
                        &f,
                        &") = ",
                        &ABC,
                        &"\nBLAKE3 (",
                        &f,
                        &") = ",
                        &b3_abc,
                        &"\n",
                    ])
                    .as_bytes()
                    .to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_21 Err(e.into()),
                };
                match rt::sys::fs::write(
                    &sha_tag,
                    &rt::text(&[&"SHA256 (", &f, &") = ", &ABC, &"\n"])
                        .as_bytes()
                        .to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_21 Err(e.into()),
                };
                match rt::sys::fs::write(
                    &b3_tag,
                    &rt::text(&[&"BLAKE3 (", &f, &") = ", &b3_abc, &"\n"])
                        .as_bytes()
                        .to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_21 Err(e.into()),
                };
                assert_eq!(exec_words(&vec![Str::lit("-c"), mixed.clone()]), 0);
                assert_eq!(
                    exec_words(&vec![Str::lit("-c"), Str::lit("--sha256"), sha_tag.clone()]),
                    0
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-c"),
                        Str::lit("-a"),
                        Str::lit("blake3"),
                        b3_tag.clone()
                    ]),
                    0
                );
                assert_eq!(
                    exec_words(&vec![Str::lit("-c"), Str::lit("--sha256"), b3_tag.clone()]),
                    1
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-c"),
                        Str::lit("-a"),
                        Str::lit("sha256"),
                        mixed.clone()
                    ]),
                    1
                );
                assert_eq!(
                    exec_words(&vec![Str::lit("-c"), Str::lit("--blake3"), sha_tag.clone()]),
                    1
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-c"),
                        Str::lit("-a"),
                        Str::lit("blake3"),
                        mixed.clone()
                    ]),
                    1
                );
                let null_dev: Str = { Str::lit("/dev/null") };
                assert_eq!(exec_words(&vec![Str::lit("--sha256"), null_dev.clone()]), 0);
                assert_eq!(
                    exec_words(&vec![Str::lit("--sha256"), Str::lit("-c"), null_dev]),
                    1
                );
                // "-" in a file checksum list reads from stdin.
                let stdin_list: Str = rt::text(&[&dir, &"/stdin.sha"]);
                let stdin_bad: Str = rt::text(&[&dir, &"/stdin_bad.sha"]);
                match rt::sys::fs::write(
                    &stdin_list,
                    &rt::text(&[&sha_alpha, &"  -\n"]).as_bytes().to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_21 Err(e.into()),
                };
                match rt::sys::fs::write(
                    &stdin_bad,
                    &rt::text(&[&ABC, &"  -\n"]).as_bytes().to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_21 Err(e.into()),
                };
                {
                    let _layer_22 = rt::sys::stdio::Capture::provide();

                    rt::sys::stdio::Capture::feed_text("alpha");
                    assert_eq!(
                        exec_words(&vec![Str::lit("--sha256"), Str::lit("-c"), stdin_list]),
                        0
                    );
                    rt::sys::stdio::Capture::feed_text("alpha");
                    assert_eq!(
                        exec_words(&vec![Str::lit("--sha256"), Str::lit("-c"), stdin_bad]),
                        1
                    );
                }
                // "-" inside a checksum list read FROM stdin must NOT falsely match drained EOF.
                let mut dash_only: Vec<Bytes> = Vec::new();
                dash_only.push(bytes_from_slice(b"--sha256"));
                dash_only.push(bytes_from_slice(b"-c"));
                let stdin_self_rc: u8 = {
                    let _layer_23 = rt::sys::stdio::Null::provide();

                    let mut pend: Bytes = Bytes::with_capacity(64);
                    let mut hbuf: Bytes = Bytes::with_capacity(READ_CHUNK as usize);
                    let mut out: VerdictOut = new_verdict_out();
                    let o: Options = match parse_raw_words(&dash_only) {
                        Ok(v) => v,
                        Err(e) => break 'defer_21 Err(e.into()),
                    };
                    let mut st: CheckStats = CheckStats {
                        good: 0,
                        failed: 0,
                        malformed: 0,
                        number: 0,
                        skip: LineSkip::None,
                    };
                    let rec_line: Str = rt::text(&[&EMPTY_SHA, &"  -\n"]);
                    let dfd: DirFd = match rt::DirFd::open_dir(&dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_21 Err(e.into()),
                    };
                    let mut dfd_scope = Scoped::new(dfd, rt::DirFd::close_quiet);
                    let dfd = &mut *dfd_scope;
                    match feed_check_chunk(
                        dfd,
                        &o,
                        b"-",
                        true,
                        rec_line.as_bytes(),
                        &mut pend,
                        &mut st,
                        &mut hbuf,
                        &mut out,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_21 Err(e.into()),
                    };
                    match finish_check_stream(
                        dfd, &o, b"-", true, &mut pend, &mut st, &mut hbuf, &mut out,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_21 Err(e.into()),
                    }
                };
                assert_eq!(stdin_self_rc, 1);
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&dir);
            end_21__
        }
    });
}

#[test]
fn raw_non_utf_8_files_hash_and_verify_without_u_fffd_aliasing_and_streaming_c_handles_chunk_split_crlf_and_1mib_lines()
 {
    rt::testing::check(|| {
        {
            let _layer_33 = rt::sys::SystemFs::provide();
            let _layer_34 = rt::sys::SystemEnv::provide();
            let _layer_35 = rt::sys::stdio::Null::provide();

            let dir: Str = fresh_dir("raw_stream")?;
            let end_27__ = 'defer_27: {
                // On Linux (ext4/tmpfs), create both bad_\xff.bin and bad_\ufffd.bin and ensure no aliasing.
                if cfg!(target_os = "linux") {
                    let dfd: DirFd = match rt::DirFd::open_dir(&dir) {
                        Ok(v) => v,
                        Err(e) => break 'defer_27 Err(e.into()),
                    };
                    let mut dfd_scope = Scoped::new(dfd, rt::DirFd::close_quiet);
                    let dfd = &mut *dfd_scope;
                    {
                        let f_raw: Fd = match dfd.open_at_bytes(
                            b"bad_\xff.bin",
                            rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
                            420,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_27 Err(e.into()),
                        };
                        let end_28__: rt::Flow<
                            _,
                            _,
                            std::convert::Infallible,
                            std::convert::Infallible,
                        > = 'defer_28: {
                            rt::Flow::Value({
                                match rt::sys::fs::write_all(f_raw, b"REAL_FF") {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_28 rt::Flow::Return(Err(e.into())),
                                };
                            })
                        };
                        let _ = rt::sys::fs::close(f_raw);
                        match end_28__ {
                            rt::Flow::Value(()) => {}
                            rt::Flow::Return(v) => break 'defer_27 v,
                        }
                    }
                    {
                        let f_rep: Fd = match dfd.open_at_bytes(
                            b"bad_\xef\xbf\xbd.bin",
                            rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
                            420,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_27 Err(e.into()),
                        };
                        let end_29__: rt::Flow<
                            _,
                            _,
                            std::convert::Infallible,
                            std::convert::Infallible,
                        > = 'defer_29: {
                            rt::Flow::Value({
                                match rt::sys::fs::write_all(f_rep, b"WRONG_FFFD") {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_29 rt::Flow::Return(Err(e.into())),
                                };
                            })
                        };
                        let _ = rt::sys::fs::close(f_rep);
                        match end_29__ {
                            rt::Flow::Value(()) => {}
                            rt::Flow::Return(v) => break 'defer_27 v,
                        }
                    }
                    let mut raw_path: Bytes = bytes_from_slice(dir.as_bytes());
                    rt::push_bytes(&mut raw_path, b"/bad_\xff.bin");
                    let mut hbuf: Bytes = Bytes::with_capacity(READ_CHUNK as usize);
                    let got: [u8; 32] = match digest_source_with(
                        dfd,
                        &Source::File(bytes_from_slice(&raw_path)),
                        Alg::Sha256,
                        &mut hbuf,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_27 Err(e.into()),
                    };
                    assert_eq!(&*rt::enc::hex_32(got), &*sha_hex("REAL_FF"));
                    assert!(rt::enc::hex_32(got) != sha_hex("WRONG_FFFD"));
                    // Round-trip via raw -c checksum list.
                    let mut list_data: Bytes = Bytes::new();
                    rt::push_bytes(&mut list_data, sha_hex("REAL_FF").as_bytes());
                    rt::push_bytes(&mut list_data, "  ".as_bytes());
                    rt::push_bytes(&mut list_data, &raw_path);
                    rt::push_byte(&mut list_data, 10);
                    let raw_list: Str = rt::text(&[&dir, &"/raw.sha"]);
                    match rt::sys::fs::write(&raw_list, &list_data) {
                        Ok(v) => v,
                        Err(e) => break 'defer_27 Err(e.into()),
                    };
                    assert_eq!(
                        exec_words(&vec![Str::lit("--sha256"), Str::lit("-c"), raw_list]),
                        0
                    );
                    match dfd.unlink_at_bytes(b"bad_\xff.bin", 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_27 Err(e.into()),
                    };
                }
                // Streaming -c across 64 KiB read chunk with CRLF split across boundary + >1 MiB comment & line.
                let target: Str = rt::text(&[&dir, &"/t.txt"]);
                match rt::sys::fs::write(&target, &"abc".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_27 Err(e.into()),
                };
                let rec: Str = rt::text(&[&ABC, &"  ", &target, &"\r\n"]);
                let pad_len: u64 = CHECK_CHUNK - (rec.len() as u64 - 1);
                let mut split_buf: Bytes = Bytes::with_capacity((CHECK_CHUNK + 256) as usize);
                rt::push_byte(&mut split_buf, 35);
                for _i in 2u64..pad_len {
                    rt::push_byte(&mut split_buf, 120);
                }
                rt::push_byte(&mut split_buf, 10);
                rt::push_bytes(&mut split_buf, rec.as_bytes());
                let split_list: Str = rt::text(&[&dir, &"/split.sha"]);
                match rt::sys::fs::write(&split_list, &split_buf) {
                    Ok(v) => v,
                    Err(e) => break 'defer_27 Err(e.into()),
                };
                assert_eq!(
                    exec_words(&vec![Str::lit("--sha256"), Str::lit("-c"), split_list]),
                    0
                );
                // Oversized >1 MiB comment line is skipped cleanly; valid line after it still passes.
                let mut big_cmt: Bytes = Bytes::with_capacity((MAX_CHECK_LINE + 256) as usize);
                rt::push_byte(&mut big_cmt, 35);
                for _i in 0u64..(MAX_CHECK_LINE + 64) {
                    rt::push_byte(&mut big_cmt, 97);
                }
                rt::push_byte(&mut big_cmt, 10);
                rt::push_bytes(
                    &mut big_cmt,
                    rt::text(&[&ABC, &"  ", &target, &"\n"]).as_bytes(),
                );
                let big_cmt_path: Str = rt::text(&[&dir, &"/big_cmt.sha"]);
                match rt::sys::fs::write(&big_cmt_path, &big_cmt) {
                    Ok(v) => v,
                    Err(e) => break 'defer_27 Err(e.into()),
                };
                assert_eq!(
                    exec_words(&vec![Str::lit("--sha256"), Str::lit("-c"), big_cmt_path]),
                    0
                );
                // Oversized >1 MiB non-comment line is flagged malformed (exit 1) without unbounded growth.
                let mut big_bad: Bytes = Bytes::with_capacity((MAX_CHECK_LINE + 256) as usize);
                for _i in 0u64..(MAX_CHECK_LINE + 64) {
                    rt::push_byte(&mut big_bad, 97);
                }
                rt::push_byte(&mut big_bad, 10);
                rt::push_bytes(
                    &mut big_bad,
                    rt::text(&[&ABC, &"  ", &target, &"\n"]).as_bytes(),
                );
                let big_bad_path: Str = rt::text(&[&dir, &"/big_bad.sha"]);
                match rt::sys::fs::write(&big_bad_path, &big_bad) {
                    Ok(v) => v,
                    Err(e) => break 'defer_27 Err(e.into()),
                };
                assert_eq!(
                    exec_words(&vec![Str::lit("--sha256"), Str::lit("-c"), big_bad_path]),
                    1
                );
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&dir);
            end_27__
        }
    });
}

#[test]
fn windows_backslash_paths_escape_and_round_trip_losslessly_through_parse_line_bytes() {
    rt::testing::check(|| {
        let win_path: &[u8] = b"dir\\sub\\file.txt";
        assert!(needs_escape_bytes(win_path));
        let mut rec: Bytes = Bytes::new();
        rt::push_byte(&mut rec, 92);
        rt::push_bytes(&mut rec, ABC.as_bytes());
        rt::push_bytes(&mut rec, "  ".as_bytes());
        push_escaped_bytes(&mut rec, win_path);
        assert!(&rec == b"\\ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  dir\\\\sub\\\\file.txt");
        match parse_line_bytes(&rec) {
            Some(parsed) => {
                {
                    assert!(&parsed.path == win_path);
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

#[test]
fn c_strips_trailing_cr_on_an_unterminated_final_line_and_trailing_cr_only_line() {
    rt::testing::check(|| {
        let _layer_37 = rt::sys::SystemFs::provide();
        let _layer_38 = rt::sys::SystemEnv::provide();
        let _layer_39 = rt::sys::stdio::Null::provide();

        let dir: Str = fresh_dir("cr_eof")?;
        let end_36__ = 'defer_36: {
            let target: Str = rt::text(&[&dir, &"/abc.txt"]);
            match rt::sys::fs::write(&target, &"abc".as_bytes().to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_36 Err(e.into()),
            };
            let cr_eof: Str = rt::text(&[&dir, &"/cr_eof.sha"]);
            let cr_blank: Str = rt::text(&[&dir, &"/cr_blank.sha"]);
            let cr_only: Str = rt::text(&[&dir, &"/cr_only.sha"]);
            match rt::sys::fs::write(
                &cr_eof,
                &rt::text(&[&ABC, &"  ", &target, &"\r"]).as_bytes().to_vec(),
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_36 Err(e.into()),
            };
            match rt::sys::fs::write(
                &cr_blank,
                &rt::text(&[&ABC, &"  ", &target, &"\r\n\r"])
                    .as_bytes()
                    .to_vec(),
            ) {
                Ok(v) => v,
                Err(e) => break 'defer_36 Err(e.into()),
            };
            match rt::sys::fs::write(&cr_only, &"\r".as_bytes().to_vec()) {
                Ok(v) => v,
                Err(e) => break 'defer_36 Err(e.into()),
            };
            assert_eq!(
                exec_words(&vec![Str::lit("-c"), Str::lit("--sha256"), cr_eof]),
                0
            );
            assert_eq!(
                exec_words(&vec![Str::lit("-c"), Str::lit("--sha256"), cr_blank]),
                0
            );
            assert_eq!(
                exec_words(&vec![Str::lit("-c"), Str::lit("--sha256"), cr_only]),
                1
            );
            Ok(())
        };
        let _ = rt::sys::fs::remove_tree(&dir);
        end_36__
    });
}

pub fn label_of(src: &Source) -> Str {
    let raw: Bytes = source_label(src);
    to_str_lossless(&raw)
}

#[test]
fn literal_emits_and_round_trips_through_gnu_and_bsd_c_separately_from_stdin() {
    rt::testing::check(|| {
        let parsed: Options = parse_words(&vec![
            Str::lit("-"),
            Str::lit("./-"),
            Str::lit("--"),
            Str::lit("-"),
            Str::lit("./-"),
        ])?;
        assert_eq!(parsed.files.len() as u64, 4);
        assert!(matches!(parsed.files[0], Source::Stdin));
        assert!(source_is_file(&parsed.files[1], "./-"));
        assert!(source_is_file(&parsed.files[2], "-"));
        assert!(source_is_file(&parsed.files[3], "./-"));
        assert_eq!(&*label_of(&parsed.files[0]), "-");
        assert_eq!(&*label_of(&parsed.files[1]), "./-");
        assert_eq!(&*label_of(&parsed.files[2]), "./-");
        assert_eq!(&*label_of(&parsed.files[3]), "./-");
        assert_eq!(&*label_of(&file_src("dir/-")), "dir/-");
        {
            let _layer_55 = rt::sys::SystemFs::provide();
            let _layer_56 = rt::sys::SystemEnv::provide();

            let dir: Str = fresh_dir("dash_label")?;
            let end_40__ = 'defer_40: {
                match rt::sys::fs::write(
                    &rt::text(&[&dir, &"/-"]),
                    &"file-body".as_bytes().to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_40 Err(e.into()),
                };
                match rt::sys::fs::make_dir_all(&rt::text(&[&dir, &"/empty"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_40 Err(e.into()),
                };
                let dfd: DirFd = match rt::DirFd::open_dir(&dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_40 Err(e.into()),
                };
                let mut dfd_scope = Scoped::new(dfd, rt::DirFd::close_quiet);
                let dfd = &mut *dfd_scope;
                let file_sha: Str = sha_hex("file-body");
                let stdin_sha: Str = sha_hex("stdin-body");
                let file_b3: Str = b3_hex("file-body");
                let stdin_b3: Str = b3_hex("stdin-body");
                assert!(file_sha != stdin_sha);
                assert!(file_b3 != stdin_b3);
                // GNU hashing: bare - reads stdin (-), -- - and ./- read literal - (./-).
                {
                    let _layer_41 = rt::sys::stdio::Capture::provide();

                    rt::sys::stdio::Capture::feed_text("stdin-body");
                    assert_eq!(
                        exec_words_at(
                            dfd,
                            &vec![
                                Str::lit("--sha256"),
                                Str::lit("-"),
                                Str::lit("./-"),
                                Str::lit("--"),
                                Str::lit("-")
                            ]
                        ),
                        0
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        &*rt::text(&[
                            &stdin_sha, &"  -\n", &file_sha, &"  ./-\n", &file_sha, &"  ./-\n"
                        ])
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        ""
                    );
                }
                // GNU round-trip for literal - via both a saved list and a piped stdin list.
                let emitted_gnu: Str = {
                    let _layer_42 = rt::sys::stdio::Capture::provide();

                    rt::sys::stdio::Capture::feed_text("stdin-body");
                    assert_eq!(
                        exec_words_at(
                            dfd,
                            &vec![Str::lit("--sha256"), Str::lit("--"), Str::lit("-")]
                        ),
                        0
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        ""
                    );
                    assert_eq!(rt::sys::stdio::Capture::stdin_left(), 10);
                    match rt::sys::stdio::Capture::stdout_text() {
                        Ok(v) => v,
                        Err(e) => break 'defer_40 Err(e.into()),
                    }
                };
                assert_eq!(&*emitted_gnu, &*rt::text(&[&file_sha, &"  ./-\n"]));
                match rt::sys::fs::write(
                    &rt::text(&[&dir, &"/gnu.sha"]),
                    &emitted_gnu.as_bytes().to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_40 Err(e.into()),
                };
                match rt::sys::fs::write(
                    &rt::text(&[&dir, &"/gnu_both.sha"]),
                    &rt::text(&[&stdin_sha, &"  -\n", &emitted_gnu])
                        .as_bytes()
                        .to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_40 Err(e.into()),
                };
                match rt::sys::fs::write(
                    &rt::text(&[&dir, &"/gnu_wrong.sha"]),
                    &rt::text(&[&stdin_sha, &"  ./-\n"]).as_bytes().to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_40 Err(e.into()),
                };
                {
                    let _layer_43 = rt::sys::stdio::Capture::provide();

                    rt::sys::stdio::Capture::feed_text("stdin-body");
                    assert_eq!(
                        exec_words_at(
                            dfd,
                            &vec![Str::lit("--sha256"), Str::lit("-c"), Str::lit("gnu.sha")]
                        ),
                        0
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        "./-: OK\n"
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        ""
                    );
                    assert_eq!(rt::sys::stdio::Capture::stdin_left(), 10);
                }
                {
                    let _layer_44 = rt::sys::stdio::Capture::provide();

                    rt::sys::stdio::Capture::feed_text("stdin-body");
                    assert_eq!(
                        exec_words_at(
                            dfd,
                            &vec![
                                Str::lit("--sha256"),
                                Str::lit("-c"),
                                Str::lit("gnu_both.sha")
                            ]
                        ),
                        0
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        "-: OK\n./-: OK\n"
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        ""
                    );
                }
                {
                    let _layer_45 = rt::sys::stdio::Capture::provide();

                    rt::sys::stdio::Capture::feed_text("stdin-body");
                    assert_eq!(
                        exec_words_at(
                            dfd,
                            &vec![
                                Str::lit("--sha256"),
                                Str::lit("-c"),
                                Str::lit("gnu_wrong.sha")
                            ]
                        ),
                        1
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        "./-: FAILED\n"
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        ""
                    );
                    assert_eq!(rt::sys::stdio::Capture::stdin_left(), 10);
                }
                {
                    let _layer_46 = rt::sys::stdio::Capture::provide();

                    rt::sys::stdio::Capture::feed_text(&emitted_gnu);
                    assert_eq!(
                        exec_words_at(dfd, &vec![Str::lit("--sha256"), Str::lit("-c")]),
                        0
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        "./-: OK\n"
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        ""
                    );
                }
                {
                    let _layer_47 = rt::sys::stdio::Capture::provide();

                    rt::sys::stdio::Capture::feed_text(&rt::text(&[&EMPTY_SHA, &"  -\n"]));
                    assert_eq!(
                        exec_words_at(dfd, &vec![Str::lit("--sha256"), Str::lit("-c")]),
                        1
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        ""
                    );
                    assert!(
                        (match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        })
                        .contains("improperly formatted")
                    );
                }
                // BSD (--tag) hashing and round-trip for literal - (saved, piped, combined, and mismatch).
                let emitted_bsd: Str = {
                    let _layer_48 = rt::sys::stdio::Capture::provide();

                    rt::sys::stdio::Capture::feed_text("stdin-body");
                    assert_eq!(
                        exec_words_at(dfd, &vec![Str::lit("--tag"), Str::lit("--"), Str::lit("-")]),
                        0
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        ""
                    );
                    assert_eq!(rt::sys::stdio::Capture::stdin_left(), 10);
                    match rt::sys::stdio::Capture::stdout_text() {
                        Ok(v) => v,
                        Err(e) => break 'defer_40 Err(e.into()),
                    }
                };
                assert_eq!(
                    &*emitted_bsd,
                    &*rt::text(&[&"BLAKE3 (./-) = ", &file_b3, &"\n"])
                );
                {
                    let _layer_49 = rt::sys::stdio::Capture::provide();

                    rt::sys::stdio::Capture::feed_text("stdin-body");
                    assert_eq!(
                        exec_words_at(
                            dfd,
                            &vec![
                                Str::lit("--tag"),
                                Str::lit("--sha256"),
                                Str::lit("-"),
                                Str::lit("--"),
                                Str::lit("-")
                            ]
                        ),
                        0
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        &*rt::text(&[
                            &"SHA256 (-) = ",
                            &stdin_sha,
                            &"\nSHA256 (./-) = ",
                            &file_sha,
                            &"\n"
                        ])
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        ""
                    );
                }
                match rt::sys::fs::write(
                    &rt::text(&[&dir, &"/bsd.tag"]),
                    &emitted_bsd.as_bytes().to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_40 Err(e.into()),
                };
                match rt::sys::fs::write(
                    &rt::text(&[&dir, &"/bsd_both.tag"]),
                    &rt::text(&[
                        &"SHA256 (-) = ",
                        &stdin_sha,
                        &"\nSHA256 (./-) = ",
                        &file_sha,
                        &"\n",
                    ])
                    .as_bytes()
                    .to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_40 Err(e.into()),
                };
                match rt::sys::fs::write(
                    &rt::text(&[&dir, &"/bsd_wrong.tag"]),
                    &rt::text(&[&"BLAKE3 (./-) = ", &stdin_b3, &"\n"])
                        .as_bytes()
                        .to_vec(),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_40 Err(e.into()),
                };
                {
                    let _layer_50 = rt::sys::stdio::Capture::provide();

                    rt::sys::stdio::Capture::feed_text("stdin-body");
                    assert_eq!(
                        exec_words_at(dfd, &vec![Str::lit("-c"), Str::lit("bsd.tag")]),
                        0
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        "./-: OK\n"
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        ""
                    );
                    assert_eq!(rt::sys::stdio::Capture::stdin_left(), 10);
                }
                {
                    let _layer_51 = rt::sys::stdio::Capture::provide();

                    rt::sys::stdio::Capture::feed_text(&emitted_bsd);
                    assert_eq!(exec_words_at(dfd, &vec![Str::lit("-c"), Str::lit("-")]), 0);
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        "./-: OK\n"
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        ""
                    );
                }
                {
                    let _layer_52 = rt::sys::stdio::Capture::provide();

                    rt::sys::stdio::Capture::feed_text("stdin-body");
                    assert_eq!(
                        exec_words_at(dfd, &vec![Str::lit("-c"), Str::lit("bsd_both.tag")]),
                        0
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        "-: OK\n./-: OK\n"
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        ""
                    );
                }
                {
                    let _layer_53 = rt::sys::stdio::Capture::provide();

                    rt::sys::stdio::Capture::feed_text("stdin-body");
                    assert_eq!(
                        exec_words_at(dfd, &vec![Str::lit("-c"), Str::lit("bsd_wrong.tag")]),
                        1
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        "./-: FAILED\n"
                    );
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        ""
                    );
                    assert_eq!(rt::sys::stdio::Capture::stdin_left(), 10);
                }
                // A missing literal - reports ./- on stderr rather than -.
                let edfd: DirFd = match rt::DirFd::open_dir(&rt::text(&[&dir, &"/empty"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_40 Err(e.into()),
                };
                let mut edfd_scope = Scoped::new(edfd, rt::DirFd::close_quiet);
                let edfd = &mut *edfd_scope;
                {
                    let _layer_54 = rt::sys::stdio::Capture::provide();

                    assert_eq!(exec_words_at(edfd, &vec![Str::lit("--"), Str::lit("-")]), 2);
                    assert_eq!(
                        &*(match rt::sys::stdio::Capture::stdout_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        }),
                        ""
                    );
                    assert!(
                        (match rt::sys::stdio::Capture::stderr_text() {
                            Ok(v) => v,
                            Err(e) => break 'defer_40 Err(e.into()),
                        })
                        .starts_with("hhash: ./-: ")
                    );
                    Ok(())
                }
            };
            let _ = rt::sys::fs::remove_tree(&dir);
            end_40__
        }
    });
}

#[test]
fn c_preserves_exit_1_for_mismatch_and_exit_2_for_unreadable_later_list_under_stdio_brokenpipe() {
    rt::testing::check(|| {
        {
            let _layer_60 = rt::sys::SystemFs::provide();
            let _layer_61 = rt::sys::SystemEnv::provide();
            let _layer_62 = rt::sys::stdio::BrokenPipe::provide();

            let dir: Str = fresh_dir("epipe_check")?;
            let end_57__ = 'defer_57: {
                let ok_file: Str = rt::text(&[&dir, &"/ok.txt"]);
                let missing: Str = rt::text(&[&dir, &"/missing.sha"]);
                match rt::sys::fs::write(&ok_file, &"abc".as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_57 Err(e.into()),
                };
                let ok_line: Str = rt::text(&[&ABC, &"  ", &ok_file, &"\n"]);
                let bad_line: Str = rt::text(&[
                    &"0000000000000000000000000000000000000000000000000000000000000000  ",
                    &ok_file,
                    &"\n",
                ]);
                let good_list: Str = rt::text(&[&dir, &"/good.sha"]);
                let bad_list: Str = rt::text(&[&dir, &"/bad.sha"]);
                let big_good: Str = rt::text(&[&dir, &"/big_good.sha"]);
                let big_tail_bad: Str = rt::text(&[&dir, &"/big_tail_bad.sha"]);
                match rt::sys::fs::write(&good_list, &ok_line.as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_57 Err(e.into()),
                };
                match rt::sys::fs::write(&bad_list, &bad_line.as_bytes().to_vec()) {
                    Ok(v) => v,
                    Err(e) => break 'defer_57 Err(e.into()),
                };
                // Exceed OUT_FLUSH (8192 bytes) of verdicts so EPIPE fires mid-list before later checks.
                let verdict_len: u64 = ok_file.len() as u64 + 5;
                let lines: u64 = 8192 / verdict_len + 2;
                let mut big_buf: Bytes =
                    Bytes::with_capacity((lines * ok_line.len() as u64) as usize);
                let mut tail_buf: Bytes =
                    Bytes::with_capacity(((lines + 1) * ok_line.len() as u64) as usize);
                for _i in 0u64..lines {
                    rt::push_bytes(&mut big_buf, ok_line.as_bytes());
                    rt::push_bytes(&mut tail_buf, ok_line.as_bytes());
                }
                rt::push_bytes(&mut tail_buf, bad_line.as_bytes());
                match rt::sys::fs::write(&big_good, &big_buf) {
                    Ok(v) => v,
                    Err(e) => break 'defer_57 Err(e.into()),
                };
                match rt::sys::fs::write(&big_tail_bad, &tail_buf) {
                    Ok(v) => v,
                    Err(e) => break 'defer_57 Err(e.into()),
                };
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-c"),
                        Str::lit("--sha256"),
                        good_list.clone()
                    ]),
                    0
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-c"),
                        Str::lit("--sha256"),
                        bad_list.clone()
                    ]),
                    1
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-cq"),
                        Str::lit("--sha256"),
                        bad_list.clone()
                    ]),
                    1
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-c"),
                        Str::lit("--sha256"),
                        good_list,
                        missing.clone()
                    ]),
                    2
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-c"),
                        Str::lit("--sha256"),
                        bad_list.clone(),
                        missing.clone()
                    ]),
                    2
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-c"),
                        Str::lit("--sha256"),
                        big_good.clone()
                    ]),
                    0
                );
                assert_eq!(
                    exec_words(&vec![Str::lit("-c"), Str::lit("--sha256"), big_tail_bad]),
                    1
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-c"),
                        Str::lit("--sha256"),
                        big_good.clone(),
                        bad_list.clone()
                    ]),
                    1
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-c"),
                        Str::lit("--sha256"),
                        big_good.clone(),
                        missing.clone()
                    ]),
                    2
                );
                assert_eq!(
                    exec_words(&vec![
                        Str::lit("-c"),
                        Str::lit("--sha256"),
                        big_good,
                        bad_list,
                        missing
                    ]),
                    2
                );
                // VerdictOut latches silenced on the first EPIPE and stops buffering further verdicts.
                let mut out: VerdictOut = new_verdict_out();
                let o: Options = match parse_words(&vec![Str::lit("-c"), Str::lit("--sha256")]) {
                    Ok(v) => v,
                    Err(e) => break 'defer_57 Err(e.into()),
                };
                let mut pend: Bytes = Bytes::with_capacity(64);
                let mut hbuf: Bytes = Bytes::with_capacity(READ_CHUNK as usize);
                let mut st: CheckStats = CheckStats {
                    good: 0,
                    failed: 0,
                    malformed: 0,
                    number: 0,
                    skip: LineSkip::None,
                };
                let dfd: DirFd = match rt::DirFd::open_dir(&dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_57 Err(e.into()),
                };
                let mut dfd_scope = Scoped::new(dfd, rt::DirFd::close_quiet);
                let dfd = &mut *dfd_scope;
                for _i in 0u64..lines {
                    match feed_check_chunk(
                        dfd,
                        &o,
                        b"big",
                        false,
                        ok_line.as_bytes(),
                        &mut pend,
                        &mut st,
                        &mut hbuf,
                        &mut out,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'defer_57 Err(e.into()),
                    };
                }
                assert!(out.silenced);
                let latched_len: u64 = out.buf.len();
                match feed_check_chunk(
                    dfd,
                    &o,
                    b"big",
                    false,
                    bad_line.as_bytes(),
                    &mut pend,
                    &mut st,
                    &mut hbuf,
                    &mut out,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_57 Err(e.into()),
                };
                let rc: u8 = match finish_check_stream(
                    dfd, &o, b"big", false, &mut pend, &mut st, &mut hbuf, &mut out,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_57 Err(e.into()),
                };
                assert_eq!(rc, 1);
                assert!(out.silenced);
                assert_eq!(out.buf.len(), latched_len);
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&dir);
            end_57__
        }
    });
}

#[test]
fn parallel_blake3_and_parallel_multi_file_hash_check_match_serial_across_tile_and_batch_boundaries()
 {
    rt::testing::check(|| {
        {
            let _layer_74 = rt::sys::SystemFs::provide();
            let _layer_75 = rt::sys::SystemEnv::provide();

            let dir: Str = fresh_dir("par_parity")?;
            let end_63__ = 'defer_63: {
                let dfd: DirFd = match rt::DirFd::open_dir(&dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_63 Err(e.into()),
                };
                let mut dfd_scope = Scoped::new(dfd, rt::DirFd::close_quiet);
                let dfd = &mut *dfd_scope;
                // Check Blake3Tree / try_blake3_par_fd across exact 256 KiB tile and 1 KiB chunk boundaries.
                let max_len: u64 = 2 * B3_TILE_BYTES + 1025;
                let mut payload: Vec<u8> = Vec::with_capacity(max_len as usize);
                for i in 0..max_len {
                    payload.push(((i * 31 + 7) & 255) as u8);
                }
                let pv = &payload[..];
                let mut tbuf: Bytes = Bytes::with_capacity(READ_CHUNK as usize);
                let fpath: Str = rt::text(&[&dir, &"/tile.bin"]);
                for &sz in [
                    B3_TILE_BYTES - 1,
                    B3_TILE_BYTES,
                    B3_TILE_BYTES + 1,
                    B3_TILE_BYTES + 1024,
                    2 * B3_TILE_BYTES - 1,
                    2 * B3_TILE_BYTES,
                    2 * B3_TILE_BYTES + 1025,
                ]
                .iter()
                {
                    let mut sub: Vec<u8> = Vec::with_capacity(sz as usize);
                    for k in 0..sz {
                        sub.push(pv[k as usize]);
                    }
                    let want: Str = rt::enc::hex_32(rt::hash::blake3(&pv[..sz as usize]));
                    match rt::sys::fs::write(&fpath, &sub) {
                        Ok(v) => v,
                        Err(e) => break 'defer_63 Err(e.into()),
                    };
                    // Serial digest_posix_file (tests Blake3Tree streaming path for >= READ_CHUNK).
                    let seq_cfg: RunCfg = RunCfg {
                        native_stdin: false,
                        parallel: false,
                    };
                    let got_seq: Str = rt::enc::hex_32(
                        match digest_posix_file(
                            dfd,
                            b"tile.bin",
                            Alg::Blake3,
                            &mut tbuf,
                            false,
                            seq_cfg,
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_63 Err(e.into()),
                        },
                    );
                    assert_eq!(&*got_seq, &*want);
                    // Direct try_blake3_par_fd with 4 workers for >= 2 tiles (both probe=false and probe=true).
                    if sz >= 2 * B3_TILE_BYTES && is_posix_fast() {
                        let fd: Fd = match dfd.open_at_bytes(b"tile.bin", rt::os::O_RDONLY, 0) {
                            Ok(v) => v,
                            Err(e) => break 'defer_63 Err(e.into()),
                        };
                        {
                            let raw: i32 = fd.raw;
                            let c0: [u32; 8] =
                                rt::hash::blake3_subtree_cv(&pv[..B3_TILE_BYTES as usize], 0);
                            for &wt in [1u64, 2u64, MT_WAVE_TILES].iter() {
                                if let Some(d0) =
                                    try_blake3_par_fd(raw, sz, 4, wt, false, [0u32; 8], &mut tbuf)
                                {
                                    assert_eq!(&*rt::enc::hex_32(d0), &*want);
                                } else {
                                    assert!(false);
                                }
                                if let Some(d1) =
                                    try_blake3_par_fd(raw, sz, 4, wt, true, c0, &mut tbuf)
                                {
                                    assert_eq!(&*rt::enc::hex_32(d1), &*want);
                                } else {
                                    assert!(false);
                                }
                            }
                        }
                        {
                            let _ = rt::os::close(fd);
                        }
                    }
                }
                // Parallel multi-file hash & check (>= 32 files, mixed OK / missing / mismatch / comment / blank).
                let mut args_sha: Vec<Bytes> = Vec::new();
                args_sha.push(bytes_from_slice(b"--sha256"));
                let mut manifest: Bytes = Bytes::new();
                rt::push_bytes(&mut manifest, "# header comment\n\n".as_bytes());
                for i in 0..48u64 {
                    let name: Str = rt::text(&[&"f", &i, &".txt"]);
                    if i != 17 {
                        match rt::sys::fs::write(
                            &rt::text(&[&dir, &"/", &name]),
                            &rt::text(&[&"body-", &i]).as_bytes().to_vec(),
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_63 Err(e.into()),
                        };
                    }
                    args_sha.push(bytes_from_slice(name.as_bytes()));
                    let hex: Str = if i == 23 {
                        Str::lit("0000000000000000000000000000000000000000000000000000000000000000")
                    } else {
                        sha_hex(&rt::text(&[&"body-", &i]))
                    };
                    rt::push_bytes(
                        &mut manifest,
                        rt::text(&[&hex, &"  ", &name, &"\n"]).as_bytes(),
                    );
                }
                match rt::sys::fs::write(&rt::text(&[&dir, &"/list.sha"]), &manifest) {
                    Ok(v) => v,
                    Err(e) => break 'defer_63 Err(e.into()),
                };
                let seq_hash_out: Str = {
                    let _layer_70 = rt::sys::stdio::Capture::provide();

                    assert_eq!(
                        exec_raw_words_cfg(
                            dfd,
                            &args_sha,
                            RunCfg {
                                native_stdin: false,
                                parallel: false
                            }
                        ),
                        2
                    );
                    match rt::sys::stdio::Capture::stdout_text() {
                        Ok(v) => v,
                        Err(e) => break 'defer_63 Err(e.into()),
                    }
                };
                let par_hash_out: Str = {
                    let _layer_71 = rt::sys::stdio::Capture::provide();

                    assert_eq!(
                        exec_raw_words_cfg(
                            dfd,
                            &args_sha,
                            RunCfg {
                                native_stdin: false,
                                parallel: true
                            }
                        ),
                        2
                    );
                    match rt::sys::stdio::Capture::stdout_text() {
                        Ok(v) => v,
                        Err(e) => break 'defer_63 Err(e.into()),
                    }
                };
                assert_eq!(&*par_hash_out, &*seq_hash_out);
                let mut args_chk: Vec<Bytes> = Vec::new();
                args_chk.push(bytes_from_slice(b"--sha256"));
                args_chk.push(bytes_from_slice(b"-c"));
                args_chk.push(bytes_from_slice(b"list.sha"));
                let seq_chk_out: Str = {
                    let _layer_72 = rt::sys::stdio::Capture::provide();

                    assert_eq!(
                        exec_raw_words_cfg(
                            dfd,
                            &args_chk,
                            RunCfg {
                                native_stdin: false,
                                parallel: false
                            }
                        ),
                        1
                    );
                    match rt::sys::stdio::Capture::stdout_text() {
                        Ok(v) => v,
                        Err(e) => break 'defer_63 Err(e.into()),
                    }
                };
                let par_chk_out: Str = {
                    let _layer_73 = rt::sys::stdio::Capture::provide();

                    assert_eq!(
                        exec_raw_words_cfg(
                            dfd,
                            &args_chk,
                            RunCfg {
                                native_stdin: false,
                                parallel: true
                            }
                        ),
                        1
                    );
                    match rt::sys::stdio::Capture::stdout_text() {
                        Ok(v) => v,
                        Err(e) => break 'defer_63 Err(e.into()),
                    }
                };
                assert_eq!(&*par_chk_out, &*seq_chk_out);
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&dir);
            end_63__
        }
    });
}

#[test]
fn bounded_mt_blake3_wave_folding_parallel_barrier_classification_and_redirected_sha_256_stdin_stream_cleanly()
 {
    rt::testing::check(|| {
        {
            let _layer_94 = rt::sys::SystemFs::provide();
            let _layer_95 = rt::sys::SystemEnv::provide();
            let _layer_96 = rt::sys::SystemProcess::provide();

            let dir: Str = fresh_dir("r2_guards")?;
            let end_76__ = 'defer_76: {
                let dfd: DirFd = match rt::DirFd::open_dir(&dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_76 Err(e.into()),
                };
                let mut dfd_scope = Scoped::new(dfd, rt::DirFd::close_quiet);
                let dfd = &mut *dfd_scope;
                // 1. Multi-wave MT BLAKE3 folding across exact/odd/partial wave counts (up to 5 tiles + 13 B).
                assert_eq!(MT_WAVE_TILES, 256);
                let big_len: u64 = 5 * B3_TILE_BYTES + 13;
                let big: Vec<u8> = pattern(big_len);
                let bv = &big[..];
                let mut buf: Bytes = Bytes::with_capacity(READ_CHUNK as usize);
                let wpath: Str = rt::text(&[&dir, &"/wave.bin"]);
                if is_posix_fast() {
                    for &sz in [
                        3 * B3_TILE_BYTES,
                        4 * B3_TILE_BYTES,
                        4 * B3_TILE_BYTES + 1,
                        5 * B3_TILE_BYTES,
                        5 * B3_TILE_BYTES + 13,
                    ]
                    .iter()
                    {
                        let mut sub: Vec<u8> = Vec::with_capacity(sz as usize);
                        for k in 0..sz {
                            sub.push(bv[k as usize]);
                        }
                        match rt::sys::fs::write(&wpath, &sub) {
                            Ok(v) => v,
                            Err(e) => break 'defer_76 Err(e.into()),
                        };
                        let want: Str = rt::enc::hex_32(rt::hash::blake3(&bv[..sz as usize]));
                        let fd: Fd = match dfd.open_at_bytes(b"wave.bin", rt::os::O_RDONLY, 0) {
                            Ok(v) => v,
                            Err(e) => break 'defer_76 Err(e.into()),
                        };
                        {
                            let raw: i32 = fd.raw;
                            let c0: [u32; 8] =
                                rt::hash::blake3_subtree_cv(&bv[..B3_TILE_BYTES as usize], 0);
                            assert!(matches!(
                                try_blake3_par_fd(raw, sz, 4, 0, false, [0u32; 8], &mut buf),
                                None
                            ));
                            for &wt in [1u64, 2u64, 3u64, 4u64].iter() {
                                if let Some(d0) =
                                    try_blake3_par_fd(raw, sz, 4, wt, false, [0u32; 8], &mut buf)
                                {
                                    assert_eq!(&*rt::enc::hex_32(d0), &*want);
                                } else {
                                    assert!(false);
                                }
                                if let Some(d1) =
                                    try_blake3_par_fd(raw, sz, 4, wt, true, c0, &mut buf)
                                {
                                    assert_eq!(&*rt::enc::hex_32(d1), &*want);
                                } else {
                                    assert!(false);
                                }
                            }
                        }
                        {
                            let _ = rt::os::close(fd);
                        }
                    }
                    // 2. Redirected regular-file stdin (SHA-256 >= MMAP_MIN streams through EOF; no mmap).
                    let s_len: u64 = MMAP_MIN + 12345;
                    let s_ref: Vec<u8> = pattern(s_len);
                    let sv = &s_ref[..];
                    match rt::sys::fs::write(&rt::text(&[&dir, &"/stdin.bin"]), &pattern(s_len)) {
                        Ok(v) => v,
                        Err(e) => break 'defer_76 Err(e.into()),
                    };
                    let want_sha0: Str = rt::enc::hex_32(rt::crypto::sha256(sv));
                    let want_sha13: Str =
                        rt::enc::hex_32(rt::crypto::sha256(&sv[13..s_len as usize]));
                    let rcfg: RunCfg = RunCfg {
                        native_stdin: true,
                        parallel: true,
                    };
                    let sfd0: Fd = match dfd.open_at_bytes(b"stdin.bin", rt::os::O_RDONLY, 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_76 Err(e.into()),
                    };
                    let end_81__: rt::Flow<
                        _,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_81: {
                        rt::Flow::Value({
                            assert_eq!(
                                &*rt::enc::hex_32(
                                    match digest_stdin_fd(sfd0.raw, Alg::Sha256, &mut buf, rcfg) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_81 rt::Flow::Return(Err(e.into())),
                                    }
                                ),
                                &*want_sha0
                            );
                            assert_eq!(
                                match sfd0.lseek(0, rt::os::SEEK_CUR) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_81 rt::Flow::Return(Err(e.into())),
                                },
                                s_len
                            );
                            let _ = match sfd0.lseek(13, rt::os::SEEK_SET) {
                                Ok(v) => v,
                                Err(e) => break 'defer_81 rt::Flow::Return(Err(e.into())),
                            };
                            assert_eq!(
                                &*rt::enc::hex_32(
                                    match digest_stdin_fd(sfd0.raw, Alg::Sha256, &mut buf, rcfg) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_81 rt::Flow::Return(Err(e.into())),
                                    }
                                ),
                                &*want_sha13
                            );
                            assert_eq!(
                                match sfd0.lseek(0, rt::os::SEEK_CUR) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_81 rt::Flow::Return(Err(e.into())),
                                },
                                s_len
                            );
                            // Redirected BLAKE3 stdin >= B3_PAR_MIN (2 MiB) advances cursor to size.
                            let b_len: u64 = B3_PAR_MIN + 77;
                            let b_ref: Vec<u8> = pattern(b_len);
                            let b_want: Str = rt::enc::hex_32(rt::hash::blake3(&b_ref));
                            match rt::sys::fs::write(
                                &rt::text(&[&dir, &"/stdin_b3.bin"]),
                                &pattern(b_len),
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_81 rt::Flow::Return(Err(e.into())),
                            };
                            let bfd: Fd =
                                match dfd.open_at_bytes(b"stdin_b3.bin", rt::os::O_RDONLY, 0) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_81 rt::Flow::Return(Err(e.into())),
                                };
                            let end_82__: rt::Flow<
                                _,
                                _,
                                std::convert::Infallible,
                                std::convert::Infallible,
                            > = 'defer_82: {
                                rt::Flow::Value({
                                    assert_eq!(
                                        &*rt::enc::hex_32(
                                            match digest_stdin_fd(
                                                bfd.raw,
                                                Alg::Blake3,
                                                &mut buf,
                                                rcfg
                                            ) {
                                                Ok(v) => v,
                                                Err(e) =>
                                                    break 'defer_82 rt::Flow::Return(Err(e.into())),
                                            }
                                        ),
                                        &*b_want
                                    );
                                    assert_eq!(
                                        match bfd.lseek(0, rt::os::SEEK_CUR) {
                                            Ok(v) => v,
                                            Err(e) =>
                                                break 'defer_82 rt::Flow::Return(Err(e.into())),
                                        },
                                        b_len
                                    );
                                    // Concurrent append after initial fill_raw_fd is still hashed to EOF (not capped at initial size).
                                    let _ = match sfd0.lseek(0, rt::os::SEEK_SET) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_82 rt::Flow::Return(Err(e.into())),
                                    };
                                    assert!(
                                        !(match fill_raw_fd(
                                            sfd0.raw, &mut buf, READ_CHUNK, "<stdin>"
                                        ) {
                                            Ok(v) => v,
                                            Err(e) =>
                                                break 'defer_82 rt::Flow::Return(Err(e.into())),
                                        })
                                    );
                                    let afd: Fd = match dfd.open_at_bytes(
                                        b"stdin.bin",
                                        rt::os::O_WRONLY,
                                        0,
                                    ) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_82 rt::Flow::Return(Err(e.into())),
                                    };
                                    let end_83__: rt::Flow<
                                        _,
                                        _,
                                        std::convert::Infallible,
                                        std::convert::Infallible,
                                    > = 'defer_83: {
                                        rt::Flow::Value({
                                            let _ = match afd.lseek(0, rt::os::SEEK_END) {
                                                Ok(v) => v,
                                                Err(e) => {
                                                    break 'defer_83 rt::Flow::Return(
                                                        Err(e.into()),
                                                    );
                                                }
                                            };
                                            match rt::sys::fs::write_all(afd, b"\x01\x02\x03\x04") {
                                                Ok(v) => v,
                                                Err(e) => {
                                                    break 'defer_83 rt::Flow::Return(
                                                        Err(e.into()),
                                                    );
                                                }
                                            };
                                            let mut grown_ref: Vec<u8> = pattern(s_len);
                                            grown_ref.push(1);
                                            grown_ref.push(2);
                                            grown_ref.push(3);
                                            grown_ref.push(4);
                                            assert_eq!(
                                                &*rt::enc::hex_32(
                                                    match digest_raw_stream(
                                                        sfd0.raw,
                                                        Alg::Sha256,
                                                        true,
                                                        &mut buf,
                                                        "<stdin>"
                                                    ) {
                                                        Ok(v) => v,
                                                        Err(e) =>
                                                            break 'defer_83 rt::Flow::Return(Err(
                                                                e.into()
                                                            )),
                                                    }
                                                ),
                                                &*rt::enc::hex_32(rt::crypto::sha256(&grown_ref))
                                            );
                                            // 3. is_par_reg_file classification & live duplicate FIFO barrier inside >= 32-entry batch.
                                            match rt::sys::fs::write(
                                                &rt::text(&[&dir, &"/reg.txt"]),
                                                &"ok".as_bytes().to_vec(),
                                            ) {
                                                Ok(v) => v,
                                                Err(e) => {
                                                    break 'defer_83 rt::Flow::Return(
                                                        Err(e.into()),
                                                    );
                                                }
                                            };
                                            match rt::sys::fs::create_dir(&rt::text(&[
                                                &dir, &"/sub",
                                            ])) {
                                                Ok(v) => v,
                                                Err(e) => {
                                                    break 'defer_83 rt::Flow::Return(
                                                        Err(e.into()),
                                                    );
                                                }
                                            };
                                            match rt::sys::fs::symlink(
                                                &rt::text(&[&dir, &"/reg.txt"]),
                                                &rt::text(&[&dir, &"/link_reg"]),
                                            ) {
                                                Ok(v) => v,
                                                Err(e) => {
                                                    break 'defer_83 rt::Flow::Return(
                                                        Err(e.into()),
                                                    );
                                                }
                                            };
                                            match rt::sys::fs::symlink(
                                                "/dev/null",
                                                &rt::text(&[&dir, &"/link_null"]),
                                            ) {
                                                Ok(v) => v,
                                                Err(e) => {
                                                    break 'defer_83 rt::Flow::Return(
                                                        Err(e.into()),
                                                    );
                                                }
                                            };
                                            assert!(is_par_reg_file(dfd, b"reg.txt"));
                                            assert!(is_par_reg_file(dfd, b"link_reg"));
                                            assert!(!is_par_reg_file(dfd, b"sub"));
                                            assert!(!is_par_reg_file(dfd, b"missing"));
                                            assert!(!is_par_reg_file(dfd, b"-"));
                                            assert!(!is_par_reg_file(dfd, b"/dev/stdin"));
                                            assert!(!is_par_reg_file(dfd, b"/dev/fd/0"));
                                            assert!(!is_par_reg_file(dfd, b"/proc/self/fd/0"));
                                            assert!(!is_par_reg_file(
                                                dfd,
                                                b"/proc/thread-self/fd/0"
                                            ));
                                            assert!(!is_par_reg_file(dfd, b"/dev/null"));
                                            assert!(!is_par_reg_file(dfd, b"link_null"));
                                            let fifo: Str = rt::text(&[&dir, &"/p.fifo"]);
                                            let mut mk: Command = rt::sys::command("mkfifo");
                                            rt::sys::arg(&mut mk, &fifo);
                                            let mk_ok: bool = match 'try_84: {
                                                let _o: Output = match rt::sys::process::run(&mk) {
                                                    Ok(v) => v,
                                                    Err(e) => break 'try_84 Err(e),
                                                };
                                                Ok(true)
                                            } {
                                                Ok(v) => v,
                                                Err(rt::OneOf2::A(IoError { .. })) => false,
                                                Err(rt::OneOf2::B(Nonzero { .. })) => false,
                                            };
                                            if mk_ok {
                                                match rt::sys::fs::symlink(
                                                    &fifo,
                                                    &rt::text(&[&dir, &"/link_fifo"]),
                                                ) {
                                                    Ok(v) => v,
                                                    Err(e) => {
                                                        break 'defer_83 rt::Flow::Return(Err(
                                                            e.into()
                                                        ));
                                                    }
                                                };
                                                assert!(!is_par_reg_file(dfd, b"p.fifo"));
                                                assert!(!is_par_reg_file(dfd, b"link_fifo"));
                                                // 36 entries: r0, p.fifo, r2..r33 (32-file parallel run), p.fifo, r35.
                                                for i in 0..36u64 {
                                                    if i != 1 && i != 34 {
                                                        match rt::sys::fs::write(
                                                            &rt::text(&[&dir, &"/r", &i, &".txt"]),
                                                            &rt::text(&[&"v", &i])
                                                                .as_bytes()
                                                                .to_vec(),
                                                        ) {
                                                            Ok(v) => v,
                                                            Err(e) => {
                                                                break 'defer_83 rt::Flow::Return(
                                                                    Err(e.into()),
                                                                );
                                                            }
                                                        };
                                                    }
                                                }
                                                let mut wr: Command = rt::sys::command("/bin/sh");
                                                rt::sys::arg(&mut wr, "-c");
                                                rt::sys::arg(
                                                    &mut wr,
                                                    &rt::text(&[
                                                        &"( (printf 'first-payload' > '",
                                                        &fifo,
                                                        &"'; sleep 0.1; printf 'second-payload' > '",
                                                        &fifo,
                                                        &"') </dev/null >/dev/null 2>&1 & )",
                                                    ]),
                                                );
                                                let _ = match rt::sys::process::run_status(&wr) {
                                                    Ok(v) => v,
                                                    Err(e) => {
                                                        break 'defer_83 rt::Flow::Return(Err(
                                                            e.into()
                                                        ));
                                                    }
                                                };
                                                let h1: Str = sha_hex("first-payload");
                                                let h2: Str = sha_hex("second-payload");
                                                let mut fargs: Vec<Bytes> = Vec::new();
                                                fargs.push(bytes_from_slice(b"--sha256"));
                                                let mut want_out: Bytes = Bytes::new();
                                                for i in 0..36u64 {
                                                    if i == 1 {
                                                        fargs.push(bytes_from_slice(b"p.fifo"));
                                                        rt::push_bytes(
                                                            &mut want_out,
                                                            rt::text(&[&h1, &"  p.fifo\n"])
                                                                .as_bytes(),
                                                        );
                                                    } else if i == 34 {
                                                        fargs.push(bytes_from_slice(b"p.fifo"));
                                                        rt::push_bytes(
                                                            &mut want_out,
                                                            rt::text(&[&h2, &"  p.fifo\n"])
                                                                .as_bytes(),
                                                        );
                                                    } else {
                                                        let hi: Str =
                                                            sha_hex(&rt::text(&[&"v", &i]));
                                                        fargs.push(bytes_from_slice(
                                                            rt::text(&[&"r", &i, &".txt"])
                                                                .as_bytes(),
                                                        ));
                                                        rt::push_bytes(
                                                            &mut want_out,
                                                            rt::text(&[&hi, &"  r", &i, &".txt\n"])
                                                                .as_bytes(),
                                                        );
                                                    }
                                                }
                                                let want_str: Str = match bytes_to_str(&want_out) {
                                                    Ok(v) => v,
                                                    Err(e) => {
                                                        break 'defer_83 rt::Flow::Return(Err(
                                                            e.into()
                                                        ));
                                                    }
                                                };
                                                let got_out: Str = {
                                                    let _layer_87 =
                                                        rt::sys::stdio::Capture::provide();

                                                    assert_eq!(
                                                        exec_raw_words_cfg(
                                                            dfd,
                                                            &fargs,
                                                            RunCfg {
                                                                native_stdin: false,
                                                                parallel: true
                                                            }
                                                        ),
                                                        0
                                                    );
                                                    match rt::sys::stdio::Capture::stdout_text() {
                                                        Ok(v) => v,
                                                        Err(e) => {
                                                            break 'defer_83 rt::Flow::Return(Err(
                                                                e.into(),
                                                            ));
                                                        }
                                                    }
                                                };
                                                assert_eq!(&*got_out, &*want_str);
                                                match rt::sys::fs::write(
                                                    &rt::text(&[&dir, &"/fifo.sha"]),
                                                    &want_out,
                                                ) {
                                                    Ok(v) => v,
                                                    Err(e) => {
                                                        break 'defer_83 rt::Flow::Return(Err(
                                                            e.into()
                                                        ));
                                                    }
                                                };
                                                let mut wr2: Command = rt::sys::command("/bin/sh");
                                                rt::sys::arg(&mut wr2, "-c");
                                                rt::sys::arg(
                                                    &mut wr2,
                                                    &rt::text(&[
                                                        &"( (printf 'first-payload' > '",
                                                        &fifo,
                                                        &"'; sleep 0.1; printf 'second-payload' > '",
                                                        &fifo,
                                                        &"') </dev/null >/dev/null 2>&1 & )",
                                                    ]),
                                                );
                                                let _ = match rt::sys::process::run_status(&wr2) {
                                                    Ok(v) => v,
                                                    Err(e) => {
                                                        break 'defer_83 rt::Flow::Return(Err(
                                                            e.into()
                                                        ));
                                                    }
                                                };
                                                let mut cargs: Vec<Bytes> = Vec::new();
                                                cargs.push(bytes_from_slice(b"--sha256"));
                                                cargs.push(bytes_from_slice(b"-c"));
                                                cargs.push(bytes_from_slice(b"fifo.sha"));
                                                let got_chk: Str = {
                                                    let _layer_88 =
                                                        rt::sys::stdio::Capture::provide();

                                                    assert_eq!(
                                                        exec_raw_words_cfg(
                                                            dfd,
                                                            &cargs,
                                                            RunCfg {
                                                                native_stdin: false,
                                                                parallel: true
                                                            }
                                                        ),
                                                        0
                                                    );
                                                    match rt::sys::stdio::Capture::stdout_text() {
                                                        Ok(v) => v,
                                                        Err(e) => {
                                                            break 'defer_83 rt::Flow::Return(Err(
                                                                e.into(),
                                                            ));
                                                        }
                                                    }
                                                };
                                                assert!(got_chk.contains("p.fifo: OK\n"));
                                                // 4. digest_posix_reg_only (non-blocking on FIFO/dir, Some on regular), 32-reg + FIFO + 32-reg, and -c flush before - / escaped FIFO.
                                                let scfg: RunCfg = RunCfg {
                                                    native_stdin: false,
                                                    parallel: false,
                                                };
                                                assert!(matches!(
                                                    match digest_posix_reg_only(
                                                        dfd,
                                                        b"p.fifo",
                                                        Alg::Sha256,
                                                        &mut buf,
                                                        scfg
                                                    ) {
                                                        Ok(v) => v,
                                                        Err(e) =>
                                                            break 'defer_83 rt::Flow::Return(Err(
                                                                e.into()
                                                            )),
                                                    },
                                                    None
                                                ));
                                                assert!(matches!(
                                                    match digest_posix_reg_only(
                                                        dfd,
                                                        b"link_fifo",
                                                        Alg::Sha256,
                                                        &mut buf,
                                                        scfg
                                                    ) {
                                                        Ok(v) => v,
                                                        Err(e) =>
                                                            break 'defer_83 rt::Flow::Return(Err(
                                                                e.into()
                                                            )),
                                                    },
                                                    None
                                                ));
                                                assert!(matches!(
                                                    match digest_posix_reg_only(
                                                        dfd,
                                                        b"sub",
                                                        Alg::Sha256,
                                                        &mut buf,
                                                        scfg
                                                    ) {
                                                        Ok(v) => v,
                                                        Err(e) =>
                                                            break 'defer_83 rt::Flow::Return(Err(
                                                                e.into()
                                                            )),
                                                    },
                                                    None
                                                ));
                                                let hok: Str = sha_hex("ok");
                                                if let Some(dr) = match digest_posix_reg_only(
                                                    dfd,
                                                    b"reg.txt",
                                                    Alg::Sha256,
                                                    &mut buf,
                                                    scfg,
                                                ) {
                                                    Ok(v) => v,
                                                    Err(e) => {
                                                        break 'defer_83 rt::Flow::Return(Err(
                                                            e.into()
                                                        ));
                                                    }
                                                } {
                                                    assert_eq!(&*rt::enc::hex_32(dr), &*hok);
                                                } else {
                                                    assert!(false);
                                                }
                                                if let Some(dm) = match digest_posix_reg_only(
                                                    dfd,
                                                    b"stdin.bin",
                                                    Alg::Sha256,
                                                    &mut buf,
                                                    scfg,
                                                ) {
                                                    Ok(v) => v,
                                                    Err(e) => {
                                                        break 'defer_83 rt::Flow::Return(Err(
                                                            e.into()
                                                        ));
                                                    }
                                                } {
                                                    assert_eq!(
                                                        &*rt::enc::hex_32(dm),
                                                        &*rt::enc::hex_32(rt::crypto::sha256(
                                                            &grown_ref
                                                        ))
                                                    );
                                                } else {
                                                    assert!(false);
                                                }
                                                for i in 36..66u64 {
                                                    match rt::sys::fs::write(
                                                        &rt::text(&[&dir, &"/r", &i, &".txt"]),
                                                        &rt::text(&[&"v", &i]).as_bytes().to_vec(),
                                                    ) {
                                                        Ok(v) => v,
                                                        Err(e) => {
                                                            break 'defer_83 rt::Flow::Return(Err(
                                                                e.into(),
                                                            ));
                                                        }
                                                    };
                                                }
                                                let mut wr3: Command = rt::sys::command("/bin/sh");
                                                rt::sys::arg(&mut wr3, "-c");
                                                rt::sys::arg(
                                                    &mut wr3,
                                                    &rt::text(&[
                                                        &"( (printf 'first-payload' > '",
                                                        &fifo,
                                                        &"') </dev/null >/dev/null 2>&1 & )",
                                                    ]),
                                                );
                                                let _ = match rt::sys::process::run_status(&wr3) {
                                                    Ok(v) => v,
                                                    Err(e) => {
                                                        break 'defer_83 rt::Flow::Return(Err(
                                                            e.into()
                                                        ));
                                                    }
                                                };
                                                let mut b_args: Vec<Bytes> = Vec::new();
                                                b_args.push(bytes_from_slice(b"--sha256"));
                                                let mut b_want: Bytes = Bytes::new();
                                                let mut mix: Bytes = Bytes::new();
                                                for i in 2..34u64 {
                                                    let nm: Str = rt::text(&[&"r", &i, &".txt"]);
                                                    let hi: Str = sha_hex(&rt::text(&[&"v", &i]));
                                                    b_args.push(bytes_from_slice(nm.as_bytes()));
                                                    rt::push_bytes(
                                                        &mut b_want,
                                                        rt::text(&[&hi, &"  ", &nm, &"\n"])
                                                            .as_bytes(),
                                                    );
                                                    rt::push_bytes(
                                                        &mut mix,
                                                        rt::text(&[&hi, &"  ", &nm, &"\n"])
                                                            .as_bytes(),
                                                    );
                                                }
                                                b_args.push(bytes_from_slice(b"p.fifo"));
                                                rt::push_bytes(
                                                    &mut b_want,
                                                    rt::text(&[&h1, &"  p.fifo\n"]).as_bytes(),
                                                );
                                                for i in 36..66u64 {
                                                    let nm: Str = rt::text(&[&"r", &i, &".txt"]);
                                                    let hi: Str = sha_hex(&rt::text(&[&"v", &i]));
                                                    b_args.push(bytes_from_slice(nm.as_bytes()));
                                                    rt::push_bytes(
                                                        &mut b_want,
                                                        rt::text(&[&hi, &"  ", &nm, &"\n"])
                                                            .as_bytes(),
                                                    );
                                                }
                                                b_args.push(bytes_from_slice(b"reg.txt"));
                                                rt::push_bytes(
                                                    &mut b_want,
                                                    rt::text(&[&hok, &"  reg.txt\n"]).as_bytes(),
                                                );
                                                b_args.push(bytes_from_slice(b"link_reg"));
                                                rt::push_bytes(
                                                    &mut b_want,
                                                    rt::text(&[&hok, &"  link_reg\n"]).as_bytes(),
                                                );
                                                let got_b: Str = {
                                                    let _layer_92 =
                                                        rt::sys::stdio::Capture::provide();

                                                    assert_eq!(
                                                        exec_raw_words_cfg(
                                                            dfd,
                                                            &b_args,
                                                            RunCfg {
                                                                native_stdin: false,
                                                                parallel: true
                                                            }
                                                        ),
                                                        0
                                                    );
                                                    match rt::sys::stdio::Capture::stdout_text() {
                                                        Ok(v) => v,
                                                        Err(e) => {
                                                            break 'defer_83 rt::Flow::Return(Err(
                                                                e.into(),
                                                            ));
                                                        }
                                                    }
                                                };
                                                assert_eq!(
                                                    &*got_b,
                                                    &*(match bytes_to_str(&b_want) {
                                                        Ok(v) => v,
                                                        Err(e) =>
                                                            break 'defer_83 rt::Flow::Return(Err(
                                                                e.into()
                                                            )),
                                                    })
                                                );
                                                let mut wr4: Command = rt::sys::command("/bin/sh");
                                                rt::sys::arg(&mut wr4, "-c");
                                                rt::sys::arg(
                                                    &mut wr4,
                                                    &rt::text(&[
                                                        &"( (printf 'second-payload' > '",
                                                        &fifo,
                                                        &"') </dev/null >/dev/null 2>&1 & )",
                                                    ]),
                                                );
                                                let _ = match rt::sys::process::run_status(&wr4) {
                                                    Ok(v) => v,
                                                    Err(e) => {
                                                        break 'defer_83 rt::Flow::Return(Err(
                                                            e.into()
                                                        ));
                                                    }
                                                };
                                                let hin: Str = sha_hex("stdin-ok");
                                                rt::push_bytes(
                                                    &mut mix,
                                                    rt::text(&[
                                                        &hin,
                                                        &"  -\n\\",
                                                        &h2,
                                                        &"  p.fifo\n",
                                                    ])
                                                    .as_bytes(),
                                                );
                                                match rt::sys::fs::write(
                                                    &rt::text(&[&dir, &"/mix.sha"]),
                                                    &mix,
                                                ) {
                                                    Ok(v) => v,
                                                    Err(e) => {
                                                        break 'defer_83 rt::Flow::Return(Err(
                                                            e.into()
                                                        ));
                                                    }
                                                };
                                                let mut margs: Vec<Bytes> = Vec::new();
                                                margs.push(bytes_from_slice(b"--sha256"));
                                                margs.push(bytes_from_slice(b"-c"));
                                                margs.push(bytes_from_slice(b"mix.sha"));
                                                let got_mix: Str = {
                                                    let _layer_93 =
                                                        rt::sys::stdio::Capture::provide();

                                                    rt::sys::stdio::Capture::feed_text("stdin-ok");
                                                    assert_eq!(
                                                        exec_raw_words_cfg(
                                                            dfd,
                                                            &margs,
                                                            RunCfg {
                                                                native_stdin: false,
                                                                parallel: true
                                                            }
                                                        ),
                                                        0
                                                    );
                                                    match rt::sys::stdio::Capture::stdout_text() {
                                                        Ok(v) => v,
                                                        Err(e) => {
                                                            break 'defer_83 rt::Flow::Return(Err(
                                                                e.into(),
                                                            ));
                                                        }
                                                    }
                                                };
                                                assert!(
                                                    got_mix.contains(
                                                        "r33.txt: OK\n-: OK\np.fifo: OK\n"
                                                    )
                                                );
                                            }
                                        })
                                    };
                                    {
                                        let _ = rt::os::close(afd);
                                    }
                                    match end_83__ {
                                        rt::Flow::Value(()) => {}
                                        rt::Flow::Return(v) => break 'defer_82 rt::Flow::Return(v),
                                    }
                                })
                            };
                            {
                                let _ = rt::os::close(bfd);
                            }
                            match end_82__ {
                                rt::Flow::Value(()) => {}
                                rt::Flow::Return(v) => break 'defer_81 rt::Flow::Return(v),
                            }
                        })
                    };
                    {
                        let _ = rt::os::close(sfd0);
                    }
                    match end_81__ {
                        rt::Flow::Value(()) => {}
                        rt::Flow::Return(v) => break 'defer_76 v,
                    }
                };
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&dir);
            end_76__
        }
    });
}

#[test]
fn parallel_blake3_digest_posix_stat_fd_honors_cursor_offset_and_advances_to_eof() {
    rt::testing::check(|| {
        {
            let _layer_101 = rt::sys::SystemFs::provide();
            let _layer_102 = rt::sys::SystemEnv::provide();
            let _layer_103 = rt::sys::stdio::Null::provide();

            let dir: Str = fresh_dir("b3_cursor")?;
            let end_97__ = 'defer_97: {
                let dfd: DirFd = match rt::DirFd::open_dir(&dir) {
                    Ok(v) => v,
                    Err(e) => break 'defer_97 Err(e.into()),
                };
                let mut dfd_scope = Scoped::new(dfd, rt::DirFd::close_quiet);
                let dfd = &mut *dfd_scope;
                let sz: u64 = B3_PAR_MIN + 77;
                let off: u64 = 1024;
                let data: Vec<u8> = pattern(sz);
                let dv = &data[..];
                let want0: [u8; 32] = rt::hash::blake3(dv);
                let want_off: [u8; 32] = rt::hash::blake3(&dv[off as usize..sz as usize]);
                assert!(!digests_equal(want0, want_off));
                assert!(sz >= MMAP_MIN);
                let want_off_hex: Str = rt::enc::hex_32(want_off);
                let sha0: [u8; 32] = rt::crypto::sha256(dv);
                match rt::sys::fs::write(&rt::text(&[&dir, &"/big.bin"]), &pattern(sz)) {
                    Ok(v) => v,
                    Err(e) => break 'defer_97 Err(e.into()),
                };
                let pcfg: RunCfg = RunCfg {
                    native_stdin: false,
                    parallel: true,
                };
                let mut buf: Bytes = Bytes::with_capacity(READ_CHUNK as usize);
                assert!(matches!(
                    verify_raw_path(dfd, b"big.bin", want0, Alg::Blake3, pcfg, &mut buf),
                    CheckOutcome::Ok
                ));
                assert!(matches!(
                    verify_raw_path(dfd, b"big.bin", sha0, Alg::Sha256, pcfg, &mut buf),
                    CheckOutcome::Ok
                ));
                if is_posix_fast() {
                    let fd: Fd = match dfd.open_at_bytes(b"big.bin", rt::os::O_RDONLY, 0) {
                        Ok(v) => v,
                        Err(e) => break 'defer_97 Err(e.into()),
                    };
                    let end_98__: rt::Flow<
                        _,
                        _,
                        std::convert::Infallible,
                        std::convert::Infallible,
                    > = 'defer_98: {
                        rt::Flow::Value({
                            let st: CStat = match fd.fstat() {
                                Ok(v) => v,
                                Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                            };
                            // Both parallel BLAKE3 and mmap SHA-256 honor SEEK_CUR and advance the cursor to EOF.
                            for &alg in [Alg::Blake3, Alg::Sha256].iter() {
                                let w0: Str = rt::enc::hex_32(digest_slice(alg, dv));
                                let w_off: Str = rt::enc::hex_32(digest_slice(
                                    alg,
                                    &dv[off as usize..sz as usize],
                                ));
                                let w_empty: Str = rt::enc::hex_32(digest_slice(alg, b""));
                                assert!(w0 != w_off && w_off != w_empty);
                                // Offset 0 (unprobed and probed): matches full digest and advances cursor to EOF.
                                let _ = match fd.lseek(0, rt::os::SEEK_SET) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                                };
                                assert_eq!(
                                    &*rt::enc::hex_32(
                                        match digest_posix_stat_fd(
                                            fd, st, alg, &mut buf, false, pcfg
                                        ) {
                                            Ok(v) => v,
                                            Err(e) =>
                                                break 'defer_98 rt::Flow::Return(Err(e.into())),
                                        }
                                    ),
                                    &*w0
                                );
                                assert_eq!(
                                    match fd.lseek(0, rt::os::SEEK_CUR) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                                    },
                                    sz
                                );
                                let _ = match fd.lseek(0, rt::os::SEEK_SET) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                                };
                                assert!(
                                    !(match fill_raw_fd(fd.raw, &mut buf, READ_CHUNK, "") {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                                    })
                                );
                                assert_eq!(
                                    &*rt::enc::hex_32(
                                        match digest_posix_stat_fd(
                                            fd, st, alg, &mut buf, true, pcfg
                                        ) {
                                            Ok(v) => v,
                                            Err(e) =>
                                                break 'defer_98 rt::Flow::Return(Err(e.into())),
                                        }
                                    ),
                                    &*w0
                                );
                                assert_eq!(
                                    match fd.lseek(0, rt::os::SEEK_CUR) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                                    },
                                    sz
                                );
                                // Nonzero offset (unprobed and probed): streams tail without rewinding and hits EOF.
                                let _ = match fd.lseek(off as i64, rt::os::SEEK_SET) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                                };
                                assert_eq!(
                                    &*rt::enc::hex_32(
                                        match digest_posix_stat_fd(
                                            fd, st, alg, &mut buf, false, pcfg
                                        ) {
                                            Ok(v) => v,
                                            Err(e) =>
                                                break 'defer_98 rt::Flow::Return(Err(e.into())),
                                        }
                                    ),
                                    &*w_off
                                );
                                assert_eq!(
                                    match fd.lseek(0, rt::os::SEEK_CUR) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                                    },
                                    sz
                                );
                                let _ = match fd.lseek(off as i64, rt::os::SEEK_SET) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                                };
                                assert!(
                                    !(match fill_raw_fd(fd.raw, &mut buf, READ_CHUNK, "") {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                                    })
                                );
                                assert_eq!(
                                    &*rt::enc::hex_32(
                                        match digest_posix_stat_fd(
                                            fd, st, alg, &mut buf, true, pcfg
                                        ) {
                                            Ok(v) => v,
                                            Err(e) =>
                                                break 'defer_98 rt::Flow::Return(Err(e.into())),
                                        }
                                    ),
                                    &*w_off
                                );
                                assert_eq!(
                                    match fd.lseek(0, rt::os::SEEK_CUR) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                                    },
                                    sz
                                );
                                // At EOF and past EOF (unprobed): hashes empty tail without rewinding.
                                assert_eq!(
                                    &*rt::enc::hex_32(
                                        match digest_posix_stat_fd(
                                            fd, st, alg, &mut buf, false, pcfg
                                        ) {
                                            Ok(v) => v,
                                            Err(e) =>
                                                break 'defer_98 rt::Flow::Return(Err(e.into())),
                                        }
                                    ),
                                    &*w_empty
                                );
                                assert_eq!(
                                    match fd.lseek(0, rt::os::SEEK_CUR) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                                    },
                                    sz
                                );
                                let past: u64 = sz + 13;
                                let _ = match fd.lseek(past as i64, rt::os::SEEK_SET) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                                };
                                assert_eq!(
                                    &*rt::enc::hex_32(
                                        match digest_posix_stat_fd(
                                            fd, st, alg, &mut buf, false, pcfg
                                        ) {
                                            Ok(v) => v,
                                            Err(e) =>
                                                break 'defer_98 rt::Flow::Return(Err(e.into())),
                                        }
                                    ),
                                    &*w_empty
                                );
                                assert_eq!(
                                    match fd.lseek(0, rt::os::SEEK_CUR) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                                    },
                                    past
                                );
                            }
                            // Direct check that the SHA-256 mmap fast path fires on matching cursor and skips otherwise.
                            let _ = match fd.lseek(off as i64, rt::os::SEEK_SET) {
                                Ok(v) => v,
                                Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                            };
                            assert!(matches!(
                                match try_sha256_mapped_fd(fd, sz as i64, 0, "") {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                                },
                                None
                            ));
                            assert_eq!(
                                match fd.lseek(0, rt::os::SEEK_CUR) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                                },
                                off
                            );
                            for &first_len in [0u64, READ_CHUNK].iter() {
                                let _ = match fd.lseek(first_len as i64, rt::os::SEEK_SET) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                                };
                                let Some(got) =
                                    (match try_sha256_mapped_fd(fd, sz as i64, first_len, "") {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                                    })
                                else {
                                    assert!(false);
                                    break 'defer_98 rt::Flow::Return(Ok(()));
                                };
                                assert!(digests_equal(got, sha0));
                                assert_eq!(
                                    match fd.lseek(0, rt::os::SEEK_CUR) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                                    },
                                    sz
                                );
                            }
                            // digest_stdin_fd shares the same nonzero-offset guard and EOF cursor contract.
                            let scfg: RunCfg = RunCfg {
                                native_stdin: true,
                                parallel: true,
                            };
                            let _ = match fd.lseek(off as i64, rt::os::SEEK_SET) {
                                Ok(v) => v,
                                Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                            };
                            assert_eq!(
                                &*rt::enc::hex_32(
                                    match digest_stdin_fd(fd.raw, Alg::Blake3, &mut buf, scfg) {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                                    }
                                ),
                                &*want_off_hex
                            );
                            assert_eq!(
                                match fd.lseek(0, rt::os::SEEK_CUR) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_98 rt::Flow::Return(Err(e.into())),
                                },
                                sz
                            );
                        })
                    };
                    {
                        let _ = rt::os::close(fd);
                    }
                    match end_98__ {
                        rt::Flow::Value(()) => {}
                        rt::Flow::Return(v) => break 'defer_97 v,
                    }
                };
                Ok(())
            };
            let _ = rt::sys::fs::remove_tree(&dir);
            end_97__
        }
    });
}
