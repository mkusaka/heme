//! The tests of `apps/btoml/btoml_tests.blood` about nothing but arguments.
use crate::options::{self, Action, Exit, Input};

fn parse_words(args: &[&str]) -> Result<Action, Exit> {
    let args: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
    options::parse(&args).map(|parsed| parsed.0)
}
fn action(args: &[&str]) -> Action {
    parse_words(args).unwrap_or_else(|_| panic!("{args:?}"))
}
fn parse_fails(args: &[&str]) -> bool {
    matches!(parse_words(args), Err(Exit::Usage(_)))
}
fn shown(args: &[&str]) -> String {
    match parse_words(args) {
        Err(Exit::Info(text)) => text,
        _ => panic!("{args:?}"),
    }
}

fn file(name: &str) -> Input {
    Some(name.into())
}
/// The file that is printed.
fn printed(args: &[&str]) -> Input {
    match action(args) {
        Action::Print { file, .. } => file,
        _ => panic!("{args:?}"),
    }
}
/// The path that is looked up, whether the result is tagged, and the file.
fn got(args: &[&str]) -> (String, bool, Input) {
    match action(args) {
        Action::Get {
            path, tagged, file, ..
        } => (path, tagged, file),
        _ => panic!("{args:?}"),
    }
}
fn is_fmt(args: &[&str]) -> bool {
    matches!(action(args), Action::Fmt { .. })
}

#[test]
fn parse_words_handles_flags_get_forms_help_version_stdin_dash_and_double_dash() {
    let check = action(&["--check", "cfg.toml"]);
    assert!(matches!(check, Action::Check(files) if files == [file("cfg.toml")]));
    let tagged = got(&["--tagged", "--get", "a.b.0", "cfg.toml"]);
    assert_eq!(tagged, ("a.b.0".into(), true, file("cfg.toml")));
    let inline = got(&["--get=pkg.name", "-"]);
    assert_eq!(inline, ("pkg.name".into(), false, None));
    let dash_stdin = got(&["--get", "-", "-"]);
    assert_eq!(dash_stdin, ("-".into(), false, None));
    let dash_literal = got(&["--get", "-", "--", "-"]);
    assert_eq!(dash_literal, ("-".into(), false, file("-")));
    assert_eq!(printed(&["--", "-weird.toml"]), file("-weird.toml"));
    assert_eq!(printed(&["--", "-"]), file("-"));
    assert_eq!(printed(&["--", "-h"]), file("-h"));
    assert_eq!(printed(&["--", "-V"]), file("-V"));
    assert!(shown(&["-h"]).contains("Usage: htoml"));
    assert!(shown(&["--help"]).contains("Usage: htoml"));
    let version = format!("htoml {}\n", env!("CARGO_PKG_VERSION"));
    assert_eq!(shown(&["-V"]), version);
    assert_eq!(shown(&["--version"]), version);
}

#[test]
fn btoml_distinguishes_subcommands_from_literal_filenames_after_double_dash() {
    let fmt = action(&["fmt", "--check", "cfg.toml"]);
    assert!(matches!(fmt, Action::Fmt { check: true, .. }));
    assert_eq!(printed(&["--", "fmt"]), file("fmt"));
    let get = got(&["--get", "a.b", "--", "set"]);
    assert_eq!(get, ("a.b".into(), false, file("set")));
}

#[test]
fn parse_words_rejects_empty_get_missing_arg_unknown_flag_and_extra_files() {
    assert!(parse_fails(&["--get="]));
    assert!(parse_fails(&["--get"]));
    assert!(parse_fails(&["--check", "--get", "missing"]));
    assert!(parse_fails(&["--get", "a", "--check"]));
    assert!(parse_fails(&["--unknown"]));
    assert!(parse_fails(&["-z"]));
    assert!(parse_fails(&["a.toml", "b.toml"]));
    assert!(parse_fails(&["-", "b.toml"]));
}

#[test]
fn version_is_one_fact_and_version_prints_it() {
    let help = shown(&["--help"]);
    assert!(help.contains("TOML 1.1") && help.contains("--toml"));
    assert!(help.contains("--get"));
}

#[test]
fn help_usage_puts_file_and_a_subcommand_on_separate_lines_as_the_parser_reads_them() {
    let help = shown(&["--help"]);
    let usage = "Usage: htoml [OPTIONS] [FILE]...\n       htoml [OPTIONS] <COMMAND>\n";
    assert!(help.contains(usage));
    assert!(!help.contains("[FILE]... [COMMAND]"));
    assert!(help.contains("multiple require --check"));
    // After an operand the command line belongs to the default command.
    assert!(parse_fails(&["Cargo.toml", "fmt"]));
    assert!(is_fmt(&["--toml", "1.0", "fmt", "Cargo.toml"]));
}

#[test]
fn subcommand_help_lists_only_accepted_global_options_never_default_action_flags() {
    #[track_caller]
    fn check(help: &str, with: &[&str], without: &[&str]) {
        for text in with {
            assert!(help.contains(text), "{text} in {help}");
        }
        for text in without {
            assert!(!help.contains(text), "{text} in {help}");
        }
    }
    let fmt = shown(&["fmt", "--help"]);
    check(
        &fmt,
        &["Global Options:\n", "--toml <VER>"],
        &[
            "--tagged",
            "--get",
            "--set ",
            "--set-str",
            "--del",
            "--string",
            "--raw",
            "--if-exists",
        ],
    );
    assert!(is_fmt(&["fmt", "--toml", "1.0", "Cargo.toml"]));
    assert!(parse_fails(&["fmt", "--tagged"]));
    assert!(parse_fails(&["--tagged", "fmt"]));
    check(
        &shown(&["set", "--help"]),
        &[
            "--string, --raw",
            "-i, --in-place",
            "-o, --output",
            "Global Options:\n",
            "--toml <VER>",
        ],
        &["--tagged", "--check", "--get", "--del", "--if-exists"],
    );
    check(
        &shown(&["del", "--help"]),
        &[
            "--if-exists",
            "-i, --in-place",
            "-o, --output",
            "Global Options:\n",
            "--toml <VER>",
        ],
        &[
            "--tagged", "--check", "--get", "--set ", "--string", "--raw",
        ],
    );
}

#[test]
fn usage_validation_rejects_incompatible_edit_fmt_flag_combinations() {
    assert!(parse_fails(&["--set", "a=1", "--check"]));
    assert!(parse_fails(&["--set", "a=1", "--get", "a"]));
    assert!(parse_fails(&["--set", "a=1", "--tagged"]));
    assert!(parse_fails(&["--set", "a=1", "-i"]));
    assert!(parse_fails(&["--set", "a=1", "-i", "-"]));
    assert!(parse_fails(&[
        "--set", "a=1", "-i", "-o", "out.toml", "in.toml"
    ]));
    assert!(parse_fails(&["-i", "in.toml"]));
    assert!(parse_fails(&["fmt", "--check", "-i", "in.toml"]));
    assert!(parse_fails(&[
        "fmt", "--check", "-o", "out.toml", "in.toml"
    ]));
    assert!(parse_fails(&["fmt", "-i", "-o", "out.toml", "in.toml"]));
    assert!(parse_fails(&["fmt", "-i"]));
    assert!(parse_fails(&["fmt", "-i", "-"]));
    assert!(parse_fails(&["fmt", "a.toml", "b.toml"]));
    assert!(parse_fails(&["fmt", "-o", "out.toml", "a.toml", "b.toml"]));
    assert!(parse_fails(&["fmt", "--indent", "999"]));
    assert!(parse_fails(&["set"]));
    assert!(parse_fails(&["set", "only_path"]));
}
