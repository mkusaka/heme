//! `std/cli/error_tests.blood`.
#[allow(unused_imports)]
use crate::tests_expanded_error::*;
use crate::*;

/// A flag with short `short`, its long name from the field.
pub(crate) fn flag(short: &str) -> Attrs {
    Attrs {
        role: ArgRole::Flag {
            short: rt::owned(&short),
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
    }
}

/// A value option with short `short`, its long name from the field.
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

/// A positional operand.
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

/// A search tool: a required `PATTERN`, repeated `FILES`, and five options to misspell.
pub fn gfind() -> Spec {
    let mut s: Spec = root(Str::lit("gfind"), Str::lit("Searches files."));
    let _ = arg(&mut s, ROOT_CMD, Str::lit("pattern"), Kind::One, pos());
    let _ = arg(&mut s, ROOT_CMD, Str::lit("files"), Kind::Many, pos());
    let _ = arg(&mut s, ROOT_CMD, Str::lit("verbose"), Kind::Flag, flag("v"));
    let _ = arg(&mut s, ROOT_CMD, Str::lit("replace"), Kind::Maybe, opt("r"));
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("encoding"),
        Kind::Maybe,
        opt("E"),
    );
    let _ = arg(&mut s, ROOT_CMD, Str::lit("depth"), Kind::Maybe, opt("d"));
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("max_count"),
        Kind::Maybe,
        opt("m"),
    );
    s
}

/// A command with two subcommands and one flag, and no operand: `--` would not help here.
pub fn app() -> Spec {
    let mut s: Spec = root(Str::lit("app"), Str::lit("Does things."));
    let _ = sub(&mut s, ROOT_CMD, Str::lit("build"), Str::lit("Builds it."));
    let _ = sub(
        &mut s,
        ROOT_CMD,
        Str::lit("deploy"),
        Str::lit("Deploys it."),
    );
    let _ = arg(&mut s, ROOT_CMD, Str::lit("verbose"), Kind::Flag, flag("v"));
    s
}

/// The [[cli.ArgId]] of `field` on the root of `s`.
pub fn arg_id(s: &Spec, field: &str) -> ArgId {
    match s.find_arg(ROOT_CMD, field) {
        Some(id) => id,
        None => {
            assert!(false);
            let mut dummy: Spec = root(Str::lit("missing"), Str::new());
            arg(
                &mut dummy,
                ROOT_CMD,
                rt::owned(&field),
                Kind::One,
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
            )
        }
    }
}

/// The [[cli.ParseError]] `cli.matches` refuses `args` with; fails the test on success or a
/// non-error usage outcome.
pub(crate) fn parse_err(s: &Spec, args: &Vec<Str>) -> ParseError {
    match 'try_1: {
        let _ = match matches(s.clone(), args) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        assert!(
            false,
            "{}",
            "expected a CLI parse error, but parsing succeeded"
        );
        Ok(ParseError::Custom {
            cmd: ROOT_CMD,
            message: Str::lit("expected a CLI parse error"),
        })
    } {
        Ok(v) => v,
        Err(Usage {
            kind: UsageKind::Error(err),
            ..
        }) => err.clone(),
        Err(u) => {
            assert!(
                false,
                "{}",
                rt::text(&[&"expected a CLI parse error, got code ", &u.code])
            );
            ParseError::Custom {
                cmd: ROOT_CMD,
                message: Str::lit("expected a CLI parse error"),
            }
        }
    }
}

/// The suggestion an unknown flag `args` produces under `s`; fails the test on any other
/// outcome.
pub(crate) fn flag_suggestion(s: &Spec, args: &Vec<Str>) -> Option<Str> {
    match parse_err(s, args) {
        ParseError::UnknownFlag { suggestion, .. } => suggestion,
        _ => {
            assert!(false, "{}", "expected an UnknownFlag parse error");
            None
        }
    }
}

/// The suggestion an unknown subcommand `args` produces under `s`; fails the test on any other
/// outcome.
pub(crate) fn sub_suggestion(s: &Spec, args: &Vec<Str>) -> Option<Str> {
    match parse_err(s, args) {
        ParseError::UnknownSubcommand { suggestion, .. } => suggestion,
        _ => {
            assert!(false, "{}", "expected an UnknownSubcommand parse error");
            None
        }
    }
}

