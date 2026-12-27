//! `std/cli/spec_tests.blood`.
use crate::*;

/// The sentence a rendered usage error opens with: `error: ` dropped and the block cut at its
/// blank line (the usage line and `--help` hint belong to [[cli.render_error]]).
pub(crate) fn head(text: &str) -> Str {
    let body: Str = if text.starts_with("error: ") {
        Str::from(&text[7..text.len()])
    } else {
        rt::owned(&text)
    };
    let parts: Pair = rt::text::split_once(&body, "\n\n").unwrap_or_else(|_| Pair {
        before: body.clone(),
        after: Str::new(),
    });
    parts.before
}

pub(crate) fn opt(short: &str) -> Attrs {
    Attrs {
        role: ArgRole::Option {
            short: rt::owned(&short),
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
    }
}

pub(crate) fn pos() -> Attrs {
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
    }
}

pub(crate) fn viewer() -> Spec {
    let mut s = root(Str::lit("viewer"), Str::lit("Shows a file."));
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("depth"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                short: Str::lit("d"),
                default: Some(Str::lit("1")),
                long: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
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
    let _ = arg(&mut s, ROOT_CMD, Str::lit("no_color"), Kind::Flag, opt(""));
    let _ = arg(&mut s, ROOT_CMD, Str::lit("path"), Kind::One, pos());
    let _ = arg(&mut s, ROOT_CMD, Str::lit("row"), Kind::Maybe, pos());
    let _ = arg(&mut s, ROOT_CMD, Str::lit("files"), Kind::Many, pos());
    s
}

#[test]
fn kebab_case_names() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("tool"), Str::new());
        let sub_id = sub(&mut s, ROOT_CMD, Str::lit("deck-live"), Str::new());
        assert!(s.find_child(ROOT_CMD, "deck-live") == Some(sub_id));
        let _ = arg(&mut s, ROOT_CMD, Str::lit("DeckLive"), Kind::Flag, opt(""));
        let _ = arg(&mut s, ROOT_CMD, Str::lit("no_color"), Kind::Flag, opt(""));
        let _ = arg(&mut s, ROOT_CMD, Str::lit("noColor"), Kind::One, opt(""));
        let _ = arg(&mut s, ROOT_CMD, Str::lit("path"), Kind::Flag, opt(""));
        let h = help(&s, ROOT_CMD, HelpLevel::Long);
        assert!(h.contains("--deck-live"));
        assert!(h.contains("--no-color <NOCOLOR>"));
        assert!(h.contains("--path"));
        Ok(())
    });
}

#[test]
fn options_positionals_and_defaults() {
    rt::testing::check(|| {
        let args: Vec<Str> = vec![
            Str::lit("a.txt"),
            Str::lit("-d"),
            Str::lit("3"),
            Str::lit("7"),
            Str::lit("x"),
            Str::lit("y"),
        ];
        let got = match 'try_1: {
            let m = match matches(viewer(), &args) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let depth = last(&texts(&m, ROOT_CMD, "depth"));
            let path = last(&texts(&m, ROOT_CMD, "path"));
            let row = last(&texts(&m, ROOT_CMD, "row"));
            let files = rt::text::join(&texts(&m, ROOT_CMD, "files"), ",");
            let color = texts(&m, ROOT_CMD, "no_color").len() as u64;
            Ok(rt::text(&[
                &depth, &" ", &path, &" ", &row, &" ", &files, &" ", &color,
            ]))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*got, "3 a.txt 7 x,y 0");
        let bare: Vec<Str> = vec![Str::lit("b.txt"), Str::lit("--no-color")];
        let defaulted = match 'try_2: {
            let m = match matches(viewer(), &bare) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(rt::text(&[
                &last(&texts(&m, ROOT_CMD, "depth")),
                &" ",
                &(texts(&m, ROOT_CMD, "no_color").len() as u64),
                &" ",
                &(texts(&m, ROOT_CMD, "files").len() as u64),
            ]))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*defaulted, "1 1 0");
        Ok(())
    });
}

#[test]
fn an_argument_the_command_does_not_declare_is_a_miss() {
    rt::testing::check(|| {
        let m = matches(
            viewer(),
            &vec![Str::lit("a.txt"), Str::lit("-d"), Str::lit("3")],
        )?;
        assert_eq!(texts(&m, ROOT_CMD, "nope").len() as u64, 0);
        assert_eq!(texts(&m, ROOT_CMD, "depth").len() as u64, 1);
        assert_eq!(
            &*head(&invalid(&m, ROOT_CMD, "nope", "deep", "a number", "").message),
            "'nope' is not an argument of 'viewer'"
        );
        Ok(())
    });
}

#[test]
fn a_command_id_from_another_spec_that_does_not_exist_here_reads_as_empty_and_zero() {
    rt::testing::check(|| {
        let m = matches(
            viewer(),
            &vec![Str::lit("-d"), Str::lit("3"), Str::lit("a.txt")],
        )?;
        let mut other = root(Str::lit("other"), Str::new());
        let foreign = sub(&mut other, ROOT_CMD, Str::lit("extra"), Str::lit("Extra."));
        assert!(texts(&m, ROOT_CMD, "depth") == vec![Str::lit("3")]);
        assert_eq!(count_hits(&m, ROOT_CMD, "depth"), 1);
        assert!(texts(&m, foreign, "depth").is_empty());
        assert_eq!(count_hits(&m, foreign, "depth"), 0);
        Ok(())
    });
}

#[test]
fn a_subcommand_is_chosen_by_name() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("app"), Str::new());
        let add = sub(&mut s, ROOT_CMD, Str::lit("add"), Str::lit("Adds one."));
        let rm = sub(&mut s, ROOT_CMD, Str::lit("rm"), Str::lit("Removes one."));
        let _ = arg(&mut s, rm, Str::lit("name"), Kind::One, pos());
        assert!(s.find_child(ROOT_CMD, "add") == Some(add));
        assert!(s.find_child(ROOT_CMD, "rm") == Some(rm));
        assert!(add != rm && add != ROOT_CMD && rm != ROOT_CMD);
        let args: Vec<Str> = vec![Str::lit("rm"), Str::lit("old")];
        let got = match 'try_3: {
            let m = match matches(s, &args) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            let c = chosen(&m, ROOT_CMD);
            Ok(rt::text(&[
                &cmd_name(&m, c),
                &" ",
                &last(&texts(&m, c, "name")),
                &" ",
                &is_default_cmd(&m, c),
            ]))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*got, "rm old false");
        Ok(())
    });
}

#[test]
fn a_command_has_one_default_action() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("notes"), Str::new());
        let sub_id = sub(&mut s, ROOT_CMD, Str::lit("new"), Str::lit("Writes one."));
        assert!(s.find_child(ROOT_CMD, "new") == Some(sub_id));
        assert_eq!(&*usage(&s, ROOT_CMD), "Usage: notes <COMMAND>");
        let first = default_sub(&mut s, ROOT_CMD, Str::lit("Opens notes."));
        let again = default_sub(&mut s, ROOT_CMD, Str::lit("ignored"));
        assert!(first != ROOT_CMD && first != sub_id);
        assert!(again == first);
        assert_eq!(s.cmds.len() as u64, 3);
        assert_eq!(&*usage(&s, ROOT_CMD), "Usage: notes [COMMAND]");
        assert!(help(&s, ROOT_CMD, HelpLevel::Long).starts_with("Opens notes.\n\n"));
        Ok(())
    });
}

#[test]
fn how_an_argument_is_written() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("viewer"), Str::new());
        let _ = arg(&mut s, ROOT_CMD, Str::lit("depth"), Kind::One, opt("d"));
        let _ = arg(&mut s, ROOT_CMD, Str::lit("no_color"), Kind::Flag, opt(""));
        let _ = arg(&mut s, ROOT_CMD, Str::lit("path"), Kind::One, pos());
        let _ = arg(&mut s, ROOT_CMD, Str::lit("row"), Kind::Maybe, pos());
        let _ = arg(&mut s, ROOT_CMD, Str::lit("files"), Kind::Many, pos());
        assert_eq!(
            &*usage(&s, ROOT_CMD),
            "Usage: viewer [OPTIONS] --depth <DEPTH> <PATH> [ROW] [FILES]..."
        );
        assert!(help(&s, ROOT_CMD, HelpLevel::Long).contains("      --no-color"));
        Ok(())
    });
}

#[test]
fn an_invalid_value_names_the_option() {
    rt::testing::check(|| {
        let args: Vec<Str> = vec![Str::lit("a.txt")];
        let got = match 'try_4: {
            let m = match matches(viewer(), &args) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(head(
                &invalid(&m, ROOT_CMD, "depth", "deep", "a number", "").message,
            ))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*got,
            "invalid value 'deep' for '--depth <DEPTH>': expected a number"
        );
        Ok(())
    });
}

#[test]
fn an_unknown_option_is_an_error() {
    rt::testing::check(|| {
        let args: Vec<Str> = vec![Str::lit("a.txt"), Str::lit("--wide")];
        let got = match 'try_6: {
            match matches(viewer(), &args) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            Ok(Str::lit("accepted"))
        } {
            Ok(v) => v,
            Err(Usage { message, code, .. }) => rt::text(&[
                &code,
                &" ",
                &(if code == 0 { message } else { head(&message) }),
            ]),
        };
        assert_eq!(&*got, "2 unexpected argument '--wide' found");
        Ok(())
    });
}

pub(crate) fn lens() -> Spec {
    let mut s = root(Str::lit("lens"), Str::new());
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
            help: Str::lit("The file to open"),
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
                default: Some(Str::lit("1")),
                long: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
            },
            help: Str::lit("How deep to expand"),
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
        Str::lit("no_color"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                short: Str::new(),
                long: Str::new(),
                aliases: Vec::new(),
                negatable: false,
                default: None,
            },
            help: Str::lit("Print without color"),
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

pub(crate) fn lens_error(line: &str) -> Str {
    let args: Vec<Str> = rt::text::split(line, " ");
    match 'try_7: {
        match matches(lens(), &args) {
            Ok(v) => v,
            Err(e) => break 'try_7 Err(e),
        };
        Ok(Str::lit("accepted"))
    } {
        Ok(v) => v,
        Err(Usage { message, .. }) => head(&message),
    }
}

