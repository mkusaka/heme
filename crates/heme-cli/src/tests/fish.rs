//! `std/cli/complete/fish_tests.blood`.
#[allow(unused_imports)]
use crate::tests_bash::*;
#[allow(unused_imports)]
use crate::tests_complete::*;
#[allow(unused_imports)]
use crate::tests_expanded_complete::*;
use crate::*;

#[derive(Clone, Copy, Debug)]
pub(crate) enum NamedChild {
    Absent,
    Visible,
    Hidden,
}

#[derive(Clone, Debug)]
pub(crate) struct DefaultChainSpec {
    pub(crate) spec: Spec,
    pub(crate) child: Option<CmdId>,
}

/// Builds a root with no direct named children and a `depth`-deep `default_sub` chain (1 or 2).
/// Each default action takes an optional positional so the parser can enter it: choice-hinted `ENV`
/// first, then unhinted `FILE`.
pub(crate) fn root_with_default_chain(depth: u64, kind: NamedChild) -> DefaultChainSpec {
    let mut s = root(Str::lit("app"), Str::lit("Root."));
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
            help: Str::lit("Root verbose."),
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
    let mut cur = ROOT_CMD;
    for step in 0..depth {
        cur = default_sub(&mut s, cur, Str::lit("Default action."));
        if step == 0 {
            let _ = arg(
                &mut s,
                cur,
                Str::lit("env"),
                Kind::Maybe,
                Attrs {
                    role: ArgRole::Positional {
                        value_name: Str::lit("ENV"),
                        default: None,
                    },
                    choices: vec![Str::lit("dev"), Str::lit("prod")],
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
                },
            );
        } else {
            let _ = arg(
                &mut s,
                cur,
                Str::lit("file"),
                Kind::Maybe,
                Attrs {
                    role: ArgRole::Positional {
                        value_name: Str::lit("FILE"),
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
        }
    }
    let _ = arg(
        &mut s,
        cur,
        Str::lit("format"),
        Kind::Maybe,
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
    let child: Option<CmdId> = if matches!(kind, NamedChild::Absent) {
        None
    } else {
        let run = sub_aliased(
            &mut s,
            cur,
            Str::lit("run"),
            vec![Str::lit("r"), Str::lit("a;id")],
            Str::lit("Run."),
        );
        if matches!(kind, NamedChild::Hidden) {
            hide(&mut s, run);
        }
        let _ = arg(
            &mut s,
            run,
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
                help: Str::lit("Run verbose."),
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
        Some(run)
    };
    DefaultChainSpec {
        spec: with_version(s, "app 1.0"),
        child,
    }
}

#[test]
fn fish_excludes_nested_default_sub_children_by_name_so_flags_survive_operands() {
    rt::testing::check(|| {
        let guard = "not __fish_seen_subcommand_from run r a\\\\;id";
        let seen = "__fish_seen_subcommand_from run r a\\\\;id";
        for &depth in [1u64, 2u64].iter() {
            let built = root_with_default_chain(depth, NamedChild::Visible);
            let run = built.child.unwrap_or(ROOT_CMD);
            assert!(run.id != ROOT_CMD.id);
            // Confirm the parser accepts root/default flags after the entering operand(s) and switches
            // `--verbose` to `run` once the nested command or an alias is typed.
            let mut before: Vec<Str> = if depth == 1 {
                vec![Str::lit("dev")]
            } else {
                vec![Str::lit("dev"), Str::lit("notes.txt")]
            };
            for &tok in ["--verbose", "--format", "json", "run"].iter() {
                before.push(rt::owned(&tok));
            }
            let m_before = matches(built.spec.clone(), &before)?;
            assert_eq!(texts(&m_before, ROOT_CMD, "verbose").len() as u64, 1);
            assert!(texts(&m_before, run, "verbose").is_empty());
            for &tok in ["run", "r", "a;id"].iter() {
                let mut after: Vec<Str> = if depth == 1 {
                    vec![Str::lit("dev")]
                } else {
                    vec![Str::lit("dev"), Str::lit("notes.txt")]
                };
                after.push(rt::owned(&tok));
                after.push(Str::lit("--verbose"));
                let m_after = matches(built.spec.clone(), &after)?;
                assert_eq!(texts(&m_after, run, "verbose").len() as u64, 1);
                assert!(texts(&m_after, ROOT_CMD, "verbose").is_empty());
            }
            let f = complete(&built.spec, Shell::Fish);
            assert!(f.contains(&*rt::text(&[
                &"complete -c 'app' -n '",
                &guard,
                &"' -s 'v' -l 'verbose' -f -d 'Root verbose.'\n"
            ])));
            assert!(f.contains(&*rt::text(&[
                &"complete -c 'app' -n '",
                &guard,
                &"' -s 'f' -l 'format' -r -d 'Output format.' -F\n"
            ])));
            assert!(f.contains(&*rt::text(&[
                &"complete -c 'app' -n '",
                &guard,
                &"' -s h -l help -f -d 'Print help'\n"
            ])));
            assert!(f.contains(&*rt::text(&[
                &"complete -c 'app' -n '",
                &guard,
                &"' -s V -l version -f -d 'Print version'\n"
            ])));
            assert!(f.contains(&*rt::text(&[
                &"complete -c 'app' -n '",
                &seen,
                &"' -s 'v' -l 'verbose' -f -d 'Run verbose.'\n"
            ])));
            // Hinted root positionals keep `__fish_use_subcommand` so `-f` leaves later file slots open.
            assert!(f.contains("complete -c 'app' -n '__fish_use_subcommand' -f -a 'dev prod'\n"));
            assert!(!f.contains("-n '__fish_use_subcommand' -s "));
            assert!(!f.contains("-n '__fish_use_subcommand' -l "));
            assert!(!f.contains("complete -c 'app' -s "));
            assert!(!f.contains("complete -c 'app' -l "));
            assert!(!f.contains("-n ';"));
            assert!(!f.contains("-n ''"));
        }
        // Hidden nested children still scope root flags, matching `has_children`.
        let hidden = complete(
            &root_with_default_chain(1, NamedChild::Hidden).spec,
            Shell::Fish,
        );
        assert!(hidden.contains(&*rt::text(&[
            &"complete -c 'app' -n '",
            &guard,
            &"' -s 'v' -l 'verbose' -f -d 'Root verbose.'\n"
        ])));
        // A root with only a default_sub chain and no named subcommand stays unguarded on flags.
        let flat = complete(
            &root_with_default_chain(2, NamedChild::Absent).spec,
            Shell::Fish,
        );
        assert!(flat.contains("complete -c 'app' -s 'v' -l 'verbose' -f -d 'Root verbose.'\n"));
        assert!(flat.contains("complete -c 'app' -s 'f' -l 'format' -r -d 'Output format.' -F\n"));
        assert!(flat.contains("complete -c 'app' -s h -l help -f -d 'Print help'\n"));
        assert!(flat.contains("complete -c 'app' -s V -l version -f -d 'Print version'\n"));
        assert!(flat.contains("complete -c 'app' -n '__fish_use_subcommand' -f -a 'dev prod'\n"));
        assert!(!flat.contains("__fish_seen_subcommand_from"));
        assert!(!flat.contains("-n ''"));
        Ok(())
    });
}
