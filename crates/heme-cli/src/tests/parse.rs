use super::*;
use crate::help::HelpLevel;
use crate::spec::{Arg, Hit};
use crate::text::{distance, first_line, width, wrap};

/// Sets the values of variables.
fn inject_env<'s>(mut m: Matches<'s>, vals: &[EnvVal]) -> Matches<'s> {
    m.env_vals = vals.to_vec();
    m
}

fn next_words(s: &Spec, token: &str) -> usize {
    s.next_value_words(token.as_bytes())
}

#[test]
fn count_hits_counts_indexed_and_unindexed_matches_without_allocating() {
    let mut s = Spec::new("tool", "");
    s.arg(ROOT, "verbose", Kind::Flag, Attrs::count().short("v"));
    s.arg(ROOT, "quiet", Kind::Flag, Attrs::option().short("q"));
    let v_id = s.find_arg(ROOT, "verbose").unwrap();
    assert!(s.find_arg(ROOT, "quiet").is_some());
    let m = matches(s.clone(), &["-vvv"]).unwrap();
    let (mut cv, mut cq, mut cm) = (0, 0, 0);
    let a0 = allocations(|| {
        cv = m.count(ROOT, "verbose");
        cq = m.count(ROOT, "quiet");
        cm = m.count(ROOT, "missing");
    });
    assert!(cv == 3 && cq == 0 && cm == 0);
    assert!(a0 == 0);
    let raw = assembled(
        &s,
        vec![
            Hit::new(v_id.0, None, "-v", 0),
            Hit::new(v_id.0, None, "-v", 0),
        ],
        &[],
    );
    let (mut rv, mut rq, mut rm) = (0, 0, 0);
    let a1 = allocations(|| {
        rv = raw.count(ROOT, "verbose");
        rq = raw.count(ROOT, "quiet");
        rm = raw.count(ROOT, "missing");
    });
    assert!(rv == 2 && rq == 0 && rm == 0);
    assert!(a1 == 0);
}

fn chained_default_hyphen_spec() -> Spec {
    let mut s = Spec::new("chain", "");
    s.arg(
        ROOT,
        "config",
        Kind::Flag,
        Attrs::flag()
            .short("C")
            .long("config")
            .negatable(true)
            .prescan(true),
    );
    let mid = s.default_sub(ROOT, "middle");
    let leaf = s.default_sub(mid, "leaf");
    s.arg(
        leaf,
        "items",
        Kind::Many,
        Attrs::positional()
            .allow_non_letter_hyphens(true)
            .trailing_var_arg(true),
    );
    s
}

#[test]
fn prescan_and_matchers_share_chained_default_action_hyphens_here_and_trailing_var_arg() {
    let args = ["-7", "--no-config"];
    assert!(chained_default_hyphen_spec().prescan(&args).is_empty());
    let mr = matches(chained_default_hyphen_spec(), &args).unwrap();
    assert!(mr.count(ROOT, "config") == 0);
    assert!(
        mr.hits.len() == 2
            && mr.hits[0].text.as_deref() == Some("-7")
            && mr.hits[1].text.as_deref() == Some("--no-config")
    );
    assert!(!mr.hits[0].after_double_dash);
    assert!(!mr.hits[1].after_double_dash);
    // Declared flag before the hyphen operand stays a flag in both readers; ASCII letter `-z` is rejected.
    let before = ["-C", "-7", "--no-config"];
    assert!(chained_default_hyphen_spec().prescan(&before).len() == 1);
    let bad = ["-z"];
    assert!(refused(matches(chained_default_hyphen_spec(), &bad)).code == 2);
}

fn parity_spec() -> Spec {
    let mut s = Spec::new("par", "").version("1.0");
    s.arg(
        ROOT,
        "config",
        Kind::Flag,
        Attrs::flag()
            .short("C")
            .long("config")
            .negatable(true)
            .prescan(true),
    );
    s.arg(
        ROOT,
        "macro",
        Kind::Flag,
        Attrs::flag()
            .short("m")
            .long("macro")
            .expand(&["--no-config"]),
    );
    s.arg(
        ROOT,
        "out",
        Kind::Maybe,
        Attrs::option().short("o").long("out").raw_bytes(true),
    );
    s.arg(
        ROOT,
        "tag",
        Kind::Many,
        Attrs::option().short("t").long("tag").delimiter(","),
    );
    s.arg(
        ROOT,
        "pair",
        Kind::Many,
        Attrs::option()
            .short("p")
            .long("pair")
            .arity(2)
            .raw_pair_value(true),
    );
    s.arg(
        ROOT,
        "ex_pair",
        Kind::Flag,
        Attrs::flag().long("ex-pair").expand(&["--pair", "k"]),
    );
    s.arg(
        ROOT,
        "rest",
        Kind::Many,
        Attrs::positional().raw_bytes(true),
    );
    s
}

#[test]
fn matches_ref_scans_str_directly_with_full_parity_on_delimiters_pairs_ospath_and_expand() {
    let argv = [
        "-mo",
        "/tmp/a_very_long_output_path_exceeding_inline_str.bin",
        "--tag=x,y,",
        "--pair=k1",
        "v1",
        "-",
        "",
        "--",
        "-C",
        "--no-config",
    ];
    let m = matches(parity_spec(), &argv).unwrap();
    assert!(m.texts(ROOT, "config") == ["false"]);
    assert!(m.os_paths(ROOT, "out") == [b"/tmp/a_very_long_output_path_exceeding_inline_str.bin"]);
    assert!(m.texts(ROOT, "tag") == ["x", "y", ""]);
    assert!(m.os_path_pairs(ROOT, "pair").len() == 1);
    assert!(m.os_path_pairs(ROOT, "pair")[0].0 == "k1");
    assert!(m.os_path_pairs(ROOT, "pair")[0].1 == b"v1");
    let ops = m.raw_operands(ROOT, "rest");
    assert!(ops.len() == 4);
    assert!(!ops[0].after_double_dash && ops[0].path == b"-");
    assert!(!ops[1].after_double_dash && ops[1].path == b"");
    assert!(ops[2].after_double_dash && ops[2].path == b"-C");
    assert!(ops[3].after_double_dash && ops[3].path == b"--no-config");
}

#[test]
fn prescan_matches_full_matcher_on_completions_completions_shell_and_expand() {
    let p1 = parity_spec().prescan(&["--completions", "bash", "--no-config"]);
    assert!(p1.len() == 1 && p1[0].text.as_deref() == Some("false"));
    let p2 = parity_spec().prescan(&["--completions=bash", "--no-config"]);
    assert!(p2.len() == 1 && p2[0].text.as_deref() == Some("false"));
    let p3 = parity_spec().prescan(&["--completions", "--no-config"]);
    assert!(p3.is_empty());
    let p4 = parity_spec().prescan(&["-mo", "file", "-C"]);
    assert!(p4.len() == 2);
    assert!(p4[0].text.as_deref() == Some("false"));
    assert!(p4[1].text.is_none());
    let missing_comp: u8 = refused(matches(parity_spec(), &["--completions"])).code;
    assert!(missing_comp == 2);
    let ok_comp: u8 = refused(matches(parity_spec(), &["--completions", "bash"])).code;
    assert!(ok_comp == 0);
}

#[test]
fn expand_injecting_the_first_slot_of_raw_pair_value_preserves_raw_second_slot_bytes_on_posix() {
    let a0 = b"--ex-pair".to_vec();
    let a1 = b"v_\xff!".to_vec();
    let argv = [a0, a1];
    let m = matches_bytes(parity_spec(), &argv).unwrap();
    let ps = m.os_path_pairs(ROOT, "pair");
    assert!(ps.len() == 1 && ps[0].0 == "k" && ps[0].1 == b"v_\xff!");
}

#[test]
fn prescan_and_matches_ref_over_str_do_not_copy_argv_into_bytes_per_token() {
    let mut s = Spec::new("alloc", "");
    s.arg(
        ROOT,
        "config",
        Kind::Flag,
        Attrs::flag().long("config").negatable(true).prescan(true),
    );
    s.arg(
        ROOT,
        "verbose",
        Kind::Flag,
        Attrs::flag().long("verbose-flag-longer-than-twenty-three-bytes"),
    );
    let short_args = [
        "--verbose-flag-longer-than-twenty-three-bytes",
        "--verbose-flag-longer-than-twenty-three-bytes",
    ];
    let many_args = [
        "--verbose-flag-longer-than-twenty-three-bytes",
        "--verbose-flag-longer-than-twenty-three-bytes",
        "--verbose-flag-longer-than-twenty-three-bytes",
        "--verbose-flag-longer-than-twenty-three-bytes",
        "--verbose-flag-longer-than-twenty-three-bytes",
        "--verbose-flag-longer-than-twenty-three-bytes",
        "--verbose-flag-longer-than-twenty-three-bytes",
        "--verbose-flag-longer-than-twenty-three-bytes",
        "--verbose-flag-longer-than-twenty-three-bytes",
        "--verbose-flag-longer-than-twenty-three-bytes",
        "--verbose-flag-longer-than-twenty-three-bytes",
        "--verbose-flag-longer-than-twenty-three-bytes",
        "--verbose-flag-longer-than-twenty-three-bytes",
        "--verbose-flag-longer-than-twenty-three-bytes",
        "--verbose-flag-longer-than-twenty-three-bytes",
        "--verbose-flag-longer-than-twenty-three-bytes",
    ];
    let scan = |args: &[&str]| allocations(|| drop(s.prescan(args)));
    let a_short = scan(&short_args);
    let a_many = scan(&many_args);
    assert!(a_many == a_short);
    // After `--help`, unknown short flags record no hits; scanning [str] directly allocates zero
    // Bytes buffers per token regardless of argv length.
    let help_short = ["--help", "-x", "-x"];
    let help_many = [
        "--help", "-x", "-x", "-x", "-x", "-x", "-x", "-x", "-x", "-x", "-x", "-x", "-x", "-x",
        "-x", "-x", "-x",
    ];
    let refuse =
        |args: &[&str]| allocations(|| assert!(s.matches(args).is_err_and(|u| u.code == 0)));
    assert!(refuse(&help_many) == refuse(&help_short));
}