#[test]
fn each_argv_mistake_has_its_own_message() {
    rt::testing::check(|| {
        assert_eq!(
            &*lens_error("-d 2"),
            "the following required arguments were not provided:\n  <PATH>"
        );
        assert_eq!(
            &*lens_error("a.txt b.txt"),
            "unexpected argument 'b.txt' found"
        );
        assert_eq!(&*lens_error("a.txt -x"), "unexpected argument '-x' found");
        assert_eq!(
            &*lens_error("a.txt -d"),
            "a value is required for '--depth <DEPTH>' but none was supplied"
        );
        assert_eq!(
            &*lens_error("a.txt -d 1 -d 2"),
            "the argument '--depth <DEPTH>' cannot be used multiple times"
        );
        assert_eq!(
            &*lens_error("a.txt --no-color=yes"),
            "unexpected value 'yes' for '--no-color' found; no more were expected"
        );
        assert_eq!(&*lens_error("a.txt --depth=2"), "accepted");
        Ok(())
    });
}

#[test]
fn help_lists_arguments_then_options() {
    rt::testing::check(|| {
        assert_eq!(
            &*help(&lens(), ROOT_CMD, HelpLevel::Long),
            "Usage: lens [OPTIONS] <PATH>\n\nArguments:\n  <PATH>  The file to open\n\nOptions:\n  -d, --depth <DEPTH>  How deep to expand [default: 1]\n      --no-color       Print without color\n  -h, --help           Print help\n"
        );
        Ok(())
    });
}

#[test]
fn help_pads_non_ascii_command_and_option_columns_by_unicode_display_width() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("app"), Str::new());
        let _ = sub(
            &mut s,
            ROOT_CMD,
            Str::lit("résumé"),
            Str::lit("Accented six-cell command"),
        );
        let _ = sub(
            &mut s,
            ROOT_CMD,
            Str::lit("编译"),
            Str::lit("Four-cell CJK command"),
        );
        let _ = sub(
            &mut s,
            ROOT_CMD,
            Str::lit("inspect"),
            Str::lit("Seven-cell ASCII command"),
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("cafe"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("é"),
                    long: Str::lit("café"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Accented option"),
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
            Str::lit("rocket"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("🚀"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Two-cell emoji option"),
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
        assert_eq!(
            &*help(&s, ROOT_CMD, HelpLevel::Long),
            "Usage: app [OPTIONS] <COMMAND>\n\nCommands:\n  résumé   Accented six-cell command\n  编译     Four-cell CJK command\n  inspect  Seven-cell ASCII command\n\nOptions:\n  -é, --café  Accented option\n      --🚀    Two-cell emoji option\n  -h, --help  Print help\n"
        );
        Ok(())
    });
}

#[test]
fn a_number_that_does_not_read_says_what_was_expected() {
    rt::testing::check(|| {
        let bad = match 'try_9: {
            match read_u64("12x") {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            Ok(Str::lit("read"))
        } {
            Ok(v) => v,
            Err(ValueError { expected, .. }) => expected.clone(),
        };
        assert_eq!(&*bad, "a number");
        let big = match 'try_11: {
            match read_u64("18446744073709551616") {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            Ok(Str::lit("read"))
        } {
            Ok(v) => v,
            Err(ValueError { expected, .. }) => expected,
        };
        assert_eq!(&*big, "a number at most 18446744073709551615");
        let ok: u64 = read_u64("42")?;
        assert_eq!(ok, 42);
        Ok(())
    });
}

pub(crate) fn notes() -> Spec {
    let mut s = root(Str::lit("notes"), Str::new());
    let open = default_sub(&mut s, ROOT_CMD, Str::lit("Opens notes."));
    let _ = arg(&mut s, open, Str::lit("folders"), Kind::Many, pos());
    let new = sub(&mut s, ROOT_CMD, Str::lit("new"), Str::lit("Writes one."));
    let _ = arg(&mut s, new, Str::lit("title"), Kind::One, pos());
    s
}

pub(crate) fn notes_run(line: &str, field: &str) -> Str {
    let args: Vec<Str> = if line == "" {
        Vec::new()
    } else {
        rt::text::split(line, " ")
    };
    match 'try_12: {
        let m = match matches(notes(), &args) {
            Ok(v) => v,
            Err(e) => break 'try_12 Err(e),
        };
        let c = chosen(&m, ROOT_CMD);
        Ok(rt::text(&[
            &usage(&m.spec, c),
            &"|",
            &is_default_cmd(&m, c),
            &"|",
            &last(&texts(&m, c, field)),
        ]))
    } {
        Ok(v) => v,
        Err(Usage { message, .. }) => head(&message),
    }
}

#[test]
fn no_subcommand_name_runs_the_default_action() {
    rt::testing::check(|| {
        assert_eq!(
            &*notes_run("", "folders"),
            "Usage: notes [FOLDERS]...\n       notes <COMMAND>|true|"
        );
        assert_eq!(
            &*notes_run("work home", "folders"),
            "Usage: notes [FOLDERS]...\n       notes <COMMAND>|true|home"
        );
        assert_eq!(
            &*notes_run("new Plans", "title"),
            "Usage: notes new <TITLE>|false|Plans"
        );
        Ok(())
    });
}

#[test]
fn the_default_action_is_shown_as_its_parent() {
    rt::testing::check(|| {
        let mut s = notes();
        let open_id = default_sub(&mut s, ROOT_CMD, Str::new());
        let Some(new_id) = s.find_child(ROOT_CMD, "new") else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(
            &*usage(&s, ROOT_CMD),
            "Usage: notes [FOLDERS]...\n       notes <COMMAND>"
        );
        assert_eq!(
            &*usage(&s, open_id),
            "Usage: notes [FOLDERS]...\n       notes <COMMAND>"
        );
        assert_eq!(&*usage(&s, new_id), "Usage: notes new <TITLE>");
        Ok(())
    });
}

#[test]
fn a_default_action_s_operands_and_the_command_take_separate_usage_lines() {
    rt::testing::check(|| {
        assert!(
            help(&notes(), ROOT_CMD, HelpLevel::Long)
                .contains("Usage: notes [FOLDERS]...\n       notes <COMMAND>\n\n")
        );
        Ok(())
    });
}

/// The exit code `matches` fails with for `line` under `lens`, or 9 when it matched.
pub(crate) fn lens_code(line: &str) -> u8 {
    let args: Vec<Str> = rt::text::split(line, " ");
    match 'try_13: {
        match matches(lens(), &args) {
            Ok(v) => v,
            Err(e) => break 'try_13 Err(e),
        };
        Ok(9)
    } {
        Ok(v) => v,
        Err(Usage { code, .. }) => code,
    }
}

#[test]
fn help_exits_0_and_a_mistake_exits_2() {
    rt::testing::check(|| {
        assert_eq!(lens_code("--help"), 0);
        assert_eq!(lens_code("-h"), 0);
        assert_eq!(lens_code("a.txt -h"), 0);
        assert_eq!(lens_code("a.txt --wide"), 2);
        assert_eq!(lens_code("a.txt"), 9);
        Ok(())
    });
}

#[test]
fn a_repeated_option_keeps_every_value_in_order() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("tag"), Str::new());
        let _ = arg(&mut s, ROOT_CMD, Str::lit("tag"), Kind::Many, opt("t"));
        let args: Vec<Str> = vec![
            Str::lit("-t"),
            Str::lit("a"),
            Str::lit("--tag"),
            Str::lit("b"),
            Str::lit("-tc"),
        ];
        let got = match 'try_14: {
            Ok(rt::text::join(
                &texts(
                    &(match matches(s, &args) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    }),
                    ROOT_CMD,
                    "tag",
                ),
                ",",
            ))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*got, "a,b,c");
        let none: Vec<Str> = Vec::new();
        assert_eq!(&*last(&none), "");
        Ok(())
    });
}

#[test]
fn i64_value_read_parses_signed_values_and_reports_malformed_and_overflow() {
    rt::testing::check(|| {
        let neg: i64 = <i64 as Value>::read(vec![Str::lit("-17")]).unwrap_or(0);
        assert_eq!(neg, 0 - 17);
        let bad = match 'try_16: {
            match <i64 as Value>::read(vec![Str::lit("12x")]) {
                Ok(v) => v,
                Err(e) => break 'try_16 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(ValueError { expected, .. }) => expected.clone(),
        };
        assert_eq!(&*bad, "a whole number");
        let over = match 'try_18: {
            match <i64 as Value>::read(vec![Str::lit("-9223372036854775809")]) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(ValueError { expected, .. }) => expected,
        };
        assert_eq!(
            &*over,
            "a number from -9223372036854775808 to 9223372036854775807"
        );
        Ok(())
    });
}

#[test]
fn show_renders_help_verbatim_and_wraps_errors_with_usage() {
    rt::testing::check(|| {
        let page: Usage = Usage {
            message: Str::lit("Help text"),
            usage: Str::lit("Usage: x"),
            code: 0,
            kind: UsageKind::Help(HelpLevel::Short),
        };
        assert_eq!(&*show(page), "Help text");
        let refused: Usage = match 'try_19: {
            let _ = match matches(root(Str::lit("x"), Str::new()), &vec![Str::lit("--bogus")]) {
                Ok(v) => v,
                Err(e) => break 'try_19 Err(e),
            };
            Ok(refuse(Str::lit("bad")))
        } {
            Ok(v) => v,
            Err(u) => u,
        };
        assert_eq!(
            &*show(refused),
            "error: unexpected argument '--bogus' found\n\nUsage: x\n\nFor more information, try '--help'.\n"
        );
        Ok(())
    });
}

