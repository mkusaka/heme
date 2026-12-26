//! `apps/bhash/bhash_tests.blood`, ported test by test: checksum lines and verdicts.
use super::*;
use crate::digest::bhash_tests::{hex as hex_of, sha_hex};
use crate::{needs_escape, push_escaped};
use std::os::fd::AsRawFd;

/// SHA-256 of `abc` and of nothing.
const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
const EMPTY_SHA: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

fn record(line: impl AsRef<[u8]>) -> Option<Record> {
    parse(line.as_ref())
}

/// The path a record names, or `<none>` when the line is not a record.
fn path_of(line: impl AsRef<[u8]>) -> String {
    record(line).map_or("<none>".into(), |r| String::from_utf8(r.path).unwrap())
}

fn escape_name(name: &str) -> String {
    let mut out = Vec::new();
    push_escaped(&mut out, name.as_bytes());
    String::from_utf8(out).unwrap()
}

fn unescape_name(name: &str) -> Option<String> {
    unescape(name.as_bytes()).map(|n| String::from_utf8(n).unwrap())
}

fn verdicts(fd: c_int) -> Verdicts {
    Verdicts {
        fd,
        buf: Vec::new(),
        limit: FLUSH,
        silenced: false,
    }
}

fn verdict_line(path: &str, status: &str) -> String {
    let mut out = verdicts(-1);
    out.push(path.as_bytes(), status).unwrap();
    String::from_utf8(out.buf).unwrap()
}

fn sha_options() -> Options {
    Options {
        alg: Some(Alg::Sha256),
        check: true,
        tag: false,
        quiet: false,
    }
}

fn list<'a>(opts: &'a Options, label: &'a [u8], from_stdin: bool) -> List<'a> {
    List {
        opts,
        label,
        from_stdin,
        line: 0,
        good: 0,
        failed: 0,
        malformed: 0,
        events: Vec::new(),
    }
}

#[test]
fn parse_line_bytes_accepts_gnu_bsd_uppercase_hex_and_leading_whitespace() {
    let r = record(format!("{}  abc", ABC.to_uppercase())).unwrap();
    assert_eq!(hex_of(r.want), ABC);
    assert_eq!(r.path, b"abc");
    assert_eq!(path_of(format!(" \t{ABC}  spaced star")), "spaced star");
    assert_eq!(path_of(format!("{ABC} *binary")), "binary");
}

#[test]
fn parse_line_bytes_rejects_short_non_hex_badly_separated_and_empty_path_lines() {
    for line in [
        String::new(),
        format!("{}a  abc", &ABC[..62]),
        format!("zz{}  abc", &ABC[2..]),
        format!("{ABC} abc"),
        format!("{ABC}  "),
    ] {
        assert_eq!(record(&line), None, "{line}");
    }
}

#[test]
fn parse_line_bytes_reads_bhashs_own_bsd_tag_and_the_algorithm_it_names() {
    let alg_of = |line: String| record(line).unwrap().alg;
    assert_eq!(path_of(format!("BLAKE3 (abc) = {ABC}")), "abc");
    assert_eq!(path_of(format!("SHA256 (dir/a b) = {ABC}")), "dir/a b");
    let tag = |name| alg_of(format!("{name} (abc) = {ABC}"));
    assert_eq!(tag("BLAKE3"), Some(Alg::Blake3));
    assert_eq!(tag("SHA256"), Some(Alg::Sha256));
    assert_eq!(alg_of(format!("{ABC}  abc")), None);
    assert_eq!(path_of(format!("{ABC}  -")), "-");
    assert_eq!(path_of("BLAKE3 (abc) = deadbeef"), "<none>");
    assert_eq!(path_of(format!("MD5 (abc) = {ABC}")), "<none>");
    assert_eq!(path_of(format!("BLAKE3 () = {ABC}")), "<none>");
}

#[test]
fn an_escaped_name_is_read_back_to_the_bytes_it_names() {
    assert_eq!(path_of(format!("\\{ABC}  a\\\\b")), "a\\b");
    assert_eq!(path_of(format!("\\{ABC}  a\\nb")), "a\nb");
    assert_eq!(path_of(format!("\\BLAKE3 (a\\nb) = {ABC}")), "a\nb");
    assert_eq!(path_of(format!("\\{ABC}  plain")), "plain");
}

#[test]
fn a_name_with_a_backslash_or_a_newline_asks_for_gnus_escape_marker() {
    assert!(!needs_escape(b"plain"));
    assert!(!needs_escape(b"a-b_c.d"));
    assert!(needs_escape(b"a\\b"));
    assert!(needs_escape(b"a\nb"));
    assert_eq!(escape_name("a\\b"), "a\\\\b");
    assert_eq!(escape_name("a\nb"), "a\\nb");
    assert_eq!(unescape_name("a\\\\b").as_deref(), Some("a\\b"));
    assert_eq!(unescape_name("a\\nb").as_deref(), Some("a\nb"));
    assert_eq!(unescape_name("plain").as_deref(), Some("plain"));
    assert_eq!(unescape_name("a\\xb"), None);
    assert_eq!(unescape_name("trail\\"), None);
}

