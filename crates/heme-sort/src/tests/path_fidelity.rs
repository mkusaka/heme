//! `cli_path_fidelity_tests.blood`.
use super::*;
use std::os::unix::ffi::OsStrExt;

fn raw(args: &[&[u8]]) -> Vec<OsString> {
    args.iter()
        .map(|a| OsString::from_vec(a.to_vec()))
        .collect()
}

fn parse_raw(args: &[&[u8]]) -> Res<Action> {
    parse(&raw(args), NOFILE, || PHYSICAL)
}

fn options_raw(args: &[&[u8]]) -> Options {
    match parse_raw(args) {
        Ok(Action::Run(o)) => *o,
        _ => panic!("{args:?}"),
    }
}

fn error(args: &[&[u8]]) -> String {
    message(parse_raw(args))
}

fn bad_utf8(arg: usize, at: usize, byte: u8) -> String {
    format!("argument {arg} is not valid UTF-8 (byte {at}: 0x{byte:02x})")
}

fn is(path: impl AsRef<Path>, want: &[u8]) -> bool {
    path.as_ref().as_os_str().as_bytes() == want
}

#[test]
fn hsort_raw_argv_preserves_non_utf8_paths_stdin_and_u_fffd_siblings() {
    let o = options_raw(&[
        b"-oout-\xff",
        "in-\u{FFFD}".as_bytes(),
        b"--",
        b"-in-\xfe",
        b"-",
    ]);
    assert!(is(o.output.as_ref().unwrap(), b"out-\xff"));
    assert_eq!(o.files.len(), 3);
    assert!(is(&o.files[0], "in-\u{FFFD}".as_bytes()) && is(&o.files[1], b"-in-\xfe"));
    assert!(crate::io::is_stdin(&o.files[2]));

    let msg = error(&[b"-k\x80"]);
    assert!(msg.starts_with("argument 1 is not valid UTF-8") && !msg.contains('\u{FFFD}'));
    assert_eq!(
        error(&[b"--help", b"--bogus", b"bad_\xff"]),
        bad_utf8(3, 4, 0xff)
    );

    // `-- -` reads standard input even next to a file `-`, and `./-` that file.
    let dir = tempfile::tempdir().unwrap();
    std::env::set_current_dir(dir.path()).unwrap();
    std::fs::write("./-", "z_file\na_file\n").unwrap();
    std::fs::write("-file", "z_flagfile\na_flagfile\n").unwrap();
    let stdin = b"z_stdin\na_stdin\n";
    assert_runs(&["--", "-"], stdin, b"a_stdin\nz_stdin\n");
    assert_runs(&["./-"], stdin, b"a_file\nz_file\n");
    assert_runs(&["--", "./-"], stdin, b"a_file\nz_file\n");
    assert_runs(&["--", "-file"], b"", b"a_flagfile\nz_flagfile\n");

    // File systems of other systems may refuse such names.
    if !cfg!(target_os = "linux") {
        return;
    }
    let path = |name: &[u8]| dir.path().join(OsString::from_vec(name.to_vec()));
    let (fffd_in, fffd_out) = (
        path("in-\u{FFFD}".as_bytes()),
        path("out-\u{FFFD}".as_bytes()),
    );
    std::fs::write(path(b"in-\xff"), "z\na\n").unwrap();
    std::fs::write(&fffd_in, "SENTINEL_IN\n").unwrap();
    std::fs::write(&fffd_out, "SENTINEL_OUT\n").unwrap();
    let mut attached = OsString::from("-o");
    attached.push(path(b"out-\xfe"));
    assert_eq!(
        execute(&[attached, "--".into(), path(b"in-\xff").into()]),
        (0, None)
    );
    assert_eq!(std::fs::read(path(b"out-\xfe")).unwrap(), b"a\nz\n");
    assert_eq!(std::fs::read(fffd_in).unwrap(), b"SENTINEL_IN\n");
    assert_eq!(std::fs::read(fffd_out).unwrap(), b"SENTINEL_OUT\n");
}