pub fn clap(s: &Spec, err: &ParseError) -> Str {
    render_error(s, err, &ErrorStyle::Clap)
}

pub fn compact(s: &Spec, err: &ParseError, prefix: &str) -> Str {
    render_error(s, err, &ErrorStyle::Compact(rt::owned(&prefix)))
}

pub fn json(s: &Spec, err: &ParseError) -> Str {
    render_error(s, err, &ErrorStyle::Json)
}

/// The clap tail every `gfind` error ends with.
pub const GFIND_TAIL: &str =
    "\n\nUsage: gfind [OPTIONS] <PATTERN> [FILES]...\n\nFor more information, try '--help'.\n";

/// The clap tail every `app` error ends with.
pub const APP_TAIL: &str =
    "\n\nUsage: app [OPTIONS] <COMMAND>\n\nFor more information, try '--help'.\n";

#[test]
fn unknown_flag() {
    rt::testing::check(|| {
        let s: Spec = app();
        let err: ParseError = parse_err(&s.clone(), &vec![Str::lit("--bogus")]);
        assert_eq!(
            &*clap(&s, &err),
            &*rt::text(&[&"error: unexpected argument '--bogus' found", &APP_TAIL])
        );
        assert_eq!(
            &*compact(&s, &err, "app"),
            "app: unrecognized flag '--bogus'\n"
        );
        assert_eq!(
            &*json(&s, &err),
            "{\"kind\":\"unknown_flag\",\"cmd\":\"app\",\"flag\":\"--bogus\"}\n"
        );
        Ok(())
    });
}

#[test]
fn unknown_flag_teaches_a_close_name_and_the_double_dash_tip() {
    rt::testing::check(|| {
        let s: Spec = gfind();
        let close: ParseError = parse_err(&s.clone(), &vec![Str::lit("--verbos")]);
        assert_eq!(
            &*clap(&s.clone(), &close.clone()),
            &*rt::text(&[
                &"error: unexpected argument '--verbos' found\n\n  tip: a similar argument exists: '--verbose'",
                &GFIND_TAIL
            ])
        );
        assert_eq!(
            &*compact(&s.clone(), &close, "gfind"),
            "gfind: unrecognized flag '--verbos' (did you mean '--verbose'?)\n"
        );
        let far: ParseError = parse_err(&s.clone(), &vec![Str::lit("--bogus")]);
        assert_eq!(
            &*clap(&s.clone(), &far),
            &*rt::text(&[
                &"error: unexpected argument '--bogus' found\n\n  tip: to pass '--bogus' as a value, use '-- --bogus'",
                &GFIND_TAIL
            ])
        );
        let close_json: ParseError = parse_err(&s, &vec![Str::lit("--verbos")]);
        assert_eq!(
            &*json(&gfind(), &close_json),
            "{\"kind\":\"unknown_flag\",\"cmd\":\"gfind\",\"flag\":\"--verbos\",\"suggestion\":\"--verbose\"}\n"
        );
        Ok(())
    });
}

#[test]
fn unknown_subcommand() {
    rt::testing::check(|| {
        let s: Spec = app();
        let err: ParseError = parse_err(&s.clone(), &vec![Str::lit("buld")]);
        assert_eq!(
            &*clap(&s.clone(), &err.clone()),
            &*rt::text(&[
                &"error: unrecognized subcommand 'buld'\n\n  tip: a similar subcommand exists: 'build'",
                &APP_TAIL
            ])
        );
        assert_eq!(
            &*compact(&s.clone(), &err, "app"),
            "app: unrecognized subcommand 'buld' (did you mean 'build'?)\n"
        );
        assert_eq!(
            &*json(&s.clone(), &err.clone()),
            "{\"kind\":\"unknown_subcommand\",\"cmd\":\"app\",\"name\":\"buld\",\"suggestion\":\"build\"}\n"
        );
        let far: ParseError = parse_err(&s.clone(), &vec![Str::lit("nope")]);
        assert_eq!(
            &*clap(&s.clone(), &far.clone()),
            &*rt::text(&[&"error: unrecognized subcommand 'nope'", &APP_TAIL])
        );
        assert_eq!(
            &*json(&s, &far),
            "{\"kind\":\"unknown_subcommand\",\"cmd\":\"app\",\"name\":\"nope\"}\n"
        );
        Ok(())
    });
}

