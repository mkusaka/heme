use super::*;
use crate::ErrorStyle;
use crate::spec::ArgId;

/// A flag with short `short`, its long name from the field.
fn flag(short: &str) -> Attrs {
    Attrs::flag().short(short)
}

/// A value option with short `short`, its long name from the field.
fn opt(short: &str) -> Attrs {
    Attrs::option().short(short)
}

/// A positional operand.
fn pos() -> Attrs {
    Attrs::positional()
}

/// A search tool: a required `PATTERN`, repeated `FILES`, and five options to misspell.
fn gfind() -> Spec {
    let mut s = Spec::new("gfind", "Searches files.");
    s.arg(ROOT, "pattern", Kind::One, pos());
    s.arg(ROOT, "files", Kind::Many, pos());
    s.arg(ROOT, "verbose", Kind::Flag, flag("v"));
    s.arg(ROOT, "replace", Kind::Maybe, opt("r"));
    s.arg(ROOT, "encoding", Kind::Maybe, opt("E"));
    s.arg(ROOT, "depth", Kind::Maybe, opt("d"));
    s.arg(ROOT, "max_count", Kind::Maybe, opt("m"));
    s
}

/// A command with two subcommands and one flag, and no operand: `--` would not help here.
fn app() -> Spec {
    let mut s = Spec::new("app", "Does things.");
    s.sub(ROOT, "build", "Builds it.");
    s.sub(ROOT, "deploy", "Deploys it.");
    s.arg(ROOT, "verbose", Kind::Flag, flag("v"));
    s
}

fn arg_id(s: &Spec, field: &str) -> ArgId {
    s.find_arg(ROOT, field).unwrap()
}

fn parse_err<const N: usize>(s: &Spec, args: [&str; N]) -> ParseError {
    let u = refused(matches(s.clone(), &args));
    error_of(&u).clone()
}

/// What an unknown flag may have meant.
fn flag_suggestion<const N: usize>(s: &Spec, args: [&str; N]) -> Option<String> {
    match parse_err(s, args) {
        ParseError::UnknownFlag { suggestion, .. } => suggestion,
        e => panic!("{e:?}"),
    }
}
fn sub_suggestion<const N: usize>(s: &Spec, args: [&str; N]) -> Option<String> {
    match parse_err(s, args) {
        ParseError::UnknownSubcommand { suggestion, .. } => suggestion,
        e => panic!("{e:?}"),
    }
}

fn clap(s: &Spec, err: &ParseError) -> String {
    s.render_error(err, &ErrorStyle::Clap)
}
fn compact(s: &Spec, err: &ParseError, prefix: &str) -> String {
    let prefix = prefix.into();
    s.render_error(err, &ErrorStyle::Compact { prefix })
}
fn json(s: &Spec, err: &ParseError) -> String {
    s.render_error(err, &ErrorStyle::Json)
}

const GFIND_TAIL: &str =
    "\n\nUsage: gfind [OPTIONS] <PATTERN> [FILES]...\n\nFor more information, try '--help'.\n";
const APP_TAIL: &str =
    "\n\nUsage: app [OPTIONS] <COMMAND>\n\nFor more information, try '--help'.\n";

#[test]
fn unknown_flag() {
    let s = app();
    let err = parse_err(&s, ["--bogus"]);
    assert!(clap(&s, &err) == format!("error: unexpected argument '--bogus' found{}", APP_TAIL));
    assert!(compact(&s, &err, "app") == "app: unrecognized flag '--bogus'\n");
    assert!(json(&s, &err) == "{\"kind\":\"unknown_flag\",\"cmd\":\"app\",\"flag\":\"--bogus\"}\n");
}