fn reader_precedence_spec() -> Spec {
    let mut s = Spec::new("prec", "");
    s.arg(
        ROOT,
        "opt",
        Kind::Many,
        Attrs::option()
            .long("opt")
            .default("def")
            .negate(&["--no-opt"])
            .env("APP_OPT"),
    );
    s.arg(
        ROOT,
        "no_env",
        Kind::Many,
        Attrs::option()
            .long("no-env")
            .default("fallback")
            .negate(&["--no-no-env"])
            .env(""),
    );
    s.arg(
        ROOT,
        "plain",
        Kind::Many,
        Attrs::option().long("plain").negate(&["--no-plain"]),
    );
    s.arg(
        ROOT,
        "path",
        Kind::Many,
        Attrs::option()
            .long("path")
            .default("/def")
            .negate(&["--no-path"])
            .env("APP_PATH")
            .raw_bytes(true),
    );
    s.arg(
        ROOT,
        "pair",
        Kind::Many,
        Attrs::option()
            .long("pair")
            .arity(2)
            .default("d")
            .negate(&["--no-pair"])
            .env("APP_PAIR"),
    );
    s.arg(
        ROOT,
        "rpair",
        Kind::Many,
        Attrs::option()
            .long("rpair")
            .arity(2)
            .default("d")
            .negate(&["--no-rpair"])
            .env("APP_RPAIR")
            .raw_pair_value(true),
    );
    s
}