#[test]
fn unexpected_argument() {
    rt::testing::check(|| {
        let s: Spec = gfind();
        let err: ParseError = ParseError::UnexpectedArgument {
            cmd: ROOT_CMD,
            token: Str::lit("extra"),
        };
        assert_eq!(
            &*clap(&s, &err),
            &*rt::text(&[&"error: unexpected argument 'extra' found", &GFIND_TAIL])
        );
        assert_eq!(
            &*compact(&s, &err, "gfind"),
            "gfind: unexpected argument 'extra'\n"
        );
        assert_eq!(
            &*json(&s, &err),
            "{\"kind\":\"unexpected_argument\",\"cmd\":\"gfind\",\"token\":\"extra\"}\n"
        );
        Ok(())
    });
}

#[test]
fn unexpected_value() {
    rt::testing::check(|| {
        let s: Spec = app();
        let err: ParseError = ParseError::UnexpectedValue {
            cmd: ROOT_CMD,
            flag: Str::lit("--help"),
            value: Str::lit("true"),
            arg: None,
        };
        assert_eq!(
            &*clap(&s, &err),
            &*rt::text(&[
                &"error: unexpected value 'true' for '--help' found; no more were expected",
                &APP_TAIL
            ])
        );
        assert_eq!(
            &*compact(&s, &err, "app"),
            "app: flag '--help' takes no value\n"
        );
        assert_eq!(
            &*json(&s, &err),
            "{\"kind\":\"unexpected_value\",\"cmd\":\"app\",\"flag\":\"--help\",\"value\":\"true\"}\n"
        );
        Ok(())
    });
}

#[test]
fn missing_value() {
    rt::testing::check(|| {
        let s: Spec = gfind();
        let err: ParseError = ParseError::MissingValue {
            cmd: ROOT_CMD,
            arg: Some(arg_id(&s, "replace")),
            flag: Str::lit("-r"),
            need: 1,
            got: 0,
        };
        assert_eq!(
            &*clap(&s, &err),
            &*rt::text(&[
                &"error: a value is required for '--replace <REPLACE>' but none was supplied",
                &GFIND_TAIL
            ])
        );
        assert_eq!(
            &*compact(&s, &err, "gfind"),
            "gfind: flag '-r' requires a value\n"
        );
        assert_eq!(
            &*json(&s, &err),
            "{\"kind\":\"missing_value\",\"cmd\":\"gfind\",\"flag\":\"-r\",\"display\":\"--replace <REPLACE>\",\"need\":1,\"got\":0}\n"
        );
        let two: ParseError = ParseError::MissingValue {
            cmd: ROOT_CMD,
            arg: Some(arg_id(&s, "depth")),
            flag: Str::lit("--depth"),
            need: 2,
            got: 1,
        };
        assert_eq!(
            &*clap(&s, &two),
            &*rt::text(&[
                &"error: 2 values are required for '--depth <DEPTH>' but only 1 was supplied",
                &GFIND_TAIL
            ])
        );
        assert_eq!(
            &*compact(&s, &two, "gfind"),
            "gfind: flag '--depth' requires 2 values, got 1\n"
        );
        Ok(())
    });
}

#[test]
fn invalid_value() {
    rt::testing::check(|| {
        let s: Spec = gfind();
        let err: ParseError = ParseError::InvalidValue {
            cmd: ROOT_CMD,
            arg: arg_id(&s, "encoding"),
            flag: Str::lit("-E"),
            raw: Str::lit("x"),
            expected: Str::lit("auto, none or utf-8"),
            detail: Str::lit("unknown encoding 'x'"),
        };
        assert_eq!(
            &*clap(&s, &err),
            &*rt::text(&[
                &"error: invalid value 'x' for '--encoding <ENCODING>': unknown encoding 'x'",
                &GFIND_TAIL
            ])
        );
        assert_eq!(
            &*compact(&s, &err, "gfind"),
            "gfind: error parsing flag -E: unknown encoding 'x'\n"
        );
        assert_eq!(
            &*json(&s, &err),
            "{\"kind\":\"invalid_value\",\"cmd\":\"gfind\",\"flag\":\"-E\",\"display\":\"--encoding <ENCODING>\",\"value\":\"x\",\"expected\":\"auto, none or utf-8\",\"detail\":\"unknown encoding 'x'\"}\n"
        );
        let plain: ParseError = ParseError::InvalidValue {
            cmd: ROOT_CMD,
            arg: arg_id(&s, "encoding"),
            flag: Str::lit("--encoding"),
            raw: Str::lit("x"),
            expected: Str::lit("auto, none or utf-8"),
            detail: Str::new(),
        };
        assert_eq!(
            &*clap(&s, &plain),
            &*rt::text(&[
                &"error: invalid value 'x' for '--encoding <ENCODING>': expected auto, none or utf-8",
                &GFIND_TAIL
            ])
        );
        assert_eq!(
            &*compact(&s, &plain, "gfind"),
            "gfind: error parsing flag --encoding: auto, none or utf-8\n"
        );
        Ok(())
    });
}