#[test]
fn unknown_flag_teaches_a_close_name_and_the_double_dash_tip() {
    let s = gfind();
    let close = parse_err(&s, ["--verbos"]);
    assert!(
        clap(&s, &close)
            == format!(
                "error: unexpected argument '--verbos' found\n\n  tip: a similar argument exists: '--verbose'{}",
                GFIND_TAIL
            )
    );
    assert!(
        compact(&s, &close, "gfind")
            == "gfind: unrecognized flag '--verbos' (did you mean '--verbose'?)\n"
    );
    let far = parse_err(&s, ["--bogus"]);
    assert!(
        clap(&s, &far)
            == format!(
                "error: unexpected argument '--bogus' found\n\n  tip: to pass '--bogus' as a value, use '-- --bogus'{}",
                GFIND_TAIL
            )
    );
    let close_json = parse_err(&s, ["--verbos"]);
    assert!(
        json(&gfind(), &close_json)
            == "{\"kind\":\"unknown_flag\",\"cmd\":\"gfind\",\"flag\":\"--verbos\",\"suggestion\":\"--verbose\"}\n"
    );
}

#[test]
fn unknown_subcommand() {
    let s = app();
    let err = parse_err(&s, ["buld"]);
    assert!(
        clap(&s, &err)
            == format!(
                "error: unrecognized subcommand 'buld'\n\n  tip: a similar subcommand exists: 'build'{}",
                APP_TAIL
            )
    );
    assert!(
        compact(&s, &err, "app") == "app: unrecognized subcommand 'buld' (did you mean 'build'?)\n"
    );
    assert!(
        json(&s, &err)
            == "{\"kind\":\"unknown_subcommand\",\"cmd\":\"app\",\"name\":\"buld\",\"suggestion\":\"build\"}\n"
    );
    let far = parse_err(&s, ["nope"]);
    assert!(clap(&s, &far) == format!("error: unrecognized subcommand 'nope'{}", APP_TAIL));
    assert!(
        json(&s, &far) == "{\"kind\":\"unknown_subcommand\",\"cmd\":\"app\",\"name\":\"nope\"}\n"
    );
}

#[test]
fn unexpected_argument() {
    let s = gfind();
    let err = ParseError::UnexpectedArgument {
        cmd: ROOT,
        token: "extra".into(),
    };
    assert!(clap(&s, &err) == format!("error: unexpected argument 'extra' found{}", GFIND_TAIL));
    assert!(compact(&s, &err, "gfind") == "gfind: unexpected argument 'extra'\n");
    assert!(
        json(&s, &err)
            == "{\"kind\":\"unexpected_argument\",\"cmd\":\"gfind\",\"token\":\"extra\"}\n"
    );
}

#[test]
fn unexpected_value() {
    let s = app();
    let err = ParseError::UnexpectedValue {
        cmd: ROOT,
        arg: None,
        flag: "--help".into(),
        value: "true".into(),
    };
    assert!(
        clap(&s, &err)
            == format!(
                "error: unexpected value 'true' for '--help' found; no more were expected{}",
                APP_TAIL
            )
    );
    assert!(compact(&s, &err, "app") == "app: flag '--help' takes no value\n");
    assert!(
        json(&s, &err)
            == "{\"kind\":\"unexpected_value\",\"cmd\":\"app\",\"flag\":\"--help\",\"value\":\"true\"}\n"
    );
}

#[test]
fn missing_value() {
    let s = gfind();
    let err = ParseError::MissingValue {
        cmd: ROOT,
        arg: Some(arg_id(&s, "replace")),
        flag: "-r".into(),
        need: 1,
        got: 0,
    };
    assert!(
        clap(&s, &err)
            == format!(
                "error: a value is required for '--replace <REPLACE>' but none was supplied{}",
                GFIND_TAIL
            )
    );
    assert!(compact(&s, &err, "gfind") == "gfind: flag '-r' requires a value\n");
    assert!(
        json(&s, &err)
            == "{\"kind\":\"missing_value\",\"cmd\":\"gfind\",\"flag\":\"-r\",\"display\":\"--replace <REPLACE>\",\"need\":1,\"got\":0}\n"
    );
    let two = ParseError::MissingValue {
        cmd: ROOT,
        arg: Some(arg_id(&s, "depth")),
        flag: "--depth".into(),
        need: 2,
        got: 1,
    };
    assert!(
        clap(&s, &two)
            == format!(
                "error: 2 values are required for '--depth <DEPTH>' but only 1 was supplied{}",
                GFIND_TAIL
            )
    );
    assert!(compact(&s, &two, "gfind") == "gfind: flag '--depth' requires 2 values, got 1\n");
}

