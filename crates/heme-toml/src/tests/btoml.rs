//! `apps/btoml/btoml_tests.blood`: whole runs, with standard streams in memory and real files.
//! The tests about nothing but the arguments are in `args.rs`.
use super::world::{Mapping, Stdout, Trick, enter, feed, open_files, relink, reset, stdin_left};
use super::*;
use crate::{save, sys};
use std::fs;
use std::os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};

/// The size of the output buffer that Blood flushes at.
const STDOUT_BUFFER_BYTES: usize = 65_536;

/// A directory of the test's own.
struct Dir(tempfile::TempDir);

impl Dir {
    fn new() -> Dir {
        Dir(tempfile::tempdir().unwrap())
    }

    fn at(&self, name: &str) -> String {
        self.path(name).into_os_string().into_string().unwrap()
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn write(&self, name: &str, text: impl AsRef<[u8]>) -> String {
        fs::write(self.path(name), text).unwrap();
        self.at(name)
    }

    /// Writes a file with exactly these permissions.
    fn with_mode(&self, name: &str, text: &str, mode: u32) -> String {
        let path = self.write(name, text);
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        path
    }

    fn dir(&self, name: &str) -> String {
        fs::create_dir_all(self.path(name)).unwrap();
        self.at(name)
    }

    fn link(&self, to: &str, name: &str) -> String {
        symlink(to, self.path(name)).unwrap();
        self.at(name)
    }
}

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap()
}

fn mode(path: &str) -> u32 {
    fs::symlink_metadata(path).unwrap().mode() & 0o777
}

/// The identity of what is at `path` itself.
fn id(path: &str) -> (u64, u64) {
    let m = fs::symlink_metadata(path).unwrap();
    (m.dev(), m.ino())
}

fn is_link(path: &str) -> bool {
    fs::symlink_metadata(path).unwrap().is_symlink()
}

fn link_target(path: &str) -> PathBuf {
    fs::read_link(path).unwrap()
}

#[track_caller]
fn assert_no_hidden_temps(dir: &str, count: usize) {
    let names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names.len(), count, "{names:?}");
    let hidden = |n: &std::ffi::OsString| n.as_encoded_bytes().starts_with(b".");
    assert!(!names.iter().any(hidden), "{names:?}");
}

/// The exit code and both outputs of a run.
fn run(args: &[&str]) -> (i32, String, String) {
    let code = exec(args);
    (code, stdout(), stderr())
}

/// The same with `text` on standard input.
fn piped(text: &str, args: &[&str]) -> (i32, String, String) {
    feed(text);
    run(args)
}

/// What a successful run prints. It says nothing else.
#[track_caller]
fn output(text: &str, args: &[&str]) -> String {
    let (code, out, err) = piped(text, args);
    assert_eq!((code, &*err), (0, ""), "{args:?}");
    out
}

/// What `--get` prints, or nothing when there is no such value.
#[track_caller]
fn query_json_out(doc: &str, path: &str, tagged: bool) -> Option<String> {
    let _world = enter(Stdout::Capture);
    let args = ["--get", path, "-", "--tagged"];
    let (code, out, err) = piped(doc, &args[..if tagged { 4 } else { 3 }]);
    match code {
        0 => Some(out),
        _ => {
            assert_eq!((code, &*out), (1, ""), "{err}");
            None
        }
    }
}

/// Whether the arguments alone are refused, before anything is read.
#[track_caller]
fn is_usage_error(args: &[&str]) -> bool {
    let _world = enter(Stdout::Capture);
    feed("a = 1\n");
    let (code, out, _) = run(args);
    code == 2 && out.is_empty() && stdin_left() == 6
}

#[test]
fn query_walks_nested_tables_and_array_indices_and_returns_none_on_misses() {
    let doc = "[pkg]\nname = \"blood\"\nnums = [10, 20, 30]\n";
    let get = |path| query_json_out(doc, path, false);
    assert_eq!(get("pkg.name").as_deref(), Some("\"blood\"\n"));
    assert_eq!(get("pkg.nums.1").as_deref(), Some("20\n"));
    assert_eq!(get("pkg.nums.9"), None);
    assert_eq!(get("pkg.nums.nope"), None);
    assert_eq!(get("pkg.missing"), None);
    assert_eq!(get("pkg.name.deeper"), None);
}

#[test]
fn input_bytes_reach_the_parser_intact_and_invalid_utf_8_reports_coordinates() {
    {
        let _world = enter(Stdout::Capture);
        feed("key = \"hi\"");
        let text = crate::load(&None).unwrap_or_else(|_| panic!("nothing to read"));
        assert_eq!(text, b"key = \"hi\"");
    }
    let _world = enter(Stdout::Capture);
    feed([0xff, 0xfe]);
    let (code, _, err) = run(&["-"]);
    assert_eq!(code, 2);
    assert!(err.contains("<stdin>:1:1: input is not valid UTF-8 (byte 0)"));
}

#[test]
fn tagged_encoding_through_btoml_produces_valid_toml_test_json() {
    let doc = "n = 7\nflag = false\np = +inf\n";
    assert_eq!(
        encode_json(&parse(doc).unwrap(), true),
        "{\"n\":{\"type\":\"integer\",\"value\":\"7\"},\"flag\":{\"type\":\"bool\",\"value\":\"false\"},\"p\":{\"type\":\"float\",\"value\":\"inf\"}}"
    );
    assert_eq!(
        query_json_out(doc, "n", true).as_deref(),
        Some("{\"type\":\"integer\",\"value\":\"7\"}\n")
    );
}

#[test]
fn read_input_reads_a_toml_file_and_reports_fault_io_when_missing() {
    let _world = enter(Stdout::Null);
    let root = Dir::new();
    let path = root.write("sample.toml", "title = \"ok\"\n");
    let text = crate::load(&Some(path.into())).unwrap_or_else(|_| panic!("nothing to read"));
    assert_eq!(text, b"title = \"ok\"\n");
    let missing = root.at("missing.toml");
    match crate::load(&Some(missing.clone().into())) {
        Err(crate::Fault::Io { path, .. }) => assert_eq!(path, missing),
        _ => panic!(),
    }
}

