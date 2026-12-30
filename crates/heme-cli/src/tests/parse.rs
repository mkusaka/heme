//! `std/cli/parse_tests.blood`.
#[allow(unused_imports)]
use crate::tests_expanded_parse::*;
use crate::*;

/// Sets `m.env_vals` for an env-fallback test.
pub(crate) fn inject_env(mut m: Matches, vals: Vec<EnvVal>) -> Matches {
    m.env_vals = vals;
    m
}

/// The reference str reader over `next_value_words_bytes`.
pub(crate) fn next_words(s: &Spec, token: &str) -> u64 {
    let raw = token.as_bytes();
    next_value_words_bytes(s, raw)
}

#[test]
fn count_hits_counts_indexed_and_unindexed_matches_without_allocating() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("tool"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("verbose"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Count {
                    short: Str::lit("v"),
                    long: Str::new(),
                    aliases: Vec::new(),
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("quiet"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("q"),
                    long: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let Some(v_id) = s.find_arg(ROOT_CMD, "verbose") else {
            assert!(false);
            return Ok(());
        };
        assert!(matches!(s.find_arg(ROOT_CMD, "quiet"), Some(..)));
        let m = matches(s.clone(), &vec![Str::lit("-vvv")])?;
        let b0: u64 = heap_allocs();
        let cv: u64 = count_hits(&m, ROOT_CMD, "verbose");
        let cq: u64 = count_hits(&m, ROOT_CMD, "quiet");
        let cm: u64 = count_hits(&m, ROOT_CMD, "missing");
        let a0: u64 = heap_allocs() - b0;
        assert!(cv == 3 && cq == 0 && cm == 0);
        assert_eq!(a0, 0);
        let raw = Matches {
            spec: s,
            hits: vec![
                Hit {
                    arg: v_id,
                    text: None,
                    shown: Str::lit("-v"),
                    after_double_dash: false,
                    extra: Vec::new(),
                    reset: false,
                    arg_no: 0,
                    raw: None,
                    raw_extra: Vec::new(),
                },
                Hit {
                    arg: v_id,
                    text: None,
                    shown: Str::lit("-v"),
                    after_double_dash: false,
                    extra: Vec::new(),
                    reset: false,
                    arg_no: 0,
                    raw: None,
                    raw_extra: Vec::new(),
                },
            ],
            path: vec![0],
            index: HitIndex {
                start: Vec::new(),
                order: Vec::new(),
            },
            env_vals: Vec::new(),
        };
        let b1: u64 = heap_allocs();
        let rv: u64 = count_hits(&raw, ROOT_CMD, "verbose");
        let rq: u64 = count_hits(&raw, ROOT_CMD, "quiet");
        let rm: u64 = count_hits(&raw, ROOT_CMD, "missing");
        let a1: u64 = heap_allocs() - b1;
        assert!(rv == 2 && rq == 0 && rm == 0);
        assert_eq!(a1, 0);
        Ok(())
    });
}

pub(crate) fn chained_default_hyphen_spec() -> Spec {
    let mut s = root(Str::lit("chain"), Str::new());
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("config"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                short: Str::lit("C"),
                long: Str::lit("config"),
                negatable: true,
                aliases: Vec::new(),
                default: None,
            },
            opts: ArgOptions {
                prescan: true,
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            help: Str::new(),
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let mid: CmdId = default_sub(&mut s, ROOT_CMD, Str::lit("middle"));
    let leaf: CmdId = default_sub(&mut s, mid, Str::lit("leaf"));
    let _ = arg(
        &mut s,
        leaf,
        Str::lit("items"),
        Kind::Many,
        Attrs {
            role: ArgRole::Positional {
                value_name: Str::new(),
                default: None,
            },
            opts: ArgOptions {
                allow_non_letter_hyphens: true,
                trailing_var_arg: true,
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            help: Str::new(),
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    s
}

#[test]
fn prescan_and_matchers_share_chained_default_action_hyphens_here_and_trailing_var_arg() {
    rt::testing::check(|| {
        let args: Vec<Str> = vec![Str::lit("-7"), Str::lit("--no-config")];
        assert_eq!(
            prescan(&chained_default_hyphen_spec(), &args).len() as u64,
            0
        );
        let mr = matches_ref(chained_default_hyphen_spec(), &args)?;
        assert_eq!(count_hits(&mr, ROOT_CMD, "config"), 0);
        assert!(
            (if mr.hits.len() == 2
                && let Some(t0) = &mr.hits[0].text
                && t0 == "-7"
                && let Some(t1) = &mr.hits[1].text
                && t1 == "--no-config"
            {
                true
            } else {
                false
            })
        );
        assert!(!mr.hits[0].after_double_dash);
        assert!(!mr.hits[1].after_double_dash);
        // Declared flag before the hyphen operand stays a flag in both readers; ASCII letter `-z` is rejected.
        let before: Vec<Str> = vec![Str::lit("-C"), Str::lit("-7"), Str::lit("--no-config")];
        assert_eq!(
            prescan(&chained_default_hyphen_spec(), &before).len() as u64,
            1
        );
        let bad: Vec<Str> = vec![Str::lit("-z")];
        let refused: bool = match 'try_1: {
            let _ = match matches_ref(chained_default_hyphen_spec(), &bad) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Usage { code, .. }) => code == 2,
        };
        assert!(refused);
        Ok(())
    });
}

pub(crate) fn parity_spec() -> Spec {
    let s = root(Str::lit("par"), Str::new());
    let mut s = with_version(s, "1.0");
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("config"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                short: Str::lit("C"),
                long: Str::lit("config"),
                negatable: true,
                aliases: Vec::new(),
                default: None,
            },
            opts: ArgOptions {
                prescan: true,
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            help: Str::new(),
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("macro"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                short: Str::lit("m"),
                long: Str::lit("macro"),
                aliases: Vec::new(),
                negatable: false,
                default: None,
            },
            opts: ArgOptions {
                expand: vec![Str::lit("--no-config")],
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            help: Str::new(),
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("out"),
        Kind::Maybe,
        Attrs {
            role: ArgRole::Option {
                short: Str::lit("o"),
                long: Str::lit("out"),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            opts: ArgOptions {
                raw_bytes: true,
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_pair_value: false,
            },
            help: Str::new(),
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("tag"),
        Kind::Many,
        Attrs {
            role: ArgRole::Option {
                short: Str::lit("t"),
                long: Str::lit("tag"),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            opts: ArgOptions {
                delimiter: Str::lit(","),
                default_missing: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            help: Str::new(),
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("pair"),
        Kind::Many,
        Attrs {
            role: ArgRole::Option {
                short: Str::lit("p"),
                long: Str::lit("pair"),
                arity: 2,
                aliases: Vec::new(),
                last_wins: false,
                value_name: Str::new(),
                default: None,
            },
            opts: ArgOptions {
                raw_pair_value: true,
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
            },
            help: Str::new(),
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("ex_pair"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                long: Str::lit("ex-pair"),
                short: Str::new(),
                aliases: Vec::new(),
                negatable: false,
                default: None,
            },
            opts: ArgOptions {
                expand: vec![Str::lit("--pair"), Str::lit("k")],
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            help: Str::new(),
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("rest"),
        Kind::Many,
        Attrs {
            role: ArgRole::Positional {
                value_name: Str::new(),
                default: None,
            },
            opts: ArgOptions {
                raw_bytes: true,
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_pair_value: false,
            },
            help: Str::new(),
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    s
}

#[test]
fn matches_ref_scans_str_directly_with_full_parity_on_delimiters_pairs_ospath_and_expand() {
    rt::testing::check(|| {
        let argv: Vec<Str> = vec![
            Str::lit("-mo"),
            Str::lit("/tmp/a_very_long_output_path_exceeding_inline_str.bin"),
            Str::lit("--tag=x,y,"),
            Str::lit("--pair=k1"),
            Str::lit("v1"),
            Str::lit("-"),
            Str::new(),
            Str::lit("--"),
            Str::lit("-C"),
            Str::lit("--no-config"),
        ];
        let m = matches_ref(parity_spec(), &argv)?;
        assert!(texts(&m, ROOT_CMD, "config") == vec![Str::lit("false")]);
        assert!(
            os_path(&m, ROOT_CMD, "out")
                .unwrap_or_else(|| rt::OsPath::new())
                .eq_bytes(b"/tmp/a_very_long_output_path_exceeding_inline_str.bin")
        );
        assert!(texts(&m, ROOT_CMD, "tag") == vec![Str::lit("x"), Str::lit("y"), Str::new()]);
        assert_eq!(os_path_pairs(&m, ROOT_CMD, "pair").len() as u64, 1);
        assert_eq!(&*os_path_pairs(&m, ROOT_CMD, "pair")[0].0, "k1");
        assert!(os_path_pairs(&m, ROOT_CMD, "pair")[0].1.eq_bytes(b"v1"));
        let ops = raw_operands(&m, ROOT_CMD, "rest");
        assert_eq!(ops.len() as u64, 4);
        assert!(!ops[0].after_double_dash && ops[0].path.is_dash());
        assert!(!ops[1].after_double_dash && ops[1].path.eq_bytes(b""));
        assert!(ops[2].after_double_dash && ops[2].path.eq_bytes(b"-C"));
        assert!(ops[3].after_double_dash && ops[3].path.eq_bytes(b"--no-config"));
        Ok(())
    });
}

#[test]
fn prescan_matches_full_matcher_on_completions_completions_shell_and_expand() {
    rt::testing::check(|| {
        let p1 = prescan(
            &parity_spec(),
            &[
                Str::lit("--completions"),
                Str::lit("bash"),
                Str::lit("--no-config"),
            ],
        );
        assert!(p1.len() == 1 && matches!(&p1[0].text, Some(t1) if t1 == "false"));
        let p2 = prescan(
            &parity_spec(),
            &[Str::lit("--completions=bash"), Str::lit("--no-config")],
        );
        assert!(p2.len() == 1 && matches!(&p2[0].text, Some(t2) if t2 == "false"));
        let p3 = prescan(
            &parity_spec(),
            &[Str::lit("--completions"), Str::lit("--no-config")],
        );
        assert_eq!(p3.len() as u64, 0);
        let p4 = prescan(
            &parity_spec(),
            &[Str::lit("-mo"), Str::lit("file"), Str::lit("-C")],
        );
        assert_eq!(p4.len() as u64, 2);
        assert!(matches!(&p4[0].text, Some(t4) if t4 == "false"));
        assert!(matches!(p4[1].text, None));
        let missing_comp: u8 = match 'try_2: {
            let _ = match matches_ref(parity_spec(), &[Str::lit("--completions")]) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(Usage { code, .. }) => code,
        };
        assert_eq!(missing_comp, 2);
        let ok_comp: u8 = match 'try_3: {
            let _ = match matches_ref(
                parity_spec(),
                &[Str::lit("--completions"), Str::lit("bash")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(9)
        } {
            Ok(v) => v,
            Err(Usage { code, .. }) => code,
        };
        assert_eq!(ok_comp, 0);
        Ok(())
    });
}

#[test]
fn expand_injecting_the_first_slot_of_raw_pair_value_preserves_raw_second_slot_bytes_on_posix() {
    rt::testing::check(|| {
        let mut a0: Bytes = Bytes::with_capacity(9);
        rt::push_bytes(&mut a0, b"--ex-pair");
        let mut a1: Bytes = Bytes::with_capacity(4);
        rt::push_bytes(&mut a1, b"v_\xff!");
        let argv: Vec<Bytes> = vec![a0, a1];
        let m = matches_bytes_target(parity_spec(), &argv, 0)?;
        let ps = os_path_pairs(&m, ROOT_CMD, "pair");
        assert!(ps.len() == 1 && ps[0].0 == "k" && ps[0].1.eq_bytes(b"v_\xff!"));
        Ok(())
    });
}

#[test]
fn prescan_and_matches_ref_over_str_do_not_copy_argv_into_bytes_per_token() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("alloc"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("config"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("config"),
                    negatable: true,
                    short: Str::new(),
                    aliases: Vec::new(),
                    default: None,
                },
                opts: ArgOptions {
                    prescan: true,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("verbose"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("verbose-flag-longer-than-twenty-three-bytes"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let short_args: Vec<Str> = vec![
            Str::lit("--verbose-flag-longer-than-twenty-three-bytes"),
            Str::lit("--verbose-flag-longer-than-twenty-three-bytes"),
        ];
        let many_args: Vec<Str> = vec![
            Str::lit("--verbose-flag-longer-than-twenty-three-bytes"),
            Str::lit("--verbose-flag-longer-than-twenty-three-bytes"),
            Str::lit("--verbose-flag-longer-than-twenty-three-bytes"),
            Str::lit("--verbose-flag-longer-than-twenty-three-bytes"),
            Str::lit("--verbose-flag-longer-than-twenty-three-bytes"),
            Str::lit("--verbose-flag-longer-than-twenty-three-bytes"),
            Str::lit("--verbose-flag-longer-than-twenty-three-bytes"),
            Str::lit("--verbose-flag-longer-than-twenty-three-bytes"),
            Str::lit("--verbose-flag-longer-than-twenty-three-bytes"),
            Str::lit("--verbose-flag-longer-than-twenty-three-bytes"),
            Str::lit("--verbose-flag-longer-than-twenty-three-bytes"),
            Str::lit("--verbose-flag-longer-than-twenty-three-bytes"),
            Str::lit("--verbose-flag-longer-than-twenty-three-bytes"),
            Str::lit("--verbose-flag-longer-than-twenty-three-bytes"),
            Str::lit("--verbose-flag-longer-than-twenty-three-bytes"),
            Str::lit("--verbose-flag-longer-than-twenty-three-bytes"),
        ];
        let b0: u64 = heap_allocs();
        let _ = prescan(&s, &short_args);
        let a_short: u64 = heap_allocs() - b0;
        let b1: u64 = heap_allocs();
        let _ = prescan(&s, &many_args);
        let a_many: u64 = heap_allocs() - b1;
        assert_eq!(a_many, a_short);
        // After `--help`, unknown short flags record no hits; scanning [str] directly allocates zero
        // Bytes buffers per token regardless of argv length.
        let help_short: Vec<Str> = vec![Str::lit("--help"), Str::lit("-x"), Str::lit("-x")];
        let help_many: Vec<Str> = vec![
            Str::lit("--help"),
            Str::lit("-x"),
            Str::lit("-x"),
            Str::lit("-x"),
            Str::lit("-x"),
            Str::lit("-x"),
            Str::lit("-x"),
            Str::lit("-x"),
            Str::lit("-x"),
            Str::lit("-x"),
            Str::lit("-x"),
            Str::lit("-x"),
            Str::lit("-x"),
            Str::lit("-x"),
            Str::lit("-x"),
            Str::lit("-x"),
            Str::lit("-x"),
        ];
        let s1 = s.clone();
        let b2: u64 = heap_allocs();
        let c2: u8 = match 'try_4: {
            let _ = match matches_ref(s1, &help_short) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(9)
        } {
            Ok(v) => v,
            Err(Usage { code, .. }) => code,
        };
        let m_short: u64 = heap_allocs() - b2;
        let b3: u64 = heap_allocs();
        let c3: u8 = match 'try_5: {
            let _ = match matches_ref(s, &help_many) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(9)
        } {
            Ok(v) => v,
            Err(Usage { code, .. }) => code,
        };
        let m_many: u64 = heap_allocs() - b3;
        assert!(c2 == 0 && c3 == 0 && m_many == m_short);
        Ok(())
    });
}

pub(crate) fn mk_bytes(bs: &[u8]) -> Bytes {
    let mut b: Bytes = Bytes::with_capacity(bs.len());
    rt::push_bytes(&mut b, bs);
    b
}

pub(crate) fn reader_precedence_spec() -> Spec {
    let mut s = root(Str::lit("prec"), Str::new());
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("opt"),
        Kind::Many,
        Attrs {
            role: ArgRole::Option {
                long: Str::lit("opt"),
                default: Some(Str::lit("def")),
                short: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
            },
            opts: ArgOptions {
                negate: vec![Str::lit("--no-opt")],
                env: Str::lit("APP_OPT"),
                default_missing: Str::new(),
                delimiter: Str::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            help: Str::new(),
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("no_env"),
        Kind::Many,
        Attrs {
            role: ArgRole::Option {
                long: Str::lit("no-env"),
                default: Some(Str::lit("fallback")),
                short: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
            },
            opts: ArgOptions {
                negate: vec![Str::lit("--no-no-env")],
                env: Str::new(),
                default_missing: Str::new(),
                delimiter: Str::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            help: Str::new(),
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("plain"),
        Kind::Many,
        Attrs {
            role: ArgRole::Option {
                long: Str::lit("plain"),
                short: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            opts: ArgOptions {
                negate: vec![Str::lit("--no-plain")],
                default_missing: Str::new(),
                delimiter: Str::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            help: Str::new(),
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("path"),
        Kind::Many,
        Attrs {
            role: ArgRole::Option {
                long: Str::lit("path"),
                default: Some(Str::lit("/def")),
                short: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
            },
            opts: ArgOptions {
                negate: vec![Str::lit("--no-path")],
                env: Str::lit("APP_PATH"),
                raw_bytes: true,
                default_missing: Str::new(),
                delimiter: Str::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                raw_pair_value: false,
            },
            help: Str::new(),
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("pair"),
        Kind::Many,
        Attrs {
            role: ArgRole::Option {
                long: Str::lit("pair"),
                arity: 2,
                default: Some(Str::lit("d")),
                short: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                value_name: Str::new(),
            },
            opts: ArgOptions {
                negate: vec![Str::lit("--no-pair")],
                env: Str::lit("APP_PAIR"),
                default_missing: Str::new(),
                delimiter: Str::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            help: Str::new(),
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("rpair"),
        Kind::Many,
        Attrs {
            role: ArgRole::Option {
                long: Str::lit("rpair"),
                arity: 2,
                default: Some(Str::lit("d")),
                short: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                value_name: Str::new(),
            },
            opts: ArgOptions {
                negate: vec![Str::lit("--no-rpair")],
                env: Str::lit("APP_RPAIR"),
                raw_pair_value: true,
                default_missing: Str::new(),
                delimiter: Str::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                raw_bytes: false,
            },
            help: Str::new(),
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    s
}

#[test]
fn matches_readers_preserve_reset_env_empty_env_and_default_precedence() {
    rt::testing::check(|| {
        let s = reader_precedence_spec();
        let env_full: Vec<EnvVal> = vec![
            EnvVal {
                name: Str::lit("APP_OPT"),
                value: Str::lit("env1"),
            },
            EnvVal {
                name: Str::lit("APP_OPT"),
                value: Str::lit("env2"),
            },
            EnvVal {
                name: Str::new(),
                value: Str::lit("bogus"),
            },
            EnvVal {
                name: Str::lit("APP_PATH"),
                value: Str::lit("/env1"),
            },
            EnvVal {
                name: Str::lit("APP_PATH"),
                value: Str::lit("/env2"),
            },
            EnvVal {
                name: Str::lit("APP_PAIR"),
                value: Str::lit("ep"),
            },
            EnvVal {
                name: Str::lit("APP_RPAIR"),
                value: Str::lit("erp"),
            },
        ];
        let env_empty: Vec<EnvVal> = vec![
            EnvVal {
                name: Str::lit("APP_OPT"),
                value: Str::new(),
            },
            EnvVal {
                name: Str::lit("APP_PATH"),
                value: Str::new(),
            },
        ];
        let help_text: Str = help(&s, ROOT_CMD, HelpLevel::Long);
        assert!(
            help_text.contains("[env: APP_OPT]")
                && !help_text.contains("[env: APP_PAIR]")
                && !help_text.contains("[env: APP_RPAIR]")
        );
        // Unset env and absent argv: default applies to single-arity readers, never to multi-arity options.
        let m_def = matches(s.clone(), &Vec::new())?;
        assert!(texts(&m_def, ROOT_CMD, "missing").is_empty());
        assert!(os_paths(&m_def, ROOT_CMD, "missing").is_empty());
        assert!(groups(&m_def, ROOT_CMD, "missing").is_empty());
        assert!(pairs(&m_def, ROOT_CMD, "missing").is_empty());
        assert!(os_path_pairs(&m_def, ROOT_CMD, "missing").is_empty());
        assert!(texts(&m_def, ROOT_CMD, "plain").is_empty());
        assert!(texts(&m_def, ROOT_CMD, "opt") == vec![Str::lit("def")]);
        assert!(groups(&m_def, ROOT_CMD, "opt") == vec![vec![Str::lit("def")]]);
        let dp: Vec<OsPath> = os_paths(&m_def, ROOT_CMD, "path");
        assert!(dp.len() == 1 && dp[0].eq_bytes(b"/def"));
        assert!(texts(&m_def, ROOT_CMD, "pair").is_empty());
        assert!(groups(&m_def, ROOT_CMD, "pair").is_empty());
        assert!(pairs(&m_def, ROOT_CMD, "pair").is_empty());
        assert!(os_path_pairs(&m_def, ROOT_CMD, "rpair").is_empty());
        // First matching env entry wins over duplicates and default; empty configured env name ignores EnvVal("").
        // Multi-arity options never read a single-string env fallback across any reader.
        let m_env = inject_env(matches(s.clone(), &Vec::new())?, rt::clone_vec(&env_full));
        assert!(texts(&m_env, ROOT_CMD, "opt") == vec![Str::lit("env1")]);
        assert!(groups(&m_env, ROOT_CMD, "opt") == vec![vec![Str::lit("env1")]]);
        assert!(texts(&m_env, ROOT_CMD, "no_env") == vec![Str::lit("fallback")]);
        let ep: Vec<OsPath> = os_paths(&m_env, ROOT_CMD, "path");
        assert!(ep.len() == 1 && ep[0].eq_bytes(b"/env1"));
        assert!(texts(&m_env, ROOT_CMD, "pair").is_empty());
        assert_eq!(os_paths(&m_env, ROOT_CMD, "pair").len() as u64, 0);
        assert!(groups(&m_env, ROOT_CMD, "pair").is_empty());
        assert!(matches!(group(&m_env, ROOT_CMD, "pair"), None));
        assert!(pairs(&m_env, ROOT_CMD, "pair").is_empty());
        assert!(matches!(pair(&m_env, ROOT_CMD, "pair"), None));
        assert!(os_path_pairs(&m_env, ROOT_CMD, "rpair").is_empty());
        assert!(matches!(os_path_pair(&m_env, ROOT_CMD, "rpair"), None));
        // Present empty env value overrides the declared default.
        let m_empty_env = inject_env(matches(s.clone(), &Vec::new())?, rt::clone_vec(&env_empty));
        assert!(texts(&m_empty_env, ROOT_CMD, "opt") == vec![Str::new()]);
        assert!(groups(&m_empty_env, ROOT_CMD, "opt") == vec![vec![Str::new()]]);
        let eep: Vec<OsPath> = os_paths(&m_empty_env, ROOT_CMD, "path");
        assert!(eep.len() == 1 && eep[0].eq_bytes(b""));
        // Reset clears prior hits and falls back to env (including empty env) or default; explicit empty argv stays active.
        let m_reset_env = inject_env(
            matches(
                s.clone(),
                &vec![
                    Str::lit("--opt"),
                    Str::lit("a"),
                    Str::lit("--opt"),
                    Str::lit("b"),
                    Str::lit("--no-opt"),
                    Str::lit("--pair"),
                    Str::lit("k"),
                    Str::lit("v"),
                    Str::lit("--no-pair"),
                ],
            )?,
            rt::clone_vec(&env_full),
        );
        assert!(texts(&m_reset_env, ROOT_CMD, "opt") == vec![Str::lit("env1")]);
        assert!(groups(&m_reset_env, ROOT_CMD, "opt") == vec![vec![Str::lit("env1")]]);
        assert!(texts(&m_reset_env, ROOT_CMD, "pair").is_empty());
        assert!(groups(&m_reset_env, ROOT_CMD, "pair").is_empty());
        assert!(matches!(group(&m_reset_env, ROOT_CMD, "pair"), None));
        assert!(pairs(&m_reset_env, ROOT_CMD, "pair").is_empty());
        assert!(matches!(pair(&m_reset_env, ROOT_CMD, "pair"), None));
        assert!(hit_arg_nos(&m_reset_env, ROOT_CMD, "opt").is_empty());
        let m_reset_empty = inject_env(
            matches(
                s.clone(),
                &vec![
                    Str::lit("--opt"),
                    Str::lit("a"),
                    Str::lit("--no-opt"),
                    Str::lit("--path"),
                    Str::lit("/x"),
                    Str::lit("--no-path"),
                ],
            )?,
            env_empty,
        );
        assert!(texts(&m_reset_empty, ROOT_CMD, "opt") == vec![Str::new()]);
        let rep: Vec<OsPath> = os_paths(&m_reset_empty, ROOT_CMD, "path");
        assert!(rep.len() == 1 && rep[0].eq_bytes(b""));
        let m_reset_def = matches(
            s.clone(),
            &vec![
                Str::lit("--opt"),
                Str::lit("a"),
                Str::lit("--no-opt"),
                Str::lit("--plain"),
                Str::lit("x"),
                Str::lit("--no-plain"),
            ],
        )?;
        assert!(texts(&m_reset_def, ROOT_CMD, "opt") == vec![Str::lit("def")]);
        assert!(hit_arg_nos(&m_reset_def, ROOT_CMD, "opt").is_empty());
        assert!(texts(&m_reset_def, ROOT_CMD, "plain").is_empty());
        // Explicit flag (including empty string) and post-reset hits override env and default.
        let m_flag = inject_env(
            matches(
                s.clone(),
                &vec![
                    Str::lit("--opt"),
                    Str::lit("a"),
                    Str::lit("--no-opt"),
                    Str::lit("--opt"),
                    Str::new(),
                    Str::lit("--pair"),
                    Str::lit("k1"),
                    Str::lit("v1"),
                    Str::lit("--no-pair"),
                    Str::lit("--pair"),
                    Str::lit("k2"),
                    Str::lit("v2"),
                ],
            )?,
            rt::clone_vec(&env_full),
        );
        assert!(texts(&m_flag, ROOT_CMD, "opt") == vec![Str::new()]);
        assert!(groups(&m_flag, ROOT_CMD, "opt") == vec![vec![Str::new()]]);
        assert!(pairs(&m_flag, ROOT_CMD, "pair") == vec![(Str::lit("k2"), Str::lit("v2"))]);
        assert!(groups(&m_flag, ROOT_CMD, "pair") == vec![vec![Str::lit("k2"), Str::lit("v2")]]);
        assert!(hit_arg_nos(&m_flag, ROOT_CMD, "opt") == vec![5]);
        assert!(hit_arg_nos(&m_flag, ROOT_CMD, "pair") == vec![12, 12]);
        // Raw OS-byte os_paths and os_path_pairs keep bytes after a reset and never fall back on rpair.
        let raw_args: Vec<Bytes> = vec![
            mk_bytes(b"--path"),
            mk_bytes(b"/old"),
            mk_bytes(b"--no-path"),
            mk_bytes(b"--path"),
            mk_bytes(b"/raw_\xff"),
            mk_bytes(b"--rpair"),
            mk_bytes(b"a"),
            mk_bytes(b"/p1"),
            mk_bytes(b"--no-rpair"),
            mk_bytes(b"--rpair"),
            mk_bytes(b"b"),
            mk_bytes(b"/p_\xfe"),
        ];
        let m_raw = inject_env(
            matches_bytes_target(s.clone(), &raw_args, 0)?,
            rt::clone_vec(&env_full),
        );
        let rp: Vec<OsPath> = os_paths(&m_raw, ROOT_CMD, "path");
        assert!(rp.len() == 1 && rp[0].eq_bytes(b"/raw_\xff"));
        let rps: Vec<(Str, OsPath)> = os_path_pairs(&m_raw, ROOT_CMD, "rpair");
        assert!(rps.len() == 1 && rps[0].0 == "b" && rps[0].1.eq_bytes(b"/p_\xfe"));
        let raw_cleared_args: Vec<Bytes> = vec![
            mk_bytes(b"--path"),
            mk_bytes(b"/old"),
            mk_bytes(b"--no-path"),
            mk_bytes(b"--rpair"),
            mk_bytes(b"a"),
            mk_bytes(b"/p1"),
            mk_bytes(b"--no-rpair"),
        ];
        let m_raw_clr = inject_env(
            matches_bytes_target(s.clone(), &raw_cleared_args, 0)?,
            rt::clone_vec(&env_full),
        );
        let rcp: Vec<OsPath> = os_paths(&m_raw_clr, ROOT_CMD, "path");
        assert!(rcp.len() == 1 && rcp[0].eq_bytes(b"/env1"));
        assert!(groups(&m_raw_clr, ROOT_CMD, "rpair").is_empty());
        assert!(os_path_pairs(&m_raw_clr, ROOT_CMD, "rpair").is_empty());
        // Unindexed hand-assembled Matches: verify both reset-to-fallback and surviving post-reset hits
        // with interleaved other-argument hits across all six active-hit readers.
        let Some(opt_id) = s.find_arg(ROOT_CMD, "opt") else {
            assert!(false);
            return Ok(());
        };
        let Some(plain_id) = s.find_arg(ROOT_CMD, "plain") else {
            assert!(false);
            return Ok(());
        };
        let Some(path_id) = s.find_arg(ROOT_CMD, "path") else {
            assert!(false);
            return Ok(());
        };
        let Some(pair_id) = s.find_arg(ROOT_CMD, "pair") else {
            assert!(false);
            return Ok(());
        };
        let Some(rpair_id) = s.find_arg(ROOT_CMD, "rpair") else {
            assert!(false);
            return Ok(());
        };
        let unindexed_reset = inject_env(
            Matches {
                spec: s.clone(),
                hits: vec![
                    Hit {
                        arg: opt_id,
                        text: Some(Str::lit("x")),
                        shown: Str::lit("--opt"),
                        after_double_dash: false,
                        extra: Vec::new(),
                        reset: false,
                        arg_no: 0,
                        raw: None,
                        raw_extra: Vec::new(),
                    },
                    Hit {
                        arg: opt_id,
                        text: None,
                        shown: Str::lit("--no-opt"),
                        reset: true,
                        after_double_dash: false,
                        extra: Vec::new(),
                        arg_no: 0,
                        raw: None,
                        raw_extra: Vec::new(),
                    },
                    Hit {
                        arg: path_id,
                        text: Some(Str::lit("/x")),
                        shown: Str::lit("--path"),
                        after_double_dash: false,
                        extra: Vec::new(),
                        reset: false,
                        arg_no: 0,
                        raw: None,
                        raw_extra: Vec::new(),
                    },
                    Hit {
                        arg: path_id,
                        text: None,
                        shown: Str::lit("--no-path"),
                        reset: true,
                        after_double_dash: false,
                        extra: Vec::new(),
                        arg_no: 0,
                        raw: None,
                        raw_extra: Vec::new(),
                    },
                    Hit {
                        arg: pair_id,
                        text: Some(Str::lit("k")),
                        shown: Str::lit("--pair"),
                        extra: vec![Str::lit("v")],
                        after_double_dash: false,
                        reset: false,
                        arg_no: 0,
                        raw: None,
                        raw_extra: Vec::new(),
                    },
                    Hit {
                        arg: pair_id,
                        text: None,
                        shown: Str::lit("--no-pair"),
                        reset: true,
                        after_double_dash: false,
                        extra: Vec::new(),
                        arg_no: 0,
                        raw: None,
                        raw_extra: Vec::new(),
                    },
                    Hit {
                        arg: rpair_id,
                        text: Some(Str::lit("a")),
                        shown: Str::lit("--rpair"),
                        extra: vec![Str::lit("/p")],
                        after_double_dash: false,
                        reset: false,
                        arg_no: 0,
                        raw: None,
                        raw_extra: Vec::new(),
                    },
                    Hit {
                        arg: rpair_id,
                        text: None,
                        shown: Str::lit("--no-rpair"),
                        reset: true,
                        after_double_dash: false,
                        extra: Vec::new(),
                        arg_no: 0,
                        raw: None,
                        raw_extra: Vec::new(),
                    },
                ],
                path: vec![0],
                index: HitIndex {
                    start: Vec::new(),
                    order: Vec::new(),
                },
                env_vals: Vec::new(),
            },
            rt::clone_vec(&env_full),
        );
        assert!(texts(&unindexed_reset, ROOT_CMD, "opt") == vec![Str::lit("env1")]);
        assert!(groups(&unindexed_reset, ROOT_CMD, "opt") == vec![vec![Str::lit("env1")]]);
        let urp: Vec<OsPath> = os_paths(&unindexed_reset, ROOT_CMD, "path");
        assert!(urp.len() == 1 && urp[0].eq_bytes(b"/env1"));
        assert!(groups(&unindexed_reset, ROOT_CMD, "pair").is_empty());
        assert!(pairs(&unindexed_reset, ROOT_CMD, "pair").is_empty());
        assert!(groups(&unindexed_reset, ROOT_CMD, "rpair").is_empty());
        assert!(os_path_pairs(&unindexed_reset, ROOT_CMD, "rpair").is_empty());
        assert!(hit_arg_nos(&unindexed_reset, ROOT_CMD, "opt").is_empty());
        let unindexed_keep = inject_env(
            Matches {
                spec: s,
                hits: vec![
                    Hit {
                        arg: plain_id,
                        text: Some(Str::lit("noise-before")),
                        shown: Str::lit("--plain"),
                        arg_no: 1,
                        after_double_dash: false,
                        extra: Vec::new(),
                        reset: false,
                        raw: None,
                        raw_extra: Vec::new(),
                    },
                    Hit {
                        arg: opt_id,
                        text: Some(Str::lit("x")),
                        shown: Str::lit("--opt"),
                        arg_no: 2,
                        after_double_dash: false,
                        extra: Vec::new(),
                        reset: false,
                        raw: None,
                        raw_extra: Vec::new(),
                    },
                    Hit {
                        arg: opt_id,
                        text: None,
                        shown: Str::lit("--no-opt"),
                        reset: true,
                        arg_no: 3,
                        after_double_dash: false,
                        extra: Vec::new(),
                        raw: None,
                        raw_extra: Vec::new(),
                    },
                    Hit {
                        arg: opt_id,
                        text: Some(Str::lit("keep")),
                        shown: Str::lit("--opt"),
                        arg_no: 4,
                        after_double_dash: false,
                        extra: Vec::new(),
                        reset: false,
                        raw: None,
                        raw_extra: Vec::new(),
                    },
                    Hit {
                        arg: path_id,
                        text: Some(Str::lit("/old")),
                        shown: Str::lit("--path"),
                        arg_no: 5,
                        after_double_dash: false,
                        extra: Vec::new(),
                        reset: false,
                        raw: None,
                        raw_extra: Vec::new(),
                    },
                    Hit {
                        arg: path_id,
                        text: None,
                        shown: Str::lit("--no-path"),
                        reset: true,
                        arg_no: 6,
                        after_double_dash: false,
                        extra: Vec::new(),
                        raw: None,
                        raw_extra: Vec::new(),
                    },
                    Hit {
                        arg: path_id,
                        text: None,
                        shown: Str::lit("--path"),
                        raw: Some(mk_bytes(b"/keep_\xff")),
                        arg_no: 7,
                        after_double_dash: false,
                        extra: Vec::new(),
                        reset: false,
                        raw_extra: Vec::new(),
                    },
                    Hit {
                        arg: pair_id,
                        text: Some(Str::lit("k1")),
                        shown: Str::lit("--pair"),
                        extra: vec![Str::lit("v1")],
                        arg_no: 8,
                        after_double_dash: false,
                        reset: false,
                        raw: None,
                        raw_extra: Vec::new(),
                    },
                    Hit {
                        arg: pair_id,
                        text: None,
                        shown: Str::lit("--no-pair"),
                        reset: true,
                        arg_no: 9,
                        after_double_dash: false,
                        extra: Vec::new(),
                        raw: None,
                        raw_extra: Vec::new(),
                    },
                    Hit {
                        arg: pair_id,
                        text: Some(Str::lit("k2")),
                        shown: Str::lit("--pair"),
                        extra: vec![Str::lit("v2")],
                        arg_no: 10,
                        after_double_dash: false,
                        reset: false,
                        raw: None,
                        raw_extra: Vec::new(),
                    },
                    Hit {
                        arg: rpair_id,
                        text: Some(Str::lit("a")),
                        shown: Str::lit("--rpair"),
                        extra: vec![Str::lit("/p1")],
                        arg_no: 11,
                        after_double_dash: false,
                        reset: false,
                        raw: None,
                        raw_extra: Vec::new(),
                    },
                    Hit {
                        arg: rpair_id,
                        text: None,
                        shown: Str::lit("--no-rpair"),
                        reset: true,
                        arg_no: 12,
                        after_double_dash: false,
                        extra: Vec::new(),
                        raw: None,
                        raw_extra: Vec::new(),
                    },
                    Hit {
                        arg: rpair_id,
                        text: Some(Str::lit("b")),
                        shown: Str::lit("--rpair"),
                        raw_extra: vec![mk_bytes(b"/p_\xfe")],
                        arg_no: 13,
                        after_double_dash: false,
                        extra: Vec::new(),
                        reset: false,
                        raw: None,
                    },
                    Hit {
                        arg: plain_id,
                        text: Some(Str::lit("noise-after")),
                        shown: Str::lit("--plain"),
                        arg_no: 14,
                        after_double_dash: false,
                        extra: Vec::new(),
                        reset: false,
                        raw: None,
                        raw_extra: Vec::new(),
                    },
                ],
                path: vec![0],
                index: HitIndex {
                    start: Vec::new(),
                    order: Vec::new(),
                },
                env_vals: Vec::new(),
            },
            env_full,
        );
        assert!(texts(&unindexed_keep, ROOT_CMD, "opt") == vec![Str::lit("keep")]);
        assert!(groups(&unindexed_keep, ROOT_CMD, "opt") == vec![vec![Str::lit("keep")]]);
        assert!(
            texts(&unindexed_keep, ROOT_CMD, "plain")
                == vec![Str::lit("noise-before"), Str::lit("noise-after")]
        );
        assert!(hit_arg_nos(&unindexed_keep, ROOT_CMD, "opt") == vec![4]);
        assert!(hit_arg_nos(&unindexed_keep, ROOT_CMD, "pair") == vec![10, 10]);
        let ukp: Vec<OsPath> = os_paths(&unindexed_keep, ROOT_CMD, "path");
        assert!(ukp.len() == 1 && ukp[0].eq_bytes(b"/keep_\xff"));
        assert!(pairs(&unindexed_keep, ROOT_CMD, "pair") == vec![(Str::lit("k2"), Str::lit("v2"))]);
        assert!(
            groups(&unindexed_keep, ROOT_CMD, "pair") == vec![vec![Str::lit("k2"), Str::lit("v2")]]
        );
        let ukrp: Vec<(Str, OsPath)> = os_path_pairs(&unindexed_keep, ROOT_CMD, "rpair");
        assert!(ukrp.len() == 1 && ukrp[0].0 == "b" && ukrp[0].1.eq_bytes(b"/p_\xfe"));
        Ok(())
    });
}

pub(crate) fn required_env_spec() -> Spec {
    let mut s = root(Str::lit("reqenv"), Str::new());
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("token"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                long: Str::lit("token"),
                short: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            opts: ArgOptions {
                negate: vec![Str::lit("--no-token")],
                env: Str::lit("APP_TOKEN"),
                default_missing: Str::new(),
                delimiter: Str::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            help: Str::new(),
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("input"),
        Kind::One,
        Attrs {
            role: ArgRole::Positional {
                value_name: Str::new(),
                default: None,
            },
            opts: ArgOptions {
                env: Str::lit("APP_INPUT"),
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            help: Str::new(),
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    s
}

pub(crate) fn missing_fields(s: Spec) -> Vec<Str> {
    let mut names: Map<ArgId, Str> = rt::Map::new();
    for a in s.args.iter() {
        if let Some(id) = s.find_arg(ROOT_CMD, &a.field) {
            let _ = names.insert(id, a.field.clone());
        }
    }
    match 'try_7: {
        let _ = match match_env_bytes(s) {
            Ok(v) => v,
            Err(e) => break 'try_7 Err(e),
        };
        Ok(Vec::new())
    } {
        Ok(v) => v,
        Err(Usage { kind, .. }) => match kind {
            UsageKind::Error(err) => match err {
                ParseError::MissingRequired { args, .. } => {
                    let mut out: Vec<Str> = Vec::new();
                    for &id in args.iter() {
                        out.push(names.get_cloned(&id).unwrap_or_default());
                    }
                    out
                }
                _ => vec![Str::lit("other-error")],
            },
            _ => vec![Str::lit("non-error")],
        },
    }
}

#[test]
fn match_env_bytes_resolves_env_before_missingrequired_and_rejects_multi_arity_env() {
    rt::testing::check(|| {
        {
            let _layer_9 = rt::sys::env::Test::provide();

            assert!(
                missing_fields(required_env_spec()) == vec![Str::lit("token"), Str::lit("input")]
            );
            rt::sys::env::Test::set("APP_TOKEN", "secret");
            assert!(missing_fields(required_env_spec()) == vec![Str::lit("input")]);
            rt::sys::env::Test::set("APP_INPUT", "file.txt");
            let from_env = match_env_bytes(required_env_spec())?;
            assert!(texts(&from_env, ROOT_CMD, "token") == vec![Str::lit("secret")]);
            assert!(texts(&from_env, ROOT_CMD, "input") == vec![Str::lit("file.txt")]);
            let rops: Vec<RawOperand> = raw_operands(&from_env, ROOT_CMD, "input");
            assert!(
                rops.len() == 1 && rops[0].path.eq_bytes(b"file.txt") && !rops[0].after_double_dash
            );
        }
        {
            let _layer_10 = rt::sys::env::Test::provide();

            rt::sys::env::Test::set("APP_TOKEN", "");
            rt::sys::env::Test::set("APP_INPUT", "");
            let empty_env = match_env_bytes(required_env_spec())?;
            assert!(texts(&empty_env, ROOT_CMD, "token") == vec![Str::new()]);
            let empty_ops: Vec<RawOperand> = raw_operands(&empty_env, ROOT_CMD, "input");
            assert!(empty_ops.len() == 1 && empty_ops[0].path.eq_bytes(b""));
        }
        {
            let _layer_11 = rt::sys::env::Test::provide();

            rt::sys::env::Test::set("APP_TOKEN", "from-env");
            rt::sys::env::Test::set("APP_INPUT", "env-in");
            rt::sys::env::Test::push_arg("--token");
            rt::sys::env::Test::push_arg("from-cli");
            rt::sys::env::Test::push_arg("cli-in");
            let from_cli = match_env_bytes(required_env_spec())?;
            assert!(texts(&from_cli, ROOT_CMD, "token") == vec![Str::lit("from-cli")]);
            assert!(texts(&from_cli, ROOT_CMD, "input") == vec![Str::lit("cli-in")]);
            rt::sys::env::Test::clear_args();
            rt::sys::env::Test::push_arg("--token");
            rt::sys::env::Test::push_arg("from-cli");
            rt::sys::env::Test::push_arg("--no-token");
            let reset_env = match_env_bytes(required_env_spec())?;
            assert!(texts(&reset_env, ROOT_CMD, "token") == vec![Str::lit("from-env")]);
            assert!(texts(&reset_env, ROOT_CMD, "input") == vec![Str::lit("env-in")]);
            rt::sys::env::Test::unset("APP_TOKEN");
            assert!(missing_fields(required_env_spec()) == vec![Str::lit("token")]);
        }
        // Required 2-token option (both via cli.arg and bypassing it) ignores single-string env and default.
        {
            let _layer_12 = rt::sys::env::Test::provide();

            rt::sys::env::Test::set("APP_PAIR", "ep");
            let mut built = root(Str::lit("reqpair"), Str::new());
            let _ = arg(
                &mut built,
                ROOT_CMD,
                Str::lit("pair"),
                Kind::One,
                Attrs {
                    role: ArgRole::Option {
                        long: Str::lit("pair"),
                        arity: 2,
                        short: Str::new(),
                        aliases: Vec::new(),
                        last_wins: false,
                        value_name: Str::new(),
                        default: None,
                    },
                    opts: ArgOptions {
                        env: Str::lit("APP_PAIR"),
                        default_missing: Str::new(),
                        delimiter: Str::new(),
                        negate: Vec::new(),
                        expand: Vec::new(),
                        allow_hyphen_values: false,
                        allow_non_letter_hyphens: false,
                        trailing_var_arg: false,
                        prescan: false,
                        early_exit: false,
                        require: Vec::new(),
                        conflicts: Vec::new(),
                        raw_bytes: false,
                        raw_pair_value: false,
                    },
                    help: Str::new(),
                    section: Str::new(),
                    hidden: false,
                    short_help: true,
                    complete: Str::new(),
                    choices: Vec::new(),
                },
            );
            assert_eq!(env_snapshot(&built).len() as u64, 0);
            assert!(missing_fields(built) == vec![Str::lit("pair")]);
            let mut raw_req = root(Str::lit("rawreq"), Str::new());
            raw_req.args.push(Arg {
                cmd: 0,
                field: Str::lit("pair"),
                kind: Kind::One,
                help: Str::new(),
                default: None,
                form: ArgForm::Option {
                    short: None,
                    long: Str::lit("pair"),
                    last_wins: false,
                    arity: 2,
                    aliases: Vec::new(),
                },
                opts: ArgOptions {
                    env: Str::lit("APP_PAIR"),
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                value_name: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            });
            assert_eq!(env_snapshot(&raw_req).len() as u64, 0);
            assert!(missing_fields(raw_req) == vec![Str::lit("pair")]);
            let mut raw_req_def = root(Str::lit("rawreqdef"), Str::new());
            raw_req_def.args.push(Arg {
                cmd: 0,
                field: Str::lit("pair"),
                kind: Kind::One,
                help: Str::new(),
                default: Some(Str::lit("d")),
                form: ArgForm::Option {
                    short: None,
                    long: Str::lit("pair"),
                    last_wins: false,
                    arity: 2,
                    aliases: Vec::new(),
                },
                opts: ArgOptions {
                    env: Str::lit("APP_PAIR"),
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                value_name: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            });
            assert!(missing_fields(raw_req_def) == vec![Str::lit("pair")]);
            let mut raw_opt = root(Str::lit("rawopt"), Str::new());
            raw_opt.args.push(Arg {
                cmd: 0,
                field: Str::lit("pair"),
                kind: Kind::Maybe,
                help: Str::new(),
                default: Some(Str::lit("d")),
                form: ArgForm::Option {
                    short: None,
                    long: Str::lit("pair"),
                    last_wins: false,
                    arity: 2,
                    aliases: Vec::new(),
                },
                opts: ArgOptions {
                    negate: vec![Str::lit("--no-pair")],
                    env: Str::lit("APP_PAIR"),
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                value_name: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            });
            let env_vals: Vec<EnvVal> = vec![EnvVal {
                name: Str::lit("APP_PAIR"),
                value: Str::lit("ep"),
            }];
            let absent = inject_env(
                matches(raw_opt.clone(), &Vec::new())?,
                rt::clone_vec(&env_vals),
            );
            assert!(texts(&absent, ROOT_CMD, "pair").is_empty());
            assert_eq!(os_paths(&absent, ROOT_CMD, "pair").len() as u64, 0);
            assert!(groups(&absent, ROOT_CMD, "pair").is_empty());
            assert!(matches!(group(&absent, ROOT_CMD, "pair"), None));
            assert!(pairs(&absent, ROOT_CMD, "pair").is_empty());
            assert!(os_path_pairs(&absent, ROOT_CMD, "pair").is_empty());
            let reset = inject_env(
                matches(
                    raw_opt,
                    &vec![
                        Str::lit("--pair"),
                        Str::lit("k"),
                        Str::lit("v"),
                        Str::lit("--no-pair"),
                    ],
                )?,
                env_vals,
            );
            assert!(texts(&reset, ROOT_CMD, "pair").is_empty());
            assert!(groups(&reset, ROOT_CMD, "pair").is_empty());
            assert!(pairs(&reset, ROOT_CMD, "pair").is_empty());
            Ok(())
        }
    });
}

pub(crate) fn exact_alias_spec() -> Spec {
    let mut s = root(Str::lit("tool"), Str::new());
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("interactive"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                short: Str::lit("i"),
                aliases: vec![Str::lit("+i")],
                long: Str::new(),
                negatable: false,
                default: None,
            },
            help: Str::lit("Interactive."),
            opts: ArgOptions {
                prescan: true,
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("safe"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                aliases: vec![Str::lit("-safe")],
                negatable: true,
                short: Str::new(),
                long: Str::new(),
                default: None,
            },
            help: Str::lit("Safe mode."),
            opts: ArgOptions {
                prescan: true,
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let _ = {
        let a = Attrs {
            role: ArgRole::Flag {
                short: Str::lit("s"),
                long: Str::new(),
                aliases: Vec::new(),
                negatable: false,
                default: None,
            },
            help: Str::lit("Silent."),
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        };
        arg(&mut s, ROOT_CMD, Str::lit("silent"), Kind::Flag, a)
    };
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("mode"),
        Kind::Maybe,
        Attrs {
            role: ArgRole::Option {
                aliases: vec![Str::lit("-mode")],
                short: Str::new(),
                long: Str::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            help: Str::lit("Run mode."),
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("config"),
        Kind::Maybe,
        Attrs {
            role: ArgRole::Option {
                aliases: vec![Str::lit("-cfg")],
                short: Str::new(),
                long: Str::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            help: Str::lit("Config path."),
            opts: ArgOptions {
                prescan: true,
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("verbose"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                short: Str::lit("v"),
                long: Str::new(),
                aliases: Vec::new(),
                negatable: false,
                default: None,
            },
            help: Str::lit("Verbose."),
            opts: ArgOptions {
                prescan: true,
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let _ = {
        let a = Attrs {
            role: ArgRole::Flag {
                aliases: vec![Str::lit("+s")],
                short: Str::new(),
                long: Str::new(),
                negatable: false,
                default: None,
            },
            help: Str::lit("Strict."),
            opts: ArgOptions {
                prescan: true,
                expand: vec![Str::lit("-v")],
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        };
        arg(&mut s, ROOT_CMD, Str::lit("strict"), Kind::Flag, a)
    };
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("files"),
        Kind::Many,
        Attrs {
            role: ArgRole::Positional {
                value_name: Str::new(),
                default: None,
            },
            help: Str::new(),
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    s
}

#[test]
fn exact_token_aliases_i_and_safe_round_trip_from_complete_words_through_prescan_and_matchers() {
    rt::testing::check(|| {
        let spec: Spec = exact_alias_spec();
        let words: Vec<Str> = complete_words(&spec, ROOT_CMD);
        let plus_i: Str = 'find_13: {
            for w in words.iter() {
                if w == "+i" {
                    break 'find_13 rt::owned(&w);
                }
            }
            Str::new()
        };
        let dash_safe: Str = 'find_15: {
            for w in words.iter() {
                if w == "-safe" {
                    break 'find_15 rt::owned(&w);
                }
            }
            Str::new()
        };
        let dash_mode: Str = 'find_17: {
            for w in words.iter() {
                if w == "-mode" {
                    break 'find_17 rt::owned(&w);
                }
            }
            Str::new()
        };
        assert!(plus_i == "+i" && dash_safe == "-safe" && dash_mode == "-mode");
        assert!(
            !words.iter().any(|item__| item__ == "--+i")
                && !words.iter().any(|item__| item__ == "---safe")
                && !words.iter().any(|item__| item__ == "---mode")
        );
        assert_eq!(next_words(&spec, &plus_i), 0);
        assert_eq!(next_words(&spec, &dash_safe), 0);
        assert_eq!(next_words(&spec, &dash_mode), 1);
        assert_eq!(next_value_words_bytes(&spec, b"-mode"), 1);
        let page: Str = help(&spec, ROOT_CMD, HelpLevel::Long);
        assert!(page.contains("--interactive, +i"));
        assert!(page.contains("--[no-]safe, -safe"));
        assert!(page.contains("--mode, -mode"));
        assert!(
            !page.contains("--+i") && !page.contains("---safe") && !page.contains("--[no-]-safe")
        );
        let argv: Vec<Str> = vec![
            plus_i.clone(),
            dash_safe.clone(),
            dash_mode.clone(),
            Str::lit("+i"),
            Str::lit("--"),
            plus_i.clone(),
            dash_safe.clone(),
        ];
        let scanned: Vec<Hit> = prescan(&spec, &argv);
        assert_eq!(scanned.len() as u64, 2);
        assert!(
            spec.field(scanned[0].arg) == "interactive"
                && scanned[0].shown == "+i"
                && matches!(scanned[0].text, None)
        );
        assert!(
            spec.field(scanned[1].arg) == "safe"
                && scanned[1].shown == "-safe"
                && matches!(scanned[1].text, None)
        );
        let cfg_hits: Vec<Hit> = prescan(
            &spec,
            &[
                Str::lit("-cfg"),
                Str::lit("app.toml"),
                Str::lit("+i"),
                Str::lit("--"),
                Str::lit("-cfg"),
                Str::lit("later.toml"),
            ],
        );
        assert_eq!(cfg_hits.len() as u64, 2);
        assert!(spec.field(cfg_hits[0].arg) == "config" && cfg_hits[0].shown == "-cfg");
        assert!(matches!(&cfg_hits[0].text, Some(cv) if cv == "app.toml"));
        assert!(spec.field(cfg_hits[1].arg) == "interactive" && cfg_hits[1].shown == "+i");
        let exp_hits: Vec<Hit> = prescan(&spec, &[Str::lit("+s"), Str::lit("--"), Str::lit("+i")]);
        assert_eq!(exp_hits.len() as u64, 2);
        assert!(spec.field(exp_hits[0].arg) == "strict" && exp_hits[0].shown == "+s");
        assert!(spec.field(exp_hits[1].arg) == "verbose" && exp_hits[1].shown == "-v");
        let mr = matches_ref(spec.clone(), &argv)?;
        assert_eq!(count_hits(&mr, ROOT_CMD, "interactive"), 1);
        assert_eq!(count_hits(&mr, ROOT_CMD, "safe"), 1);
        assert_eq!(count_hits(&mr, ROOT_CMD, "silent"), 0);
        assert!(texts(&mr, ROOT_CMD, "mode") == vec![Str::lit("+i")]);
        let ops_r: Vec<RawOperand> = raw_operands(&mr, ROOT_CMD, "files");
        assert_eq!(ops_r.len() as u64, 2);
        assert!(ops_r[0].path.eq_bytes(b"+i") && ops_r[0].after_double_dash);
        assert!(ops_r[1].path.eq_bytes(b"-safe") && ops_r[1].after_double_dash);
        let mut raw_argv: Vec<Bytes> = Vec::with_capacity(argv.len());
        for tok in argv.iter() {
            let raw = tok.as_bytes();
            raw_argv.push(mk_bytes(raw));
        }
        let mb = matches_bytes(spec.clone(), &raw_argv)?;
        assert_eq!(count_hits(&mb, ROOT_CMD, "interactive"), 1);
        assert_eq!(count_hits(&mb, ROOT_CMD, "safe"), 1);
        assert_eq!(count_hits(&mb, ROOT_CMD, "silent"), 0);
        assert!(texts(&mb, ROOT_CMD, "mode") == vec![Str::lit("+i")]);
        assert!(hit_arg_nos(&mb, ROOT_CMD, "interactive") == vec![1]);
        assert!(hit_arg_nos(&mb, ROOT_CMD, "safe") == vec![2]);
        let ops_b: Vec<RawOperand> = raw_operands(&mb, ROOT_CMD, "files");
        assert_eq!(ops_b.len() as u64, 2);
        assert!(ops_b[0].path.eq_bytes(b"+i") && ops_b[0].after_double_dash);
        assert!(ops_b[1].path.eq_bytes(b"-safe") && ops_b[1].after_double_dash);
        let ms = matches_ref(spec.clone(), &[Str::lit("-s")])?;
        assert!(count_hits(&ms, ROOT_CMD, "silent") == 1 && count_hits(&ms, ROOT_CMD, "safe") == 0);
        let mneg = matches_ref(spec.clone(), &[Str::lit("-safe"), Str::lit("--no-safe")])?;
        assert!(texts(&mneg, ROOT_CMD, "safe") == vec![Str::lit("true"), Str::lit("false")]);
        let mexp = matches_ref(spec.clone(), &[Str::lit("+s")])?;
        assert!(
            count_hits(&mexp, ROOT_CMD, "strict") == 1
                && count_hits(&mexp, ROOT_CMD, "verbose") == 1
        );
        let rejected: Vec<Str> = vec![
            Str::lit("--+i"),
            Str::lit("---safe"),
            Str::lit("--no-+i"),
            Str::lit("--no--safe"),
        ];
        for bad in rejected.iter() {
            let one: Vec<Str> = vec![rt::owned(&bad)];
            let status: u8 = match 'try_21: {
                let _ = match matches_ref(spec.clone(), &one) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Usage { code, .. }) => code,
            };
            assert_eq!(status, 2);
        }
        let bad_dash: Vec<Bytes> = vec![mk_bytes(b"-safe\xff")];
        let bad_dash_code: u8 = match 'try_22: {
            let _ = match matches_bytes(spec.clone(), &bad_dash) {
                Ok(v) => v,
                Err(e) => break 'try_22 Err(e),
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(Usage { code, .. }) => code,
        };
        assert_eq!(bad_dash_code, 2);
        let bad_plus: Vec<Bytes> = vec![mk_bytes(b"+i\xff")];
        let bad_plus_code: u8 = match 'try_23: {
            let _ = match matches_bytes(spec.clone(), &bad_plus) {
                Ok(v) => v,
                Err(e) => break 'try_23 Err(e),
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(Usage { code, .. }) => code,
        };
        assert_eq!(bad_plus_code, 2);
        let mut sub_spec = spec.clone();
        let run: CmdId = sub(&mut sub_spec, ROOT_CMD, Str::lit("run"), Str::lit("Runs."));
        let _ = arg(
            &mut sub_spec,
            run,
            Str::lit("target"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let msub = matches_ref(
            sub_spec,
            &[
                Str::lit("run"),
                Str::lit("+i"),
                Str::lit("-safe"),
                Str::lit("--"),
                Str::lit("+i"),
            ],
        )?;
        assert!(chosen(&msub, ROOT_CMD) == run);
        assert!(
            count_hits(&msub, ROOT_CMD, "interactive") == 1
                && count_hits(&msub, ROOT_CMD, "safe") == 1
        );
        let t_ops: Vec<RawOperand> = raw_operands(&msub, run, "target");
        assert!(t_ops.len() == 1 && t_ops[0].path.eq_bytes(b"+i") && t_ops[0].after_double_dash);
        Ok(())
    });
}

#[test]
fn hand_built_sentinel_aliases_cannot_hijack_or() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("tool"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("bad"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("--"), Str::lit("-"), Str::lit("+")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("items"),
            Kind::Many,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let m = matches_ref(
            s.clone(),
            &[Str::lit("-"), Str::lit("+"), Str::lit("--"), Str::lit("--")],
        )?;
        assert_eq!(count_hits(&m, ROOT_CMD, "bad"), 0);
        let ops: Vec<RawOperand> = raw_operands(&m, ROOT_CMD, "items");
        assert_eq!(ops.len() as u64, 3);
        assert!(ops[0].is_stdin() && ops[1].path.eq_bytes(b"+") && !ops[1].after_double_dash);
        assert!(ops[2].path.eq_bytes(b"--") && ops[2].after_double_dash);
        let status: u8 = match 'try_24: {
            let _ = match matches_ref(s, &[Str::lit("---")]) {
                Ok(v) => v,
                Err(e) => break 'try_24 Err(e),
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(Usage { code, .. }) => code,
        };
        assert_eq!(status, 2);
        Ok(())
    });
}

#[test]
fn exact_token_aliases_resolve_in_command_precedence_order_across_parent_child_commands() {
    rt::testing::check(|| {
        // Root exact alias `--mode` (flag) must not steal `run --mode fast` from child's `mode` option.
        let mut s = root(Str::lit("tool"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("legacy_mode"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("--mode")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                opts: ArgOptions {
                    prescan: true,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let run: CmdId = sub(&mut s, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        let _ = arg(
            &mut s,
            run,
            Str::lit("mode"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                opts: ArgOptions {
                    prescan: true,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            run,
            Str::lit("items"),
            Kind::Many,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let child_r = matches_ref(
            s.clone(),
            &[Str::lit("run"), Str::lit("--mode"), Str::lit("fast")],
        )?;
        assert_eq!(count_hits(&child_r, ROOT_CMD, "legacy_mode"), 0);
        assert!(texts(&child_r, run, "mode") == vec![Str::lit("fast")]);
        assert_eq!(raw_operands(&child_r, run, "items").len() as u64, 0);
        let raw_argv: Vec<Bytes> = vec![mk_bytes(b"run"), mk_bytes(b"--mode"), mk_bytes(b"fast")];
        let child_b = matches_bytes(s.clone(), &raw_argv)?;
        assert_eq!(count_hits(&child_b, ROOT_CMD, "legacy_mode"), 0);
        assert!(texts(&child_b, run, "mode") == vec![Str::lit("fast")]);
        assert_eq!(raw_operands(&child_b, run, "items").len() as u64, 0);
        let ps: Vec<Hit> = prescan(&s, &[Str::lit("run"), Str::lit("--mode"), Str::lit("fast")]);
        assert!(ps.len() == 1 && s.find_arg(run, "mode") == Some(ps[0].arg));
        assert!(matches!(&ps[0].text, Some(pv) if pv == "fast"));
        // Before entering `run`, root's exact alias still wins.
        let before = matches_ref(s, &[Str::lit("--mode"), Str::lit("run"), Str::lit("pos")])?;
        assert_eq!(count_hits(&before, ROOT_CMD, "legacy_mode"), 1);
        assert_eq!(texts(&before, run, "mode").len() as u64, 0);
        let b_ops: Vec<RawOperand> = raw_operands(&before, run, "items");
        assert!(b_ops.len() == 1 && b_ops[0].path.eq_bytes(b"pos"));
        // Reverse: child's exact alias `--mode` (flag) beats root's ordinary `mode` option.
        let mut rev = root(Str::lit("tool"), Str::new());
        let _ = arg(
            &mut rev,
            ROOT_CMD,
            Str::lit("mode"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let r_run: CmdId = sub(&mut rev, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        let _ = arg(
            &mut rev,
            r_run,
            Str::lit("fast_flag"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("--mode")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut rev,
            r_run,
            Str::lit("items"),
            Kind::Many,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let mrev = matches_ref(rev, &[Str::lit("run"), Str::lit("--mode"), Str::lit("pos")])?;
        assert_eq!(count_hits(&mrev, r_run, "fast_flag"), 1);
        assert_eq!(texts(&mrev, ROOT_CMD, "mode").len() as u64, 0);
        let r_ops: Vec<RawOperand> = raw_operands(&mrev, r_run, "items");
        assert!(r_ops.len() == 1 && r_ops[0].path.eq_bytes(b"pos"));
        // Child short option, generated `--no-*`, and explicit `negate:` beat root exact aliases.
        let mut sn = root(Str::lit("tool"), Str::new());
        let _ = arg(
            &mut sn,
            ROOT_CMD,
            Str::lit("rm"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("-m")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut sn,
            ROOT_CMD,
            Str::lit("rn"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("-N")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut sn,
            ROOT_CMD,
            Str::lit("rc"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("--no-color")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut sn,
            ROOT_CMD,
            Str::lit("rq"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("--quiet")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let srun: CmdId = sub(&mut sn, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        let _ = arg(
            &mut sn,
            srun,
            Str::lit("mode"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("m"),
                    long: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut sn,
            srun,
            Str::lit("num"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("n"),
                    long: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                opts: ArgOptions {
                    negate: vec![Str::lit("-N")],
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut sn,
            srun,
            Str::lit("color"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    negatable: true,
                    short: Str::new(),
                    long: Str::new(),
                    aliases: Vec::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut sn,
            srun,
            Str::lit("loud"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                opts: ArgOptions {
                    negate: vec![Str::lit("--quiet")],
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let msn = matches_ref(
            sn,
            &[
                Str::lit("run"),
                Str::lit("-m"),
                Str::lit("fast"),
                Str::lit("-n"),
                Str::lit("-N"),
                Str::lit("--color"),
                Str::lit("--no-color"),
                Str::lit("--loud"),
                Str::lit("--quiet"),
            ],
        )?;
        assert!(count_hits(&msn, ROOT_CMD, "rm") == 0 && count_hits(&msn, ROOT_CMD, "rn") == 0);
        assert!(count_hits(&msn, ROOT_CMD, "rc") == 0 && count_hits(&msn, ROOT_CMD, "rq") == 0);
        assert!(texts(&msn, srun, "mode") == vec![Str::lit("fast")]);
        assert_eq!(&*last(&texts(&msn, srun, "num")), "false");
        assert_eq!(&*last(&texts(&msn, srun, "color")), "false");
        assert_eq!(&*last(&texts(&msn, srun, "loud")), "false");
        // Multi-char exact alias `-safe` stays intact if child only defines flag `-s`,
        // while a child `-s <VAL>` option claims `-safe` as inline value `afe`.
        let mut sc_flag = root(Str::lit("tool"), Str::new());
        let _ = arg(
            &mut sc_flag,
            ROOT_CMD,
            Str::lit("safe"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("-safe")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let rf: CmdId = sub(&mut sc_flag, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        let _ = arg(
            &mut sc_flag,
            rf,
            Str::lit("silent"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("s"),
                    long: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let mrf = matches_ref(sc_flag, &[Str::lit("run"), Str::lit("-safe")])?;
        assert!(count_hits(&mrf, ROOT_CMD, "safe") == 1 && count_hits(&mrf, rf, "silent") == 0);
        let mut sc_opt = root(Str::lit("tool"), Str::new());
        let _ = arg(
            &mut sc_opt,
            ROOT_CMD,
            Str::lit("safe"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("-safe")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let ro: CmdId = sub(&mut sc_opt, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        let _ = arg(
            &mut sc_opt,
            ro,
            Str::lit("scope"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("s"),
                    long: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let mro = matches_ref(sc_opt, &[Str::lit("run"), Str::lit("-safe")])?;
        assert!(
            count_hits(&mro, ROOT_CMD, "safe") == 0
                && texts(&mro, ro, "scope") == vec![Str::lit("afe")]
        );
        Ok(())
    });
}

#[test]
fn exact_token_aliases_resolve_in_command_precedence_order_across_default_action_chains() {
    rt::testing::check(|| {
        // Root ordinary `mode` option beats default action's exact alias `--mode` (flag).
        let mut d1 = root(Str::lit("tool"), Str::new());
        let _ = arg(
            &mut d1,
            ROOT_CMD,
            Str::lit("mode"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let def1: CmdId = default_sub(&mut d1, ROOT_CMD, Str::lit("Default."));
        let _ = arg(
            &mut d1,
            def1,
            Str::lit("alt"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("--mode")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut d1,
            def1,
            Str::lit("items"),
            Kind::Many,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        assert_eq!(next_words(&d1, "--mode"), 1);
        let md1 = matches_ref(d1, &[Str::lit("--mode"), Str::lit("fast")])?;
        assert!(texts(&md1, ROOT_CMD, "mode") == vec![Str::lit("fast")]);
        assert_eq!(count_hits(&md1, def1, "alt"), 0);
        assert_eq!(raw_operands(&md1, def1, "items").len() as u64, 0);
        // Reverse: root exact alias `--mode` (flag) beats default action's ordinary `mode` option.
        let mut d2 = root(Str::lit("tool"), Str::new());
        let _ = arg(
            &mut d2,
            ROOT_CMD,
            Str::lit("alt"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("--mode")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let def2: CmdId = default_sub(&mut d2, ROOT_CMD, Str::lit("Default."));
        let _ = arg(
            &mut d2,
            def2,
            Str::lit("mode"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut d2,
            def2,
            Str::lit("items"),
            Kind::Many,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        assert_eq!(next_words(&d2, "--mode"), 0);
        let md2 = matches_ref(d2, &[Str::lit("--mode"), Str::lit("fast")])?;
        assert_eq!(count_hits(&md2, ROOT_CMD, "alt"), 1);
        assert_eq!(texts(&md2, def2, "mode").len() as u64, 0);
        let d2_ops: Vec<RawOperand> = raw_operands(&md2, def2, "items");
        assert!(d2_ops.len() == 1 && d2_ops[0].path.eq_bytes(b"fast"));
        // Chained default actions: outer default `mid` ordinary option beats inner `leaf` exact alias.
        let mut d3 = root(Str::lit("tool"), Str::new());
        let mid: CmdId = default_sub(&mut d3, ROOT_CMD, Str::lit("Mid."));
        let _ = arg(
            &mut d3,
            mid,
            Str::lit("mode"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let leaf: CmdId = default_sub(&mut d3, mid, Str::lit("Leaf."));
        let _ = arg(
            &mut d3,
            leaf,
            Str::lit("alt"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("--mode")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let md3 = matches_ref(d3, &[Str::lit("--mode"), Str::lit("fast")])?;
        assert!(
            texts(&md3, mid, "mode") == vec![Str::lit("fast")]
                && count_hits(&md3, leaf, "alt") == 0
        );
        // Entered path precedes unentered default child: root beats `run`'s default child either way.
        let mut d4 = root(Str::lit("tool"), Str::new());
        let _ = arg(
            &mut d4,
            ROOT_CMD,
            Str::lit("alt"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("--mode")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let r4: CmdId = sub(&mut d4, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        let rd4: CmdId = default_sub(&mut d4, r4, Str::lit("Run default."));
        let _ = arg(
            &mut d4,
            rd4,
            Str::lit("mode"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let md4 = matches_ref(d4, &[Str::lit("run"), Str::lit("--mode")])?;
        assert!(count_hits(&md4, ROOT_CMD, "alt") == 1 && texts(&md4, rd4, "mode").is_empty());
        let mut d5 = root(Str::lit("tool"), Str::new());
        let _ = arg(
            &mut d5,
            ROOT_CMD,
            Str::lit("mode"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::new(),
                    long: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let r5: CmdId = sub(&mut d5, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        let rd5: CmdId = default_sub(&mut d5, r5, Str::lit("Run default."));
        let _ = arg(
            &mut d5,
            rd5,
            Str::lit("alt"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("--mode")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let md5 = matches_ref(d5, &[Str::lit("run"), Str::lit("--mode"), Str::lit("fast")])?;
        assert!(
            texts(&md5, ROOT_CMD, "mode") == vec![Str::lit("fast")]
                && count_hits(&md5, rd5, "alt") == 0
        );
        Ok(())
    });
}

#[test]
fn explicit_named_subcommands_beat_lower_priority_exact_aliases_without_breaking_non_colliding_defaults()
 {
    rt::testing::check(|| {
        // Named subcommand alias `+i` beats default action's exact-token option alias `+i` across
        // next_value_words_bytes, prescan, matches, and matches_bytes.
        let mut s = root(Str::lit("tool"), Str::new());
        let def: CmdId = default_sub(&mut s, ROOT_CMD, Str::lit("Default."));
        let _ = arg(
            &mut s,
            def,
            Str::lit("interactive"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    aliases: vec![Str::lit("+i")],
                    short: Str::new(),
                    long: Str::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                opts: ArgOptions {
                    prescan: true,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            def,
            Str::lit("item"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let ins: CmdId = sub_aliased(
            &mut s,
            ROOT_CMD,
            Str::lit("insert"),
            vec![Str::lit("+i")],
            Str::lit("Insert."),
        );
        let _ = arg(
            &mut s,
            ins,
            Str::lit("arg"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        assert_eq!(next_words(&s, "+i"), 0);
        assert_eq!(next_value_words_bytes(&s, b"+i"), 0);
        assert_eq!(
            prescan(&s, &[Str::lit("+i"), Str::lit("val")]).len() as u64,
            0
        );
        let mr = matches_ref(s.clone(), &[Str::lit("+i"), Str::lit("val")])?;
        assert!(chosen(&mr, ROOT_CMD) == ins);
        assert_eq!(texts(&mr, def, "interactive").len() as u64, 0);
        let mr_ops: Vec<RawOperand> = raw_operands(&mr, ins, "arg");
        assert!(
            mr_ops.len() == 1 && mr_ops[0].path.eq_bytes(b"val") && !mr_ops[0].after_double_dash
        );
        let raw: Vec<Bytes> = vec![mk_bytes(b"+i"), mk_bytes(b"val")];
        let mb = matches_bytes(s.clone(), &raw)?;
        assert!(chosen(&mb, ROOT_CMD) == ins);
        assert_eq!(texts(&mb, def, "interactive").len() as u64, 0);
        let mb_ops: Vec<RawOperand> = raw_operands(&mb, ins, "arg");
        assert!(
            mb_ops.len() == 1 && mb_ops[0].path.eq_bytes(b"val") && !mb_ops[0].after_double_dash
        );
        // Primary `--interactive` still targets the default action, and `+i` works once a positional
        // commits the parse to `def`; past `--`, `+i` is a literal operand.
        let ml = matches_ref(s.clone(), &[Str::lit("--interactive"), Str::lit("on")])?;
        assert!(
            chosen(&ml, ROOT_CMD) == def && texts(&ml, def, "interactive") == vec![Str::lit("on")]
        );
        let mp = matches_ref(
            s.clone(),
            &[Str::lit("note"), Str::lit("+i"), Str::lit("on")],
        )?;
        assert!(
            chosen(&mp, ROOT_CMD) == def && texts(&mp, def, "interactive") == vec![Str::lit("on")]
        );
        let mp_ops: Vec<RawOperand> = raw_operands(&mp, def, "item");
        assert!(mp_ops.len() == 1 && mp_ops[0].path.eq_bytes(b"note"));
        let mdd = matches_ref(s, &[Str::lit("--"), Str::lit("+i")])?;
        assert!(chosen(&mdd, ROOT_CMD) == def && texts(&mdd, def, "interactive").is_empty());
        let mdd_ops: Vec<RawOperand> = raw_operands(&mdd, def, "item");
        assert!(
            mdd_ops.len() == 1 && mdd_ops[0].path.eq_bytes(b"+i") && mdd_ops[0].after_double_dash
        );
        // Primary subcommand name `+i` (hand-built) also beats default action's `+i` flag.
        let mut named = root(Str::lit("tool"), Str::new());
        let n_def: CmdId = default_sub(&mut named, ROOT_CMD, Str::lit("Default."));
        let _ = arg(
            &mut named,
            n_def,
            Str::lit("interactive"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("+i")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let plus: CmdId = sub(&mut named, ROOT_CMD, Str::lit("+i"), Str::lit("Plus."));
        let mn = matches_ref(named, &[Str::lit("+i")])?;
        assert!(chosen(&mn, ROOT_CMD) == plus && count_hits(&mn, n_def, "interactive") == 0);
        // Chained default actions: root's named child `+i` beats an inner `leaf` default's `+i` flag.
        let mut ch = root(Str::lit("tool"), Str::new());
        let mid: CmdId = default_sub(&mut ch, ROOT_CMD, Str::lit("Mid."));
        let leaf: CmdId = default_sub(&mut ch, mid, Str::lit("Leaf."));
        let _ = arg(
            &mut ch,
            leaf,
            Str::lit("interactive"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("+i")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let ch_ins: CmdId = sub_aliased(
            &mut ch,
            ROOT_CMD,
            Str::lit("insert"),
            vec![Str::lit("+i")],
            Str::lit("Insert."),
        );
        let mch = matches_ref(ch, &[Str::lit("+i")])?;
        assert!(chosen(&mch, ROOT_CMD) == ch_ins && count_hits(&mch, leaf, "interactive") == 0);
        // Parent exact alias `+i` on root yields to `run`'s own named child `+i` once inside `run`,
        // while still applying at root and inside `run`'s child.
        let mut par = root(Str::lit("tool"), Str::new());
        let _ = arg(
            &mut par,
            ROOT_CMD,
            Str::lit("interactive"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("+i")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let run: CmdId = sub(&mut par, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        let run_ins: CmdId = sub_aliased(
            &mut par,
            run,
            Str::lit("insert"),
            vec![Str::lit("+i")],
            Str::lit("Insert."),
        );
        let mp1 = matches_ref(par.clone(), &[Str::lit("run"), Str::lit("+i")])?;
        assert!(
            chosen(&mp1, ROOT_CMD) == run
                && chosen(&mp1, run) == run_ins
                && count_hits(&mp1, ROOT_CMD, "interactive") == 0
        );
        let mp2 = matches_ref(
            par.clone(),
            &[Str::lit("+i"), Str::lit("run"), Str::lit("insert")],
        )?;
        assert!(
            chosen(&mp2, ROOT_CMD) == run
                && chosen(&mp2, run) == run_ins
                && count_hits(&mp2, ROOT_CMD, "interactive") == 1
        );
        let mp3 = matches_ref(par, &[Str::lit("run"), Str::lit("+i"), Str::lit("+i")])?;
        assert!(
            chosen(&mp3, ROOT_CMD) == run
                && chosen(&mp3, run) == run_ins
                && count_hits(&mp3, ROOT_CMD, "interactive") == 1
        );
        // Root's sibling child `+i` must not shadow `run`'s default-action `+i` flag inside `run`.
        let mut sib = root(Str::lit("tool"), Str::new());
        let _ = sub_aliased(
            &mut sib,
            ROOT_CMD,
            Str::lit("insert"),
            vec![Str::lit("+i")],
            Str::lit("Insert."),
        );
        let srun: CmdId = sub(&mut sib, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        let _ = sub(&mut sib, srun, Str::lit("other"), Str::lit("Other."));
        let srun_def: CmdId = default_sub(&mut sib, srun, Str::lit("Run default."));
        let _ = arg(
            &mut sib,
            srun_def,
            Str::lit("interactive"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("+i")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let msib = matches_ref(sib, &[Str::lit("run"), Str::lit("+i")])?;
        assert!(chosen(&msib, ROOT_CMD) == srun && chosen(&msib, srun) == srun_def);
        assert_eq!(count_hits(&msib, srun_def, "interactive"), 1);
        // Non-colliding `+i` flag on a default action still matches; `-i` stays in the short shape
        // (unreachable as a subcommand alias).
        let mut nc = root(Str::lit("tool"), Str::new());
        let nc_def: CmdId = default_sub(&mut nc, ROOT_CMD, Str::lit("Default."));
        let _ = arg(
            &mut nc,
            nc_def,
            Str::lit("interactive"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("+i"), Str::lit("-i")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                opts: ArgOptions {
                    prescan: true,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = sub(&mut nc, ROOT_CMD, Str::lit("other"), Str::lit("Other."));
        let _ = sub_aliased(
            &mut nc,
            ROOT_CMD,
            Str::lit("dash"),
            vec![Str::lit("-i")],
            Str::lit("Dash."),
        );
        assert_eq!(prescan(&nc, &[Str::lit("+i")]).len() as u64, 1);
        let mnc = matches_ref(nc.clone(), &[Str::lit("+i")])?;
        assert!(chosen(&mnc, ROOT_CMD) == nc_def && count_hits(&mnc, nc_def, "interactive") == 1);
        let mnc_dash = matches_ref(nc, &[Str::lit("-i")])?;
        assert!(
            chosen(&mnc_dash, ROOT_CMD) == nc_def
                && count_hits(&mnc_dash, nc_def, "interactive") == 1
        );
        Ok(())
    });
}

#[test]
fn prescan_retains_all_values_of_multi_arity_options_across_words_and_inline_forms() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("tool"), Str::lit("Tool."));
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("pair"),
            Kind::Many,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("p"),
                    long: Str::lit("pair"),
                    arity: 2,
                    aliases: Vec::new(),
                    last_wins: false,
                    value_name: Str::new(),
                    default: None,
                },
                opts: ArgOptions {
                    prescan: true,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("triple"),
            Kind::Many,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("triple"),
                    arity: 3,
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    value_name: Str::new(),
                    default: None,
                },
                opts: ArgOptions {
                    prescan: true,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let h_words: Vec<Hit> = prescan(&s, &[Str::lit("--pair"), Str::lit("a"), Str::lit("b")]);
        assert_eq!(h_words.len() as u64, 1);
        assert!(matches!(&h_words[0].text, Some(t) if t == "a"));
        assert!(h_words[0].extra == vec![Str::lit("b")]);
        let h_inline: Vec<Hit> = prescan(&s, &[Str::lit("--pair=a"), Str::lit("b")]);
        assert_eq!(h_inline.len() as u64, 1);
        assert!(matches!(&h_inline[0].text, Some(t) if t == "a"));
        assert!(h_inline[0].extra == vec![Str::lit("b")]);
        let h_short: Vec<Hit> = prescan(&s, &[Str::lit("-pa"), Str::lit("b")]);
        assert_eq!(h_short.len() as u64, 1);
        assert!(matches!(&h_short[0].text, Some(t) if t == "a"));
        assert!(h_short[0].extra == vec![Str::lit("b")]);
        let h_tri: Vec<Hit> = prescan(
            &s,
            &[
                Str::lit("--triple"),
                Str::lit("a"),
                Str::lit("b"),
                Str::lit("c"),
                Str::lit("--triple=x"),
                Str::lit("y"),
                Str::lit("z"),
            ],
        );
        assert_eq!(h_tri.len() as u64, 2);
        assert!(
            matches!(&h_tri[0].text, Some(t0) if t0 == "a" && h_tri[0].extra == vec![Str::lit("b"), Str::lit("c")])
        );
        assert!(
            matches!(&h_tri[1].text, Some(t1) if t1 == "x" && h_tri[1].extra == vec![Str::lit("y"), Str::lit("z")])
        );
        // Truncated argv keeps whatever words arrived.
        let h_empty: Vec<Hit> = prescan(&s, &[Str::lit("--pair")]);
        assert!(
            h_empty.len() == 1 && matches!(h_empty[0].text, None) && h_empty[0].extra.is_empty()
        );
        let h_one: Vec<Hit> = prescan(&s, &[Str::lit("--pair"), Str::lit("only")]);
        assert!(
            h_one.len() == 1
                && matches!(&h_one[0].text, Some(to) if to == "only" && h_one[0].extra.is_empty())
        );
        let h_part: Vec<Hit> = prescan(&s, &[Str::lit("--triple"), Str::lit("a"), Str::lit("b")]);
        assert!(
            h_part.len() == 1
                && matches!(&h_part[0].text, Some(tp) if tp == "a" && h_part[0].extra == vec![Str::lit("b")])
        );
        Ok(())
    });
}

#[test]
fn early_exit_hit_ignores_negated_or_false_early_exit_flags() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("files"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("list"),
            Kind::Toggle,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("list"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                opts: ArgOptions {
                    early_exit: true,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("path"),
            Kind::One,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        // Active early_exit skips missing <PATH>.
        let _ = matches(s.clone(), &vec![Str::lit("--list")])?;
        // Negated or =false early_exit must still report missing <PATH>.
        let m_false = match 'try_26: {
            let _ = match matches(s.clone(), &vec![Str::lit("--list=false")]) {
                Ok(v) => v,
                Err(e) => break 'try_26 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => message.clone(),
        };
        assert!(m_false.contains("<PATH>"));
        let m_neg = match 'try_28: {
            let _ = match matches(s, &vec![Str::lit("--list"), Str::lit("--no-list")]) {
                Ok(v) => v,
                Err(e) => break 'try_28 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => message,
        };
        assert!(m_neg.contains("<PATH>"));
        Ok(())
    });
}

pub(crate) fn short_help_cluster_spec(version: &str) -> Spec {
    let mut s = with_version(root(Str::lit("tool"), Str::new()), version);
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("verbose"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                short: Str::lit("v"),
                long: Str::lit("verbose"),
                aliases: Vec::new(),
                negatable: false,
                default: None,
            },
            opts: ArgOptions {
                prescan: true,
                negate: vec![Str::lit("-N")],
                default_missing: Str::new(),
                delimiter: Str::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            help: Str::new(),
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("file"),
        Kind::Maybe,
        Attrs {
            role: ArgRole::Option {
                short: Str::lit("f"),
                long: Str::lit("file"),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            help: Str::new(),
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    s
}

pub(crate) fn match_usage(s: &Spec, args: &[Str]) -> Usage {
    match 'try_29: {
        let _ = match matches_ref(s.clone(), args) {
            Ok(v) => v,
            Err(e) => break 'try_29 Err(e),
        };
        Ok(refuse(Str::lit("expected usage outcome")))
    } {
        Ok(v) => v,
        Err(u) => u,
    }
}

pub(crate) fn assert_unknown_short(s: &Spec, args: &[Str], expected_flag: &str) {
    let u: Usage = match_usage(s, args);
    assert_eq!(u.code, 2);
    let UsageKind::Error(ParseError::UnknownFlag { flag, .. }) = &u.kind else {
        assert!(false);
        return;
    };
    assert_eq!(
        AsRef::<str>::as_ref(&flag),
        AsRef::<str>::as_ref(&expected_flag)
    );
}

#[test]
fn short_clusters_containing_h_or_v_reject_unknown_trailing_units_in_the_same_token() {
    rt::testing::check(|| {
        let ver: Spec = short_help_cluster_spec("tool 1.0");
        let unver: Spec = short_help_cluster_spec("");
        // Unknown trailing units after -h or -V fail with UnknownFlag instead of exiting 0.
        assert_unknown_short(&ver, &[Str::lit("-help")], "-e");
        assert_unknown_short(&ver, &[Str::lit("-hx")], "-x");
        assert_unknown_short(&ver, &[Str::lit("-vhx")], "-x");
        assert_unknown_short(&ver, &[Str::lit("-hvx")], "-x");
        assert_unknown_short(&ver, &[Str::lit("-hhx")], "-x");
        assert_unknown_short(&ver, &[Str::lit("-hNx")], "-x");
        assert_unknown_short(&ver, &[Str::lit("-h=foo")], "-=");
        assert_unknown_short(&ver, &[Str::lit("-h\u{00e9}")], "-\u{00e9}");
        assert_unknown_short(&ver, &[Str::lit("-Version")], "-e");
        assert_unknown_short(&ver, &[Str::lit("-Vx")], "-x");
        assert_unknown_short(&ver, &[Str::lit("-vVx")], "-x");
        assert_unknown_short(&ver, &[Str::lit("-Vvx")], "-x");
        assert_unknown_short(&ver, &[Str::lit("-hVx")], "-x");
        // Unversioned specs treat -V as unknown whether leading or after -h.
        assert_unknown_short(&unver, &[Str::lit("-Vx")], "-V");
        assert_unknown_short(&unver, &[Str::lit("-hV")], "-V");
        // When -e is a flag (not a value option), -help continues past -e and rejects -l.
        let mut with_e_flag: Spec = ver.clone();
        let _ = arg(
            &mut with_e_flag,
            ROOT_CMD,
            Str::lit("exact"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("e"),
                    long: Str::lit("exact"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        assert_unknown_short(&with_e_flag, &[Str::lit("-help")], "-l");
        // When -e takes a value, it consumes "lp" as its inline value so -help prints help.
        let mut with_e_opt: Spec = ver.clone();
        let _ = arg(
            &mut with_e_opt,
            ROOT_CMD,
            Str::lit("expr"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("e"),
                    long: Str::lit("expr"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let he_opt: Usage = match_usage(&with_e_opt, &[Str::lit("-help")]);
        assert!(he_opt.code == 0 && matches!(he_opt.kind, UsageKind::Help(HelpLevel::Short)));
        // Valid clusters, value tails, and separate trailing unknown tokens keep exiting 0.
        for &tok in ["-h", "-vh", "-hv", "-hV", "-hh", "-hN", "-hfout", "-hf"].iter() {
            let u: Usage = match_usage(&ver, &[rt::owned(&tok)]);
            assert!(u.code == 0 && matches!(u.kind, UsageKind::Help(HelpLevel::Short)));
        }
        let dup_hv: Usage = match_usage(&ver, &[Str::lit("-v"), Str::lit("-hv")]);
        assert!(dup_hv.code == 0 && matches!(dup_hv.kind, UsageKind::Help(HelpLevel::Short)));
        let mut many_h: Str = Str::lit("-");
        for _ in 0u64..200 {
            many_h.push_str("h");
        }
        let many_h_u: Usage = match_usage(&ver, &[many_h]);
        assert!(many_h_u.code == 0 && matches!(many_h_u.kind, UsageKind::Help(HelpLevel::Short)));
        let sep_h: Usage = match_usage(&ver, &[Str::lit("-h"), Str::lit("-Z")]);
        assert!(sep_h.code == 0 && matches!(sep_h.kind, UsageKind::Help(HelpLevel::Short)));
        let after_long_h: Usage = match_usage(&ver, &[Str::lit("--help"), Str::lit("-hx")]);
        assert!(
            after_long_h.code == 0 && matches!(after_long_h.kind, UsageKind::Help(HelpLevel::Long))
        );
        for &tok in ["-V", "-vV", "-Vv", "-Vh"].iter() {
            let u: Usage = match_usage(&ver, &[rt::owned(&tok)]);
            assert!(
                u.code == 0 && matches!(u.kind, UsageKind::Version) && u.message == "tool 1.0\n"
            );
        }
        let sep_v: Usage = match_usage(&ver, &[Str::lit("-V"), Str::lit("-Z")]);
        assert!(
            sep_v.code == 0
                && matches!(sep_v.kind, UsageKind::Version)
                && sep_v.message == "tool 1.0\n"
        );
        // Inline values attached to -f are unaffected by h/V characters.
        let fh: Matches = matches(ver.clone(), &vec![Str::lit("-fh")])?;
        assert!(texts(&fh, ROOT_CMD, "file") == vec![Str::lit("h")]);
        let fv: Matches = matches(ver.clone(), &vec![Str::lit("-fV")])?;
        assert!(texts(&fv, ROOT_CMD, "file") == vec![Str::lit("V")]);
        // prescan keeps valid -hv hits and skips malformed -hvx clusters.
        let ps_ok: Vec<Hit> = prescan(&ver, &[Str::lit("-hv")]);
        assert!(ps_ok.len() == 1 && ver.find_arg(ROOT_CMD, "verbose") == Some(ps_ok[0].arg));
        assert!(prescan(&ver, &[Str::lit("-hvx")]).is_empty());
        // User-declared short -h remains untouched.
        let mut shadowed: Spec = short_help_cluster_spec("tool 1.0");
        let _ = arg(
            &mut shadowed,
            ROOT_CMD,
            Str::lit("human"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("h"),
                    long: Str::lit("human"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let sh: Matches = matches(shadowed.clone(), &vec![Str::lit("-hv")])?;
        assert!(
            count_hits(&sh, ROOT_CMD, "human") == 1 && count_hits(&sh, ROOT_CMD, "verbose") == 1
        );
        assert_unknown_short(&shadowed, &[Str::lit("-hx")], "-x");
        Ok(())
    });
}

#[test]
fn unknown_flag_error_suggests_the_exact_long_option_on_wrong_dash_count_and_suggest_long_in_skips_exact()
 {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("format"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("format"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("formal"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("formal"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        // suggest_long_in skips exact matches when allow_exact is false, picking the nearest neighbor "--formal".
        assert!(suggest_long_in(&s, ROOT_CMD, "format", false) == Some(Str::lit("--formal")));
        // unknown_flag_error suggests "--format" when the dashes are wrong.
        assert!(
            (match unknown_flag_error(&s, ROOT_CMD, "-format") {
                ParseError::UnknownFlag { suggestion, .. } =>
                    suggestion == Some(Str::lit("--format")),
                _ => false,
            })
        );
        assert!(
            (match unknown_flag_error(&s, ROOT_CMD, "---format") {
                ParseError::UnknownFlag { suggestion, .. } =>
                    suggestion == Some(Str::lit("--format")),
                _ => false,
            })
        );
        Ok(())
    });
}

/// About first line
/// About second line
#[derive(Clone, Debug)]
pub(crate) struct AboutLineProbe {
    pub count: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct Fallback {
    pub verbose: bool,
}

/// A process whose `self_path` returns `path`, or fails `IoError` for `.None`.
pub struct SelfPathProbe {
    path: Option<Str>,
}
impl SelfPathProbe {
    pub fn provide(path: Option<Str>) -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self { path });
        rt::sys::PROCESS.provide(layer)
    }
}
impl rt::sys::Process for SelfPathProbe {
    fn run_status(&self, _cmd: &rt::Command) -> Result<Output, IoError> {
        Ok(Output {
            status: Exit::Code(0),
            stdout: Str::new(),
            stderr: Str::new(),
            timed_out: false,
            elapsed_ms: 0,
        })
    }
    fn self_path(&self) -> Result<Str, IoError> {
        match &self.path {
            Some(p) => Ok(rt::owned(&p)),
            None => Err(rt::sys::io(IoKind::NotFound, "")),
        }
    }
    fn pid(&self) -> u32 {
        1
    }
    fn kill(&self, _pid: u64, _sig: i32) -> Result<(), Errno> {
        Err(Errno { code: libc::ESRCH })
    }
    fn ignore_sigpipe(&self) {}
    fn exit(&self, _code: u8) {}
}

#[test]
fn wrap_text_breaks_cjk_and_emoji_by_display_width_without_splitting_a_cluster() {
    rt::testing::check(|| {
        let cjk: Str = Str::lit("コンパイルはとても速い");
        let wrapped: Str = wrap_text(&cjk, 6);
        let lines: Vec<Str> = rt::text::split(&wrapped, "\n");
        for line in lines.iter() {
            assert!(rt::text::str_width(line) <= 6);
        }
        assert_eq!(&*rt::text::replace(&wrapped, "\n", ""), &*cjk);
        let rockets: Str = Str::lit("🚀🚀🚀🚀");
        let packed: Str = wrap_text(&rockets, 4);
        assert_eq!(&*packed, "🚀🚀\n🚀🚀");
        assert_eq!(&*wrap_text("a b c", 0), "a b c");
        Ok(())
    });
}

#[test]
fn a_word_wider_than_the_column_breaks_at_grapheme_boundaries() {
    rt::testing::check(|| {
        let got: Str = wrap_text("ab 漢字漢字", 4);
        let lines: Vec<Str> = rt::text::split(&got, "\n");
        assert_eq!(lines.len() as u64, 3);
        for line in lines.iter() {
            assert!(rt::text::str_width(line) <= 4);
        }
        Ok(())
    });
}

#[test]
fn an_adjacent_swap_costs_one_edit() {
    rt::testing::check(|| {
        assert_eq!(suggest_distance("depht", "depth", 3).unwrap_or(99), 1);
        assert_eq!(suggest_distance("depth", "depht", 3).unwrap_or(99), 1);
        assert_eq!(suggest_distance("depth", "depth", 3).unwrap_or(99), 0);
        assert_eq!(suggest_distance("", "abc", 3).unwrap_or(99), 3);
        assert_eq!(suggest_distance("abc", "xyz", 2).unwrap_or(99), 99);
        assert_eq!(suggest_distance("verbos", "verbose", 1).unwrap_or(99), 1);
        assert_eq!(suggest_distance("verbos", "verbose", 0).unwrap_or(99), 99);
        Ok(())
    });
}

#[test]
fn suggest_long_in_skips_an_empty_long_spelling_and_its_no_negation() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("app"), Str::new());
        s.args.push(Arg {
            cmd: 0,
            field: Str::lit("quiet"),
            kind: Kind::Flag,
            help: Str::new(),
            default: None,
            form: ArgForm::Flag {
                short: Some(Str::lit("q")),
                long: Str::new(),
                negatable: true,
                aliases: Vec::new(),
                count: false,
            },
            opts: ArgOptions {
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
                require: Vec::new(),
                conflicts: Vec::new(),
                env: Str::new(),
                raw_bytes: false,
                raw_pair_value: false,
            },
            value_name: Str::new(),
            section: Str::new(),
            hidden: false,
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        });
        assert!(matches!(suggest_long_in(&s, ROOT_CMD, "not", false), None));
        assert!(matches!(suggest_long_in(&s, ROOT_CMD, "foo", false), None));
        Ok(())
    });
}

#[test]
fn first_line_keeps_the_first_doc_line_strips_crlf_and_keeps_empty_doc_empty() {
    rt::testing::check(|| {
        assert_eq!(&*first_line("First line\nSecond line\nThird"), "First line");
        assert_eq!(&*first_line("Only one line"), "Only one line");
        assert_eq!(&*first_line(""), "");
        assert_eq!(
            &*first_line("First line\r\nSecond line\r\nThird"),
            "First line"
        );
        assert_eq!(&*first_line("\r\n"), "");
        assert_eq!(&*first_line("\n"), "");
        assert_eq!(
            &*<AboutLineProbe as Command>::header().about,
            "About first line"
        );
        Ok(())
    });
}

#[test]
fn prescan_records_no_exclude_as_a_reset_hit() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("tool"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("exclude"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("e"),
                    long: Str::lit("exclude"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                opts: ArgOptions {
                    prescan: true,
                    negate: vec![Str::lit("--no-exclude")],
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let hits = prescan(&s, &[Str::lit("--no-exclude")]);
        assert_eq!(hits.len() as u64, 1);
        assert!(matches!(hits[0].text, None));
        assert!(hits[0].reset);
        Ok(())
    });
}

#[test]
fn env_program_handles_executable_path_edges_and_parse_self_falls_back_to_the_derived_name() {
    rt::testing::check(|| {
        {
            let _layer_35 = SelfPathProbe::provide(Some(Str::lit("/usr/bin/")));

            assert!(env_program() == Some(Str::lit("bin")));
        }
        {
            let _layer_36 = SelfPathProbe::provide(Some(Str::lit("/usr/local/bin/my-tool")));

            assert!(env_program() == Some(Str::lit("my-tool")));
        }
        {
            let _layer_37 = SelfPathProbe::provide(Some(Str::lit("./my-tool")));

            assert!(env_program() == Some(Str::lit("my-tool")));
        }
        {
            let _layer_38 = SelfPathProbe::provide(Some(Str::lit("my-tool")));

            assert!(env_program() == Some(Str::lit("my-tool")));
        }
        {
            let _layer_39 = SelfPathProbe::provide(Some(Str::lit("/")));

            assert!(env_program() == Some(Str::new()));
        }
        {
            let _layer_40 = SelfPathProbe::provide(Some(Str::lit("//")));

            assert!(env_program() == Some(Str::new()));
        }
        {
            let _layer_41 = SelfPathProbe::provide(Some(Str::lit(".")));

            assert!(env_program() == Some(Str::new()));
        }
        {
            let _layer_42 = SelfPathProbe::provide(Some(Str::lit("..")));

            assert!(env_program() == Some(Str::new()));
        }
        {
            let _layer_43 = SelfPathProbe::provide(Some(Str::new()));

            assert!(env_program() == Some(Str::new()));
        }
        {
            let _layer_44 = SelfPathProbe::provide(None);

            assert!(matches!(env_program(), None));
        }
        {
            let _layer_46 = rt::sys::env::Test::provide();
            let _layer_47 = SelfPathProbe::provide(Some(Str::lit("/")));

            rt::sys::env::Test::push_arg("--bogus");
            let shown: Str = match 'try_45: {
                let _ = match parse_self::<Fallback>() {
                    Ok(v) => v,
                    Err(e) => break 'try_45 Err(e),
                };
                Ok(Str::lit("ok"))
            } {
                Ok(v) => v,
                Err(Usage { usage, .. }) => usage,
            };
            assert_eq!(&*shown, "Usage: fallback [OPTIONS]");
        }
        {
            let _layer_49 = rt::sys::env::Test::provide();
            let _layer_50 = SelfPathProbe::provide(None);

            rt::sys::env::Test::push_arg("--bogus");
            let shown: Str = match 'try_48: {
                let _ = match parse_self::<Fallback>() {
                    Ok(v) => v,
                    Err(e) => break 'try_48 Err(e),
                };
                Ok(Str::lit("ok"))
            } {
                Ok(v) => v,
                Err(Usage { usage, .. }) => usage,
            };
            assert_eq!(&*shown, "Usage: fallback [OPTIONS]");
            Ok(())
        }
    });
}

#[test]
fn complete_words_offers_flags_long_aliases_exact_aliases_children_and_the_version() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("tool"), Str::new());
        let run = sub(&mut s, ROOT_CMD, Str::lit("run"), Str::lit("Runs."));
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("interactive"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("i"),
                    aliases: vec![Str::lit("+i")],
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Interactive."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("depth"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("d"),
                    aliases: vec![Str::lit("levels")],
                    long: Str::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Depth."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            run,
            Str::lit("name"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("name"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Name."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let spec: Spec = with_version(s, "tool 2.0");
        let words: Vec<Str> = complete_words(&spec, ROOT_CMD);
        assert!(
            words.iter().any(|item__| item__ == "-i")
                && words.iter().any(|item__| item__ == "+i")
                && words.iter().any(|item__| item__ == "--interactive")
        );
        assert!(
            words.iter().any(|item__| item__ == "-d")
                && words.iter().any(|item__| item__ == "--depth")
                && words.iter().any(|item__| item__ == "--levels")
        );
        assert!(
            words.iter().any(|item__| item__ == "run")
                && words.iter().any(|item__| item__ == "-V")
                && words.iter().any(|item__| item__ == "--version")
        );
        assert!(!words.iter().any(|item__| item__ == "--name"));
        let child: Vec<Str> = complete_words(&spec, run);
        assert!(
            child.iter().any(|item__| item__ == "--name")
                && !child.iter().any(|item__| item__ == "run")
                && !child.iter().any(|item__| item__ == "--version")
        );
        Ok(())
    });
}

#[test]
fn complete_words_inherits_ancestor_help_spellings_once_and_isolates_siblings() {
    rt::testing::check(|| {
        // Inherited short -h suppresses the short help half and leaves --help.
        let mut s: Spec = root(Str::lit("app"), Str::lit("Serves."));
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("host"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("h"),
                    long: Str::lit("host"),
                    value_name: Str::lit("HOST"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    default: None,
                },
                help: Str::lit("Bind host."),
                choices: vec![Str::lit("localhost"), Str::lit("127.0.0.1")],
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let run: CmdId = sub(&mut s, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        let deep: CmdId = sub(&mut s, run, Str::lit("deep"), Str::lit("Deep."));
        let root_words: Vec<Str> = complete_words(&s, ROOT_CMD);
        assert!(
            root_words.iter().any(|item__| item__ == "-h")
                && root_words.iter().any(|item__| item__ == "--host")
                && root_words.iter().any(|item__| item__ == "--help")
        );
        let run_words: Vec<Str> = complete_words(&s, run);
        assert!(
            run_words
                == vec![
                    Str::lit("-h"),
                    Str::lit("--host"),
                    Str::lit("deep"),
                    Str::lit("--help")
                ]
        );
        let deep_words: Vec<Str> = complete_words(&s, deep);
        assert!(deep_words == vec![Str::lit("-h"), Str::lit("--host"), Str::lit("--help")]);
        // Inherited primary --help replaces built-in --help once, leaving built-in -h.
        let mut s1: Spec = root(Str::lit("app"), Str::lit("Tool."));
        let _ = arg(
            &mut s1,
            ROOT_CMD,
            Str::lit("help"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("help"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Custom help."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let run1: CmdId = sub(&mut s1, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        assert!(complete_words(&s1, run1) == vec![Str::lit("--help"), Str::lit("-h")]);
        // Inherited bare alias help replaces built-in --help once, leaving built-in -h.
        let mut s2: Spec = root(Str::lit("app"), Str::lit("Tool."));
        let _ = arg(
            &mut s2,
            ROOT_CMD,
            Str::lit("guide"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("guide"),
                    aliases: vec![Str::lit("help")],
                    short: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Guide."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let run2: CmdId = sub(&mut s2, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        assert!(
            complete_words(&s2, run2)
                == vec![Str::lit("--guide"), Str::lit("--help"), Str::lit("-h")]
        );
        // Exact aliases -h on root and --help on parent inherit without duplicating built-in help.
        let mut s3: Spec = root(Str::lit("app"), Str::lit("Tool."));
        let _ = arg(
            &mut s3,
            ROOT_CMD,
            Str::lit("guide"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("guide"),
                    aliases: vec![Str::lit("-h")],
                    short: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Guide."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let grp: CmdId = sub(&mut s3, ROOT_CMD, Str::lit("grp"), Str::lit("Group."));
        let _ = arg(
            &mut s3,
            grp,
            Str::lit("manual"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("manual"),
                    aliases: vec![Str::lit("--help")],
                    short: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Manual."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let leaf: CmdId = sub(&mut s3, grp, Str::lit("leaf"), Str::lit("Leaf."));
        assert!(
            complete_words(&s3, grp)
                == vec![
                    Str::lit("--manual"),
                    Str::lit("--help"),
                    Str::lit("--guide"),
                    Str::lit("-h"),
                    Str::lit("leaf")
                ]
        );
        assert!(
            complete_words(&s3, leaf)
                == vec![
                    Str::lit("--manual"),
                    Str::lit("--help"),
                    Str::lit("--guide"),
                    Str::lit("-h")
                ]
        );
        // Inherited bare alias h spells --h, not -h, so both -h and --help remain.
        let mut s4: Spec = root(Str::lit("app"), Str::lit("Tool."));
        let _ = arg(
            &mut s4,
            ROOT_CMD,
            Str::lit("height"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("height"),
                    aliases: vec![Str::lit("h")],
                    short: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Height."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let run4: CmdId = sub(&mut s4, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        let w4: Vec<Str> = complete_words(&s4, run4);
        assert!(
            w4.iter().any(|item__| item__ == "-h") && w4.iter().any(|item__| item__ == "--help")
        );
        // Sibling and ancestor-default help spellings do not suppress unrelated subcommands.
        let mut sb: Spec = root(Str::lit("app"), Str::lit("Tool."));
        let alpha: CmdId = sub(&mut sb, ROOT_CMD, Str::lit("alpha"), Str::lit("Alpha."));
        let _ = arg(
            &mut sb,
            alpha,
            Str::lit("human"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("h"),
                    long: Str::lit("human"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Human sizes."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let beta: CmdId = sub(&mut sb, ROOT_CMD, Str::lit("beta"), Str::lit("Beta."));
        let gamma: CmdId = sub(&mut sb, beta, Str::lit("gamma"), Str::lit("Gamma."));
        let def: CmdId = default_sub(&mut sb, ROOT_CMD, Str::lit("Default."));
        let _ = arg(
            &mut sb,
            def,
            Str::lit("help"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("help"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Default help."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let wa: Vec<Str> = complete_words(&sb, alpha);
        assert!(
            wa.iter().any(|item__| item__ == "-h")
                && wa.iter().any(|item__| item__ == "--human")
                && wa.iter().any(|item__| item__ == "--help")
        );
        let wb: Vec<Str> = complete_words(&sb, beta);
        assert!(
            wb.iter().any(|item__| item__ == "-h") && wb.iter().any(|item__| item__ == "--help")
        );
        let wgs: Vec<Str> = complete_words(&sb, gamma);
        assert!(
            wgs.iter().any(|item__| item__ == "-h") && wgs.iter().any(|item__| item__ == "--help")
        );
        Ok(())
    });
}

#[test]
fn complete_words_includes_default_action_chain_options() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::lit("Root."));
        let _ = sub(&mut s, ROOT_CMD, Str::lit("init"), Str::lit("Init."));
        let def1: CmdId = default_sub(&mut s, ROOT_CMD, Str::lit("Default action."));
        let def2: CmdId = default_sub(&mut s, def1, Str::lit("Inner default."));
        let _ = arg(
            &mut s,
            def1,
            Str::lit("format"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("f"),
                    long: Str::lit("format"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Output format."),
                choices: vec![Str::lit("json"), Str::lit("toml")],
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let _ = arg(
            &mut s,
            def2,
            Str::lit("strict"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("strict"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Strict mode."),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let words: Vec<Str> = complete_words(&s, ROOT_CMD);
        assert!(
            words.iter().any(|item__| item__ == "-f")
                && words.iter().any(|item__| item__ == "--format")
                && words.iter().any(|item__| item__ == "--strict")
                && words.iter().any(|item__| item__ == "init")
        );
        Ok(())
    });
}

#[test]
fn an_id_past_the_u32_capacity_traps_instead_of_wrapping() {
    rt::testing::check(|| {
        let at_limit: u64 = std::hint::black_box::<u64>(u32::MAX as u64);
        rt::testing::expect_trap_msg("requires_violation", || {
            let _ = at_arg(at_limit);
        });
        rt::testing::expect_trap_msg("requires_violation", || {
            let _ = at_cmd(at_limit);
        });
        let last: u64 = u32::MAX as u64 - 1;
        let a: ArgId = at_arg(last);
        let c: CmdId = at_cmd(last);
        assert!(a.id as u64 == last && c.id as u64 == last);
        Ok(())
    });
}

#[test]
fn count_hits_clears_negated_count_flags_without_allocating_on_indexed_and_unindexed_matches() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("tool"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("verbose"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Count {
                    short: Str::lit("v"),
                    long: Str::new(),
                    aliases: Vec::new(),
                },
                opts: ArgOptions {
                    negate: vec![Str::lit("--quiet")],
                    prescan: true,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let m = matches(
            s.clone(),
            &vec![Str::lit("-vv"), Str::lit("--quiet"), Str::lit("-v")],
        )?;
        let b0 = heap_allocs();
        let c0 = count_hits(&m, ROOT_CMD, "verbose");
        let a0 = heap_allocs() - b0;
        assert_eq!(c0, 1);
        assert_eq!(a0, 0);
        let hits0 = prescan(&s, &[Str::lit("-vv"), Str::lit("--quiet")]);
        assert_eq!(hits0.len() as u64, 3);
        assert!(matches!(hits0[0].text, None));
        assert!(!hits0[0].reset);
        assert!(hits0[2].text == Some(Str::lit("false")));
        assert!(hits0[2].reset);
        let raw0 = Matches {
            spec: s.clone(),
            hits: hits0,
            path: vec![0],
            index: HitIndex {
                start: Vec::new(),
                order: Vec::new(),
            },
            env_vals: Vec::new(),
        };
        let b1 = heap_allocs();
        let c1 = count_hits(&raw0, ROOT_CMD, "verbose");
        let a1 = heap_allocs() - b1;
        assert_eq!(c1, 0);
        assert_eq!(a1, 0);
        let hits1 = prescan(&s, &[Str::lit("-vv"), Str::lit("--quiet"), Str::lit("-v")]);
        let raw1 = Matches {
            spec: s,
            hits: hits1,
            path: vec![0],
            index: HitIndex {
                start: Vec::new(),
                order: Vec::new(),
            },
            env_vals: Vec::new(),
        };
        let b2 = heap_allocs();
        let c2 = count_hits(&raw1, ROOT_CMD, "verbose");
        let a2 = heap_allocs() - b2;
        assert_eq!(c2, 1);
        assert_eq!(a2, 0);
        Ok(())
    });
}

#[test]
fn prescan_preserves_1_based_argv_positions_matching_the_full_matcher() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("ps"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("cfg"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("C"),
                    long: Str::lit("cfg"),
                    negatable: true,
                    aliases: vec![Str::lit("+c")],
                    default: None,
                },
                opts: ArgOptions {
                    prescan: true,
                    negate: vec![Str::lit("-N")],
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("file"),
            Kind::Many,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("f"),
                    long: Str::lit("file"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                opts: ArgOptions {
                    prescan: true,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("pair"),
            Kind::Many,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("pair"),
                    arity: 2,
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    value_name: Str::new(),
                    default: None,
                },
                opts: ArgOptions {
                    prescan: true,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("verify"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("verify"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                opts: ArgOptions {
                    prescan: true,
                    default_missing: Str::lit("auto"),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("macro"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("m"),
                    long: Str::lit("macro"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                opts: ArgOptions {
                    expand: vec![Str::lit("--no-cfg")],
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("quiet"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("q"),
                    long: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::new(),
                opts: ArgOptions {
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
                    trailing_var_arg: false,
                    prescan: false,
                    early_exit: false,
                    require: Vec::new(),
                    conflicts: Vec::new(),
                    env: Str::new(),
                    raw_bytes: false,
                    raw_pair_value: false,
                },
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let args: Vec<Str> = vec![
            Str::lit("-q"),
            Str::lit("+c"),
            Str::lit("-Cf"),
            Str::lit("a"),
            Str::lit("--file=b"),
            Str::lit("--verify"),
            Str::lit("--pair"),
            Str::lit("k"),
            Str::lit("v"),
            Str::lit("-N"),
            Str::lit("--no-cfg"),
            Str::lit("-mf"),
            Str::lit("c"),
            Str::lit("-C"),
        ];
        let got = prescan(&s, &args);
        let full = matches_ref(s.clone(), &args)?;
        let mut want: Vec<u64> = Vec::new();
        for h in full.hits.iter() {
            if s.args[h.arg.id as u64 as usize].opts.prescan {
                want.push(h.arg_no);
            }
        }
        let mut got_nos: Vec<u64> = Vec::new();
        for h in got.iter() {
            got_nos.push(h.arg_no);
        }
        assert!(want == vec![2, 3, 4, 5, 6, 9, 10, 11, 13, 0, 14]);
        assert!(got_nos == want);
        // Truncated trailing options keep the last consumed token's position.
        let trunc_one = prescan(&s, &[Str::lit("-q"), Str::lit("--file")]);
        assert_eq!(trunc_one.len() as u64, 1);
        assert_eq!(trunc_one[0].arg_no, 2);
        let trunc_pair = prescan(&s, &[Str::lit("--pair"), Str::lit("k")]);
        assert_eq!(trunc_pair.len() as u64, 1);
        assert_eq!(trunc_pair[0].arg_no, 2);
        Ok(())
    });
}
