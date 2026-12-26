//! `apps/bwc/bwc_tests.blood`, ported test by test: locales, column widths and rows.
use super::*;
use crate::count::bwc_tests::{bytes_only, counts_of};

fn known(regular: bool, len: u64) -> Size {
    Size {
        known: true,
        regular,
        len,
    }
}

fn render(w: Wants, c: &Counts, width: usize, name: &str) -> String {
    let mut out = Vec::new();
    push_row(&mut out, &w, c, width, name.as_bytes());
    String::from_utf8(out).unwrap()
}

fn encoding_of(name: &str) -> Encoding {
    locale_encoding(name.as_bytes())
}

#[test]
fn locale_names_default_to_posix_c_single_byte_unless_an_explicit_utf8_codeset_is_named() {
    for name in ["C.UTF-8", "C.utf8", "en_US.UTF-8", "en_US.utf-8@euro"] {
        assert_eq!(encoding_of(name), Encoding::Utf8, "{name}");
    }
    for name in [
        "C",
        "POSIX",
        "en_US.ISO-8859-1",
        "en_US",
        "de_DE",
        "not_a_real_locale",
        "UTF-8",
        "",
    ] {
        assert_eq!(encoding_of(name), Encoding::Single, "{name}");
    }
    assert!("utf-8".eq_ignore_ascii_case("UTF-8") && !"UTF-8".eq_ignore_ascii_case("UTF-16"));
}

/// The original also checks the default on Windows, which is no target here.
#[test]
fn encoding_for_os_defaults_to_single_byte_when_locale_env_is_unset() {
    assert_eq!(encoding_of(""), Encoding::Single);
    assert_eq!(encoding_of("en_US.UTF-8"), Encoding::Utf8);
}

#[test]
fn gnus_print_width_comes_from_the_inputs_sizes_before_reading_any_of_them() {
    const BIG: u64 = 12_582_912;
    let missing = Size::default();
    assert_eq!(number_width(&[]), 1);
    assert_eq!(number_width(&[known(true, 12)]), 2);
    assert_eq!(number_width(&[known(true, 4), known(true, BIG)]), 8);
    assert_eq!(number_width(&[known(false, 0)]), 7);
    // A pipe beside a small file still asks for seven columns.
    assert_eq!(number_width(&[known(true, 4), known(false, 0)]), 7);
    // An input that could not be statted adds nothing, first or later.
    assert_eq!(number_width(&[missing, known(true, BIG)]), 8);
    assert_eq!(number_width(&[known(true, 4), missing]), 1);
    assert_eq!(number_width(&[missing]), 1);
    let count = |w| columns(&w, &Counts::new(Encoding::Utf8)).count();
    assert_eq!(count(Wants::STANDARD), 3);
    assert_eq!(count(bytes_only()), 1);
}

#[test]
fn single_column_and_lone_input_widths_print_unpadded_like_gnu() {
    let std = Wants::STANDARD;
    let mut c = Counts::from(counts_of("hi\n", std, Encoding::Utf8));
    assert_eq!(render(std, &c, 1, ""), "1 1 3\n");
    assert_eq!(render(std, &c, 7, ""), "      1       1       3\n");
    assert_eq!(render(bytes_only(), &c, 1, "-"), "3 -\n");
    c.bytes = 12_345_678;
    assert_eq!(render(std, &c, 8, "f"), "       1        1 12345678 f\n");
}

#[test]
fn render_quotes_filenames_containing_newlines_on_a_single_row_like_gnu_wc() {
    let c = Counts::from(counts_of("x", bytes_only(), Encoding::Utf8));
    for (name, want) in [
        ("\n", "1 ''$'\\n'\n"),
        ("a\nb", "1 'a'$'\\n''b'\n"),
        ("a'\nb", "1 'a'\\'''$'\\n''b'\n"),
        ("'\n", "1 ''\\'''$'\\n'\n"),
        ("\n'", "1 ''$'\\n'\\'''\n"),
        ("\n\n", "1 ''$'\\n\\n'\n"),
        ("a'b", "1 a'b\n"),
        ("a\nb'c", "1 'a'$'\\n''b'\\''c'\n"),
        ("a\tb", "1 a\tb\n"),
        (" ", "1  \n"),
        ("a b", "1 a b\n"),
        ("'", "1 '\n"),
        ("a\n\nb", "1 'a'$'\\n\\n''b'\n"),
        ("a\n", "1 'a'$'\\n'\n"),
        ("\na", "1 ''$'\\n''a'\n"),
        ("'a\n", "1 ''\\''a'$'\\n'\n"),
        ("''\n", "1 ''\\'''\\'''$'\\n'\n"),
        ("'\n'", "1 ''\\'''$'\\n'\\'''\n"),
        ("\n''", "1 ''$'\\n'\\'''\\'''\n"),
        ("a''\nb", "1 'a'\\'''\\'''$'\\n''b'\n"),
        ("a\n'b", "1 'a'$'\\n'\\''b'\n"),
        ("a'\n'b", "1 'a'\\'''$'\\n'\\''b'\n"),
        ("a\nb'", "1 'a'$'\\n''b'\\'''\n"),
        ("'a\nb'", "1 ''\\''a'$'\\n''b'\\'''\n"),
    ] {
        assert_eq!(render(bytes_only(), &c, 1, name), want, "{name:?}");
    }
}

