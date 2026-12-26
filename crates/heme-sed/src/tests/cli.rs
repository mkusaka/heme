//! Options, usage errors, and the helpers that must not allocate.
use super::tables::*;
use super::*;
use crate::fast::slice::count_lines;
use crate::fast::translit::{Shift, effective};
use crate::script::{is_blank, is_gnu_only, starts_addr};
use crate::vm::list_form;
use fast::find_literal_icase;

/// The configuration of a run.
#[track_caller]
fn config(words: &[&str]) -> Config {
    match parse_cli(words, false) {
        Ok(Command::Run(c)) => *c,
        _ => panic!("{words:?}"),
    }
}

#[track_caller]
fn assert_default_cfg(c: &Config, scripts: usize, files: usize) {
    assert!(!c.quiet && c.dialect == Dialect::Bre && c.in_place.is_none());
    assert!(!c.separate && !c.null_data && !c.unbuffered && !c.posix);
    assert_eq!(c.line_wrap, 70);
    assert_eq!((c.scripts.len(), c.files.len()), (scripts, files));
}

fn ref_list_form(b: u8) -> Vec<u8> {
    if b == b'\\' {
        return b"\\\\".to_vec();
    }
    if (b' '..=b'~').contains(&b) {
        return vec![b];
    }
    let escape = match b {
        0x07 => 'a',
        0x08 => 'b',
        b'\t' => 't',
        b'\n' => 'n',
        0x0b => 'v',
        0x0c => 'f',
        b'\r' => 'r',
        _ => return format!("\\{b:03o}").into_bytes(),
    };
    format!("\\{escape}").into_bytes()
}

#[test]
fn zero_allocation_helpers_match_scalar_references_and_enforce_allocation_budgets() {
    for b in 0..=255u8 {
        assert_eq!(budget(|| is_blank(b)), b == b' ' || b == b'\t');
        let address = b.is_ascii_digit() || b == b'$' || b == b'/' || b == b'\\';
        assert_eq!(budget(|| starts_addr(b)), address);
        let gnu = ['Q', 'T', 'R', 'W', 'F', 'z'].contains(&char::from(b));
        assert_eq!(budget(|| is_gnu_only(b)), gnu);
        let (form, len) = budget(|| list_form(b));
        assert_eq!(form[..len], ref_list_form(b));
    }
    let lines = |data: &[u8], sep| budget(|| count_lines(data, sep));
    assert_eq!(lines(b"", b'\n'), 0);
    assert_eq!(lines(b"abc", b'\n'), 1);
    assert_eq!(lines(b"a\nb\n", b'\n'), 2);
    assert_eq!(lines(b"a\nb", b'\n'), 2);
    assert_eq!(lines(b"a\x00b\x00c", 0), 3);

    let identity: [u8; 256] = std::array::from_fn(|i| i as u8);
    let upper = identity.map(|b| b.to_ascii_uppercase());
    // Finding the runs may allocate here: it happens once per `y` command, not per block.
    assert_eq!(Shift::detect(&identity), None);
    let shift = Shift {
        lo: b'a',
        span: 25,
        delta: 224,
    };
    assert_eq!(Shift::detect(&upper), Some(shift));
    let newline = usize::from(b'\n');
    assert_eq!(budget(|| effective(&identity, b'\n'))[newline], b'\n');
    let mut moved = identity;
    moved[newline] = b'X';
    let fixed = budget(|| effective(&moved, b'\n'));
    assert_eq!(fixed[newline], b'\n');
    assert_eq!(Shift::detect(&fixed), None);

    assert_eq!(find_literal_icase(b"Abc DEF", 0, b"def"), 4);
    assert_eq!(find_literal_icase(b"Abc DEF", 5, b"def"), 8);
    assert_eq!(find_literal_icase(b"Abc DEF", 3, b""), 3);
}

