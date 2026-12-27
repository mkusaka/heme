//! `apps/bbat/cli_path_fidelity_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_bbat_cli_render::*;
#[allow(unused_imports)]
use crate::tests_bbat_lex::*;
#[allow(unused_imports)]
use crate::tests_detect_git::*;
#[allow(unused_imports)]
use crate::tests_io_pager::*;

#[test]
fn bbat_raw_argv_preserves_non_utf_8_file_operands_refuses_bad_utf_8_options_and_isolates_u_fffd_sibling() {
rt::testing::check(|| {
{
let _layer_1 = rt::sys::SystemFs::provide();
let _layer_2 = rt::sys::SystemEnv::provide();
let _layer_3 = rt::sys::SystemProcess::provide();
let _layer_4 = rt::sys::signals::Live::provide();
let _layer_5 = rt::sys::tty::Live::provide();
let _layer_6 = rt::sys::stdio::Capture::provide();

let dd: Bytes = heme_cli::raw_arg("--", &[]);
let raw_op: Bytes = heme_cli::raw_arg("-file-", &[0xff]);
match parse_cli_args(&vec![rt::clone_vec(&dd), raw_op])? {
CliAction::Run(cfg) => {
assert_eq!(cfg.inputs.len() as u64, 1);
assert!(!cfg.inputs[0].is_stdin && cfg.inputs[0].os_path.view_of() == b"-file-\xff");
},
_ => { assert!(false); },
}
let bad_flag: Bytes = heme_cli::raw_arg("--theme=", &[0xff]);
assert!(exec_raw_words(&vec![bad_flag]) != 0);
heme_cli::assert_bad_utf8_named(&rt::sys::stdio::Capture::stderr_text()?, 1);
if !cfg!(target_os = "linux") {
return Ok(());
}
rt::sys::stdio::Capture::clear_stdout();
rt::sys::stdio::Capture::clear_stderr();
let td = rt::TempDir::with_prefix("bbat-raw-pf")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let dir: Str = rt::TempDir::path(td);
let raw_in: Bytes = heme_cli::raw_arg(&rt::text(&[&dir, &"/p-"]), &[0xff]);
let fffd_in: Str = rt::text(&[&dir, &"/p-\u{FFFD}"]);
rt::sys::fs::write_atomic_os(&rt::OsPath::from_bytes(&raw_in), b"RAW_OK\n")?;
rt::sys::write_text(&fffd_in, "FFFD_WRONG\n")?;
let pp: Bytes = heme_cli::raw_arg("-pp", &[]);
assert_eq!(exec_raw_words(&vec![pp, dd, raw_in]), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "RAW_OK\n");
Ok(())
}
});
}

#[test]
fn raw_operands_survive_interleaved_flags_a_separate_option_value_still_needs_utf_8() {
rt::testing::check(|| {
{
let _layer_7 = rt::sys::env::Test::provide();

let file = heme_cli::raw_arg("src-", &[0xfe]);
let lang = heme_cli::raw_arg("-l", &[]);
let rust = heme_cli::raw_arg("rust", &[]);
let dash = heme_cli::raw_arg("-", &[]);
let stop = heme_cli::raw_arg("--", &[]);
let interleaved: Vec<Bytes> = vec![rt::clone_vec(&file), rt::clone_vec(&lang), rust, rt::clone_vec(&dash), stop, dash];
// `cli.matches_bytes` disables raw-byte operand relaxation on Windows (`os == 2u8`),
// where non-UTF-8 `file` fails closed with `Fault.Usage`.
{
match parse_cli_args(&interleaved)? {
CliAction::Run(cfg) => {
assert!(cfg.language == Some(Str::lit("rust")));
assert_eq!(cfg.inputs.len() as u64, 3);
assert!(cfg.inputs[0].os_path.eq_bytes(b"src-\xfe"));
assert!(cfg.inputs[1].is_stdin && !cfg.inputs[2].is_stdin);
},
_ => { assert!(false); },
}
}
match heme_cli::matches_bytes_target(command_spec(), &interleaved, 2) {
Err(heme_cli::Usage { code, message, .. }) => {
assert!(code == 2 && message.contains(&*heme_cli::bad_utf8(1, 4, 0xfe)));
},
_ => { assert!(false); },
}
let got = parse_cli_args(&vec![lang, file]);
match got {
Err(Fault::Usage(msg)) => { { assert!(msg.contains(&*heme_cli::bad_utf8(2, 4, 0xfe))); }; Ok(()) },
_ => { { assert!(false); }; Ok(()) },
}
}
});
}