#[test]
fn duplicate() {
    rt::testing::check(|| {
        let s: Spec = gfind();
        let err: ParseError = ParseError::Duplicate {
            cmd: ROOT_CMD,
            arg: arg_id(&s, "depth"),
            flag: Str::lit("--depth"),
        };
        assert_eq!(
            &*clap(&s, &err),
            &*rt::text(&[
                &"error: the argument '--depth <DEPTH>' cannot be used multiple times",
                &GFIND_TAIL
            ])
        );
        assert_eq!(
            &*compact(&s, &err, "gfind"),
            "gfind: flag '--depth' given more than once\n"
        );
        assert_eq!(
            &*json(&s, &err),
            "{\"kind\":\"duplicate\",\"cmd\":\"gfind\",\"flag\":\"--depth\",\"display\":\"--depth <DEPTH>\"}\n"
        );
        Ok(())
    });
}

#[test]
fn missing_required() {
    rt::testing::check(|| {
        let s: Spec = gfind();
        let missing: Vec<ArgId> = vec![arg_id(&s, "pattern"), arg_id(&s, "encoding")];
        let err: ParseError = ParseError::MissingRequired {
            cmd: ROOT_CMD,
            args: missing,
        };
        assert_eq!(
            &*clap(&s, &err),
            &*rt::text(&[
                &"error: the following required arguments were not provided:\n  <PATTERN>\n  --encoding <ENCODING>",
                &GFIND_TAIL
            ])
        );
        assert_eq!(
            &*compact(&s, &err, "gfind"),
            "gfind: missing required arguments: <PATTERN>, --encoding <ENCODING>\n"
        );
        assert_eq!(
            &*json(&s, &err),
            "{\"kind\":\"missing_required\",\"cmd\":\"gfind\",\"args\":[\"<PATTERN>\",\"--encoding <ENCODING>\"]}\n"
        );
        Ok(())
    });
}

#[test]
fn missing_subcommand() {
    rt::testing::check(|| {
        let s: Spec = app();
        let err: ParseError = ParseError::MissingSubcommand(ROOT_CMD);
        assert_eq!(
            &*clap(&s, &err),
            &*rt::text(&[
                &"error: 'app' requires a subcommand but one was not provided",
                &APP_TAIL
            ])
        );
        assert_eq!(
            &*compact(&s, &err, "app"),
            "app: a subcommand is required\n"
        );
        assert_eq!(
            &*json(&s, &err),
            "{\"kind\":\"missing_subcommand\",\"cmd\":\"app\"}\n"
        );
        Ok(())
    });
}

#[test]
fn conflict() {
    rt::testing::check(|| {
        let s: Spec = gfind();
        let err: ParseError = ParseError::Conflict {
            cmd: ROOT_CMD,
            first: arg_id(&s, "verbose"),
            first_flag: Str::lit("-v"),
            second: arg_id(&s, "depth"),
            second_flag: Str::lit("--depth"),
        };
        assert_eq!(
            &*clap(&s, &err),
            &*rt::text(&[
                &"error: the argument '--verbose' cannot be used with '--depth <DEPTH>'",
                &GFIND_TAIL
            ])
        );
        assert_eq!(
            &*compact(&s, &err, "gfind"),
            "gfind: flag '-v' cannot be used with '--depth'\n"
        );
        assert_eq!(
            &*json(&s, &err),
            "{\"kind\":\"conflict\",\"cmd\":\"gfind\",\"first\":\"-v\",\"second\":\"--depth\"}\n"
        );
        Ok(())
    });
}

