//! `std/cli/help_tests.blood`.
use crate::*;

/// The page `lines` join with newlines, ending in the newline every help page ends with.
pub(crate) fn page(lines: &Vec<Str>) -> Str {
    rt::text(&[&rt::text::join(lines, "\n"), &"\n"])
}

/// A spec with two subcommands, a nested one, a negatable flag, a defaulted option, and a
/// repeatable positional, carrying the presentation the goldens below were written against: 64
/// columns, a `TUNING` section, `depth` with its accepted values, `verbose` long-only, `path`
/// hidden and `serve` hidden.
pub(crate) fn demo() -> Spec {
    let mut s = root(Str::lit("app"), Str::lit("Ships things."));
    let add = sub(
        &mut s,
        ROOT_CMD,
        Str::lit("add"),
        Str::lit("Adds one thing."),
    );
    let serve = sub(
        &mut s,
        ROOT_CMD,
        Str::lit("serve"),
        Str::lit("Serves things: a long description that goes on and on."),
    );
    sub(&mut s, serve, Str::lit("deploy"), Str::lit("Deploys it."));
    hide(&mut s, serve);
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("verbose"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                short: Str::lit("v"),
                long: Str::lit("verbose"),
                negatable: true,
                aliases: Vec::new(),
                default: None,
            },
            help: Str::lit("Print more."),
            short_help: false,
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
                long: Str::lit("depth"),
                default: Some(Str::lit("1")),
                value_name: Str::lit("NUM"),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
            },
            help: Str::lit("How deep."),
            section: Str::lit("TUNING"),
            choices: vec![Str::lit("1"), Str::lit("2"), Str::lit("all")],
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
            hidden: false,
            short_help: true,
            complete: Str::new(),
        },
    );
    let _ = {
        let a = Attrs {
            role: ArgRole::Option {
                long: Str::lit("name"),
                short: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            help: Str::lit("It's the name."),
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
        arg(&mut s, add, Str::lit("name"), Kind::One, a)
    };
    let _ = arg(
        &mut s,
        add,
        Str::lit("out"),
        Kind::One,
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
            help: Str::lit("Where to write."),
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
        Str::lit("path"),
        Kind::Many,
        Attrs {
            role: ArgRole::Positional {
                value_name: Str::lit("PATH"),
                default: None,
            },
            help: Str::lit("Where to look."),
            hidden: true,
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
            short_help: true,
            complete: Str::new(),
            choices: Vec::new(),
        },
    );
    with_wrap(with_version(s, "app 1.0"), 64)
}

#[test]
fn h_keeps_one_line_per_row_and_names_the_tier_with_more() {
    rt::testing::check(|| {
        let want: Vec<Str> = vec![
            Str::lit("Ships things."),
            Str::new(),
            Str::lit("Usage: app [OPTIONS] [PATH]... <COMMAND>"),
            Str::new(),
            Str::lit("Commands:"),
            Str::lit("  add  Adds one thing."),
            Str::new(),
            Str::lit("TUNING:"),
            Str::lit("  -d, --depth <NUM>  How deep. [default: 1] [possible values: 1,"),
            Str::lit("                     2, all]"),
            Str::new(),
            Str::lit("Options:"),
            Str::lit("  -h, --help     Print help"),
            Str::lit("  -V, --version  Print version"),
            Str::new(),
            Str::lit("Run 'app --help' for the full reference."),
        ];
        assert_eq!(&*help(&demo(), ROOT_CMD, HelpLevel::Short), &*page(&want));
        Ok(())
    });
}

#[test]
fn help_shows_the_full_about_and_the_rows_h_defers() {
    rt::testing::check(|| {
        let want: Vec<Str> = vec![
            Str::lit("Ships things."),
            Str::new(),
            Str::lit("Usage: app [OPTIONS] [PATH]... <COMMAND>"),
            Str::new(),
            Str::lit("Commands:"),
            Str::lit("  add  Adds one thing."),
            Str::new(),
            Str::lit("TUNING:"),
            Str::lit("  -d, --depth <NUM>  How deep. [default: 1] [possible values: 1,"),
            Str::lit("                     2, all]"),
            Str::new(),
            Str::lit("Options:"),
            Str::lit("  -v, --[no-]verbose  Print more."),
            Str::lit("  -h, --help          Print help"),
            Str::lit("  -V, --version       Print version"),
            Str::new(),
            Str::lit("Run 'app --help-all' to include hidden options."),
        ];
        assert_eq!(&*help(&demo(), ROOT_CMD, HelpLevel::Long), &*page(&want));
        Ok(())
    });
}

#[test]
fn help_footers_skip_tiers_claimed_by_application_options() {
    rt::testing::check(|| {
        let mut s = demo();
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("guide"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("--help")],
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
        let short = match 'try_2: {
            let _ = match matches(s.clone(), &vec![Str::lit("-h")]) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, code, .. }) => {
                assert_eq!(code, 0);
                message
            }
        };
        let footer = "Run 'app --help-all' for the full reference.\n";
        assert!(short.ends_with(footer));
        let mut direct = demo();
        let _ = arg(
            &mut direct,
            ROOT_CMD,
            Str::lit("help"),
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
        assert!(help(&direct, ROOT_CMD, HelpLevel::Short).ends_with(footer));
        let run = sub(&mut s, ROOT_CMD, Str::lit("run"), Str::new());
        let _ = arg(
            &mut s,
            run,
            Str::lit("secret"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
                    long: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                hidden: true,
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
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        assert!(
            help(&s, run, HelpLevel::Short)
                .ends_with("Run 'app run --help-all' for the full reference.\n")
        );
        assert!(
            help(&s, run, HelpLevel::Long)
                .ends_with("Run 'app run --help-all' to include hidden options.\n")
        );
        let _ = arg(
            &mut s,
            run,
            Str::lit("help_all"),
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
        for &level in [HelpLevel::Short, HelpLevel::Long].iter() {
            let page = help(&s, run, level);
            assert!(!page.contains("Run '"));
            assert!(!page.ends_with("\n\n"));
        }
        let mut limited = demo();
        let _ = arg(
            &mut limited,
            ROOT_CMD,
            Str::lit("guide"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("--help-all")],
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
        assert!(!help(&limited, ROOT_CMD, HelpLevel::Long).contains("Run '"));
        assert!(
            help(&limited, ROOT_CMD, HelpLevel::Short)
                .ends_with("Run 'app --help' for the full reference.\n")
        );
        Ok(())
    });
}

#[test]
fn help_all_reveals_hidden_arguments_and_hidden_commands() {
    rt::testing::check(|| {
        let want: Vec<Str> = vec![
            Str::lit("Ships things."),
            Str::new(),
            Str::lit("Usage: app [OPTIONS] [PATH]... <COMMAND>"),
            Str::new(),
            Str::lit("Commands:"),
            Str::lit("  add    Adds one thing."),
            Str::lit("  serve  Serves things: a long description that goes on and on."),
            Str::new(),
            Str::lit("TUNING:"),
            Str::lit("  -d, --depth <NUM>  How deep. [default: 1] [possible values: 1,"),
            Str::lit("                     2, all]"),
            Str::new(),
            Str::lit("Arguments:"),
            Str::lit("  [PATH]...  Where to look."),
            Str::new(),
            Str::lit("Options:"),
            Str::lit("  -v, --[no-]verbose  Print more."),
            Str::lit("  -h, --help          Print help"),
            Str::lit("  -V, --version       Print version"),
        ];
        assert_eq!(&*help(&demo(), ROOT_CMD, HelpLevel::All), &*page(&want));
        Ok(())
    });
}

#[test]
fn a_child_command_lists_its_ancestors_under_global_options() {
    rt::testing::check(|| {
        let want: Vec<Str> = vec![
            Str::lit("Adds one thing."),
            Str::new(),
            Str::lit("Usage: app add [OPTIONS] --name <NAME> --out <OUT>"),
            Str::new(),
            Str::lit("Options:"),
            Str::lit("      --name <NAME>  It's the name."),
            Str::lit("  -o, --out <OUT>    Where to write."),
            Str::lit("  -h, --help         Print help"),
            Str::new(),
            Str::lit("Global Options:"),
            Str::lit("  -v, --[no-]verbose  Print more."),
            Str::lit("  -d, --depth <NUM>   How deep. [default: 1] [possible values:"),
            Str::lit("                      1, 2, all]"),
        ];
        let demo_spec = demo();
        let Some(add_id) = demo_spec.find_child(ROOT_CMD, "add") else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(&*help(&demo_spec, add_id, HelpLevel::Long), &*page(&want));
        Ok(())
    });
}

#[test]
fn usage_lines_lay_out_under_one_usage_label() {
    rt::testing::check(|| {
        let s: Spec = with_usage_lines(
            root(Str::lit("app"), Str::new()),
            vec![
                Str::lit("app [OPTIONS] <PATH>"),
                Str::lit("app add <NAME>"),
                Str::lit("app add --force"),
            ],
        );
        let got: Str = help(&s, ROOT_CMD, HelpLevel::Long);
        assert!(got.contains(
            "Usage: app [OPTIONS] <PATH>\n       app add <NAME>\n       app add --force\n"
        ));
        Ok(())
    });
}

#[test]
fn an_env_fallback_a_default_and_possible_values_print_in_that_order() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("depth"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("d"),
                    long: Str::lit("depth"),
                    default: Some(Str::lit("1")),
                    value_name: Str::lit("NUM"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                },
                help: Str::lit("How deep."),
                opts: ArgOptions {
                    env: Str::lit("APP_DEPTH"),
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
                choices: vec![Str::lit("1"), Str::lit("2")],
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
            },
        );
        let h: Str = help(&with_wrap(s, 200), ROOT_CMD, HelpLevel::Long);
        assert!(h.contains("How deep. [env: APP_DEPTH] [default: 1] [possible values: 1, 2]"));
        Ok(())
    });
}