#[test]
fn exec_words_exits_0_on_valid_help_version_epipe_1_on_missing_key_2_on_invalid_toml_missing_file_utf_8()
 {
    {
        let _world = enter(Stdout::Null);
        let root = Dir::new();
        let good = &*root.write("good.toml", "a = 1\n");
        let bad = &*root.write("bad.toml", "a = [1, 2\n");
        let raw_bad = &*root.write("bad_utf8.toml", [0xff, 0xfe]);
        assert_eq!(exec(&["-h"]), 0);
        assert_eq!(exec(&["--help"]), 0);
        assert_eq!(exec(&["-V"]), 0);
        assert_eq!(exec(&["--version"]), 0);
        assert_eq!(exec(&[good]), 0);
        assert_eq!(exec(&["--check", good]), 0);
        assert_eq!(exec(&["--get", "a", good]), 0);
        assert_eq!(exec(&["--get", "missing", good]), 1);
        assert_eq!(exec(&["--check", "--get", "missing", good]), 2);
        assert_eq!(exec(&["--check", "--get", "a", good]), 2);
        assert_eq!(exec(&[bad]), 2);
        assert_eq!(exec(&["--check", bad]), 2);
        assert_eq!(exec(&[raw_bad]), 2);
        assert_eq!(exec(&[root.at("missing.toml")]), 2);
        assert_eq!(exec(&["--unknown"]), 2);
    }
    {
        let _world = enter(Stdout::Capture);
        feed("name = \"blood\"\n");
        assert_eq!(exec(&["-"]), 0);
        feed("name = \"blood\"\n");
        assert_eq!(exec(&["--get", "name", "-"]), 0);
        feed("name = \"blood\"\n");
        assert_eq!(exec(&["--get", "nope", "-"]), 1);
        feed("= broken\n");
        assert_eq!(exec(&["-"]), 2);
        feed("= broken\n");
        assert_eq!(exec(&["--check", "-"]), 2);
    }
    {
        let _world = enter(Stdout::BrokenPipe);
        assert_eq!(exec(&["-h"]), 0);
        assert_eq!(exec(&["-V"]), 0);
        assert_eq!(exec(&["-"]), 0);
    }
    let _world = enter(Stdout::Full);
    assert_eq!(exec(&["-V"]), 2);
}

/// The document as the program prints it, without the newline at the end.
#[track_caller]
fn encode_stream(doc: &str, tagged: bool) -> String {
    let _world = enter(Stdout::Capture);
    let args: &[&str] = if tagged { &["--tagged"] } else { &[] };
    let mut out = output(doc, args);
    assert_eq!(out.pop(), Some('\n'));
    out
}

#[test]
fn streaming_cli_matches_toml_encode_json_on_all_scalar_kinds_escapes_datetimes_and_long_strings() {
    let big = "abcdef\\\"\\n".repeat(2000);
    let src = format!(
        "s = \"hi\\n\\t\\\"x\\u0001\"\nn = -42\nf = 3.125\ninf = +inf\nninf = -inf\nnan = nan\nb1 = true\nb2 = false\nodt = 2026-12-08T01:02:03Z\nldt = 2026-12-08T01:02:03\nld = 2026-12-08\nlt = 01:02:03\narr = [1, \"two\", {{ k = false }}]\n[sub]\nlong = \"{big}\"\n"
    );
    let root = parse(&src).unwrap();
    assert_eq!(encode_stream(&src, false), encode_json(&root, false));
    assert_eq!(encode_stream(&src, true), encode_json(&root, true));
    let want_long = encode_json(root.get_table("sub").unwrap(), false);
    let got_long = query_json_out(&src, "sub", false);
    assert_eq!(got_long, Some(format!("{want_long}\n")));
}

#[test]
fn query_supports_toml_quoted_dotted_keys_and_rejects_non_canonical_array_indices() {
    let doc = "\"\" = \"root\"\n\"127.0.0.1\" = \"loop\"\n[pkg]\n\"foo.bar\" = [10, 20, 30]\n\"a\\nb\" = \"nl\"\n'lit\\k' = 7\n\"\" = \"sub\"\n";
    let get = |path| query_json_out(doc, path, false);
    assert_eq!(get("\"\"").as_deref(), Some("\"root\"\n"));
    assert_eq!(get("\"127.0.0.1\"").as_deref(), Some("\"loop\"\n"));
    assert_eq!(get("pkg.\"foo.bar\".0").as_deref(), Some("10\n"));
    assert_eq!(get("pkg.\"foo.bar\".2").as_deref(), Some("30\n"));
    assert_eq!(get("pkg.\"a\\nb\"").as_deref(), Some("\"nl\"\n"));
    assert_eq!(get("pkg.'lit\\k'").as_deref(), Some("7\n"));
    assert_eq!(get("pkg.\"\"").as_deref(), Some("\"sub\"\n"));
    // Signed and leading-zero array indices must not resolve elements.
    assert_eq!(get("pkg.\"foo.bar\".+0"), None);
    assert_eq!(get("pkg.\"foo.bar\".+1"), None);
    assert_eq!(get("pkg.\"foo.bar\".00"), None);
    assert_eq!(get("pkg.\"foo.bar\".01"), None);
    // Malformed quoted --get paths fail as usage errors (exit 2).
    assert!(is_usage_error(&["--get", "\"unclosed"]));
    assert!(is_usage_error(&["--get", "'unclosed"]));
    assert!(is_usage_error(&["--get", "\"a\"trail"]));
    assert!(is_usage_error(&["--toml", "1.0", "--get", "\"\\x41\""]));
    assert!(is_usage_error(&["--get", "\"\\x4\""]));
    assert!(is_usage_error(&["--get", "\"\\uD800\""]));
}

#[test]
fn streaming_json_ending_exactly_at_stdout_buffer_bytes_keeps_its_trailing_newline() {
    let payload = "a".repeat(STDOUT_BUFFER_BYTES - 8);
    let got = encode_stream(&format!("k = \"{payload}\"\n"), false);
    assert_eq!(got.len(), STDOUT_BUFFER_BYTES);
    assert_eq!(got, format!("{{\"k\":\"{payload}\"}}"));
}

#[test]
fn streaming_cli_flushes_mid_table_and_mid_array_past_stdout_buffer_bytes_and_stops_on_epipe() {
    let line = |i| format!("key_{i} = \"0123456789abcdef0123456789abcdef\"\n");
    let flat: String = (0..3000).map(line).collect();
    let root = parse(&flat).unwrap();
    assert_eq!(encode_stream(&flat, false), encode_json(&root, false));
    let _world = enter(Stdout::BrokenPipe);
    let result = crate::print(flat.as_bytes());
    assert!(matches!(result, Err(crate::Fault::Closed)));
}

#[test]
fn escaped_keys_select_the_same_json_through_dotted_and_bracket_paths_across_flushes() {
    let _world = enter(Stdout::Capture);
    let payload = "0123456789abcdef".repeat(STDOUT_BUFFER_BYTES / 16);
    let input = format!("'a.b' = [{{ x = [\"{payload}\", \"\\n\\\"\", 3], tail = true }}]\n");
    let expected = format!("{{\"x\":[\"{payload}\",\"\\n\\\"\",3],\"tail\":true}}\n");
    assert_eq!(output(&input, &["--get", "\"a\\x2Eb\".0"]), expected);
    let args = ["--toml", "1.0", "--get", "\"a\\u002Eb\"[-1]"];
    assert_eq!(output(&input, &args), expected);
}

#[test]
fn bare_empty_get_segments_are_usage_errors_while_quoted_empty_keys_still_work() {
    assert!(is_usage_error(&["--get", ""]));
    assert!(is_usage_error(&["--get", "a."]));
    assert!(is_usage_error(&["--get", ".a"]));
    assert!(is_usage_error(&["--get", "a..b"]));
    assert!(is_usage_error(&["--get", "\"a\"."]));
    assert!(is_usage_error(&["--get", "'a'."]));
    let doc = "\"\" = 1\n[a]\n\"\" = 2\n";
    assert_eq!(query_json_out(doc, "\"\"", false).as_deref(), Some("1\n"));
    assert_eq!(query_json_out(doc, "a.\"\"", false).as_deref(), Some("2\n"));
}