#[test]
fn non_ascii_short_flags_report_a_clean_usage_error_instead_of_a_utf_8_boundary_trap() {
    rt::testing::check(|| {
        assert_eq!(lens_code("-é"), 2);
        assert_eq!(lens_code("-🔥"), 2);
        let msg1 = match 'try_21: {
            let _ = match matches(lens(), &vec![Str::lit("-é")]) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*msg1, "unexpected argument '-é' found");
        let mut s = root(Str::lit("tag"), Str::new());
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
        let _ = arg(&mut s, ROOT_CMD, Str::lit("tag"), Kind::Many, opt("t"));
        let msg2 = match 'try_23: {
            let _ = match matches(s.clone(), &vec![Str::lit("-vé")]) {
                Ok(v) => v,
                Err(e) => break 'try_23 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*msg2, "unexpected argument '-é' found");
        let got = match 'try_24: {
            Ok(rt::text::join(
                &texts(
                    &(match matches(s, &vec![Str::lit("-té")]) {
                        Ok(v) => v,
                        Err(e) => break 'try_24 Err(e),
                    }),
                    ROOT_CMD,
                    "tag",
                ),
                ",",
            ))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*got, "é");
        Ok(())
    });
}

#[test]
fn count_hits_and_saturating_count_u8_u16_u32_handle_absent_repeated_and_255_hits() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("rg"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("unrestricted"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Count {
                    short: Str::lit("u"),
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
        let mut args: Vec<Str> = Vec::new();
        for _ in 0u64..300 {
            args.push(Str::lit("-u"));
        }
        args.push(Str::lit("-vv"));
        args.push(Str::lit("--verbose"));
        let m = matches(s, &args)?;
        assert_eq!(count_hits(&m, ROOT_CMD, "unrestricted"), 300);
        assert_eq!(count_u8(&m, ROOT_CMD, "unrestricted"), 255);
        assert_eq!(count_u16(&m, ROOT_CMD, "unrestricted"), 300);
        assert_eq!(count_u32(&m, ROOT_CMD, "unrestricted"), 300);
        assert_eq!(count_hits(&m, ROOT_CMD, "verbose"), 3);
        assert_eq!(count_u8(&m, ROOT_CMD, "verbose"), 3);
        assert_eq!(count_hits(&m, ROOT_CMD, "missing"), 0);
        assert_eq!(count_u8(&m, ROOT_CMD, "missing"), 0);
        assert_eq!(count_u16(&m, ROOT_CMD, "missing"), 0);
        assert_eq!(count_u32(&m, ROOT_CMD, "missing"), 0);
        Ok(())
    });
}

#[test]
fn negatable_hand_built_spec_ignores_no_long_names_and_formats_help() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("tool"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("heading"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("H"),
                    negatable: true,
                    long: Str::new(),
                    aliases: Vec::new(),
                    default: None,
                },
                help: Str::lit("Show heading"),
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
            Str::lit("no_color"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    negatable: true,
                    short: Str::new(),
                    long: Str::new(),
                    aliases: Vec::new(),
                    default: None,
                },
                help: Str::lit("Already negated"),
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
                    value_name: Str::lit("NUM"),
                    short: Str::new(),
                    long: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    default: None,
                },
                help: Str::lit("Max depth"),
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
        assert!(h.contains("  -H, --[no-]heading  Show heading\n"));
        assert!(h.contains("      --no-color      Already negated\n"));
        assert!(h.contains("      --depth <NUM>   Max depth\n"));
        let bad_no_no = match 'try_27: {
            let _ = match matches(
                s.clone(),
                &vec![
                    Str::lit("--depth"),
                    Str::lit("1"),
                    Str::lit("--no-no-color"),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_27 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*bad_no_no, "unexpected argument '--no-no-color' found");
        let bad_no_depth = match 'try_29: {
            let _ = match matches(s.clone(), &vec![Str::lit("--no-depth")]) {
                Ok(v) => v,
                Err(e) => break 'try_29 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*bad_no_depth, "unexpected argument '--no-depth' found");
        let bad_val = match 'try_31: {
            let _ = match matches(
                s,
                &vec![
                    Str::lit("--depth"),
                    Str::lit("1"),
                    Str::lit("--no-heading=yes"),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_31 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*bad_val,
            "unexpected value 'yes' for '--no-heading' found; no more were expected"
        );
        Ok(())
    });
}

#[test]
fn parent_shadowing_h_suppresses_h_in_child_subcommand_help() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("du"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("human"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("h"),
                    long: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Human sizes"),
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
        let sub_id = sub(&mut s, ROOT_CMD, Str::lit("scan"), Str::lit("Scan a tree"));
        let _ = arg(
            &mut s,
            sub_id,
            Str::lit("fast"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("f"),
                    long: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Fast pass"),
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
        let root_h = help(&s, ROOT_CMD, HelpLevel::Long);
        assert!(
            root_h.contains("-h, --human")
                && root_h.contains("      --help   Print help")
                && !root_h.contains("-h, --help")
        );
        let sub_h = help(&s, sub_id, HelpLevel::Long);
        assert!(sub_h.contains("      --help  Print help") && !sub_h.contains("-h, --help"));
        let m = matches(s, &vec![Str::lit("scan"), Str::lit("-h"), Str::lit("-f")])?;
        assert!(count_hits(&m, ROOT_CMD, "human") == 1 && count_hits(&m, sub_id, "fast") == 1);
        Ok(())
    });
}

#[test]
fn read_u64_and_i64_value_read_handle_leading_plus_overflow_zeros_and_strict_whitespace() {
    rt::testing::check(|| {
        assert_eq!(read_u64("+0")?, 0);
        assert_eq!(read_u64("+1")?, 1);
        assert_eq!(read_u64("+42")?, 42);
        assert_eq!(read_u64("+18446744073709551615")?, u64::MAX);
        assert_eq!(read_u64("00000000000000000000000042")?, 42);
        assert_eq!(read_u64("+00000000000000000000000042")?, 42);
        for &bad_u in [
            "", "+", "++1", "+-1", "-+1", "-0", "-1", " 5", "5 ", "\t5", "1_0", "0x10", "1.5",
        ]
        .iter()
        {
            let exp = match 'try_34: {
                let _ = match read_u64(bad_u) {
                    Ok(v) => v,
                    Err(e) => break 'try_34 Err(e),
                };
                Ok(Str::lit("ok"))
            } {
                Ok(v) => v,
                Err(ValueError { expected, .. }) => expected,
            };
            assert_eq!(&*exp, "a number");
        }
        for &over_u in [
            "18446744073709551616",
            "+18446744073709551616",
            "99999999999999999999999",
            "+99999999999999999999999",
        ]
        .iter()
        {
            let exp = match 'try_37: {
                let _ = match read_u64(over_u) {
                    Ok(v) => v,
                    Err(e) => break 'try_37 Err(e),
                };
                Ok(Str::lit("ok"))
            } {
                Ok(v) => v,
                Err(ValueError { expected, .. }) => expected,
            };
            assert_eq!(&*exp, "a number at most 18446744073709551615");
        }
        assert_eq!(<i64 as Value>::read(vec![Str::lit("-0")])?, 0);
        assert_eq!(<i64 as Value>::read(vec![Str::lit("+0")])?, 0);
        assert_eq!(<i64 as Value>::read(vec![Str::lit("+42")])?, 42);
        assert_eq!(
            <i64 as Value>::read(vec![Str::lit("+9223372036854775807")])?,
            i64::MAX
        );
        for &bad_i in ["", "+", "-", "++1", "--1", "+-1", " -5", "-5 "].iter() {
            let exp = match 'try_40: {
                let _ = match <i64 as Value>::read(vec![rt::owned(&bad_i)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                };
                Ok(Str::lit("ok"))
            } {
                Ok(v) => v,
                Err(ValueError { expected, .. }) => expected,
            };
            assert_eq!(&*exp, "a whole number");
        }
        for &over_i in [
            "9223372036854775808",
            "+9223372036854775808",
            "-9223372036854775809",
            "99999999999999999999999",
            "-99999999999999999999999",
        ]
        .iter()
        {
            let exp = match 'try_43: {
                let _ = match <i64 as Value>::read(vec![rt::owned(&over_i)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_43 Err(e),
                };
                Ok(Str::lit("ok"))
            } {
                Ok(v) => v,
                Err(ValueError { expected, .. }) => expected,
            };
            assert_eq!(
                &*exp,
                "a number from -9223372036854775808 to 9223372036854775807"
            );
        }
        Ok(())
    });
}

#[test]
fn double_dash_literal_boundary_is_recorded_on_positional_hits_and_raw_operands() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("diff"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("unified"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("u"),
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
        let _ = arg(&mut s, ROOT_CMD, Str::lit("files"), Kind::Many, pos());
        let m = matches(
            s,
            &vec![
                Str::lit("-u"),
                Str::lit("-"),
                Str::lit("a.txt"),
                Str::lit("--"),
                Str::lit("-"),
                Str::lit("--"),
                Str::lit("-u"),
            ],
        )?;
        let ops = raw_operands(&m, ROOT_CMD, "files");
        assert_eq!(ops.len() as u64, 5);
        assert!(
            ops[0]
                == (RawOperand {
                    path: rt::OsPath::from_str("-"),
                    after_double_dash: false
                })
                && ops[0].is_stdin()
        );
        assert!(
            ops[1]
                == (RawOperand {
                    path: rt::OsPath::from_str("a.txt"),
                    after_double_dash: false
                })
                && !ops[1].is_stdin()
        );
        assert!(
            ops[2]
                == (RawOperand {
                    path: rt::OsPath::from_str("-"),
                    after_double_dash: true
                })
                && !ops[2].is_stdin()
        );
        assert!(
            ops[3]
                == (RawOperand {
                    path: rt::OsPath::from_str("--"),
                    after_double_dash: true
                })
        );
        assert!(
            ops[4]
                == (RawOperand {
                    path: rt::OsPath::from_str("-u"),
                    after_double_dash: true
                })
        );
        assert!(!positional_after_dd(&m, 0));
        assert!(!positional_after_dd(&m, 1));
        assert!(positional_after_dd(&m, 2));
        assert!(positional_after_dd(&m, 3));
        assert!(positional_after_dd(&m, 4));
        assert!(!positional_after_dd(&m, 5));
        assert!(
            raw_operand(&m, ROOT_CMD, "files")
                == (Some(RawOperand {
                    path: rt::OsPath::from_str("-u"),
                    after_double_dash: true
                }))
        );
        assert!(
            raw_operand_one(&m, ROOT_CMD, "files")
                == (RawOperand {
                    path: rt::OsPath::from_str("-u"),
                    after_double_dash: true
                })
        );
        assert!(matches!(raw_operand(&m, ROOT_CMD, "missing"), None));
        Ok(())
    });
}