#[test]
fn missing_dependency() {
    rt::testing::check(|| {
        let s: Spec = gfind();
        let err: ParseError = ParseError::MissingDependency {
            cmd: ROOT_CMD,
            arg: arg_id(&s, "replace"),
            flag: Str::lit("-r"),
            required: arg_id(&s, "pattern"),
        };
        assert_eq!(
            &*clap(&s, &err),
            &*rt::text(&[
                &"error: the argument '--replace <REPLACE>' requires '<PATTERN>'",
                &GFIND_TAIL
            ])
        );
        assert_eq!(
            &*compact(&s, &err, "gfind"),
            "gfind: flag '-r' requires '<PATTERN>'\n"
        );
        assert_eq!(
            &*json(&s, &err),
            "{\"kind\":\"missing_dependency\",\"cmd\":\"gfind\",\"flag\":\"-r\",\"required\":\"<PATTERN>\"}\n"
        );
        Ok(())
    });
}

#[test]
fn custom_message_and_json_escaping() {
    rt::testing::check(|| {
        let s: Spec = app();
        let err: ParseError = ParseError::Custom {
            cmd: ROOT_CMD,
            message: Str::lit("count must be positive"),
        };
        assert_eq!(
            &*clap(&s, &err),
            &*rt::text(&[&"error: count must be positive", &APP_TAIL])
        );
        assert_eq!(&*compact(&s, &err, "app"), "app: count must be positive\n");
        assert_eq!(
            &*json(&s, &err),
            "{\"kind\":\"custom\",\"cmd\":\"app\",\"message\":\"count must be positive\"}\n"
        );
        let quoted: ParseError = ParseError::Custom {
            cmd: ROOT_CMD,
            message: Str::lit("a \"quoted\" \\ path"),
        };
        assert_eq!(
            &*json(&s, &quoted),
            "{\"kind\":\"custom\",\"cmd\":\"app\",\"message\":\"a \\\"quoted\\\" \\\\ path\"}\n"
        );
        Ok(())
    });
}

#[test]
fn an_empty_compact_prefix_keeps_the_sentence_alone() {
    rt::testing::check(|| {
        let s: Spec = gfind();
        let err: ParseError = ParseError::MissingSubcommand(ROOT_CMD);
        assert_eq!(&*compact(&s, &err, ""), "a subcommand is required\n");
        Ok(())
    });
}

#[test]
fn suggestions_pick_the_closest_flag_and_subcommand() {
    rt::testing::check(|| {
        let s: Spec = gfind();
        assert!(
            flag_suggestion(&s.clone(), &vec![Str::lit("--verbos")]) == Some(Str::lit("--verbose"))
        );
        assert!(
            flag_suggestion(&s.clone(), &vec![Str::lit("--depht")]) == Some(Str::lit("--depth"))
        );
        assert!(matches!(flag_suggestion(&s, &vec![Str::lit("--Z")]), None));
        let a: Spec = app();
        assert!(sub_suggestion(&a.clone(), &vec![Str::lit("buld")]) == Some(Str::lit("build")));
        assert!(sub_suggestion(&a.clone(), &vec![Str::lit("deployy")]) == Some(Str::lit("deploy")));
        assert!(matches!(sub_suggestion(&a, &vec![Str::lit("nope")]), None));
        Ok(())
    });
}

/// A negation an author spells by hand is a flag a token can misspell, and a command the entered
/// path routes into through its default action owns options a typo at the parent still meant.
#[test]
fn a_hand_written_negation_and_a_default_action_s_options_are_suggested() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("encoder"), Str::new());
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
                    negate: vec![Str::lit("-N"), Str::lit("--no-encoding")],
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
        assert!(
            flag_suggestion(&s.clone(), &vec![Str::lit("--no-encodng")])
                == Some(Str::lit("--no-encoding"))
        );
        // A short negation has no long spelling to offer.
        assert!(matches!(flag_suggestion(&s, &vec![Str::lit("--N")]), None));
        let mut v: Spec = root(Str::lit("viewer"), Str::new());
        let _ = sub(&mut v, ROOT_CMD, Str::lit("note"), Str::lit("Pin a note."));
        let action: CmdId = default_sub(&mut v, ROOT_CMD, Str::lit("Open something."));
        let _ = arg(
            &mut v,
            action,
            Str::lit("serve"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("serve"),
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
        let _ = sub(&mut v, ROOT_CMD, Str::lit("clear"), Str::lit("Clear it."));
        assert!(
            flag_suggestion(&v.clone(), &vec![Str::lit("--serv")]) == Some(Str::lit("--serve"))
        );
        // A sibling the path never routes into stays out of reach.
        assert!(matches!(
            flag_suggestion(&v, &vec![Str::lit("--clera")]),
            None
        ));
        Ok(())
    });
}

