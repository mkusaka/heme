//! `apps/bfzf/cli_path_fidelity_tests.blood`.
use super::bfzf::USAGE;
use super::*;
use crate::options::{spec, utf8_error};
use heme_cli::{HelpLevel, ParseError, ROOT, Shell};

/// Words of which some are not UTF-8.
fn raw<const N: usize>(args: [&[u8]; N]) -> Vec<Vec<u8>> {
    args.map(<[u8]>::to_vec).into()
}
fn run<const N: usize>(args: [&[u8]; N]) -> Ran {
    exec_raw(&raw(args), b"", None)
}
fn bad_utf8(index: usize, at: usize, byte: u8) -> String {
    format!("hfzf: argument {index} is not valid UTF-8 (byte {at}: 0x{byte:02x})\n")
}
#[track_caller]
fn refuses<const N: usize>(args: [&[u8]; N], want: &str) {
    let ran = run(args);
    assert!(ran.code == 2 && ran.stdout.is_empty(), "{ran:?}");
    assert_eq!(ran.stderr, want);
}
/// Prints something and ends well.
#[track_caller]
fn accepts<const N: usize>(args: [&[u8]; N]) -> String {
    let ran = run(args);
    assert!(ran.code == 0 && ran.stderr.is_empty(), "{ran:?}");
    ran.stdout().into()
}

#[test]
fn bfzf_raw_argv_preserves_non_utf_8_file_operands_refuses_non_utf_8_queries_flags_even_under_help_v_and_isolates_u_fffd_sibling()
 {
    let parse = |args| options::parse(&raw::<3>(args)).ok().unwrap();
    let o = parse([b"needle", b"--", b"-cand-\xff"]);
    assert!(o.query == "needle" && o.file.as_deref() == Some(b"-cand-\xff"));
    // The replacement character itself is a character like any other.
    let o = parse([
        "q-\u{fffd}".as_bytes(),
        "f-\u{fffd}".as_bytes(),
        b"--no-sort",
    ]);
    assert!(o.query == "q-\u{fffd}" && o.file.as_deref() == Some("f-\u{fffd}".as_bytes()));

    let bad_query = b"bad_query_\xff";
    refuses([bad_query], &bad_utf8(1, 10, 0xff));
    refuses([b"--help", bad_query], &bad_utf8(2, 10, 0xff));
    refuses([b"-V", bad_query], &bad_utf8(2, 10, 0xff));
    refuses(
        [b"--help", b"-f", b"needle", b"ok-\xff", b"extra-\xfe"],
        &bad_utf8(5, 6, 0xfe),
    );
    refuses([b"-f\xfe"], &bad_utf8(1, 2, 0xfe));
    // `-jf` and `-j1f` are `-j` with a value, so the query is still the operand.
    assert!(run([b"-jf", b"--help", b"\xff"]).code == 2);
    assert!(run([b"-j1f", b"--help", b"\xff"]).code == 2);
    assert!(run([b"-j", b"+4", b"abc"]).code == 2);

    // Other systems do not have such names.
    if !cfg!(target_os = "linux") {
        return;
    }
    use std::os::unix::ffi::OsStrExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(std::ffi::OsStr::from_bytes(b"list-\xff"));
    std::fs::write(&path, "alpha_needle\nbeta\n").unwrap();
    std::fs::write(dir.path().join("list-\u{fffd}"), "wrong_needle\n").unwrap();
    let found = accepts([b"needle", b"--", path.as_os_str().as_bytes()]);
    assert!(found == "alpha_needle\n");
}