#[test]
fn multi_arity_pair_arity_3_and_single_pair_options_parse_group_format_help_and_reject_short_counts()
 {
    rt::testing::check(|| {
        let mut s = root(Str::lit("bjq"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("arg"),
            Kind::Many,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("a"),
                    long: Str::lit("arg"),
                    arity: 2,
                    value_name: Str::lit("NAME VALUE"),
                    aliases: Vec::new(),
                    last_wins: false,
                    default: None,
                },
                help: Str::lit("Bind string variable"),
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
            Str::lit("triple"),
            Kind::Many,
            Attrs {
                role: ArgRole::Option {
                    arity: 3,
                    value_name: Str::lit("A B C"),
                    short: Str::new(),
                    long: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    default: None,
                },
                help: Str::lit("Three tokens"),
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
            Str::lit("one_pair"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    arity: 2,
                    short: Str::new(),
                    long: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    value_name: Str::new(),
                    default: None,
                },
                help: Str::lit("Single pair"),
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
        assert!(h.contains("  -a, --arg <NAME> <VALUE>              Bind string variable\n"));
        assert!(h.contains("      --triple <A> <B> <C>              Three tokens\n"));
        assert!(h.contains("      --one-pair <ONE_PAIR> <ONE_PAIR>  Single pair\n"));
        let m = matches(
            s.clone(),
            &vec![
                Str::lit("--arg"),
                Str::lit("k1"),
                Str::lit("-1"),
                Str::lit("-a"),
                Str::lit("k2"),
                Str::lit("--"),
                Str::lit("--arg=k3"),
                Str::lit("v3"),
                Str::lit("-ak4"),
                Str::lit("v4"),
                Str::lit("--triple"),
                Str::lit("x"),
                Str::lit("y"),
                Str::lit("z"),
                Str::lit("--one-pair"),
                Str::lit("p"),
                Str::lit("q"),
            ],
        )?;
        let ps = pairs(&m, ROOT_CMD, "arg");
        assert_eq!(ps.len() as u64, 4);
        assert!(ps[0].0 == "k1" && ps[0].1 == "-1");
        assert!(ps[1].0 == "k2" && ps[1].1 == "--");
        assert!(ps[2].0 == "k3" && ps[2].1 == "v3");
        assert!(ps[3].0 == "k4" && ps[3].1 == "v4");
        assert_eq!(count_hits(&m, ROOT_CMD, "arg"), 4);
        assert!(
            texts(&m, ROOT_CMD, "arg")
                == vec![
                    Str::lit("k1"),
                    Str::lit("-1"),
                    Str::lit("k2"),
                    Str::lit("--"),
                    Str::lit("k3"),
                    Str::lit("v3"),
                    Str::lit("k4"),
                    Str::lit("v4")
                ]
        );
        assert!(
            groups(&m, ROOT_CMD, "triple")
                == vec![vec![Str::lit("x"), Str::lit("y"), Str::lit("z")]]
        );
        assert!(
            group(&m, ROOT_CMD, "triple")
                == Some(vec![Str::lit("x"), Str::lit("y"), Str::lit("z")])
        );
        assert!(pair(&m, ROOT_CMD, "one_pair") == Some((Str::lit("p"), Str::lit("q"))));
        let miss0 = match 'try_45: {
            let _ = match matches(s.clone(), &vec![Str::lit("--arg")]) {
                Ok(v) => v,
                Err(e) => break 'try_45 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*miss0,
            "2 values are required for '--arg <NAME> <VALUE>' but none were supplied"
        );
        let miss1 = match 'try_47: {
            let _ = match matches(s.clone(), &vec![Str::lit("--arg"), Str::lit("only_k")]) {
                Ok(v) => v,
                Err(e) => break 'try_47 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*miss1,
            "2 values are required for '--arg <NAME> <VALUE>' but only 1 was supplied"
        );
        let miss2 = match 'try_49: {
            let _ = match matches(
                s.clone(),
                &vec![Str::lit("--triple"), Str::lit("a"), Str::lit("b")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_49 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*miss2,
            "3 values are required for '--triple <A> <B> <C>' but only 2 were supplied"
        );
        let dup = match 'try_51: {
            let _ = match matches(
                s,
                &vec![
                    Str::lit("--one-pair"),
                    Str::lit("a"),
                    Str::lit("b"),
                    Str::lit("--one-pair"),
                    Str::lit("c"),
                    Str::lit("d"),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_51 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*dup,
            "the argument '--one-pair <ONE_PAIR> <ONE_PAIR>' cannot be used multiple times"
        );
        Ok(())
    });
}

/// A hand-built command whose option and flag answer to extra long names.
pub(crate) fn aliased() -> Spec {
    let mut s = root(Str::lit("aliased"), Str::new());
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("depth"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                short: Str::lit("d"),
                aliases: vec![Str::lit("max-depth"), Str::lit("md")],
                long: Str::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
            },
            help: Str::lit("How deep"),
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
        Str::lit("page"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                aliases: vec![Str::lit("pager")],
                negatable: true,
                short: Str::new(),
                long: Str::new(),
                default: None,
            },
            help: Str::lit("Page it"),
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
fn an_option_and_a_flag_answer_to_every_alias_in_their_argrole() {
    rt::testing::check(|| {
        let primary = matches(aliased(), &vec![Str::lit("--depth"), Str::lit("2")])?;
        assert_eq!(&*last(&texts(&primary, ROOT_CMD, "depth")), "2");
        let alias = matches(aliased(), &vec![Str::lit("--max-depth"), Str::lit("3")])?;
        assert_eq!(&*last(&texts(&alias, ROOT_CMD, "depth")), "3");
        let equals = matches(aliased(), &vec![Str::lit("--md=4")])?;
        assert_eq!(&*last(&texts(&equals, ROOT_CMD, "depth")), "4");
        let flag_alias = matches(
            aliased(),
            &vec![Str::lit("--pager"), Str::lit("--depth"), Str::lit("1")],
        )?;
        assert_eq!(
            &*rt::text::join(&texts(&flag_alias, ROOT_CMD, "page"), ","),
            "true"
        );
        let negated_alias = matches(
            aliased(),
            &vec![Str::lit("--no-pager"), Str::lit("--depth"), Str::lit("1")],
        )?;
        assert_eq!(
            &*rt::text::join(&texts(&negated_alias, ROOT_CMD, "page"), ","),
            "false"
        );
        let not_negatable = match 'try_53: {
            let _ = match matches(aliased(), &vec![Str::lit("--no-md")]) {
                Ok(v) => v,
                Err(e) => break 'try_53 Err(e),
            };
            Ok(Str::lit("accepted"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*not_negatable, "unexpected argument '--no-md' found");
        let twice = match 'try_55: {
            let _ = match matches(
                aliased(),
                &vec![
                    Str::lit("--depth"),
                    Str::lit("1"),
                    Str::lit("--max-depth"),
                    Str::lit("2"),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_55 Err(e),
            };
            Ok(Str::lit("accepted"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*twice,
            "the argument '--depth <DEPTH>' cannot be used multiple times"
        );
        Ok(())
    });
}

#[test]
fn usage_and_errors_keep_the_primary_name_while_help_lists_every_alias() {
    rt::testing::check(|| {
        let s = aliased();
        assert_eq!(
            &*usage(&s, ROOT_CMD),
            "Usage: aliased [OPTIONS] --depth <DEPTH>"
        );
        assert_eq!(
            &*help(&s, ROOT_CMD, HelpLevel::Long),
            "Usage: aliased [OPTIONS] --depth <DEPTH>\n\nOptions:\n  -d, --depth, --max-depth, --md <DEPTH>  How deep\n      --[no-]page, --[no-]pager           Page it\n  -h, --help                              Print help\n"
        );
        let bad = matches(aliased(), &vec![Str::lit("--md"), Str::lit("deep")])?;
        assert_eq!(
            &*head(&invalid(&bad, ROOT_CMD, "depth", "deep", "a number", "").message),
            "invalid value 'deep' for '--depth <DEPTH>': expected a number"
        );
        Ok(())
    });
}

#[test]
fn sub_aliased_enters_a_command_by_any_of_its_names_and_lists_them_in_help() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("remote"), Str::new());
        let get = sub_aliased(
            &mut s,
            ROOT_CMD,
            Str::lit("get"),
            vec![Str::lit("info"), Str::lit("show")],
            Str::lit("Show one"),
        );
        let _ = arg(&mut s, get, Str::lit("key"), Kind::One, pos());
        let del = sub(&mut s, ROOT_CMD, Str::lit("delete"), Str::lit("Remove one"));
        let _ = arg(&mut s, del, Str::lit("key"), Kind::One, pos());
        assert!(s.find_child(ROOT_CMD, "info") == Some(get));
        assert!(s.find_child(ROOT_CMD, "show") == Some(get));
        assert!(matches!(s.find_child(ROOT_CMD, "nope"), None));
        let m = matches(s.clone(), &vec![Str::lit("show"), Str::lit("app.main")])?;
        let c = chosen(&m, ROOT_CMD);
        assert_eq!(&*cmd_name(&m, c), "get");
        assert_eq!(&*last(&texts(&m, c, "key")), "app.main");
        assert_eq!(
            &*help(&s, ROOT_CMD, HelpLevel::Long),
            "Usage: remote <COMMAND>\n\nCommands:\n  get, info, show  Show one\n  delete           Remove one\n\nOptions:\n  -h, --help  Print help\n"
        );
        Ok(())
    });
}

// ── std.cli v2 Phase 1: typed handles, v2 matcher keys, generic Value impls ─────────────
#[test]
fn kebab_name_is_acronym_aware() {
    rt::testing::check(|| {
        assert_eq!(&*cli_kebab("HTTPServer"), "http-server");
        assert_eq!(&*kebab_name("noColor"), "no-color");
        assert_eq!(&*kebab_name("no_color"), "no-color");
        assert_eq!(&*kebab_name("Utf16Be"), "utf16-be");
        assert_eq!(&*kebab_name("IOError"), "io-error");
        assert_eq!(&*kebab_name("max_count"), "max-count");
        assert_eq!(&*kebab_name("u8"), "u8");
        assert_eq!(&*kebab_name("enableHTTP2"), "enable-http2");
        Ok(())
    });
}

#[test]
fn kebab_name_passes_non_ascii_scalars_through_instead_of_trapping() {
    rt::testing::check(|| {
        assert_eq!(&*kebab_name("café"), "café");
        assert_eq!(&*kebab_name("caféHTTP"), "café-http");
        assert_eq!(&*kebab_name("HTTPRéponse"), "http-réponse");
        assert_eq!(&*kebab_name("naïve_name"), "naïve-name");
        assert_eq!(&*kebab_name("straße"), "straße");
        Ok(())
    });
}

pub(crate) fn cli_kebab(name: &str) -> Str {
    kebab_name(name)
}

#[test]
fn typed_arena_handles_root_command_ids_and_arg_lookup() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("tool"), Str::new());
        let depth = arg(&mut s, ROOT_CMD, Str::lit("depth"), Kind::One, opt("d"));
        let quiet = arg(&mut s, ROOT_CMD, Str::lit("quiet"), Kind::Flag, opt(""));
        let scan = sub(&mut s, ROOT_CMD, Str::lit("scan"), Str::lit("Scan."));
        assert!(s.find_arg(ROOT_CMD, "depth") == Some(depth));
        assert!(depth == depth);
        assert!(depth != quiet);
        assert!(matches!(s.find_arg(ROOT_CMD, "missing"), None));
        assert!(s.find_child(ROOT_CMD, "scan") == Some(scan));
        assert!(scan != ROOT_CMD);
        assert!(matches!(s.find_child(ROOT_CMD, "missing"), None));
        Ok(())
    });
}