#[test]
fn flag_suggestions_keep_negated_aliases_only_where_the_scanner_accepts_them() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("verbose"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    negatable: true,
                    aliases: vec![Str::lit("details"), Str::lit("no-wrap"), Str::lit("+debug")],
                    short: Str::new(),
                    long: Str::new(),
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
                    aliases: vec![Str::lit("silent")],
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
        assert!(
            flag_suggestion(&s, &vec![Str::lit("--nodetails")]) == Some(Str::lit("--no-details"))
        );
        assert!(
            flag_suggestion(&s, &vec![Str::lit("--no-detials")]) == Some(Str::lit("--no-details"))
        );
        assert!(matches!(
            flag_suggestion(&s, &vec![Str::lit("--no-silnet")]),
            None
        ));
        assert!(matches!(
            flag_suggestion(&s, &vec![Str::lit("--no-no-warp")]),
            None
        ));
        assert!(matches!(
            flag_suggestion(&s, &vec![Str::lit("--no-+deubg")]),
            None
        ));
        let run = sub(&mut s, ROOT_CMD, Str::lit("run"), Str::new());
        let _ = arg(
            &mut s,
            run,
            Str::lit("summary"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("--no-details")],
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
        assert!(matches!(
            flag_suggestion(&s, &vec![Str::lit("run"), Str::lit("--no-detials")]),
            None
        ));
        assert!(
            flag_suggestion(&s, &vec![Str::lit("run"), Str::lit("--detials")])
                == Some(Str::lit("--details"))
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("info"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("--details")],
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
        assert!(matches!(
            flag_suggestion(&s, &vec![Str::lit("--detials")]),
            None
        ));
        assert!(
            flag_suggestion(&s, &vec![Str::lit("--no-detials")]) == Some(Str::lit("--no-details"))
        );
        // Same-argument exact-token alias shadows the generated negation with positive polarity.
        let mut same = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut same,
            ROOT_CMD,
            Str::lit("verbose"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    negatable: true,
                    aliases: vec![Str::lit("details"), Str::lit("--no-details")],
                    short: Str::new(),
                    long: Str::new(),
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
        assert!(
            texts(
                &matches(same.clone(), &vec![Str::lit("--no-details")])?,
                ROOT_CMD,
                "verbose"
            ) == vec![Str::lit("true")]
        );
        assert!(matches!(
            flag_suggestion(&same, &vec![Str::lit("--no-detials")]),
            None
        ));
        assert!(
            flag_suggestion(&same, &vec![Str::lit("--detials")]) == Some(Str::lit("--details"))
        );
        Ok(())
    });
}

#[test]
fn a_refused_line_carries_the_same_clap_block_its_renderer_writes() {
    rt::testing::check(|| {
        let s: Spec = app();
        let got: Usage = match 'try_2: {
            let _ = match matches(s.clone(), &vec![Str::lit("extra")]) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have been refused")))
        } {
            Ok(v) => v,
            Err(u) => u,
        };
        assert_eq!(got.code, 2);
        assert!(matches!(got.kind, UsageKind::Error(..)));
        assert_eq!(
            &*show(got),
            "error: unrecognized subcommand 'extra'\n\nUsage: app [OPTIONS] <COMMAND>\n\nFor more information, try '--help'.\n"
        );
        Ok(())
    });
}

/// The JSON keys one rendered error carries, every one optional so any line decodes.
#[derive(Clone, Debug)]
pub struct Line {
    pub kind: Option<Str>,
    pub cmd: Option<Str>,
    pub flag: Option<Str>,
    pub display: Option<Str>,
    pub suggestion: Option<Str>,
    pub value: Option<Str>,
    pub need: Option<u64>,
    pub got: Option<u64>,
}