#[test]
fn invalid_value() {
    let s = gfind();
    let err = ParseError::InvalidValue {
        cmd: ROOT,
        arg: arg_id(&s, "encoding"),
        flag: "-E".into(),
        raw: "x".into(),
        expected: "auto, none or utf-8".into(),
        detail: "unknown encoding 'x'".into(),
    };
    assert!(
        clap(&s, &err)
            == format!(
                "error: invalid value 'x' for '--encoding <ENCODING>': unknown encoding 'x'{}",
                GFIND_TAIL
            )
    );
    assert!(compact(&s, &err, "gfind") == "gfind: error parsing flag -E: unknown encoding 'x'\n");
    assert!(
        json(&s, &err)
            == "{\"kind\":\"invalid_value\",\"cmd\":\"gfind\",\"flag\":\"-E\",\"display\":\"--encoding <ENCODING>\",\"value\":\"x\",\"expected\":\"auto, none or utf-8\",\"detail\":\"unknown encoding 'x'\"}\n"
    );
    let plain = ParseError::InvalidValue {
        cmd: ROOT,
        arg: arg_id(&s, "encoding"),
        flag: "--encoding".into(),
        raw: "x".into(),
        expected: "auto, none or utf-8".into(),
        detail: String::new(),
    };
    assert!(
        clap(&s, &plain)
            == format!(
                "error: invalid value 'x' for '--encoding <ENCODING>': expected auto, none or utf-8{}",
                GFIND_TAIL
            )
    );
    assert!(
        compact(&s, &plain, "gfind")
            == "gfind: error parsing flag --encoding: auto, none or utf-8\n"
    );
}

#[test]
fn duplicate() {
    let s = gfind();
    let err = ParseError::Duplicate {
        cmd: ROOT,
        arg: arg_id(&s, "depth"),
        flag: "--depth".into(),
    };
    assert!(
        clap(&s, &err)
            == format!(
                "error: the argument '--depth <DEPTH>' cannot be used multiple times{}",
                GFIND_TAIL
            )
    );
    assert!(compact(&s, &err, "gfind") == "gfind: flag '--depth' given more than once\n");
    assert!(
        json(&s, &err)
            == "{\"kind\":\"duplicate\",\"cmd\":\"gfind\",\"flag\":\"--depth\",\"display\":\"--depth <DEPTH>\"}\n"
    );
}

#[test]
fn missing_required() {
    let s = gfind();
    let missing = vec![arg_id(&s, "pattern"), arg_id(&s, "encoding")];
    let err = ParseError::MissingRequired {
        cmd: ROOT,
        args: missing,
    };
    assert!(
        clap(&s, &err)
            == format!(
                "error: the following required arguments were not provided:\n  <PATTERN>\n  --encoding <ENCODING>{}",
                GFIND_TAIL
            )
    );
    assert!(
        compact(&s, &err, "gfind")
            == "gfind: missing required arguments: <PATTERN>, --encoding <ENCODING>\n"
    );
    assert!(
        json(&s, &err)
            == "{\"kind\":\"missing_required\",\"cmd\":\"gfind\",\"args\":[\"<PATTERN>\",\"--encoding <ENCODING>\"]}\n"
    );
}

#[test]
fn missing_subcommand() {
    let s = app();
    let err = ParseError::MissingSubcommand { cmd: ROOT };
    assert!(
        clap(&s, &err)
            == format!(
                "error: 'app' requires a subcommand but one was not provided{}",
                APP_TAIL
            )
    );
    assert!(compact(&s, &err, "app") == "app: a subcommand is required\n");
    assert!(json(&s, &err) == "{\"kind\":\"missing_subcommand\",\"cmd\":\"app\"}\n");
}