#[test]
fn bad_queries_stop_before_stdin_and_invalid_documents_never_leak_json_to_stdout() {
    let _world = enter(Stdout::Capture);
    feed("\"é\" = ?");
    let (code, _, err) = run(&["--get", "a.'b\nc'"]);
    assert_eq!((code, stdin_left()), (2, 8));
    assert!(err.contains("--get: column 5"));
    let (code, out, err) = run(&["-"]);
    assert_eq!((code, &*out), (2, ""));
    assert!(err.contains("<stdin>:1:7: expected a value (byte 7)"));
}

#[test]
fn generated_completions_quoted_query_output_and_full_stdout_errors_use_real_cli_paths() {
    {
        let _world = enter(Stdout::Capture);
        assert!(output("", &["--completions", "bash"]).contains("complete"));
        assert_eq!(
            output(
                "[[app]]\n'a.b'=[42]",
                &["--get", "app . 0 . 'a.b' . 0", "--tagged"]
            ),
            "{\"type\":\"integer\",\"value\":\"42\"}\n"
        );
    }
    let _world = enter(Stdout::Full);
    assert_eq!(exec(&["-"]), 2);
    assert_eq!(exec(&["--check", "-"]), 0);
}

#[test]
fn toml_1_0_and_toml_1_1_default_gate_toml_1_1_constructs_across_print_check_tagged_and_get() {
    assert!(is_usage_error(&["--toml", "0.5"]));
    assert!(is_usage_error(&["--toml=2.0"]));

    let _world = enter(Stdout::Capture);
    let v11_doc = "t = {\n  x = \"\\e\\x41\",\n  at = 07:32,\n}\n";

    // Default (1.1) and explicit --toml 1.1 / --toml=1.1 accept TOML 1.1.
    let tagged_out = output(v11_doc, &["--tagged"]);
    assert!(tagged_out.contains("\"\\u001bA\"") && tagged_out.contains("\"07:32:00\""));
    output(v11_doc, &["--toml=1.1", "--check"]);
    let args = ["--toml", "1.1", "--get", "t.at"];
    assert_eq!(output(v11_doc, &args), "\"07:32:00\"\n");

    // --toml 1.0 / --toml=1.0 rejects TOML 1.1 constructs across print, --check, and --get.
    let (code, out, _) = piped(v11_doc, &["--toml", "1.0"]);
    assert_eq!((code, &*out), (2, ""));
    assert_eq!(piped(v11_doc, &["--toml=1.0", "--check"]).0, 2);

    // Late-error rejection under --get: valid key followed by TOML 1.1 construct fails under
    // --toml 1.0.
    let late_doc = "ok = 1\nlater = 07:32\n";
    let (code, out, _) = piped(late_doc, &["--toml", "1.0", "--get", "ok"]);
    assert_eq!((code, &*out), (2, ""));
    assert_eq!(output(late_doc, &["--toml", "1.1", "--get", "ok"]), "1\n");
}

#[test]
fn set_set_str_del_string_if_exists_and_set_del_subcommands_preserve_comments_and_execute_in_argv_order()
 {
    let _world = enter(Stdout::Capture);
    let doc = "# Header\nname = \"old\" # keep\ncount = 1 # count\n[server]\nhost = \"127.0.0.1\" # bind\n";

    // Interleaved --set, --del, --set in exact CLI order!
    let args = [
        "--set",
        "name=\"mid\"",
        "--del",
        "count",
        "--set-str",
        "name=final",
        "--set",
        "server.port=8080",
    ];
    assert_eq!(
        output(doc, &args),
        "# Header\nname = \"final\" # keep\n[server]\nhost = \"127.0.0.1\" # bind\nport = 8080\n"
    );

    // --string / --raw alias with --set
    let args = ["--raw", "--set", "v=1.2.3"];
    assert_eq!(
        output("v = \"0.1.0\" # ver\n", &args),
        "v = \"1.2.3\" # ver\n"
    );

    // Subcommand `btoml set` both PATH=VALUE and PATH VALUE forms
    assert_eq!(output("a = 1 # c\n", &["set", "a=2"]), "a = 2 # c\n");
    let args = ["set", "--string", "a", "hello world"];
    assert_eq!(
        output("a = \"x\" # c\n", &args),
        "a = \"hello world\" # c\n"
    );

    // Subcommand `btoml del` existing, missing (exit 1), and --if-exists (exit 0)
    let got = output("a = 1\nb = 2 # keep\n", &["del", "a"]);
    assert_eq!(got, "b = 2 # keep\n");
    let (code, out, _) = piped("a = 1\n", &["del", "missing"]);
    assert_eq!((code, &*out), (1, ""));
    let args = ["del", "--if-exists", "missing"];
    assert_eq!(output("a = 1\n", &args), "a = 1\n");

    // --get supports bracket indices and negative indices consistently with --set/--del
    let items = "items = [{ name = \"first\" }, { name = \"last\" }]\n";
    assert_eq!(output(items, &["--get", "items[-1].name"]), "\"last\"\n");
    assert_eq!(output(items, &["--get", "items[0].name"]), "\"first\"\n");
}

#[test]
fn btoml_fmt_handles_stdin_check_exit_0_1_2_indent_sort_keys_o_and_toml_1_0() {
    let _world = enter(Stdout::Capture);
    let doc = "b=2 # b\na=1 # a\n";
    assert_eq!(output(doc, &["fmt"]), "b = 2 # b\na = 1 # a\n");
    let sorted = output(doc, &["fmt", "--sort-keys"]);
    assert_eq!(sorted, "a = 1 # a\nb = 2 # b\n");
    let wide = output("a = [\n1,\n]\n", &["fmt", "--indent", "4"]);
    assert_eq!(wide, "a = [\n    1,\n]\n");

    // --check exits 0 when formatted, 1 when changes needed, 2 on invalid TOML
    assert_eq!(output("a = 1\n", &["fmt", "--check"]), "");
    let (code, out, _) = piped("a=1\n", &["fmt", "--check"]);
    assert_eq!((code, &*out), (1, ""));
    assert_eq!(piped("a = [1, 2\n", &["fmt", "--check"]).0, 2);

    // --toml 1.0 rejects TOML 1.1 constructs in fmt
    let v11 = "t = {\n  x = 1,\n}\n";
    assert_eq!(piped(v11, &["fmt", "--toml", "1.0"]).0, 2);
    assert_eq!(output(v11, &["fmt", "--toml", "1.1"]), v11);
}

