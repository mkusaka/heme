//! `apps/bfzf/cli_path_fidelity_tests.blood`.
#[allow(unused_imports)]
use crate::tests_bfzf::*;
#[allow(unused_imports)]
use crate::tests_parallel::*;
use crate::*;

#[test]
fn bfzf_raw_argv_preserves_non_utf_8_file_operands_refuses_non_utf_8_queries_flags_even_under_help_v_and_isolates_u_fffd_si()
 {
    rt::testing::check(|| {
        let q_arg: Bytes = heme_cli::raw_arg("needle", &[]);
        let dd: Bytes = heme_cli::raw_arg("--", &[]);
        let raw_f: Bytes = heme_cli::raw_arg("-cand-", &[0xff]);
        let o: Options = parse_raw_args_from(&[rt::clone_vec(&q_arg), rt::clone_vec(&dd), raw_f])?;
        assert!(o.has_file && o.query == "needle");
        assert!(o.raw_path.view_of() == b"-cand-\xff");
        // Valid literal U+FFFD in FILE and QUERY stays U+FFFD.
        let fffd_q: Bytes = heme_cli::raw_arg("q-\u{FFFD}", &[]);
        let fffd_f: Bytes = heme_cli::raw_arg("f-\u{FFFD}", &[]);
        let o_lit: Options = parse_raw_args_from(&[fffd_q, fffd_f])?;
        assert!(o_lit.query == "q-\u{FFFD}" && o_lit.raw_path.to_str()? == "f-\u{FFFD}");
        {
            let _layer_1 = rt::tasks::deterministic();
            let _layer_2 = rt::sys::SystemFs::provide();
            let _layer_3 = rt::sys::SystemEnv::provide();
            let _layer_4 = rt::sys::stdio::Capture::provide();

            // Non-UTF-8 query fails closed with 1-based Utf8Error and never echoes U+FFFD.
            let bad_q: Bytes = heme_cli::raw_arg("bad_query_", &[0xff]);
            assert_eq!(exec_raw_words(&[rt::clone_vec(&bad_q)]), 2);
            let err1: Str = rt::sys::stdio::Capture::stderr_text()?;
            assert_eq!(
                &*err1,
                &*heme_cli::bad_utf8_line_prefixed("hfzf", 1, 10, 0xff)
            );
            // `--help` and `-V` MUST also refuse a non-UTF-8 QUERY positional (`exit=2`, never `0`).
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[heme_cli::raw_arg("--help", &[]), rt::clone_vec(&bad_q)]),
                2
            );
            assert_eq!(
                &*rt::sys::stdio::Capture::stderr_text()?,
                &*heme_cli::bad_utf8_line_prefixed("hfzf", 2, 10, 0xff)
            );
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(exec_raw_words(&[heme_cli::raw_arg("-V", &[]), bad_q]), 2);
            assert_eq!(
                &*rt::sys::stdio::Capture::stderr_text()?,
                &*heme_cli::bad_utf8_line_prefixed("hfzf", 2, 10, 0xff)
            );
            // Extra non-UTF-8 positional after `-f needle FILE` also fails closed under `--help`.
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[
                    heme_cli::raw_arg("--help", &[]),
                    heme_cli::raw_arg("-f", &[]),
                    heme_cli::raw_arg("needle", &[]),
                    heme_cli::raw_arg("ok-", &[0xff]),
                    heme_cli::raw_arg("extra-", &[0xfe])
                ]),
                2
            );
            assert_eq!(
                &*rt::sys::stdio::Capture::stderr_text()?,
                &*heme_cli::bad_utf8_line_prefixed("hfzf", 5, 6, 0xfe)
            );
            rt::sys::stdio::Capture::clear_stderr();
            let bad_flag: Bytes = heme_cli::raw_arg("-f", &[0xfe]);
            assert_eq!(exec_raw_words(&[bad_flag]), 2);
            heme_cli::assert_bad_utf8_named(&rt::sys::stdio::Capture::stderr_text()?, 1);
            // `-jf` and `-j1f` consume `-j`'s value; they must not disguise a non-UTF-8 positional QUERY as FILE under `--help`.
            rt::sys::stdio::Capture::clear_stderr();
            let raw_ff: Bytes = heme_cli::raw_arg("", &[0xff]);
            assert_eq!(
                exec_raw_words(&[
                    heme_cli::raw_arg("-jf", &[]),
                    heme_cli::raw_arg("--help", &[]),
                    rt::clone_vec(&raw_ff)
                ]),
                2
            );
            assert_eq!(
                exec_raw_words(&[
                    heme_cli::raw_arg("-j1f", &[]),
                    heme_cli::raw_arg("--help", &[]),
                    raw_ff
                ]),
                2
            );
            // `-j +4` is rejected just like `--limit +4`.
            assert_eq!(
                exec_raw_words(&[
                    heme_cli::raw_arg("-j", &[]),
                    heme_cli::raw_arg("+4", &[]),
                    heme_cli::raw_arg("abc", &[])
                ]),
                2
            );
            if !cfg!(target_os = "linux") {
                return Ok(());
            }
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::clear_stderr();
            let td = rt::TempDir::with_prefix("bfzf-raw-pf")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let dir: Str = rt::TempDir::path(td);
            let raw_in: Bytes = heme_cli::raw_arg(&rt::text(&[&dir, &"/list-"]), &[0xff]);
            let fffd_in: Str = rt::text(&[&dir, &"/list-\u{FFFD}"]);
            heme_cli::seed_sibling(
                &rt::clone_vec(&raw_in),
                b"alpha_needle\nbeta\n",
                &fffd_in,
                b"wrong_needle\n",
            )?;
            assert_eq!(exec_raw_words(&[q_arg, dd, raw_in]), 0);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "alpha_needle\n");
            Ok(())
        }
    });
}