#[test]
fn matches_readers_preserve_reset_env_empty_env_and_default_precedence() {
    let s = reader_precedence_spec();
    let env_full = [
        EnvVal {
            name: "APP_OPT".into(),
            value: "env1".into(),
        },
        EnvVal {
            name: "APP_OPT".into(),
            value: "env2".into(),
        },
        EnvVal {
            name: "".into(),
            value: "bogus".into(),
        },
        EnvVal {
            name: "APP_PATH".into(),
            value: "/env1".into(),
        },
        EnvVal {
            name: "APP_PATH".into(),
            value: "/env2".into(),
        },
        EnvVal {
            name: "APP_PAIR".into(),
            value: "ep".into(),
        },
        EnvVal {
            name: "APP_RPAIR".into(),
            value: "erp".into(),
        },
    ];
    let env_empty = [
        EnvVal {
            name: "APP_OPT".into(),
            value: "".into(),
        },
        EnvVal {
            name: "APP_PATH".into(),
            value: "".into(),
        },
    ];
    let help_text = s.help(ROOT, HelpLevel::Long);
    assert!(
        help_text.contains("[env: APP_OPT]")
            && !help_text.contains("[env: APP_PAIR]")
            && !help_text.contains("[env: APP_RPAIR]")
    );
    // Unset env and absent argv: default applies to single-arity readers, never to multi-arity options.
    let m_def = matches(s.clone(), &NONE).unwrap();
    assert!(m_def.texts(ROOT, "missing").is_empty());
    assert!(m_def.os_paths(ROOT, "missing").is_empty());
    assert!(m_def.groups(ROOT, "missing").is_empty());
    assert!(m_def.pairs(ROOT, "missing").is_empty());
    assert!(m_def.os_path_pairs(ROOT, "missing").is_empty());
    assert!(m_def.texts(ROOT, "plain").is_empty());
    assert!(m_def.texts(ROOT, "opt") == ["def"]);
    assert!(m_def.groups(ROOT, "opt") == [["def"]]);
    let dp = m_def.os_paths(ROOT, "path");
    assert!(dp.len() == 1 && dp[0] == b"/def");
    assert!(m_def.texts(ROOT, "pair").is_empty());
    assert!(m_def.groups(ROOT, "pair").is_empty());
    assert!(m_def.pairs(ROOT, "pair").is_empty());
    assert!(m_def.os_path_pairs(ROOT, "rpair").is_empty());
    // First matching env entry wins over duplicates and default; empty configured env name ignores EnvVal("").
    // Multi-arity options never read a single-string env fallback across any reader.
    let m_env = inject_env(matches(s.clone(), &NONE).unwrap(), &env_full);
    assert!(m_env.texts(ROOT, "opt") == ["env1"]);
    assert!(m_env.groups(ROOT, "opt") == [["env1"]]);
    assert!(m_env.texts(ROOT, "no_env") == ["fallback"]);
    let ep = m_env.os_paths(ROOT, "path");
    assert!(ep.len() == 1 && ep[0] == b"/env1");
    assert!(m_env.texts(ROOT, "pair").is_empty());
    assert!(m_env.os_paths(ROOT, "pair").is_empty());
    assert!(m_env.groups(ROOT, "pair").is_empty());
    assert!(m_env.groups(ROOT, "pair").pop().is_none());
    assert!(m_env.pairs(ROOT, "pair").is_empty());
    assert!(m_env.pairs(ROOT, "pair").pop().is_none());
    assert!(m_env.os_path_pairs(ROOT, "rpair").is_empty());
    assert!(m_env.os_path_pairs(ROOT, "rpair").pop().is_none());
    // Present empty env value overrides the declared default.
    let m_empty_env = inject_env(matches(s.clone(), &NONE).unwrap(), &env_empty);
    assert!(m_empty_env.texts(ROOT, "opt") == [""]);
    assert!(m_empty_env.groups(ROOT, "opt") == [[""]]);
    let eep = m_empty_env.os_paths(ROOT, "path");
    assert!(eep.len() == 1 && eep[0] == b"");
    // Reset clears prior hits and falls back to env (including empty env) or default; explicit empty argv stays active.
    let m_reset_env = inject_env(
        matches(
            s.clone(),
            &[
                "--opt",
                "a",
                "--opt",
                "b",
                "--no-opt",
                "--pair",
                "k",
                "v",
                "--no-pair",
            ],
        )
        .unwrap(),
        &env_full,
    );
    assert!(m_reset_env.texts(ROOT, "opt") == ["env1"]);
    assert!(m_reset_env.groups(ROOT, "opt") == [["env1"]]);
    assert!(m_reset_env.texts(ROOT, "pair").is_empty());
    assert!(m_reset_env.groups(ROOT, "pair").is_empty());
    assert!(m_reset_env.groups(ROOT, "pair").pop().is_none());
    assert!(m_reset_env.pairs(ROOT, "pair").is_empty());
    assert!(m_reset_env.pairs(ROOT, "pair").pop().is_none());
    assert!(m_reset_env.hit_arg_nos(ROOT, "opt").is_empty());
    let m_reset_empty = inject_env(
        matches(
            s.clone(),
            &["--opt", "a", "--no-opt", "--path", "/x", "--no-path"],
        )
        .unwrap(),
        &env_empty,
    );
    assert!(m_reset_empty.texts(ROOT, "opt") == [""]);
    let rep = m_reset_empty.os_paths(ROOT, "path");
    assert!(rep.len() == 1 && rep[0] == b"");
    let m_reset_def = matches(
        s.clone(),
        &["--opt", "a", "--no-opt", "--plain", "x", "--no-plain"],
    )
    .unwrap();
    assert!(m_reset_def.texts(ROOT, "opt") == ["def"]);
    assert!(m_reset_def.texts(ROOT, "plain").is_empty());
    // Explicit flag (including empty string) and post-reset hits override env and default.
    let m_flag = inject_env(
        matches(
            s.clone(),
            &[
                "--opt",
                "a",
                "--no-opt",
                "--opt",
                "",
                "--pair",
                "k1",
                "v1",
                "--no-pair",
                "--pair",
                "k2",
                "v2",
            ],
        )
        .unwrap(),
        &env_full,
    );
    assert!(m_flag.texts(ROOT, "opt") == [""]);
    assert!(m_flag.groups(ROOT, "opt") == [[""]]);
    assert!(m_flag.pairs(ROOT, "pair") == [("k2".to_string(), "v2".to_string())]);
    assert!(m_flag.groups(ROOT, "pair") == [["k2", "v2"]]);
    assert!(m_flag.hit_arg_nos(ROOT, "opt") == [5]);
    assert!(m_flag.hit_arg_nos(ROOT, "pair") == [12, 12]);
    // Raw OS-byte os_paths and os_path_pairs keep bytes after a reset and never fall back on rpair.
    let raw_args = [
        b"--path".to_vec(),
        b"/old".to_vec(),
        b"--no-path".to_vec(),
        b"--path".to_vec(),
        b"/raw_\xff".to_vec(),
        b"--rpair".to_vec(),
        b"a".to_vec(),
        b"/p1".to_vec(),
        b"--no-rpair".to_vec(),
        b"--rpair".to_vec(),
        b"b".to_vec(),
        b"/p_\xfe".to_vec(),
    ];
    let m_raw = inject_env(matches_bytes(s.clone(), &raw_args).unwrap(), &env_full);
    let rp = m_raw.os_paths(ROOT, "path");
    assert!(rp.len() == 1 && rp[0] == b"/raw_\xff");
    let rps = m_raw.os_path_pairs(ROOT, "rpair");
    assert!(rps.len() == 1 && rps[0].0 == "b" && rps[0].1 == b"/p_\xfe");
    let raw_cleared_args = [
        b"--path".to_vec(),
        b"/old".to_vec(),
        b"--no-path".to_vec(),
        b"--rpair".to_vec(),
        b"a".to_vec(),
        b"/p1".to_vec(),
        b"--no-rpair".to_vec(),
    ];
    let m_raw_clr = inject_env(
        matches_bytes(s.clone(), &raw_cleared_args).unwrap(),
        &env_full,
    );
    let rcp = m_raw_clr.os_paths(ROOT, "path");
    assert!(rcp.len() == 1 && rcp[0] == b"/env1");
    assert!(m_raw_clr.groups(ROOT, "rpair").is_empty());
    assert!(m_raw_clr.os_path_pairs(ROOT, "rpair").is_empty());
    // Unindexed hand-assembled Matches: verify both reset-to-fallback and surviving post-reset hits
    // with interleaved other-argument hits across all six active-hit readers.
    let opt_id = s.find_arg(ROOT, "opt").unwrap();
    let plain_id = s.find_arg(ROOT, "plain").unwrap();
    let path_id = s.find_arg(ROOT, "path").unwrap();
    let pair_id = s.find_arg(ROOT, "pair").unwrap();
    let rpair_id = s.find_arg(ROOT, "rpair").unwrap();
    let unindexed_reset = assembled(
        &s,
        vec![
            Hit::new(opt_id.0, Some("x".into()), "--opt", 0),
            Hit {
                reset: true,
                ..Hit::new(opt_id.0, None, "--no-opt", 0)
            },
            Hit::new(path_id.0, Some("/x".into()), "--path", 0),
            Hit {
                reset: true,
                ..Hit::new(path_id.0, None, "--no-path", 0)
            },
            Hit {
                extra: vec!["v".into()],
                ..Hit::new(pair_id.0, Some("k".into()), "--pair", 0)
            },
            Hit {
                reset: true,
                ..Hit::new(pair_id.0, None, "--no-pair", 0)
            },
            Hit {
                extra: vec!["/p".into()],
                ..Hit::new(rpair_id.0, Some("a".into()), "--rpair", 0)
            },
            Hit {
                reset: true,
                ..Hit::new(rpair_id.0, None, "--no-rpair", 0)
            },
        ],
        &env_full,
    );
    assert!(unindexed_reset.texts(ROOT, "opt") == ["env1"]);
    assert!(unindexed_reset.groups(ROOT, "opt") == [["env1"]]);
    let urp = unindexed_reset.os_paths(ROOT, "path");
    assert!(urp.len() == 1 && urp[0] == b"/env1");
    assert!(unindexed_reset.groups(ROOT, "pair").is_empty());
    assert!(unindexed_reset.pairs(ROOT, "pair").is_empty());
    assert!(unindexed_reset.groups(ROOT, "rpair").is_empty());
    assert!(unindexed_reset.os_path_pairs(ROOT, "rpair").is_empty());
    assert!(unindexed_reset.hit_arg_nos(ROOT, "opt").is_empty());
    let unindexed_keep = assembled(
        &s,
        vec![
            Hit::new(plain_id.0, Some("noise-before".into()), "--plain", 1),
            Hit::new(opt_id.0, Some("x".into()), "--opt", 2),
            Hit {
                reset: true,
                ..Hit::new(opt_id.0, None, "--no-opt", 3)
            },
            Hit::new(opt_id.0, Some("keep".into()), "--opt", 4),
            Hit::new(path_id.0, Some("/old".into()), "--path", 5),
            Hit {
                reset: true,
                ..Hit::new(path_id.0, None, "--no-path", 6)
            },
            Hit {
                raw: Some(b"/keep_\xff".to_vec()),
                ..Hit::new(path_id.0, None, "--path", 7)
            },
            Hit {
                extra: vec!["v1".into()],
                ..Hit::new(pair_id.0, Some("k1".into()), "--pair", 8)
            },
            Hit {
                reset: true,
                ..Hit::new(pair_id.0, None, "--no-pair", 9)
            },
            Hit {
                extra: vec!["v2".into()],
                ..Hit::new(pair_id.0, Some("k2".into()), "--pair", 10)
            },
            Hit {
                extra: vec!["/p1".into()],
                ..Hit::new(rpair_id.0, Some("a".into()), "--rpair", 11)
            },
            Hit {
                reset: true,
                ..Hit::new(rpair_id.0, None, "--no-rpair", 12)
            },
            Hit {
                raw_extra: vec![b"/p_\xfe".to_vec()],
                ..Hit::new(rpair_id.0, Some("b".into()), "--rpair", 13)
            },
            Hit::new(plain_id.0, Some("noise-after".into()), "--plain", 14),
        ],
        &env_full,
    );
    assert!(unindexed_keep.texts(ROOT, "opt") == ["keep"]);
    assert!(unindexed_keep.groups(ROOT, "opt") == [["keep"]]);
    assert!(unindexed_keep.texts(ROOT, "plain") == ["noise-before", "noise-after"]);
    assert!(unindexed_keep.hit_arg_nos(ROOT, "opt") == [4]);
    assert!(unindexed_keep.hit_arg_nos(ROOT, "pair") == [10, 10]);
    let ukp = unindexed_keep.os_paths(ROOT, "path");
    assert!(ukp.len() == 1 && ukp[0] == b"/keep_\xff");
    assert!(unindexed_keep.pairs(ROOT, "pair") == [("k2".to_string(), "v2".to_string())]);
    assert!(unindexed_keep.groups(ROOT, "pair") == [["k2", "v2"]]);
    let ukrp = unindexed_keep.os_path_pairs(ROOT, "rpair");
    assert!(ukrp.len() == 1 && ukrp[0].0 == "b" && ukrp[0].1 == b"/p_\xfe");
}

fn required_env_spec() -> Spec {
    let mut s = Spec::new("reqenv", "");
    s.arg(
        ROOT,
        "token",
        Kind::One,
        Attrs::option()
            .long("token")
            .negate(&["--no-token"])
            .env("APP_TOKEN"),
    );
    s.arg(
        ROOT,
        "input",
        Kind::One,
        Attrs::positional().env("APP_INPUT"),
    );
    s
}

type Env<'e> = [(&'e str, &'e str)];

/// The fields that are missing with these variables.
fn missing_fields(s: Spec, args: &[&str], env: &Env) -> Vec<String> {
    let u = refused(matches_env(s.clone(), args, env));
    let ParseError::MissingRequired { args, .. } = error_of(&u) else {
        panic!("{u:?}");
    };
    args.iter().map(|a| s.field(*a).to_string()).collect()
}