#[test]
fn in_place_i_preserves_permissions_handles_multiple_files_leaves_file_untouched_on_errors_and_fails_cleanly_on_dev_full()
 {
    let _world = enter(Stdout::Null);
    let root = Dir::new();

    // Create file with restrictive 0600 permissions
    let f1 = &*root.at("secret.toml");
    let mut new = fs::OpenOptions::new();
    let mut file = new
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(f1)
        .unwrap();
    std::io::Write::write_all(&mut file, b"# secret\nkey=\"old\" # keep\n").unwrap();
    drop(file);

    // --set -i preserves comments AND 0600 mode
    let edited = "# secret\nkey=\"new\" # keep\n";
    assert_eq!(exec(&["--set", "key=\"new\"", "-i", f1]), 0);
    assert_eq!(read(f1), edited);
    assert_eq!(mode(f1), 0o600);

    // Conflict error MUST NOT touch the file
    assert_eq!(exec(&["--set", "key.nested=1", "-i", f1]), 2);
    assert_eq!(read(f1), edited);

    // Missing --del MUST NOT touch the file
    assert_eq!(exec(&["--del", "nonexistent", "-i", f1]), 1);
    assert_eq!(read(f1), edited);

    // fmt --check exits 1 without modifying f1
    assert_eq!(exec(&["fmt", "--check", f1]), 1);
    assert_eq!(read(f1), edited);

    // fmt -i formats multiple files atomically & preserves 0600 mode on f1
    let f2 = &*root.write("second.toml", "[a]\nx=1\n");
    assert_eq!(exec(&["fmt", "-i", f1, f2]), 0);
    assert_eq!(read(f1), "# secret\nkey = \"new\" # keep\n");
    assert_eq!(read(f2), "[a]\nx = 1\n");
    assert_eq!(mode(f1), 0o600);
    assert_eq!(exec(&["fmt", "--check", f1, f2]), 0);

    // -o writes to destination without altering input
    let out_f = &*root.at("out.toml");
    assert_eq!(exec(&["--set", "x=99", "-o", out_f, f2]), 0);
    assert_eq!(read(f2), "[a]\nx = 1\n");
    assert_eq!(read(out_f), "x = 99\n\n[a]\nx = 1\n");

    // Ensure zero temp leftovers in directory (only secret.toml, second.toml, out.toml)
    assert_eq!(fs::read_dir(root.path("")).unwrap().count(), 3);

    // /dev/full write failure on Linux exits 2 cleanly
    if cfg!(target_os = "linux") {
        assert_eq!(exec(&["fmt", "-o", "/dev/full", f2]), 2);
    }
}

#[test]
fn cli_usage_errors_print_one_newline_on_stderr() {
    let _world = enter(Stdout::Capture);
    let (code, _, err) = run(&["--unknown"]);
    assert_eq!(code, 2);
    assert!(err.contains("--unknown"));
    assert!(err.ends_with('\n') && !err.ends_with("\n\n"));
}

#[test]
fn set_subcommand_reads_path_value_file_and_path_value_file_forms() {
    let _world = enter(Stdout::Capture);
    let root = Dir::new();
    let path = &*root.write("cfg.toml", "a = 1 # c\n");
    assert_eq!(output("", &["set", "a=2", path]), "a = 2 # c\n");
    assert_eq!(output("", &["set", "a", "3", path]), "a = 3 # c\n");
    assert_eq!(read(path), "a = 1 # c\n");
}

#[test]
fn fmt_rejects_invalid_toml_with_the_file_path_and_coordinates() {
    let _world = enter(Stdout::Capture);
    let root = Dir::new();
    let path = &*root.write("bad.toml", "key = ?\n");
    let (code, _, err) = run(&["fmt", path]);
    assert_eq!(code, 2);
    assert!(err.contains(&format!("htoml: {path}:1:")));
    assert!(err.contains("expected a value"));
}

#[test]
fn fmt_check_names_unformatted_stdin_and_files_on_stderr() {
    let _world = enter(Stdout::Capture);
    let (code, _, err) = piped("a=1\n", &["fmt", "--check"]);
    assert_eq!((code, &*err), (1, "htoml: <stdin>: needs formatting\n"));
    let root = Dir::new();
    let path = &*root.write("raw.toml", "a=1\n");
    let (code, _, err) = run(&["fmt", "--check", path]);
    assert_eq!(
        (code, err),
        (1, format!("htoml: {path}: needs formatting\n"))
    );
}

#[test]
fn parse_raw_rejects_unused_string_and_if_exists_modifiers_with_exit_code_2() {
    assert!(is_usage_error(&["--string", "--del", "a"]));
    assert!(is_usage_error(&["--raw", "--del", "a"]));
    assert!(is_usage_error(&["--string", "--set-str", "a=1"]));
    assert!(is_usage_error(&["--raw", "--set-str", "a=1"]));
    assert!(is_usage_error(&["--if-exists", "--set", "a=1"]));
    assert!(is_usage_error(&["--if-exists", "--set-str", "a=1"]));
    assert!(is_usage_error(&["--string"]));
    assert!(is_usage_error(&["--if-exists"]));

    let _world = enter(Stdout::Capture);
    feed("a = 1\n");
    let (code, _, err) = run(&["--string", "--del", "a"]);
    assert_eq!((code, stdin_left()), (2, 6));
    assert!(err.contains("--string requires --set"));
    let (code, _, err) = run(&["--if-exists", "--set", "a=2"]);
    assert_eq!((code, stdin_left()), (2, 6));
    assert!(err.contains("--if-exists requires --del"));
    let args = [
        "--string",
        "--set",
        "a=2",
        "--if-exists",
        "--del",
        "missing",
    ];
    assert_eq!(output("", &args), "a = \"2\"\n");
}

#[test]
fn get_streams_bracket_indices_respects_typed_table_array_lookup_clears_stale_1_matches_and_validates_after_hit()
 {
    let _world = enter(Stdout::Capture);
    let doc = "[[package]]\nname = \"a\"\n[[package]]\nname = \"b\"\n[[package]]\nversion = \"3\"\n[tbl]\n\"0\" = \"key0\"\n\"-1\" = \"keym1\"\nnums = [1, 2, 3]\n";
    let missing = |path: &str| {
        let (code, out, _) = piped(doc, &["--get", path]);
        (code, &*out) == (1, "")
    };

    assert_eq!(output(doc, &["--get", "package[1].name"]), "\"b\"\n");
    assert_eq!(
        output(doc, &["--tagged", "--get", "package[0].name"]),
        "{\"type\":\"string\",\"value\":\"a\"}\n"
    );

    // Final [[package]] has no `name`: exit 1, not stale "b".
    assert!(missing("package[-1].name"));
    let last = output(doc, &["--get", "package[-1]"]);
    assert_eq!(last, "{\"version\":\"3\"}\n");
    assert_eq!(output(doc, &["--get", "package[-2].name"]), "\"b\"\n");

    // Bracket index never matches a numeric table key; dotted key does.
    assert!(missing("tbl[0]"));
    assert_eq!(output(doc, &["--get", "tbl.0"]), "\"key0\"\n");
    assert!(missing("tbl[-1]"));
    assert_eq!(output(doc, &["--get", "tbl.nums[-1]"]), "3\n");

    // Whole array-of-tables direct JSON matches parse.
    assert_eq!(
        output(doc, &["--get", "package"]),
        "[{\"name\":\"a\"},{\"name\":\"b\"},{\"version\":\"3\"}]\n"
    );

    // Late error after bracket hit exits 2 with empty stdout.
    let late = "[[package]]\nname = \"ok\"\n[[package]]\ndup = 1\ndup = 2\n";
    let (code, out, _) = piped(late, &["--get", "package[0].name"]);
    assert_eq!((code, &*out), (2, ""));
    let late = "[[package]]\nname = \"ok\"\nt = 07:32\n";
    let (code, out, _) = piped(late, &["--toml", "1.0", "--get", "package[-1].name"]);
    assert_eq!((code, &*out), (2, ""));
}