#[test]
fn bfzf_help_and_version_only_count_completed_query_options_and_stop_short_clusters_at_unknown_units()
 {
    rt::testing::check(|| {
        let help: Bytes = heme_cli::raw_arg("--help", &[]);
        let ver: Bytes = heme_cli::raw_arg("-V", &[]);
        let raw_ff: Bytes = heme_cli::raw_arg("", &[0xff]);
        let q: Bytes = heme_cli::raw_arg("q", &[]);
        let flag_f: Bytes = heme_cli::raw_arg("-f", &[]);
        let flag_filter: Bytes = heme_cli::raw_arg("--filter", &[]);
        let flag_query: Bytes = heme_cli::raw_arg("--query", &[]);
        let bad_arg2: Str = heme_cli::bad_utf8_line_prefixed("hfzf", 2, 0, 0xff);
        {
            let _layer_5 = rt::tasks::deterministic();
            let _layer_6 = rt::sys::SystemFs::provide();
            let _layer_7 = rt::sys::SystemEnv::provide();
            let _layer_8 = rt::sys::stdio::Capture::provide();

            // Trailing incomplete query options do not exempt a non-UTF-8 positional query under --help or -V.
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[
                    rt::clone_vec(&help),
                    rt::clone_vec(&raw_ff),
                    rt::clone_vec(&flag_filter)
                ]),
                2
            );
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, &*bad_arg2);
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[
                    rt::clone_vec(&help),
                    rt::clone_vec(&raw_ff),
                    rt::clone_vec(&flag_f)
                ]),
                2
            );
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, &*bad_arg2);
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[rt::clone_vec(&help), rt::clone_vec(&raw_ff), flag_query]),
                2
            );
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, &*bad_arg2);
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[
                    rt::clone_vec(&ver),
                    rt::clone_vec(&raw_ff),
                    rt::clone_vec(&flag_filter)
                ]),
                2
            );
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, &*bad_arg2);
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[ver, rt::clone_vec(&raw_ff), rt::clone_vec(&flag_f)]),
                2
            );
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, &*bad_arg2);
            // Unknown short unit stops cluster scanning before `f`, even with an attached value (`-xfQ`).
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[
                    rt::clone_vec(&help),
                    rt::clone_vec(&raw_ff),
                    heme_cli::raw_arg("-xfQ", &[])
                ]),
                2
            );
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, &*bad_arg2);
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[
                    rt::clone_vec(&help),
                    rt::clone_vec(&raw_ff),
                    heme_cli::raw_arg("-xf", &[])
                ]),
                2
            );
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, &*bad_arg2);
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[
                    rt::clone_vec(&help),
                    rt::clone_vec(&raw_ff),
                    heme_cli::raw_arg("-ixfQ", &[])
                ]),
                2
            );
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, &*bad_arg2);
            // Removed conflicting `-n` and `-0` short flags also stop cluster scanning before `f`.
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[
                    rt::clone_vec(&help),
                    rt::clone_vec(&raw_ff),
                    heme_cli::raw_arg("-nfQ", &[])
                ]),
                2
            );
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, &*bad_arg2);
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[
                    rt::clone_vec(&help),
                    rt::clone_vec(&raw_ff),
                    heme_cli::raw_arg("-0fQ", &[])
                ]),
                2
            );
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, &*bad_arg2);
            // Trailing incomplete `-f` does not reject the second positional raw FILE as extra.
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[
                    rt::clone_vec(&help),
                    rt::clone_vec(&q),
                    rt::clone_vec(&raw_ff),
                    rt::clone_vec(&flag_f)
                ]),
                0
            );
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
            // Completed query options (separate or inline) preserve the raw FILE, including when followed
            // by a later trailing incomplete query option.
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[
                    rt::clone_vec(&flag_f),
                    rt::clone_vec(&q),
                    rt::clone_vec(&help),
                    rt::clone_vec(&raw_ff)
                ]),
                0
            );
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[
                    flag_f,
                    q,
                    rt::clone_vec(&help),
                    rt::clone_vec(&raw_ff),
                    flag_filter
                ]),
                0
            );
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[
                    rt::clone_vec(&help),
                    heme_cli::raw_arg("--filter=", &[]),
                    rt::clone_vec(&raw_ff)
                ]),
                0
            );
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[help, heme_cli::raw_arg("-ifQ", &[]), raw_ff]),
                0
            );
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
            Ok(())
        }
    });
}