#[test]
fn carriage_return_in_a_filename_is_escaped_and_round_trips_through_c_parsing() {
    for (name, escaped) in [
        ("end\r", "end\\r"),
        ("mid\rcr", "mid\\rcr"),
        ("both\r\n", "both\\r\\n"),
        // A backslash before an `r` stays one.
        ("a\\rb", "a\\\\rb"),
    ] {
        assert!(needs_escape(name.as_bytes()));
        assert_eq!(escape_name(name), escaped);
        assert_eq!(unescape_name(escaped).as_deref(), Some(name));
    }
    assert_eq!(path_of(format!("\\{ABC}  end\\r")), "end\r");
    assert_eq!(path_of(format!("\\SHA256 (end\\r) = {ABC}")), "end\r");
    let text = format!("\\{ABC}  end\\r\r\n");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 1);
    assert_eq!(path_of(lines[0]), "end\r");
}

#[test]
fn verdict_line_escapes_backslash_newline_and_carriage_return_to_block_verdict_injection() {
    assert_eq!(verdict_line("plain", "OK"), "plain: OK\n");
    assert_eq!(
        verdict_line("a\\b", "FAILED open or read"),
        "\\a\\\\b: FAILED open or read\n"
    );
    let forged = verdict_line("evil\nfake: OK", "FAILED");
    assert_eq!(forged, "\\evil\\nfake: OK: FAILED\n");
    assert_eq!(forged.lines().count(), 1);
    assert_eq!(verdict_line("end\r", "OK"), "\\end\\r: OK\n");
}

/// `reject_file_kind`, the end of the original, is tested beside the digests.
#[test]
fn parse_line_bytes_rejects_malformed_backslash_escapes_and_embedded_nul_bytes() {
    for line in [
        format!("\\{ABC}  a\\xbc"),
        format!("\\{ABC}  abc\\"),
        format!("\\SHA256 (a\\xbc) = {ABC}"),
        format!("\\BLAKE3 (abc\\) = {ABC}"),
        format!("{ABC}  a\0b"),
        format!("SHA256 (a\0b) = {ABC}"),
    ] {
        assert_eq!(record(&line), None, "{line:?}");
    }
    assert_eq!(path_of(format!("{ABC} *with space.bin")), "with space.bin");
}

#[test]
fn windows_backslash_paths_escape_and_round_trip_losslessly_through_parse_line_bytes() {
    let path = "dir\\sub\\file.txt";
    assert!(needs_escape(path.as_bytes()));
    let line = format!("\\{ABC}  {}", escape_name(path));
    let want = format!("\\{ABC}  dir\\\\sub\\\\file.txt");
    assert_eq!(line, want);
    assert_eq!(path_of(line), path);
}

/// The end of "-c ignores # comments, ...": `-` in a list from standard input must not match what
/// is left of that input.
#[test]
fn a_dash_in_a_list_from_stdin_is_malformed() {
    let opts = sha_options();
    let mut l = list(&opts, b"-", true);
    l.feed(format!("{EMPTY_SHA}  -").as_bytes());
    l.settle(&mut verdicts(-1)).unwrap();
    assert_eq!((l.good, l.failed, l.malformed), (0, 0, 1));
    assert_eq!(sha_hex(""), EMPTY_SHA);
}

/// The end of "-c preserves exit 1 for mismatch ...": the first `EPIPE` silences the verdicts, and
/// nothing is buffered after it.
#[test]
fn verdicts_latch_silenced_on_the_first_epipe() {
    let td = tempfile::tempdir().unwrap();
    let file = td.path().join("ok.txt");
    std::fs::write(&file, "abc").unwrap();
    let file = file.to_str().unwrap();
    let (r, w) = std::io::pipe().unwrap();
    drop(r);
    let opts = sha_options();
    let mut l = list(&opts, b"big", false);
    let mut out = verdicts(w.as_raw_fd());
    for _ in 0..FLUSH / (file.len() + 5) + 2 {
        l.feed(format!("{ABC}  {file}").as_bytes());
        l.settle(&mut out).unwrap();
    }
    assert!(out.silenced);
    let latched = out.buf.len();
    l.feed(format!("{}  {file}", "0".repeat(64)).as_bytes());
    l.settle(&mut out).unwrap();
    assert_eq!(l.failed, 1);
    assert!(out.silenced);
    assert_eq!(out.buf.len(), latched);
}
