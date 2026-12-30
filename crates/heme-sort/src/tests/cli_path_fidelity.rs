//! `apps/bsort/cli_path_fidelity_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_bsort::*;
#[allow(unused_imports)]
use crate::tests_version_sort::*;

/// Runs `exec_raw_with_prog_status` with `CLI_PROG` for tests without re-raising a caught
/// signal against the host process.
pub(crate) fn exec_raw(raw: &[Bytes]) -> u8 {
let (code, _) = exec_raw_with_prog_status(CLI_PROG, raw);
code
}

#[test]
fn bsort_raw_argv_preserves_non_utf_8_o_t_operands_stdin_memfs_inode_isolation_and_u_fffd_siblings() {
rt::testing::check(|| {
let bad_out: Bytes = heme_cli::raw_arg("-oout-", &[0xff]);
let lit_fffd: Bytes = heme_cli::raw_arg("in-\u{FFFD}", &[]);
let dd: Bytes = heme_cli::raw_arg("--", &[]);
let bad_op: Bytes = heme_cli::raw_arg("-in-", &[0xfe]);
let lit_dash: Bytes = heme_cli::raw_arg("-", &[]);
let parsed: Options = cli_parse_raw_args_for(Os::Linux, "hsort", &[bad_out, lit_fffd, dd, bad_op, lit_dash], 7, CliContext { physical: CLI_PHYS_BYTES, max_batch: 1018 })?;
assert!(matches!(&parsed.output_path, Some(op) if op.view_of() == &[111, 117, 116, 45, 0xff]));
assert_eq!(parsed.files.len() as u64, 3);
assert_eq!(&*parsed.files[0].to_str()?, "in-\u{FFFD}");
assert!(parsed.files[1].view_of() == &[45, 105, 110, 45, 0xfe]);
assert!(parsed.files[2].is_dash());
// Non-UTF-8 non-path option fails closed with 1-based index and never echoes U+FFFD, even after --help.
let bad_k: Bytes = heme_cli::raw_arg("-k", &[0x80]);
let bad_msg: Str = match 'try_1: {
let _ = match cli_parse_raw_args("hsort", &[bad_k], 7, CliContext { physical: CLI_PHYS_BYTES, max_batch: 1018 }) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(Str::lit("<ok>"))
} { Ok(v) => v, Err(SortFault::OptionError(msg)) => msg.clone(), Err(e) => return Err(e.clone().into()), };
heme_cli::assert_bad_utf8_named(&bad_msg, 1);
let help_bogus_msg: Str = match 'try_2: {
let _ = match cli_parse_raw_args("hsort", &[heme_cli::raw_arg("--help", &[]), heme_cli::raw_arg("--bogus", &[]), heme_cli::raw_arg("bad_", &[0xff])], 7, CliContext { physical: CLI_PHYS_BYTES, max_batch: 1018 }) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
Ok(Str::lit("<ok>"))
} { Ok(v) => v, Err(SortFault::OptionError(msg)) => msg, Err(e) => return Err(e.into()), };
assert_eq!(&*help_bogus_msg, &*heme_cli::bad_utf8(3, 4, 0xff));
// MemFs inode isolation: two distinct MemFs files at paths hardlinked on host disk must NOT alias.
{
let htd = {
let _layer_3 = rt::sys::SystemFs::provide();
let _layer_4 = rt::sys::SystemEnv::provide();

rt::TempDir::with_prefix("bsort-memfs-hl")?
};
let end_5__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_5: {
rt::Flow::Value({
let hdir: Str = rt::TempDir::path(&htd);
let ha: Str = rt::text(&[&hdir, &"/a.txt"]);
let hb: Str = rt::text(&[&hdir, &"/b.txt"]);
{
let _layer_6 = rt::sys::SystemFs::provide();

match rt::sys::write_text(&ha.clone(), "host\n") { Ok(v) => v, Err(e) => break 'defer_5 rt::Flow::Return(Err(e.into())) };
match rt::sys::fs::link_os(&rt::OsPath::from_str(&ha.clone()), &rt::OsPath::from_str(&hb.clone())) { Ok(v) => v, Err(e) => break 'defer_5 rt::Flow::Return(Err(e.into())) }
}
{
let _layer_7 = rt::sys::MemFs::provide();

match rt::sys::fs::make_dir_all(&hdir.clone()) { Ok(v) => v, Err(e) => break 'defer_5 rt::Flow::Return(Err(e.into())) };
match rt::sys::fs::write(&ha.clone(), &vec![1]) { Ok(v) => v, Err(e) => break 'defer_5 rt::Flow::Return(Err(e.into())) };
match rt::sys::fs::write(&hb.clone(), &vec![2]) { Ok(v) => v, Err(e) => break 'defer_5 rt::Flow::Return(Err(e.into())) };
let pa = rt::OsPath::from_str(&ha);
assert!(!io_output_overlaps_inputs_os(&pa, &vec![rt::OsPath::from_str(&hb)]));
}
})
};
{
let _layer_8 = rt::sys::SystemFs::provide();
let _layer_9 = rt::sys::SystemEnv::provide();

rt::TempDir::close_quiet(htd);
}
match end_5__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => return v,
}
}
// Hermetic `-- -` reads stdin even when `./-` exists; `./-`, `-- ./-`, and `-- -file` read literal files.
{
let _layer_18 = rt::tasks::deterministic();
let _layer_19 = rt::sys::MemFs::provide();
let _layer_20 = rt::sys::env::Test::provide();
let _layer_21 = rt::sys::SystemProcess::provide();
let _layer_22 = rt::sys::signals::Live::provide();
let _layer_23 = FallbackDarwinHostMem::provide();

rt::sys::write_text("./-", "z_file\na_file\n")?;
let end_10__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_10: {
rt::Flow::Value({
match rt::sys::write_text("-file", "z_flagfile\na_flagfile\n") { Ok(v) => v, Err(e) => break 'defer_10 rt::Flow::Return(Err(e.into())) };
let end_11__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_11: {
rt::Flow::Value({
{
let _layer_12 = rt::sys::stdio::Capture::provide();

rt::sys::stdio::Capture::feed_text("z_stdin\na_stdin\n");
let code_dd: u8 = exec_raw(&[heme_cli::raw_arg("--", &[]), heme_cli::raw_arg("-", &[])]);
assert_eq!(code_dd, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_11 rt::Flow::Return(Err(e.into())) }), "a_stdin\nz_stdin\n");
}
{
let _layer_13 = rt::sys::stdio::Capture::provide();

rt::sys::stdio::Capture::feed_text("z_stdin\na_stdin\n");
let code_lit: u8 = exec_raw(&[heme_cli::raw_arg("./-", &[])]);
assert_eq!(code_lit, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_11 rt::Flow::Return(Err(e.into())) }), "a_file\nz_file\n");
}
{
let _layer_14 = rt::sys::stdio::Capture::provide();

rt::sys::stdio::Capture::feed_text("z_stdin\na_stdin\n");
let code_dd_lit: u8 = exec_raw(&[heme_cli::raw_arg("--", &[]), heme_cli::raw_arg("./-", &[])]);
assert_eq!(code_dd_lit, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_11 rt::Flow::Return(Err(e.into())) }), "a_file\nz_file\n");
}
{
let _layer_15 = rt::sys::stdio::Capture::provide();

let code_dd_file: u8 = exec_raw(&[heme_cli::raw_arg("--", &[]), heme_cli::raw_arg("-file", &[])]);
assert_eq!(code_dd_file, 0);
assert_eq!(&*(match rt::sys::stdio::Capture::stdout_text() { Ok(v) => v, Err(e) => break 'defer_11 rt::Flow::Return(Err(e.into())) }), "a_flagfile\nz_flagfile\n");
}
})
};
let _ = match 'try_16: {
match rt::sys::fs::remove("-file") { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
match end_11__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => break 'defer_10 rt::Flow::Return(v),
}
})
};
let _ = match 'try_17: {
match rt::sys::fs::remove("./-") { Ok(v) => v, Err(e) => break 'try_17 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
match end_10__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => return v,
}
}
if !cfg!(target_os = "linux") {
return Ok(());
}
{
let _layer_24 = rt::tasks::deterministic();
let _layer_25 = rt::sys::SystemFs::provide();
let _layer_26 = rt::sys::SystemEnv::provide();
let _layer_27 = rt::sys::SystemProcess::provide();
let _layer_28 = rt::sys::signals::Live::provide();
let _layer_29 = FallbackDarwinHostMem::provide();
let _layer_30 = rt::sys::stdio::Capture::provide();

let td = rt::TempDir::with_prefix("bsort-raw-pf")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let dir: Str = rt::TempDir::path(td);
let raw_in_b: Bytes = heme_cli::raw_arg(&rt::text(&[&dir, &"/in-"]), &[0xff]);
let fffd_in: Str = rt::text(&[&dir, &"/in-\u{FFFD}"]);
let raw_out_b: Bytes = heme_cli::raw_arg(&rt::text(&[&dir, &"/out-"]), &[0xfe]);
let fffd_out: Str = rt::text(&[&dir, &"/out-\u{FFFD}"]);
let raw_in_os: OsPath = rt::OsPath::from_bytes(&raw_in_b);
let raw_out_os: OsPath = rt::OsPath::from_bytes(&raw_out_b);
rt::sys::fs::write_atomic_os(&raw_in_os, b"z\na\n")?;
rt::sys::write_text(&fffd_in, "SENTINEL_IN\n")?;
rt::sys::write_text(&fffd_out, "SENTINEL_OUT\n")?;
let attached_o: Bytes = heme_cli::raw_arg(&rt::text(&[&"-o", &dir, &"/out-"]), &[0xfe]);
let code: u8 = exec_raw(&[attached_o, heme_cli::raw_arg("--", &[]), raw_in_b]);
assert_eq!(code, 0);
let sorted_bytes: Vec<u8> = rt::sys::fs::read_os(&raw_out_os)?;
assert!(&sorted_bytes == b"a\nz\n");
assert_eq!(&*rt::sys::fs::read_text(&fffd_in)?, "SENTINEL_IN\n");
assert_eq!(&*rt::sys::fs::read_text(&fffd_out)?, "SENTINEL_OUT\n");
Ok(())
}
});
}