#[test]
fn spec_find_option_accepts_complete_long_s_and_exact_token_aliases_and_rejects_bare_names() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("tool"), Str::new());
        let output = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("output"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("o"),
                    long: Str::lit("output"),
                    aliases: vec![Str::lit("+o"), Str::lit("-safe")],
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
        let verbose = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("verbose"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("v"),
                    long: Str::lit("verbose"),
                    aliases: vec![Str::lit("loud")],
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
        assert!(s.find_option(ROOT_CMD, "--output") == Some(output));
        assert!(s.find_option(ROOT_CMD, "-o") == Some(output));
        assert!(s.find_option(ROOT_CMD, "+o") == Some(output));
        assert!(s.find_option(ROOT_CMD, "-safe") == Some(output));
        assert!(s.find_option(ROOT_CMD, "--verbose") == Some(verbose));
        assert!(s.find_option(ROOT_CMD, "-v") == Some(verbose));
        assert!(s.find_option(ROOT_CMD, "--loud") == Some(verbose));
        assert!(matches!(s.find_option(ROOT_CMD, "output"), None));
        assert!(matches!(s.find_option(ROOT_CMD, "o"), None));
        assert!(matches!(s.find_option(ROOT_CMD, ""), None));
        assert!(matches!(s.find_option(ROOT_CMD, "--missing"), None));
        Ok(())
    });
}

#[test]
fn spec_find_child_and_spec_find_arg_return_none_for_an_unknown_name() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("tool"), Str::new());
        let depth = arg(&mut s, ROOT_CMD, Str::lit("depth"), Kind::One, opt("d"));
        assert!(matches!(s.find_child(ROOT_CMD, "missing"), None));
        assert!(matches!(s.find_arg(ROOT_CMD, "missing"), None));
        assert!(s.find_arg(ROOT_CMD, "depth") == Some(depth));
        Ok(())
    });
}

#[test]
fn spec_field_and_spec_command_name_name_what_an_id_refers_to() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("tool"), Str::new());
        let depth = arg(&mut s, ROOT_CMD, Str::lit("depth"), Kind::One, opt("d"));
        let scan = sub(&mut s, ROOT_CMD, Str::lit("scan"), Str::new());
        assert_eq!(&*s.field(depth), "depth");
        assert_eq!(&*s.command_name(ROOT_CMD), "tool");
        assert_eq!(&*s.command_name(scan), "scan");
        Ok(())
    });
}

#[test]
fn matches_indexes_hits_per_argument() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("tag"), Str::new());
        let _ = arg(&mut s, ROOT_CMD, Str::lit("tag"), Kind::Many, opt("t"));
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
        let m = matches(
            s.clone(),
            &vec![
                Str::lit("-t"),
                Str::lit("a"),
                Str::lit("-v"),
                Str::lit("-t"),
                Str::lit("b"),
            ],
        )?;
        assert_eq!(count_hits(&m, ROOT_CMD, "tag"), 2);
        assert_eq!(count_hits(&m, ROOT_CMD, "verbose"), 1);
        assert!(texts(&m, ROOT_CMD, "tag") == vec![Str::lit("a"), Str::lit("b")]);
        Ok(())
    });
}