#[test]
fn bfzf_completions_preserves_scripts_enforces_positional_utf_8_validation_and_restricts_badutf8_detection()
 {
    rt::testing::check(|| {
        let comp: Bytes = heme_cli::raw_arg("--completions", &[]);
        let bash: Bytes = heme_cli::raw_arg("bash", &[]);
        let comp_eq_bash: Bytes = heme_cli::raw_arg("--completions=bash", &[]);
        let q: Bytes = heme_cli::raw_arg("q", &[]);
        let raw_ff: Bytes = heme_cli::raw_arg("", &[0xff]);
        let raw_fe: Bytes = heme_cli::raw_arg("", &[0xfe]);
        let want_bash: Str = heme_cli::complete(&bfzf_spec(), heme_cli::Shell::Bash);
        let want_help: Str =
            heme_cli::help(&bfzf_spec(), heme_cli::ROOT_CMD, heme_cli::HelpLevel::Long);
        let usage_line: Str = Str::lit("hfzf: bad arguments; see hfzf --help\n");
        assert!(want_bash != want_help && !want_bash.contains("Usage: hfzf [OPTIONS]"));
        assert!(want_help.contains("--completions"));
        {
            let _layer_9 = rt::tasks::deterministic();
            let _layer_10 = rt::sys::SystemFs::provide();
            let _layer_11 = rt::sys::SystemEnv::provide();
            let _layer_12 = rt::sys::stdio::Capture::provide();

            // `--completions bash` and `--completions=bash` emit the completion script, not the help page.
            assert_eq!(
                exec_raw_words(&[rt::clone_vec(&comp), rt::clone_vec(&bash)]),
                0
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*want_bash);
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(exec_raw_words(&[rt::clone_vec(&comp_eq_bash)]), 0);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*want_bash);
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
            // Non-UTF-8 QUERY positional still fails closed under `--completions` and `--completions=`.
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[
                    rt::clone_vec(&comp),
                    rt::clone_vec(&bash),
                    rt::clone_vec(&raw_ff)
                ]),
                2
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
            assert_eq!(
                &*rt::sys::stdio::Capture::stderr_text()?,
                &*heme_cli::bad_utf8_line_prefixed("hfzf", 3, 0, 0xff)
            );
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(exec_raw_words(&[comp_eq_bash, rt::clone_vec(&raw_ff)]), 2);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
            assert_eq!(
                &*rt::sys::stdio::Capture::stderr_text()?,
                &*heme_cli::bad_utf8_line_prefixed("hfzf", 2, 0, 0xff)
            );
            // Raw FILE positional after a valid QUERY stays allowed, while an extra non-UTF-8 positional fails closed.
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[
                    rt::clone_vec(&comp),
                    rt::clone_vec(&bash),
                    rt::clone_vec(&q),
                    rt::clone_vec(&raw_ff)
                ]),
                0
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*want_bash);
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[
                    rt::clone_vec(&comp),
                    bash,
                    q,
                    rt::clone_vec(&raw_ff),
                    raw_fe
                ]),
                2
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
            assert_eq!(
                &*rt::sys::stdio::Capture::stderr_text()?,
                &*heme_cli::bad_utf8_line_prefixed("hfzf", 5, 0, 0xfe)
            );
            // Valid UTF-8 flags and invalid completion shells containing the BadUtf8 phrase are usage errors, not BadUtf8.
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[heme_cli::raw_arg("--is not valid UTF-8 (byte 1)", &[])]),
                2
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, &*usage_line);
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[heme_cli::raw_arg(
                    "--argument 1 is not valid UTF-8 (byte 0: 0xff)",
                    &[]
                )]),
                2
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, &*usage_line);
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[
                    rt::clone_vec(&comp),
                    heme_cli::raw_arg("is not valid UTF-8 (byte 1)", &[])
                ]),
                2
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, &*usage_line);
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[heme_cli::raw_arg(
                    "--completions=argument 1 is not valid UTF-8 (byte 0: 0xff)",
                    &[]
                )]),
                2
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, &*usage_line);
            // Real invalid UTF-8 bytes in flags, completion shell values, and positionals still report canonical BadUtf8.
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(exec_raw_words(&[heme_cli::raw_arg("--", &[0xff])]), 2);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
            assert_eq!(
                &*rt::sys::stdio::Capture::stderr_text()?,
                &*heme_cli::bad_utf8_line_prefixed("hfzf", 1, 2, 0xff)
            );
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(exec_raw_words(&[rt::clone_vec(&raw_ff)]), 2);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
            assert_eq!(
                &*rt::sys::stdio::Capture::stderr_text()?,
                &*heme_cli::bad_utf8_line_prefixed("hfzf", 1, 0, 0xff)
            );
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(exec_raw_words(&[comp, raw_ff]), 2);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
            assert_eq!(
                &*rt::sys::stdio::Capture::stderr_text()?,
                &*heme_cli::bad_utf8_line_prefixed("hfzf", 2, 0, 0xff)
            );
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::clear_stderr();
            assert_eq!(
                exec_raw_words(&[heme_cli::raw_arg("--completions=", &[0xff])]),
                2
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
            assert_eq!(
                &*rt::sys::stdio::Capture::stderr_text()?,
                &*heme_cli::bad_utf8_line_prefixed("hfzf", 1, 14, 0xff)
            );
        }
        // Only the canonical `Utf8Error.message()` inside `ParseError.Custom` is recognized.
        let canon_ff: Str = Str::lit("argument 1 is not valid UTF-8 (byte 0: 0xff)");
        let canon_0a: Str = Str::lit("argument 12 is not valid UTF-8 (byte 3: 0x0a)");
        assert!(
            matches!(bad_utf8_error_message(&heme_cli::ParseError::Custom { cmd: heme_cli::ROOT_CMD, message: canon_ff.clone() }), Some(m) if m == canon_ff)
        );
        assert!(
            matches!(bad_utf8_error_message(&heme_cli::ParseError::Custom { cmd: heme_cli::ROOT_CMD, message: canon_0a.clone() }), Some(m) if m == canon_0a)
        );
        assert!(matches!(
            bad_utf8_error_message(&heme_cli::ParseError::Custom {
                cmd: heme_cli::ROOT_CMD,
                message: Str::lit("argument 01 is not valid UTF-8 (byte 0: 0xff)")
            }),
            None
        ));
        assert!(matches!(
            bad_utf8_error_message(&heme_cli::ParseError::Custom {
                cmd: heme_cli::ROOT_CMD,
                message: Str::lit("argument 1 is not valid UTF-8 (byte 0: 0xFF)")
            }),
            None
        ));
        assert!(matches!(
            bad_utf8_error_message(&heme_cli::ParseError::Custom {
                cmd: heme_cli::ROOT_CMD,
                message: Str::lit("argument 1 is not valid UTF-8 (byte 0: 0xf)")
            }),
            None
        ));
        assert!(matches!(
            bad_utf8_error_message(&heme_cli::ParseError::Custom {
                cmd: heme_cli::ROOT_CMD,
                message: Str::lit("argument 1 is not valid UTF-8 (byte 0: 0xff) extra")
            }),
            None
        ));
        assert!(matches!(
            bad_utf8_error_message(&heme_cli::ParseError::Custom {
                cmd: heme_cli::ROOT_CMD,
                message: Str::lit(
                    "argument 18446744073709551616 is not valid UTF-8 (byte 0: 0x00)"
                )
            }),
            None
        ));
        assert!(matches!(
            bad_utf8_error_message(&heme_cli::ParseError::Custom {
                cmd: heme_cli::ROOT_CMD,
                message: Str::lit(
                    "invalid value 'argument 1 is not valid UTF-8 (byte 0: 0xff)' for '--completions': expected bash, zsh or fish"
                )
            }),
            None
        ));
        assert!(matches!(
            bad_utf8_error_message(&heme_cli::ParseError::UnknownFlag {
                cmd: heme_cli::ROOT_CMD,
                flag: canon_ff,
                suggestion: None,
                pass_through_tip: false
            }),
            None
        ));
        Ok(())
    });
}