pub(crate) fn pf_raw(p: &str, t: &[u8]) -> Bytes {
heme_cli::raw_arg(p, t)
}

pub(crate) fn pf_eq(got: &OsPath, p: &str, t: &[u8]) -> bool {
let want: Bytes = pf_raw(p, t);
got.eq_bytes(&want)
}

pub(crate) fn pf_ctx() -> CliContext {
CliContext { physical: CLI_PHYS_BYTES, max_batch: cli_max_batch(1024) }
}

pub(crate) fn pf_err_for(os: Os, raw: &[Bytes]) -> Str {
match 'try_31: {
let _ = match cli_parse_raw_args_for(os, "hsort", raw, 7, pf_ctx()) { Ok(v) => v, Err(e) => break 'try_31 Err(e) };
Ok(Str::lit("<ok>"))
} { Ok(v) => v, Err(SortFault::Usage(msg)) => msg, Err(SortFault::OptionError(msg)) => msg, Err(SortFault::Choice { msg, .. }) => msg, Err(SortFault::Io(msg)) => msg, Err(SortFault::Interrupted(..)) => Str::lit("<interrupted>"), Err(SortFault::BrokenPipe) => Str::lit("<broken pipe>"), }
}

pub(crate) fn pf_err(raw: &[Bytes]) -> Str {
pf_err_for(target_os(), raw)
}

