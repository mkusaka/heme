//! `apps/bcsv/cli_path_fidelity_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_bcsv::*;

#[test]
fn bcsv_raw_argv_preserves_non_utf_8_file_refuses_bad_utf_8_flags_and_help_v_bad_operands_and_isolates_u_fffd_sibling() {
rt::testing::check(|| {
{
let cmd: Bytes = heme_cli::raw_arg("count", &[]);
let dd: Bytes = heme_cli::raw_arg("--", &[]);
let raw_f: Bytes = heme_cli::raw_arg("rows-", &[0xff, 46, 99, 115, 118]);
let o: Opts = parse_raw(&[cmd, dd, raw_f])?;
match &o.input {
Input::File(path) => { assert!(path.view_of() == b"rows-\xff.csv"); },
Input::ImplicitStdin | Input::ExplicitStdin => { assert!(false); },
}
}
{
let _layer_1 = rt::sys::SystemFs::provide();
let _layer_2 = rt::sys::SystemEnv::provide();
let _layer_3 = rt::sys::stdio::Capture::provide();
let _layer_4 = StreamOnly::provide();

let cmd: Bytes = heme_cli::raw_arg("count", &[]);
let dd: Bytes = heme_cli::raw_arg("--", &[]);
let bad_d: Bytes = heme_cli::raw_arg("-d", &[0xff]);
assert_eq!(exec_raw(&[bad_d, rt::clone_vec(&cmd)]), 2);
heme_cli::assert_bad_utf8_named(&rt::sys::stdio::Capture::stderr_text()?, 1);
// `--help` and `-V` fail closed on non-UTF-8 COMMAND, non-file ARGS, and extra operands.
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_raw(&[heme_cli::raw_arg("--help", &[]), heme_cli::raw_arg("bad_cmd_", &[0xff])]), 2);
assert!(rt::sys::stdio::Capture::stderr_text()?.contains(&*heme_cli::bad_utf8(2, 8, 0xff)));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_raw(&[heme_cli::raw_arg("--help", &[]), heme_cli::raw_arg("select", &[]), heme_cli::raw_arg("col_", &[0xfe])]), 2);
assert!(rt::sys::stdio::Capture::stderr_text()?.contains(&*heme_cli::bad_utf8(3, 4, 0xfe)));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_raw(&[heme_cli::raw_arg("--help", &[]), rt::clone_vec(&cmd), heme_cli::raw_arg("ok.csv", &[]), heme_cli::raw_arg("extra_", &[0x80])]), 2);
assert!(rt::sys::stdio::Capture::stderr_text()?.contains(&*heme_cli::bad_utf8(4, 6, 0x80)));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_raw(&[heme_cli::raw_arg("-V", &[]), heme_cli::raw_arg("bad_", &[0xff])]), 2);
assert!(rt::sys::stdio::Capture::stderr_text()?.contains(&*heme_cli::bad_utf8(2, 4, 0xff)));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_raw(&[heme_cli::raw_arg("-Vh", &[]), heme_cli::raw_arg("bad_", &[0xff])]), 2);
assert!(rt::sys::stdio::Capture::stderr_text()?.contains(&*heme_cli::bad_utf8(2, 4, 0xff)));
rt::sys::stdio::Capture::clear_stderr();
assert_eq!(exec_raw(&[heme_cli::raw_arg("--completions=zsh", &[]), heme_cli::raw_arg("bad_", &[0xfe])]), 2);
assert!(rt::sys::stdio::Capture::stderr_text()?.contains(&*heme_cli::bad_utf8(2, 4, 0xfe)));
if !cfg!(target_os = "linux") {
return Ok(());
}
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
let td = rt::TempDir::with_prefix("bcsv-raw-pf")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let dir: Str = rt::TempDir::path(td);
let raw_in: Bytes = heme_cli::raw_arg(&rt::text(&[&dir, &"/t-"]), &[0xff, 46, 99, 115, 118]);
let fffd_in: Str = rt::text(&[&dir, &"/t-\u{FFFD}.csv"]);
heme_cli::seed_sibling(&raw_in, &[104, 10, 49, 10, 50, 10], &fffd_in, b"h\n9\n")?;
assert_eq!(exec_raw(&[cmd, rt::clone_vec(&dd), rt::clone_vec(&raw_in)]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "2\t1\n");
// Raw non-UTF-8 `-o`, `-o<PATH>`, and `--output=<PATH>` for `bcsv index` (isolating U+FFFD sibling).
let idx_cmd: Bytes = heme_cli::raw_arg("index", &[]);
let fl_o: Bytes = heme_cli::raw_arg("-o", &[]);
let raw_idx1: Bytes = heme_cli::raw_arg(&rt::text(&[&dir, &"/out-"]), &[0xff, 46, 105, 100, 120]);
let fffd_idx1: Str = rt::text(&[&dir, &"/out-\u{FFFD}.idx"]);
assert_eq!(exec_raw(&[rt::clone_vec(&idx_cmd), fl_o, rt::clone_vec(&raw_idx1), rt::clone_vec(&dd), rt::clone_vec(&raw_in)]), 0);
assert!(rt::sys::fs::exists_os(&rt::OsPath::from_bytes(&raw_idx1))?);
assert!(!rt::sys::fs::exists(&fffd_idx1)?);
let raw_idx2_arg: Bytes = heme_cli::raw_arg(&rt::text(&[&"--output=", &dir, &"/out2-"]), &[0xfe, 46, 105, 100, 120]);
let raw_idx2_path: Bytes = heme_cli::raw_arg(&rt::text(&[&dir, &"/out2-"]), &[0xfe, 46, 105, 100, 120]);
assert_eq!(exec_raw(&[rt::clone_vec(&idx_cmd), raw_idx2_arg, rt::clone_vec(&dd), rt::clone_vec(&raw_in)]), 0);
assert!(rt::sys::fs::exists_os(&rt::OsPath::from_bytes(&raw_idx2_path))?);
let raw_idx3_arg: Bytes = heme_cli::raw_arg(&rt::text(&[&"-o", &dir, &"/out3-"]), &[0xfd, 46, 105, 100, 120]);
let raw_idx3_path: Bytes = heme_cli::raw_arg(&rt::text(&[&dir, &"/out3-"]), &[0xfd, 46, 105, 100, 120]);
assert_eq!(exec_raw(&[idx_cmd, raw_idx3_arg, dd, raw_in]), 0);
assert!(rt::sys::fs::exists_os(&rt::OsPath::from_bytes(&raw_idx3_path))?);
Ok(())
}
});
}