#[test]
fn argument_sections_render_in_declaration_order_before_options_and_shared_headings_merge() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("alpha"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("alpha"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("A."),
                section: Str::lit("FIRST"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("beta"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("beta"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("B."),
                section: Str::lit("FIRST"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("gamma"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("gamma"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("G."),
                section: Str::lit("SECOND"),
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
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("delta"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("delta"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("D."),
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
        let h: Str = help(&with_wrap(s, 80), ROOT_CMD, HelpLevel::Long);
        let first: u64 = rt::text::find(&h, "\nFIRST:\n")?;
        let second: u64 = rt::text::find(&h, "\nSECOND:\n")?;
        let options: u64 = rt::text::find(&h, "\nOptions:\n")?;
        let alpha: u64 = rt::text::find(&h, "\n      --alpha")?;
        let beta: u64 = rt::text::find(&h, "\n      --beta")?;
        let gamma: u64 = rt::text::find(&h, "\n      --gamma")?;
        let delta: u64 = rt::text::find(&h, "\n      --delta")?;
        assert!(first < second && second < options);
        assert_eq!(rt::text::split(&h, "\nFIRST:\n").len() as u64, 2);
        assert_eq!(rt::text::split(&h, "\nSECOND:\n").len() as u64, 2);
        assert!(first < alpha && alpha < beta && beta < second);
        assert!(second < gamma && gamma < options);
        assert!(options < delta);
        Ok(())
    });
}

#[test]
fn columns_align_by_display_width_when_a_flag_is_cjk() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("cjk"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("c"),
                    long: Str::lit("编译"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("CJK option"),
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
            Str::lit("plain"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("inspect"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("ASCII option"),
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
        let h: Str = help(&with_wrap(s, 80), ROOT_CMD, HelpLevel::Long);
        let rows: Vec<Str> = rt::text::split(&h, "\n");
        let mut cjk_col: u64 = 0;
        let mut plain_col: u64 = 0;
        for row in rows.iter() {
            if row.contains("CJK option") {
                cjk_col = rt::text::str_width(
                    &row[..rt::text::find(row, "CJK option").unwrap_or(0) as usize],
                );
            }
            if row.contains("ASCII option") {
                plain_col = rt::text::str_width(
                    &row[..rt::text::find(row, "ASCII option").unwrap_or(0) as usize],
                );
            }
        }
        assert!(cjk_col > 0 && cjk_col == plain_col);
        Ok(())
    });
}

#[test]
fn a_column_wedged_against_the_width_moves_its_help_to_the_next_line() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("a_rather_long_option_name"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("a-rather-long-option-name"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Wrapped below."),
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
        let h: Str = help(&with_wrap(s, 40), ROOT_CMD, HelpLevel::Long);
        assert!(h.contains("--a-rather-long-option-name\n      Wrapped below.\n"));
        Ok(())
    });
}

#[test]
fn about_text_wraps_to_the_page_width_at_both_tiers() {
    rt::testing::check(|| {
        let s: Spec = root(
            Str::lit("app"),
            Str::lit("One two three four five six seven.\n\nSecond paragraph here."),
        );
        let short: Str = help(&with_wrap(s.clone(), 20), ROOT_CMD, HelpLevel::Short);
        assert!(short.starts_with("One two three four\nfive six seven.\n\nUsage:"));
        assert!(!short.contains("Second paragraph"));
        let long: Str = help(&with_wrap(s, 20), ROOT_CMD, HelpLevel::Long);
        assert!(long.contains("Second paragraph"));
        Ok(())
    });
}

#[test]
fn an_empty_string_default_renders_as_default_in_help() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::lit("Test empty default."));
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("out"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("o"),
                    long: Str::lit("out"),
                    default: Some(Str::new()),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                },
                help: Str::lit("Output file."),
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
        let h: Str = help(&with_wrap(s, 80), ROOT_CMD, HelpLevel::Long);
        assert!(h.contains("Output file. [default: \"\"]"));
        Ok(())
    });
}

#[test]
fn global_options_deduplicates_by_claimed_spellings_rather_than_field_name() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::lit("Root."));
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("depth"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("d"),
                    long: Str::lit("depth"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Root depth."),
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
            Str::lit("color"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("color"),
                    negatable: true,
                    short: Str::new(),
                    aliases: Vec::new(),
                    default: None,
                },
                help: Str::lit("Root color."),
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
                role: ArgRole::Flag {
                    long: Str::lit("quiet"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Root quiet."),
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
        // Child 1 reuses field name `depth` as a positional and `quiet` as `--silent`: both root options stay shown.
        let c1: CmdId = sub(&mut s, ROOT_CMD, Str::lit("one"), Str::lit("One."));
        let _ = arg(
            &mut s,
            c1,
            Str::lit("depth"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::lit("DEPTH"),
                    default: None,
                },
                help: Str::lit("Positional depth."),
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
            c1,
            Str::lit("quiet"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("silent"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Child silent."),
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
        let h1: Str = help(&s, c1, HelpLevel::Long);
        assert!(
            h1.contains("Global Options:")
                && h1.contains("Root depth.")
                && h1.contains("Root quiet.")
        );
        // Child 2 uses different field name `hush` with `--quiet` (fully covers root `quiet`) and
        // `--depth` alone (root `-d` still accepted, so root `depth` stays shown).
        let c2: CmdId = sub(&mut s, ROOT_CMD, Str::lit("two"), Str::lit("Two."));
        let _ = arg(
            &mut s,
            c2,
            Str::lit("hush"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("quiet"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Child hush."),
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
            c2,
            Str::lit("depth"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("depth"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Child depth flag."),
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
        // Also claim `--color` without `--no-color`: root `--no-color` stays reachable so root color stays shown.
        let _ = arg(
            &mut s,
            c2,
            Str::lit("paint"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("color"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Child color."),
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
        let h2: Str = help(&s, c2, HelpLevel::Long);
        assert!(!h2.contains("Root quiet."));
        assert!(
            h2.contains("Root depth.") && h2.contains("-d <DEPTH>") && !h2.contains("-d, --depth")
        );
        assert!(
            h2.contains("Root color.") && h2.contains("--no-color") && !h2.contains("--[no-]color")
        );
        Ok(())
    });
}

pub(crate) fn count_substr(hay: &str, needle: &str) -> u64 {
    let hb = hay.as_bytes();
    let nb = needle.as_bytes();
    let mut hits: u64 = 0;
    let mut i: u64 = 0;
    while (i + nb.len() as u64) <= hb.len() as u64 {
        let p = rt::bytes::find(hb, i, hb.len() as u64, nb);
        if p >= hb.len() as u64 {
            break;
        }
        hits += 1;
        i = p + nb.len() as u64;
    }
    hits
}

#[test]
fn help_handles_crlf_about_row_breaks_and_shows_help_all_tip_for_hidden_global_options_on_subcommands()
 {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::lit("First para.\r\n\r\nSecond para."));
        let sub: CmdId = sub(
            &mut s,
            ROOT_CMD,
            Str::lit("run"),
            Str::lit("Run it.\r\nMore details."),
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("secret"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("secret"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Hidden global."),
                hidden: true,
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
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let root_short: Str = help(&s, ROOT_CMD, HelpLevel::Short);
        assert!(root_short.contains("First para.") && !root_short.contains("Second para."));
        assert!(!root_short.contains("\r"));
        let sub_long: Str = help(&s, sub, HelpLevel::Long);
        assert!(sub_long.contains("Run 'app run --help-all' to include hidden options."));
        let sub_all: Str = help(&s, sub, HelpLevel::All);
        assert!(sub_all.contains("--secret") && !sub_all.contains("--help-all"));
        Ok(())
    });
}

#[test]
fn usage_lines_applies_only_to_the_root_command_and_closer_ancestors_shadow_outer_global_options() {
    rt::testing::check(|| {
        let mut s: Spec = with_usage_lines(
            root(Str::lit("app"), Str::lit("Root.")),
            vec![Str::lit("app [OPTIONS] <COMMAND>")],
        );
        let mid: CmdId = sub(&mut s, ROOT_CMD, Str::lit("mid"), Str::lit("Mid."));
        let leaf: CmdId = sub(&mut s, mid, Str::lit("leaf"), Str::lit("Leaf."));
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("verbose"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("verbose"),
                    short: Str::new(),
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
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("color"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("color"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Root color."),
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
            mid,
            Str::lit("verbose"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("verbose"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Mid verbose."),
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
        let root_clap: Str = help(&s, ROOT_CMD, HelpLevel::Long);
        assert!(root_clap.contains("Usage: app [OPTIONS] <COMMAND>\n"));
        let leaf_clap: Str = help(&s, leaf, HelpLevel::Long);
        assert!(!leaf_clap.contains("Usage: app [OPTIONS] <COMMAND>\n"));
        assert!(leaf_clap.contains("Usage: app mid leaf"));
        assert_eq!(count_substr(&leaf_clap, "--verbose"), 1);
        assert!(leaf_clap.contains("Mid verbose.") && !leaf_clap.contains("Root verbose."));
        assert!(leaf_clap.contains("Root color."));
        Ok(())
    });
}

pub(crate) fn accepts_argv(s: &Spec, argv: &Vec<Str>) -> bool {
    match 'try_6: {
        let _ = match matches(s.clone(), argv) {
            Ok(v) => v,
            Err(e) => break 'try_6 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(Usage { .. }) => false,
    }
}

#[test]
fn subcommand_help_matches_parser_across_default_actions_nested_subcommands_and_globals() {
    rt::testing::check(|| {
        let mut s: Spec = with_version(root(Str::lit("tool"), Str::lit("Root tool.")), "tool 1.0");
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("root_flag"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("root-flag"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Root global flag."),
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
            Str::lit("root_secret"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("root-secret"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Hidden root flag."),
                hidden: true,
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
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let def0: CmdId = default_sub(&mut s, ROOT_CMD, Str::lit("Default action."));
        let _ = arg(
            &mut s,
            def0,
            Str::lit("def0_flag"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("def0-flag"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Root default flag."),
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
            def0,
            Str::lit("def0_secret"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("def0-secret"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Hidden root default flag."),
                hidden: true,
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
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            def0,
            Str::lit("dir"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::lit("DIR"),
                    default: None,
                },
                help: Str::lit("Working dir."),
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
        let fmt: CmdId = sub(&mut s, ROOT_CMD, Str::lit("fmt"), Str::lit("Format files."));
        let _ = arg(
            &mut s,
            fmt,
            Str::lit("fmt_flag"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("fmt-flag"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Fmt local flag."),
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
        let mid: CmdId = sub(&mut s, ROOT_CMD, Str::lit("mid"), Str::lit("Mid command."));
        let _ = arg(
            &mut s,
            mid,
            Str::lit("mid_flag"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("mid-flag"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Mid flag."),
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
        let def1: CmdId = default_sub(&mut s, mid, Str::lit("Mid default."));
        let _ = arg(
            &mut s,
            def1,
            Str::lit("def1_flag"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("def1-flag"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Mid default flag."),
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
        let leaf: CmdId = sub(&mut s, mid, Str::lit("leaf"), Str::lit("Leaf command."));
        let _ = arg(
            &mut s,
            leaf,
            Str::lit("leaf_flag"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("leaf-flag"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Leaf flag."),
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
        let def2: CmdId = default_sub(&mut s, leaf, Str::lit("Leaf default."));
        let _ = arg(
            &mut s,
            def2,
            Str::lit("def2_flag"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("def2-flag"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Leaf default flag."),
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
        let root_long: Str = help(&s, ROOT_CMD, HelpLevel::Long);
        let root_all: Str = help(&s, ROOT_CMD, HelpLevel::All);
        assert!(root_long.contains("--root-flag") && root_long.contains("--def0-flag"));
        assert!(root_long.contains("-h, --help") && root_long.contains("-V, --version"));
        assert!(!root_long.contains("Global Options:"));
        assert!(root_all.contains("--root-secret") && root_all.contains("--def0-secret"));
        assert!(accepts_argv(
            &s,
            &vec![
                Str::lit("--root-flag"),
                Str::lit("--def0-flag"),
                Str::lit("--root-secret"),
                Str::lit("--def0-secret")
            ]
        ));
        let fmt_long: Str = help(&s, fmt, HelpLevel::Long);
        let fmt_all: Str = help(&s, fmt, HelpLevel::All);
        assert!(fmt_long.contains("--fmt-flag") && fmt_long.contains("Global Options:"));
        assert!(fmt_long.contains("--root-flag") && !fmt_long.contains("--def0-flag"));
        assert!(fmt_long.contains("-h, --help") && !fmt_long.contains("--version"));
        assert!(fmt_all.contains("--root-secret") && !fmt_all.contains("--def0-secret"));
        assert!(accepts_argv(
            &s,
            &vec![
                Str::lit("fmt"),
                Str::lit("--fmt-flag"),
                Str::lit("--root-flag"),
                Str::lit("--root-secret")
            ]
        ));
        assert!(accepts_argv(
            &s,
            &vec![
                Str::lit("--root-flag"),
                Str::lit("fmt"),
                Str::lit("--fmt-flag")
            ]
        ));
        assert!(!accepts_argv(
            &s,
            &vec![Str::lit("fmt"), Str::lit("--def0-flag")]
        ));
        assert!(!accepts_argv(
            &s,
            &vec![Str::lit("--def0-flag"), Str::lit("fmt")]
        ));
        assert!(!accepts_argv(
            &s,
            &vec![Str::lit("fmt"), Str::lit("--def0-secret")]
        ));
        let mid_long: Str = help(&s, mid, HelpLevel::Long);
        assert!(mid_long.contains("--mid-flag") && mid_long.contains("--def1-flag"));
        assert!(mid_long.contains("--root-flag") && !mid_long.contains("--def0-flag"));
        assert!(accepts_argv(
            &s,
            &vec![
                Str::lit("mid"),
                Str::lit("--root-flag"),
                Str::lit("--mid-flag"),
                Str::lit("--def1-flag")
            ]
        ));
        assert!(!accepts_argv(
            &s,
            &vec![Str::lit("mid"), Str::lit("--def0-flag")]
        ));
        let leaf_long: Str = help(&s, leaf, HelpLevel::Long);
        let leaf_all: Str = help(&s, leaf, HelpLevel::All);
        assert!(leaf_long.contains("--leaf-flag") && leaf_long.contains("--def2-flag"));
        assert!(leaf_long.contains("Global Options:"));
        assert!(leaf_long.contains("--root-flag") && leaf_long.contains("--mid-flag"));
        assert!(!leaf_long.contains("--def0-flag") && !leaf_long.contains("--def1-flag"));
        assert!(!leaf_all.contains("--def0-secret"));
        let rb = leaf_long.as_bytes();
        let p_root: u64 = rt::bytes::find(rb, 0, rb.len() as u64, b"--root-flag");
        let p_mid: u64 = rt::bytes::find(rb, 0, rb.len() as u64, b"--mid-flag");
        assert!(p_root < p_mid);
        assert!(accepts_argv(
            &s,
            &vec![
                Str::lit("mid"),
                Str::lit("leaf"),
                Str::lit("--root-flag"),
                Str::lit("--mid-flag"),
                Str::lit("--leaf-flag"),
                Str::lit("--def2-flag")
            ]
        ));
        assert!(!accepts_argv(
            &s,
            &vec![Str::lit("mid"), Str::lit("leaf"), Str::lit("--def0-flag")]
        ));
        assert!(!accepts_argv(
            &s,
            &vec![Str::lit("mid"), Str::lit("leaf"), Str::lit("--def1-flag")]
        ));
        let under: CmdId = sub(&mut s, def0, Str::lit("under"), Str::lit("Under default."));
        let _ = arg(
            &mut s,
            under,
            Str::lit("under_flag"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("under-flag"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Under local flag."),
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
        let under_long: Str = help(&s, under, HelpLevel::Long);
        let under_all: Str = help(&s, under, HelpLevel::All);
        assert!(under_long.contains("--under-flag") && under_long.contains("Global Options:"));
        assert!(under_long.contains("--root-flag") && under_long.contains("--def0-flag"));
        assert!(under_all.contains("--root-secret") && under_all.contains("--def0-secret"));
        assert!(accepts_argv(
            &s,
            &vec![
                Str::lit("."),
                Str::lit("under"),
                Str::lit("--root-flag"),
                Str::lit("--def0-flag"),
                Str::lit("--under-flag")
            ]
        ));
        assert!(accepts_argv(
            &s,
            &vec![
                Str::lit("."),
                Str::lit("under"),
                Str::lit("--root-secret"),
                Str::lit("--def0-secret")
            ]
        ));
        Ok(())
    });
}

#[test]
fn ancestor_option_outranks_child_default_sub_option_in_both_help_and_parser() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::lit("Root."));
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("mode"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("mode"),
                    value_name: Str::lit("VALUE"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    default: None,
                },
                help: Str::lit("Root mode value."),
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
        let child: CmdId = sub(&mut s, ROOT_CMD, Str::lit("child"), Str::lit("Child."));
        let child_def: CmdId = default_sub(&mut s, child, Str::lit("Child default."));
        let _ = arg(
            &mut s,
            child_def,
            Str::lit("mode"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("mode"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Default bool mode."),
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
        // Parser resolves child -> root -> child_def, so root's `--mode <VALUE>` wins.
        let m: Matches = matches(
            s.clone(),
            &vec![Str::lit("child"), Str::lit("--mode"), Str::lit("fast")],
        )?;
        assert!(texts(&m, ROOT_CMD, "mode") == vec![Str::lit("fast")]);
        assert!(texts(&m, child_def, "mode").is_empty());
        assert!(!accepts_argv(
            &s,
            &vec![Str::lit("child"), Str::lit("--mode")]
        ));
        let child_h: Str = help(&s, child, HelpLevel::Long);
        assert!(child_h.contains("Global Options:"));
        assert!(child_h.contains("--mode <VALUE>") && child_h.contains("Root mode value."));
        assert!(!child_h.contains("Default bool mode."));
        assert_eq!(count_substr(&child_h, "--mode"), 1);
        // Partial overlap: root `--mode <VALUE>` + default_sub `-m, --mode` keeps only `-m` on
        // the default row and never re-advertises `--mode` as both boolean and `<VALUE>`.
        let part: CmdId = sub(&mut s, ROOT_CMD, Str::lit("part"), Str::lit("Partial."));
        let part_def: CmdId = default_sub(&mut s, part, Str::lit("Partial default."));
        let _ = arg(
            &mut s,
            part_def,
            Str::lit("mode"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("m"),
                    long: Str::lit("mode"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Short default mode."),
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
        let mp_long: Matches = matches(
            s.clone(),
            &vec![Str::lit("part"), Str::lit("--mode"), Str::lit("strict")],
        )?;
        assert!(texts(&mp_long, ROOT_CMD, "mode") == vec![Str::lit("strict")]);
        assert!(texts(&mp_long, part_def, "mode").is_empty());
        let mp_short: Matches = matches(s.clone(), &vec![Str::lit("part"), Str::lit("-m")])?;
        assert_eq!(texts(&mp_short, part_def, "mode").len() as u64, 1);
        assert!(texts(&mp_short, ROOT_CMD, "mode").is_empty());
        let part_h: Str = help(&s, part, HelpLevel::All);
        assert!(part_h.contains("  -m  ") && part_h.contains("Short default mode."));
        assert!(!part_h.contains("-m, --mode"));
        assert!(part_h.contains("--mode <VALUE>") && part_h.contains("Root mode value."));
        assert_eq!(count_substr(&part_h, "--mode"), 1);
        // A flag declared directly on a subcommand still beats the ancestor.
        let direct: CmdId = sub(&mut s, ROOT_CMD, Str::lit("direct"), Str::lit("Direct."));
        let _ = arg(
            &mut s,
            direct,
            Str::lit("mode"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("mode"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Direct bool mode."),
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
        let md: Matches = matches(s.clone(), &vec![Str::lit("direct"), Str::lit("--mode")])?;
        assert_eq!(texts(&md, direct, "mode").len() as u64, 1);
        let direct_h: Str = help(&s, direct, HelpLevel::Long);
        assert!(direct_h.contains("Direct bool mode.") && !direct_h.contains("Root mode value."));
        Ok(())
    });
}

#[test]
fn hidden_default_action_option_does_not_trigger_help_all_tip_on_sibling_subcommand() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::lit("Root."));
        let def: CmdId = default_sub(&mut s, ROOT_CMD, Str::lit("Default."));
        let _ = arg(
            &mut s,
            def,
            Str::lit("secret"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("secret"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Hidden default flag."),
                hidden: true,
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
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let sub: CmdId = sub(&mut s, ROOT_CMD, Str::lit("fmt"), Str::lit("Fmt."));
        assert!(help(&s, ROOT_CMD, HelpLevel::Long).contains("--help-all"));
        let sub_long: Str = help(&s, sub, HelpLevel::Long);
        assert!(!sub_long.contains("--help-all"));
        assert!(!help(&s, sub, HelpLevel::All).contains("--secret"));
        Ok(())
    });
}

#[test]
fn chained_default_actions_show_all_default_options_on_root_and_inherit_into_nested_child_not_sibling()
 {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::lit("Root."));
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("color"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("color"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Root color."),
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
        let d1: CmdId = default_sub(&mut s, ROOT_CMD, Str::lit("D1."));
        let _ = arg(
            &mut s,
            d1,
            Str::lit("d1_flag"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("d1-flag"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("D1 flag."),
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
            d1,
            Str::lit("first"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::lit("FIRST"),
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
        let d2: CmdId = default_sub(&mut s, d1, Str::lit("D2."));
        let _ = arg(
            &mut s,
            d2,
            Str::lit("d2_flag"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("d2-flag"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("D2 flag."),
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
            d2,
            Str::lit("color"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("color"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("D2 color."),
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
            d2,
            Str::lit("second"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::lit("SECOND"),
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
        let sib: CmdId = sub(&mut s, ROOT_CMD, Str::lit("sib"), Str::lit("Sibling."));
        // On root, root's own `--color` outranks d2's `--color`.
        let root_h: Str = help(&s, ROOT_CMD, HelpLevel::Long);
        assert!(root_h.contains("--d1-flag") && root_h.contains("--d2-flag"));
        assert!(root_h.contains("Root color.") && !root_h.contains("D2 color."));
        assert_eq!(count_substr(&root_h, "--color"), 1);
        let m_root: Matches = matches(
            s.clone(),
            &vec![
                Str::lit("--color"),
                Str::lit("--d1-flag"),
                Str::lit("--d2-flag"),
            ],
        )?;
        assert_eq!(texts(&m_root, ROOT_CMD, "color").len() as u64, 1);
        assert!(texts(&m_root, d2, "color").is_empty());
        let sib_h: Str = help(&s, sib, HelpLevel::Long);
        assert!(sib_h.contains("Root color.") && !sib_h.contains("D2 color."));
        assert!(!sib_h.contains("--d1-flag") && !sib_h.contains("--d2-flag"));
        assert!(accepts_argv(
            &s,
            &vec![Str::lit("sib"), Str::lit("--color")]
        ));
        assert!(
            !accepts_argv(&s, &vec![Str::lit("sib"), Str::lit("--d1-flag")])
                && !accepts_argv(&s, &vec![Str::lit("sib"), Str::lit("--d2-flag")])
        );
        // Under d2, d2 is a closer ancestor than root so d2's `--color` wins.
        let deep: CmdId = sub(&mut s, d2, Str::lit("deep"), Str::lit("Deep child."));
        let deep_h: Str = help(&s, deep, HelpLevel::Long);
        assert!(deep_h.contains("Global Options:"));
        assert!(deep_h.contains("--d1-flag") && deep_h.contains("--d2-flag"));
        assert!(deep_h.contains("D2 color.") && !deep_h.contains("Root color."));
        let m_deep: Matches = matches(
            s.clone(),
            &vec![
                Str::lit("a"),
                Str::lit("b"),
                Str::lit("deep"),
                Str::lit("--color"),
                Str::lit("--d1-flag"),
                Str::lit("--d2-flag"),
            ],
        )?;
        assert_eq!(texts(&m_deep, d2, "color").len() as u64, 1);
        assert!(texts(&m_deep, ROOT_CMD, "color").is_empty());
        Ok(())
    });
}

#[test]
fn default_action_shadowing_h_help_v_and_version_suppresses_builtins_on_root_and_its_child_not_on_sibling()
 {
    rt::testing::check(|| {
        let mut s: Spec = with_version(root(Str::lit("app"), Str::lit("Root.")), "app 1.0");
        let def: CmdId = default_sub(&mut s, ROOT_CMD, Str::lit("Default."));
        let _ = arg(
            &mut s,
            def,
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
                help: Str::lit("Human output."),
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
            def,
            Str::lit("guide"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("guide"),
                    aliases: vec![Str::lit("--help")],
                    short: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Guide text."),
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
            def,
            Str::lit("verbose"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("V"),
                    long: Str::lit("verbose"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Verbose output."),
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
        let sib: CmdId = sub(&mut s, ROOT_CMD, Str::lit("sib"), Str::lit("Sibling."));
        let under: CmdId = sub(&mut s, def, Str::lit("under"), Str::lit("Under."));
        let root_h: Str = help(&s, ROOT_CMD, HelpLevel::Long);
        assert!(!root_h.contains("Print help"));
        assert!(!root_h.contains("-V, --version"));
        assert!(root_h.contains("      --version") && root_h.contains("Print version\n"));
        let sib_h: Str = help(&s, sib, HelpLevel::Long);
        assert!(sib_h.contains("-h, --help  Print help\n"));
        assert!(
            !sib_h.contains("--human")
                && !sib_h.contains("--guide")
                && !sib_h.contains("--verbose")
        );
        assert!(!sib_h.contains("Print version"));
        let under_h: Str = help(&s, under, HelpLevel::Long);
        assert!(!under_h.contains("Print help") && !under_h.contains("Print version"));
        assert!(
            under_h.contains("-h, --human")
                && under_h.contains("--guide, --help")
                && under_h.contains("-V, --verbose")
        );
        let _ = arg(
            &mut s,
            def,
            Str::lit("ver"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("ver"),
                    aliases: vec![Str::lit("--version")],
                    short: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Build info."),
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
        let root_h2: Str = help(&s, ROOT_CMD, HelpLevel::Long);
        assert!(!root_h2.contains("Print version") && root_h2.contains("--ver, --version"));
        let sib_h2: Str = help(&s, sib, HelpLevel::Long);
        assert!(sib_h2.contains("-h, --help  Print help\n") && !sib_h2.contains("--ver"));
        let under_h2: Str = help(&s, under, HelpLevel::Long);
        assert!(under_h2.contains("--ver, --version") && !under_h2.contains("Print version"));
        Ok(())
    });
}

#[test]
fn child_explicit_negate_does_not_hide_outer_direct_option_and_filtered_rows_handle_aliases_and_negate_fallback()
 {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::lit("Root."));
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("mode"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("m"),
                    long: Str::lit("mode"),
                    aliases: vec![Str::lit("style")],
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Root mode."),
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
            Str::lit("enc"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("enc"),
                    value_name: Str::lit("ENC"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    default: None,
                },
                opts: ArgOptions {
                    negate: vec![Str::lit("--no-enc")],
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
                help: Str::lit("Root encoding."),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        // Child's `opts.negate: ["--mode"]` must NOT strip `--mode` from root's direct `-m, --mode`.
        let c_neg: CmdId = sub(&mut s, ROOT_CMD, Str::lit("neg"), Str::lit("Neg."));
        let _ = arg(
            &mut s,
            c_neg,
            Str::lit("other"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("other"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                opts: ArgOptions {
                    negate: vec![Str::lit("--mode")],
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
                help: Str::lit("Child other."),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let m_neg: Matches = matches(s.clone(), &vec![Str::lit("neg"), Str::lit("--mode")])?;
        assert_eq!(texts(&m_neg, ROOT_CMD, "mode").len() as u64, 1);
        assert!(texts(&m_neg, c_neg, "other").is_empty());
        let neg_h: Str = help(&s, c_neg, HelpLevel::Long);
        assert!(neg_h.contains("-m, --mode, --style") && neg_h.contains("Root mode."));
        // Child claiming `--enc` leaves root's `--no-enc` fallback (without `<ENC>`), and child
        // claiming `--mode` filters root to `-m, --style`.
        let c_part: CmdId = sub(&mut s, ROOT_CMD, Str::lit("part"), Str::lit("Part."));
        let _ = arg(
            &mut s,
            c_part,
            Str::lit("enc"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("enc"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Child enc flag."),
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
            c_part,
            Str::lit("mode"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("mode"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Child mode."),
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
        let part_h: Str = help(&s, c_part, HelpLevel::Long);
        assert!(part_h.contains("-m, --style") && !part_h.contains("-m, --mode"));
        assert!(part_h.contains("--no-enc") && !part_h.contains("<ENC>"));
        assert!(accepts_argv(
            &s,
            &vec![Str::lit("part"), Str::lit("--no-enc"), Str::lit("--style")]
        ));
        Ok(())
    });
}

#[test]
fn exact_token_alias_precedence_builtin_owned_negate_fallback_and_short_only_negate_column() {
    rt::testing::check(|| {
        // Child explicit `negate: ["--quiet"]` beats root exact alias `--quiet`, and child
        // `-s <VAL>` consumes root exact alias `-safe`.
        let mut s: Spec = root(Str::lit("app"), Str::lit("Root."));
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("rq"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("rq"),
                    aliases: vec![Str::lit("--quiet")],
                    short: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Root quiet alias."),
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
            Str::lit("safe"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("safe"),
                    aliases: vec![Str::lit("-safe")],
                    short: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Root safe alias."),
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
        let run: CmdId = sub(&mut s, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        let _ = arg(
            &mut s,
            run,
            Str::lit("loud"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("loud"),
                    short: Str::new(),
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
                help: Str::lit("Child loud."),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = {
            let a = Attrs {
                role: ArgRole::Option {
                    short: Str::lit("s"),
                    long: Str::lit("scope"),
                    value_name: Str::lit("VAL"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    default: None,
                },
                help: Str::lit("Child scope."),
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
            arg(&mut s, run, Str::lit("scope"), Kind::Maybe, a)
        };
        let run_h: Str = help(&s, run, HelpLevel::Long);
        assert!(run_h.contains("--rq") && !run_h.contains("--quiet"));
        assert!(
            run_h.contains("      --safe  Root safe alias.\n") && !run_h.contains("--safe, -safe")
        );
        // Named subcommand `+i` shadows default-action exact alias `+i`.
        let mut sp: Spec = root(Str::lit("tool"), Str::lit("Tool."));
        let pdef: CmdId = default_sub(&mut sp, ROOT_CMD, Str::lit("Default."));
        let _ = arg(
            &mut sp,
            pdef,
            Str::lit("interactive"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("interactive"),
                    aliases: vec![Str::lit("+i")],
                    short: Str::new(),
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
        let _ = sub_aliased(
            &mut sp,
            ROOT_CMD,
            Str::lit("insert"),
            vec![Str::lit("+i")],
            Str::lit("Insert."),
        );
        let sp_h: Str = help(&sp, ROOT_CMD, HelpLevel::Long);
        assert!(sp_h.contains("insert, +i"));
        assert!(
            sp_h.contains("      --interactive  Interactive.\n")
                && !sp_h.contains("--interactive, +i")
        );
        // Root `--enc <ENC>` with `negate: ["--help"]` shadowed on `--enc` by child must NOT
        // fall back to advertising `--help` (owned by the built-in help option).
        let mut sb: Spec = root(Str::lit("app"), Str::lit("Root."));
        let _ = arg(
            &mut sb,
            ROOT_CMD,
            Str::lit("enc"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("enc"),
                    value_name: Str::lit("ENC"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    default: None,
                },
                opts: ArgOptions {
                    negate: vec![Str::lit("--help")],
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
                help: Str::lit("Root encoding."),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let bc: CmdId = sub(&mut sb, ROOT_CMD, Str::lit("sub"), Str::lit("Sub."));
        let _ = arg(
            &mut sb,
            bc,
            Str::lit("enc"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("enc"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Sub enc."),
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
        let bc_h: Str = help(&sb, bc, HelpLevel::Long);
        assert!(!bc_h.contains("Root encoding."));
        assert!(bc_h.contains("-h, --help  Print help\n"));
        // Short-only explicit negate fallback `-N` renders in the short column (2-space indent).
        let mut sn: Spec = root(Str::lit("app"), Str::lit("Root."));
        let _ = arg(
            &mut sn,
            ROOT_CMD,
            Str::lit("num"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("num"),
                    short: Str::new(),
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
                help: Str::lit("Root num."),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let nc: CmdId = sub(&mut sn, ROOT_CMD, Str::lit("sub"), Str::lit("Sub."));
        let _ = arg(
            &mut sn,
            nc,
            Str::lit("num"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("num"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Sub num."),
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
        let nc_h: Str = help(&sn, nc, HelpLevel::Long);
        assert!(nc_h.contains("  -N  Root num.\n") && !nc_h.contains("      -N"));
        assert!(accepts_argv(&sn, &vec![Str::lit("sub"), Str::lit("-N")]));
        // A degenerate spellingless named flag produces no blank row in help.
        let mut sl: Spec = root(Str::lit("app"), Str::lit("Root."));
        let _ = arg(
            &mut sl,
            ROOT_CMD,
            Str::lit("___"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::new(),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Spellingless."),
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
        let sl_h: Str = help(&sl, ROOT_CMD, HelpLevel::Long);
        assert!(!sl_h.contains("Spellingless.") && !sl_h.contains("      \n"));
        Ok(())
    });
}

#[test]
fn entered_default_action_help_required_default_usage_spelling_deep_about_error_tip_and_short_help()
{
    rt::testing::check(|| {
        // Entering `d2` via positionals (`app a b --help`) matches `app a b --color` (D2 wins).
        let mut s: Spec = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("color"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("color"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Root color."),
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
        let d1: CmdId = default_sub(&mut s, ROOT_CMD, Str::new());
        let _ = arg(
            &mut s,
            d1,
            Str::lit("first"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::lit("FIRST"),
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
        let d2: CmdId = default_sub(
            &mut s,
            d1,
            Str::lit("Deep default about.\n\nSecond paragraph."),
        );
        let _ = arg(
            &mut s,
            d2,
            Str::lit("color"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("color"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("D2 color."),
                short_help: false,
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
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            d2,
            Str::lit("second"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::lit("SECOND"),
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
        // Deep `cmd_about` fallback + `.Short` help at root vs entered `d2` (where long-only
        // D2 row is active and withheld, emitting the `--help` tier tip).
        let short_h: Str = help(&s, ROOT_CMD, HelpLevel::Short);
        assert!(short_h.contains("Deep default about.") && !short_h.contains("Second paragraph."));
        assert!(short_h.contains("Root color.") && !short_h.contains("D2 color."));
        let entered_short: Str = match 'try_7: {
            let _ = match matches(
                s.clone(),
                &vec![Str::lit("a"), Str::lit("b"), Str::lit("-h")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, code, .. }) => {
                assert_eq!(code, 0);
                message.clone()
            }
        };
        assert!(!entered_short.contains("D2 color.") && !entered_short.contains("Root color."));
        assert!(entered_short.contains("Run 'app --help' for the full reference.\n"));
        // `app a b --help` runs with `st.cmd = d2`, so D2's `--color` beats root's `--color`.
        let entered_help: Str = match 'try_8: {
            let _ = match matches(
                s.clone(),
                &vec![Str::lit("a"), Str::lit("b"), Str::lit("--help")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, code, .. }) => {
                assert_eq!(code, 0);
                message.clone()
            }
        };
        assert!(entered_help.contains("D2 color.") && !entered_help.contains("Root color."));
        let m_entered: Matches = matches(
            s.clone(),
            &vec![Str::lit("a"), Str::lit("b"), Str::lit("--color")],
        )?;
        assert_eq!(texts(&m_entered, d2, "color").len() as u64, 1);
        assert!(texts(&m_entered, ROOT_CMD, "color").is_empty());
        // Deep default-chain positional triggers `--` pass-through tip on unknown flag.
        let mut deep_pos: Spec = root(Str::lit("app"), Str::lit("Root."));
        let dp1: CmdId = default_sub(&mut deep_pos, ROOT_CMD, Str::new());
        let dp2: CmdId = default_sub(&mut deep_pos, dp1, Str::new());
        let _ = arg(
            &mut deep_pos,
            dp2,
            Str::lit("target"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::lit("TARGET"),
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
        let err_msg: Str = match 'try_9: {
            let _ = match matches(deep_pos, &vec![Str::lit("--bogus")]) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => message.clone(),
        };
        assert!(err_msg.contains("use '-- --bogus'"));
        // Partially shadowed required default option uses its effective spelling in Usage, Options, and errors.
        let mut su: Spec = root(Str::lit("app"), Str::lit("Root."));
        let _ = arg(
            &mut su,
            ROOT_CMD,
            Str::lit("mode"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("mode"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Root mode."),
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
        let sub: CmdId = sub(&mut su, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        let sdef: CmdId = default_sub(&mut su, sub, Str::new());
        let _ = arg(
            &mut su,
            sdef,
            Str::lit("mode"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("m"),
                    long: Str::lit("mode"),
                    value_name: Str::lit("VALUE"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    default: None,
                },
                help: Str::lit("Required short mode."),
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
        let su_h: Str = help(&su, sub, HelpLevel::Long);
        assert!(su_h.contains("Usage: app run [OPTIONS] -m <VALUE>\n"));
        assert!(su_h.contains("  -m <VALUE>  Required short mode.\n"));
        assert!(!su_h.contains("-m, --mode"));
        assert!(accepts_argv(
            &su,
            &vec![Str::lit("run"), Str::lit("-m"), Str::lit("val")]
        ));
        let su_missing: Str = match 'try_10: {
            let _ = match matches(su.clone(), &vec![Str::lit("run")]) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => message.clone(),
        };
        assert!(su_missing.contains("  -m <VALUE>\n") && !su_missing.contains("--mode <VALUE>"));
        let su_compact: Str = match 'try_11: {
            let _ = match matches(
                with_error_style(su.clone(), ErrorStyle::Compact(Str::lit("app"))),
                &vec![Str::lit("run")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => message.clone(),
        };
        assert!(su_compact.contains("-m <VALUE>") && !su_compact.contains("--mode <VALUE>"));
        let su_json: Str = match 'try_12: {
            let _ = match matches(
                with_error_style(su.clone(), ErrorStyle::Json),
                &vec![Str::lit("run")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => message.clone(),
        };
        assert!(su_json.contains("\"-m <VALUE>\"") && !su_json.contains("--mode <VALUE>"));
        // Reset-only `opts.negate` cannot satisfy a required option, so Usage never advertises it as
        // required; and Usage evaluates pre-operand required spellings at `base` even when `--help`
        // runs after entering a default child.
        let mut sr: Spec = root(Str::lit("app"), Str::lit("Root."));
        let _ = arg(
            &mut sr,
            ROOT_CMD,
            Str::lit("mode"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("mode"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Root mode flag."),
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
        let sr_def: CmdId = default_sub(&mut sr, ROOT_CMD, Str::new());
        let _ = arg(
            &mut sr,
            sr_def,
            Str::lit("mode"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("m"),
                    long: Str::lit("mode"),
                    value_name: Str::lit("VALUE"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    default: None,
                },
                help: Str::lit("Required mode value."),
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
            &mut sr,
            sr_def,
            Str::lit("file"),
            Kind::One,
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
        let sr_entered_help: Str = match 'try_13: {
            let _ = match matches(sr.clone(), &vec![Str::lit("f"), Str::lit("--help")]) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, code, .. }) => {
                assert_eq!(code, 0);
                message
            }
        };
        assert!(sr_entered_help.contains("Usage: app [OPTIONS] -m <VALUE> <FILE>\n"));
        assert!(accepts_argv(
            &sr,
            &vec![Str::lit("-m"), Str::lit("v"), Str::lit("f")]
        ));
        let mut snr: Spec = root(Str::lit("app"), Str::lit("Root."));
        let _ = arg(
            &mut snr,
            ROOT_CMD,
            Str::lit("mode"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("mode"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Root mode flag."),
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
        let snr_run: CmdId = self::sub(&mut snr, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        let snr_def: CmdId = default_sub(&mut snr, snr_run, Str::new());
        let _ = arg(
            &mut snr,
            snr_def,
            Str::lit("mode"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("mode"),
                    value_name: Str::lit("VALUE"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    default: None,
                },
                opts: ArgOptions {
                    negate: vec![Str::lit("--no-mode")],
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
                help: Str::lit("Required mode."),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let snr_h: Str = help(&snr, snr_run, HelpLevel::Long);
        assert!(
            snr_h.contains("Usage: app run [OPTIONS]\n")
                && !snr_h.contains("Usage: app run [OPTIONS] --no-mode")
        );
        Ok(())
    });
}

#[test]
fn default_missing_options_render_inline_only_syntax_in_help_usage_and_errors() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("backup"), Str::new());
        let comp = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("compress"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("c"),
                    long: Str::lit("compress"),
                    aliases: vec![Str::lit("+c")],
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                opts: ArgOptions {
                    default_missing: Str::lit("6"),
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
                help: Str::lit("Compress output."),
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
            Str::lit("paths"),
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
        let h = help(&s, ROOT_CMD, HelpLevel::Long);
        assert!(h.contains("Usage: backup [OPTIONS] --compress[=<COMPRESS>] [PATHS]...\n"));
        assert!(h.contains("  -c, --compress[=<COMPRESS>], +c  Compress output.\n"));
        assert!(!h.contains("--compress <COMPRESS>"));
        let inv = ParseError::InvalidValue {
            cmd: ROOT_CMD,
            arg: comp,
            flag: Str::lit("--compress"),
            raw: Str::lit("fast"),
            expected: Str::lit("u8"),
            detail: Str::new(),
        };
        assert!(
            render_error(&s, &inv, &ErrorStyle::Clap).contains("for '--compress[=<COMPRESS>]':")
        );
        assert!(
            render_error(&s, &inv, &ErrorStyle::Json)
                .contains("\"display\":\"--compress[=<COMPRESS>]\"")
        );
        let dup = ParseError::Duplicate {
            cmd: ROOT_CMD,
            arg: comp,
            flag: Str::lit("--compress"),
        };
        assert!(
            render_error(&s, &dup, &ErrorStyle::Clap)
                .contains("'--compress[=<COMPRESS>]' cannot be used")
        );
        let miss = ParseError::MissingRequired {
            cmd: ROOT_CMD,
            args: vec![comp],
        };
        assert_eq!(
            &*render_error(&s, &miss, &ErrorStyle::Compact(Str::new())),
            "missing required arguments: --compress[=<COMPRESS>]\n"
        );
        // Shadowing the long name falls back to short (no `=`) or bare exact alias syntax.
        let sub = sub(&mut s, ROOT_CMD, Str::lit("run"), Str::new());
        let _ = arg(
            &mut s,
            sub,
            Str::lit("compress"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("compress"),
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
        let sub_h = help(&s, sub, HelpLevel::Long);
        assert!(sub_h.contains("  -c[<COMPRESS>], +c  Compress output.\n"));
        let sub_miss = ParseError::MissingRequired {
            cmd: sub,
            args: vec![comp],
        };
        assert_eq!(
            &*render_error(&s, &sub_miss, &ErrorStyle::Compact(Str::new())),
            "missing required arguments: +c\n"
        );
        let mut short_only = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut short_only,
            ROOT_CMD,
            Str::lit("mode"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("mode"),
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
        let def = default_sub(&mut short_only, ROOT_CMD, Str::new());
        let _ = arg(
            &mut short_only,
            def,
            Str::lit("mode"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("m"),
                    long: Str::lit("mode"),
                    value_name: Str::lit("LVL"),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    default: None,
                },
                opts: ArgOptions {
                    default_missing: Str::lit("1"),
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
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        assert_eq!(
            &*usage(&short_only, ROOT_CMD),
            "Usage: app [OPTIONS] -m[<LVL>]"
        );
        assert!(help(&short_only, ROOT_CMD, HelpLevel::Long).contains("  -m[<LVL>]\n"));
        Ok(())
    });
}
