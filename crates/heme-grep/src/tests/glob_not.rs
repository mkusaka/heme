//! -G / --glob-not: ripgrep 16 parity for glob exclusions.
use super::*;

#[test]
fn parse_argv_supports_g_gpat_glob_not_and_glob_not() {
    let o = argv_opts(&[
        "-G".to_string(),
        "*.tmp".to_string(),
        "-G*.log".to_string(),
        "--glob-not".to_string(),
        "target/**".to_string(),
        "--glob-not=!keep.tmp".to_string(),
        "needle".to_string(),
        "dir".to_string(),
    ])
    .unwrap();
    assert_eq!(o.globs.len(), 4);
    assert!(o.globs[0].pattern == b"*.tmp" && o.globs[0].negated);
    assert!(o.globs[1].pattern == b"*.log" && o.globs[1].negated);
    assert!(o.globs[2].pattern == b"target/**" && o.globs[2].negated);
    assert!(o.globs[3].pattern == b"keep.tmp" && !o.globs[3].negated);
    assert_eq!(o.query, "needle");
    assert!(o.roots.len() == 1 && root_is(&o, 0, "dir"));
    let dbl = argv_opts(&[
        "-G".to_string(),
        "!*.txt".to_string(),
        "pat".to_string(),
        "d".to_string(),
    ])
    .unwrap();
    assert!(dbl.globs.len() == 1 && dbl.globs[0].pattern == b"*.txt" && !dbl.globs[0].negated);
    let trp = argv_opts(&[
        "-G".to_string(),
        "!!*.txt".to_string(),
        "pat".to_string(),
        "d".to_string(),
    ])
    .unwrap();
    assert!(trp.globs.len() == 1 && trp.globs[0].pattern == b"*.txt" && trp.globs[0].negated);
    let dash = argv_opts(&["-G".to_string(), "-dash.txt".to_string(), "pat".to_string()]).unwrap();
    assert!(
        dash.globs.len() == 1 && dash.globs[0].pattern == b"-dash.txt" && dash.globs[0].negated
    );
    assert_eq!(dash.query, "pat");
    assert!(parse_fails(&["-G".to_string()]));
    assert!(parse_fails(&["--glob-not".to_string()]));
    assert!(parse_fails(&["-G".to_string(), "[unclosed".to_string()]));
    let msg_ok = match (|| -> Result<bool, Fault> {
        let _o = argv_opts(&["-G".to_string(), "[unclosed".to_string(), "pat".to_string()])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { msg }) => msg.contains("![unclosed"),
        Err(e) => panic!("{e:?}"),
    };
    assert!(msg_ok);
    assert!(HELP_TEXT.contains("-G, --glob-not GLOB         Exclude paths matching GLOB (same as -g '!GLOB'; -G '!GLOB' includes)"));
    let spec = cli_spec();
    assert!(long_flag_takes_value(&spec, "--glob-not".as_bytes()));
    assert!(short_flag_takes_value(&spec, b'G'));
    assert!(long_flag_is_raw_or_glob("--glob-not"));
    assert!(short_flag_is_raw_or_glob(b'G'));
    let v = argv_opts(&[
        "--glob-not".to_string(),
        "--files".to_string(),
        "pat".to_string(),
        "file".to_string(),
    ])
    .unwrap();
    assert!(v.globs.len() == 1 && v.globs[0].pattern == b"--files" && v.globs[0].negated);
    assert!(!matches!(v.mode, Mode::Files) && matches!(v.mode, Mode::Lines));
    assert_eq!(v.query, "pat");
    assert!(v.roots.len() == 1 && root_is(&v, 0, "file"));
}

pub fn glob_not_names(root: &str, out: &str) -> String {
    let names: [String; 4] = [
        "!bang.txt".to_string(),
        "a.txt".to_string(),
        "b.TXT".to_string(),
        "c.md".to_string(),
    ];
    let mut hits = String::new();
    for n in &names {
        if out.contains(&t_host_join(root, n)) {
            hits.push_str(n);
            hits.push(' ');
        }
    }
    hits
}