#[test]
fn empty_or_failing_mmap_drains_the_single_open_fd_instead_of_truncating_to_empty() {
    let dir = Dir::new();
    let ok_path = &*dir.write("ok.toml", "a = 1\n");
    let bad_path = &*dir.write("bad.toml", "not valid toml\n");
    let empty_path = &*dir.write("empty.toml", "");
    let counts = || world::with(|w| (w.opens, w.maps, w.reads));
    let _world = enter(Stdout::Capture);

    // A mapping is read directly without any `read`.
    reset(Trick::None, Mapping::Real);
    assert_eq!(output("", &[ok_path]), "{\"a\":1}\n");
    assert_eq!(counts(), (1, 1, 0));

    // Close failure on a mapped file is an I/O error (exit 2).
    reset(Trick::FailClose, Mapping::Real);
    let (code, out, err) = run(&[ok_path]);
    assert_eq!((code, &*out), (2, ""));
    assert!(err.contains("htoml:"));
    assert_eq!(counts(), (1, 1, 0));

    // Empty mapping (as on Linux st_size == 0 procfs/sysfs regular files).
    reset(Trick::None, Mapping::None);
    assert_eq!(output("", &[ok_path]), "{\"a\":1}\n");
    assert!(matches!(counts(), (1, 1, 1..)));

    reset(Trick::None, Mapping::None);
    let (code, out, err) = run(&[bad_path]);
    assert_eq!((code, &*out), (2, ""));
    assert!(err.contains("expected '='"));
    assert!(matches!(counts(), (1, _, 1..)));

    reset(Trick::None, Mapping::None);
    assert_eq!(run(&["--check", bad_path]).0, 2);
    assert!(matches!(counts(), (1, _, 1..)));

    reset(Trick::None, Mapping::None);
    assert_eq!(output("", &[empty_path]), "{}\n");
    assert!(matches!(counts(), (1, _, 1..)));

    // A failing mapping (as on FIFOs/pipes/devices) also opens the path only once.
    reset(Trick::None, Mapping::None);
    assert_eq!(output("", &["--get", "a", ok_path]), "1\n");
    assert!(matches!(counts(), (1, 1, 1..)));
}

#[test]
fn btoml_check_accepts_multiple_files_checks_every_input_and_reports_each_failure() {
    // Non-check modes and conflicting combinations still reject multiple files.
    let two = ["a.toml", "b.toml"];
    for args in [
        &["--get", "a"][..],
        &["--tagged"],
        &["--set", "a=1"],
        &["--set-str", "a=1"],
        &["--del", "a"],
        &["--check", "--get", "a"],
        &["--set", "a=1", "--check"],
        &["--check", "-o", "out.toml"],
        &["--check", "-i"],
    ] {
        assert!(is_usage_error(&[args, &two].concat()), "{args:?}");
    }

    let _world = enter(Stdout::Capture);
    let root = Dir::new();
    let good1 = &*root.write("good1.toml", "a = 1\n");
    let good2 = &*root.write("good2.toml", "b = \"ok\"\n");
    let empty = &*root.write("empty.toml", "");
    let bad1 = &*root.write("bad1.toml", "a = [1, 2\n");
    let bad2 = &*root.write("bad2.toml", "= broken\n");
    let bad_utf8 = &*root.write("bad_utf8.toml", [0xff, 0xfe]);
    let missing = &*root.at("missing.toml");
    let v10 = &*root.write("v10.toml", "k = \"ok\"\n");
    let v11 = &*root.write("v11.toml", "k = \"\\x41\"\n");

    // All valid: exit 0, nothing printed to stdout or stderr.
    assert_eq!(output("", &["--check", good1, good2, empty]), "");

    // Mixed valid, invalid, missing, and invalid UTF-8: checks all and names every failure.
    let args = ["--check", good1, bad1, missing, bad_utf8, bad2, good2];
    let (code, out, err) = run(&args);
    assert_eq!((code, &*out), (2, ""));
    assert!(err.contains(&format!("htoml: {bad1}:")));
    assert!(err.contains(&format!("htoml: {missing}:")));
    assert!(err.contains(&format!("htoml: {bad_utf8}:1:1: input is not valid UTF-8")));
    assert!(err.contains(&format!("htoml: {bad2}:")));
    assert!(!err.contains("good1.toml") && !err.contains("good2.toml"));

    // --toml 1.0 applies to every file in the batch.
    let (code, _, err10) = run(&["--toml", "1.0", "--check", v10, v11]);
    assert_eq!(code, 2);
    assert!(err10.contains(&format!("htoml: {v11}:")) && !err10.contains("v10.toml"));
    output("", &["--toml", "1.1", "--check", v10, v11]);

    // Mixed stdin and files.
    let args = ["--check", good1, "-", good2];
    assert_eq!(output("from_stdin = true\n", &args), "");
    let (code, _, err_in) = piped("bad = ?\n", &["--check", good1, "-", bad1]);
    assert_eq!(code, 2);
    assert!(err_in.contains("htoml: <stdin>:"));
    assert!(err_in.contains(&format!("htoml: {bad1}:")));
}