#[test]
fn the_json_line_decodes_as_one_object() {
    rt::testing::check(|| {
        let s: Spec = gfind();
        let err: ParseError = ParseError::MissingValue {
            cmd: ROOT_CMD,
            arg: Some(arg_id(&s, "replace")),
            flag: Str::lit("-r"),
            need: 1,
            got: 0,
        };
        let text: Str = json(&s, &err);
        let line: Line = rt::json::decode::<Line>(&text)?;
        let kind = line.kind.as_deref().unwrap_or("");
        let flag = line.flag.as_deref().unwrap_or("");
        let shown = line.display.as_deref().unwrap_or("");
        let need: u64 = line.need.unwrap_or(0);
        let got: u64 = line.got.unwrap_or(0);
        assert_eq!(AsRef::<str>::as_ref(&kind), "missing_value");
        assert_eq!(AsRef::<str>::as_ref(&flag), "-r");
        assert_eq!(AsRef::<str>::as_ref(&shown), "--replace <REPLACE>");
        assert_eq!(need, 1);
        assert_eq!(got, 0);
        assert!(matches!(line.suggestion, None));
        Ok(())
    });
}

#[test]
fn unknown_flags_suggest_the_exact_long_option_on_wrong_dash_count() {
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
        // Three leading dashes still suggest the exact option name, not its neighbor.
        assert!(
            flag_suggestion(&s.clone(), &vec![Str::lit("---format")]) == Some(Str::lit("--format"))
        );
        assert!(matches!(
            flag_suggestion(&s, &vec![Str::lit("--foo")]),
            None
        ));
        Ok(())
    });
}