fn words(args: &[&str]) -> Vec<Vec<u8>> {
    args.iter().map(|a| a.as_bytes().to_vec()).collect()
}

/// Which columns are on, and each path with whether it is standard input.
type Parsed = (Wants, Vec<(String, bool)>);

fn parse_words(args: &[&str]) -> Parsed {
    let args = words(args);
    let Ok(o) = parse_args(&args) else {
        panic!("{args:?}");
    };
    let text = |i: &Input| (String::from_utf8(i.path.to_vec()).unwrap(), i.stdin);
    (o.wants, o.inputs.iter().map(text).collect())
}

/// The columns by their options.
fn on(w: Wants) -> String {
    let all = [
        (w.lines, 'l'),
        (w.words, 'w'),
        (w.bytes, 'c'),
        (w.chars, 'm'),
        (w.max_line, 'L'),
    ];
    all.iter().filter(|c| c.0).map(|c| c.1).collect()
}

fn fault(args: &[&str]) -> Fault {
    match parse_args(&words(args)) {
        Ok(_) => panic!("{args:?}"),
        Err(f) => f,
    }
}

fn version() -> String {
    format!("hwc {}\n", env!("CARGO_PKG_VERSION"))
}

#[test]
fn parse_words_accepts_long_and_clustered_short_flags_and_rejects_unknown_names() {
    let all = [
        "--lines",
        "--words",
        "--bytes",
        "--chars",
        "--max-line-length",
    ];
    assert_eq!(on(parse_words(&all).0), "lwcmL");
    let (wants, inputs) = parse_words(&["-lwc", "--", "-file"]);
    assert_eq!(on(wants), "lwc");
    assert_eq!(inputs, [("-file".into(), false)]);
    assert_eq!(on(parse_words(&[]).0), "lwc");
    assert!(matches!(fault(&["-h"]), Fault::Help));
    assert!(matches!(fault(&["--version"]), Fault::Print(v) if v == version()));
    assert!(matches!(fault(&["--bogus"]), Fault::Usage));
    assert!(matches!(fault(&["--lines=true"]), Fault::Usage));
}

#[test]
fn parse_words_supports_v_and_distinguishes_stdin_from_literal_file() {
    assert!(matches!(fault(&["-V"]), Fault::Print(v) if v == version()));
    assert!(matches!(fault(&["--help"]), Fault::Help));
    let (_, inputs) = parse_words(&["-l", "-", "a.txt", "--", "-", "-b"]);
    let want = [("-", true), ("a.txt", false), ("-", false), ("-b", false)];
    assert_eq!(inputs, want.map(|(p, stdin)| (p.to_string(), stdin)));
}

/// `tests/bwc_exec.rs` has the part that looks at standard output.
#[test]
fn parse_raw_words_and_exec_raw_words_emit_shell_completions_and_reject_bad_shells() {
    use heme_cli::Shell;
    for (name, shell) in [
        ("bash", Shell::Bash),
        ("zsh", Shell::Zsh),
        ("fish", Shell::Fish),
    ] {
        let want = spec().complete(shell);
        assert!(!want.is_empty() && want != HELP);
        let inline = format!("--completions={name}");
        for args in [
            &["--completions", name][..],
            &[&inline],
            &["-l", "--completions", name],
        ] {
            assert!(
                matches!(fault(args), Fault::Print(got) if got == want),
                "{args:?}"
            );
        }
    }
    for args in [
        &["--completions"][..],
        &["--completions", "bogus"],
        &["--completions=bogus"],
        &["--completions", "-"],
        &["--completions", "--"],
    ] {
        assert!(matches!(fault(args), Fault::Usage), "{args:?}");
    }
    let bad_shell = [b"--completions".to_vec(), vec![0xff]];
    assert!(matches!(parse_args(&bad_shell), Err(Fault::Usage)));
    let bad_inline = [b"--completions=\xff".to_vec()];
    assert!(matches!(parse_args(&bad_inline), Err(Fault::Usage)));
    let (_, inputs) = parse_words(&["--", "--completions", "bash"]);
    let want = ["--completions", "bash"];
    assert_eq!(inputs, want.map(|p| (p.to_string(), false)));
}