#[test]
fn match_env_bytes_resolves_env_before_missingrequired_and_rejects_multi_arity_env() {
    let spec = required_env_spec;
    assert!(missing_fields(spec(), &[], &[]) == ["token", "input"]);
    assert!(missing_fields(spec(), &[], &[("APP_TOKEN", "secret")]) == ["input"]);
    let env = [("APP_TOKEN", "secret"), ("APP_INPUT", "file.txt")];
    let from_env = matches_env(spec(), &[], &env).unwrap();
    assert!(from_env.texts(ROOT, "token") == ["secret"]);
    assert!(from_env.texts(ROOT, "input") == ["file.txt"]);
    assert!(from_env.raw_operands(ROOT, "input") == [operand("file.txt", false)]);

    let env = [("APP_TOKEN", ""), ("APP_INPUT", "")];
    let empty_env = matches_env(spec(), &[], &env).unwrap();
    assert!(empty_env.texts(ROOT, "token") == [""]);
    assert!(empty_env.raw_operands(ROOT, "input") == [operand("", false)]);

    let env = [("APP_TOKEN", "from-env"), ("APP_INPUT", "env-in")];
    let from_cli = matches_env(spec(), &["--token", "from-cli", "cli-in"], &env).unwrap();
    assert!(from_cli.texts(ROOT, "token") == ["from-cli"]);
    assert!(from_cli.texts(ROOT, "input") == ["cli-in"]);
    let args = ["--token", "from-cli", "--no-token"];
    let reset_env = matches_env(spec(), &args, &env).unwrap();
    assert!(reset_env.texts(ROOT, "token") == ["from-env"]);
    assert!(reset_env.texts(ROOT, "input") == ["env-in"]);
    assert!(missing_fields(spec(), &args, &env[1..]) == ["token"]);

    // An option with two values takes neither a variable nor a default, also when the spec is put
    // together without the builder, which drops both.
    let env = [("APP_PAIR", "ep")];
    let pair = || Attrs::option().long("pair").arity(2).env("APP_PAIR");
    let mut built = Spec::new("reqpair", "");
    built.arg(ROOT, "pair", Kind::One, pair());
    assert!(missing_fields(built, &[], &env) == ["pair"]);
    let by_hand = |kind: Kind, a: Attrs| {
        let mut s = Spec::new("rawreq", "");
        s.args.push(Arg {
            cmd: 0,
            field: "pair".into(),
            kind,
            a,
        });
        s
    };
    assert!(missing_fields(by_hand(Kind::One, pair()), &[], &env) == ["pair"]);
    assert!(missing_fields(by_hand(Kind::One, pair().default("d")), &[], &env) == ["pair"]);
    let raw_opt = by_hand(Kind::Maybe, pair().default("d").negate(&["--no-pair"]));
    let absent = matches_env(raw_opt.clone(), &[], &env).unwrap();
    assert!(absent.env_vals.is_empty());
    assert!(absent.texts(ROOT, "pair").is_empty());
    assert!(absent.os_paths(ROOT, "pair").is_empty());
    assert!(absent.groups(ROOT, "pair").is_empty());
    assert!(absent.pairs(ROOT, "pair").is_empty());
    assert!(absent.os_path_pairs(ROOT, "pair").is_empty());
    let reset = matches_env(raw_opt, &["--pair", "k", "v", "--no-pair"], &env).unwrap();
    assert!(reset.texts(ROOT, "pair").is_empty());
    assert!(reset.groups(ROOT, "pair").is_empty());
    assert!(reset.pairs(ROOT, "pair").is_empty());
}

fn exact_alias_spec() -> Spec {
    let mut s = Spec::new("tool", "");
    s.arg(
        ROOT,
        "interactive",
        Kind::Flag,
        Attrs::flag()
            .short("i")
            .aliases(&["+i"])
            .prescan(true)
            .help("Interactive."),
    );
    s.arg(
        ROOT,
        "safe",
        Kind::Flag,
        Attrs::flag()
            .aliases(&["-safe"])
            .negatable(true)
            .prescan(true)
            .help("Safe mode."),
    );
    s.arg(
        ROOT,
        "silent",
        Kind::Flag,
        Attrs::flag().short("s").help("Silent."),
    );
    s.arg(
        ROOT,
        "mode",
        Kind::Maybe,
        Attrs::option().aliases(&["-mode"]).help("Run mode."),
    );
    s.arg(
        ROOT,
        "config",
        Kind::Maybe,
        Attrs::option()
            .aliases(&["-cfg"])
            .prescan(true)
            .help("Config path."),
    );
    s.arg(
        ROOT,
        "verbose",
        Kind::Flag,
        Attrs::flag().short("v").prescan(true).help("Verbose."),
    );
    s.arg(
        ROOT,
        "strict",
        Kind::Flag,
        Attrs::flag()
            .aliases(&["+s"])
            .prescan(true)
            .expand(&["-v"])
            .help("Strict."),
    );
    s.arg(ROOT, "files", Kind::Many, Attrs::positional());
    s
}

#[test]
fn exact_token_aliases_i_and_safe_round_trip_from_complete_words_through_prescan_and_matchers() {
    let spec = exact_alias_spec();
    let words = Words::of(&spec, ROOT);
    let plus_i = "+i";
    assert!(words.contains(plus_i));
    let dash_safe = "-safe";
    assert!(words.contains(dash_safe));
    let dash_mode = "-mode";
    assert!(words.contains(dash_mode));
    assert!(!words.contains("--+i") && !words.contains("---safe") && !words.contains("---mode"));
    assert!(next_words(&spec, plus_i) == 0);
    assert!(next_words(&spec, dash_safe) == 0);
    assert!(next_words(&spec, dash_mode) == 1);
    assert!(spec.next_value_words(b"-mode") == 1);
    let page = spec.help(ROOT, HelpLevel::Long);
    assert!(page.contains("--interactive, +i"));
    assert!(page.contains("--[no-]safe, -safe"));
    assert!(page.contains("--mode, -mode"));
    assert!(!page.contains("--+i") && !page.contains("---safe") && !page.contains("--[no-]-safe"));
    let argv = [plus_i, dash_safe, dash_mode, "+i", "--", plus_i, dash_safe];
    let scanned = spec.prescan(&argv);
    assert!(scanned.len() == 2);
    assert!(
        spec.field(scanned[0].arg) == "interactive"
            && scanned[0].shown == "+i"
            && scanned[0].text.is_none()
    );
    assert!(
        spec.field(scanned[1].arg) == "safe"
            && scanned[1].shown == "-safe"
            && scanned[1].text.is_none()
    );
    let cfg_hits = spec.prescan(&["-cfg", "app.toml", "+i", "--", "-cfg", "later.toml"]);
    assert!(cfg_hits.len() == 2);
    assert!(spec.field(cfg_hits[0].arg) == "config" && cfg_hits[0].shown == "-cfg");
    assert!(cfg_hits[0].text.as_deref() == Some("app.toml"));
    assert!(spec.field(cfg_hits[1].arg) == "interactive" && cfg_hits[1].shown == "+i");
    let exp_hits = spec.prescan(&["+s", "--", "+i"]);
    assert!(exp_hits.len() == 2);
    assert!(spec.field(exp_hits[0].arg) == "strict" && exp_hits[0].shown == "+s");
    assert!(spec.field(exp_hits[1].arg) == "verbose" && exp_hits[1].shown == "-v");
    let mr = matches(spec.clone(), &argv).unwrap();
    assert!(mr.count(ROOT, "interactive") == 1);
    assert!(mr.count(ROOT, "safe") == 1);
    assert!(mr.count(ROOT, "silent") == 0);
    assert!(mr.texts(ROOT, "mode") == ["+i"]);
    let ops_r = mr.raw_operands(ROOT, "files");
    assert!(ops_r.len() == 2);
    assert!(ops_r[0].path == b"+i" && ops_r[0].after_double_dash);
    assert!(ops_r[1].path == b"-safe" && ops_r[1].after_double_dash);
    let raw_argv: Vec<Vec<u8>> = argv.iter().map(|a| os(a)).collect();
    let mb = matches_bytes(spec.clone(), &raw_argv).unwrap();
    assert!(mb.count(ROOT, "interactive") == 1);
    assert!(mb.count(ROOT, "safe") == 1);
    assert!(mb.count(ROOT, "silent") == 0);
    assert!(mb.texts(ROOT, "mode") == ["+i"]);
    assert!(mb.hit_arg_nos(ROOT, "interactive") == [1]);
    assert!(mb.hit_arg_nos(ROOT, "safe") == [2]);
    let ops_b = mb.raw_operands(ROOT, "files");
    assert!(ops_b.len() == 2);
    assert!(ops_b[0].path == b"+i" && ops_b[0].after_double_dash);
    assert!(ops_b[1].path == b"-safe" && ops_b[1].after_double_dash);
    let ms = matches(spec.clone(), &["-s"]).unwrap();
    assert!(ms.count(ROOT, "silent") == 1 && ms.count(ROOT, "safe") == 0);
    let mneg = matches(spec.clone(), &["-safe", "--no-safe"]).unwrap();
    assert!(mneg.texts(ROOT, "safe") == ["true", "false"]);
    let mexp = matches(spec.clone(), &["+s"]).unwrap();
    assert!(mexp.count(ROOT, "strict") == 1 && mexp.count(ROOT, "verbose") == 1);
    let rejected = ["--+i", "---safe", "--no-+i", "--no--safe"];
    for bad in rejected {
        let one = [bad];
        let status: u8 = refused(matches(spec.clone(), &one)).code;
        assert!(status == 2);
    }
    let bad_dash = [b"-safe\xff".to_vec()];
    let bad_dash_code: u8 = refused(matches_bytes(spec.clone(), &bad_dash)).code;
    assert!(bad_dash_code == 2);
    let bad_plus = [b"+i\xff".to_vec()];
    let bad_plus_code: u8 = refused(matches_bytes(spec.clone(), &bad_plus)).code;
    assert!(bad_plus_code == 2);
    let mut sub_spec = spec.clone();
    let run = sub_spec.sub(ROOT, "run", "Runs.");
    sub_spec.arg(run, "target", Kind::Maybe, Attrs::positional());
    let msub = matches(sub_spec, &["run", "+i", "-safe", "--", "+i"]).unwrap();
    assert!(msub.chosen(ROOT) == run);
    assert!(msub.count(ROOT, "interactive") == 1 && msub.count(ROOT, "safe") == 1);
    let t_ops = msub.raw_operands(run, "target");
    assert!(t_ops.len() == 1 && t_ops[0].path == b"+i" && t_ops[0].after_double_dash);
}

