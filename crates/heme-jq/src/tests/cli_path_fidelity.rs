//! `apps/bjq/cli_path_fidelity_tests.blood`.
#[allow(unused_imports)]
use crate::tests_add_fold::*;
#[allow(unused_imports)]
use crate::tests_builtins::*;
#[allow(unused_imports)]
use crate::tests_cli::*;
#[allow(unused_imports)]
use crate::tests_engine::*;
#[allow(unused_imports)]
use crate::tests_execution::*;
#[allow(unused_imports)]
use crate::tests_fast_array_whole::*;
#[allow(unused_imports)]
use crate::tests_language::*;
#[allow(unused_imports)]
use crate::tests_path::*;
#[allow(unused_imports)]
use crate::tests_path_generator::*;
#[allow(unused_imports)]
use crate::tests_perf_mode_b::*;
#[allow(unused_imports)]
use crate::tests_projection_owned_modules::*;
#[allow(unused_imports)]
use crate::tests_read_origin::*;
#[allow(unused_imports)]
use crate::tests_scalar_eval::*;
#[allow(unused_imports)]
use crate::tests_stdlib::*;
#[allow(unused_imports)]
use crate::tests_strptime::*;
#[allow(unused_imports)]
use crate::tests_test_support::*;
use crate::*;

#[test]
fn bjq_single_pass_std_cli_decoding_preserves_raw_ospath_operands_reports_unknown_flags_before_attached_f_raw_and_refuses_n()
 {
    rt::testing::check(|| {
        {
            let _layer_3 = rt::sys::SystemFs::provide();
            let _layer_4 = rt::sys::SystemEnv::provide();
            let _layer_5 = rt::sys::stdio::Capture::provide();
            let _layer_6 = TestHost::provide();

            // Parse-level raw OsPath checks across -cf<raw>, --, and literal U+FFFD.
            let f_att: Bytes = heme_cli::raw_arg("-cfq-", &[0xff, 46, 106, 113]);
            let fffd_op: Bytes = heme_cli::raw_arg("in-\u{FFFD}.json", &[]);
            let dd: Bytes = heme_cli::raw_arg("--", &[]);
            let raw_op: Bytes = heme_cli::raw_arg("-in-", &[0xfe, 46, 106, 115, 111, 110]);
            let cfg: Cli = parse_raw_args_from_depth_target(
                &[
                    rt::clone_vec(&f_att),
                    fffd_op,
                    rt::clone_vec(&dd),
                    rt::clone_vec(&raw_op),
                ],
                256,
                1,
            )?;
            assert!(cfg.compact && cfg.have_filter_file);
            assert!(cfg.filter_path.view_of() == b"q-\xff.jq");
            assert_eq!(cfg.files.len() as u64, 2);
            assert!(matches!(&cfg.files[0], Input::File(p0) if p0.to_str()? == "in-\u{FFFD}.json"));
            assert!(matches!(&cfg.files[1], Input::File(p1) if p1.view_of() == b"-in-\xfe.json"));
            // Windows target (`os == 2u8`) refuses raw non-UTF-8 paths even on `-f` and `FILE`.
            let win_f_bad: bool = match 'try_1: {
                let _ = match parse_raw_args_from_depth_target(&[f_att], 256, 2) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Fault { kind, msg, .. }) => {
                    matches!(kind, FaultKind::Usage)
                        && msg.contains("argument 1 is not valid UTF-8")
                }
            };
            assert!(win_f_bad);
            let win_pos_bad: bool = match 'try_2: {
                let _ = match parse_raw_args_from_depth_target(
                    &[heme_cli::raw_arg(".", &[]), rt::clone_vec(&dd), raw_op],
                    256,
                    2,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Fault { kind, msg, .. }) => {
                    matches!(kind, FaultKind::Usage)
                        && msg.contains("argument 3 is not valid UTF-8")
                }
            };
            assert!(win_pos_bad);
            // Unknown non-ASCII UTF-8 short flag in `-éf<raw_0xff>` reports the unknown flag (`-é`),
            // never falsely reporting Utf8Error inside the attached `-f<raw>` path.
            let non_ascii_cluster: Bytes = heme_cli::raw_arg("-\u{00e9}fq-", &[0xff, 46, 106, 113]);
            assert_eq!(exec_raw_words(&[non_ascii_cluster], 8388608), 2);
            let err_cluster: Str = rt::sys::stdio::Capture::stderr_text()?;
            assert!(
                err_cluster.contains("unknown flag '-\u{00e9}'")
                    && !err_cluster.contains("not valid UTF-8")
            );
            // Non-UTF-8 filter (including behind `--help` and `-V`) and non-UTF-8 flags/bindings fail closed.
            rt::sys::stdio::Capture::clear_stderr();
            let bad_filter: Bytes = heme_cli::raw_arg(".", &[0xff]);
            assert_eq!(exec_raw_words(&[rt::clone_vec(&bad_filter)], 8388608), 2);
            heme_cli::assert_bad_utf8_named(&rt::sys::stdio::Capture::stderr_text()?, 1);
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(
                    &[heme_cli::raw_arg("--help", &[]), rt::clone_vec(&bad_filter)],
                    8388608
                ),
                2
            );
            assert!(
                rt::sys::stdio::Capture::stderr_text()?.contains("argument 2 is not valid UTF-8")
            );
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[heme_cli::raw_arg("-V", &[]), bad_filter], 8388608),
                2
            );
            assert!(
                rt::sys::stdio::Capture::stderr_text()?.contains("argument 2 is not valid UTF-8")
            );
            rt::sys::stdio::Capture::clear_stderr();
            let bad_flag: Bytes = heme_cli::raw_arg("--arg", &[]);
            let ok_name: Bytes = heme_cli::raw_arg("k", &[]);
            let bad_val: Bytes = heme_cli::raw_arg("v", &[0x80]);
            assert_eq!(exec_raw_words(&[bad_flag, ok_name, bad_val], 8388608), 2);
            heme_cli::assert_bad_utf8_named(&rt::sys::stdio::Capture::stderr_text()?, 3);
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(
                    &[
                        heme_cli::raw_arg("--slurpfile", &[]),
                        heme_cli::raw_arg("bad_", &[0xff]),
                        heme_cli::raw_arg("x.json", &[])
                    ],
                    8388608
                ),
                2
            );
            assert!(
                rt::sys::stdio::Capture::stderr_text()?.contains("argument 2 is not valid UTF-8")
            );
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(
                    &[
                        heme_cli::raw_arg("-n", &[]),
                        heme_cli::raw_arg(".", &[]),
                        heme_cli::raw_arg("--args", &[]),
                        heme_cli::raw_arg("bad_", &[0xfe])
                    ],
                    8388608
                ),
                2
            );
            assert!(
                rt::sys::stdio::Capture::stderr_text()?.contains("argument 4 is not valid UTF-8")
            );
            if !cfg!(target_os = "linux") {
                return Ok(());
            }
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::clear_stderr();
            let td = rt::TempDir::with_prefix("bjq-raw-pf")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let dir: Str = rt::TempDir::path(td);
            let raw_jq: Bytes =
                heme_cli::raw_arg(&rt::text(&[&dir, &"/f-"]), &[0xff, 46, 106, 113]);
            let fffd_jq: Str = rt::text(&[&dir, &"/f-\u{FFFD}.jq"]);
            let raw_sf: Bytes =
                heme_cli::raw_arg(&rt::text(&[&dir, &"/s-"]), &[0xfe, 46, 106, 115, 111, 110]);
            let fffd_sf: Str = rt::text(&[&dir, &"/s-\u{FFFD}.json"]);
            let raw_rf: Bytes =
                heme_cli::raw_arg(&rt::text(&[&dir, &"/r-"]), &[0x80, 46, 116, 120, 116]);
            let fffd_rf: Str = rt::text(&[&dir, &"/r-\u{FFFD}.txt"]);
            let raw_in: Bytes =
                heme_cli::raw_arg(&rt::text(&[&dir, &"/i-"]), &[0xfd, 46, 106, 115, 111, 110]);
            let fffd_in: Str = rt::text(&[&dir, &"/i-\u{FFFD}.json"]);
            rt::sys::fs::write_atomic_os(&rt::OsPath::from_bytes(&raw_jq), b"[.v, $s[0], $r]")?;
            rt::sys::write_text(&fffd_jq, "\"WRONG_FILTER\"")?;
            rt::sys::fs::write_atomic_os(&rt::OsPath::from_bytes(&raw_sf), b"77\n")?;
            rt::sys::write_text(&fffd_sf, "999\n")?;
            rt::sys::fs::write_atomic_os(&rt::OsPath::from_bytes(&raw_rf), b"RAW_TXT")?;
            rt::sys::write_text(&fffd_rf, "FFFD_TXT")?;
            rt::sys::fs::write_atomic_os(&rt::OsPath::from_bytes(&raw_in), b"{\"v\":11}\n")?;
            rt::sys::write_text(&fffd_in, "{\"v\":888}\n")?;
            let cf_arg: Bytes =
                heme_cli::raw_arg(&rt::text(&[&"-cf", &dir, &"/f-"]), &[0xff, 46, 106, 113]);
            let sf_flag: Bytes = heme_cli::raw_arg("--slurpfile", &[]);
            let sf_name: Bytes = heme_cli::raw_arg("s", &[]);
            let rf_flag: Bytes = heme_cli::raw_arg("--rawfile", &[]);
            let rf_name: Bytes = heme_cli::raw_arg("r", &[]);
            let code: u8 = exec_raw_words(
                &[
                    cf_arg, sf_flag, sf_name, raw_sf, rf_flag, rf_name, raw_rf, dd, raw_in,
                ],
                8388608,
            );
            assert_eq!(code, 0);
            assert_eq!(
                &*rt::sys::stdio::Capture::stdout_text()?,
                "[11,77,\"RAW_TXT\"]\n"
            );
            Ok(())
        }
    });
}