#[test]
fn conflict() {
    let s = gfind();
    let err = ParseError::Conflict {
        cmd: ROOT,
        first: arg_id(&s, "verbose"),
        first_flag: "-v".into(),
        second: arg_id(&s, "depth"),
        second_flag: "--depth".into(),
    };
    assert!(
        clap(&s, &err)
            == format!(
                "error: the argument '--verbose' cannot be used with '--depth <DEPTH>'{}",
                GFIND_TAIL
            )
    );
    assert!(compact(&s, &err, "gfind") == "gfind: flag '-v' cannot be used with '--depth'\n");
    assert!(
        json(&s, &err)
            == "{\"kind\":\"conflict\",\"cmd\":\"gfind\",\"first\":\"-v\",\"second\":\"--depth\"}\n"
    );
}

#[test]
fn missing_dependency() {
    let s = gfind();
    let err = ParseError::MissingDependency {
        cmd: ROOT,
        arg: arg_id(&s, "replace"),
        flag: "-r".into(),
        required: arg_id(&s, "pattern"),
    };
    assert!(
        clap(&s, &err)
            == format!(
                "error: the argument '--replace <REPLACE>' requires '<PATTERN>'{}",
                GFIND_TAIL
            )
    );
    assert!(compact(&s, &err, "gfind") == "gfind: flag '-r' requires '<PATTERN>'\n");
    assert!(
        json(&s, &err)
            == "{\"kind\":\"missing_dependency\",\"cmd\":\"gfind\",\"flag\":\"-r\",\"required\":\"<PATTERN>\"}\n"
    );
}

#[test]
fn custom_message_and_json_escaping() {
    let s = app();
    let err = ParseError::Custom {
        cmd: ROOT,
        message: "count must be positive".into(),
    };
    assert!(clap(&s, &err) == format!("error: count must be positive{}", APP_TAIL));
    assert!(compact(&s, &err, "app") == "app: count must be positive\n");
    assert!(
        json(&s, &err)
            == "{\"kind\":\"custom\",\"cmd\":\"app\",\"message\":\"count must be positive\"}\n"
    );
    let quoted = ParseError::Custom {
        cmd: ROOT,
        message: "a \"quoted\" \\ path".into(),
    };
    assert!(
        json(&s, &quoted)
            == "{\"kind\":\"custom\",\"cmd\":\"app\",\"message\":\"a \\\"quoted\\\" \\\\ path\"}\n"
    );
}

#[test]
fn an_empty_compact_prefix_keeps_the_sentence_alone() {
    let s = gfind();
    let err = ParseError::MissingSubcommand { cmd: ROOT };
    assert!(compact(&s, &err, "") == "a subcommand is required\n");
}

#[test]
fn suggestions_pick_the_closest_flag_and_subcommand() {
    let s = gfind();
    assert!(flag_suggestion(&s, ["--verbos"]).as_deref() == Some("--verbose"));
    assert!(flag_suggestion(&s, ["--depht"]).as_deref() == Some("--depth"));
    assert!(flag_suggestion(&s, ["--Z"]).is_none());
    let a = app();
    assert!(sub_suggestion(&a, ["buld"]).as_deref() == Some("build"));
    assert!(sub_suggestion(&a, ["deployy"]).as_deref() == Some("deploy"));
    assert!(sub_suggestion(&a, ["nope"]).is_none());
}

#[test]
fn a_hand_written_negation_and_a_default_action_s_options_are_suggested() {
    let mut s = Spec::new("encoder", "");
    s.arg(
        ROOT,
        "encoding",
        Kind::Maybe,
        Attrs::option()
            .short("E")
            .default("auto")
            .negate(&["-N", "--no-encoding"]),
    );
    assert!(flag_suggestion(&s, ["--no-encodng"]).as_deref() == Some("--no-encoding"));
    // A short negation has no long spelling to offer.
    assert!(flag_suggestion(&s, ["--N"]).is_none());
    let mut v = Spec::new("viewer", "");
    v.sub(ROOT, "note", "Pin a note.");
    let action = v.default_sub(ROOT, "Open something.");
    v.arg(action, "serve", Kind::Flag, Attrs::flag().long("serve"));
    v.sub(ROOT, "clear", "Clear it.");
    assert!(flag_suggestion(&v, ["--serv"]).as_deref() == Some("--serve"));
    // A sibling the path never routes into stays out of reach.
    assert!(flag_suggestion(&v, ["--clera"]).is_none());
}