#[test]
fn g_glob_not_matches_ripgrep_16_filtering_double_negation_empty_globs_order_and_glob_case_insensitive()
 {
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_glob_not").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        sys::Fs::make_dir_all(&root).unwrap();
        let names: [String; 4] = [
            "a.txt".to_string(),
            "b.TXT".to_string(),
            "c.md".to_string(),
            "!bang.txt".to_string(),
        ];
        for name in &names {
            sys::Fs::write(&t_host_join(&root, name), "hello\n".as_bytes()).unwrap();
        }
        let (_, _, _, o_plain) = run_par_dir(
            &root,
            &argv_opts(&[
                "--no-ignore".to_string(),
                "--sort=path".to_string(),
                "-l".to_string(),
                "-G".to_string(),
                "*.txt".to_string(),
                "hello".to_string(),
            ])
            .unwrap(),
            false,
            2,
        )
        .unwrap();
        assert_eq!(glob_not_names(&root, &o_plain), "b.TXT c.md ");
        let (_, _, _, o_bang) = run_par_dir(
            &root,
            &argv_opts(&[
                "--no-ignore".to_string(),
                "--sort=path".to_string(),
                "-l".to_string(),
                "-G".to_string(),
                "!*.txt".to_string(),
                "hello".to_string(),
            ])
            .unwrap(),
            false,
            2,
        )
        .unwrap();
        assert_eq!(glob_not_names(&root, &o_bang), "!bang.txt a.txt ");
        let (_, _, _, o_dbl) = run_par_dir(
            &root,
            &argv_opts(&[
                "--no-ignore".to_string(),
                "--sort=path".to_string(),
                "-l".to_string(),
                "-G".to_string(),
                "!!*.txt".to_string(),
                "hello".to_string(),
            ])
            .unwrap(),
            false,
            2,
        )
        .unwrap();
        assert_eq!(glob_not_names(&root, &o_dbl), "b.TXT c.md ");
        let (_, _, _, o_ci) = run_par_dir(
            &root,
            &argv_opts(&[
                "--no-ignore".to_string(),
                "--sort=path".to_string(),
                "-l".to_string(),
                "-G".to_string(),
                "*.txt".to_string(),
                "--glob-case-insensitive".to_string(),
                "hello".to_string(),
            ])
            .unwrap(),
            false,
            2,
        )
        .unwrap();
        assert_eq!(glob_not_names(&root, &o_ci), "c.md ");
        let (_, _, _, o_ci_pre) = run_par_dir(
            &root,
            &argv_opts(&[
                "--no-ignore".to_string(),
                "--sort=path".to_string(),
                "-l".to_string(),
                "--glob-case-insensitive".to_string(),
                "-G".to_string(),
                "*.txt".to_string(),
                "hello".to_string(),
            ])
            .unwrap(),
            false,
            2,
        )
        .unwrap();
        assert_eq!(glob_not_names(&root, &o_ci_pre), "c.md ");
        let (_, _, _, o_eq) = run_par_dir(
            &root,
            &argv_opts(&[
                "--no-ignore".to_string(),
                "--sort=path".to_string(),
                "-l".to_string(),
                "--glob-not=*.txt".to_string(),
                "hello".to_string(),
            ])
            .unwrap(),
            false,
            2,
        )
        .unwrap();
        assert_eq!(glob_not_names(&root, &o_eq), "b.TXT c.md ");
        let (_, _, _, o_att) = run_par_dir(
            &root,
            &argv_opts(&[
                "--no-ignore".to_string(),
                "--sort=path".to_string(),
                "-l".to_string(),
                "-G*.txt".to_string(),
                "hello".to_string(),
            ])
            .unwrap(),
            false,
            2,
        )
        .unwrap();
        assert_eq!(glob_not_names(&root, &o_att), "b.TXT c.md ");
        let (_, _, _, o_g_bang) = run_par_dir(
            &root,
            &argv_opts(&[
                "--no-ignore".to_string(),
                "--sort=path".to_string(),
                "-l".to_string(),
                "-g".to_string(),
                "*.txt".to_string(),
                "-G".to_string(),
                "a.txt".to_string(),
                "hello".to_string(),
            ])
            .unwrap(),
            false,
            2,
        )
        .unwrap();
        assert_eq!(glob_not_names(&root, &o_g_bang), "!bang.txt ");
        let (_, _, _, o_bang_g) = run_par_dir(
            &root,
            &argv_opts(&[
                "--no-ignore".to_string(),
                "--sort=path".to_string(),
                "-l".to_string(),
                "-G".to_string(),
                "*.txt".to_string(),
                "-g".to_string(),
                "a.txt".to_string(),
                "hello".to_string(),
            ])
            .unwrap(),
            false,
            2,
        )
        .unwrap();
        assert_eq!(glob_not_names(&root, &o_bang_g), "a.txt ");
        let (_, _, _, o_empty) = run_par_dir(
            &root,
            &argv_opts(&[
                "--no-ignore".to_string(),
                "--sort=path".to_string(),
                "-l".to_string(),
                "-G".to_string(),
                String::new(),
                "hello".to_string(),
            ])
            .unwrap(),
            false,
            2,
        )
        .unwrap();
        assert_eq!(
            glob_not_names(&root, &o_empty),
            "!bang.txt a.txt b.TXT c.md "
        );
        let (_, _, _, o_bare_bang) = run_par_dir(
            &root,
            &argv_opts(&[
                "--no-ignore".to_string(),
                "--sort=path".to_string(),
                "-l".to_string(),
                "-G".to_string(),
                "!".to_string(),
                "hello".to_string(),
            ])
            .unwrap(),
            false,
            2,
        )
        .unwrap();
        assert_eq!(
            glob_not_names(&root, &o_bare_bang),
            "!bang.txt a.txt b.TXT c.md "
        );
        let (_, _, _, o_escaped) = run_par_dir(
            &root,
            &argv_opts(&[
                "--no-ignore".to_string(),
                "--sort=path".to_string(),
                "-l".to_string(),
                "-G".to_string(),
                "\\!bang.txt".to_string(),
                "hello".to_string(),
            ])
            .unwrap(),
            false,
            2,
        )
        .unwrap();
        assert_eq!(glob_not_names(&root, &o_escaped), "a.txt b.TXT c.md ");
    };
}