#[test]
fn cli_option_parsing_populates_config_defaults_flags_bundles_and_help_version_outcomes() {
    let base = config(&["p"]);
    assert_default_cfg(&base, 1, 0);

    let quiet = config(&["-n", "p"]);
    let ext = config(&["-E", "p"]);
    let ext_r = config(&["-r", "p"]);
    assert!(quiet.quiet);
    assert!(!ext.quiet);
    assert!(!ext_r.quiet);
    assert!(ext.dialect == Dialect::Ere);
    assert!(ext_r.dialect == Dialect::Ere);
    assert!(quiet.dialect == Dialect::Bre);
    assert_eq!(quiet.scripts.len(), 1);
    assert_eq!(ext.files.len(), 0);

    let nul = config(&["-z", "p"]);
    let sep = config(&["-s", "p"]);
    let unbuf = config(&["-u", "p"]);
    assert!(nul.null_data);
    assert!(sep.separate);
    assert!(unbuf.unbuffered);
    assert!(!sep.null_data);
    assert!(!unbuf.separate);
    assert!(!nul.unbuffered);
    assert_eq!(nul.files.len(), 0);
    assert_eq!(sep.files.len(), 0);
    assert_eq!(unbuf.files.len(), 0);

    let plain = config(&["-i", "s/a/b/", "f.txt"]);
    let backup = config(&["-i.bak", "s/a/b/", "f.txt"]);
    assert_eq!(plain.in_place.as_deref(), Some(""));
    assert_eq!(backup.in_place.as_deref(), Some(".bak"));
    assert_eq!(plain.files.len(), 1);
    assert_eq!(backup.files.len(), 1);
    assert_eq!(plain.files[0], "f.txt");
    assert_eq!(backup.files[0], "f.txt");

    let multi = config(&["-e", "p", "-e", "d", "f1.txt", "f2.txt"]);
    let file_cli = config(&["-f", "prog.sed", "f1.txt"]);
    assert_eq!(multi.scripts.len(), 2);
    assert_eq!(multi.files.len(), 2);
    assert_eq!(file_cli.scripts.len(), 1);
    assert_eq!(file_cli.files.len(), 1);
    assert_eq!(file_cli.files[0], "f1.txt");

    let bundled = config(&["-nE", "p"]);
    let attached = config(&["-nep"]);
    assert!(bundled.quiet);
    assert!(bundled.dialect == Dialect::Ere);
    assert!(attached.quiet);
    assert_eq!(attached.scripts.len(), 1);
    assert_eq!(attached.files.len(), 0);

    let help = parse_cli(&["--help"], false);
    let ver = parse_cli(&["--version"], false);
    // Blood returns a default configuration as well, which nothing reads.
    assert!(matches!(help, Ok(Command::Print(t)) if t.starts_with("usage:")));
    assert!(matches!(ver, Ok(Command::Print(t)) if t.starts_with("hsed ")));

    let posix_cli = config(&["--posix", "s/a/b/", "f1.txt"]);
    let dashdash = config(&["--", "s/a/b/", "-x"]);
    assert!(posix_cli.posix);
    assert_eq!(posix_cli.files.len(), 1);
    assert_eq!(posix_cli.files[0], "f1.txt");
    assert_eq!(dashdash.files.len(), 1);
    assert_eq!(dashdash.files[0], "-x");
    assert!(!dashdash.posix);

    assert_eq!(config(&["-l", "12", "p"]).line_wrap, 12);
    assert_eq!(config(&["--line-length=0012", "p"]).line_wrap, 12);
    assert_eq!(
        config(&["--line-length=18446744073709551615", "l"]).line_wrap,
        u64::MAX
    );
}

