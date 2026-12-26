//! The command line.
use super::*;

#[test]
fn cli_help_version_all_sort_keys_and_invalid_flags() {
    let help = info(&["-h"]);
    assert_eq!(info(&["--help"]), help);
    let version = info(&["-V"]);
    assert_eq!(info(&["--version"]), version);
    assert_eq!(info(&["-V", "--no-such-flag"]), version);
    assert_ne!(help, version);
    let roots = parse(&["--", "-V"]).ok().unwrap().roots;
    assert_eq!(roots, [Path::new("-V")]);
    let print = |broken| captured(Some(broken), || crate::print("ok")).code;
    assert_eq!(print(libc::EPIPE), 0);
    assert_eq!(print(libc::ENOSPC), 2);
    for key in [
        "files", "lines", "code", "comments", "blanks", "bytes", "name",
    ] {
        assert!(parse(&["--sort", key]).is_ok());
    }
    assert!(usage_error(&["--sort", "bogus"]).contains("bogus"));
    assert!(usage_error(&["--no-such-flag"]).contains("--no-such-flag"));
    assert!(help.starts_with("hloc 0.1.0 — fast code line counter\n\n"));
    assert!(help.contains("Usage: hloc [OPTIONS] [PATH]..."));
    assert!(help.contains("-j, --threads <N>") && help.contains("-t, --type <LANG>"));
    assert!(help.contains("--no-ignore"));
    assert!(help.contains("Print help") && help.contains("Print version"));
}

#[test]
fn thread_budget_parses_auto_last_wins_and_malformed_counts() {
    let threads = |args: &[&str]| parse(args).ok().unwrap().threads;
    assert_eq!(threads(&[]), 0);
    assert_eq!(threads(&["-j1"]), 1);
    assert_eq!(threads(&["--threads=4", "-j", "2"]), 2);
    assert!(!usage_error(&["-j"]).is_empty());
    assert!(usage_error(&["--threads", "many"]).contains("many"));
}

#[test]
fn cli_completions_emits_script_and_t_validates_unknown_or_empty_tokens() {
    let script = info(&["--completions", "bash"]);
    assert!(script.contains("hloc") && script != info(&["--help"]));
    assert!(usage_error(&["--completions", "bogus"]).contains("bogus"));

    // Lists with white space, and the alias.
    let o = parse(&["-t", "rust, py", "-t", "containerfile"]);
    let langs = o.ok().unwrap().settings.langs;
    let on: Vec<_> = (0..LANGS.len()).filter(|l| langs[*l]).collect();
    assert_eq!(on, ["Rust", "Python", "Dockerfile"].map(index));

    // The message names the wrong one.
    assert!(usage_error(&["-t", "rustt"]).contains("rustt"));
    assert!(usage_error(&["-t", "rust, rustt"]).contains("rustt"));
    for empty in ["", "   ", "rust,", ",rust"] {
        assert!(usage_error(&["-t", empty]).contains("empty"));
    }
    assert!(usage_error(&["-t", "."]).contains("."));
}