#[test]
fn hand_built_sentinel_aliases_cannot_hijack_or() {
    let mut s = Spec::new("tool", "");
    s.arg(
        ROOT,
        "bad",
        Kind::Flag,
        Attrs::flag().aliases(&["--", "-", "+"]),
    );
    s.arg(ROOT, "items", Kind::Many, Attrs::positional());
    let m = matches(s.clone(), &["-", "+", "--", "--"]).unwrap();
    assert!(m.count(ROOT, "bad") == 0);
    let ops = m.raw_operands(ROOT, "items");
    assert!(ops.len() == 3);
    assert!(ops[0].is_stdin() && ops[1].path == b"+" && !ops[1].after_double_dash);
    assert!(ops[2].path == b"--" && ops[2].after_double_dash);
    let status: u8 = refused(matches(s, &["---"])).code;
    assert!(status == 2);
}

#[test]
fn exact_token_aliases_resolve_in_command_precedence_order_across_parent_child_commands() {
    // Root exact alias `--mode` (flag) must not steal `run --mode fast` from child's `mode` option.
    let mut s = Spec::new("tool", "");
    s.arg(
        ROOT,
        "legacy_mode",
        Kind::Flag,
        Attrs::flag().aliases(&["--mode"]).prescan(true),
    );
    let run = s.sub(ROOT, "run", "Run.");
    s.arg(run, "mode", Kind::Maybe, Attrs::option().prescan(true));
    s.arg(run, "items", Kind::Many, Attrs::positional());
    let child_r = matches(s.clone(), &["run", "--mode", "fast"]).unwrap();
    assert!(child_r.count(ROOT, "legacy_mode") == 0);
    assert!(child_r.texts(run, "mode") == ["fast"]);
    assert!(child_r.raw_operands(run, "items").is_empty());
    let raw_argv = [b"run".to_vec(), b"--mode".to_vec(), b"fast".to_vec()];
    let child_b = matches_bytes(s.clone(), &raw_argv).unwrap();
    assert!(child_b.count(ROOT, "legacy_mode") == 0);
    assert!(child_b.texts(run, "mode") == ["fast"]);
    assert!(child_b.raw_operands(run, "items").is_empty());
    let ps = s.prescan(&["run", "--mode", "fast"]);
    assert!(ps.len() == 1 && s.find_arg(run, "mode") == Some(ps[0].arg));
    assert!(ps[0].text.as_deref() == Some("fast"));
    // Before entering `run`, root's exact alias still wins.
    let before = matches(s, &["--mode", "run", "pos"]).unwrap();
    assert!(before.count(ROOT, "legacy_mode") == 1);
    assert!(before.texts(run, "mode").is_empty());
    let b_ops = before.raw_operands(run, "items");
    assert!(b_ops.len() == 1 && b_ops[0].path == b"pos");
    // Reverse: child's exact alias `--mode` (flag) beats root's ordinary `mode` option.
    let mut rev = Spec::new("tool", "");
    rev.arg(ROOT, "mode", Kind::Maybe, Attrs::option());
    let r_run = rev.sub(ROOT, "run", "Run.");
    rev.arg(
        r_run,
        "fast_flag",
        Kind::Flag,
        Attrs::flag().aliases(&["--mode"]),
    );
    rev.arg(r_run, "items", Kind::Many, Attrs::positional());
    let mrev = matches(rev, &["run", "--mode", "pos"]).unwrap();
    assert!(mrev.count(r_run, "fast_flag") == 1);
    assert!(mrev.texts(ROOT, "mode").is_empty());
    let r_ops = mrev.raw_operands(r_run, "items");
    assert!(r_ops.len() == 1 && r_ops[0].path == b"pos");
    // Child short option, generated `--no-*`, and explicit `negate:` beat root exact aliases.
    let mut sn = Spec::new("tool", "");
    sn.arg(ROOT, "rm", Kind::Flag, Attrs::flag().aliases(&["-m"]));
    sn.arg(ROOT, "rn", Kind::Flag, Attrs::flag().aliases(&["-N"]));
    sn.arg(
        ROOT,
        "rc",
        Kind::Flag,
        Attrs::flag().aliases(&["--no-color"]),
    );
    sn.arg(ROOT, "rq", Kind::Flag, Attrs::flag().aliases(&["--quiet"]));
    let srun = sn.sub(ROOT, "run", "Run.");
    sn.arg(srun, "mode", Kind::Maybe, Attrs::option().short("m"));
    sn.arg(
        srun,
        "num",
        Kind::Flag,
        Attrs::flag().short("n").negate(&["-N"]),
    );
    sn.arg(srun, "color", Kind::Flag, Attrs::flag().negatable(true));
    sn.arg(srun, "loud", Kind::Flag, Attrs::flag().negate(&["--quiet"]));
    let msn = matches(
        sn,
        &[
            "run",
            "-m",
            "fast",
            "-n",
            "-N",
            "--color",
            "--no-color",
            "--loud",
            "--quiet",
        ],
    )
    .unwrap();
    assert!(msn.count(ROOT, "rm") == 0 && msn.count(ROOT, "rn") == 0);
    assert!(msn.count(ROOT, "rc") == 0 && msn.count(ROOT, "rq") == 0);
    assert!(msn.texts(srun, "mode") == ["fast"]);
    assert!(last(&msn.texts(srun, "num")) == "false");
    assert!(last(&msn.texts(srun, "color")) == "false");
    assert!(last(&msn.texts(srun, "loud")) == "false");
    // Multi-char exact alias `-safe` stays intact if child only defines flag `-s`,
    // while a child `-s <VAL>` option claims `-safe` as inline value `afe`.
    let mut sc_flag = Spec::new("tool", "");
    sc_flag.arg(ROOT, "safe", Kind::Flag, Attrs::flag().aliases(&["-safe"]));
    let rf = sc_flag.sub(ROOT, "run", "Run.");
    sc_flag.arg(rf, "silent", Kind::Flag, Attrs::flag().short("s"));
    let mrf = matches(sc_flag, &["run", "-safe"]).unwrap();
    assert!(mrf.count(ROOT, "safe") == 1 && mrf.count(rf, "silent") == 0);
    let mut sc_opt = Spec::new("tool", "");
    sc_opt.arg(ROOT, "safe", Kind::Flag, Attrs::flag().aliases(&["-safe"]));
    let ro = sc_opt.sub(ROOT, "run", "Run.");
    sc_opt.arg(ro, "scope", Kind::Maybe, Attrs::option().short("s"));
    let mro = matches(sc_opt, &["run", "-safe"]).unwrap();
    assert!(mro.count(ROOT, "safe") == 0 && mro.texts(ro, "scope") == ["afe"]);
}

#[test]
fn exact_token_aliases_resolve_in_command_precedence_order_across_default_action_chains() {
    // Root ordinary `mode` option beats default action's exact alias `--mode` (flag).
    let mut d1 = Spec::new("tool", "");
    d1.arg(ROOT, "mode", Kind::Maybe, Attrs::option());
    let def1 = d1.default_sub(ROOT, "Default.");
    d1.arg(def1, "alt", Kind::Flag, Attrs::flag().aliases(&["--mode"]));
    d1.arg(def1, "items", Kind::Many, Attrs::positional());
    assert!(next_words(&d1, "--mode") == 1);
    let md1 = matches(d1, &["--mode", "fast"]).unwrap();
    assert!(md1.texts(ROOT, "mode") == ["fast"]);
    assert!(md1.count(def1, "alt") == 0);
    assert!(md1.raw_operands(def1, "items").is_empty());
    // Reverse: root exact alias `--mode` (flag) beats default action's ordinary `mode` option.
    let mut d2 = Spec::new("tool", "");
    d2.arg(ROOT, "alt", Kind::Flag, Attrs::flag().aliases(&["--mode"]));
    let def2 = d2.default_sub(ROOT, "Default.");
    d2.arg(def2, "mode", Kind::Maybe, Attrs::option());
    d2.arg(def2, "items", Kind::Many, Attrs::positional());
    assert!(next_words(&d2, "--mode") == 0);
    let md2 = matches(d2, &["--mode", "fast"]).unwrap();
    assert!(md2.count(ROOT, "alt") == 1);
    assert!(md2.texts(def2, "mode").is_empty());
    let d2_ops = md2.raw_operands(def2, "items");
    assert!(d2_ops.len() == 1 && d2_ops[0].path == b"fast");
    // Chained default actions: outer default `mid` ordinary option beats inner `leaf` exact alias.
    let mut d3 = Spec::new("tool", "");
    let mid = d3.default_sub(ROOT, "Mid.");
    d3.arg(mid, "mode", Kind::Maybe, Attrs::option());
    let leaf = d3.default_sub(mid, "Leaf.");
    d3.arg(leaf, "alt", Kind::Flag, Attrs::flag().aliases(&["--mode"]));
    let md3 = matches(d3, &["--mode", "fast"]).unwrap();
    assert!(md3.texts(mid, "mode") == ["fast"] && md3.count(leaf, "alt") == 0);
    // Entered path precedes unentered default child: root beats `run`'s default child either way.
    let mut d4 = Spec::new("tool", "");
    d4.arg(ROOT, "alt", Kind::Flag, Attrs::flag().aliases(&["--mode"]));
    let r4 = d4.sub(ROOT, "run", "Run.");
    let rd4 = d4.default_sub(r4, "Run default.");
    d4.arg(rd4, "mode", Kind::Maybe, Attrs::option());
    let md4 = matches(d4, &["run", "--mode"]).unwrap();
    assert!(md4.count(ROOT, "alt") == 1 && md4.texts(rd4, "mode").is_empty());
    let mut d5 = Spec::new("tool", "");
    d5.arg(ROOT, "mode", Kind::Maybe, Attrs::option());
    let r5 = d5.sub(ROOT, "run", "Run.");
    let rd5 = d5.default_sub(r5, "Run default.");
    d5.arg(rd5, "alt", Kind::Flag, Attrs::flag().aliases(&["--mode"]));
    let md5 = matches(d5, &["run", "--mode", "fast"]).unwrap();
    assert!(md5.texts(ROOT, "mode") == ["fast"] && md5.count(rd5, "alt") == 0);
}