#[test]
fn in_place_i_preserves_0777_regular_permissions_follows_symlinks_distinguishes_trailing_separators_and_rejects_fifos_and_non_utf_8_symlinks()
 {
    let _world = enter(Stdout::Capture);
    let root = Dir::new();

    // 1. Regular file edit/fmt/del -i works and preserves 0644 bits.
    let reg_dir = &*root.dir("reg");
    let reg644 = &*root.with_mode("reg/regular644.toml", "# header\na=1\nb=2\n", 0o644);
    assert_eq!(mode(reg644), 0o644);
    assert_eq!(exec(&["--set", "a=2", "-i", reg644]), 0);
    assert_eq!(read(reg644), "# header\na=2\nb=2\n");
    assert!(fs::symlink_metadata(reg644).unwrap().is_file());
    assert_eq!(mode(reg644), 0o644);
    assert_eq!(exec(&["fmt", "-i", reg644]), 0);
    assert_eq!(read(reg644), "# header\na = 2\nb = 2\n");
    assert_eq!(mode(reg644), 0o644);
    assert_eq!(exec(&["del", "b", "-i", reg644]), 0);
    assert_eq!(read(reg644), "# header\na = 2\n");
    assert_eq!(mode(reg644), 0o644);
    assert_no_hidden_temps(reg_dir, 1);

    // 2. Invalid-path and error-path checks (dir, parse error, empty, NUL, trailing separator).
    let err_dir = &*root.dir("errs");
    let sub_dir = &*root.dir("errs/subdir");
    let reg_in_err = &*root.with_mode("errs/reg.toml", "a = 1\n", 0o644);
    let bad_toml = &*root.with_mode("errs/bad.toml", "a = [\n", 0o644);
    let bad_id = id(bad_toml);
    let missing_target = &*root.at("errs/does_not_exist.toml");
    let set = |path: &str| {
        let (code, _, err) = run(&["--set", "a=1", "-i", path]);
        (code, err)
    };
    let fmt = |path: &str| {
        let (code, _, err) = run(&["fmt", "-i", path]);
        (code, err)
    };

    assert_eq!(set(sub_dir).0, 2);
    assert_eq!(set(bad_toml).0, 2);
    assert_eq!(fmt(bad_toml).0, 2);
    assert_eq!(id(bad_toml), bad_id);
    assert_eq!(read(bad_toml), "a = [\n");

    let (code, err) = set("");
    assert_eq!(code, 2);
    assert!(err.contains("No such file or directory"));
    // No argument can hold a zero byte, so this goes to the function behind `-i`.
    let nul = format!("{err_dir}/nul\0.toml");
    let errno = save::Target::open(nul.as_bytes()).err().unwrap();
    assert!(sys::message(errno).contains("Invalid argument"));
    let (code, err) = set(&format!("{sub_dir}/"));
    assert_eq!(code, 2);
    assert!(err.contains("Is a directory"));
    let (code, err) = set(&format!("{reg_in_err}/"));
    assert_eq!(code, 2);
    assert!(err.contains("Not a directory") && !err.contains("Is a directory"));
    let (code, err) = set(&format!("{missing_target}/"));
    assert_eq!(code, 2);
    assert!(err.contains("No such file or directory"));

    // 3. Symlink, FIFO, and mode-preservation checks.
    // Direct same-directory relative symlink (`link.toml -> real.toml`, issue #702).
    let same_dir = &*root.dir("same");
    let real_path = &*root.with_mode("same/real.toml", "# keep comment\na=1\n", 0o644);
    let link_path = &*root.link("real.toml", "same/link.toml");

    assert_eq!(exec(&["--set", "a=2", "-i", link_path]), 0);
    assert!(is_link(link_path));
    assert_eq!(link_target(link_path), Path::new("real.toml"));
    assert!(fs::symlink_metadata(real_path).unwrap().is_file());
    assert_eq!(mode(real_path), 0o644);
    assert_eq!(read(real_path), "# keep comment\na=2\n");
    assert_no_hidden_temps(same_dir, 2);

    let real_id = id(real_path);
    assert_eq!(exec(&["--set", "a.nested=9", "-i", link_path]), 2);
    assert_eq!(exec(&["--del", "missing_key", "-i", link_path]), 1);
    assert!(is_link(link_path));
    assert_eq!(id(real_path), real_id);
    assert_eq!(read(real_path), "# keep comment\na=2\n");
    assert_eq!(mode(real_path), 0o644);
    assert_no_hidden_temps(same_dir, 2);

    // Chained cross-directory relative symlinks with 0640 mode and no-op fmt -i.
    let [dir_a, dir_b, dir_c] = ["dir_a", "dir_b", "dir_c"].map(|d| root.dir(d));
    let chain_target = &*root.with_mode("dir_c/target.toml", "[pkg]\nversion=\"0.1.0\"\n", 0o640);
    let chain_mid = &*root.link("../dir_c/target.toml", "dir_b/mid.toml");
    let chain_entry = &*root.link("../dir_b/mid.toml", "dir_a/entry.toml");

    let args = ["set", "--string", "pkg.version", "0.2.0", "-i", chain_entry];
    assert_eq!(exec(&args), 0);
    assert_eq!(exec(&["fmt", "-i", chain_entry]), 0);
    let chain_id_before_noop = id(chain_target);
    assert_eq!(exec(&["fmt", "-i", chain_entry]), 0);
    assert_eq!(id(chain_target), chain_id_before_noop);

    assert!(is_link(chain_entry));
    assert_eq!(link_target(chain_entry), Path::new("../dir_b/mid.toml"));
    assert!(is_link(chain_mid));
    assert_eq!(link_target(chain_mid), Path::new("../dir_c/target.toml"));
    assert!(fs::symlink_metadata(chain_target).unwrap().is_file());
    assert_eq!(mode(chain_target), 0o640);
    assert_eq!(read(chain_target), "[pkg]\nversion = \"0.2.0\"\n");
    for dir in [&dir_a, &dir_b, &dir_c] {
        assert_no_hidden_temps(dir, 1);
    }

    // Symlink error cases and isolated writerless FIFO in err_dir.
    let reg_link_in_err = &*root.link("reg.toml", "errs/reg_link.toml");
    let (code, err) = fmt(&format!("{reg_link_in_err}/"));
    assert_eq!(code, 2);
    assert!(err.contains("Not a directory") && !err.contains("Is a directory"));

    let dangling = &*root.link("does_not_exist.toml", "errs/dangling.toml");
    assert_eq!(set(dangling).0, 2);
    assert_eq!(fmt(dangling).0, 2);
    assert!(is_link(dangling));
    assert!(!Path::new(missing_target).exists());

    let loop_a = &*root.link("loop_b.toml", "errs/loop_a.toml");
    let loop_b = &*root.link("loop_a.toml", "errs/loop_b.toml");
    assert_eq!(set(loop_a).0, 2);
    assert!(is_link(loop_a) && is_link(loop_b));

    let dir_link = &*root.link("subdir", "errs/dir_link.toml");
    assert_eq!(set(dir_link).0, 2);
    assert!(is_link(dir_link));

    let bad_link = &*root.link("bad.toml", "errs/bad_link.toml");
    assert_eq!(set(bad_link).0, 2);
    assert_eq!(fmt(bad_link).0, 2);
    assert!(is_link(bad_link));
    assert_eq!(id(bad_toml), bad_id);
    assert_eq!(read(bad_toml), "a = [\n");

    let fifo_path = &*root.at("errs/pipe.fifo");
    let made = std::process::Command::new("mkfifo").arg(fifo_path).status();
    assert!(made.unwrap().success());
    let fifo_link = &*root.link("pipe.fifo", "errs/fifo_link.toml");
    for path in [fifo_path, fifo_link] {
        assert_eq!(set(path).0, 2);
        assert_eq!(fmt(path).0, 2);
    }
    let kind = fs::symlink_metadata(fifo_path).unwrap().file_type();
    assert!(kind.is_fifo());
    assert!(is_link(fifo_link));
    assert_no_hidden_temps(err_dir, 11);

    // 4. Non-UTF-8 symlink path and target fail closed without modifying files. Only Linux has
    // file systems that take such names.
    if !cfg!(target_os = "linux") {
        return;
    }
    use std::os::unix::ffi::OsStrExt;
    let raw = |name: &[u8]| root.path("raw").join(std::ffi::OsStr::from_bytes(name));
    let raw_dir = root.dir("raw");
    let utf8_real = &*root.with_mode("raw/real.toml", "a=1\n", 0o644);
    let utf8_real_id = id(utf8_real);
    let raw_link = raw(b"link-\xff.toml");
    symlink("real.toml", &raw_link).unwrap();
    let raw_arg = raw_link.as_os_str().as_bytes();
    assert_eq!(exec(&[b"--set", &b"a=2"[..], b"-i", b"--", raw_arg]), 2);
    assert_eq!(exec(&[b"fmt", &b"-i"[..], b"--", raw_arg]), 2);
    assert!(fs::symlink_metadata(&raw_link).unwrap().is_symlink());
    assert_eq!(id(utf8_real), utf8_real_id);
    assert_eq!(read(utf8_real), "a=1\n");

    let raw_target = raw(b"target-\xff.toml");
    fs::write(&raw_target, "b=1\n").unwrap();
    let raw_target_ino = fs::metadata(&raw_target).unwrap().ino();
    let utf8_to_raw = &*root.at("raw/utf8_to_raw.toml");
    symlink(raw_target.file_name().unwrap(), utf8_to_raw).unwrap();
    assert_eq!(exec(&["--set", "b=2", "-i", utf8_to_raw]), 2);
    assert_eq!(exec(&["fmt", "-i", utf8_to_raw]), 2);
    assert!(is_link(utf8_to_raw));
    assert_eq!(fs::metadata(&raw_target).unwrap().ino(), raw_target_ino);
    assert_eq!(read(&raw_target), "b=1\n");
    assert_no_hidden_temps(&raw_dir, 4);
}