#[test]
fn typo_suggestions_omit_hidden_flags_options_and_subcommands() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("app"), Str::lit("Demo CLI"));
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
            Str::lit("trace"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("trace"),
                    aliases: vec![Str::lit("tracing")],
                    negatable: true,
                    short: Str::new(),
                    default: None,
                },
                opts: ArgOptions {
                    negate: vec![Str::lit("--quiet-trace")],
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
                hidden: true,
                help: Str::new(),
                section: Str::new(),
                short_help: true,
                complete: Str::new(),
                choices: Vec::new(),
            },
        );
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("secret_mode"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("secret-mode"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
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
        let build = sub(&mut s, ROOT_CMD, Str::lit("build"), Str::lit("Build app"));
        let def_hid = default_sub(&mut s, build, Str::lit("Hidden default"));
        hide(&mut s, def_hid);
        let _ = arg(
            &mut s,
            def_hid,
            Str::lit("item"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Positional {
                    value_name: Str::lit("ITEM"),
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
            def_hid,
            Str::lit("def_secret"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("def-secret"),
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
        let under = sub(
            &mut s,
            def_hid,
            Str::lit("under"),
            Str::lit("Visible child under hidden default"),
        );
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
        let wrap = sub(&mut s, ROOT_CMD, Str::lit("wrap"), Str::lit("Wrap app"));
        let wrap_def = default_sub(&mut s, wrap, Str::lit("Hidden default without positionals"));
        hide(&mut s, wrap_def);
        let _ = sub(
            &mut s,
            wrap_def,
            Str::lit("inner"),
            Str::lit("Visible child under hidden default"),
        );
        let diags = sub_aliased(
            &mut s,
            ROOT_CMD,
            Str::lit("diags"),
            vec![Str::lit("diagnose")],
            Str::lit("Internal diagnostics"),
        );
        hide(&mut s, diags);
        assert!(flag_suggestion(&s, &vec![Str::lit("--verbos")]) == Some(Str::lit("--verbose")));
        let bad_flags = [
            "--trce",
            "---trace",
            "--tracng",
            "--no-trce",
            "--quiet-trce",
            "--secret-mod",
        ];
        for &bad in bad_flags.iter() {
            assert!(matches!(flag_suggestion(&s, &vec![rt::owned(&bad)]), None));
        }
        assert!(matches!(
            flag_suggestion(&s, &vec![Str::lit("build"), Str::lit("--def-secrt")]),
            None
        ));
        assert!(matches!(
            flag_suggestion(
                &s,
                &vec![Str::lit("build"), Str::lit("val"), Str::lit("--def-secrt")]
            ),
            None
        ));
        assert!(
            flag_suggestion(
                &s,
                &vec![Str::lit("build"), Str::lit("val"), Str::lit("--verbos")]
            ) == Some(Str::lit("--verbose"))
        );
        assert!(
            flag_suggestion(
                &s,
                &vec![
                    Str::lit("build"),
                    Str::lit("val"),
                    Str::lit("under"),
                    Str::lit("--under-flg")
                ]
            ) == Some(Str::lit("--under-flag"))
        );
        assert!(matches!(
            flag_suggestion(
                &s,
                &vec![
                    Str::lit("build"),
                    Str::lit("val"),
                    Str::lit("under"),
                    Str::lit("--def-secrt")
                ]
            ),
            None
        ));
        assert!(matches!(
            sub_suggestion(&s, &vec![Str::lit("wrap"), Str::lit("innr")]),
            None
        ));
        assert!(sub_suggestion(&s, &vec![Str::lit("buil")]) == Some(Str::lit("build")));
        assert!(matches!(sub_suggestion(&s, &vec![Str::lit("diag")]), None));
        assert!(matches!(
            sub_suggestion(&s, &vec![Str::lit("diagnos")]),
            None
        ));
        let _ = matches(
            s.clone(),
            &vec![
                Str::lit("--trace"),
                Str::lit("--secret-mode"),
                Str::lit("ok"),
                Str::lit("diags"),
            ],
        )?;
        let _ = matches(
            s,
            &vec![
                Str::lit("build"),
                Str::lit("val"),
                Str::lit("under"),
                Str::lit("--under-flag"),
            ],
        )?;
        Ok(())
    });
}

#[test]
fn typo_suggestions_include_active_built_in_flags_and_respect_version_and_shadowing() {
    rt::testing::check(|| {
        let mut base = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut base,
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
            &mut base,
            ROOT_CMD,
            Str::lit("held"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("held"),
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
        let _ = sub(&mut base, ROOT_CMD, Str::lit("run"), Str::new());
        // Unversioned spec offers --help and --help-all, never --version.
        assert!(flag_suggestion(&base, &vec![Str::lit("--hlep")]) == Some(Str::lit("--help")));
        assert!(flag_suggestion(&base, &vec![Str::lit("---help")]) == Some(Str::lit("--help")));
        assert!(
            flag_suggestion(&base, &vec![Str::lit("--help-al")]) == Some(Str::lit("--help-all"))
        );
        assert!(
            flag_suggestion(&base, &vec![Str::lit("--verison")]) == Some(Str::lit("--verbose"))
        );
        // Declared flags win distance ties against built-ins.
        assert!(flag_suggestion(&base, &vec![Str::lit("--helx")]) == Some(Str::lit("--held")));
        // Versioned spec prefers --version (distance 1) over --verbose (distance 3), including subcmds.
        let ver = with_version(base, "1.0.0");
        assert!(flag_suggestion(&ver, &vec![Str::lit("--verison")]) == Some(Str::lit("--version")));
        assert!(
            flag_suggestion(&ver, &vec![Str::lit("---version")]) == Some(Str::lit("--version"))
        );
        assert!(
            flag_suggestion(&ver, &vec![Str::lit("run"), Str::lit("--verison")])
                == Some(Str::lit("--version"))
        );
        // Hidden or exact-alias overrides suppress the built-in suggestion.
        let mut shadowed = with_version(root(Str::lit("app"), Str::new()), "1.0.0");
        let _ = arg(
            &mut shadowed,
            ROOT_CMD,
            Str::lit("version"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("version"),
                    short: Str::new(),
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
        let _ = arg(
            &mut shadowed,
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
        let _ = arg(
            &mut shadowed,
            ROOT_CMD,
            Str::lit("all_help"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("help-all"),
                    short: Str::new(),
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
        assert!(matches!(
            flag_suggestion(&shadowed, &vec![Str::lit("--verison")]),
            None
        ));
        assert!(matches!(
            flag_suggestion(&shadowed, &vec![Str::lit("--hlep")]),
            None
        ));
        assert!(matches!(
            flag_suggestion(&shadowed, &vec![Str::lit("--help-al")]),
            None
        ));
        Ok(())
    });
}