#[test]
fn explicit_named_subcommands_beat_lower_priority_exact_aliases_without_breaking_non_colliding_defaults()
 {
    // Named subcommand alias `+i` beats default action's exact-token option alias `+i` across
    // next_value_words_bytes, prescan, matches, and matches_bytes.
    let mut s = Spec::new("tool", "");
    let def = s.default_sub(ROOT, "Default.");
    s.arg(
        def,
        "interactive",
        Kind::Maybe,
        Attrs::option().aliases(&["+i"]).prescan(true),
    );
    s.arg(def, "item", Kind::Maybe, Attrs::positional());
    let ins = s.sub_aliased(ROOT, "insert", &["+i"], "Insert.");
    s.arg(ins, "arg", Kind::Maybe, Attrs::positional());
    assert!(next_words(&s, "+i") == 0);
    assert!(s.next_value_words(b"+i") == 0);
    assert!(s.prescan(&["+i", "val"]).is_empty());
    let mr = matches(s.clone(), &["+i", "val"]).unwrap();
    assert!(mr.chosen(ROOT) == ins);
    assert!(mr.texts(def, "interactive").is_empty());
    let mr_ops = mr.raw_operands(ins, "arg");
    assert!(mr_ops.len() == 1 && mr_ops[0].path == b"val" && !mr_ops[0].after_double_dash);
    let raw = [b"+i".to_vec(), b"val".to_vec()];
    let mb = matches_bytes(s.clone(), &raw).unwrap();
    assert!(mb.chosen(ROOT) == ins);
    assert!(mb.texts(def, "interactive").is_empty());
    let mb_ops = mb.raw_operands(ins, "arg");
    assert!(mb_ops.len() == 1 && mb_ops[0].path == b"val" && !mb_ops[0].after_double_dash);
    // Primary `--interactive` still targets the default action, and `+i` works once a positional
    // commits the parse to `def`; past `--`, `+i` is a literal operand.
    let ml = matches(s.clone(), &["--interactive", "on"]).unwrap();
    assert!(ml.chosen(ROOT) == def && ml.texts(def, "interactive") == ["on"]);
    let mp = matches(s.clone(), &["note", "+i", "on"]).unwrap();
    assert!(mp.chosen(ROOT) == def && mp.texts(def, "interactive") == ["on"]);
    let mp_ops = mp.raw_operands(def, "item");
    assert!(mp_ops.len() == 1 && mp_ops[0].path == b"note");
    let mdd = matches(s, &["--", "+i"]).unwrap();
    assert!(mdd.chosen(ROOT) == def && mdd.texts(def, "interactive").is_empty());
    let mdd_ops = mdd.raw_operands(def, "item");
    assert!(mdd_ops.len() == 1 && mdd_ops[0].path == b"+i" && mdd_ops[0].after_double_dash);
    // Primary subcommand name `+i` (hand-built) also beats default action's `+i` flag.
    let mut named = Spec::new("tool", "");
    let n_def = named.default_sub(ROOT, "Default.");
    named.arg(
        n_def,
        "interactive",
        Kind::Flag,
        Attrs::flag().aliases(&["+i"]),
    );
    let plus = named.sub(ROOT, "+i", "Plus.");
    let mn = matches(named, &["+i"]).unwrap();
    assert!(mn.chosen(ROOT) == plus && mn.count(n_def, "interactive") == 0);
    // Chained default actions: root's named child `+i` beats an inner `leaf` default's `+i` flag.
    let mut ch = Spec::new("tool", "");
    let mid = ch.default_sub(ROOT, "Mid.");
    let leaf = ch.default_sub(mid, "Leaf.");
    ch.arg(
        leaf,
        "interactive",
        Kind::Flag,
        Attrs::flag().aliases(&["+i"]),
    );
    let ch_ins = ch.sub_aliased(ROOT, "insert", &["+i"], "Insert.");
    let mch = matches(ch, &["+i"]).unwrap();
    assert!(mch.chosen(ROOT) == ch_ins && mch.count(leaf, "interactive") == 0);
    // Parent exact alias `+i` on root yields to `run`'s own named child `+i` once inside `run`,
    // while still applying at root and inside `run`'s child.
    let mut par = Spec::new("tool", "");
    par.arg(
        ROOT,
        "interactive",
        Kind::Flag,
        Attrs::flag().aliases(&["+i"]),
    );
    let run = par.sub(ROOT, "run", "Run.");
    let run_ins = par.sub_aliased(run, "insert", &["+i"], "Insert.");
    let mp1 = matches(par.clone(), &["run", "+i"]).unwrap();
    assert!(
        mp1.chosen(ROOT) == run
            && mp1.chosen(run) == run_ins
            && mp1.count(ROOT, "interactive") == 0
    );
    let mp2 = matches(par.clone(), &["+i", "run", "insert"]).unwrap();
    assert!(
        mp2.chosen(ROOT) == run
            && mp2.chosen(run) == run_ins
            && mp2.count(ROOT, "interactive") == 1
    );
    let mp3 = matches(par, &["run", "+i", "+i"]).unwrap();
    assert!(
        mp3.chosen(ROOT) == run
            && mp3.chosen(run) == run_ins
            && mp3.count(ROOT, "interactive") == 1
    );
    // Root's sibling child `+i` must not shadow `run`'s default-action `+i` flag inside `run`.
    let mut sib = Spec::new("tool", "");
    sib.sub_aliased(ROOT, "insert", &["+i"], "Insert.");
    let srun = sib.sub(ROOT, "run", "Run.");
    sib.sub(srun, "other", "Other.");
    let srun_def = sib.default_sub(srun, "Run default.");
    sib.arg(
        srun_def,
        "interactive",
        Kind::Flag,
        Attrs::flag().aliases(&["+i"]),
    );
    let msib = matches(sib, &["run", "+i"]).unwrap();
    assert!(msib.chosen(ROOT) == srun && msib.chosen(srun) == srun_def);
    assert!(msib.count(srun_def, "interactive") == 1);
    // Non-colliding `+i` flag on a default action still matches; `-i` stays in the short shape
    // (unreachable as a subcommand alias).
    let mut nc = Spec::new("tool", "");
    let nc_def = nc.default_sub(ROOT, "Default.");
    nc.arg(
        nc_def,
        "interactive",
        Kind::Flag,
        Attrs::flag().aliases(&["+i", "-i"]).prescan(true),
    );
    nc.sub(ROOT, "other", "Other.");
    nc.sub_aliased(ROOT, "dash", &["-i"], "Dash.");
    assert!(nc.prescan(&["+i"]).len() == 1);
    let mnc = matches(nc.clone(), &["+i"]).unwrap();
    assert!(mnc.chosen(ROOT) == nc_def && mnc.count(nc_def, "interactive") == 1);
    let mnc_dash = matches(nc, &["-i"]).unwrap();
    assert!(mnc_dash.chosen(ROOT) == nc_def && mnc_dash.count(nc_def, "interactive") == 1);
}