/// What an in-place run did: reads, replaced files, files still open, and files open when the
/// path was checked again.
fn traces() -> (bool, u64, usize, Option<usize>) {
    let (reads, writes, check) = world::with(|w| (w.reads, w.writes, w.open_at_check));
    (reads > 0, writes, open_files(), check)
}

#[test]
fn in_place_i_validates_opened_fd_before_reading_skips_writes_on_no_op_and_fails_closed_on_symlink_retarget_or_replacement()
 {
    let root = Dir::new();
    let file = |name: &str, text: &str| root.with_mode(name, text, 0o644);
    let file_a = &*file("a.toml", "a = 1\n");
    let direct_pre = &*file("direct_pre.toml", "p = 1\n");
    let direct_pre_repl = &*file("direct_pre_repl.toml", "p = 99\n");
    let direct_post = &*file("direct_post.toml", "d = 1\n");
    let direct_post_repl = &*file("direct_post_repl.toml", "d = 77\n");
    let close_fail_file = &*file("close_fail.toml", "k = 1\n");
    let bad_parse = &*file("bad_parse.toml", "broken = [\n");
    let with = |trick: Trick, args: &[&str]| {
        reset(trick, Mapping::Real);
        exec(args)
    };
    let flags = || world::with(|w| w.flags.unwrap());
    let fstats = || world::with(|w| w.fstats);
    const READ_NON_BLOCK: i32 = libc::O_RDONLY | libc::O_NONBLOCK;

    let _world = enter(Stdout::Null);
    // 1. Direct no-op fmt -i: non-blocking open, nothing written, unchanged identity.
    let id_a0 = id(file_a);
    assert_eq!(with(Trick::None, &["fmt", "-i", file_a]), 0);
    assert_eq!((flags(), fstats()), (READ_NON_BLOCK, 1));
    assert_eq!(traces(), (true, 0, 0, None));
    assert_eq!(id(file_a), id_a0);

    // 2. Special file fails before any read or write.
    let set_a = ["--set", "a=9", "-i", file_a];
    assert_eq!(with(Trick::SpecialDevice, &set_a), 2);
    assert_eq!((flags(), fstats()), (READ_NON_BLOCK, 1));
    assert_eq!(traces(), (false, 0, 0, None));
    assert_eq!(read(file_a), "a = 1\n");

    // 3. Unavailable identity (inode 0) fails closed before reading.
    assert_eq!(with(Trick::ZeroInode, &set_a), 2);
    assert_eq!(traces(), (false, 0, 0, None));
    assert_eq!(read(file_a), "a = 1\n");

    // 4. Direct regular file swapped between open and lstat fails before reading.
    let repl_id = id(direct_pre_repl);
    let trick = Trick::SwapBeforeStat(direct_pre.into(), direct_pre_repl.into());
    assert_eq!(with(trick, &["--set", "p=2", "-i", direct_pre]), 2);
    assert_eq!(traces(), (false, 0, 0, None));
    assert_eq!(read(direct_pre), "p = 99\n");
    assert_eq!(id(direct_pre), repl_id);

    // 5. Direct regular file replaced after read fails revalidation with the file still open.
    let post_repl_id = id(direct_post_repl);
    let trick = Trick::ReplaceAfterRead(direct_post.into(), direct_post_repl.into());
    assert_eq!(with(trick, &["--set", "d=2", "-i", direct_post]), 2);
    assert_eq!(traces(), (true, 0, 0, Some(1)));
    assert_eq!(read(direct_post), "d = 77\n");
    assert_eq!(id(direct_post), post_repl_id);

    // 6. Successful-path close failures propagate on both no-op and changed runs.
    let close_fail_id = id(close_fail_file);
    assert_eq!(with(Trick::FailClose, &["fmt", "-i", close_fail_file]), 2);
    assert_eq!(traces(), (true, 0, 0, None));
    assert_eq!(id(close_fail_file), close_fail_id);

    let set_k = ["--set", "k=2", "-i", close_fail_file];
    assert_eq!(with(Trick::FailClose, &set_k), 2);
    assert_eq!(traces(), (true, 0, 0, Some(1)));
    assert_eq!(read(close_fail_file), "k = 1\n");
    assert_eq!(id(close_fail_file), close_fail_id);

    // 7. Parse error on -i closes the file cleanly with zero writes.
    assert_eq!(with(Trick::None, &["--set", "x=1", "-i", bad_parse]), 2);
    assert_eq!(traces(), (true, 0, 0, None));
    assert_eq!(read(bad_parse), "broken = [\n");

    // 8. Successful changed write holds the file open through revalidation and closes cleanly.
    assert_eq!(with(Trick::None, &set_k), 0);
    assert_eq!(traces(), (true, 1, 0, Some(1)));
    assert_eq!(read(close_fail_file), "k = 2\n");

    // 9. Symlink & hardlink race checks (retargeting, target/symlink swaps, parent-dir swap).
    let file_b = &*file("b.toml", "b = 2\n");
    let file_c = &*file("c.toml", "c = 3\n");
    let link_ab = &*root.link("a.toml", "link.toml");
    let direct_path = &*file("direct.toml", "x = 1\n");
    let victim_path = &*file("victim.toml", "victim = true\n");
    let hlink_target = &*file("hlink_target.toml", "h = 1\n");
    let hlink_entry = &*root.link("hlink_target.toml", "hlink_entry.toml");
    let same_ino_a = &*file("same_ino_a.toml", "s = 1\n");
    let same_ino_b = &*root.at("same_ino_b.toml");
    fs::hard_link(same_ino_a, same_ino_b).unwrap();
    let same_ino_link = &*root.link("same_ino_a.toml", "same_ino_link.toml");
    let pdir_a = &*root.dir("pdir_a");
    let pdir_b = &*root.dir("pdir_b");
    let pdir_a_cfg = &*file("pdir_a/config.toml", "p = 1\n");
    let pdir_b_cfg = &*root.at("pdir_b/config.toml");
    fs::hard_link(pdir_a_cfg, pdir_b_cfg).unwrap();
    let pdir_cur = &*root.link("pdir_a", "current");
    let refused = (true, 0, 0, Some(1));
    let id_a0 = id(file_a);
    let id_b0 = id(file_b);

    // No-op fmt -i through symlink skips the write.
    assert_eq!(with(Trick::None, &["fmt", "-i", link_ab]), 0);
    assert_eq!(traces(), (true, 0, 0, None));
    assert_eq!(id(file_a), id_a0);

    // Symlink retargeted A -> B while it is resolved fails before reading.
    let set_link = ["--set", "a=9", "-i", link_ab];
    let trick = Trick::RetargetOnResolve(link_ab.into(), "b.toml".into());
    assert_eq!(with(trick, &set_link), 2);
    assert_eq!(traces(), (false, 0, 0, None));
    assert_eq!(
        (read(file_a), read(file_b)),
        ("a = 1\n".into(), "b = 2\n".into())
    );
    assert_eq!((id(file_a), id(file_b)), (id_a0, id_b0));
    relink(link_ab.as_ref(), "a.toml".as_ref());

    // Symlink retargeted A -> B after read fails revalidation.
    let trick = Trick::RetargetAfterRead(link_ab.into(), "b.toml".into());
    assert_eq!(with(trick, &set_link), 2);
    assert_eq!(traces(), refused);
    assert_eq!(
        (read(file_a), read(file_b)),
        ("a = 1\n".into(), "b = 2\n".into())
    );
    assert_eq!((id(file_a), id(file_b)), (id_a0, id_b0));

    // Resolved target A replaced by C after read fails revalidation.
    relink(link_ab.as_ref(), "a.toml".as_ref());
    let id_c0 = id(file_c);
    let trick = Trick::ReplaceAfterRead(file_a.into(), file_c.into());
    assert_eq!(with(trick, &set_link), 2);
    assert_eq!(traces(), refused);
    assert_eq!(read(file_a), "c = 3\n");
    assert_eq!(id(file_a), id_c0);

    // Direct regular file replaced by symlink after read fails revalidation.
    let victim_id = id(victim_path);
    let trick = Trick::RetargetAfterRead(direct_path.into(), "victim.toml".into());
    assert_eq!(with(trick, &["--set", "x=2", "-i", direct_path]), 2);
    assert_eq!(traces(), refused);
    assert!(is_link(direct_path));
    assert_eq!(read(victim_path), "victim = true\n");
    assert_eq!(id(victim_path), victim_id);

    // Symlink replaced by hardlink to same target inode fails on the changed kind of path.
    let hlink_id = id(hlink_target);
    let trick = Trick::HardLinkAfterRead(hlink_entry.into(), hlink_target.into());
    assert_eq!(with(trick, &["--set", "h=2", "-i", hlink_entry]), 2);
    assert_eq!(traces(), refused);
    assert!(fs::symlink_metadata(hlink_entry).unwrap().is_file());
    assert_eq!(read(hlink_target), "h = 1\n");
    assert_eq!(id(hlink_target), hlink_id);

    // Same-inode hardlink symlink retarget fails on resolved path change.
    let same_ino_id = id(same_ino_a);
    assert_eq!(id(same_ino_b), same_ino_id);
    let trick = Trick::RetargetAfterRead(same_ino_link.into(), "same_ino_b.toml".into());
    assert_eq!(with(trick, &["--set", "s=2", "-i", same_ino_link]), 2);
    assert_eq!(traces(), refused);
    for path in [same_ino_a, same_ino_b] {
        assert_eq!(read(path), "s = 1\n");
        assert_eq!(id(path), same_ino_id);
    }

    // Symlinked parent dir retargeted between hardlinked leaves (`current -> pdir_a` swapped to
    // `pdir_b`, both containing hardlinked `config.toml`): the identity and the path given still
    // match, so the parent's identity catches the swap and pdir_b's entry is not overwritten.
    let pcfg_id = id(pdir_a_cfg);
    assert_eq!(id(pdir_b_cfg), pcfg_id);
    assert_ne!(id(pdir_a), id(pdir_b));
    let trick = Trick::RetargetAfterRead(pdir_cur.into(), "pdir_b".into());
    let through = format!("{pdir_cur}/config.toml");
    assert_eq!(with(trick, &["--set", "p=2", "-i", &through]), 2);
    assert_eq!(traces(), refused);
    for path in [pdir_a_cfg, pdir_b_cfg] {
        assert_eq!(read(path), "p = 1\n");
        assert_eq!(id(path), pcfg_id);
    }
}

