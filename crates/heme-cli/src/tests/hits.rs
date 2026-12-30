//! `std/cli/hits_tests.blood`.
#[allow(unused_imports)]
use crate::tests_expanded_hits::*;
use crate::*;

/// Builds a command spec exercising `env:` across value options, flags, toggles, and counts.
pub(crate) fn env_relations_spec() -> Spec {
    let mut s = root(Str::lit("relenv"), Str::new());
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("token"),
        Kind::Maybe,
        Attrs {
            role: ArgRole::Option {
                long: Str::lit("token"),
                default: Some(Str::lit("fallback")),
                short: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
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
        Str::lit("push"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                long: Str::lit("push"),
                negatable: true,
                short: Str::new(),
                aliases: Vec::new(),
                default: None,
            },
            opts: ArgOptions {
                require: vec![Str::lit("token")],
                env: Str::lit("APP_PUSH"),
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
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
        Str::lit("sign"),
        Kind::Toggle,
        Attrs {
            role: ArgRole::Flag {
                long: Str::lit("sign"),
                negatable: true,
                short: Str::new(),
                aliases: Vec::new(),
                default: None,
            },
            opts: ArgOptions {
                require: vec![Str::lit("token")],
                env: Str::lit("APP_SIGN"),
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
                allow_hyphen_values: false,
                allow_non_letter_hyphens: false,
                trailing_var_arg: false,
                prescan: false,
                early_exit: false,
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
        Str::lit("anon"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                long: Str::lit("anon"),
                negatable: true,
                short: Str::new(),
                aliases: Vec::new(),
                default: None,
            },
            opts: ArgOptions {
                conflicts: vec![Str::lit("token")],
                env: Str::lit("APP_ANON"),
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
            role: ArgRole::Count {
                short: Str::lit("v"),
                long: Str::new(),
                aliases: Vec::new(),
            },
            opts: ArgOptions {
                conflicts: vec![Str::lit("anon")],
                env: Str::lit("APP_VERBOSE"),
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

/// Runs `cli.match_env_bytes` and returns `"ok"` or the relation error tag.
pub(crate) fn match_outcome(s: Spec) -> Str {
    match 'try_1: {
        let _ = match match_env_bytes(s) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(Str::lit("ok"))
    } {
        Ok(v) => v,
        Err(Usage { kind, .. }) => match kind {
            UsageKind::Error(err) => match err {
                ParseError::MissingDependency { .. } => Str::lit("missing-dep"),
                ParseError::Conflict { .. } => Str::lit("conflict"),
                _ => Str::lit("other-error"),
            },
            _ => Str::lit("non-error"),
        },
    }
}

#[test]
fn relations_count_env_fallbacks_for_require_and_conflicts() {
    rt::testing::check(|| {
        {
            let _layer_3 = rt::sys::env::Test::provide();

            // Declared default alone does not satisfy require:.
            rt::sys::env::Test::push_arg("--push");
            assert_eq!(&*match_outcome(env_relations_spec()), "missing-dep");
            // Value-option env fallback satisfies require:, including empty and "false" values.
            for &val in ["secret", "", "false"].iter() {
                rt::sys::env::Test::set("APP_TOKEN", val);
                assert_eq!(&*match_outcome(env_relations_spec()), "ok");
            }
            // Resetting a value option falls back to env:, matching cli.texts.
            rt::sys::env::Test::clear_args();
            rt::sys::env::Test::push_arg("--token");
            rt::sys::env::Test::push_arg("cli-tok");
            rt::sys::env::Test::push_arg("--no-token");
            rt::sys::env::Test::push_arg("--push");
            assert_eq!(&*match_outcome(env_relations_spec()), "ok");
            rt::sys::env::Test::unset("APP_TOKEN");
            assert_eq!(&*match_outcome(env_relations_spec()), "missing-dep");
            rt::sys::env::Test::set("APP_TOKEN", "secret");
            // CLI flag conflicts with env-supplied value option.
            rt::sys::env::Test::clear_args();
            rt::sys::env::Test::push_arg("--anon");
            assert_eq!(&*match_outcome(env_relations_spec()), "conflict");
            // Env-vs-env conflict and env flag vs CLI option conflict.
            rt::sys::env::Test::clear_args();
            rt::sys::env::Test::set("APP_ANON", "true");
            assert_eq!(&*match_outcome(env_relations_spec()), "conflict");
            rt::sys::env::Test::unset("APP_TOKEN");
            rt::sys::env::Test::push_arg("--token");
            rt::sys::env::Test::push_arg("cli-tok");
            assert_eq!(&*match_outcome(env_relations_spec()), "conflict");
            Ok(())
        }
    });
}

#[test]
fn relations_honor_falsy_flag_env_cli_negation_count_flags_and_active_subcommand_path() {
    rt::testing::check(|| {
        {
            let _layer_5 = rt::sys::env::Test::provide();

            // Only "true" activates a flag or toggle env fallback; falsy and invalid values stay off.
            for &off in ["false", "", "0", "bogus"].iter() {
                rt::sys::env::Test::set("APP_PUSH", off);
                rt::sys::env::Test::set("APP_SIGN", off);
                assert_eq!(&*match_outcome(env_relations_spec()), "ok");
            }
            // An explicit CLI flag still overrides a malformed env value.
            rt::sys::env::Test::push_arg("--push");
            assert_eq!(&*match_outcome(env_relations_spec()), "missing-dep");
            rt::sys::env::Test::clear_args();
            rt::sys::env::Test::set("APP_PUSH", "true");
            assert_eq!(&*match_outcome(env_relations_spec()), "missing-dep");
            // Explicit CLI negation overrides a truthy env flag or toggle.
            rt::sys::env::Test::push_arg("--no-push");
            assert_eq!(&*match_outcome(env_relations_spec()), "ok");
            rt::sys::env::Test::set("APP_SIGN", "true");
            assert_eq!(&*match_outcome(env_relations_spec()), "missing-dep");
            rt::sys::env::Test::push_arg("--sign=false");
            assert_eq!(&*match_outcome(env_relations_spec()), "ok");
            // Count flags never read env_vals, so APP_VERBOSE does not conflict with --anon.
            rt::sys::env::Test::set("APP_VERBOSE", "true");
            rt::sys::env::Test::push_arg("--anon");
            assert_eq!(&*match_outcome(env_relations_spec()), "ok");
        }
        {
            let _layer_6 = rt::sys::env::Test::provide();

            let mut s = root(Str::lit("app"), Str::new());
            let _ = sub(&mut s, ROOT_CMD, Str::lit("status"), Str::new());
            let deploy = sub(&mut s, ROOT_CMD, Str::lit("deploy"), Str::new());
            let _ = arg(
                &mut s,
                deploy,
                Str::lit("token"),
                Kind::Maybe,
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
                deploy,
                Str::lit("force"),
                Kind::Flag,
                Attrs {
                    role: ArgRole::Flag {
                        long: Str::lit("force"),
                        short: Str::new(),
                        aliases: Vec::new(),
                        negatable: false,
                        default: None,
                    },
                    opts: ArgOptions {
                        require: vec![Str::lit("token")],
                        env: Str::lit("DEPLOY_FORCE"),
                        default_missing: Str::new(),
                        delimiter: Str::new(),
                        negate: Vec::new(),
                        expand: Vec::new(),
                        allow_hyphen_values: false,
                        allow_non_letter_hyphens: false,
                        trailing_var_arg: false,
                        prescan: false,
                        early_exit: false,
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
            // Env fallback on an unentered subcommand does not fire its relations.
            rt::sys::env::Test::set("DEPLOY_FORCE", "true");
            rt::sys::env::Test::push_arg("status");
            assert_eq!(&*match_outcome(s.clone()), "ok");
            rt::sys::env::Test::clear_args();
            rt::sys::env::Test::push_arg("deploy");
            assert_eq!(&*match_outcome(s), "missing-dep");
            Ok(())
        }
    });
}

/// Derived command for checking malformed boolean `env:` values reach typed decoding.
#[derive(Clone, Debug)]
pub(crate) struct EnvFlagCli {
    pub(crate) token: Option<Str>,
    pub(crate) push: bool,
    pub(crate) sign: Toggle,
}

#[test]
fn malformed_boolean_env_reaches_decode_as_invalidvalue_instead_of_missingdependency() {
    rt::testing::check(|| {
        let _layer_9 = rt::sys::env::Test::provide();

        rt::sys::env::Test::set("APP_PUSH", "bogus");
        let bad_flag = match 'try_7: {
            let _ = match try_parse_env_as::<EnvFlagCli>("relenv", "") {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Usage { kind, .. }) => {
                matches!(kind, UsageKind::Error(ParseError::InvalidValue { .. }))
            }
        };
        assert!(bad_flag);
        rt::sys::env::Test::push_arg("--no-push");
        let overridden = try_parse_env_as::<EnvFlagCli>("relenv", "")?;
        assert!(!overridden.push);
        rt::sys::env::Test::set("APP_SIGN", "0");
        let bad_toggle = match 'try_8: {
            let _ = match try_parse_env_as::<EnvFlagCli>("relenv", "") {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Usage { kind, .. }) => {
                matches!(kind, UsageKind::Error(ParseError::InvalidValue { .. }))
            }
        };
        assert!(bad_toggle);
        rt::sys::env::Test::push_arg("--sign=false");
        let toggle_off = try_parse_env_as::<EnvFlagCli>("relenv", "")?;
        assert!(!toggle_off.sign.on);
        Ok(())
    });
}