#[test]
fn prescan_retains_all_values_of_multi_arity_options_across_words_and_inline_forms() {
    let mut s = Spec::new("tool", "Tool.");
    s.arg(
        ROOT,
        "pair",
        Kind::Many,
        Attrs::option()
            .short("p")
            .long("pair")
            .arity(2u8)
            .prescan(true),
    );
    s.arg(
        ROOT,
        "triple",
        Kind::Many,
        Attrs::option().long("triple").arity(3u8).prescan(true),
    );
    let h_words = s.prescan(&["--pair", "a", "b"]);
    assert!(h_words.len() == 1);
    assert!(h_words[0].text.as_deref() == Some("a"));
    assert!(h_words[0].extra == ["b"]);
    let h_inline = s.prescan(&["--pair=a", "b"]);
    assert!(h_inline.len() == 1);
    assert!(h_inline[0].text.as_deref() == Some("a"));
    assert!(h_inline[0].extra == ["b"]);
    let h_short = s.prescan(&["-pa", "b"]);
    assert!(h_short.len() == 1);
    assert!(h_short[0].text.as_deref() == Some("a"));
    assert!(h_short[0].extra == ["b"]);
    let h_tri = s.prescan(&["--triple", "a", "b", "c", "--triple=x", "y", "z"]);
    assert!(h_tri.len() == 2);
    assert!(h_tri[0].text.as_deref() == Some("a") && h_tri[0].extra == ["b", "c"]);
    assert!(h_tri[1].text.as_deref() == Some("x") && h_tri[1].extra == ["y", "z"]);
    // Truncated argv keeps whatever words arrived.
    let h_empty = s.prescan(&["--pair"]);
    assert!(h_empty.len() == 1 && h_empty[0].text.is_none() && h_empty[0].extra.is_empty());
    let h_one = s.prescan(&["--pair", "only"]);
    assert!(
        h_one.len() == 1 && h_one[0].text.as_deref() == Some("only") && h_one[0].extra.is_empty()
    );
    let h_part = s.prescan(&["--triple", "a", "b"]);
    assert!(
        h_part.len() == 1 && h_part[0].text.as_deref() == Some("a") && h_part[0].extra == ["b"]
    );
}

#[test]
fn early_exit_hit_ignores_negated_or_false_early_exit_flags() {
    let mut s = Spec::new("files", "");
    s.arg(
        ROOT,
        "list",
        Kind::Toggle,
        Attrs::flag().long("list").early_exit(true),
    );
    s.arg(ROOT, "path", Kind::One, Attrs::positional());
    // Active early_exit skips missing <PATH>.
    matches(s.clone(), &["--list"]).unwrap();
    // Negated or =false early_exit must still report missing <PATH>.
    let m_false = refused(matches(s.clone(), &["--list=false"])).message;
    assert!(m_false.contains("<PATH>"));
    let m_neg = refused(matches(s, &["--list", "--no-list"])).message;
    assert!(m_neg.contains("<PATH>"));
}

fn short_help_cluster_spec(version: &str) -> Spec {
    let mut s = Spec::new("tool", "").version(version);
    s.arg(
        ROOT,
        "verbose",
        Kind::Flag,
        Attrs::flag()
            .short("v")
            .long("verbose")
            .prescan(true)
            .negate(&["-N"]),
    );
    s.arg(
        ROOT,
        "file",
        Kind::Maybe,
        Attrs::option().short("f").long("file"),
    );
    s
}

fn match_usage<const N: usize>(s: &Spec, args: [&str; N]) -> Usage {
    refused(matches(s.clone(), &args))
}

fn assert_unknown_short<const N: usize>(s: &Spec, args: [&str; N], expected: &str) {
    let u = match_usage(s, args);
    assert!(u.code == 2);
    assert!(matches!(error_of(&u), ParseError::UnknownFlag { flag, .. } if flag == expected));
}

#[test]
fn short_clusters_containing_h_or_v_reject_unknown_trailing_units_in_the_same_token() {
    let ver = short_help_cluster_spec("tool 1.0");
    let unver = short_help_cluster_spec("");
    // Unknown trailing units after -h or -V fail with UnknownFlag instead of exiting 0.
    assert_unknown_short(&ver, ["-help"], "-e");
    assert_unknown_short(&ver, ["-hx"], "-x");
    assert_unknown_short(&ver, ["-vhx"], "-x");
    assert_unknown_short(&ver, ["-hvx"], "-x");
    assert_unknown_short(&ver, ["-hhx"], "-x");
    assert_unknown_short(&ver, ["-hNx"], "-x");
    assert_unknown_short(&ver, ["-h=foo"], "-=");
    assert_unknown_short(&ver, ["-h\u{00e9}"], "-\u{00e9}");
    assert_unknown_short(&ver, ["-Version"], "-e");
    assert_unknown_short(&ver, ["-Vx"], "-x");
    assert_unknown_short(&ver, ["-vVx"], "-x");
    assert_unknown_short(&ver, ["-Vvx"], "-x");
    assert_unknown_short(&ver, ["-hVx"], "-x");
    // Unversioned specs treat -V as unknown whether leading or after -h.
    assert_unknown_short(&unver, ["-Vx"], "-V");
    assert_unknown_short(&unver, ["-hV"], "-V");
    // When -e is a flag (not a value option), -help continues past -e and rejects -l.
    let mut with_e_flag = ver.clone();
    with_e_flag.arg(
        ROOT,
        "exact",
        Kind::Flag,
        Attrs::flag().short("e").long("exact"),
    );
    assert_unknown_short(&with_e_flag, ["-help"], "-l");
    // When -e takes a value, it consumes "lp" as its inline value so -help prints help.
    let mut with_e_opt = ver.clone();
    with_e_opt.arg(
        ROOT,
        "expr",
        Kind::Maybe,
        Attrs::option().short("e").long("expr"),
    );
    let he_opt = match_usage(&with_e_opt, ["-help"]);
    assert!(he_opt.code == 0u8 && matches!(he_opt.kind, UsageKind::Help(_)));
    // Valid clusters, value tails, and separate trailing unknown tokens keep exiting 0.
    for tok in ["-h", "-vh", "-hv", "-hV", "-hh", "-hN", "-hfout", "-hf"] {
        let u = match_usage(&ver, [tok]);
        assert!(u.code == 0u8 && matches!(u.kind, UsageKind::Help(_)));
    }
    let dup_hv = match_usage(&ver, ["-v", "-hv"]);
    assert!(dup_hv.code == 0u8 && matches!(dup_hv.kind, UsageKind::Help(_)));
    let many_h = format!("-{}", "h".repeat(200));
    let many_h_u = match_usage(&ver, [&many_h]);
    assert!(many_h_u.code == 0u8 && matches!(many_h_u.kind, UsageKind::Help(_)));
    let sep_h = match_usage(&ver, ["-h", "-Z"]);
    assert!(sep_h.code == 0u8 && matches!(sep_h.kind, UsageKind::Help(_)));
    let after_long_h = match_usage(&ver, ["--help", "-hx"]);
    assert!(after_long_h.code == 0u8 && matches!(after_long_h.kind, UsageKind::Help(_)));
    for tok in ["-V", "-vV", "-Vv", "-Vh"] {
        let u = match_usage(&ver, [tok]);
        assert!(u.code == 0u8 && matches!(u.kind, UsageKind::Version) && u.message == "tool 1.0\n");
    }
    let sep_v = match_usage(&ver, ["-V", "-Z"]);
    assert!(
        sep_v.code == 0u8
            && matches!(sep_v.kind, UsageKind::Version)
            && sep_v.message == "tool 1.0\n"
    );
    // Inline values attached to -f are unaffected by h/V characters.
    let fh = matches(ver.clone(), &["-fh"]).unwrap();
    assert!(fh.texts(ROOT, "file") == ["h"]);
    let fv = matches(ver.clone(), &["-fV"]).unwrap();
    assert!(fv.texts(ROOT, "file") == ["V"]);
    // prescan keeps valid -hv hits and skips malformed -hvx clusters.
    let ps_ok = ver.prescan(&["-hv"]);
    assert!(ps_ok.len() == 1 && ver.find_arg(ROOT, "verbose") == Some(ps_ok[0].arg));
    assert!(ver.prescan(&["-hvx"]).is_empty());
    // User-declared short -h remains untouched.
    let mut shadowed = short_help_cluster_spec("tool 1.0");
    shadowed.arg(
        ROOT,
        "human",
        Kind::Flag,
        Attrs::flag().short("h").long("human"),
    );
    let sh = matches(shadowed.clone(), &["-hv"]).unwrap();
    assert!(sh.count(ROOT, "human") == 1 && sh.count(ROOT, "verbose") == 1);
    assert_unknown_short(&shadowed, ["-hx"], "-x");
}

#[test]
fn unknown_flag_error_suggests_the_exact_long_option_on_wrong_dash_count_and_suggest_long_in_skips_exact()
 {
    let mut s = Spec::new("app", "");
    s.arg(ROOT, "format", Kind::One, Attrs::option().long("format"));
    s.arg(ROOT, "formal", Kind::One, Attrs::option().long("formal"));
    // suggest_long_in skips exact matches when allow_exact is false, picking the nearest neighbor "--formal".
    assert!(s.suggest_long(ROOT, "format", false).as_deref() == Some("--formal"));
    // unknown_flag_error suggests "--format" when the dashes are wrong.
    assert!(
        matches!(s.unknown_flag(ROOT, "-format"), ParseError::UnknownFlag { suggestion: Some(o), .. } if o == "--format")
    );
    assert!(
        matches!(s.unknown_flag(ROOT, "---format"), ParseError::UnknownFlag { suggestion: Some(o), .. } if o == "--format")
    );
}