#[test]
fn unified_raw_argv_scanner_covers_paths_separators_missing_args_repeats_and_help_version_tails() {
    for c in ["o", "k", "t", "T"] {
        let want = format!("option requires an argument -- '{c}'");
        assert_eq!(error(&[format!("-{c}").as_bytes()]), want);
    }
    for name in ["output", "key", "field-separator"] {
        let want = format!("option '--{name}' requires an argument");
        assert_eq!(error(&[format!("--{name}").as_bytes()]), want);
    }
    assert_eq!(error(&[b"-nx"]), "invalid option -- 'x'");
    assert_eq!(error(&[b"-\xff"]), bad_utf8(1, 1, 0xff));

    // The first of --help and --version wins; only UTF-8 is checked after it.
    assert!(matches!(
        parse_raw(&[b"--version", b"--help"]),
        Ok(Action::Version)
    ));
    assert!(matches!(parse_raw(&[b"--help", b"-o"]), Ok(Action::Help)));
    assert!(matches!(
        parse_raw(&[b"--help", b"-c", b"-C", b"--unique=val"]),
        Ok(Action::Help)
    ));
    for (args, arg, at, byte) in [
        (&[b"--help", &b"-ta\xff"[..]][..], 2, 3, 0xff),
        (&[b"--help", b"--check=\xfe"], 2, 8, 0xfe),
        (&[b"--help", b"--unique=\xfd"], 2, 9, 0xfd),
        (&[b"--help", b"--bogus=a\xfe"], 2, 9, 0xfe),
        (&[b"--help", b"--\xff"], 2, 2, 0xff),
        (&[b"--help", b"-nx", b"bad\xff"], 3, 3, 0xff),
        (&[b"--help", b"--bogus", b"-o", b"out\xff"], 4, 3, 0xff),
    ] {
        assert_eq!(error(args), bad_utf8(arg, at, byte), "{args:?}");
    }

    let o = options_raw(&[
        b"--output=long-\xf1",
        b"-Ttmp1-\xf2",
        b"--temporary-directory=tmp2-\xf3",
        b"-T",
        b"tmp3-\xf4",
        b"-t\xff",
        b"-u",
        b"-u",
        b"--",
        b"op-\xf5",
    ]);
    assert!(o.unique && o.sep == Some(0xff));
    assert!(is(o.output.unwrap(), b"long-\xf1"));
    assert_eq!(o.temp_dirs.len(), 3);
    for (dir, want) in o
        .temp_dirs
        .iter()
        .zip([b"tmp1-\xf2", b"tmp2-\xf3", b"tmp3-\xf4"])
    {
        assert!(is(dir, want));
    }
    assert!(o.files.len() == 1 && is(&o.files[0], b"op-\xf5"));

    assert_eq!(options_raw(&[b"-t", b"\xfe"]).sep, Some(0xfe));
    assert_eq!(options_raw(&[b"-t", b"\\0"]).sep, Some(0));
    assert_eq!(error(&[b"-t", b"a\xff"]), bad_utf8(2, 1, 0xff));

    assert_eq!(error(&[b"-oa\xff", b"-oa\xff"]), "<ok>");
    assert_eq!(
        error(&[b"-oa\xff", b"-oa\xfe"]),
        "multiple output files specified"
    );
    assert_eq!(
        error(&[b"-c", b"-oout\xff"]),
        "options '-co' are incompatible"
    );
    assert_eq!(
        error(&[b"-c", b"a", b"b\xff"]),
        "extra operand 'b\\xff' not allowed with -c"
    );

    let tail: &[&[u8]] = &[
        b"--help",
        b"-o",
        b"out\xff",
        b"-Ttmp\xfe",
        b"-t\xfd",
        b"--",
        b"--bogus",
        b"file\xfc",
    ];
    assert!(matches!(parse_raw(tail), Ok(Action::Help)));
}
