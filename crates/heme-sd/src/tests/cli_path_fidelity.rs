//! `apps/blood-sd/cli_path_fidelity_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_class::*;
#[allow(unused_imports)]
use crate::tests_literal::*;
#[allow(unused_imports)]
use crate::tests_pivot::*;
#[allow(unused_imports)]
use crate::tests_preview::*;
#[allow(unused_imports)]
use crate::tests_regex::*;
#[allow(unused_imports)]
use crate::tests_sd::*;
#[allow(unused_imports)]
use crate::tests_stream::*;

#[test]
fn blood_sd_raw_argv_preserves_non_utf_8_file_operands_refuses_bad_utf_8_patterns_and_isolates_u_fffd_siblings() {
rt::testing::check(|| {
let find_a: Bytes = heme_cli::raw_arg("before", &[]);
let rep_a: Bytes = heme_cli::raw_arg("after", &[]);
let dd: Bytes = heme_cli::raw_arg("--", &[]);
let raw_f: Bytes = heme_cli::raw_arg("-target-", &[0xff]);
let opts: Options = parse_raw(&[rt::clone_vec(&dd), rt::clone_vec(&find_a), rt::clone_vec(&rep_a), raw_f])?;
assert_eq!(opts.raw_files.len() as u64, 1);
assert!(matches!(&opts.raw_files[0], Some(p) if p.view_of() == b"-target-\xff"));
let bad_find: Bytes = heme_cli::raw_arg("pat", &[0xff]);
{
let _layer_1 = rt::sys::SystemFs::provide();
let _layer_2 = rt::sys::SystemEnv::provide();
let _layer_3 = rt::sys::stdio::Capture::provide();

let bad_code = run_raw(&[bad_find, rt::clone_vec(&rep_a)]);
assert_eq!(bad_code, 2);
let stderr = rt::sys::stdio::Capture::stderr_text().unwrap_or_default();
heme_cli::assert_bad_utf8_named(&stderr, 1);
if !cfg!(target_os = "linux") {
return Ok(());
}
let td = rt::TempDir::with_prefix("bsd-raw-pf")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let dir: Str = rt::TempDir::path(td);
let raw_in: Bytes = heme_cli::raw_arg(&rt::text(&[&dir, &"/item-"]), &[0xff]);
let fffd_in: Str = rt::text(&[&dir, &"/item-\u{FFFD}"]);
rt::sys::fs::write_atomic_os(&rt::OsPath::from_bytes(&raw_in), b"before\n")?;
rt::sys::write_text(&fffd_in, "before\n")?;
let ok_code = run_raw(&[find_a, rep_a, dd, rt::clone_vec(&raw_in)]);
assert_eq!(ok_code, 0);
let updated: Vec<u8> = rt::sys::fs::read_os(&rt::OsPath::from_bytes(&raw_in))?;
assert!(&updated == b"after\n");
assert_eq!(&*rt::sys::fs::read_text(&fffd_in)?, "before\n");
Ok(())
}
});
}