#[test]
fn flag_suggestions_keep_negated_aliases_only_where_the_scanner_accepts_them() {
    let mut s = Spec::new("app", "");
    s.arg(
        ROOT,
        "verbose",
        Kind::Flag,
        Attrs::flag()
            .negatable(true)
            .aliases(&["details", "no-wrap", "+debug"]),
    );
    s.arg(
        ROOT,
        "quiet",
        Kind::Flag,
        Attrs::flag().aliases(&["silent"]),
    );
    assert!(flag_suggestion(&s, ["--nodetails"]).as_deref() == Some("--no-details"));
    assert!(flag_suggestion(&s, ["--no-detials"]).as_deref() == Some("--no-details"));
    assert!(flag_suggestion(&s, ["--no-silnet"]).is_none());
    assert!(flag_suggestion(&s, ["--no-no-warp"]).is_none());
    assert!(flag_suggestion(&s, ["--no-+deubg"]).is_none());
    let run = s.sub(ROOT, "run", "");
    s.arg(
        run,
        "summary",
        Kind::Flag,
        Attrs::flag().aliases(&["--no-details"]),
    );
    assert!(flag_suggestion(&s, ["run", "--no-detials"]).is_none());
    assert!(flag_suggestion(&s, ["run", "--detials"]).as_deref() == Some("--details"));
    s.arg(
        ROOT,
        "info",
        Kind::Flag,
        Attrs::flag().aliases(&["--details"]),
    );
    assert!(flag_suggestion(&s, ["--detials"]).is_none());
    assert!(flag_suggestion(&s, ["--no-detials"]).as_deref() == Some("--no-details"));
    // Same-argument exact-token alias shadows the generated negation with positive polarity.
    let mut same = Spec::new("app", "");
    same.arg(
        ROOT,
        "verbose",
        Kind::Flag,
        Attrs::flag()
            .negatable(true)
            .aliases(&["details", "--no-details"]),
    );
    assert!(
        matches(same.clone(), &["--no-details"])
            .unwrap()
            .texts(ROOT, "verbose")
            == ["true"]
    );
    assert!(flag_suggestion(&same, ["--no-detials"]).is_none());
    assert!(flag_suggestion(&same, ["--detials"]).as_deref() == Some("--details"));
}

#[test]
fn a_refused_line_carries_the_same_clap_block_its_renderer_writes() {
    let s = app();
    let got = refused(matches(s.clone(), &["extra"]));
    assert!(got.code == 2);
    assert!(matches!(got.kind, UsageKind::Error(_)));
    assert!(
        got.message
            == "error: unrecognized subcommand 'extra'\n\nUsage: app [OPTIONS] <COMMAND>\n\nFor more information, try '--help'.\n"
    );
}

#[test]
fn the_json_line_decodes_as_one_object() {
    let s = gfind();
    let err = ParseError::MissingValue {
        cmd: ROOT,
        arg: Some(arg_id(&s, "replace")),
        flag: "-r".into(),
        need: 1,
        got: 0,
    };
    let text = json(&s, &err);
    let line: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(line["kind"] == "missing_value");
    assert!(line["flag"] == "-r");
    assert!(line["display"] == "--replace <REPLACE>");
    assert!(line["need"] == 1);
    assert!(line["got"] == 0);
    assert!(line.get("suggestion").is_none());
}

#[test]
fn unknown_flags_suggest_the_exact_long_option_on_wrong_dash_count() {
    let mut s = Spec::new("app", "");
    s.arg(ROOT, "format", Kind::One, Attrs::option().long("format"));
    s.arg(ROOT, "formal", Kind::One, Attrs::option().long("formal"));
    // Three leading dashes still suggest the exact option name, not its neighbor.
    assert!(flag_suggestion(&s, ["---format"]).as_deref() == Some("--format"));
    assert!(flag_suggestion(&s, ["--foo"]).is_none());
}