#[test]
fn cli_rejects_invalid_line_length_missing_arguments_unknown_flags_and_invalid_utf8_paths() {
    let empty_words: &[&str] = &[];
    assert_cli_err(empty_words);
    assert_cli_err(&["-n"]);
    assert_cli_err(&["-Q", "p"]);
    assert_cli_err(&["--bogus"]);
    assert_cli_err(&["-e"]);
    assert_cli_err(&["-f"]);

    for &bad in INVALID_LINE_LEN_PAIR {
        assert_exit2(&["-l", bad, "p"], "", "invalid line-length argument");
    }
    for &tok in INVALID_LINE_LEN_SINGLE {
        assert_exit2(&[tok, "p"], "", "invalid line-length argument");
    }
    assert_exit2(
        &["--line-length", "abc", "p"],
        "",
        "invalid line-length argument",
    );
    assert_exit2(
        &["-l", "18446744073709551616", "p"],
        "",
        "line-length argument out of range",
    );
    assert_exit2(
        &["--line-length=99999999999999999999", "p"],
        "",
        "line-length argument out of range",
    );

    assert_exec_ok(&["-n", "-l", "0", "l"], "abcdefghijkl\n", "abcdefghijkl$\n");
    assert_exec_ok(
        &["-n", "--line-length=6", "l"],
        "abcdefgh\n",
        "abcde\\\nfgh$\n",
    );

    assert_exit2(empty_words, "", "no script specified");
    assert_exit2(&["-E", "-u", "-s"], "", "no script specified");
    assert_exit2(
        &["-i", "s/a/b/", "-"],
        "",
        "cannot use -i with standard input",
    );
    let err1 = [
        ("-n", "no script specified"),
        ("--", "no script specified"),
        ("-e", "option requires an argument -- 'e'"),
        ("-ne", "option requires an argument -- 'e'"),
        ("-f", "option requires an argument -- 'f'"),
        ("-l", "option requires an argument -- 'l'"),
        ("--expression", "option '--expression' requires an argument"),
        ("--file", "option '--file' requires an argument"),
        (
            "--line-length",
            "option '--line-length' requires an argument",
        ),
        ("--help=1", "unrecognized option '--help=1'"),
        ("--version=1", "unrecognized option '--version=1'"),
    ];
    for (a, needle) in err1 {
        assert_exit2(&[a], "", needle)
    }
    let err2 = [
        ("-i", "s/a/b/", "no input files"),
        ("-i.bak", "s/a/b/", "no input files"),
        ("-Q", "p", "invalid option -- 'Q'"),
        ("-nQ", "p", "invalid option -- 'Q'"),
        ("--bogus", "p", "unrecognized option '--bogus'"),
        ("--quiet=1", "p", "unrecognized option '--quiet=1'"),
    ];
    for (a, b, needle) in err2 {
        assert_exit2(&[a, b], "", needle)
    }
    assert_exit2(&["--in-place", "-e", "s/a/b/"], "", "no input files");
    assert_exit2(&["--in-place=.bak", "-e", "s/a/b/"], "", "no input files");

    {
        let _world = world::enter();
        let (c1, o1, e1) = text(exec_bytes(&[b"-l\xff", b"p"], b"", &[]));
        assert_eq!(c1, 2);
        assert_eq!(o1, "");
        assert!(e1.contains("invalid line-length argument"));
        let (c2, o2, e2) = text(exec_bytes(&[b"--line-length=\xff", b"p"], b"", &[]));
        assert_eq!(c2, 2);
        assert_eq!(o2, "");
        assert!(e2.contains("invalid line-length argument"));

        let (cf, _, ef) = text(exec_bytes(&[b"-f", b"bad\xfe"], b"", &[]));
        assert_eq!(cf, 2);
        assert!(ef.contains("invalid UTF-8 byte sequence"));
        let (ci, _, ei) = text(exec_bytes(&[b"--in-place=\xfe", b"p", b"a.txt"], b"", &[]));
        assert_eq!(ci, 2);
        assert!(ei.contains("invalid UTF-8 byte sequence"));
        let (co, _, eo) = text(exec_bytes(&[b"p", b"file\xfe"], b"", &[]));
        assert_eq!(co, 2);
        assert!(eo.contains("invalid UTF-8 byte sequence"));

        world::with(|w| w.posix = true);
        assert_exec_in_fs_err(&["Q"], "hi\n", 2, "", "unknown command");
    }
}
