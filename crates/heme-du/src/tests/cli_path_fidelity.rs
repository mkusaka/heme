//! `apps/bdu/cli_path_fidelity_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_du_cli::*;
#[allow(unused_imports)]
use crate::tests_du_ncdu::*;
#[allow(unused_imports)]
use crate::tests_du_scan::*;
#[allow(unused_imports)]
use crate::tests_du::*;
#[allow(unused_imports)]
use crate::tests_du_tui::*;
#[allow(unused_imports)]
use crate::tests_report_parity::*;
#[allow(unused_imports)]
use crate::tests_sum_fast::*;

#[test]
fn bdu_raw_argv_preserves_non_utf_8_o_f_paths_refuses_bad_utf_8_flags_and_isolates_u_fffd_siblings() {
rt::testing::check(|| {
let o_arg: Bytes = heme_cli::raw_arg("-oexp-", &[0xff]);
let dd: Bytes = heme_cli::raw_arg("--", &[]);
let p_arg: Bytes = heme_cli::raw_arg("-dir-", &[0xfe]);
let opts: AppOpts = parse_raw_args(&[o_arg, dd, p_arg])?;
assert!(matches!(&opts.raw_export_file, Some(ep) if ep.view_of() == b"exp-\xff"));
assert!(opts.raw_paths.len() == 1 && &opts.raw_paths[0] == b"-dir-\xfe");
let bad_sort: Bytes = heme_cli::raw_arg("--sort=", &[0xff]);
let bad_msg: Str = match 'try_1: {
let _ = match parse_raw_args(&[bad_sort]) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(Str::lit("<ok>"))
} { Ok(v) => v, Err(rt::OneOf2::B(Fault::UsageNamed(message))) => message, Err(e) => return Err(e.into()), };
heme_cli::assert_bad_utf8_named(&bad_msg, 1);
if !cfg!(target_os = "linux") {
return Ok(());
}
{
let _layer_2 = rt::tasks::deterministic();
let _layer_3 = rt::sys::SystemFs::provide();
let _layer_4 = rt::sys::SystemEnv::provide();
let _layer_5 = rt::sys::clock::Live::provide();
let _layer_6 = rt::sys::stdio::Capture::provide();

let td = rt::TempDir::with_prefix("bdu-raw-pf")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let dir: Str = rt::TempDir::path(td);
let scan_dir: Str = rt::text(&[&dir, &"/tree"]);
rt::sys::fs::make_dir_all(&scan_dir)?;
rt::sys::write_text(&rt::text(&[&scan_dir, &"/a.txt"]), "hello")?;
let raw_exp: Bytes = heme_cli::raw_arg(&rt::text(&[&dir, &"/ncdu-"]), &[0xff, 46, 106, 115, 111, 110]);
let fffd_exp: Str = rt::text(&[&dir, &"/ncdu-\u{FFFD}.json"]);
rt::sys::write_text(&fffd_exp, "SENTINEL")?;
let o_flag: Bytes = heme_cli::raw_arg("-o", &[]);
let tree_arg: Bytes = heme_cli::raw_arg(&scan_dir, &[]);
let exp_vec: Vec<Bytes> = vec![o_flag, rt::clone_vec(&raw_exp), tree_arg];
assert_eq!(run_with_raw_args(&exp_vec)?, 0);
assert_eq!(&*rt::sys::fs::read_text(&fffd_exp)?, "SENTINEL");
let f_flag: Bytes = heme_cli::raw_arg("-f", &[]);
let json_flag: Bytes = heme_cli::raw_arg("--json", &[]);
let imp_vec: Vec<Bytes> = vec![f_flag, raw_exp, json_flag];
assert_eq!(run_with_raw_args(&imp_vec)?, 0);
assert!(rt::sys::stdio::Capture::stdout_text()?.contains("a.txt"));
Ok(())
}
});
}