pub(crate) fn delimited() -> Spec {
    let mut s = root(Str::lit("tags"), Str::new());
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("tag"),
        Kind::Many,
        Attrs {
            role: ArgRole::Option {
                short: Str::lit("t"),
                long: Str::new(),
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
    s
}

#[test]
fn delimiter_splits_every_value_token() {
    rt::testing::check(|| {
        let m = matches(
            delimited(),
            &vec![
                Str::lit("-t"),
                Str::lit("a,b"),
                Str::lit("--tag"),
                Str::lit("c"),
                Str::lit("-td,e"),
            ],
        )?;
        assert!(
            texts(&m, ROOT_CMD, "tag")
                == vec![
                    Str::lit("a"),
                    Str::lit("b"),
                    Str::lit("c"),
                    Str::lit("d"),
                    Str::lit("e")
                ]
        );
        assert_eq!(count_hits(&m, ROOT_CMD, "tag"), 3);
        assert!(
            groups(&m, ROOT_CMD, "tag")
                == vec![
                    vec![Str::lit("a"), Str::lit("b")],
                    vec![Str::lit("c")],
                    vec![Str::lit("d"), Str::lit("e")]
                ]
        );
        Ok(())
    });
}

pub(crate) fn verify() -> Spec {
    let mut s = root(Str::lit("gate"), Str::new());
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
                default_missing: Str::lit("auto"),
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
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("json"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                long: Str::lit("json"),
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
    s
}

#[test]
fn default_missing_reads_a_fallback_and_never_takes_the_next_word() {
    rt::testing::check(|| {
        assert!(
            texts(
                &matches(verify(), &vec![Str::lit("--verify")])?,
                ROOT_CMD,
                "verify"
            ) == vec![Str::lit("auto")]
        );
        assert!(
            texts(
                &matches(verify(), &vec![Str::lit("--verify=full")])?,
                ROOT_CMD,
                "verify"
            ) == vec![Str::lit("full")]
        );
        let m = matches(verify(), &vec![Str::lit("--verify"), Str::lit("--json")])?;
        assert!(
            texts(&m, ROOT_CMD, "verify") == vec![Str::lit("auto")]
                && count_hits(&m, ROOT_CMD, "json") == 1
        );
        let stray = match 'try_57: {
            let _ = match matches(verify(), &vec![Str::lit("--verify"), Str::lit("extra")]) {
                Ok(v) => v,
                Err(e) => break 'try_57 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*stray, "unexpected argument 'extra' found");
        Ok(())
    });
}

pub(crate) fn encoder() -> Spec {
    let mut s = root(Str::lit("enc"), Str::new());
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("encoding"),
        Kind::Maybe,
        Attrs {
            role: ArgRole::Option {
                short: Str::lit("E"),
                default: Some(Str::lit("auto")),
                long: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
            },
            opts: ArgOptions {
                negate: vec![Str::lit("--no-encoding")],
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
        Str::lit("line_number"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                short: Str::lit("n"),
                long: Str::lit("line-number"),
                aliases: Vec::new(),
                negatable: false,
                default: None,
            },
            opts: ArgOptions {
                negate: vec![Str::lit("-N"), Str::lit("--no-line-number")],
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
    s
}

#[test]
fn negate_resets_an_option_and_turns_a_flag_off() {
    rt::testing::check(|| {
        assert!(
            texts(
                &matches(encoder(), &vec![Str::lit("-E"), Str::lit("utf-8")])?,
                ROOT_CMD,
                "encoding"
            ) == vec![Str::lit("utf-8")]
        );
        // A reset leaves the option as unset as one never given, so its declared default answers.
        assert!(
            texts(
                &matches(
                    encoder(),
                    &vec![Str::lit("-E"), Str::lit("utf-8"), Str::lit("--no-encoding")]
                )?,
                ROOT_CMD,
                "encoding"
            ) == vec![Str::lit("auto")]
        );
        assert!(
            texts(
                &matches(
                    encoder(),
                    &vec![Str::lit("--no-encoding"), Str::lit("-E"), Str::lit("utf-8")]
                )?,
                ROOT_CMD,
                "encoding"
            ) == vec![Str::lit("utf-8")]
        );
        assert_eq!(
            &*last(&texts(
                &matches(encoder(), &vec![Str::lit("-n"), Str::lit("-N")])?,
                ROOT_CMD,
                "line_number"
            )),
            "false"
        );
        assert_eq!(
            &*last(&texts(
                &matches(encoder(), &vec![Str::lit("-N"), Str::lit("-n")])?,
                ROOT_CMD,
                "line_number"
            )),
            "true"
        );
        Ok(())
    });
}

pub(crate) fn pretty() -> Spec {
    let mut s = root(Str::lit("paint"), Str::new());
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("pretty"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                short: Str::lit("p"),
                long: Str::new(),
                aliases: Vec::new(),
                negatable: false,
                default: None,
            },
            opts: ArgOptions {
                expand: vec![
                    Str::lit("--color=always"),
                    Str::lit("--heading"),
                    Str::lit("--line-number"),
                ],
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
        Str::lit("color"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                long: Str::lit("color"),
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
        Str::lit("heading"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                long: Str::lit("heading"),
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
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("line_number"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                short: Str::lit("n"),
                long: Str::lit("line-number"),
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
    s
}

#[test]
fn expand_splices_shorthand_tokens_where_the_flag_is_hit() {
    rt::testing::check(|| {
        let m = matches(pretty(), &vec![Str::lit("-p"), Str::lit("-N")])?;
        assert!(texts(&m, ROOT_CMD, "pretty") == vec![Str::lit("true")]);
        assert!(texts(&m, ROOT_CMD, "color") == vec![Str::lit("always")]);
        assert_eq!(count_hits(&m, ROOT_CMD, "heading"), 1);
        assert_eq!(&*last(&texts(&m, ROOT_CMD, "line_number")), "false");
        let after = matches(pretty(), &vec![Str::lit("-N"), Str::lit("-p")])?;
        assert_eq!(&*last(&texts(&after, ROOT_CMD, "line_number")), "true");
        Ok(())
    });
}

pub(crate) fn query() -> Spec {
    let mut s = root(Str::lit("bfzf"), Str::new());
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
        Str::lit("query"),
        Kind::Many,
        Attrs {
            role: ArgRole::Positional {
                value_name: Str::new(),
                default: None,
            },
            opts: ArgOptions {
                allow_hyphen_values: true,
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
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
    s
}

#[test]
fn allow_hyphen_values_keeps_hyphen_leading_operands_that_name_no_option() {
    rt::testing::check(|| {
        let m = matches(
            query(),
            &vec![
                Str::lit("-v"),
                Str::lit("-7"),
                Str::lit("-.a"),
                Str::lit("-query"),
            ],
        )?;
        assert_eq!(count_hits(&m, ROOT_CMD, "verbose"), 1);
        let ops = raw_operands(&m, ROOT_CMD, "query");
        assert_eq!(ops.len() as u64, 3);
        assert!(
            ops[0].path.eq_bytes(b"-7")
                && ops[1].path.eq_bytes(b"-.a")
                && ops[2].path.eq_bytes(b"-query")
        );
        let unknown = match 'try_59: {
            let _ = match matches(root(Str::lit("x"), Str::new()), &vec![Str::lit("-7")]) {
                Ok(v) => v,
                Err(e) => break 'try_59 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*unknown, "unexpected argument '-7' found");
        Ok(())
    });
}

#[test]
fn trailing_var_arg_stops_option_scanning_at_the_first_operand() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("bawk"), Str::new());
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
            Str::lit("program"),
            Kind::Many,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                opts: ArgOptions {
                    trailing_var_arg: true,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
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
        let m = matches(
            s,
            &vec![
                Str::lit("-v"),
                Str::lit("sum"),
                Str::lit("-v"),
                Str::lit("x"),
            ],
        )?;
        assert_eq!(count_hits(&m, ROOT_CMD, "verbose"), 1);
        assert!(
            texts(&m, ROOT_CMD, "program") == vec![Str::lit("sum"), Str::lit("-v"), Str::lit("x")]
        );
        Ok(())
    });
}

#[test]
fn trailing_var_arg_distinguishes_literal_from_implicit_pass_through_in_after_double_dash() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("wrap"), Str::new());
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
            Str::lit("args"),
            Kind::Many,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                opts: ArgOptions {
                    trailing_var_arg: true,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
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
        // Without literal `--`, flags are absorbed as positionals while after_double_dash stays false
        // and both the first and later bare `-` operands still report is_stdin().
        let m_no_dd = matches(
            s.clone(),
            &vec![
                Str::lit("-"),
                Str::lit("--flag"),
                Str::lit("-v"),
                Str::lit("-"),
            ],
        )?;
        assert_eq!(count_hits(&m_no_dd, ROOT_CMD, "verbose"), 0);
        let ops_no_dd = raw_operands(&m_no_dd, ROOT_CMD, "args");
        assert!(
            ops_no_dd
                == (vec![
                    RawOperand {
                        path: rt::OsPath::from_str("-"),
                        after_double_dash: false
                    },
                    RawOperand {
                        path: rt::OsPath::from_str("--flag"),
                        after_double_dash: false
                    },
                    RawOperand {
                        path: rt::OsPath::from_str("-v"),
                        after_double_dash: false
                    },
                    RawOperand {
                        path: rt::OsPath::from_str("-"),
                        after_double_dash: false
                    }
                ])
        );
        assert!(ops_no_dd[0].is_stdin() && ops_no_dd[3].is_stdin());
        for i in 0u64..4 {
            assert!(!positional_after_dd(&m_no_dd, i));
        }
        let raw_no_dd = raw_operands(&m_no_dd, ROOT_CMD, "args");
        assert!(raw_no_dd.len() == 4 && raw_no_dd[0].is_stdin() && raw_no_dd[3].is_stdin());
        assert!(!raw_no_dd[1].after_double_dash && !raw_no_dd[2].after_double_dash);
        // Raw-byte matcher preserves the same after_double_dash / is_stdin provenance.
        let raw_argv: Vec<Bytes> = vec![
            raw_bytes_of(b"foo"),
            raw_bytes_of(b"-"),
            raw_bytes_of(b"--flag"),
        ];
        let mb = matches_bytes(s.clone(), &raw_argv)?;
        let rops = raw_operands(&mb, ROOT_CMD, "args");
        assert!(
            rops.len() == 3
                && !rops[0].after_double_dash
                && rops[1].is_stdin()
                && !rops[2].after_double_dash
        );
        // Literal `--` before the first trailing_var_arg operand is consumed and sets after_double_dash
        // for every following operand, without being downgraded after the first absorbed operand.
        let m_dd = matches(
            s.clone(),
            &vec![
                Str::lit("--"),
                Str::lit("-"),
                Str::lit("--flag"),
                Str::lit("-"),
            ],
        )?;
        let ops_dd = raw_operands(&m_dd, ROOT_CMD, "args");
        assert!(
            ops_dd
                == (vec![
                    RawOperand {
                        path: rt::OsPath::from_str("-"),
                        after_double_dash: true
                    },
                    RawOperand {
                        path: rt::OsPath::from_str("--flag"),
                        after_double_dash: true
                    },
                    RawOperand {
                        path: rt::OsPath::from_str("-"),
                        after_double_dash: true
                    }
                ])
        );
        assert!(!ops_dd[0].is_stdin() && !ops_dd[2].is_stdin());
        for i in 0u64..3 {
            assert!(positional_after_dd(&m_dd, i));
        }
        let raw_dd = raw_operands(&m_dd, ROOT_CMD, "args");
        assert!(raw_dd.len() == 3 && !raw_dd[0].is_stdin() && !raw_dd[2].is_stdin());
        assert!(
            raw_dd[0].after_double_dash
                && raw_dd[1].after_double_dash
                && raw_dd[2].after_double_dash
        );
        // Literal `--` after trailing_var_arg already started is preserved verbatim as a positional,
        // keeping after_double_dash false and `-` as stdin.
        let m_inner = matches(s, &vec![Str::lit("foo"), Str::lit("--"), Str::lit("-")])?;
        let ops_inner = raw_operands(&m_inner, ROOT_CMD, "args");
        assert!(
            ops_inner
                == (vec![
                    RawOperand {
                        path: rt::OsPath::from_str("foo"),
                        after_double_dash: false
                    },
                    RawOperand {
                        path: rt::OsPath::from_str("--"),
                        after_double_dash: false
                    },
                    RawOperand {
                        path: rt::OsPath::from_str("-"),
                        after_double_dash: false
                    }
                ])
        );
        assert!(ops_inner[2].is_stdin());
        for i in 0u64..3 {
            assert!(!positional_after_dd(&m_inner, i));
        }
        // Once trailing_var_arg activates, later words matching a sibling subcommand do not enter it.
        let mut ws = root(Str::lit("wrap"), Str::new());
        let _ = sub(&mut ws, ROOT_CMD, Str::lit("sub"), Str::lit("Subcommand"));
        let _ = arg(
            &mut ws,
            ROOT_CMD,
            Str::lit("args"),
            Kind::Many,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                opts: ArgOptions {
                    trailing_var_arg: true,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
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
        assert!(chosen(&matches(ws.clone(), &vec![Str::lit("sub")])?, ROOT_CMD) != ROOT_CMD);
        let stayed_root: bool = match 'try_63: {
            let _ = match matches(ws, &vec![Str::lit("foo"), Str::lit("sub")]) {
                Ok(v) => v,
                Err(e) => break 'try_63 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Usage {
                kind: UsageKind::Error(ParseError::MissingSubcommand(..)),
                ..
            }) => true,
            Err(Usage { .. }) => false,
        };
        assert!(stayed_root);
        // Non-trailing_var_arg command keeps unchanged `-` vs `-- -` behavior.
        let mut plain = root(Str::lit("plain"), Str::new());
        let _ = arg(&mut plain, ROOT_CMD, Str::lit("files"), Kind::Many, pos());
        let m_plain = matches(plain, &vec![Str::lit("-"), Str::lit("--"), Str::lit("-")])?;
        let ops_plain = raw_operands(&m_plain, ROOT_CMD, "files");
        assert_eq!(ops_plain.len() as u64, 2);
        assert!(ops_plain[0].is_stdin() && !ops_plain[0].after_double_dash);
        assert!(!ops_plain[1].is_stdin() && ops_plain[1].after_double_dash);
        // A non-repeating trailing_var_arg positional still rejects a following flag-shaped token as
        // UnexpectedArgument (not an unknown flag) while in trailing positional-only mode.
        let mut single = root(Str::lit("one"), Str::new());
        let _ = arg(
            &mut single,
            ROOT_CMD,
            Str::lit("first"),
            Kind::One,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::new(),
                    default: None,
                },
                opts: ArgOptions {
                    trailing_var_arg: true,
                    default_missing: Str::new(),
                    delimiter: Str::new(),
                    negate: Vec::new(),
                    expand: Vec::new(),
                    allow_hyphen_values: false,
                    allow_non_letter_hyphens: false,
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
        let is_unexpected_arg: bool = match 'try_64: {
            let _ = match matches(single, &vec![Str::lit("foo"), Str::lit("--flag")]) {
                Ok(v) => v,
                Err(e) => break 'try_64 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Usage {
                kind: UsageKind::Error(ParseError::UnexpectedArgument { token, .. }),
                ..
            }) => token == "--flag",
            Err(Usage { .. }) => false,
        };
        assert!(is_unexpected_arg);
        Ok(())
    });
}

#[test]
fn early_exit_skips_the_missing_argument_checks() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("files"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("type_list"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("type-list"),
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
        let _ = arg(&mut s, ROOT_CMD, Str::lit("path"), Kind::One, pos());
        assert_eq!(
            count_hits(
                &matches(s.clone(), &vec![Str::lit("--type-list")])?,
                ROOT_CMD,
                "type_list"
            ),
            1
        );
        let missing = match 'try_66: {
            let _ = match matches(s, &Vec::new()) {
                Ok(v) => v,
                Err(e) => break 'try_66 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*missing,
            "the following required arguments were not provided:\n  <PATH>"
        );
        Ok(())
    });
}

#[test]
fn require_and_conflicts_name_both_arguments() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("rel"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("fast"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("fast"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                opts: ArgOptions {
                    require: vec![Str::lit("deep")],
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
            Str::lit("deep"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("deep"),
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
                opts: ArgOptions {
                    conflicts: vec![Str::lit("deep")],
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
            count_hits(
                &matches(s.clone(), &vec![Str::lit("--fast"), Str::lit("--deep")])?,
                ROOT_CMD,
                "fast"
            ),
            1
        );
        let need = match 'try_68: {
            let _ = match matches(s.clone(), &vec![Str::lit("--fast")]) {
                Ok(v) => v,
                Err(e) => break 'try_68 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*need, "the argument '--fast' requires '--deep'");
        let both = match 'try_70: {
            let _ = match matches(s, &vec![Str::lit("--quiet"), Str::lit("--deep")]) {
                Ok(v) => v,
                Err(e) => break 'try_70 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*both,
            "the argument '--quiet' cannot be used with '--deep'"
        );
        Ok(())
    });
}

pub(crate) fn config_spec() -> Spec {
    let mut s = root(Str::lit("tool"), Str::new());
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("no_config"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                long: Str::lit("no-config"),
                short: Str::new(),
                aliases: Vec::new(),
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
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("config"),
        Kind::Maybe,
        Attrs {
            role: ArgRole::Option {
                long: Str::lit("config"),
                short: Str::new(),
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
fn prescan_records_only_prescan_arguments_and_steps_over_their_values() {
    rt::testing::check(|| {
        let hits = prescan(
            &config_spec(),
            &[
                Str::lit("--config"),
                Str::lit("x"),
                Str::lit("-v"),
                Str::lit("--no-config"),
            ],
        );
        assert_eq!(hits.len() as u64, 2);
        assert!(hits[0].text == Some(Str::lit("x")) && matches!(hits[1].text, None));
        assert_eq!(prescan(&config_spec(), &[Str::lit("-v")]).len() as u64, 0);
        assert_eq!(
            prescan(&config_spec(), &[Str::lit("--"), Str::lit("--no-config")]).len() as u64,
            0
        );
        assert_eq!(
            prescan(&config_spec(), &[Str::lit("--config=inline")]).len() as u64,
            1
        );
        Ok(())
    });
}

#[test]
fn raw_operands_keep_provenance_and_stdin_apart() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("bhash"), Str::new());
        let _ = arg(&mut s, ROOT_CMD, Str::lit("files"), Kind::Many, pos());
        let m = matches(
            s,
            &vec![
                Str::lit("-"),
                Str::lit("--"),
                Str::lit("-"),
                Str::lit("a.txt"),
            ],
        )?;
        let ops = raw_operands(&m, ROOT_CMD, "files");
        assert_eq!(ops.len() as u64, 3);
        assert!(ops[0].is_stdin() && !ops[1].is_stdin() && !ops[2].is_stdin());
        assert!(ops[0].path.eq_bytes(b"-") && ops[1].after_double_dash);
        assert!(raw_operand_one(&m, ROOT_CMD, "files").after_double_dash);
        assert!(matches!(raw_operand(&m, ROOT_CMD, "missing"), None));
        Ok(())
    });
}

#[test]
fn env_vals_supply_a_fallback_that_argv_overrides() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("env"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("depth"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("depth"),
                    default: Some(Str::lit("1")),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                },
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
                help: Str::new(),
                section: Str::new(),
                hidden: false,
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let mut from_env = matches(s.clone(), &Vec::new())?;
        from_env.env_vals = vec![EnvVal {
            name: Str::lit("APP_DEPTH"),
            value: Str::lit("9"),
        }];
        assert!(texts(&from_env, ROOT_CMD, "depth") == vec![Str::lit("9")]);
        let mut from_argv = matches(s, &vec![Str::lit("--depth"), Str::lit("3")])?;
        from_argv.env_vals = vec![EnvVal {
            name: Str::lit("APP_DEPTH"),
            value: Str::lit("9"),
        }];
        assert!(texts(&from_argv, ROOT_CMD, "depth") == vec![Str::lit("3")]);
        Ok(())
    });
}

pub(crate) fn bytes_of(text: &str) -> Bytes {
    let mut b: Bytes = Bytes::with_capacity(text.len());
    rt::push_bytes(&mut b, text.as_bytes());
    b
}

pub(crate) fn raw_bytes_of(bs: &[u8]) -> Bytes {
    let mut b: Bytes = Bytes::with_capacity(bs.len());
    rt::push_bytes(&mut b, bs);
    b
}

#[test]
fn matches_bytes_reads_raw_argv_reports_1_based_non_aliasing_utf_8_errors_and_preserves_raw_bytes_options_pairs_and_operand()
 {
    rt::testing::check(|| {
        let words: Vec<Bytes> = vec![bytes_of("-v"), bytes_of("-7")];
        let m = matches_bytes(query(), &words)?;
        assert_eq!(count_hits(&m, ROOT_CMD, "verbose"), 1);
        assert!(texts(&m, ROOT_CMD, "query") == vec![Str::lit("-7")]);
        let raw: Bytes = raw_bytes_of(&[112, 0xFF]);
        let bad: Vec<Bytes> = vec![bytes_of("ok"), raw];
        let msg = match 'try_72: {
            let _ = match matches_bytes(query(), &bad) {
                Ok(v) => v,
                Err(e) => break 'try_72 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*msg, "argument 2 is not valid UTF-8 (byte 1: 0xff)");
        // Valid literal U+FFFD (\xEF\xBF\xBD) is accepted without false rejection.
        let fffd: Vec<Bytes> = vec![bytes_of("photo_\u{fffd}.png")];
        let m_fffd = matches_bytes(query(), &fffd)?;
        assert!(texts(&m_fffd, ROOT_CMD, "query") == vec![Str::lit("photo_\u{fffd}.png")]);
        // Overridden last_wins str option still validates earlier non-UTF-8 arguments before overriding.
        let mut s = root(Str::lit("tool"), Str::new());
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
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("force"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("f"),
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
        let _ = {
            let a = Attrs {
                role: ArgRole::Option {
                    short: Str::lit("s"),
                    long: Str::lit("str-out"),
                    last_wins: true,
                    aliases: Vec::new(),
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
            };
            arg(&mut s, ROOT_CMD, Str::lit("str_out"), Kind::Maybe, a)
        };
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("raw_out"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("o"),
                    long: Str::lit("output"),
                    last_wins: true,
                    aliases: Vec::new(),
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
            Str::lit("slurp"),
            Kind::Many,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("slurpfile"),
                    arity: 2,
                    short: Str::new(),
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
            Str::lit("files"),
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
        let overridden_bad: Vec<Bytes> = vec![
            bytes_of("-s"),
            raw_bytes_of(&[97, 0xFE]),
            bytes_of("-s"),
            bytes_of("valid.txt"),
        ];
        let ov_msg = match 'try_74: {
            let _ = match matches_bytes(s.clone(), &overridden_bad) {
                Ok(v) => v,
                Err(e) => break 'try_74 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*ov_msg, "argument 2 is not valid UTF-8 (byte 1: 0xfe)");
        assert_eq!(next_value_words_bytes(&s, b"-qfo/tmp/\xff"), 0);
        assert_eq!(next_value_words_bytes(&s, b"-qfo"), 1);
        assert_eq!(next_value_words_bytes(&s, b"--slurpfile"), 2);
        assert_eq!(next_value_words_bytes(&s, b"--slurpfile=k"), 1);
        {
            let raw_argv: Vec<Bytes> = vec![
                raw_bytes_of(b"-qfo/tmp/out_\xff.zst"),
                raw_bytes_of(b"--slurpfile"),
                raw_bytes_of(b"key"),
                raw_bytes_of(b"/tmp/val_\xfe.json"),
                raw_bytes_of(b"--"),
                raw_bytes_of(b"-in_\xfe.txt"),
                raw_bytes_of(b"-"),
            ];
            let mr = matches_bytes(s.clone(), &raw_argv)?;
            assert_eq!(count_hits(&mr, ROOT_CMD, "quiet"), 1);
            assert_eq!(count_hits(&mr, ROOT_CMD, "force"), 1);
            assert!(
                os_path(&mr, ROOT_CMD, "raw_out")
                    .unwrap_or_else(|| rt::OsPath::new())
                    .eq_bytes(b"/tmp/out_\xff.zst")
            );
            let sp = os_path_pairs(&mr, ROOT_CMD, "slurp");
            assert!(sp.len() == 1 && sp[0].0 == "key" && sp[0].1.eq_bytes(b"/tmp/val_\xfe.json"));
            let ops: Vec<RawOperand> = raw_operands(&mr, ROOT_CMD, "files");
            assert_eq!(ops.len() as u64, 2);
            assert!(ops[0].path.eq_bytes(b"-in_\xfe.txt") && ops[0].after_double_dash);
            assert!(ops[1].path.eq_bytes(b"-") && ops[1].after_double_dash && !ops[1].is_stdin());
            assert!(hit_arg_nos(&mr, ROOT_CMD, "files") == vec![6, 7]);
            Ok(())
        }
    });
}

#[test]
fn generic_value_impls_cover_containers_and_scalars() {
    rt::testing::check(|| {
        assert!(matches!(<Option<bool> as Value>::kind(), Kind::Flag));
        assert!(matches!(<Option<Str> as Value>::kind(), Kind::Maybe));
        assert!(matches!(<Vec<u8> as Value>::kind(), Kind::Many));
        let some: Option<u8> = <Option<u8> as Value>::read(vec![Str::lit("7")])?;
        assert!(some == Some(7));
        let none: Option<u8> = <Option<u8> as Value>::read(Vec::new())?;
        assert!(matches!(none, None));
        assert!(<Vec<u8> as Value>::read(vec![Str::lit("1"), Str::lit("2")])? == vec![1, 2]);
        let pair: (u8, u8) = <(u8, u8) as Value>::read(vec![Str::lit("3"), Str::lit("4")])?;
        assert!(pair == (3, 4));
        assert_eq!(<u8 as Value>::read(vec![Str::lit("8")])?, 8);
        assert!(<f64 as Value>::read(vec![Str::lit("1.5")])? == 1.5);
        assert_eq!(<i8 as Value>::read(vec![Str::lit("-128")])?, -128);
        assert!(<OsPath as Value>::read(vec![Str::lit("p")])?.eq_bytes(b"p"));
        let raw_operand: RawOperand = <RawOperand as Value>::read(vec![Str::lit("x")])?;
        assert!(raw_operand.path.eq_bytes(b"x") && !raw_operand.after_double_dash);
        let bad = match 'try_76: {
            let _ = match <i8 as Value>::read(vec![Str::lit("128")]) {
                Ok(v) => v,
                Err(e) => break 'try_76 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(ValueError { expected, .. }) => expected,
        };
        assert_eq!(&*bad, "a number from -128 to 127");
        Ok(())
    });
}

#[test]
fn option_bool_is_a_presence_flag_with_its_own_absent_arm() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("opt"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("heading"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("heading"),
                    negatable: true,
                    short: Str::new(),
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
        let absent: Option<bool> = <Option<bool> as Value>::read(texts(
            &matches(s.clone(), &Vec::new())?,
            ROOT_CMD,
            "heading",
        ))?;
        assert!(matches!(absent, None));
        let on: Option<bool> = <Option<bool> as Value>::read(texts(
            &matches(s.clone(), &vec![Str::lit("--heading")])?,
            ROOT_CMD,
            "heading",
        ))?;
        assert!(on == Some(true));
        let off: Option<bool> = <Option<bool> as Value>::read(texts(
            &matches(s, &vec![Str::lit("--no-heading")])?,
            ROOT_CMD,
            "heading",
        ))?;
        assert!(off == Some(false));
        Ok(())
    });
}

#[test]
fn valueerror_detail_defaults_empty_so_older_callers_still_build_one() {
    rt::testing::check(|| {
        let b: ValueError = ValueError {
            text: Str::lit("x"),
            expected: Str::lit("a number"),
            detail: Str::new(),
        };
        assert_eq!(&*b.detail, "");
        assert_eq!(
            &*(ValueError {
                text: Str::lit("x"),
                expected: Str::new(),
                detail: Str::lit("unknown encoding 'x'")
            })
            .detail,
            "unknown encoding 'x'"
        );
        Ok(())
    });
}

#[test]
fn narrow_signed_value_impls_report_their_own_range_on_i64_overflow() {
    rt::testing::check(|| {
        for &raw in [
            "9223372036854775808",
            "-9223372036854775809",
            "99999999999999999999999",
        ]
        .iter()
        {
            let b8 = match 'try_78: {
                let _ = match <i8 as Value>::read(vec![rt::owned(&raw)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_78 Err(e),
                };
                Ok((Str::new(), Str::new()))
            } {
                Ok(v) => v,
                Err(ValueError { text, expected, .. }) => (text.clone(), expected.clone()),
            };
            assert!(b8.0 == *raw && b8.1 == "a number from -128 to 127");
            let b16 = match 'try_79: {
                let _ = match <i16 as Value>::read(vec![rt::owned(&raw)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_79 Err(e),
                };
                Ok((Str::new(), Str::new()))
            } {
                Ok(v) => v,
                Err(ValueError { text, expected, .. }) => (text.clone(), expected.clone()),
            };
            assert!(b16.0 == *raw && b16.1 == "a number from -32768 to 32767");
            let b32 = match 'try_80: {
                let _ = match <i32 as Value>::read(vec![rt::owned(&raw)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_80 Err(e),
                };
                Ok((Str::new(), Str::new()))
            } {
                Ok(v) => v,
                Err(ValueError { text, expected, .. }) => (text, expected),
            };
            assert!(b32.0 == *raw && b32.1 == "a number from -2147483648 to 2147483647");
        }
        let bad = match 'try_82: {
            let _ = match <i32 as Value>::read(vec![Str::lit("12x")]) {
                Ok(v) => v,
                Err(e) => break 'try_82 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(ValueError { expected, .. }) => expected.clone(),
        };
        assert_eq!(&*bad, "a whole number");
        let empty = match 'try_84: {
            let _ = match <i16 as Value>::read(Vec::new()) {
                Ok(v) => v,
                Err(e) => break 'try_84 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(ValueError { expected, .. }) => expected.clone(),
        };
        assert_eq!(&*empty, "a whole number");
        let later = match 'try_86: {
            let _ = match <i8 as Value>::read(vec![Str::lit("5"), Str::lit("9223372036854775808")])
            {
                Ok(v) => v,
                Err(e) => break 'try_86 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(ValueError { expected, .. }) => expected,
        };
        assert_eq!(&*later, "a number from -128 to 127");
        Ok(())
    });
}

#[test]
fn option_cli_toggle_preserves_cli_kind_toggle_so_bare_flag_does_not_consume_an_operand() {
    rt::testing::check(|| {
        assert!(matches!(<Option<Toggle> as Value>::kind(), Kind::Toggle));
        let mut s: Spec = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("color"),
            <Option<Toggle> as Value>::kind(),
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("color"),
                    negatable: true,
                    short: Str::new(),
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
            &mut s,
            ROOT_CMD,
            Str::lit("file"),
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
        let m: Matches = matches(s, &vec![Str::lit("--color"), Str::lit("a.txt")])?;
        assert!(texts(&m, ROOT_CMD, "file") == vec![Str::lit("a.txt")]);
        let v: Option<Toggle> = <Option<Toggle> as Value>::read(texts(&m, ROOT_CMD, "color"))?;
        assert!(matches!(v, Some(t) if t.on));
        Ok(())
    });
}

#[test]
fn usage_includes_base_required_options_on_split_command_line_when_default_subcommand_has_positionals()
 {
    rt::testing::check(|| {
        let mut s = root(Str::lit("app"), Str::new());
        let _ = arg(&mut s, ROOT_CMD, Str::lit("token"), Kind::One, opt(""));
        let def = default_sub(&mut s, ROOT_CMD, Str::lit("Default action."));
        let _ = arg(&mut s, def, Str::lit("file"), Kind::Maybe, pos());
        let _ = sub(
            &mut s,
            ROOT_CMD,
            Str::lit("status"),
            Str::lit("Show status."),
        );
        assert_eq!(
            &*usage(&s, ROOT_CMD),
            "Usage: app [OPTIONS] --token <TOKEN> [FILE]\n       app [OPTIONS] --token <TOKEN> <COMMAND>"
        );
        Ok(())
    });
}

#[test]
fn overridden_single_unit_negate_on_inner_command_does_not_shadow_outer_exact_alias() {
    rt::testing::check(|| {
        // Long case: root has --foo, mid has exact-token alias "--foo", sub has negate: ["--foo"].
        let mut s = root(Str::lit("t"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("r_foo"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("foo"),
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
        let mid = sub(&mut s, ROOT_CMD, Str::lit("mid"), Str::new());
        let _ = arg(
            &mut s,
            mid,
            Str::lit("m_alias"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("--foo")],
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
        let sub = sub(&mut s, mid, Str::lit("sub"), Str::new());
        let _ = arg(
            &mut s,
            sub,
            Str::lit("s_flag"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("bar"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                opts: ArgOptions {
                    negate: vec![Str::lit("--foo")],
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
        let m = matches(
            s,
            &vec![Str::lit("mid"), Str::lit("sub"), Str::lit("--foo")],
        )?;
        assert_eq!(hit_arg_nos(&m, mid, "m_alias").len() as u64, 1);
        assert_eq!(hit_arg_nos(&m, ROOT_CMD, "r_foo").len() as u64, 0);
        // Short case: root has exact alias "-n", sub has negate: ["-n"], sub's default child has -n.
        let mut s2 = root(Str::lit("t"), Str::new());
        let _ = arg(
            &mut s2,
            ROOT_CMD,
            Str::lit("r_alias"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("-n")],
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
        let sub2 = self::sub(&mut s2, ROOT_CMD, Str::lit("sub"), Str::new());
        let _ = arg(
            &mut s2,
            sub2,
            Str::lit("s_flag"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("bar"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                opts: ArgOptions {
                    negate: vec![Str::lit("-n")],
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
        let def2 = default_sub(&mut s2, sub2, Str::new());
        let _ = arg(
            &mut s2,
            def2,
            Str::lit("d_n"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("n"),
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
        let m2 = matches(s2, &vec![Str::lit("sub"), Str::lit("-n")])?;
        assert_eq!(hit_arg_nos(&m2, ROOT_CMD, "r_alias").len() as u64, 1);
        assert_eq!(hit_arg_nos(&m2, def2, "d_n").len() as u64, 0);
        Ok(())
    });
}