#[test]
fn wrap_text_breaks_cjk_and_emoji_by_display_width_without_splitting_a_cluster() {
    let cjk = "コンパイルはとても速い";
    let wrapped = wrap(cjk, 6);
    for line in wrapped.lines() {
        assert!(width(line) <= 6);
    }
    assert!(wrapped.replace('\n', "") == cjk);
    let rockets = "🚀🚀🚀🚀";
    let packed = wrap(rockets, 4);
    assert!(packed == "🚀🚀\n🚀🚀");
    assert!(wrap("a b c", 0) == "a b c");
}

#[test]
fn a_word_wider_than_the_column_breaks_at_grapheme_boundaries() {
    let got = wrap("ab 漢字漢字", 4);
    assert!(got.lines().count() == 3);
    for line in got.lines() {
        assert!(width(line) <= 4);
    }
}

#[test]
fn an_adjacent_swap_costs_one_edit() {
    assert!(distance("depht", "depth", 3) == Some(1));
    assert!(distance("depth", "depht", 3) == Some(1));
    assert!(distance("depth", "depth", 3) == Some(0));
    assert!(distance("", "abc", 3) == Some(3));
    assert!(distance("abc", "xyz", 2).is_none());
    assert!(distance("verbos", "verbose", 1) == Some(1));
    assert!(distance("verbos", "verbose", 0).is_none());
}

#[test]
fn suggest_long_in_skips_an_empty_long_spelling_and_its_no_negation() {
    let mut s = Spec::new("app", "");
    s.args.push(Arg {
        cmd: 0,
        field: "quiet".into(),
        kind: Kind::Flag,
        a: Attrs::flag().short("q").negatable(true),
    });
    assert!(s.suggest_long(ROOT, "not", false).is_none());
    assert!(s.suggest_long(ROOT, "foo", false).is_none());
}

#[test]
fn first_line_keeps_the_first_doc_line_strips_crlf_and_keeps_empty_doc_empty() {
    assert!(first_line("First line\nSecond line\nThird") == "First line");
    assert!(first_line("Only one line") == "Only one line");
    assert!(first_line("").is_empty());
    assert!(first_line("First line\r\nSecond line\r\nThird") == "First line");
    assert!(first_line("\r\n").is_empty());
    assert!(first_line("\n").is_empty());
}

#[test]
fn prescan_records_no_exclude_as_a_reset_hit() {
    let mut s = Spec::new("tool", "");
    s.arg(
        ROOT,
        "exclude",
        Kind::Maybe,
        Attrs::option()
            .short("e")
            .long("exclude")
            .prescan(true)
            .negate(&["--no-exclude"]),
    );
    let hits = s.prescan(&["--no-exclude"]);
    assert!(hits.len() == 1);
    assert!(hits[0].text.is_none());
    assert!(hits[0].reset);
}

#[test]
fn complete_words_offers_flags_long_aliases_exact_aliases_children_and_the_version() {
    let mut s = Spec::new("tool", "");
    let run = s.sub(ROOT, "run", "Runs.");
    s.arg(
        ROOT,
        "interactive",
        Kind::Flag,
        Attrs::flag()
            .short("i")
            .aliases(&["+i"])
            .help("Interactive."),
    );
    s.arg(
        ROOT,
        "depth",
        Kind::One,
        Attrs::option()
            .short("d")
            .aliases(&["levels"])
            .help("Depth."),
    );
    s.arg(
        run,
        "name",
        Kind::One,
        Attrs::option().long("name").help("Name."),
    );
    let spec = s.version("tool 2.0");
    let words = Words::of(&spec, ROOT);
    assert!(words.contains("-i") && words.contains("+i") && words.contains("--interactive"));
    assert!(words.contains("-d") && words.contains("--depth") && words.contains("--levels"));
    assert!(words.contains("run") && words.contains("-V") && words.contains("--version"));
    assert!(!words.contains("--name"));
    let child = Words::of(&spec, run);
    assert!(child.contains("--name") && !child.contains("run") && !child.contains("--version"));
}

#[test]
fn complete_words_omits_inherited_help_spellings_and_isolates_siblings() {
    // Inherited short -h suppresses the short help half and leaves --help.
    let mut s = Spec::new("app", "Serves.");
    s.arg(
        ROOT,
        "host",
        Kind::One,
        Attrs::option()
            .short("h")
            .long("host")
            .value_name("HOST")
            .help("Bind host.")
            .choices(&["localhost", "127.0.0.1"]),
    );
    let run = s.sub(ROOT, "run", "Run.");
    let deep = s.sub(run, "deep", "Deep.");
    let root_words = Words::of(&s, ROOT);
    assert!(
        root_words.contains("-h") && root_words.contains("--host") && root_words.contains("--help")
    );
    let run_words = Words::of(&s, run);
    assert!(
        !run_words.contains("-h") && run_words.contains("--help") && run_words.contains("deep")
    );
    let deep_words = Words::of(&s, deep);
    assert!(!deep_words.contains("-h") && deep_words.contains("--help"));
    // Inherited primary --help suppresses --help on subcommands, leaving only -h.
    let mut s1 = Spec::new("app", "Tool.");
    s1.arg(
        ROOT,
        "help",
        Kind::Flag,
        Attrs::flag().long("help").help("Custom help."),
    );
    let run1 = s1.sub(ROOT, "run", "Run.");
    let w1 = Words::of(&s1, run1);
    assert!(w1.contains("-h") && !w1.contains("--help"));
    // Inherited bare alias help suppresses --help, leaving only -h.
    let mut s2 = Spec::new("app", "Tool.");
    s2.arg(
        ROOT,
        "guide",
        Kind::Flag,
        Attrs::flag()
            .long("guide")
            .aliases(&["help"])
            .help("Guide."),
    );
    let run2 = s2.sub(ROOT, "run", "Run.");
    let w2 = Words::of(&s2, run2);
    assert!(w2.contains("-h") && !w2.contains("--help"));
    // Exact aliases -h on root and --help on parent omit built-in help completely on leaf.
    let mut s3 = Spec::new("app", "Tool.");
    s3.arg(
        ROOT,
        "guide",
        Kind::Flag,
        Attrs::flag().long("guide").aliases(&["-h"]).help("Guide."),
    );
    let grp = s3.sub(ROOT, "grp", "Group.");
    s3.arg(
        grp,
        "manual",
        Kind::Flag,
        Attrs::flag()
            .long("manual")
            .aliases(&["--help"])
            .help("Manual."),
    );
    let leaf = s3.sub(grp, "leaf", "Leaf.");
    let wg = Words::of(&s3, grp);
    assert!(wg.contains("--manual") && wg.contains("--help") && !wg.contains("-h"));
    let wl = Words::of(&s3, leaf);
    assert!(!wl.contains("-h") && !wl.contains("--help"));
    // Inherited bare alias h spells --h, not -h, so both -h and --help remain.
    let mut s4 = Spec::new("app", "Tool.");
    s4.arg(
        ROOT,
        "height",
        Kind::Flag,
        Attrs::flag().long("height").aliases(&["h"]).help("Height."),
    );
    let run4 = s4.sub(ROOT, "run", "Run.");
    let w4 = Words::of(&s4, run4);
    assert!(w4.contains("-h") && w4.contains("--help"));
    // Sibling and ancestor-default help spellings do not suppress unrelated subcommands.
    let mut sb = Spec::new("app", "Tool.");
    let alpha = sb.sub(ROOT, "alpha", "Alpha.");
    sb.arg(
        alpha,
        "human",
        Kind::Flag,
        Attrs::flag().short("h").long("human").help("Human sizes."),
    );
    let beta = sb.sub(ROOT, "beta", "Beta.");
    let gamma = sb.sub(beta, "gamma", "Gamma.");
    let def = sb.default_sub(ROOT, "Default.");
    sb.arg(
        def,
        "help",
        Kind::Flag,
        Attrs::flag().long("help").help("Default help."),
    );
    let wa = Words::of(&sb, alpha);
    assert!(wa.contains("-h") && wa.contains("--human") && wa.contains("--help"));
    let wb = Words::of(&sb, beta);
    assert!(wb.contains("-h") && wb.contains("--help"));
    let wgs = Words::of(&sb, gamma);
    assert!(wgs.contains("-h") && wgs.contains("--help"));
}

#[test]
fn complete_words_includes_default_action_chain_options() {
    let mut s = Spec::new("app", "Root.");
    s.sub(ROOT, "init", "Init.");
    let def1 = s.default_sub(ROOT, "Default action.");
    let def2 = s.default_sub(def1, "Inner default.");
    s.arg(
        def1,
        "format",
        Kind::One,
        Attrs::option()
            .short("f")
            .long("format")
            .help("Output format.")
            .choices(&["json", "toml"]),
    );
    s.arg(
        def2,
        "strict",
        Kind::Flag,
        Attrs::flag().long("strict").help("Strict mode."),
    );
    let words = Words::of(&s, ROOT);
    assert!(
        words.contains("-f")
            && words.contains("--format")
            && words.contains("--strict")
            && words.contains("init")
    );
}