#[test]
fn unified_raw_argv_scanner_covers_paths_separators_missing_args_repeats_and_help_version_tails() {
rt::testing::check(|| {
// Missing option arguments and invalid short flag clusters.
assert_eq!(&*pf_err(&[pf_raw("-o", &[])]), "option requires an argument -- 'o'");
assert_eq!(&*pf_err(&[pf_raw("-k", &[])]), "option requires an argument -- 'k'");
assert_eq!(&*pf_err(&[pf_raw("-t", &[])]), "option requires an argument -- 't'");
assert_eq!(&*pf_err(&[pf_raw("-T", &[])]), "option requires an argument -- 'T'");
assert_eq!(&*pf_err(&[pf_raw("--output", &[])]), "option '--output' requires an argument");
assert_eq!(&*pf_err(&[pf_raw("--key", &[])]), "option '--key' requires an argument");
assert_eq!(&*pf_err(&[pf_raw("--field-separator", &[])]), "option '--field-separator' requires an argument");
assert_eq!(&*pf_err(&[pf_raw("-nx", &[])]), "invalid option -- 'x'");
assert_eq!(&*pf_err(&[pf_raw("-", &[0xff])]), &*heme_cli::bad_utf8(1, 1, 0xff));
// --help and --version switch the scanner to tail validation; first one wins.
let ver_first: Options = cli_parse_raw_args("hsort", &[pf_raw("--version", &[]), pf_raw("--help", &[])], 7, pf_ctx())?;
assert!(matches!(ver_first.action, CliAction::Version));
let help_missing: Options = cli_parse_raw_args("hsort", &[pf_raw("--help", &[]), pf_raw("-o", &[])], 7, pf_ctx())?;
assert!(matches!(help_missing.action, CliAction::Help) && matches!(help_missing.output_path, None));
let help_conflict: Options = cli_parse_raw_args("hsort", &[pf_raw("--help", &[]), pf_raw("-c", &[]), pf_raw("-C", &[]), pf_raw("--unique=val", &[])], 7, pf_ctx())?;
assert!(matches!(help_conflict.action, CliAction::Help) && matches!(help_conflict.check, CheckMode::None));
// Tail validation rejects malformed UTF-8 in option names and non-path values.
assert_eq!(&*pf_err(&[pf_raw("--help", &[]), pf_raw("-ta", &[0xff])]), &*heme_cli::bad_utf8(2, 3, 0xff));
assert_eq!(&*pf_err(&[pf_raw("--help", &[]), pf_raw("--check=", &[0xfe])]), &*heme_cli::bad_utf8(2, 8, 0xfe));
assert_eq!(&*pf_err(&[pf_raw("--help", &[]), pf_raw("--unique=", &[0xfd])]), &*heme_cli::bad_utf8(2, 9, 0xfd));
assert_eq!(&*pf_err(&[pf_raw("--help", &[]), pf_raw("--bogus=a", &[0xfe])]), &*heme_cli::bad_utf8(2, 9, 0xfe));
assert_eq!(&*pf_err(&[pf_raw("--help", &[]), pf_raw("--", &[0xff])]), &*heme_cli::bad_utf8(2, 2, 0xff));
assert_eq!(&*pf_err(&[pf_raw("--help", &[]), pf_raw("-nx", &[]), pf_raw("bad", &[0xff])]), &*heme_cli::bad_utf8(3, 3, 0xff));
assert_eq!(&*pf_err(&[pf_raw("--help", &[]), pf_raw("--bogus", &[]), pf_raw("-o", &[]), pf_raw("out", &[0xff])]), &*heme_cli::bad_utf8(4, 3, 0xff));
// Windows enforces strict UTF-8 on separate and attached -o/-T/-t values in run and tail mode.
assert_eq!(&*pf_err_for(Os::Windows, &[pf_raw("-o", &[]), pf_raw("out", &[0xff])]), &*heme_cli::bad_utf8(2, 3, 0xff));
assert_eq!(&*pf_err_for(Os::Windows, &[pf_raw("--output", &[]), pf_raw("out", &[0xff])]), &*heme_cli::bad_utf8(2, 3, 0xff));
assert_eq!(&*pf_err_for(Os::Windows, &[pf_raw("-T", &[]), pf_raw("tmp", &[0xfe])]), &*heme_cli::bad_utf8(2, 3, 0xfe));
assert_eq!(&*pf_err_for(Os::Windows, &[pf_raw("--temporary-directory", &[]), pf_raw("tmp", &[0xfe])]), &*heme_cli::bad_utf8(2, 3, 0xfe));
assert_eq!(&*pf_err_for(Os::Windows, &[pf_raw("-t", &[]), pf_raw("", &[0xfd])]), &*heme_cli::bad_utf8(2, 0, 0xfd));
assert_eq!(&*pf_err_for(Os::Windows, &[pf_raw("-nt", &[]), pf_raw("", &[0xfd])]), &*heme_cli::bad_utf8(2, 0, 0xfd));
assert_eq!(&*pf_err_for(Os::Windows, &[pf_raw("--field-separator", &[]), pf_raw("", &[0xfd])]), &*heme_cli::bad_utf8(2, 0, 0xfd));
assert_eq!(&*pf_err_for(Os::Windows, &[pf_raw("-oout", &[0xff])]), &*heme_cli::bad_utf8(1, 5, 0xff));
assert_eq!(&*pf_err_for(Os::Windows, &[pf_raw("--output=out", &[0xff])]), &*heme_cli::bad_utf8(1, 12, 0xff));
assert_eq!(&*pf_err_for(Os::Windows, &[pf_raw("--help", &[]), pf_raw("-o", &[]), pf_raw("out", &[0xff])]), &*heme_cli::bad_utf8(3, 3, 0xff));
assert_eq!(&*pf_err_for(Os::Windows, &[pf_raw("--", &[]), pf_raw("-in-", &[0xfe])]), &*heme_cli::bad_utf8(2, 4, 0xfe));
let win_ok: Options = cli_parse_raw_args_for(Os::Windows, "hsort", &[pf_raw("-o", &[]), pf_raw("out.txt", &[]), pf_raw("-T", &[]), pf_raw("tmp", &[]), pf_raw("-t", &[]), pf_raw("\\0", &[])], 7, pf_ctx())?;
assert!(matches!(&win_ok.output_path, Some(wop) if pf_eq(wop, "out.txt", &[]) && matches!(win_ok.sep, Some(0))));
// Non-UTF-8 -o / -T / operands and raw single-byte -t pass through Options without lossy conversion.
let opts: Options = cli_parse_raw_args("hsort", &[pf_raw("--output=long-", &[0xf1]), pf_raw("-Ttmp1-", &[0xf2]), pf_raw("--temporary-directory=tmp2-", &[0xf3]), pf_raw("-T", &[]), pf_raw("tmp3-", &[0xf4]), pf_raw("-t", &[0xff]), pf_raw("-u", &[]), pf_raw("-u", &[]), pf_raw("--", &[]), pf_raw("op-", &[0xf5])], 7, pf_ctx())?;
assert!(matches!(opts.action, CliAction::Run) && opts.unique);
assert!(matches!(opts.sep, Some(s) if s == 0xff));
assert!(matches!(&opts.output_path, Some(op) if pf_eq(op, "long-", &[0xf1])));
assert_eq!(opts.temp_dirs.len() as u64, 3);
assert!(pf_eq(&opts.temp_dirs[0], "tmp1-", &[0xf2]));
assert!(pf_eq(&opts.temp_dirs[1], "tmp2-", &[0xf3]));
assert!(pf_eq(&opts.temp_dirs[2], "tmp3-", &[0xf4]));
assert!(opts.files.len() == 1 && pf_eq(&opts.files[0], "op-", &[0xf5]));
// Separate-word single-byte -t and \0; multi-byte non-UTF-8 -t fails with Utf8Error.
let sep_next: Options = cli_parse_raw_args("hsort", &[pf_raw("-t", &[]), pf_raw("", &[0xfe])], 7, pf_ctx())?;
assert!(matches!(sep_next.sep, Some(s) if s == 0xfe));
let sep_nul: Options = cli_parse_raw_args("hsort", &[pf_raw("-t", &[]), pf_raw("\\0", &[])], 7, pf_ctx())?;
assert!(matches!(sep_nul.sep, Some(s) if s == 0));
assert_eq!(&*pf_err(&[pf_raw("-t", &[]), pf_raw("a", &[0xff])]), &*heme_cli::bad_utf8(2, 1, 0xff));
// Repeated -o compares raw OsPath bytes rather than lossy display text.
assert_eq!(&*pf_err(&[pf_raw("-oa", &[0xff]), pf_raw("-oa", &[0xff])]), "<ok>");
assert_eq!(&*pf_err(&[pf_raw("-oa", &[0xff]), pf_raw("-oa", &[0xfe])]), "multiple output files specified");
assert_eq!(&*pf_err(&[pf_raw("-c", &[]), pf_raw("-oout", &[0xff])]), "options '-co' are incompatible");
let extra_bytes: Bytes = pf_raw("b", &[0xff]);
let extra_path: OsPath = rt::OsPath::from_bytes(&extra_bytes);
let shown: Str = extra_path.display_safe();
assert_eq!(&*pf_err(&[pf_raw("-c", &[]), pf_raw("a", &[]), pf_raw("b", &[0xff])]), &*rt::text(&[&"extra operand '", &shown, &"' not allowed with -c"]));
// Tail mode permits non-UTF-8 path values, single-byte -t, and operands after -- when no unknown flag preceded them.
let help_raw: Options = cli_parse_raw_args("hsort", &[pf_raw("--help", &[]), pf_raw("-o", &[]), pf_raw("out", &[0xff]), pf_raw("-Ttmp", &[0xfe]), pf_raw("-t", &[0xfd]), pf_raw("--", &[]), pf_raw("--bogus", &[]), pf_raw("file", &[0xfc])], 7, pf_ctx())?;
assert!(matches!(help_raw.action, CliAction::Help) && matches!(help_raw.output_path, None) && help_raw.temp_dirs.is_empty() && matches!(help_raw.sep, None) && help_raw.files.is_empty());
Ok(())
});
}
