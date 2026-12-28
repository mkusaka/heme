//! `apps/btoml/cli_path_fidelity_tests.blood`.
#[allow(unused_imports)]
use crate::tests_btoml::*;
use crate::*;

#[test]
fn btoml_raw_argv_preserves_non_utf_8_operand_refuses_bad_utf_8_get_and_isolates_u_fffd_sibling() {
    rt::testing::check(|| {
        let dd: Bytes = heme_cli::raw_arg("--", &[]);
        let raw_f: Bytes = heme_cli::raw_arg("-cfg-", &[0xff, 46, 116, 111, 109, 108]);
        let o: Options = parse_raw(&[rt::clone_vec(&dd), rt::clone_vec(&raw_f)])?;
        assert!(matches!(&o.raw_file, Some(p) if p.view_of() == b"-cfg-\xff.toml"));
        let chk_flag: Bytes = heme_cli::raw_arg("--check", &[]);
        let second_f: Bytes = heme_cli::raw_arg("ok.toml", &[]);
        let oc: Options = parse_raw(&[
            rt::clone_vec(&chk_flag),
            rt::clone_vec(&dd),
            raw_f,
            second_f,
        ])?;
        match &oc.action {
            Action::Check(files) => {
                assert_eq!(files.len() as u64, 2);
                assert!(matches!(&files[0], Some(p) if p.view_of() == b"-cfg-\xff.toml"));
                assert!(matches!(&files[1], Some(p) if p.display_safe() == "ok.toml"));
            }
            _ => {
                assert!(false);
            }
        }
        {
            let _layer_1 = rt::sys::SystemFs::provide();
            let _layer_2 = rt::sys::SystemEnv::provide();
            let _layer_3 = rt::sys::stdio::Capture::provide();

            let bad_get: Bytes = heme_cli::raw_arg("--get=", &[0xff]);
            assert_eq!(exec_raw(&[bad_get]), 2);
            heme_cli::assert_bad_utf8_named(&rt::sys::stdio::Capture::stderr_text()?, 1);
            if !cfg!(target_os = "linux") {
                return Ok(());
            }
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::clear_stderr();
            let td = rt::TempDir::with_prefix("btoml-raw-pf")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let dir: Str = rt::TempDir::path(td);
            let raw_in: Bytes = heme_cli::raw_arg(
                &rt::text(&[&dir, &"/doc-"]),
                &[0xff, 46, 116, 111, 109, 108],
            );
            let fffd_in: Str = rt::text(&[&dir, &"/doc-\u{FFFD}.toml"]);
            heme_cli::seed_sibling(
                &rt::clone_vec(&raw_in),
                b"answer = 42\n",
                &fffd_in,
                b"answer = 999\n",
            )?;
            assert_eq!(exec_raw(&[rt::clone_vec(&dd), rt::clone_vec(&raw_in)]), 0);
            assert_eq!(
                &*rt::sys::stdio::Capture::stdout_text()?,
                "{\"answer\":42}\n"
            );
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::clear_stderr();
            heme_cli::seed_sibling(
                &rt::clone_vec(&raw_in),
                b"answer = [\n",
                &fffd_in.clone(),
                b"answer = 999\n",
            )?;
            let raw_shown = rt::OsPath::from_bytes(&raw_in).display_safe();
            assert_eq!(
                exec_raw(&[
                    chk_flag,
                    dd,
                    raw_in,
                    heme_cli::raw_arg(&fffd_in.clone(), &[])
                ]),
                2
            );
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "");
            let chk_err: Str = rt::sys::stdio::Capture::stderr_text()?;
            assert!(!raw_shown.is_empty());
            assert!(chk_err.contains(&*raw_shown) && !chk_err.contains(&*fffd_in));
            assert!(chk_err.contains("unterminated"));
            assert_eq!(rt::text::split(&chk_err, "\n").len() as u64, 2);
            Ok(())
        }
    });
}

#[test]
fn btoml_fmt_i_and_set_i_preserve_non_utf_8_paths_and_isolate_u_fffd_sibling() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        {
            let _layer_4 = rt::sys::SystemFs::provide();
            let _layer_5 = rt::sys::SystemEnv::provide();
            let _layer_6 = rt::sys::stdio::Capture::provide();

            let td = rt::TempDir::with_prefix("btoml-edit-pf")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let dir: Str = rt::TempDir::path(td);
            let raw_in: Bytes = heme_cli::raw_arg(
                &rt::text(&[&dir, &"/cfg-"]),
                &[0xff, 46, 116, 111, 109, 108],
            );
            let fffd_in: Str = rt::text(&[&dir, &"/cfg-\u{FFFD}.toml"]);
            heme_cli::seed_sibling(
                &rt::clone_vec(&raw_in),
                b"# keep\na=1 # c\n",
                &fffd_in.clone(),
                b"a=999\n",
            )?;
            let set_flag: Bytes = heme_cli::raw_arg("--set", &[]);
            let set_arg: Bytes = heme_cli::raw_arg("a=2", &[]);
            let ip_flag: Bytes = heme_cli::raw_arg("-i", &[]);
            let dd: Bytes = heme_cli::raw_arg("--", &[]);
            assert_eq!(
                exec_raw(&[
                    set_flag,
                    set_arg,
                    rt::clone_vec(&ip_flag),
                    rt::clone_vec(&dd),
                    rt::clone_vec(&raw_in)
                ]),
                0
            );
            let after_set: Vec<u8> = rt::sys::fs::read_os(&rt::OsPath::from_bytes(&raw_in))?;
            assert!(&after_set == b"# keep\na=2 # c\n");
            assert_eq!(&*rt::sys::fs::read_text(&fffd_in.clone())?, "a=999\n");
            let fmt_sub: Bytes = heme_cli::raw_arg("fmt", &[]);
            assert_eq!(
                exec_raw(&[
                    fmt_sub,
                    rt::clone_vec(&ip_flag),
                    rt::clone_vec(&dd),
                    rt::clone_vec(&raw_in)
                ]),
                0
            );
            let after_fmt: Vec<u8> = rt::sys::fs::read_os(&rt::OsPath::from_bytes(&raw_in))?;
            assert!(&after_fmt == b"# keep\na = 2 # c\n");
            assert_eq!(&*rt::sys::fs::read_text(&fffd_in.clone())?, "a=999\n");
            let set_sub: Bytes = heme_cli::raw_arg("set", &[]);
            let set_pair: Bytes = heme_cli::raw_arg("a=5", &[]);
            assert_eq!(
                exec_raw(&[set_sub, ip_flag, set_pair, dd, rt::clone_vec(&raw_in)]),
                0
            );
            let after_sub: Vec<u8> = rt::sys::fs::read_os(&rt::OsPath::from_bytes(&raw_in))?;
            assert!(&after_sub == b"# keep\na = 5 # c\n");
            assert_eq!(&*rt::sys::fs::read_text(&fffd_in)?, "a=999\n");
            Ok(())
        }
    });
}
