//! Ported from `apps/bcsv/cli_path_fidelity_tests.blood`.
use super::support::*;

#[test]
fn bcsv_raw_argv_preserves_non_utf_8_file_refuses_bad_utf_8_flags_and_help_v_bad_operands_and_isolates_u_fffd_sibling()
-> Res<()> {
    if cfg!(unix) {
        let cmd = raw_arg("count", &[]);
        let dd = raw_arg("--", &[]);
        let raw_f = raw_arg("rows-", &[0xff_u8, 46_u8, 99_u8, 115_u8, 118_u8]);
        let o = parse_raw(&[cmd, dd, raw_f])?;
        match o.input {
            Input::File(ref path) => {
                assert_eq!(path.as_os_str().as_bytes(), b"rows-\xff.csv");
            }
            Input::Implicit | Input::Stdin => {
                panic!("not reached");
            }
        }
    }
    {
        let mut host = Fake::new(Stdio::Capture, Jobs::StreamOnly);
        let cmd = raw_arg("count", &[]);
        let dd = raw_arg("--", &[]);
        let bad_d = raw_arg("-d", &[0xff_u8]);
        assert_eq!(exec(&mut host, &[bad_d, cmd.clone()]), 2_u8);
        assert_bad_utf8_named(host.stderr_text()?, 1);
        // `--help` and `-V` fail closed on non-UTF-8 COMMAND, non-file ARGS, and extra operands.
        host.err.clear();
        assert_eq!(
            exec(
                &mut host,
                &[raw_arg("--help", &[]), raw_arg("bad_cmd_", &[0xff_u8])]
            ),
            2_u8
        );
        assert!(host.stderr_text()?.contains(&bad_utf8(2, 8, 0xff_u8)));
        host.err.clear();
        assert_eq!(
            exec(
                &mut host,
                &[
                    raw_arg("--help", &[]),
                    raw_arg("select", &[]),
                    raw_arg("col_", &[0xfe_u8])
                ]
            ),
            2_u8
        );
        assert!(host.stderr_text()?.contains(&bad_utf8(3, 4, 0xfe_u8)));
        host.err.clear();
        assert_eq!(
            exec(
                &mut host,
                &[
                    raw_arg("--help", &[]),
                    cmd.clone(),
                    raw_arg("ok.csv", &[]),
                    raw_arg("extra_", &[0x80_u8])
                ]
            ),
            2_u8
        );
        assert!(host.stderr_text()?.contains(&bad_utf8(4, 6, 0x80_u8)));
        host.err.clear();
        assert_eq!(
            exec(
                &mut host,
                &[raw_arg("-V", &[]), raw_arg("bad_", &[0xff_u8])]
            ),
            2_u8
        );
        assert!(host.stderr_text()?.contains(&bad_utf8(2, 4, 0xff_u8)));
        host.err.clear();
        assert_eq!(
            exec(
                &mut host,
                &[raw_arg("-Vh", &[]), raw_arg("bad_", &[0xff_u8])]
            ),
            2_u8
        );
        assert!(host.stderr_text()?.contains(&bad_utf8(2, 4, 0xff_u8)));
        host.err.clear();
        assert_eq!(
            exec(
                &mut host,
                &[
                    raw_arg("--completions=zsh", &[]),
                    raw_arg("bad_", &[0xfe_u8])
                ]
            ),
            2_u8
        );
        assert!(host.stderr_text()?.contains(&bad_utf8(2, 4, 0xfe_u8)));
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        host.out.clear();
        host.err.clear();
        let td = fresh_dir("bcsv-raw-pf")?;
        let dir = td.to_string();
        let raw_in = raw_arg(
            &format!("{dir}/t-"),
            &[0xff_u8, 46_u8, 99_u8, 115_u8, 118_u8],
        );
        let fffd_in = format!("{dir}/t-\u{FFFD}.csv");
        seed_sibling(
            &raw_in,
            &[104_u8, 10_u8, 49_u8, 10_u8, 50_u8, 10_u8],
            &fffd_in,
            b"h\n9\n",
        )?;
        assert_eq!(exec(&mut host, &[cmd, dd.clone(), raw_in.clone()]), 0_u8);
        assert_eq!(host.stdout_text()?, "2\t1\n");
        // Raw non-UTF-8 `-o`, `-o<PATH>`, and `--output=<PATH>` for `bcsv index` (isolating U+FFFD sibling).
        let idx_cmd = raw_arg("index", &[]);
        let fl_o = raw_arg("-o", &[]);
        let raw_idx1 = raw_arg(
            &format!("{dir}/out-"),
            &[0xff_u8, 46_u8, 105_u8, 100_u8, 120_u8],
        );
        let fffd_idx1 = format!("{dir}/out-\u{FFFD}.idx");
        assert_eq!(
            exec(
                &mut host,
                &[
                    idx_cmd.clone(),
                    fl_o,
                    raw_idx1.clone(),
                    dd.clone(),
                    raw_in.clone()
                ]
            ),
            0_u8
        );
        assert!(exists(&raw_idx1)?);
        assert!(!exists(&fffd_idx1)?);
        let raw_idx2_arg = raw_arg(
            &format!("--output={dir}/out2-"),
            &[0xfe_u8, 46_u8, 105_u8, 100_u8, 120_u8],
        );
        let raw_idx2_path = raw_arg(
            &format!("{dir}/out2-"),
            &[0xfe_u8, 46_u8, 105_u8, 100_u8, 120_u8],
        );
        assert_eq!(
            exec(
                &mut host,
                &[idx_cmd.clone(), raw_idx2_arg, dd.clone(), raw_in.clone()]
            ),
            0_u8
        );
        assert!(exists(&raw_idx2_path)?);
        let raw_idx3_arg = raw_arg(
            &format!("-o{dir}/out3-"),
            &[0xfd_u8, 46_u8, 105_u8, 100_u8, 120_u8],
        );
        let raw_idx3_path = raw_arg(
            &format!("{dir}/out3-"),
            &[0xfd_u8, 46_u8, 105_u8, 100_u8, 120_u8],
        );
        assert_eq!(exec(&mut host, &[idx_cmd, raw_idx3_arg, dd, raw_in]), 0_u8);
        assert!(exists(&raw_idx3_path)?);
    }
    Ok(())
}