#[test]
fn bfzf_help_and_version_only_count_completed_query_options_and_stop_short_clusters_at_unknown_units()
 {
    let bad = bad_utf8(2, 0, 0xff);
    // An option without its value gives no query.
    refuses([b"--help", b"\xff", b"--filter"], &bad);
    refuses([b"--help", b"\xff", b"-f"], &bad);
    refuses([b"--help", b"\xff", b"--query"], &bad);
    refuses([b"-V", b"\xff", b"--filter"], &bad);
    refuses([b"-V", b"\xff", b"-f"], &bad);
    // A letter that is no option ends the word before `f`, and so do the removed ones.
    refuses([b"--help", b"\xff", b"-xfQ"], &bad);
    refuses([b"--help", b"\xff", b"-xf"], &bad);
    refuses([b"--help", b"\xff", b"-ixfQ"], &bad);
    refuses([b"--help", b"\xff", b"-nfQ"], &bad);
    refuses([b"--help", b"\xff", b"-0fQ"], &bad);
    accepts([b"--help", b"q", b"\xff", b"-f"]);
    // With a query from an option the operand is the file.
    accepts([b"-f", b"q", b"--help", b"\xff"]);
    accepts([b"-f", b"q", b"--help", b"\xff", b"--filter"]);
    accepts([b"--help", b"--filter=", b"\xff"]);
    accepts([b"--help", b"-ifQ", b"\xff"]);
}

#[test]
fn bfzf_completions_preserves_scripts_enforces_positional_utf_8_validation_and_restricts_badutf8_detection()
 {
    let bash = spec().complete(Shell::Bash);
    let help = spec().help(ROOT, HelpLevel::Long);
    assert!(bash != help && !bash.contains("Usage: hfzf [OPTIONS]"));
    assert!(help.contains("--completions"));
    let completions = b"--completions";
    assert!(accepts([completions, b"bash"]) == bash);
    assert!(accepts([b"--completions=bash"]) == bash);
    refuses([completions, b"bash", b"\xff"], &bad_utf8(3, 0, 0xff));
    refuses([b"--completions=bash", b"\xff"], &bad_utf8(2, 0, 0xff));
    assert!(accepts([completions, b"bash", b"q", b"\xff"]) == bash);
    refuses(
        [completions, b"bash", b"q", b"\xff", b"\xfe"],
        &bad_utf8(5, 0, 0xfe),
    );
    // Words that only look like the error.
    refuses([b"--is not valid UTF-8 (byte 1)"], USAGE);
    refuses([b"--argument 1 is not valid UTF-8 (byte 0: 0xff)"], USAGE);
    refuses([completions, b"is not valid UTF-8 (byte 1)"], USAGE);
    refuses(
        [b"--completions=argument 1 is not valid UTF-8 (byte 0: 0xff)"],
        USAGE,
    );
    refuses([b"--\xff"], &bad_utf8(1, 2, 0xff));
    refuses([b"\xff"], &bad_utf8(1, 0, 0xff));
    refuses([completions, b"\xff"], &bad_utf8(2, 0, 0xff));
    refuses([b"--completions=\xff"], &bad_utf8(1, 14, 0xff));

    let error = |message: &str| {
        let message = message.to_string();
        utf8_error(ParseError::Custom { cmd: ROOT, message })
    };
    for text in [
        "argument 1 is not valid UTF-8 (byte 0: 0xff)",
        "argument 12 is not valid UTF-8 (byte 3: 0x0a)",
    ] {
        assert!(error(text).as_deref() == Some(text));
    }
    for text in [
        "argument 01 is not valid UTF-8 (byte 0: 0xff)",
        "argument 1 is not valid UTF-8 (byte 0: 0xFF)",
        "argument 1 is not valid UTF-8 (byte 0: 0xf)",
        "argument 1 is not valid UTF-8 (byte 0: 0xff) extra",
        "argument 18446744073709551616 is not valid UTF-8 (byte 0: 0x00)",
        "invalid value 'argument 1 is not valid UTF-8 (byte 0: 0xff)' for '--completions': expected bash, zsh or fish",
    ] {
        assert!(error(text).is_none(), "{text}");
    }
    let flag = ParseError::UnknownFlag {
        cmd: ROOT,
        flag: "argument 1 is not valid UTF-8 (byte 0: 0xff)".into(),
        suggestion: None,
        pass_through_tip: false,
    };
    assert!(utf8_error(flag).is_none());
}