#[test]
fn tagged_decoder_mode_exits_1_on_invalid_toml_and_utf_8_while_keeping_exit_2_for_usage_i_o_and_get_parse_errors()
 {
    {
        let _world = enter(Stdout::Capture);
        let root = Dir::new();
        let good = &*root.write("good.toml", "a = 1\n");
        let bad = &*root.write("bad.toml", "a = [1,, 2]\n");
        let raw_bad = &*root.write("bad_utf8.toml", [0xff, 0xfe]);
        // The message of a refused document, after which nothing else was printed.
        #[track_caller]
        fn refused(code: i32, args: &[&str]) -> String {
            let (got, out, err) = run(args);
            assert_eq!((got, &*out), (code, ""), "{args:?}");
            err
        }

        assert_eq!(
            output("", &["--tagged", good]),
            "{\"a\":{\"type\":\"integer\",\"value\":\"1\"}}\n"
        );
        assert!(refused(1, &["--tagged", bad]).contains(&format!("{bad}:")));
        assert!(refused(1, &["--tagged", raw_bad]).contains("input is not valid UTF-8"));

        feed("a = [1,, 2]\n");
        assert!(refused(1, &["--tagged"]).contains("<stdin>:1:8:"));
        feed("= broken\n");
        assert!(refused(1, &["--tagged", "-"]).contains("<stdin>:"));
        feed([0xff, 0xfe]);
        let err = refused(1, &["--tagged"]);
        assert!(err.contains("<stdin>:1:1: input is not valid UTF-8 (byte 0)"));

        // TOML 1.1 construct rejected under `--toml 1.0 --tagged` exits 1; accepted under default
        // 1.1.
        let v11_doc = "at = 07:32\n";
        feed(v11_doc);
        assert!(refused(1, &["--toml", "1.0", "--tagged"]).contains("<stdin>:"));
        assert!(output(v11_doc, &["--tagged"]).contains("\"07:32:00\""));

        // `--tagged --get` preserves exit 1 for missing key and exit 2 for malformed TOML.
        assert_eq!(run(&["--tagged", "--get", "missing", good]).0, 1);
        refused(2, &["--tagged", "--get", "a", bad]);

        // Untagged mode and `--check` (with or without `--tagged`) keep exit 2 on malformed input.
        assert_eq!(run(&[bad]).0, 2);
        assert_eq!(run(&["--check", bad]).0, 2);
        assert_eq!(run(&["--tagged", "--check", bad]).0, 2);

        assert_eq!(run(&["--tagged", "--unknown"]).0, 2);
        assert_eq!(run(&["--toml", "0.5", "--tagged"]).0, 2);
        assert_eq!(run(&["--tagged", good, bad]).0, 2);
        assert_eq!(run(&["--tagged", &root.at("missing.toml")]).0, 2);
    }
    {
        let _world = enter(Stdout::BrokenPipe);
        assert_eq!(exec(&["--tagged", "-"]), 0);
    }
    let _world = enter(Stdout::Full);
    assert_eq!(exec(&["--tagged", "-"]), 2);
}
