//! `std/cli/cli_tests.blood`.
#[allow(unused_imports)]
use crate::tests_expanded_cli::*;
use crate::*;

/// A file viewer: a positional path, a short option with a default, and a flag.
#[derive(Clone, Debug)]
pub struct Lens {
    pub path: Str,
    pub depth: u64,
    pub no_color: bool,
}

/// Repeated and optional values: a list of positionals, a repeated option, a maybe.
#[derive(Clone, Debug)]
pub struct Grep {
    pub pattern: Str,
    pub files: Vec<Str>,
    pub extra: Vec<Str>,
    pub max_count: Option<u64>,
    pub ignore_case: bool,
    pub invert: bool,
}

/// An optional signed value: the shape a `--stale MIN` flag takes at one declaration.
#[derive(Clone, Copy, Debug)]
pub struct Signed {
    pub stale: Option<i64>,
}

/// An option whose value may be empty: `--title ""` is a value given, not a flag.
#[derive(Clone, Debug)]
pub struct Titled {
    pub title: Option<Str>,
}

/// A value with a hand-written `cli.Value` impl: the role `map` plays in Effect CLI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    Auto,
    Always,
    Never,
}
rt::shown_piece!(Color);
impl std::fmt::Display for Color {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Color::Auto => f.write_str("Color.Auto"),
            Color::Always => f.write_str("Color.Always"),
            Color::Never => f.write_str("Color.Never"),
        }
    }
}

impl Value for Color {
    fn kind() -> Kind {
        Kind::One
    }
    fn read(texts: Vec<Str>) -> Result<Color, ValueError> {
        let t: Str = last(&texts);
        if t == "auto" {
            Ok(Color::Auto)
        } else if t == "always" {
            Ok(Color::Always)
        } else if t == "never" {
            Ok(Color::Never)
        } else {
            Err(ValueError {
                text: t,
                expected: Str::lit("auto, always or never"),
                detail: Str::new(),
            })
        }
    }
    fn choices() -> Vec<Str> {
        vec![Str::lit("auto"), Str::lit("always"), Str::lit("never")]
    }
}

/// Options shared by commands, flattened into whichever command holds them.
#[derive(Clone, Copy, Debug)]
pub struct Common {
    pub verbose: bool,
    pub color: Color,
}

/// Subcommands: each variant is one, and its fields are its options.
#[derive(Clone, Debug)]
pub enum Tool {
    Serve(u32),
    Build { target: Str, release: bool },
    Clean,
}

#[derive(Clone, Debug)]
pub struct App {
    pub common: Common,
    pub tool: Tool,
}

pub fn argv(line: &str) -> Vec<Str> {
    if line == "" {
        Vec::new()
    } else {
        rt::text::split(line, " ")
    }
}

/// `line`'s words parsed as `T`.
pub fn read<T: Command>(line: &str) -> Result<T, Usage> {
    parse::<T>(&argv(line))
}

pub fn lens(line: &str) -> Result<Lens, Usage> {
    read::<Lens>(line)
}

pub fn grep(line: &str) -> Result<Grep, Usage> {
    read::<Grep>(line)
}

pub fn app(line: &str) -> Result<App, Usage> {
    read::<App>(line)
}

/// The sentence a rendered usage error opens with: `error: ` dropped and the block cut at its
/// blank line, which is the wording a test pins (the usage line and `--help` hint belong to
/// [[cli.render_error]] and are asserted where they are built).
pub fn head(text: &str) -> Str {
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

/// The message `line` fails with, or `"ok"`.
pub fn message_of<T: Command>(line: &str) -> Str {
    match 'try_1: {
        match read::<T>(line) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(Str::lit("ok"))
    } {
        Ok(v) => v,
        Err(Usage { message, .. }) => head(&message),
    }
}

pub fn lens_says(line: &str) -> Str {
    match 'try_2: {
        match lens(line) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(Str::lit("ok"))
    } {
        Ok(v) => v,
        Err(u) => show(u),
    }
}

pub fn lens_error(line: &str) -> Str {
    message_of::<Lens>(line)
}

pub fn grep_error(line: &str) -> Str {
    message_of::<Grep>(line)
}

pub fn app_error(line: &str) -> Str {
    message_of::<App>(line)
}

/// `code` then the message: `0 Usage: ..` for help, `2 ..` for an error.
pub fn app_says(line: &str) -> Str {
    match 'try_3: {
        match app(line) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        Ok(Str::lit("ok"))
    } {
        Ok(v) => v,
        Err(Usage { message, code, .. }) => {
            let mut out: Str = Str::new();
            rt::text::push_u64(&mut out, code as u64);
            out.push_str(" ");
            out.push_str(&(if code == 0 { message } else { head(&message) }));
            out
        }
    }
}

pub fn no_lens() -> Lens {
    Lens {
        path: Str::new(),
        depth: 0,
        no_color: false,
    }
}

#[test]
fn matches_keeps_the_spec_and_borrows_argv() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("viewer"), Str::new());
        <Lens as Command>::spec(&mut s, ROOT_CMD);
        let args: Vec<Str> = vec![Str::lit("readme")];
        let matched = match 'try_4: {
            let m = match matches(s, &args) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(cmd_name(&m, ROOT_CMD) == "viewer" && last(&texts(&m, ROOT_CMD, "path")) == args[0])
        } {
            Ok(v) => v,
            Err(Usage { .. }) => false,
        };
        assert!(matched);
        Ok(())
    });
}

#[test]
fn long_short_and_flag() {
    rt::testing::check(|| {
        let l: Lens = lens("a.txt -d 3 --no-color").unwrap_or_else(|_| no_lens());
        assert_eq!(&*l.path, "a.txt");
        assert_eq!(l.depth, 3);
        assert!(l.no_color);
        Ok(())
    });
}

#[derive(Clone, Copy, Debug)]
pub struct Paint {
    pub noColor: bool,
}

/// The texts a flag reads back as: a bare hit is `"true"`, and a negated hit is `"false"`.
pub fn flag_text(line: &str) -> Str {
    match 'try_5: {
        let mut s: Spec = root(Str::lit("app"), Str::new());
        <Paint as Command>::spec(&mut s, ROOT_CMD);
        let m = match matches(s, &argv(line)) {
            Ok(v) => v,
            Err(e) => break 'try_5 Err(e),
        };
        Ok(rt::text::join(&texts(&m, ROOT_CMD, "noColor"), ","))
    } {
        Ok(v) => v,
        Err(Usage { message, .. }) => head(&message),
    }
}

#[test]
fn camelcase_fields_derive_kebab_case_flags_only() {
    rt::testing::check(|| {
        assert!(parse::<Paint>(&vec![Str::lit("--no-color")])?.noColor);
        let old = match 'try_7: {
            match parse::<Paint>(&vec![Str::lit("--noColor")]) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            Ok(Str::lit("accepted"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*old, "unexpected argument '--noColor' found");
        Ok(())
    });
}

#[test]
fn a_bare_flag_hit_reads_as_true_and_an_empty_value_is_one_value() {
    rt::testing::check(|| {
        assert_eq!(&*flag_text("--no-color"), "true");
        Ok(())
    });
}

#[test]
fn default_and_absent_flag() {
    rt::testing::check(|| {
        let l: Lens = lens("a.txt").unwrap_or_else(|_| no_lens());
        assert_eq!(&*l.path, "a.txt");
        assert_eq!(l.depth, 1);
        assert!(!l.no_color);
        Ok(())
    });
}

/// What a title read back as: `some:TEXT`, `none`, or the usage message.
pub fn titled(line: &str) -> Str {
    match 'try_8: {
        let t: Titled = match parse::<Titled>(&argv(line)) {
            Ok(v) => v,
            Err(e) => break 'try_8 Err(e),
        };
        Ok(match &t.title {
            Some(value) => rt::text(&[&"some:", &value]),
            None => Str::lit("none"),
        })
    } {
        Ok(v) => v,
        Err(Usage { message, .. }) => head(&message),
    }
}

#[test]
fn an_empty_value_is_a_value_not_an_absent_one() {
    rt::testing::check(|| {
        assert_eq!(&*titled("--title "), "some:");
        assert_eq!(&*titled(""), "none");
        Ok(())
    });
}

#[test]
fn equals_and_attached_values() {
    rt::testing::check(|| {
        let a: Lens = lens("--depth=7 a.txt").unwrap_or_else(|_| no_lens());
        let b: Lens = lens("-d9 a.txt").unwrap_or_else(|_| no_lens());
        let c: Lens = lens("a.txt --depth 4").unwrap_or_else(|_| no_lens());
        assert_eq!(a.depth, 7);
        assert_eq!(b.depth, 9);
        assert_eq!(c.depth, 4);
        assert_eq!(&*a.path, "a.txt");
        Ok(())
    });
}

#[test]
fn double_dash_ends_options() {
    rt::testing::check(|| {
        let l: Lens = lens("-- --no-color").unwrap_or_else(|_| no_lens());
        assert_eq!(&*l.path, "--no-color");
        assert!(!l.no_color);
        Ok(())
    });
}

#[test]
fn an_extra_operand_after_is_unexpected_not_an_unknown_flag_with_a_tip() {
    rt::testing::check(|| {
        assert_eq!(
            &*lens_says("-- a.txt --bogus"),
            "error: unexpected argument '--bogus' found\n\nUsage: lens [OPTIONS] <PATH>\n\nFor more information, try '--help'.\n"
        );
        assert_eq!(
            &*lens_says("-- a.txt -x"),
            "error: unexpected argument '-x' found\n\nUsage: lens [OPTIONS] <PATH>\n\nFor more information, try '--help'.\n"
        );
        let u: Usage = match 'try_9: {
            let _ = match lens("-- a.txt --bogus") {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            Ok(refuse(Str::lit("expected a refusal")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(matches!(
            u.kind,
            UsageKind::Error(ParseError::UnexpectedArgument { .. })
        ));
        Ok(())
    });
}

#[test]
fn clustered_short_flags() {
    rt::testing::check(|| {
        let v: Grep = grep("-iv x")?;
        assert!(v.ignore_case && v.invert && v.pattern == "x");
        Ok(())
    });
}

#[test]
fn missing_required_positional() {
    rt::testing::check(|| {
        assert_eq!(
            &*lens_error("-d 2"),
            "the following required arguments were not provided:\n  <PATH>"
        );
        Ok(())
    });
}

#[test]
fn unknown_long_option() {
    rt::testing::check(|| {
        assert_eq!(
            &*lens_error("a.txt --deep 2"),
            "unexpected argument '--deep' found"
        );
        Ok(())
    });
}

#[test]
fn unknown_short_option() {
    rt::testing::check(|| {
        assert_eq!(&*lens_error("a.txt -x"), "unexpected argument '-x' found");
        Ok(())
    });
}

#[test]
fn extra_positional() {
    rt::testing::check(|| {
        assert_eq!(
            &*lens_error("a.txt b.txt"),
            "unexpected argument 'b.txt' found"
        );
        Ok(())
    });
}

#[test]
fn bad_number_names_the_option() {
    rt::testing::check(|| {
        assert_eq!(
            &*lens_error("a.txt -d deep"),
            "invalid value 'deep' for '--depth <DEPTH>': expected a number"
        );
        Ok(())
    });
}

#[test]
fn option_without_value() {
    rt::testing::check(|| {
        assert_eq!(
            &*lens_error("a.txt -d"),
            "a value is required for '--depth <DEPTH>' but none was supplied"
        );
        Ok(())
    });
}

#[test]
fn option_given_twice() {
    rt::testing::check(|| {
        assert_eq!(
            &*lens_error("a.txt -d 1 -d 2"),
            "the argument '--depth <DEPTH>' cannot be used multiple times"
        );
        Ok(())
    });
}

#[test]
fn flag_with_a_value() {
    rt::testing::check(|| {
        assert_eq!(
            &*lens_error("a.txt --no-color=yes"),
            "unexpected value 'yes' for '--no-color' found; no more were expected"
        );
        Ok(())
    });
}

#[test]
fn error_report_text() {
    rt::testing::check(|| {
        assert_eq!(
            &*lens_says("a.txt -d deep"),
            "error: invalid value 'deep' for '--depth <DEPTH>': expected a number\n\nUsage: lens [OPTIONS] <PATH>\n\nFor more information, try '--help'.\n"
        );
        Ok(())
    });
}

#[test]
fn repeated_option_and_positionals() {
    rt::testing::check(|| {
        let g: Grep = grep("x a b -e y --regexp z c")?;
        assert!(g.files.len() == 3 && g.files[2] == "c" && g.extra.len() == 2 && g.extra[1] == "z");
        Ok(())
    });
}

#[test]
fn optional_value() {
    rt::testing::check(|| {
        let none: Grep = grep("x")?;
        let some: Grep = grep("x -m 5")?;
        let absent: bool = matches!(none.max_count, None);
        let five: bool = matches!(some.max_count, Some(value) if value == 5);
        assert!(absent && five && none.files.is_empty());
        Ok(())
    });
}

#[test]
fn optional_value_reads_as_a_number() {
    rt::testing::check(|| {
        assert_eq!(
            &*grep_error("x -m lots"),
            "invalid value 'lots' for '--max-count <MAX_COUNT>': expected a number"
        );
        Ok(())
    });
}

#[test]
fn an_optional_value_reads_as_a_signed_number() {
    rt::testing::check(|| {
        let minus: Vec<Str> = vec![Str::lit("--stale"), Str::lit("-5")];
        let neg: bool = match 'try_10: {
            let cmd: Signed = match parse::<Signed>(&minus) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            Ok(match cmd.stale {
                Some(value) => value == 0 - 5,
                None => false,
            })
        } {
            Ok(v) => v,
            Err(Usage { .. }) => false,
        };
        let bare: Vec<Str> = Vec::new();
        let absent: bool = match 'try_11: {
            let cmd: Signed = match parse::<Signed>(&bare) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            Ok(match cmd.stale {
                None => true,
                Some(_) => false,
            })
        } {
            Ok(v) => v,
            Err(Usage { .. }) => false,
        };
        assert!(neg && absent);
        Ok(())
    });
}

#[test]
fn subcommand_with_options() {
    rt::testing::check(|| {
        let a: App = app("-v serve -p 9000")?;
        assert!(
            a.common.verbose
                && matches!(&a.tool, Tool::Serve(port) if *port == 9000 && a.common.color == Color::Auto)
        );
        Ok(())
    });
}

#[test]
fn subcommand_positional_and_flag() {
    rt::testing::check(|| {
        let a: App = app("build site --release --color never")?;
        assert!(
            matches!(&a.tool, Tool::Build { target, release } if target == "site" && *release && a.common.color == Color::Never && !a.common.verbose)
        );
        Ok(())
    });
}

#[test]
fn unit_subcommand_and_parent_option_after_it() {
    rt::testing::check(|| {
        let a: App = app("clean -v")?;
        assert!(matches!(a.tool, Tool::Clean) && a.common.verbose);
        Ok(())
    });
}

#[test]
fn subcommand_default() {
    rt::testing::check(|| {
        let a: App = app("serve")?;
        assert!(matches!(&a.tool, Tool::Serve(port) if *port == 8080));
        Ok(())
    });
}

#[test]
fn missing_subcommand() {
    rt::testing::check(|| {
        assert_eq!(
            &*app_error("-v"),
            "'app' requires a subcommand but one was not provided"
        );
        Ok(())
    });
}

#[test]
fn custom_value_error() {
    rt::testing::check(|| {
        assert_eq!(
            &*app_error("--color purple clean"),
            "invalid value 'purple' for '--color <COLOR>': expected auto, always or never"
        );
        Ok(())
    });
}

#[test]
fn u32_range() {
    rt::testing::check(|| {
        assert_eq!(
            &*app_error("serve -p 4294967296"),
            "invalid value '4294967296' for '--port <PORT>': expected a number at most 4294967295"
        );
        Ok(())
    });
}

#[test]
fn option_of_another_subcommand_is_unknown() {
    rt::testing::check(|| {
        assert_eq!(
            &*app_error("build site -p 1"),
            "unexpected argument '-p' found"
        );
        Ok(())
    });
}

#[test]
fn lens_help() {
    rt::testing::check(|| {
        assert_eq!(
            &*lens_says("--help"),
            "A file viewer: a positional path, a short option with a default, and a flag.\n\nUsage: lens [OPTIONS] <PATH>\n\nArguments:\n  <PATH>  The file to open\n\nOptions:\n  -d, --depth <DEPTH>  How deep to expand [default: 1]\n      --no-color       Print without color\n  -h, --help           Print help\n"
        );
        Ok(())
    });
}

#[test]
fn an_error_before_help_still_reports() {
    rt::testing::check(|| {
        assert_eq!(
            &*lens_says("-x -h"),
            "error: unexpected argument '-x' found\n\n  tip: to pass '-x' as a value, use '-- -x'\n\nUsage: lens [OPTIONS] <PATH>\n\nFor more information, try '--help'.\n"
        );
        assert_eq!(&*lens_says("a.txt -h"), &*lens_says("--help"));
        Ok(())
    });
}

#[test]
fn app_help() {
    rt::testing::check(|| {
        assert_eq!(
            &*app_says("-h"),
            "0 Usage: app [OPTIONS] <COMMAND>\n\nCommands:\n  serve  Serve the site\n  build  Build it\n  clean  Remove build output\n\nOptions:\n  -v, --verbose        Say more\n      --color <COLOR>  When to color output [default: auto] [possible values: auto, always, never]\n  -h, --help           Print help\n"
        );
        Ok(())
    });
}

#[test]
fn subcommand_help() {
    rt::testing::check(|| {
        assert_eq!(
            &*app_says("build --help"),
            "0 Build it\n\nUsage: app build [OPTIONS] <TARGET>\n\nArguments:\n  <TARGET>  What to build\n\nOptions:\n      --release  Optimize\n  -h, --help     Print help\n\nGlobal Options:\n  -v, --verbose        Say more\n      --color <COLOR>  When to color output [default: auto] [possible values: auto, always, never]\n"
        );
        Ok(())
    });
}

#[test]
fn grep_help() {
    rt::testing::check(|| {
        assert!(
            (match 'try_12: {
                match grep("--help") {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Usage {
                    message,
                    usage,
                    code,
                    ..
                }) =>
                    code == 0
                        && usage == "Usage: grep [OPTIONS] <PATTERN> [FILES]..."
                        && message
                            == "Repeated and optional values: a list of positionals, a repeated option, a maybe.\n\nUsage: grep [OPTIONS] <PATTERN> [FILES]...\n\nArguments:\n  <PATTERN>   What to look for\n  [FILES]...  Files to search\n\nOptions:\n  -e, --regexp <EXTRA>         Another pattern\n  -m, --max-count <MAX_COUNT>  Stop after this many\n  -i, --ignore-case\n  -v, --invert\n  -h, --help                   Print help\n",
            })
        );
        Ok(())
    });
}

/// A port a server may listen on: a number from 1 to 65535, and an HTTP status. Their `Command`
/// impls are derived from the types: `cli` reads each base number and checks the rule with the
/// predicate the loader derived from it.
pub type Port = u16;
/// The rule of `Port`.
#[allow(non_snake_case)]
pub fn Port(v: u16) -> u16 {
    assert!(1 <= v, "Port");
    v
}

pub type Status = u16;
/// The rule of `Status`.
#[allow(non_snake_case)]
pub fn Status(v: u16) -> u16 {
    assert!(100 <= v && v <= 599, "Status");
    v
}

#[derive(Clone, Copy, Debug)]
pub struct Serve {
    pub port: u16,
    pub status: u16,
}

pub fn serve(line: &str) -> Result<Serve, Usage> {
    parse::<Serve>(&argv(line))
}

pub fn serve_error(line: &str) -> Str {
    match 'try_13: {
        match serve(line) {
            Ok(v) => v,
            Err(e) => break 'try_13 Err(e),
        };
        Ok(Str::lit("ok"))
    } {
        Ok(v) => v,
        Err(Usage { message, .. }) => head(&message),
    }
}

#[test]
fn a_refined_option_checks_its_rule() {
    rt::testing::check(|| {
        let s: Serve = serve("-p 8080")?;
        assert_eq!(s.port as u64, 8080);
        assert_eq!(s.status as u64, 200);
        assert_eq!(serve("-p 8080 --code 404")?.status as u64, 404);
        assert_eq!(
            &*serve_error("-p 0"),
            "invalid value '0' for '--port <PORT>': expected Port (1 <= self)"
        );
        assert_eq!(
            &*serve_error("-p 8080 --code 700"),
            "invalid value '700' for '--code <STATUS>': expected Status (100 <= self && self <= 599)"
        );
        assert_eq!(
            &*serve_error("-p 70000"),
            "invalid value '70000' for '--port <PORT>': expected a number at most 65535"
        );
        Ok(())
    });
}

/// A count, at least one by rule: a refined positional, the shape the tour's command enum
/// worked around with a plain `u64` (FINDINGS §8). `cli.Command` reads the base number and
/// checks the rule with the predicate the loader derived from it.
pub type Tally = u64;
/// The rule of `Tally`.
#[allow(non_snake_case)]
pub fn Tally(v: u64) -> u64 {
    assert!(v >= 1, "Tally");
    v
}

#[derive(Clone, Copy, Debug)]
pub struct Once {
    pub times: u64,
}

pub fn once(line: &str) -> Result<Once, Usage> {
    parse::<Once>(&argv(line))
}

pub fn once_error(line: &str) -> Str {
    match 'try_14: {
        match once(line) {
            Ok(v) => v,
            Err(e) => break 'try_14 Err(e),
        };
        Ok(Str::lit("ok"))
    } {
        Ok(v) => v,
        Err(Usage { message, .. }) => head(&message),
    }
}

#[test]
fn a_refined_positional_checks_its_rule() {
    rt::testing::check(|| {
        let o: Once = once("3")?;
        let raw: u64 = o.times;
        assert_eq!(raw, 3);
        assert_eq!(
            &*once_error("0"),
            "invalid value '0' for '<TIMES>': expected Tally (self >= 1)"
        );
        assert_eq!(
            &*once_error("x"),
            "invalid value 'x' for '<TIMES>': expected a number"
        );
        Ok(())
    });
}

/// The fn-target case (b2516): a function's parameters become its options, so a refined
/// parameter goes through the same base-read and rule check a struct's field does. The derived
/// program entry is the artifact (a fn derive's artifact is the function itself): it reads argv,
/// checks `-t` against the rule, and calls this fn with the kept value. No test block can drive
/// the entry (it reads the process's own argv), so the load is the test — a fn derive that
/// mishandled a refined parameter refuses here.
pub fn tally_cmd(times: u64) -> u8 {
    let raw: u64 = times;
    if raw > 1 { 1 } else { 0 }
}

/// A viewer with a default root action (`Browse`) alongside remote-control subcommands (`Open`,
/// `Note`, `Clear`): the shape `b2-lens` uses.
#[derive(Clone, Debug)]
pub enum Viewer {
    Browse {
        index: Option<Str>,
        slow: Option<u64>,
    },
    Open {
        def: Str,
        line: Option<u64>,
    },
    Note {
        def: Str,
        text: Str,
        line: Option<u64>,
    },
    Clear,
}

#[derive(Clone, Debug)]
pub struct SharedViewer {
    pub common: Common,
    pub cmd: Viewer,
}

pub fn viewer(line: &str) -> Result<Viewer, Usage> {
    parse_versioned::<Viewer>("b2-lens", "", &argv(line))
}

pub fn viewer_outcome(line: &str) -> Str {
    match 'try_15: {
        match viewer(line) {
            Ok(v) => v,
            Err(e) => break 'try_15 Err(e),
        };
        Ok(Str::lit("ok"))
    } {
        Ok(v) => v,
        Err(Usage {
            message,
            usage,
            code,
            ..
        }) => {
            let mut out: Str = Str::new();
            rt::text::push_u64(&mut out, code as u64);
            out.push_str("|");
            out.push_str(&usage);
            out.push_str("|");
            out.push_str(&(if code == 0 { message } else { head(&message) }));
            out
        }
    }
}

#[test]
fn root_action_bare_and_folders() {
    rt::testing::check(|| {
        let bare: Viewer = viewer("")?;
        assert!(
            (match bare {
                Viewer::Browse { index, slow } => !index.is_some() && !slow.is_some(),
                _ => false,
            })
        );
        let dot_note: Viewer = viewer("./note")?;
        assert!(
            (match dot_note {
                Viewer::Browse {
                    index: Some(value),
                    slow,
                } => value == "./note" && !slow.is_some(),
                _ => false,
            })
        );
        let folder: Viewer = viewer("src/main.blood")?;
        assert!(
            (match folder {
                Viewer::Browse {
                    index: Some(value),
                    slow: _,
                } => value == "src/main.blood",
                _ => false,
            })
        );
        let empty_tok: Viewer = parse_versioned::<Viewer>("b2-lens", "", &vec![Str::new()])?;
        assert!(
            (match empty_tok {
                Viewer::Browse {
                    index: Some(value),
                    slow: _,
                } => value == "",
                _ => false,
            })
        );
        Ok(())
    });
}

#[test]
fn root_action_note_subcommand_never_falls_back() {
    rt::testing::check(|| {
        assert_eq!(
            &*viewer_outcome("note"),
            "2|Usage: b2-lens note [OPTIONS] <DEF> <TEXT>|the following required arguments were not provided:\n  <DEF>\n  <TEXT>"
        );
        assert_eq!(
            &*viewer_outcome("note app.main"),
            "2|Usage: b2-lens note [OPTIONS] <DEF> <TEXT>|the following required arguments were not provided:\n  <TEXT>"
        );
        let valid: Viewer = viewer("note app.main check -l 7")?;
        assert!(
            (match valid {
                Viewer::Note {
                    def,
                    text,
                    line: Some(value),
                } => def == "app.main" && text == "check" && value == 7,
                _ => false,
            })
        );
        assert_eq!(
            &*viewer_outcome("./first note"),
            "2|Usage: b2-lens [OPTIONS] [INDEX]\n       b2-lens <COMMAND>|unexpected argument 'note' found"
        );
        Ok(())
    });
}

#[test]
fn root_action_double_dash_and_options() {
    rt::testing::check(|| {
        let literal_note: Viewer = viewer("-- note")?;
        assert!(
            (match literal_note {
                Viewer::Browse {
                    index: Some(value),
                    slow,
                } => value == "note" && !slow.is_some(),
                _ => false,
            })
        );
        let literal_help: Viewer = viewer("-- --help")?;
        assert!(
            (match literal_help {
                Viewer::Browse {
                    index: Some(value),
                    slow: _,
                } => value == "--help",
                _ => false,
            })
        );
        let slow_only: Viewer = viewer("--slow 4")?;
        assert!(
            (match slow_only {
                Viewer::Browse {
                    index,
                    slow: Some(value),
                } => !index.is_some() && value == 4,
                _ => false,
            })
        );
        let slow_and_dir: Viewer = viewer("./note --slow=3")?;
        assert!(
            (match slow_and_dir {
                Viewer::Browse {
                    index: Some(p),
                    slow: Some(n),
                } => p == "./note" && n == 3,
                _ => false,
            })
        );
        assert_eq!(
            &*viewer_outcome("--slow 3 clear"),
            "2|Usage: b2-lens clear|unexpected argument '--slow' found"
        );
        assert_eq!(
            &*viewer_outcome("-s 3 clear"),
            "2|Usage: b2-lens clear|unexpected argument '-s' found"
        );
        assert_eq!(
            &*viewer_outcome("clear --slow 3"),
            "2|Usage: b2-lens clear|unexpected argument '--slow' found"
        );
        Ok(())
    });
}

#[test]
fn root_action_help_and_exit_codes() {
    rt::testing::check(|| {
        let expected_root_help: Str = Str::lit(
            "0|Usage: b2-lens [OPTIONS] [INDEX]\n       b2-lens <COMMAND>|Browse code on a terminal, or drive the viewer used last.\n\nUsage: b2-lens [OPTIONS] [INDEX]\n       b2-lens <COMMAND>\n\nCommands:\n  open   Open DEF\n  note   Pin TEXT beside DEF\n  clear  Remove pointers and notes\n\nArguments:\n  [INDEX]  The index or folder to open\n\nOptions:\n  -s, --slow <SLOW>  Run every motion N times slower\n  -h, --help         Print help\n",
        );
        assert_eq!(&*viewer_outcome("--help"), &*expected_root_help);
        assert_eq!(&*viewer_outcome("./note -h"), &*expected_root_help);
        assert_eq!(&*viewer_outcome("--slow 2 -h"), &*expected_root_help);
        assert_eq!(
            &*viewer_outcome("note --help"),
            "0|Usage: b2-lens note [OPTIONS] <DEF> <TEXT>|Pin TEXT beside DEF\n\nUsage: b2-lens note [OPTIONS] <DEF> <TEXT>\n\nArguments:\n  <DEF>   The definition\n  <TEXT>  The note\n\nOptions:\n  -l, --line <LINE>  Its line N\n  -h, --help         Print help\n"
        );
        assert_eq!(
            &*viewer_outcome("note --slow 2 app.main check"),
            "2|Usage: b2-lens note [OPTIONS] <DEF> <TEXT>|unexpected argument '--slow' found"
        );
        assert_eq!(
            &*viewer_outcome("--bogus"),
            "2|Usage: b2-lens [OPTIONS] [INDEX]\n       b2-lens <COMMAND>|unexpected argument '--bogus' found"
        );
        assert_eq!(
            &*viewer_outcome("note --bogus"),
            "2|Usage: b2-lens note [OPTIONS] <DEF> <TEXT>|unexpected argument '--bogus' found"
        );
        Ok(())
    });
}

#[test]
fn root_action_composes_with_shared_options() {
    rt::testing::check(|| {
        let on_root: SharedViewer =
            parse_versioned::<SharedViewer>("b2-lens", "", &argv("-v ./note"))?;
        assert!(on_root.common.verbose);
        assert!(
            (match &on_root.cmd {
                Viewer::Browse {
                    index: Some(value),
                    slow: _,
                } => value == "./note",
                _ => false,
            })
        );
        let on_sub: SharedViewer =
            parse_versioned::<SharedViewer>("b2-lens", "", &argv("-v clear"))?;
        assert!(on_sub.common.verbose);
        assert!(
            (match on_sub.cmd {
                Viewer::Clear => true,
                _ => false,
            })
        );
        // SharedViewer's subcommand help lists the genuinely inherited `-v, --verbose` under
        // `Global Options:` and omits the default action's `--slow`, which `note` refuses.
        let note_help: Str = match 'try_16: {
            let _ = match parse_versioned::<SharedViewer>("b2-lens", "", &argv("note --help")) {
                Ok(v) => v,
                Err(e) => break 'try_16 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, code, .. }) => {
                assert_eq!(code, 0);
                message
            }
        };
        assert!(note_help.contains("Global Options:"));
        assert!(note_help.contains("-v, --verbose"));
        assert!(!note_help.contains("--slow"));
        Ok(())
    });
}

#[test]
fn describe_builds_named_spec() {
    rt::testing::check(|| {
        let s: Spec = describe::<Viewer>("b2-lens");
        assert_eq!(&*s.cmds[0].name, "b2-lens");
        assert_eq!(
            &*usage(&s, ROOT_CMD),
            "Usage: b2-lens [OPTIONS] [INDEX]\n       b2-lens <COMMAND>"
        );
        // Only the root's own options may precede a command; the default action's `--slow` may not.
        let shared: Spec = describe::<SharedViewer>("b2-lens");
        assert_eq!(
            &*usage(&shared, ROOT_CMD),
            "Usage: b2-lens [OPTIONS] [INDEX]\n       b2-lens [OPTIONS] <COMMAND>"
        );
        let auto_named: Spec = describe::<Viewer>("");
        assert_eq!(&*auto_named.cmds[0].name, "viewer");
        Ok(())
    });
}

#[derive(Clone, Debug)]
pub struct Numbers {
    pub offset: i64,
    pub port: u16,
    pub tags: Vec<u64>,
    pub label: Option<Str>,
}

pub fn numbers_error(args: &Vec<Str>) -> Str {
    match 'try_17: {
        match parse::<Numbers>(args) {
            Ok(v) => v,
            Err(e) => break 'try_17 Err(e),
        };
        Ok(Str::lit("ok"))
    } {
        Ok(v) => v,
        Err(Usage { message, .. }) => head(&message),
    }
}

#[test]
fn signed_i64_u16_bounds_vec_u64_and_empty_option_values() {
    rt::testing::check(|| {
        let n: Numbers = parse::<Numbers>(&vec![
            Str::lit("-n"),
            Str::lit("-42"),
            Str::lit("-p"),
            Str::lit("65535"),
            Str::lit("-t"),
            Str::lit("1"),
            Str::lit("-t"),
            Str::lit("9"),
            Str::lit("--label="),
        ])?;
        assert_eq!(n.offset, 0 - 42);
        assert_eq!(n.port, 65535);
        assert!(n.tags.len() == 2 && n.tags[0] == 1 && n.tags[1] == 9);
        assert!(matches!(&n.label, Some(value) if value == ""));
        assert_eq!(
            &*numbers_error(&vec![Str::lit("-n"), Str::lit("abc")]),
            "invalid value 'abc' for '--offset <OFFSET>': expected a whole number"
        );
        assert_eq!(
            &*numbers_error(&vec![Str::lit("-n"), Str::lit("9223372036854775808")]),
            "invalid value '9223372036854775808' for '--offset <OFFSET>': expected a number from -9223372036854775808 to 9223372036854775807"
        );
        assert_eq!(
            &*numbers_error(&vec![
                Str::lit("-n"),
                Str::lit("0"),
                Str::lit("-p"),
                Str::lit("65536")
            ]),
            "invalid value '65536' for '--port <PORT>': expected a number at most 65535"
        );
        assert_eq!(
            &*numbers_error(&vec![
                Str::lit("-n"),
                Str::lit("0"),
                Str::lit("-t"),
                Str::lit("1"),
                Str::lit("-t"),
                Str::lit("nope")
            ]),
            "invalid value 'nope' for '--tags <TAGS>': expected a number"
        );
        Ok(())
    });
}

#[test]
fn clustered_short_flags_ending_in_a_value_option() {
    rt::testing::check(|| {
        let attached: Grep = grep("-ivm5 needle")?;
        assert!(attached.ignore_case && attached.invert && attached.pattern == "needle");
        assert!(matches!(attached.max_count, Some(value) if value == 5));
        let spaced: Grep = grep("-ivm 7 needle")?;
        assert!(spaced.ignore_case && spaced.invert && spaced.pattern == "needle");
        assert!(matches!(spaced.max_count, Some(value) if value == 7));
        assert_eq!(
            &*grep_error("needle -ivm"),
            "a value is required for '--max-count <MAX_COUNT>' but none was supplied"
        );
        Ok(())
    });
}

#[test]
fn lone_dash_is_positional_mixed_short_and_long_duplicate_is_refused_and_double_dash_quotes_flags()
{
    rt::testing::check(|| {
        let stdin_lens: Lens = lens("-")?;
        assert_eq!(&*stdin_lens.path, "-");
        let lit_help: Lens = lens("-- -h")?;
        assert_eq!(&*lit_help.path, "-h");
        let lit_dash: Lens = lens("-- --")?;
        assert_eq!(&*lit_dash.path, "--");
        assert_eq!(
            &*lens_error("a.txt -d 1 --depth 2"),
            "the argument '--depth <DEPTH>' cannot be used multiple times"
        );
        Ok(())
    });
}

#[derive(Clone, Debug)]
pub struct ToggleSpec {
    pub hidden: Toggle,
    pub mode: ColorMode,
    pub html: bool,
    pub ansi: bool,
    pub color: Vec<ColorMode>,
}

#[test]
fn toggle_accepts_bare_and_true_false_and_last_of_tracks_flag_order() {
    rt::testing::check(|| {
        let a: ToggleSpec = parse::<ToggleSpec>(&vec![
            Str::lit("-H"),
            Str::lit("--hidden=false"),
            Str::lit("--color=never"),
            Str::lit("--color"),
            Str::lit("always"),
        ])?;
        assert!(
            !a.hidden.on
                && a.mode == ColorMode::Auto
                && a.color.len() == 2
                && a.color[1] == ColorMode::Always
        );
        assert!(
            parse::<ToggleSpec>(&vec![
                Str::lit("--hidden=false"),
                Str::lit("--hidden=true"),
                Str::lit("--mode=never")
            ])?
            .mode
                == ColorMode::Never
        );
        let bad: Str = match 'try_18: {
            let _ = match parse::<ToggleSpec>(&vec![Str::lit("--hidden=maybe")]) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*bad,
            "invalid value 'maybe' for '--hidden': expected true or false"
        );
        let m1: Matches = matches(
            describe::<ToggleSpec>("t"),
            &vec![Str::lit("--html"), Str::lit("--ansi")],
        )?;
        assert!(
            matches!(last_of(&m1, ROOT_CMD, &vec![Str::lit("html"), Str::lit("ansi")]), Some(value) if value == "ansi")
        );
        let m2: Matches = matches(
            describe::<ToggleSpec>("t"),
            &vec![Str::lit("--ansi"), Str::lit("--html")],
        )?;
        assert!(
            matches!(last_of(&m2, ROOT_CMD, &vec![Str::lit("html"), Str::lit("ansi")]), Some(value) if value == "html")
        );
        assert!(matches!(
            last_of(
                &matches(describe::<ToggleSpec>("t"), &Vec::new())?,
                ROOT_CMD,
                &vec![Str::lit("html"), Str::lit("ansi")]
            ),
            None
        ));
        Ok(())
    });
}

#[test]
fn colormode_reads_as_a_cli_value_kind_choices_last_value_wins_and_the_exact_valueerror() {
    rt::testing::check(|| {
        assert!(matches!(<ColorMode as Value>::kind(), Kind::One));
        assert!(
            <ColorMode as Value>::choices()
                == vec![Str::lit("never"), Str::lit("always"), Str::lit("auto")]
        );
        assert!(<ColorMode as Value>::read(vec![Str::lit("never")])? == ColorMode::Never);
        assert!(<ColorMode as Value>::read(vec![Str::lit("always")])? == ColorMode::Always);
        assert!(<ColorMode as Value>::read(vec![Str::lit("auto")])? == ColorMode::Auto);
        assert!(
            <ColorMode as Value>::read(vec![Str::lit("bogus"), Str::lit("always")])?
                == ColorMode::Always
        );
        assert!(
            (match 'try_19: {
                let _ = match <ColorMode as Value>::read(vec![Str::lit("neon")]) {
                    Ok(v) => v,
                    Err(e) => break 'try_19 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(ValueError {
                    text,
                    expected,
                    detail,
                }) => text == "neon" && expected == "one of: never, always, auto" && detail == "",
            })
        );
        assert!(
            (match 'try_20: {
                let _ = match <ColorMode as Value>::read(Vec::new()) {
                    Ok(v) => v,
                    Err(e) => break 'try_20 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(ValueError {
                    text,
                    expected,
                    detail,
                }) => text == "" && expected == "one of: never, always, auto" && detail == "",
            })
        );
        assert!(
            (match 'try_21: {
                let _ = match <ColorMode as Value>::read(vec![Str::lit("Auto")]) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(ValueError { .. }) => true,
            })
        );
        Ok(())
    });
}

#[derive(Clone, Debug)]
pub struct ReplaceCmd {
    pub max_replacements: u64,
    pub color: ColorMode,
    pub label: Option<Str>,
    pub strict_once: Option<u64>,
    pub find: Str,
    pub repl: Str,
}

#[derive(Clone, Debug)]
pub struct ShadowVersionCmd {
    pub verbose: bool,
    pub target: Str,
}

#[test]
fn versioned_parse_short_circuits_v_and_version_before_required_positionals() {
    rt::testing::check(|| {
        let short_u: Usage = match 'try_22: {
            let _ = match parse_versioned::<ReplaceCmd>("sd", "sd 1.2.3", &vec![Str::lit("-V")]) {
                Ok(v) => v,
                Err(e) => break 'try_22 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have succeeded")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(short_u.code == 0 && short_u.message == "sd 1.2.3\n");
        let long_u: Usage = match 'try_23: {
            let _ = match parse_versioned::<ReplaceCmd>(
                "sd",
                "sd 1.2.3\n",
                &vec![Str::lit("only-find"), Str::lit("--version")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_23 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have succeeded")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(long_u.code == 0 && long_u.message == "sd 1.2.3\n");
        let after_dd: ReplaceCmd = parse_versioned::<ReplaceCmd>(
            "sd",
            "sd 1.2.3",
            &vec![Str::lit("--"), Str::lit("-V"), Str::lit("--version")],
        )?;
        assert!(after_dd.find == "-V" && after_dd.repl == "--version");
        let as_val: ReplaceCmd = parse_versioned::<ReplaceCmd>(
            "sd",
            "sd 1.2.3",
            &vec![Str::lit("-l"), Str::lit("-V"), Str::lit("a"), Str::lit("b")],
        )?;
        assert!(matches!(&as_val.label, Some(value) if value == "-V"));
        let help_ver: Str = help(
            &with_version(describe::<ReplaceCmd>("sd"), "sd 1.2.3"),
            ROOT_CMD,
            HelpLevel::Long,
        );
        assert!(help_ver.contains("-V, --version") && help_ver.contains("Print version"));
        let help_plain: Str = help(&describe::<ReplaceCmd>("sd"), ROOT_CMD, HelpLevel::Long);
        assert!(!help_plain.contains("--version"));
        let unversioned_err: u8 = match 'try_24: {
            let _ = match parse_versioned::<ReplaceCmd>("sd", "", &vec![Str::lit("-V")]) {
                Ok(v) => v,
                Err(e) => break 'try_24 Err(e),
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(Usage { code, .. }) => code,
        };
        assert_eq!(unversioned_err, 2);
        let shadowed: ShadowVersionCmd = parse_versioned::<ShadowVersionCmd>(
            "sv",
            "sv 2.0",
            &vec![Str::lit("-V"), Str::lit("item")],
        )?;
        assert!(shadowed.verbose && shadowed.target == "item");
        let shadowed_long: Usage = match 'try_25: {
            let _ = match parse_versioned::<ShadowVersionCmd>(
                "sv",
                "sv 2.0",
                &vec![Str::lit("--version")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_25 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have succeeded")))
        } {
            Ok(v) => v,
            Err(u) => u,
        };
        assert!(shadowed_long.code == 0 && shadowed_long.message == "sv 2.0\n");
        let shadow_help: Str = help(
            &with_version(describe::<ShadowVersionCmd>("sv"), "sv 2.0"),
            ROOT_CMD,
            HelpLevel::Long,
        );
        assert!(!shadow_help.contains("-V, --version") && shadow_help.contains("    --version"));
        Ok(())
    });
}

#[test]
fn last_wins_allows_repeated_scalar_options_while_keeping_default_strict_duplicates() {
    rt::testing::check(|| {
        let base: ReplaceCmd =
            parse_versioned::<ReplaceCmd>("sd", "", &vec![Str::lit("a"), Str::lit("b")])?;
        assert!(
            base.max_replacements == 0
                && base.color == ColorMode::Auto
                && matches!(base.label, None)
        );
        let repeated: ReplaceCmd = parse_versioned::<ReplaceCmd>(
            "sd",
            "",
            &vec![
                Str::lit("-n"),
                Str::lit("1"),
                Str::lit("--max-replacements=9"),
                Str::lit("-n5"),
                Str::lit("-c"),
                Str::lit("always"),
                Str::lit("--color=never"),
                Str::lit("-l"),
                Str::lit("first"),
                Str::lit("-l"),
                Str::lit("second"),
                Str::lit("a"),
                Str::lit("b"),
            ],
        )?;
        assert!(repeated.max_replacements == 5 && repeated.color == ColorMode::Never);
        assert!(matches!(&repeated.label, Some(value) if value == "second"));
        let m: Matches = matches(
            describe::<ReplaceCmd>("sd"),
            &vec![
                Str::lit("-n"),
                Str::lit("1"),
                Str::lit("-c"),
                Str::lit("always"),
                Str::lit("-n"),
                Str::lit("2"),
                Str::lit("a"),
                Str::lit("b"),
            ],
        )?;
        assert!(
            matches!(last_of(&m, ROOT_CMD, &vec![Str::lit("max_replacements"), Str::lit("color")]), Some(value) if value == "max_replacements")
        );
        let dup_err: Str = match 'try_26: {
            let _ = match parse_versioned::<ReplaceCmd>(
                "sd",
                "",
                &vec![
                    Str::lit("-s"),
                    Str::lit("1"),
                    Str::lit("-s"),
                    Str::lit("2"),
                    Str::lit("a"),
                    Str::lit("b"),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_26 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*dup_err,
            "the argument '--strict-once <STRICT_ONCE>' cannot be used multiple times"
        );
        Ok(())
    });
}

#[test]
fn spec_find_option_rejects_empty_bare_and_sentinel_spellings_even_with_hand_built_sentinel_aliases()
 {
    rt::testing::check(|| {
        let lens: Spec = describe::<Lens>("lens");
        assert!(matches!(lens.find_option(ROOT_CMD, ""), None));
        assert!(matches!(lens.find_option(ROOT_CMD, "--"), None));
        assert!(matches!(lens.find_option(ROOT_CMD, "-"), None));
        assert!(matches!(lens.find_option(ROOT_CMD, "+"), None));
        assert!(matches!(lens.find_option(ROOT_CMD, "depth"), None));
        assert!(matches!(
            describe::<ToggleSpec>("t").find_option(ROOT_CMD, ""),
            None
        ));
        let mut sentinels: Spec = root(Str::lit("tool"), Str::new());
        let bad = arg(
            &mut sentinels,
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
        assert!(matches!(sentinels.find_option(ROOT_CMD, ""), None));
        assert!(matches!(sentinels.find_option(ROOT_CMD, "--"), None));
        assert!(matches!(sentinels.find_option(ROOT_CMD, "-"), None));
        assert!(matches!(sentinels.find_option(ROOT_CMD, "+"), None));
        assert!(matches!(sentinels.find_option(ROOT_CMD, "bad"), None));
        assert!(sentinels.find_option(ROOT_CMD, "--bad") == Some(bad));
        Ok(())
    });
}

#[test]
fn spec_find_option_does_not_see_another_command_s_option_with_the_same_spelling() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("tool"), Str::new());
        let scan = sub(&mut s, ROOT_CMD, Str::lit("scan"), Str::new());
        let root_depth = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("depth"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("d"),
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
        let scan_depth = arg(
            &mut s,
            scan,
            Str::lit("depth"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("d"),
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
        let root_only = arg(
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
        let scan_only = arg(
            &mut s,
            scan,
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
        assert!(root_depth != scan_depth);
        assert!(s.find_option(ROOT_CMD, "--depth") == Some(root_depth));
        assert!(s.find_option(scan, "--depth") == Some(scan_depth));
        assert!(s.find_option(ROOT_CMD, "-d") == Some(root_depth));
        assert!(s.find_option(scan, "-d") == Some(scan_depth));
        assert!(matches!(s.find_option(ROOT_CMD, "--quiet"), None));
        assert!(matches!(s.find_option(scan, "--verbose"), None));
        assert!(s.find_option(ROOT_CMD, "--verbose") == Some(root_only));
        assert!(s.find_option(scan, "--quiet") == Some(scan_only));
        Ok(())
    });
}

#[test]
fn spec_find_option_matches_declared_spellings_only_no_inline_values_clusters_synthesized_negations_inherited_or_built_in_o()
 {
    rt::testing::check(|| {
        let mut s = root(Str::lit("tool"), Str::new());
        let scan = sub(&mut s, ROOT_CMD, Str::lit("scan"), Str::new());
        let name = arg(
            &mut s,
            ROOT_CMD,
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
            Str::lit("alpha"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("a"),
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
            Str::lit("beta"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("b"),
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
        let color = arg(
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
        let no_config = arg(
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
        let output = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("output"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("output"),
                    aliases: vec![Str::lit("+o")],
                    short: Str::new(),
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
        let root_only = arg(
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
            scan,
            Str::lit("child"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("child"),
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
        assert!(s.find_option(ROOT_CMD, "--name") == Some(name));
        assert!(matches!(s.find_option(ROOT_CMD, "--name=value"), None));
        assert!(matches!(s.find_option(ROOT_CMD, "-ab"), None));
        assert!(s.find_option(ROOT_CMD, "--color") == Some(color));
        assert!(matches!(s.find_option(ROOT_CMD, "--no-color"), None));
        assert!(matches!(s.find_option(scan, "--verbose"), None));
        assert!(s.find_option(ROOT_CMD, "--verbose") == Some(root_only));
        assert!(matches!(s.find_option(ROOT_CMD, "--help"), None));
        assert!(matches!(s.find_option(ROOT_CMD, "-h"), None));
        assert!(s.find_option(ROOT_CMD, "--no-config") == Some(no_config));
        assert!(s.find_option(ROOT_CMD, "+o") == Some(output));
        Ok(())
    });
}

#[test]
fn usagekind_distinguishes_help_version_and_errors_and_defaults_to_error() {
    rt::testing::check(|| {
        let ver: Str = Str::lit("sd 1.2.3");
        let help_short: Usage = match 'try_27: {
            let _ = match parse_versioned::<ReplaceCmd>("sd", &ver, &vec![Str::lit("-h")]) {
                Ok(v) => v,
                Err(e) => break 'try_27 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have succeeded")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(
            matches!(help_short.kind, UsageKind::Help(HelpLevel::Short)) && help_short.code == 0
        );
        let help_long: Usage = match 'try_28: {
            let _ = match parse_versioned::<ReplaceCmd>("sd", &ver, &vec![Str::lit("--help")]) {
                Ok(v) => v,
                Err(e) => break 'try_28 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have succeeded")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(matches!(help_long.kind, UsageKind::Help(HelpLevel::Long)) && help_long.code == 0);
        let ver_short: Usage = match 'try_29: {
            let _ = match parse_versioned::<ReplaceCmd>("sd", &ver, &vec![Str::lit("-V")]) {
                Ok(v) => v,
                Err(e) => break 'try_29 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have succeeded")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(
            matches!(ver_short.kind, UsageKind::Version)
                && ver_short.code == 0
                && ver_short.message == "sd 1.2.3\n"
        );
        let ver_long: Usage = match 'try_30: {
            let _ = match parse_versioned::<ReplaceCmd>("sd", &ver, &vec![Str::lit("--version")]) {
                Ok(v) => v,
                Err(e) => break 'try_30 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have succeeded")))
        } {
            Ok(v) => v,
            Err(u) => u,
        };
        assert!(
            matches!(ver_long.kind, UsageKind::Version)
                && ver_long.code == 0
                && ver_long.message == "sd 1.2.3\n"
        );
        let unknown_kind: UsageKind = match 'try_31: {
            let _ = match parse_versioned::<ReplaceCmd>("sd", &ver, &vec![Str::lit("--nope")]) {
                Ok(v) => v,
                Err(e) => break 'try_31 Err(e),
            };
            Ok(UsageKind::Help(HelpLevel::Short))
        } {
            Ok(v) => v,
            Err(Usage { kind, code, .. }) => {
                if code == 2 {
                    kind.clone()
                } else {
                    UsageKind::Help(HelpLevel::Short)
                }
            }
        };
        assert!(matches!(unknown_kind, UsageKind::Error(..)));
        let missing_kind: UsageKind = match 'try_32: {
            let _ = match parse_versioned::<ReplaceCmd>("sd", &ver, &vec![Str::lit("only-find")]) {
                Ok(v) => v,
                Err(e) => break 'try_32 Err(e),
            };
            Ok(UsageKind::Help(HelpLevel::Short))
        } {
            Ok(v) => v,
            Err(Usage { kind, .. }) => kind.clone(),
        };
        assert!(matches!(missing_kind, UsageKind::Error(..)));
        let bad_val_kind: UsageKind = match 'try_33: {
            let _ = match parse_versioned::<ReplaceCmd>(
                "sd",
                &ver,
                &vec![
                    Str::lit("-n"),
                    Str::lit("abc"),
                    Str::lit("a"),
                    Str::lit("b"),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_33 Err(e),
            };
            Ok(UsageKind::Help(HelpLevel::Short))
        } {
            Ok(v) => v,
            Err(Usage { kind, .. }) => kind.clone(),
        };
        assert!(matches!(bad_val_kind, UsageKind::Error(..)));
        let dup_kind: UsageKind = match 'try_34: {
            let _ = match parse_versioned::<ReplaceCmd>(
                "sd",
                &ver,
                &vec![
                    Str::lit("-s"),
                    Str::lit("1"),
                    Str::lit("-s"),
                    Str::lit("2"),
                    Str::lit("a"),
                    Str::lit("b"),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_34 Err(e),
            };
            Ok(UsageKind::Help(HelpLevel::Short))
        } {
            Ok(v) => v,
            Err(Usage { kind, .. }) => kind,
        };
        assert!(matches!(dup_kind, UsageKind::Error(..)));
        let defaulted: Usage = refuse(Str::lit("bad"));
        assert!(matches!(defaulted.kind, UsageKind::Error(..)));
        // with_version borrows `ver` instead of moving it.
        let s1: Spec = with_version(describe::<ReplaceCmd>("sd"), &ver);
        let s2: Spec = with_version(describe::<ReplaceCmd>("sd"), &ver);
        assert!(s1.version == ver && s2.version == ver);
        Ok(())
    });
}

#[test]
fn with_after_help_appends_root_help_sections_preserves_version_and_skips_subcommands() {
    rt::testing::check(|| {
        let base: Str = help(&describe::<ReplaceCmd>("sd"), ROOT_CMD, HelpLevel::Long);
        let empty_after: Str = help(
            &with_after_help(describe::<ReplaceCmd>("sd"), ""),
            ROOT_CMD,
            HelpLevel::Long,
        );
        assert_eq!(&*empty_after, &*base);
        let notes: Str = Str::lit("Examples:\n  sd foo bar file.txt\n\nExit codes: 0 ok, 2 error.");
        let with_notes: Str = help(
            &with_after_help(describe::<ReplaceCmd>("sd"), &notes),
            ROOT_CMD,
            HelpLevel::Long,
        );
        assert_eq!(&*with_notes, &*rt::text(&[&base, &"\n", &notes, &"\n"]));
        let with_nl: Str = help(
            &with_after_help(describe::<ReplaceCmd>("sd"), &rt::text(&[&notes, &"\n"])),
            ROOT_CMD,
            HelpLevel::Long,
        );
        assert_eq!(&*with_nl, &*with_notes);
        let ver_then_after: Spec = with_after_help(
            with_version(describe::<ReplaceCmd>("sd"), "sd 1.2.3"),
            &notes,
        );
        let after_then_ver: Spec = with_version(
            with_after_help(describe::<ReplaceCmd>("sd"), &notes),
            "sd 1.2.3",
        );
        assert_eq!(
            &*help(&ver_then_after, ROOT_CMD, HelpLevel::Long),
            &*help(&after_then_ver, ROOT_CMD, HelpLevel::Long)
        );
        assert!(help(&ver_then_after, ROOT_CMD, HelpLevel::Long).contains("-V, --version"));
        assert!(
            help(&ver_then_after, ROOT_CMD, HelpLevel::Long)
                .ends_with(&*rt::text(&[&"\n", &notes, &"\n"]))
        );
        let matched_help: Usage = match 'try_35: {
            let _ = match matches(ver_then_after, &vec![Str::lit("--help")]) {
                Ok(v) => v,
                Err(e) => break 'try_35 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have succeeded")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(matches!(matched_help.kind, UsageKind::Help(..)) && matched_help.code == 0);
        assert!(
            matched_help
                .message
                .ends_with(&*rt::text(&[&"\n", &notes, &"\n"]))
        );
        let sub_spec: Spec = with_after_help(describe::<Viewer>("viewer"), &notes);
        assert!(
            help(&sub_spec, ROOT_CMD, HelpLevel::Long)
                .ends_with(&*rt::text(&[&"\n", &notes, &"\n"]))
        );
        let sub_help: Usage = match 'try_36: {
            let _ = match matches(sub_spec, &vec![Str::lit("open"), Str::lit("--help")]) {
                Ok(v) => v,
                Err(e) => break 'try_36 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have succeeded")))
        } {
            Ok(v) => v,
            Err(u) => u,
        };
        assert!(
            matches!(sub_help.kind, UsageKind::Help(..))
                && sub_help.message.contains("Usage: viewer open")
                && !sub_help.message.contains("Exit codes:")
        );
        Ok(())
    });
}

#[test]
fn empty_long_option_name_and_val_never_matches_positionals_or_reports() {
    rt::testing::check(|| {
        assert_eq!(&*lens_error("--="), "unexpected argument '--=' found");
        assert_eq!(
            &*lens_error("--=secret.txt"),
            "unexpected argument '--=secret.txt' found"
        );
        assert_eq!(&*lens_error("--=="), "unexpected argument '--==' found");
        assert_eq!(&*titled("--=foo"), "unexpected argument '--=foo' found");
        assert_eq!(&*lens("-- --=secret.txt")?.path, "--=secret.txt");
        let n: Numbers = parse::<Numbers>(&vec![
            Str::lit("-n"),
            Str::lit("0"),
            Str::lit("-l"),
            Str::lit("--=foo"),
        ])?;
        assert!(matches!(&n.label, Some(value) if value == "--=foo"));
        Ok(())
    });
}

#[test]
fn long_option_values_with_embedded_empty_values_and_operands() {
    rt::testing::check(|| {
        let eq_val: Numbers = parse::<Numbers>(&vec![
            Str::lit("-n"),
            Str::lit("0"),
            Str::lit("--label=a=b=c"),
        ])?;
        assert!(matches!(&eq_val.label, Some(value) if value == "a=b=c"));
        let single_eq: Numbers =
            parse::<Numbers>(&vec![Str::lit("-n"), Str::lit("0"), Str::lit("--label==")])?;
        assert!(matches!(&single_eq.label, Some(value) if value == "="));
        assert_eq!(
            &*lens_error("a.txt --no-color="),
            "unexpected value '' for '--no-color' found; no more were expected"
        );
        let empty_toggle: Str = match 'try_37: {
            let _ = match parse::<ToggleSpec>(&vec![Str::lit("--hidden=")]) {
                Ok(v) => v,
                Err(e) => break 'try_37 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*empty_toggle,
            "invalid value '' for '--hidden': expected true or false"
        );
        assert_eq!(&*titled("--title --"), "some:--");
        let dash_after: Lens = lens("-- -")?;
        assert_eq!(&*dash_after.path, "-");
        Ok(())
    });
}

#[test]
fn clustered_short_flags_short_circuit_undeclared_h_and_v_without_breaking_errors_or_values() {
    rt::testing::check(|| {
        let ch: Usage = match 'try_38: {
            let _ = match grep("-ih") {
                Ok(v) => v,
                Err(e) => break 'try_38 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have succeeded")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(
            matches!(ch.kind, UsageKind::Help(..))
                && ch.code == 0
                && ch.message.contains("Usage: grep")
        );
        assert_eq!(&*grep_error("-xh"), "unexpected argument '-x' found");
        assert_eq!(
            &*lens_error("-dh a.txt"),
            "invalid value 'h' for '--depth <DEPTH>': expected a number"
        );
        let cv: Usage = match 'try_39: {
            let _ = match parse_versioned::<Grep>("grep", "grep 9.0", &vec![Str::lit("-iV")]) {
                Ok(v) => v,
                Err(e) => break 'try_39 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have succeeded")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(
            matches!(cv.kind, UsageKind::Version) && cv.code == 0 && cv.message == "grep 9.0\n"
        );
        assert_eq!(&*grep_error("-iV"), "unexpected argument '-V' found");
        let val_v: ReplaceCmd = parse_versioned::<ReplaceCmd>(
            "sd",
            "sd 1.0",
            &vec![Str::lit("-lV"), Str::lit("a"), Str::lit("b")],
        )?;
        assert!(matches!(&val_v.label, Some(value) if value == "V"));
        let shadow_vh: Usage = match 'try_40: {
            let _ =
                match parse_versioned::<ShadowVersionCmd>("sv", "sv 2.0", &vec![Str::lit("-Vh")]) {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                };
            Ok(refuse(Str::lit("the parse should have succeeded")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(matches!(shadow_vh.kind, UsageKind::Help(..)) && shadow_vh.code == 0);
        let sub_vh: Usage = match 'try_41: {
            let _ = match app("serve -vh") {
                Ok(v) => v,
                Err(e) => break 'try_41 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have succeeded")))
        } {
            Ok(v) => v,
            Err(u) => u,
        };
        assert!(
            matches!(sub_vh.kind, UsageKind::Help(..))
                && sub_vh.code == 0
                && sub_vh.usage == "Usage: app serve [OPTIONS]"
        );
        Ok(())
    });
}

#[test]
fn u16_and_u32_overflow_past_u64_max_report_their_own_max_bounds_and_integer_limits_parse() {
    rt::testing::check(|| {
        assert_eq!(
            &*app_error("serve -p 18446744073709551616"),
            "invalid value '18446744073709551616' for '--port <PORT>': expected a number at most 4294967295"
        );
        assert_eq!(
            &*app_error("serve -p 99999999999999999999999"),
            "invalid value '99999999999999999999999' for '--port <PORT>': expected a number at most 4294967295"
        );
        assert_eq!(
            &*numbers_error(&vec![
                Str::lit("-n"),
                Str::lit("0"),
                Str::lit("-p"),
                Str::lit("18446744073709551616")
            ]),
            "invalid value '18446744073709551616' for '--port <PORT>': expected a number at most 65535"
        );
        assert_eq!(
            &*numbers_error(&vec![
                Str::lit("-n"),
                Str::lit("0"),
                Str::lit("-p"),
                Str::lit("99999999999999999999999")
            ]),
            "invalid value '99999999999999999999999' for '--port <PORT>': expected a number at most 65535"
        );
        assert_eq!(
            &*numbers_error(&vec![Str::lit("-n"), Str::new()]),
            "invalid value '' for '--offset <OFFSET>': expected a whole number"
        );
        assert_eq!(
            &*numbers_error(&vec![Str::lit("-n"), Str::lit("-")]),
            "invalid value '-' for '--offset <OFFSET>': expected a whole number"
        );
        assert_eq!(
            &*lens_error("a.txt --depth="),
            "invalid value '' for '--depth <DEPTH>': expected a number"
        );
        assert_eq!(read_u64("18446744073709551615")?, u64::MAX);
        assert_eq!(
            <i64 as Value>::read(vec![Str::lit("-9223372036854775808")])?,
            i64::MIN
        );
        assert_eq!(
            <i64 as Value>::read(vec![Str::lit("9223372036854775807")])?,
            i64::MAX
        );
        Ok(())
    });
}

pub type Verbosity = u8;
/// The rule of `Verbosity`.
#[allow(non_snake_case)]
pub fn Verbosity(v: u8) -> u8 {
    assert!(v <= 3, "Verbosity");
    v
}

#[derive(Clone, Debug)]
pub struct SearchCli {
    pub unrestricted: u8,
    pub verbose: u64,
    pub wide16: u16,
    pub quiet32: u32,
    pub ignore_case: bool,
    pub all_files: bool,
    pub binary: bool,
    pub count_only: bool,
    pub hidden_dot: bool,
    pub nul_sep: bool,
    pub cafe: bool,
    pub threads: u64,
    pub max_depth: Option<u64>,
    pub offset: Option<i64>,
    pub byte_limit: u8,
    pub exclude: Vec<Str>,
    pub sep: Option<Str>,
    pub heading: bool,
    pub line_number: bool,
    pub opt_in: bool,
    pub color_toggle: Toggle,
    pub items: Vec<Str>,
}

#[derive(Clone, Copy, Debug)]
pub struct RefinedCountCli {
    pub level: u8,
}

pub fn count_fn_cmd(unrestricted: u8, heading: bool) -> u8 {
    if heading { unrestricted } else { 0 }
}

#[derive(Clone, Copy, Debug)]
pub struct ShadowHelpShort {
    pub human: bool,
    pub all: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ShadowHelpBoth {
    pub help: bool,
}

/// A root action whose field shadows only the short built-in -h: parsing must keep treating
/// -h as the field, and help must list only the remaining --help row.
#[derive(Clone, Debug)]
pub enum ShadowRootHelp {
    Run { human: bool, all: bool },
    Clear,
}

#[derive(Clone, Copy, Debug)]
pub struct NegParent {
    pub color: bool,
    pub no_cache: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum NegSub {
    OverrideDirect(bool),
    OverrideNeg(bool),
}

#[derive(Clone, Copy, Debug)]
pub struct NegApp {
    pub parent: NegParent,
    pub sub: NegSub,
}

#[derive(Clone, Copy, Debug)]
pub struct NegPosI64 {
    pub val: i64,
}

#[derive(Clone, Copy, Debug)]
pub enum RootCountEnum {
    Run { unrestricted: u8, wrap: bool },
    Clear,
}

#[test]
fn count_flags_support_u8_u16_u32_u64_clusters_saturation_refined_rules_and_fn_derive() {
    rt::testing::check(|| {
        let empty: SearchCli = parse::<SearchCli>(&Vec::new())?;
        assert!(
            empty.unrestricted == 0
                && empty.verbose == 0
                && empty.wide16 == 0
                && empty.quiet32 == 0
        );
        let one: SearchCli = parse::<SearchCli>(&vec![Str::lit("-u")])?;
        assert_eq!(one.unrestricted, 1);
        let two_cl: SearchCli = parse::<SearchCli>(&vec![Str::lit("-uu")])?;
        assert_eq!(two_cl.unrestricted, 2);
        let three: SearchCli = parse::<SearchCli>(&vec![Str::lit("-uuu")])?;
        assert_eq!(three.unrestricted, 3);
        let two_sep: SearchCli = parse::<SearchCli>(&vec![Str::lit("-u"), Str::lit("-u")])?;
        assert_eq!(two_sep.unrestricted, 2);
        let mixed: SearchCli = parse::<SearchCli>(&vec![
            Str::lit("-iuvu"),
            Str::lit("--unrestricted"),
            Str::lit("-vv"),
            Str::lit("-www"),
            Str::lit("-qqqq"),
            Str::lit("-uud0"),
            Str::lit("-uuE*.rs"),
            Str::lit("--"),
            Str::lit("-uuu"),
        ])?;
        assert!(mixed.ignore_case && mixed.unrestricted == 7 && mixed.verbose == 3);
        assert!(mixed.wide16 == 3 && mixed.quiet32 == 4);
        assert!(matches!(mixed.max_depth, Some(d) if d == 0));
        assert!(mixed.exclude.len() == 1 && mixed.exclude[0] == "*.rs");
        assert!(mixed.items.len() == 1 && mixed.items[0] == "-uuu");
        let mut many_u: Vec<Str> = Vec::new();
        for _ in 0u64..260 {
            many_u.push(Str::lit("-u"));
        }
        let sat: SearchCli = parse::<SearchCli>(&many_u)?;
        assert_eq!(sat.unrestricted, 255);
        let mut big_cluster: Str = Str::lit("-");
        for _ in 0u64..300 {
            big_cluster.push_str("u");
        }
        assert_eq!(parse::<SearchCli>(&vec![big_cluster])?.unrestricted, 255);
        let bad_eq: Str = match 'try_44: {
            let _ = match parse::<SearchCli>(&vec![Str::lit("--unrestricted=3")]) {
                Ok(v) => v,
                Err(e) => break 'try_44 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert!(
            bad_eq == "unexpected value '3' for '--unrestricted' found; no more were expected"
                && !bad_eq.contains("\n")
        );
        let bad_eq_empty: Str = match 'try_45: {
            let _ = match parse::<SearchCli>(&vec![Str::lit("--unrestricted=")]) {
                Ok(v) => v,
                Err(e) => break 'try_45 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*bad_eq_empty,
            "unexpected value '' for '--unrestricted' found; no more were expected"
        );
        assert_eq!(parse::<RefinedCountCli>(&Vec::new())?.level as u64, 0);
        assert_eq!(
            parse::<RefinedCountCli>(&vec![Str::lit("-vvv")])?.level as u64,
            3
        );
        let ref_err: Str = match 'try_46: {
            let _ = match parse::<RefinedCountCli>(&vec![Str::lit("-vvvv")]) {
                Ok(v) => v,
                Err(e) => break 'try_46 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*ref_err,
            "invalid value '4' for '--level': expected Verbosity (self <= 3)"
        );
        let mut many_v: Vec<Str> = Vec::new();
        for _ in 0u64..300 {
            many_v.push(Str::lit("-v"));
        }
        let ref_sat_err: Str = match 'try_48: {
            let _ = match parse::<RefinedCountCli>(&many_v) {
                Ok(v) => v,
                Err(e) => break 'try_48 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*ref_sat_err,
            "invalid value '300' for '--level': expected Verbosity (self <= 3)"
        );
        let cross_u: Str = match 'try_49: {
            let _ = match parse::<RootCountEnum>(&vec![Str::lit("-uu"), Str::lit("clear")]) {
                Ok(v) => v,
                Err(e) => break 'try_49 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*cross_u, "unexpected argument '-u' found");
        let cross_neg: Str = match 'try_50: {
            let _ = match parse::<RootCountEnum>(&vec![Str::lit("--no-wrap"), Str::lit("clear")]) {
                Ok(v) => v,
                Err(e) => break 'try_50 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*cross_neg, "unexpected argument '--no-wrap' found");
        Ok(())
    });
}

#[test]
fn negatable_bool_toggle_pairs_bool_default_false_and_subcommand_precedence() {
    rt::testing::check(|| {
        let base: SearchCli = parse::<SearchCli>(&Vec::new())?;
        assert!(
            !base.heading && base.line_number && !base.opt_in && base.color_toggle.on && !base.cafe
        );
        let off: SearchCli = parse::<SearchCli>(&vec![
            Str::lit("--heading"),
            Str::lit("--no-heading"),
            Str::lit("--no-line-number"),
            Str::lit("--no-color-toggle"),
            Str::lit("--café"),
            Str::lit("--no-café"),
            Str::lit("--opt-in"),
        ])?;
        assert!(
            !off.heading && !off.line_number && off.opt_in && !off.color_toggle.on && !off.cafe
        );
        let on_again: SearchCli = parse::<SearchCli>(&vec![
            Str::lit("--no-heading"),
            Str::lit("-H"),
            Str::lit("--no-line-number"),
            Str::lit("--line-number"),
            Str::lit("--no-color-toggle"),
            Str::lit("--color-toggle=true"),
            Str::lit("--no-café"),
            Str::lit("-é"),
        ])?;
        assert!(
            on_again.heading && on_again.line_number && on_again.color_toggle.on && on_again.cafe
        );
        let off_after_short: SearchCli = parse::<SearchCli>(&vec![
            Str::lit("-H"),
            Str::lit("--no-heading"),
            Str::lit("-T"),
            Str::lit("--no-color-toggle"),
        ])?;
        assert!(!off_after_short.heading && !off_after_short.color_toggle.on);
        for &bad_tok in [
            "--no-heading=true",
            "--no-heading=false",
            "--no-heading=",
            "--no-color-toggle=false",
        ]
        .iter()
        {
            let msg: Str = match 'try_52: {
                let _ = match parse::<SearchCli>(&vec![rt::owned(&bad_tok)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_52 Err(e),
                };
                Ok(Str::lit("ok"))
            } {
                Ok(v) => v,
                Err(Usage { message, .. }) => head(&message),
            };
            assert!(
                msg.starts_with("unexpected value ")
                    && msg.contains("'--no-")
                    && !msg.contains("\n")
            );
        }
        for &unknown_no in [
            "--no-",
            "--no-no-heading",
            "--no-ignore-case",
            "--no-threads",
        ]
        .iter()
        {
            let msg: Str = match 'try_54: {
                let _ = match parse::<SearchCli>(&vec![rt::owned(&unknown_no)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_54 Err(e),
                };
                Ok(Str::lit("ok"))
            } {
                Ok(v) => v,
                Err(Usage { message, .. }) => head(&message),
            };
            assert_eq!(
                &*msg,
                &*rt::text(&[&"unexpected argument '", &unknown_no, &"' found"])
            );
        }
        let lit: SearchCli = parse::<SearchCli>(&vec![Str::lit("--"), Str::lit("--no-heading")])?;
        assert!(!lit.heading && lit.items.len() == 1 && lit.items[0] == "--no-heading");
        let m: Matches = matches(
            describe::<SearchCli>("rg"),
            &vec![Str::lit("--ignore-case"), Str::lit("--no-heading")],
        )?;
        assert!(
            matches!(last_of(&m, ROOT_CMD, &vec![Str::lit("ignore_case"), Str::lit("heading")]), Some(f) if f == "heading")
        );
        let mut exp_spec: Spec = root(Str::lit("exp"), Str::new());
        let _ = arg(
            &mut exp_spec,
            ROOT_CMD,
            Str::lit("foo"),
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
            &mut exp_spec,
            ROOT_CMD,
            Str::lit("no_foo"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::new(),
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
        let exp_m: Matches = matches(exp_spec, &vec![Str::lit("--foo"), Str::lit("--no-foo")])?;
        assert!(
            last(&texts(&exp_m, ROOT_CMD, "foo")) == "true"
                && last(&texts(&exp_m, ROOT_CMD, "no_foo")) == "true"
        );
        let sub1: NegApp = parse::<NegApp>(&vec![
            Str::lit("--color"),
            Str::lit("override-direct"),
            Str::lit("--no-color"),
        ])?;
        assert!(
            sub1.parent.color && matches!(sub1.sub, NegSub::OverrideDirect(no_color) if no_color)
        );
        let sub2: NegApp = parse::<NegApp>(&vec![
            Str::lit("override-neg"),
            Str::lit("--cache"),
            Str::lit("--no-cache"),
        ])?;
        assert!(!sub2.parent.no_cache && matches!(sub2.sub, NegSub::OverrideNeg(cache) if !cache));
        Ok(())
    });
}

#[test]
fn value_name_u8_value_impl_and_last_wins_rejecting_earlier_invalid_values() {
    rt::testing::check(|| {
        let h: Str = help(&describe::<SearchCli>("rg"), ROOT_CMD, HelpLevel::Long);
        assert!(h.contains("-j, --threads <NUM>") && h.contains("[default: 1]"));
        assert!(h.contains("-E, --exclude <GLOB>") && h.contains("[ITEM]..."));
        assert!(h.contains("-H, --[no-]heading") && h.contains("    --[no-]line-number"));
        assert!(h.contains("-é, --[no-]café"));
        let miss_j: Str = match 'try_55: {
            let _ = match parse::<SearchCli>(&vec![Str::lit("-j")]) {
                Ok(v) => v,
                Err(e) => break 'try_55 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*miss_j,
            "a value is required for '--threads <NUM>' but none was supplied"
        );
        assert_eq!(
            parse::<SearchCli>(&vec![Str::lit("-k"), Str::lit("0")])?.byte_limit,
            0
        );
        assert_eq!(
            parse::<SearchCli>(&vec![Str::lit("-k"), Str::lit("255")])?.byte_limit,
            255
        );
        assert_eq!(
            parse::<SearchCli>(&vec![Str::lit("-k"), Str::lit("+42")])?.byte_limit,
            42
        );
        assert_eq!(
            parse::<SearchCli>(&vec![Str::lit("-k"), Str::lit("+255")])?.byte_limit,
            255
        );
        let u8_over: Str = match 'try_56: {
            let _ = match parse::<SearchCli>(&vec![Str::lit("-k"), Str::lit("256")]) {
                Ok(v) => v,
                Err(e) => break 'try_56 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*u8_over,
            "invalid value '256' for '--byte-limit <BYTE>': expected a number at most 255"
        );
        let u8_huge: Str = match 'try_57: {
            let _ = match parse::<SearchCli>(&vec![
                Str::lit("-k"),
                Str::lit("99999999999999999999999"),
            ]) {
                Ok(v) => v,
                Err(e) => break 'try_57 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*u8_huge,
            "invalid value '99999999999999999999999' for '--byte-limit <BYTE>': expected a number at most 255"
        );
        let u8_neg: Str = match 'try_58: {
            let _ = match parse::<SearchCli>(&vec![Str::lit("-k"), Str::lit("-1")]) {
                Ok(v) => v,
                Err(e) => break 'try_58 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*u8_neg,
            "invalid value '-1' for '--byte-limit <BYTE>': expected a number"
        );
        let lw_bad_u: Str = match 'try_59: {
            let _ = match parse::<SearchCli>(&vec![
                Str::lit("-j"),
                Str::lit("abc"),
                Str::lit("-j"),
                Str::lit("4"),
            ]) {
                Ok(v) => v,
                Err(e) => break 'try_59 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*lw_bad_u,
            "invalid value 'abc' for '--threads <NUM>': expected a number"
        );
        let lw_over_u: Str = match 'try_60: {
            let _ = match parse::<SearchCli>(&vec![
                Str::lit("-d"),
                Str::lit("99999999999999999999999"),
                Str::lit("-d"),
                Str::lit("2"),
            ]) {
                Ok(v) => v,
                Err(e) => break 'try_60 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*lw_over_u,
            "invalid value '99999999999999999999999' for '--max-depth <DEPTH>': expected a number at most 18446744073709551615"
        );
        let lw_bad_i: Str = match 'try_61: {
            let _ = match parse::<SearchCli>(&vec![
                Str::lit("-n"),
                Str::lit("oops"),
                Str::lit("-n"),
                Str::lit("-5"),
            ]) {
                Ok(v) => v,
                Err(e) => break 'try_61 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*lw_bad_i,
            "invalid value 'oops' for '--offset <OFF>': expected a whole number"
        );
        let lw_bad_c: Str = match 'try_62: {
            let _ = match parse_versioned::<ReplaceCmd>(
                "sd",
                "",
                &vec![
                    Str::lit("-c"),
                    Str::lit("never"),
                    Str::lit("-c"),
                    Str::lit("purple"),
                    Str::lit("a"),
                    Str::lit("b"),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_62 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*lw_bad_c,
            "invalid value 'purple' for '--color <COLOR>': expected one of: never, always, auto"
        );
        Ok(())
    });
}

#[test]
fn hostile_argv_torture_clusters_equals_double_dash_lone_dash_negatives_overflow_leading_help_version()
 {
    rt::testing::check(|| {
        let cl: SearchCli = parse::<SearchCli>(&vec![
            Str::lit("-abc"),
            Str::lit("-j8"),
            Str::lit("-d0"),
            Str::lit("-E*.rs"),
            Str::lit("-asVal"),
            Str::lit("-."),
            Str::lit("-0"),
            Str::lit("--sep="),
            Str::lit("--sep=a=b"),
            Str::lit("-"),
        ])?;
        assert!(cl.all_files && cl.binary && cl.count_only && cl.hidden_dot && cl.nul_sep);
        assert!(cl.threads == 8 && matches!(cl.max_depth, Some(d) if d == 0));
        assert!(cl.exclude.len() == 1 && cl.exclude[0] == "*.rs");
        assert!(matches!(&cl.sep, Some(sv) if sv == "a=b"));
        assert!(cl.items.len() == 1 && cl.items[0] == "-");
        let empty_eq: SearchCli = parse::<SearchCli>(&vec![Str::lit("--sep=")])?;
        assert!(matches!(&empty_eq.sep, Some(sv) if sv == ""));
        let empty_sp: SearchCli = parse::<SearchCli>(&vec![Str::lit("--sep"), Str::new()])?;
        assert!(matches!(&empty_sp.sep, Some(sv) if sv == ""));
        let empty_pos: SearchCli = parse::<SearchCli>(&vec![Str::new()])?;
        assert!(empty_pos.items.len() == 1 && empty_pos.items[0] == "");
        // Attached short `=` is part of the value (POSIX/clap), not a delimiter.
        let eq_attach: SearchCli = parse::<SearchCli>(&vec![Str::lit("-E=foo")])?;
        assert!(eq_attach.exclude.len() == 1 && eq_attach.exclude[0] == "=foo");
        let j_eq: Str = match 'try_63: {
            let _ = match parse::<SearchCli>(&vec![Str::lit("-j=8")]) {
                Ok(v) => v,
                Err(e) => break 'try_63 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*j_eq,
            "invalid value '=8' for '--threads <NUM>': expected a number"
        );
        // End-of-options quotes -V, --version, -h, --help, -, --, -5, and unknown flags.
        let dd: SearchCli = parse_versioned::<SearchCli>(
            "rg",
            "rg 1.0",
            &vec![
                Str::lit("--"),
                Str::lit("-V"),
                Str::lit("--version"),
                Str::lit("-h"),
                Str::lit("--help"),
                Str::lit("-"),
                Str::lit("--"),
                Str::lit("-5"),
                Str::lit("--bogus"),
            ],
        )?;
        assert!(
            dd.items.len() == 8
                && dd.items[0] == "-V"
                && dd.items[3] == "--help"
                && dd.items[4] == "-"
                && dd.items[6] == "-5"
        );
        // Negative numbers as option values vs flags vs positional after `--`.
        assert!(
            matches!(parse::<SearchCli>(&vec![Str::lit("-n"), Str::lit("-5")])?.offset, Some(o1) if o1 == 0 - 5)
        );
        assert!(
            matches!(parse::<SearchCli>(&vec![Str::lit("--offset=-5")])?.offset, Some(o2) if o2 == 0 - 5)
        );
        assert!(
            matches!(parse::<SearchCli>(&vec![Str::lit("-an-5")])?.offset, Some(o3) if o3 == 0 - 5)
        );
        let neg_flag: Str = match 'try_64: {
            let _ = match parse::<SearchCli>(&vec![Str::lit("-5")]) {
                Ok(v) => v,
                Err(e) => break 'try_64 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*neg_flag, "unexpected argument '-5' found");
        let neg_u64: Str = match 'try_65: {
            let _ = match parse::<SearchCli>(&vec![Str::lit("-j"), Str::lit("-5")]) {
                Ok(v) => v,
                Err(e) => break 'try_65 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*neg_u64,
            "invalid value '-5' for '--threads <NUM>': expected a number"
        );
        assert_eq!(
            parse::<NegPosI64>(&vec![Str::lit("--"), Str::lit("-5")])?.val,
            0 - 5
        );
        // Leading `+` and overflow on u64 option.
        assert_eq!(
            parse::<SearchCli>(&vec![Str::lit("-j"), Str::lit("+12")])?.threads,
            12
        );
        assert_eq!(
            parse::<SearchCli>(&vec![Str::lit("-j"), Str::lit("+0")])?.threads,
            0
        );
        assert_eq!(
            parse::<SearchCli>(&vec![Str::lit("--threads=+18446744073709551615")])?.threads,
            u64::MAX
        );
        let ov_u64: Str = match 'try_66: {
            let _ = match parse::<SearchCli>(&vec![
                Str::lit("-j"),
                Str::lit("99999999999999999999999"),
            ]) {
                Ok(v) => v,
                Err(e) => break 'try_66 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*ov_u64,
            "invalid value '99999999999999999999999' for '--threads <NUM>': expected a number at most 18446744073709551615"
        );
        let bad_pp: Str = match 'try_67: {
            let _ = match parse::<SearchCli>(&vec![Str::lit("-j"), Str::lit("++1")]) {
                Ok(v) => v,
                Err(e) => break 'try_67 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*bad_pp,
            "invalid value '++1' for '--threads <NUM>': expected a number"
        );
        // Malformed dash tokens and single-line errors (never dumping full --help).
        for &weird in ["---", "---foo", "-=", "-=bar", "--=", "--=x"].iter() {
            let u: Usage = match 'try_69: {
                let _ = match parse::<SearchCli>(&vec![rt::owned(&weird)]) {
                    Ok(v) => v,
                    Err(e) => break 'try_69 Err(e),
                };
                Ok(refuse(Str::lit("the parse should have succeeded")))
            } {
                Ok(v) => v,
                Err(err) => err,
            };
            assert!(
                u.code == 2
                    && matches!(u.kind, UsageKind::Error(..))
                    && !u.message.contains("Options:")
            );
            let rendered: Str = show(u);
            assert!(!rendered.contains("Reduce filtering") && !rendered.contains("Options:"));
        }
        // --help/-h/--version/-V short-circuit alongside trailing separate bad flags and deferred bad
        // values, while keeping left-to-right error-before-help and option-value consumption.
        for &help_line in [
            "--help --bogus",
            "-h -Z",
            "-uuh",
            "-hV",
            "-j notanumber --help",
            "-j 99999999999999999999999 -h",
        ]
        .iter()
        {
            let u: Usage = match 'try_71: {
                let _ = match parse_versioned::<SearchCli>(
                    "rg",
                    "rg 1.0",
                    &rt::text::split(help_line, " "),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_71 Err(e),
                };
                Ok(refuse(Str::lit("the parse should have succeeded")))
            } {
                Ok(v) => v,
                Err(err) => err,
            };
            assert!(u.code == 0 && matches!(u.kind, UsageKind::Help(..)));
        }
        for &ver_line in [
            "--version --bogus",
            "-V -Z",
            "-uuV",
            "-Vh",
            "-j notanumber --version",
        ]
        .iter()
        {
            let u: Usage = match 'try_73: {
                let _ = match parse_versioned::<SearchCli>(
                    "rg",
                    "rg 1.0",
                    &rt::text::split(ver_line, " "),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_73 Err(e),
                };
                Ok(refuse(Str::lit("the parse should have succeeded")))
            } {
                Ok(v) => v,
                Err(err) => err,
            };
            assert!(u.code == 0 && matches!(u.kind, UsageKind::Version) && u.message == "rg 1.0\n");
        }
        let sub_h: Usage = match 'try_74: {
            let _ = match app("--color purple serve --help") {
                Ok(v) => v,
                Err(e) => break 'try_74 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have succeeded")))
        } {
            Ok(v) => v,
            Err(err) => err,
        };
        assert!(
            sub_h.code == 0
                && matches!(sub_h.kind, UsageKind::Help(..))
                && sub_h.usage == "Usage: app serve [OPTIONS]"
        );
        // `--help=val` and `--version=val` report unexpected value instead of unknown option.
        let heq: Str = match 'try_75: {
            let _ = match parse_versioned::<SearchCli>(
                "rg",
                "rg 1.0",
                &vec![Str::lit("--help=true")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_75 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*heq,
            "unexpected value 'true' for '--help' found; no more were expected"
        );
        let veq: Str = match 'try_76: {
            let _ = match parse_versioned::<SearchCli>(
                "rg",
                "rg 1.0",
                &vec![Str::lit("--version=false")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_76 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*veq,
            "unexpected value 'false' for '--version' found; no more were expected"
        );
        let veq_unver: Str = match 'try_77: {
            let _ = match parse_versioned::<SearchCli>("rg", "", &vec![Str::lit("--version=false")])
            {
                Ok(v) => v,
                Err(e) => break 'try_77 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*veq_unver, "unexpected argument '--version' found");
        // `-s` consumes flag-like tokens verbatim without toggling `--` or triggering help/version.
        for &val in ["-h", "--help", "-V", "--version", "--", "-"].iter() {
            let got: SearchCli = parse_versioned::<SearchCli>(
                "rg",
                "rg 1.0",
                &vec![Str::lit("-s"), rt::owned(&val)],
            )?;
            assert!(matches!(&got.sep, Some(s) if s == val));
        }
        Ok(())
    });
}

#[test]
fn shadowing_h_and_help_stays_consistent_between_standalone_clustered_and_help_output() {
    rt::testing::check(|| {
        let sh: ShadowHelpShort = parse::<ShadowHelpShort>(&vec![Str::lit("-h")])?;
        assert!(sh.human && !sh.all);
        let cl: ShadowHelpShort = parse::<ShadowHelpShort>(&vec![Str::lit("-ah")])?;
        assert!(cl.human && cl.all);
        let long_h: Usage = match 'try_79: {
            let _ = match parse::<ShadowHelpShort>(&vec![Str::lit("--help")]) {
                Ok(v) => v,
                Err(e) => break 'try_79 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have succeeded")))
        } {
            Ok(v) => v,
            Err(u) => u,
        };
        assert!(long_h.code == 0 && matches!(long_h.kind, UsageKind::Help(..)));
        assert!(
            long_h.message.contains("-h, --human")
                && long_h.message.contains("    --help")
                && !long_h.message.contains("-h, --help")
        );
        assert!(parse::<ShadowHelpBoth>(&vec![Str::lit("-h")])?.help);
        assert!(parse::<ShadowHelpBoth>(&vec![Str::lit("--help")])?.help);
        let both_h: Str = help(
            &describe::<ShadowHelpBoth>("tool"),
            ROOT_CMD,
            HelpLevel::Long,
        );
        let first: u64 = rt::text::find(&both_h, "-h, --help").unwrap_or(99999);
        assert!(
            first < 99999 && !both_h[(first + 10) as usize..both_h.len()].contains("-h, --help")
        );
        Ok(())
    });
}

#[test]
fn a_root_action_field_shadowing_h_keeps_parsing_it_as_the_field_and_drops_the_duplicate_help_row()
{
    rt::testing::check(|| {
        let parsed: ShadowRootHelp =
            parse_versioned::<ShadowRootHelp>("rs", "", &vec![Str::lit("-ah")])?;
        let human: bool = match parsed {
            ShadowRootHelp::Run { human, all } => human && all,
            _ => false,
        };
        assert!(human);
        let help: Str = help(&describe::<ShadowRootHelp>("rs"), ROOT_CMD, HelpLevel::Long);
        assert_eq!(
            &*help,
            "Run\n\nUsage: rs [OPTIONS] [COMMAND]\n\nCommands:\n  clear  Clear\n\nOptions:\n  -h, --human  Human sizes\n  -a, --all    All\n      --help   Print help\n"
        );
        Ok(())
    });
}

#[test]
fn a_manual_bool_or_toggle_default_must_be_true_or_false_not_any_other_text() {
    rt::testing::check(|| {
        let bad_flag = Attrs {
            role: ArgRole::Flag {
                default: Some(Str::lit("0")),
                short: Str::new(),
                long: Str::new(),
                aliases: Vec::new(),
                negatable: false,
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
        let mut spec = root(Str::lit("tool"), Str::new());
        let _ = arg(&mut spec, ROOT_CMD, Str::lit("flag"), Kind::Flag, bad_flag);
        let m = matches(spec, &Vec::new())?;
        let flag_bad: Str = match 'try_80: {
            let _ = match <bool as Value>::read(texts(&m, ROOT_CMD, "flag")) {
                Ok(v) => v,
                Err(e) => break 'try_80 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(ValueError { expected, .. }) => expected.clone(),
        };
        assert_eq!(&*flag_bad, "true or false");
        let bad_toggle = Attrs {
            role: ArgRole::Flag {
                default: Some(Str::lit("nope")),
                short: Str::new(),
                long: Str::new(),
                aliases: Vec::new(),
                negatable: false,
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
        let mut tspec = root(Str::lit("tool"), Str::new());
        let _ = arg(
            &mut tspec,
            ROOT_CMD,
            Str::lit("toggle"),
            Kind::Toggle,
            bad_toggle,
        );
        let tm = matches(tspec, &Vec::new())?;
        let toggle_bad: Str = match 'try_81: {
            let _ = match <Toggle as Value>::read(texts(&tm, ROOT_CMD, "toggle")) {
                Ok(v) => v,
                Err(e) => break 'try_81 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(ValueError { expected, .. }) => expected.clone(),
        };
        assert_eq!(&*toggle_bad, "true or false");
        // "true" / "false" keep their meaning and an absent flag is false.
        let yes: bool = <bool as Value>::read(vec![Str::lit("true")])?;
        let no: bool = <bool as Value>::read(vec![Str::lit("false")])?;
        let none: bool = <bool as Value>::read(Vec::new())?;
        assert!(yes && !no && !none);
        Ok(())
    });
}

// ── Derived ArgRole, RawOperand (-- literal), and multi-arity options ──
#[derive(Clone, Debug)]
pub struct OperandCli {
    pub unified: bool,
    pub first: RawOperand,
    pub second: Option<RawOperand>,
    pub rest: Vec<RawOperand>,
}

#[derive(Clone, Debug)]
pub struct BjqLikeCli {
    pub raw_output: bool,
    pub arg: Vec<(Str, Str)>,
    pub argjson: Vec<(Str, Str)>,
    pub override_pair: Option<(Str, Str)>,
    pub triples: Vec<Vec<Str>>,
    pub one_triple: Option<Vec<Str>>,
    pub files: Vec<RawOperand>,
}

#[derive(Clone, Debug)]
pub struct ReqPairCli {
    pub pair: (Str, Str),
}

#[test]
fn derived_cli_rawoperand_preserves_after_double_dash_for_required_optional_and_repeated_positionals()
 {
    rt::testing::check(|| {
        let parsed: OperandCli = parse::<OperandCli>(&vec![
            Str::lit("-u"),
            Str::lit("-"),
            Str::lit("--"),
            Str::lit("-"),
            Str::lit("-u"),
            Str::lit("tail"),
        ])?;
        assert!(parsed.unified);
        assert!(
            parsed.first
                == (RawOperand {
                    path: rt::OsPath::from_str("-"),
                    after_double_dash: false
                })
        );
        assert!(parsed.first.is_stdin());
        assert!(
            parsed.second
                == (Some(RawOperand {
                    path: rt::OsPath::from_str("-"),
                    after_double_dash: true
                }))
        );
        if let Some(sec) = &parsed.second {
            assert!(!sec.is_stdin());
        }
        assert_eq!(parsed.rest.len() as u64, 2);
        assert!(
            parsed.rest[0]
                == (RawOperand {
                    path: rt::OsPath::from_str("-u"),
                    after_double_dash: true
                })
        );
        assert!(
            parsed.rest[1]
                == (RawOperand {
                    path: rt::OsPath::from_str("tail"),
                    after_double_dash: true
                })
        );
        let only_one: OperandCli = parse::<OperandCli>(&vec![Str::lit("--"), Str::lit("-")])?;
        assert!(!only_one.unified);
        assert!(
            only_one.first
                == (RawOperand {
                    path: rt::OsPath::from_str("-"),
                    after_double_dash: true
                })
        );
        assert!(!only_one.first.is_stdin());
        assert!(matches!(only_one.second, None));
        assert_eq!(only_one.rest.len() as u64, 0);
        Ok(())
    });
}

#[test]
fn derived_multi_arity_options_parse_pairs_auto_inferred_pairs_last_wins_triples_and_rawoperand_together()
 {
    rt::testing::check(|| {
        let spec = describe::<BjqLikeCli>("bjq");
        let help_text = help(&spec, ROOT_CMD, HelpLevel::Long);
        assert!(help_text.contains("--arg <NAME> <VALUE>"));
        assert!(help_text.contains("--argjson <NAME> <JSON>"));
        assert!(help_text.contains("--triples <A> <B> <C>"));
        let c: BjqLikeCli = parse_versioned::<BjqLikeCli>(
            "bjq",
            "",
            &vec![
                Str::lit("-r"),
                Str::lit("--arg"),
                Str::lit("x"),
                Str::lit("-1"),
                Str::lit("--arg"),
                Str::lit("y"),
                Str::lit("two"),
                Str::lit("--argjson"),
                Str::lit("cfg"),
                Str::lit("{\"ok\":true}"),
                Str::lit("--override-pair"),
                Str::lit("a"),
                Str::lit("1"),
                Str::lit("--override-pair"),
                Str::lit("b"),
                Str::lit("2"),
                Str::lit("--triples"),
                Str::lit("p"),
                Str::lit("q"),
                Str::lit("r"),
                Str::lit("--triples"),
                Str::lit("s"),
                Str::lit("t"),
                Str::lit("u"),
                Str::lit("--one-triple"),
                Str::lit("1"),
                Str::lit("2"),
                Str::lit("3"),
                Str::lit("-"),
                Str::lit("--"),
                Str::lit("-"),
                Str::lit("--arg"),
            ],
        )?;
        assert!(c.raw_output);
        assert!(
            c.arg.len() == 2
                && c.arg[0].0 == "x"
                && c.arg[0].1 == "-1"
                && c.arg[1].0 == "y"
                && c.arg[1].1 == "two"
        );
        assert!(
            c.argjson.len() == 1 && c.argjson[0].0 == "cfg" && c.argjson[0].1 == "{\"ok\":true}"
        );
        assert!(matches!(&c.override_pair, Some(p) if p.0 == "b" && p.1 == "2"));
        assert!(
            c.triples
                == vec![
                    vec![Str::lit("p"), Str::lit("q"), Str::lit("r")],
                    vec![Str::lit("s"), Str::lit("t"), Str::lit("u")]
                ]
        );
        assert!(c.one_triple == Some(vec![Str::lit("1"), Str::lit("2"), Str::lit("3")]));
        assert_eq!(c.files.len() as u64, 3);
        assert!(c.files[0].is_stdin());
        assert!(
            c.files[1]
                == (RawOperand {
                    path: rt::OsPath::from_str("-"),
                    after_double_dash: true
                })
                && !c.files[1].is_stdin()
        );
        assert!(
            c.files[2]
                == (RawOperand {
                    path: rt::OsPath::from_str("--arg"),
                    after_double_dash: true
                })
        );
        let req: ReqPairCli =
            parse::<ReqPairCli>(&vec![Str::lit("--pair"), Str::lit("k"), Str::lit("v")])?;
        assert!(req.pair.0 == "k" && req.pair.1 == "v");
        let req_miss: Str = match 'try_82: {
            let _ = match parse::<ReqPairCli>(&Vec::new()) {
                Ok(v) => v,
                Err(e) => break 'try_82 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*req_miss,
            "the following required arguments were not provided:\n  --pair <KEY> <VAL>"
        );
        let req_short: Str = match 'try_83: {
            let _ = match parse::<ReqPairCli>(&vec![Str::lit("--pair"), Str::lit("only")]) {
                Ok(v) => v,
                Err(e) => break 'try_83 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*req_short,
            "2 values are required for '--pair <KEY> <VAL>' but only 1 was supplied"
        );
        Ok(())
    });
}

// ── Day 1 ergonomics: report without FFI, and usage named by argv[0] ──
/// A process that says it runs as `/opt/example/bin/my-tool`, so a test can see the name
/// `parse_self` writes into usage without building a real executable.
pub struct ArgsProcess;
impl ArgsProcess {
    pub fn provide() -> rt::service::Provided {
        rt::sys::PROCESS.provide_fixed(&(&Self as &dyn rt::sys::Process))
    }
}
impl rt::sys::Process for ArgsProcess {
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
        Ok(Str::lit("/opt/example/bin/my-tool"))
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

/// Regression shape: a struct command with no explicit program name, parsed through
/// `@derive(cli.Command)`.
#[derive(Clone, Debug)]
pub struct Args {
    pub count: u64,
    pub path: Option<Str>,
}

/// A minimal `code == 0` help page used to exercise `cli.report`'s stdout write paths.
pub(crate) fn report_help_page() -> Usage {
    Usage {
        message: Str::lit("Help text"),
        usage: Str::lit("Usage: x"),
        code: 0,
        kind: UsageKind::Help(HelpLevel::Short),
    }
}

#[test]
fn cli_report_needs_only_stdio_and_writes_help_to_stdout_an_error_to_stderr() {
    rt::testing::check(|| {
        let _layer_85 = rt::sys::stdio::Capture::provide();

        let help_code: u8 = report(report_help_page());
        assert_eq!(help_code, 0);
        assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "Help text");
        assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
        let refused: Usage = match 'try_84: {
            let _ = match matches(root(Str::lit("x"), Str::new()), &vec![Str::lit("--bogus")]) {
                Ok(v) => v,
                Err(e) => break 'try_84 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have been refused")))
        } {
            Ok(v) => v,
            Err(u) => u,
        };
        let err_code: u8 = report(refused);
        assert_eq!(err_code, 2);
        assert_eq!(
            &*rt::sys::stdio::Capture::stderr_text()?,
            "error: unexpected argument '--bogus' found\n\nUsage: x\n\nFor more information, try '--help'.\n"
        );
        Ok(())
    });
}

/// A `std.sys.Stdio` wrapper that fails `write_out` with `kind` and forwards every other op.
pub struct ReportFailStdout {
    kind: IoKind,
}
impl ReportFailStdout {
    pub fn provide(kind: IoKind) -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self { kind });
        rt::sys::STDIO.provide(layer)
    }
}
impl rt::sys::Stdio for ReportFailStdout {
    /// Reads once from standard input onto the end of `into`: how many bytes landed, `0` at end
    /// of input. A failure names `"<stdin>"`.
    fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
        rt::sys::stdio::read_in(into)
    }
    fn write_out(&self, _bytes: &[u8]) -> Result<(), IoError> {
        Err(rt::sys::io(self.kind, "<stdout>"))
    }
    /// Receives a zero cursor and records the accepted prefix even on failure. The default
    /// can only record a successful whole write.
    fn write_out_progress(&self, bytes: &[u8], written: &mut u64) -> Result<(), IoError> {
        rt::sys::stdio::write_out_progress(bytes, written)
    }
    /// Writes all of `bytes` to standard error. A failure names `"<stderr>"`.
    fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::stdio::write_err_bytes(bytes)
    }
    /// Writes `s` and a newline to standard error in one write; a failed write is dropped.
    ///
    /// On [[std.sys.SystemStdio]], this suppresses `SIGPIPE` through the same guarded stderr path
    /// as [[std.sys.Stdio.write_err_bytes_no_sigpipe]], dropping any guard `fcntl` or write error,
    /// and carries the same Linux signal-mask and macOS `dup2` / shared open file description
    /// (`2>&1`) assumptions documented there. Custom `Stdio` layers define their own behavior.
    fn eprintln(&self, s: &str) {
        rt::sys::stdio::eprintln(s)
    }
    /// Whether descriptor `fd` (`0` stdin, `1` stdout, `2` stderr) refers to a terminal (`isatty(3)`).
    fn is_tty(&self, fd: i32) -> bool {
        rt::sys::stdio::is_tty(fd)
    }
    /// Reads once from standard input onto the end of `into`, appending at most `max_bytes` bytes
    /// even when `into` holds more spare capacity. When `max_bytes == 0`, returns `0` immediately
    /// without reserving capacity or issuing a read (pass `max_bytes > 0` to distinguish a zero cap
    /// from end of input). On [[std.sys.SystemStdio]] for POSIX/WASM, the single read requests
    /// `min(max_bytes, max(spare, std.sys.READ_SPARE), std.os.IO_MAX)` bytes (never reserving an
    /// unbounded `max_bytes` upfront and never consuming more than `max_bytes` from a non-seekable
    /// stream), reuses existing spare capacity without allocating when it already covers the
    /// request, retries `EINTR`, and leaves `into`'s length and existing bytes unchanged on EOF or
    /// error (capacity may have grown). On Windows, redirected handles request at most
    /// `min(max_bytes, std.sys.READ_SPARE)` bytes (delivering partial bytes on `ERROR_MORE_DATA`
    /// and avoiding zero-filling large spare tails); interactive consoles decode UTF-16 via
    /// `ReadConsoleW` under a dedicated console lock, fetching at most `(max_bytes - 1) / 3` code
    /// units (plus 1 trailing low surrogate when needed) for `max_bytes >= 4` and reading at the
    /// granularity of one Unicode scalar for `1 <= max_bytes <= 3` while buffering the remaining
    /// `0..=3` UTF-8 bytes in a per-process spill slot keyed by the console handle so subsequent
    /// `read_in` or `read_in_max` calls never lose bytes or exceed `max_bytes`. A failure names
    /// `"<stdin>"`. Layers that do not override this op fail `std.os.ENOTSUP` naming `"<stdin>"`
    /// (even when `max_bytes == 0`) rather than calling [[std.sys.Stdio.read_in]] and truncating,
    /// which would discard unread bytes from a non-seekable stream.
    fn read_in_max(&self, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
        rt::sys::stdio::read_in_max(_into, _max_bytes)
    }
    /// Writes all of `bytes` to standard output without letting a closed stdout pipe kill the
    /// process via `SIGPIPE` when `SIGPIPE` is at `SIG_DFL` (Blood's startup default).
    ///
    /// On [[std.sys.SystemStdio]], empty `bytes` returns immediately without calling into the OS,
    /// and any failure names `"<stdout>"`. Linux blocks `SIGPIPE` on only the calling thread via
    /// `pthread_sigmask` around the write to descriptor `1`, drains a resulting broken-pipe signal
    /// via zero-timeout `sigtimedwait` (preserving a `SIGPIPE` that was already blocked and
    /// pending on entry), and unblocks `SIGPIPE` only if it started unblocked and draining
    /// succeeded; macOS acquires a process-wide refcounted `F_SETNOSIGPIPE` guard on stdout's
    /// open file description (fd `1`) under `SIG_TBL_STDIO_NOSIGPIPE_LOCK`
    /// (`RtRoot[ROOT_SIGNALS_TABLE]`),
    /// releasing the lock before writing and restoring `0` when the last concurrent caller exits
    /// if the `0 -> 1` caller observed it clear, propagating any `fcntl` error before writing;
    /// Windows and WebAssembly have no `SIGPIPE` and write directly. Because macOS tracks fd `1`
    /// and fd `2` in separate refcount slots, this assumes fd `1` is not concurrently swapped via
    /// `dup2` and does not share an open file description with fd `2` (such as `2>&1`), where the
    /// first owning slot to exit can restore `0` while a concurrent write on the other descriptor
    /// is still in flight.
    ///
    /// Layers inheriting the default body (neither overriding this op nor forwarding it with `..`)
    /// delegate directly to [[std.sys.Stdio.write_out]]: the default body performs no descriptor
    /// `1` or signal-mask operations of its own and propagates any `IoError` from `write_out`
    /// unchanged. Forwarding wrappers using `..` without overriding this op forward it to the
    /// captured `Stdio` provider, bypassing any `write_out` override on the wrapper.
    fn write_out_no_sigpipe(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::stdio::write_out_no_sigpipe(bytes)
    }
    /// Writes all of `bytes` to standard error without letting a closed stderr pipe kill the
    /// process via `SIGPIPE` when `SIGPIPE` is at `SIG_DFL` (Blood's startup default).
    ///
    /// On [[std.sys.SystemStdio]], empty `bytes` returns immediately without calling into the OS;
    /// Linux blocks `SIGPIPE` on only the calling thread via `pthread_sigmask` around the write
    /// to descriptor `2`, drains a resulting broken-pipe signal via zero-timeout `sigtimedwait`
    /// (preserving a `SIGPIPE` that was already blocked and pending on entry), and unblocks
    /// `SIGPIPE` only if it started unblocked and draining succeeded; macOS acquires a
    /// process-wide refcounted `F_SETNOSIGPIPE` guard on stderr's
    /// open file description (fd `2`) under `SIG_TBL_STDIO_NOSIGPIPE_LOCK`
    /// (`RtRoot[ROOT_SIGNALS_TABLE]`),
    /// releasing the lock before writing and restoring `0` when the last concurrent caller exits
    /// if the `0 -> 1` caller observed it clear, propagating any `fcntl` error before writing;
    /// Windows and WebAssembly have no `SIGPIPE` and write directly. Because macOS tracks fd `1`
    /// and fd `2` in separate refcount slots, this assumes fd `2` is not concurrently swapped via
    /// `dup2` and does not share an open file description with fd `1` (such as `2>&1`), where the
    /// first owning slot to exit can restore `0` while a concurrent write on the other descriptor
    /// is still in flight.
    ///
    /// Layers that do not override this op delegate to [[std.sys.Stdio.write_err_bytes]] without
    /// touching descriptor `2` or the thread's signal mask. A failure names `"<stderr>"`.
    fn write_err_bytes_no_sigpipe(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::stdio::write_err_bytes_no_sigpipe(bytes)
    }
}

#[test]
fn cli_report_returns_0_on_brokenpipe_and_1_quietly_on_other_stdout_write_errors() {
    rt::testing::check(|| {
        {
            let _layer_89 = rt::sys::stdio::Capture::provide();

            {
                let _layer_86 = ReportFailStdout::provide(IoKind::BrokenPipe);

                assert_eq!(report(report_help_page()), 0);
            }
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
            let failure_kinds: &[IoKind] = &[
                IoKind::Other(libc::ENOSPC),
                IoKind::Other(libc::EIO),
                IoKind::Denied,
            ];
            for &kind in failure_kinds.iter() {
                {
                    let _layer_88 = ReportFailStdout::provide(kind);

                    assert_eq!(report(report_help_page()), 1);
                }
                assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
            }
        }
        // Both layers map errno via `io_of` (`EPIPE` / `ENOSPC`), unlike `ReportFailStdout`.
        {
            let _layer_90 = rt::sys::stdio::BrokenPipe::provide();

            assert_eq!(report(report_help_page()), 0);
        }
        {
            let _layer_91 = rt::sys::stdio::Full::provide();

            assert_eq!(report(report_help_page()), 1);
            Ok(())
        }
    });
}

#[test]
fn parse_self_and_run_take_the_program_name_from_the_process_s_own_path() {
    rt::testing::check(|| {
        {
            let _layer_93 = rt::sys::env::Test::provide();
            let _layer_94 = ArgsProcess::provide();

            rt::sys::env::Test::push_arg("-n");
            rt::sys::env::Test::push_arg("7");
            let parsed: Args = parse_self::<Args>()?;
            assert_eq!(parsed.count, 7);
            rt::sys::env::Test::push_arg("--bogus");
            let shown: Str = match 'try_92: {
                let _ = match parse_self::<Args>() {
                    Ok(v) => v,
                    Err(e) => break 'try_92 Err(e),
                };
                Ok(Str::lit("ok"))
            } {
                Ok(v) => v,
                Err(Usage { usage, .. }) => usage,
            };
            assert_eq!(&*shown, "Usage: my-tool [OPTIONS] [PATH]");
        }
        {
            let _layer_95 = rt::sys::env::Test::provide();
            let _layer_96 = ArgsProcess::provide();
            let _layer_97 = rt::sys::stdio::Capture::provide();

            rt::sys::env::Test::push_arg("--bogus");
            let code: u8 = rt::sure(run::<_, Args>(|a| -> Result<_, std::convert::Infallible> {
                Ok(ct_run_body(a))
            }));
            assert_eq!(code, 2);
            assert!(
                rt::sys::stdio::Capture::stderr_text()?
                    .starts_with("error: unexpected argument '--bogus' found")
            );
        }
        {
            let _layer_98 = rt::sys::env::Test::provide();
            let _layer_99 = ArgsProcess::provide();
            let _layer_100 = rt::sys::stdio::Capture::provide();

            rt::sys::env::Test::push_arg("-n");
            rt::sys::env::Test::push_arg("7");
            let code: u8 = rt::sure(run::<_, Args>(|a| -> Result<_, std::convert::Infallible> {
                Ok(ct_run_body(a))
            }));
            assert_eq!(code, 7);
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
            Ok(())
        }
    });
}

/// The action `cli.run` hands its parsed command to: the default count, as the exit code.
pub(crate) fn ct_run_body(a: &Args) -> u8 {
    a.count as u8
}

#[derive(Clone, Debug)]
pub struct CtRunBodyErr {
    pub detail: Str,
}

pub(crate) fn ct_fail_body(opts: &Args) -> Result<u8, CtRunBodyErr> {
    Err(CtRunBodyErr {
        detail: rt::text(&[&"boom:", &opts.count]),
    })
}

#[derive(Clone, Copy, Debug)]
pub struct CtEnvDemo {
    pub port: u64,
}

#[test]
fn cli_run_accepts_inline_closures_with_ambient_services_propagates_fails_e_and_run_as_wires_version()
 {
    rt::testing::check(|| {
        {
            let _layer_102 = rt::sys::env::Test::provide();
            let _layer_103 = ArgsProcess::provide();
            let _layer_104 = rt::sys::stdio::Capture::provide();

            rt::sys::env::Test::push_arg("-n");
            rt::sys::env::Test::push_arg("42");
            let code: u8 = rt::sure(run::<_, Args>(
                |opts: &Args| -> Result<_, std::convert::Infallible> {
                    let _ = match 'try_101: {
                        match rt::sys::stdio::write_out(
                            rt::text(&[&"count=", &opts.count, &"\n"]).as_bytes(),
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_101 Err(e),
                        };
                        Ok(true)
                    } {
                        Ok(v) => v,
                        Err(IoError { .. }) => false,
                    };
                    Ok(0)
                },
            ));
            assert_eq!(code, 0);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "count=42\n");
        }
        {
            let _layer_106 = rt::sys::env::Test::provide();
            let _layer_107 = ArgsProcess::provide();
            let _layer_108 = rt::sys::stdio::Capture::provide();

            rt::sys::env::Test::push_arg("-n");
            rt::sys::env::Test::push_arg("9");
            let msg: Str = match 'try_105: {
                let _ = match run::<_, Args>(|opts: &Args| -> Result<_, CtRunBodyErr> {
                    Ok(ct_fail_body(opts)?)
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_105 Err(e),
                };
                Ok(Str::lit("ok"))
            } {
                Ok(v) => v,
                Err(CtRunBodyErr { detail }) => detail,
            };
            assert_eq!(&*msg, "boom:9");
        }
        {
            let _layer_109 = rt::sys::env::Test::provide();
            let _layer_110 = ArgsProcess::provide();
            let _layer_111 = rt::sys::stdio::Capture::provide();

            rt::sys::env::Test::push_arg("--version");
            let code: u8 = rt::sure(run_as::<_, Args>(
                "my-tool",
                "my-tool 2.3.4",
                |_opts: &Args| -> Result<_, std::convert::Infallible> { Ok(99) },
            ));
            assert_eq!(code, 0);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "my-tool 2.3.4\n");
        }
        {
            let _layer_113 = rt::sys::env::Test::provide();
            let _layer_114 = rt::sys::stdio::Capture::provide();

            rt::sys::env::Test::push_arg("-n");
            rt::sys::env::Test::push_arg("11");
            let detail: Str = match 'try_112: {
                let _ =
                    match run_as::<_, Args>("args", "", |opts: &Args| -> Result<_, CtRunBodyErr> {
                        Ok(ct_fail_body(opts)?)
                    }) {
                        Ok(v) => v,
                        Err(e) => break 'try_112 Err(e),
                    };
                Ok(Str::lit("ok"))
            } {
                Ok(v) => v,
                Err(CtRunBodyErr { detail }) => detail.clone(),
            };
            assert_eq!(&*detail, "boom:11");
            Ok(())
        }
    });
}

#[test]
fn cli_run_as_and_cli_try_parse_env_as_work_without_std_sys_process_honor_version_and_load_env_fallbacks()
 {
    rt::testing::check(|| {
        // Notice: ZERO std.sys.Process provided in any block below.
        {
            let _layer_115 = rt::sys::env::Test::provide();
            let _layer_116 = rt::sys::stdio::Capture::provide();

            rt::sys::env::Test::push_arg("--version");
            let code: u8 = rt::sure(run_as::<_, CtEnvDemo>(
                "demo",
                "1.2.3",
                |&_opts| -> Result<_, std::convert::Infallible> { Ok(99) },
            ));
            assert_eq!(code, 0);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "1.2.3\n");
        }
        {
            let _layer_117 = rt::sys::env::Test::provide();
            let _layer_118 = rt::sys::stdio::Capture::provide();

            rt::sys::env::Test::push_arg("--bogus");
            let code: u8 = rt::sure(run_as::<_, CtEnvDemo>(
                "demo",
                "1.2.3",
                |&_opts| -> Result<_, std::convert::Infallible> { Ok(0) },
            ));
            assert_eq!(code, 2);
            let err: Str = rt::sys::stdio::Capture::stderr_text()?;
            assert!(err.contains("Usage: demo "));
        }
        {
            let _layer_120 = rt::sys::env::Test::provide();
            let _layer_121 = rt::sys::stdio::Capture::provide();

            rt::sys::env::Test::set("DEMO_PORT", "8080");
            let code: u8 = rt::sure(run_as::<_, CtEnvDemo>(
                "demo",
                "1.2.3",
                |&opts| -> Result<_, std::convert::Infallible> {
                    let _ = match 'try_119: {
                        match rt::sys::stdio::write_out(
                            rt::text(&[&"port=", &opts.port, &"\n"]).as_bytes(),
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_119 Err(e),
                        };
                        Ok(true)
                    } {
                        Ok(v) => v,
                        Err(IoError { .. }) => false,
                    };
                    Ok(0)
                },
            ));
            assert_eq!(code, 0);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "port=8080\n");
        }
        {
            let _layer_122 = rt::sys::env::Test::provide();

            rt::sys::env::Test::set("DEMO_PORT", "8080");
            rt::sys::env::Test::push_arg("--port");
            rt::sys::env::Test::push_arg("9090");
            let parsed: CtEnvDemo = try_parse_env_as::<CtEnvDemo>("demo", "1.2.3")?;
            assert_eq!(parsed.port, 9090);
            Ok(())
        }
    });
}

// ── `@cli.Command(alias: ..)`: extra long names for options, flags, counts and subcommands ──
/// An option, a multi-alias option and a negatable flag with aliases: help renders every long
/// name while usage, errors and duplicate reports keep the primary one.
#[derive(Clone, Debug)]
pub struct Aliased {
    pub path: Str,
    pub depth: Option<u64>,
    pub page: bool,
}

/// Aliases on a flag, a `cli.Toggle`, a count, a list and a `last_wins` option.
#[derive(Clone, Debug)]
pub struct AliasRoles {
    pub silent: bool,
    pub show_hidden: Toggle,
    pub job: u8,
    pub tags: Vec<Str>,
    pub label: Option<Str>,
}

/// Subcommands entered by alias, each with its own options and positionals.
#[derive(Clone, Debug)]
pub enum Remote {
    Get { key: Str, line: Option<u64> },
    Delete(Str),
}

/// A parent option beside those subcommands: its alias matches after the subcommand too.
#[derive(Clone, Debug)]
pub struct RemoteCli {
    pub verbose: bool,
    pub cmd: Remote,
}

pub fn aliased(line: &str) -> Result<Aliased, Usage> {
    parse::<Aliased>(&argv(line))
}

pub fn aliased_says(line: &str) -> Str {
    match 'try_123: {
        match aliased(line) {
            Ok(v) => v,
            Err(e) => break 'try_123 Err(e),
        };
        Ok(Str::lit("ok"))
    } {
        Ok(v) => v,
        Err(u) => show(u),
    }
}

pub fn aliased_error(line: &str) -> Str {
    match 'try_124: {
        match aliased(line) {
            Ok(v) => v,
            Err(e) => break 'try_124 Err(e),
        };
        Ok(Str::lit("ok"))
    } {
        Ok(v) => v,
        Err(Usage { message, .. }) => head(&message),
    }
}

#[test]
fn an_option_alias_parses_spaced_and_with_equals_like_its_primary() {
    rt::testing::check(|| {
        let spaced: Aliased = aliased("--file /data")?;
        let equals: Aliased = aliased("--file=/data")?;
        let primary: Aliased = aliased("--path /data")?;
        assert_eq!(&*spaced.path, "/data");
        assert_eq!(&*equals.path, "/data");
        assert_eq!(&*primary.path, "/data");
        Ok(())
    });
}

#[test]
fn a_multi_alias_option_and_its_primary_are_one_argument() {
    rt::testing::check(|| {
        let second: Aliased = aliased("--path p --depth 2")?;
        let third: Aliased = aliased("--path p --max-depth 3")?;
        let fourth: Aliased = aliased("--path p --md 4")?;
        let fifth: Aliased = aliased("--path p --md=5")?;
        assert!(matches!(second.depth, Some(value) if value == 2));
        assert!(matches!(third.depth, Some(value) if value == 3));
        assert!(matches!(fourth.depth, Some(value) if value == 4));
        assert!(matches!(fifth.depth, Some(value) if value == 5));
        assert_eq!(
            &*aliased_error("--path p --depth 1 --max-depth 2"),
            "the argument '--depth <DEPTH>' cannot be used multiple times"
        );
        assert_eq!(
            &*aliased_error("--path p --md deep"),
            "invalid value 'deep' for '--depth <DEPTH>': expected a number"
        );
        Ok(())
    });
}

#[test]
fn a_negatable_flag_answers_on_its_alias_and_on_that_alias_s_no_form() {
    rt::testing::check(|| {
        let on: Aliased = aliased("--path p --page")?;
        let alias_on: Aliased = aliased("--path p --pager")?;
        let off: Aliased = aliased("--path p --no-page")?;
        let alias_off: Aliased = aliased("--path p --no-pager")?;
        assert!(on.page);
        assert!(alias_on.page);
        assert!(!off.page);
        assert!(!alias_off.page);
        assert_eq!(
            &*aliased_error("--path p --no-path"),
            "unexpected argument '--no-path' found"
        );
        Ok(())
    });
}

#[test]
fn help_lists_every_alias_while_usage_errors_and_duplicates_keep_the_primary() {
    rt::testing::check(|| {
        assert_eq!(
            &*aliased_says("--help"),
            "An option, a multi-alias option and a negatable flag with aliases: help renders every long\n\nUsage: aliased [OPTIONS] --path <PATH>\n\nOptions:\n      --path, --file <PATH>               What to read\n  -d, --depth, --max-depth, --md <DEPTH>  How deep\n      --[no-]page, --[no-]pager           Page it\n  -h, --help                              Print help\n"
        );
        Ok(())
    });
}

#[test]
fn flags_toggles_counts_lists_and_last_wins_all_answer_to_their_aliases() {
    rt::testing::check(|| {
        let quiet: AliasRoles =
            parse::<AliasRoles>(&vec![Str::lit("--quiet"), Str::lit("--hidden=false")])?;
        assert!(quiet.silent);
        assert!(!quiet.show_hidden.on);
        let counted: AliasRoles = parse::<AliasRoles>(&vec![
            Str::lit("--job"),
            Str::lit("--jobs"),
            Str::lit("--jobs"),
        ])?;
        assert_eq!(counted.job, 3);
        let listed: AliasRoles = parse::<AliasRoles>(&vec![
            Str::lit("--tag"),
            Str::lit("a"),
            Str::lit("--tag"),
            Str::lit("b"),
        ])?;
        assert!(listed.tags.len() == 2 && listed.tags[1] == "b");
        let last: AliasRoles = parse::<AliasRoles>(&vec![
            Str::lit("--label"),
            Str::lit("first"),
            Str::lit("--lbl"),
            Str::lit("second"),
        ])?;
        assert!(matches!(&last.label, Some(value) if value == "second"));
        let back: AliasRoles = parse::<AliasRoles>(&vec![
            Str::lit("--lbl"),
            Str::lit("first"),
            Str::lit("--label"),
            Str::lit("second"),
        ])?;
        assert!(matches!(&back.label, Some(value) if value == "second"));
        let valued: Str = match 'try_125: {
            let _ = match parse::<AliasRoles>(&vec![Str::lit("--quiet=yes")]) {
                Ok(v) => v,
                Err(e) => break 'try_125 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*valued,
            "unexpected value 'yes' for '--quiet' found; no more were expected"
        );
        Ok(())
    });
}

#[test]
fn a_subcommand_alias_enters_the_same_command_with_its_options() {
    rt::testing::check(|| {
        let by_name: Remote = parse_versioned::<Remote>(
            "remote",
            "",
            &vec![
                Str::lit("get"),
                Str::lit("app.main"),
                Str::lit("-l"),
                Str::lit("3"),
            ],
        )?;
        let by_alias: Remote = parse_versioned::<Remote>(
            "remote",
            "",
            &vec![
                Str::lit("info"),
                Str::lit("app.main"),
                Str::lit("-l"),
                Str::lit("3"),
            ],
        )?;
        let bare_alias: Remote =
            parse_versioned::<Remote>("remote", "", &vec![Str::lit("info"), Str::lit("app.main")])?;
        let by_second: Remote = parse_versioned::<Remote>(
            "remote",
            "",
            &vec![
                Str::lit("show"),
                Str::lit("app.main"),
                Str::lit("--line-number"),
                Str::lit("3"),
            ],
        )?;
        let removed: Remote =
            parse_versioned::<Remote>("remote", "", &vec![Str::lit("del"), Str::lit("app.main")])?;
        assert!(
            (match by_name {
                Remote::Get {
                    key,
                    line: Some(value),
                } => key == "app.main" && value == 3,
                _ => false,
            })
        );
        assert!(
            (match by_alias {
                Remote::Get {
                    key,
                    line: Some(value),
                } => key == "app.main" && value == 3,
                _ => false,
            })
        );
        assert!(
            (match bare_alias {
                Remote::Get { key, line } => key == "app.main" && !line.is_some(),
                _ => false,
            })
        );
        assert!(
            (match by_second {
                Remote::Get {
                    key,
                    line: Some(value),
                } => key == "app.main" && value == 3,
                _ => false,
            })
        );
        assert!(
            (match removed {
                Remote::Delete(key) => key == "app.main",
                _ => false,
            })
        );
        let unknown: Str = match 'try_126: {
            let _ = match parse_versioned::<Remote>("remote", "", &vec![Str::lit("nope")]) {
                Ok(v) => v,
                Err(e) => break 'try_126 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*unknown, "unrecognized subcommand 'nope'");
        let after: RemoteCli = parse_versioned::<RemoteCli>(
            "remote",
            "",
            &vec![Str::lit("info"), Str::lit("app.main"), Str::lit("--verb")],
        )?;
        let before: RemoteCli = parse_versioned::<RemoteCli>(
            "remote",
            "",
            &vec![Str::lit("-v"), Str::lit("get"), Str::lit("k")],
        )?;
        assert!(after.verbose);
        assert!(before.verbose);
        Ok(())
    });
}

#[test]
fn help_lists_every_subcommand_alias() {
    rt::testing::check(|| {
        let s: Spec = describe::<Remote>("remote");
        assert_eq!(
            &*help(&s, ROOT_CMD, HelpLevel::Long),
            "Subcommands entered by alias, each with its own options and positionals.\n\nUsage: remote <COMMAND>\n\nCommands:\n  get, info, show  Show one\n  delete, del      Remove one\n\nOptions:\n  -h, --help  Print help\n"
        );
        Ok(())
    });
}

/// Exact-token aliases (`+i`, `-safe`, `-mode`) derived via `@cli.Command`.
#[derive(Clone, Debug)]
pub struct ExactAliasCmd {
    pub interactive: bool,
    pub safe: bool,
    pub silent: bool,
    pub mode: Option<Str>,
    pub items: Vec<Str>,
}

#[test]
fn derive_command_accepts_exact_token_i_and_safe_aliases_end_to_end() {
    rt::testing::check(|| {
        let parsed: ExactAliasCmd = parse::<ExactAliasCmd>(&vec![
            Str::lit("+i"),
            Str::lit("-safe"),
            Str::lit("-mode"),
            Str::lit("fast"),
            Str::lit("--"),
            Str::lit("+i"),
            Str::lit("-safe"),
        ])?;
        assert!(parsed.interactive && parsed.safe && !parsed.silent);
        assert!(matches!(&parsed.mode, Some(m) if m == "fast"));
        assert!(parsed.items == vec![Str::lit("+i"), Str::lit("-safe")]);
        Ok(())
    });
}

/// A derived enum whose default action declares `+i` alongside a named subcommand aliased to
/// `+i`, plus a non-colliding `+v` default-action flag and a bare `foo` alias.
#[derive(Clone, Debug)]
pub enum DefaultPlusAliasCmd {
    Run {
        interactive: bool,
        verbose: bool,
        foo_flag: bool,
        item: Option<Str>,
    },
    Insert,
}

#[test]
fn derived_named_subcommand_i_alias_beats_default_action_i_flag_alias() {
    rt::testing::check(|| {
        let sub: DefaultPlusAliasCmd = parse::<DefaultPlusAliasCmd>(&vec![Str::lit("+i")])?;
        assert!(matches!(sub, DefaultPlusAliasCmd::Insert));
        let bare: DefaultPlusAliasCmd = parse::<DefaultPlusAliasCmd>(&vec![Str::lit("foo")])?;
        assert!(matches!(bare, DefaultPlusAliasCmd::Insert));
        let long_foo: DefaultPlusAliasCmd = parse::<DefaultPlusAliasCmd>(&vec![Str::lit("--foo")])?;
        assert!(
            (match long_foo {
                DefaultPlusAliasCmd::Run {
                    interactive,
                    verbose,
                    foo_flag,
                    item,
                } => {
                    !interactive && !verbose && foo_flag && !item.is_some()
                }
                DefaultPlusAliasCmd::Insert => false,
            })
        );
        let ok_plus: DefaultPlusAliasCmd = parse::<DefaultPlusAliasCmd>(&vec![Str::lit("+v")])?;
        assert!(
            (match ok_plus {
                DefaultPlusAliasCmd::Run {
                    interactive,
                    verbose,
                    foo_flag,
                    item,
                } => {
                    !interactive && verbose && !foo_flag && !item.is_some()
                }
                DefaultPlusAliasCmd::Insert => false,
            })
        );
        let after_pos: DefaultPlusAliasCmd =
            parse::<DefaultPlusAliasCmd>(&vec![Str::lit("note"), Str::lit("+i")])?;
        assert!(
            (match after_pos {
                DefaultPlusAliasCmd::Run {
                    interactive,
                    verbose,
                    foo_flag,
                    item,
                } => {
                    interactive
                        && !verbose
                        && !foo_flag
                        && matches!(&item, Some(name) if name == "note")
                }
                DefaultPlusAliasCmd::Insert => false,
            })
        );
        Ok(())
    });
}

// ── `alias` over a builtin name, an explicit `long` beside `alias`, and display-width rows ──
/// Fields whose `alias` takes over the builtin long names: `--help` and `--version` set these
/// flags instead of stopping the parse, so `cli.help` lists only the short names left over.
#[derive(Clone, Debug)]
pub struct ShadowAliasCmd {
    pub guide: bool,
    pub build: bool,
    pub target: Str,
}

#[test]
fn an_alias_shadowing_help_and_version_parses_as_its_field_while_h_and_v_still_stop() {
    rt::testing::check(|| {
        let parsed: ShadowAliasCmd = parse_versioned::<ShadowAliasCmd>(
            "sh",
            "sh 3.0",
            &vec![Str::lit("--help"), Str::lit("--version"), Str::lit("x")],
        )?;
        assert!(parsed.guide && parsed.build && parsed.target == "x");
        let short_help: Usage = match 'try_127: {
            let _ = match parse_versioned::<ShadowAliasCmd>("sh", "sh 3.0", &vec![Str::lit("-h")]) {
                Ok(v) => v,
                Err(e) => break 'try_127 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have succeeded")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(short_help.code == 0 && matches!(short_help.kind, UsageKind::Help(..)));
        let short_version: Usage = match 'try_128: {
            let _ = match parse_versioned::<ShadowAliasCmd>("sh", "sh 3.0", &vec![Str::lit("-V")]) {
                Ok(v) => v,
                Err(e) => break 'try_128 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have succeeded")))
        } {
            Ok(v) => v,
            Err(u) => u,
        };
        assert!(
            matches!(short_version.kind, UsageKind::Version) && short_version.message == "sh 3.0\n"
        );
        Ok(())
    });
}

#[test]
fn help_lists_one_row_per_shadowed_builtin_naming_only_the_unshadowed_short_flag() {
    rt::testing::check(|| {
        let h: Str = help(
            &with_version(describe::<ShadowAliasCmd>("sh"), "sh 3.0"),
            ROOT_CMD,
            HelpLevel::Long,
        );
        assert_eq!(
            &*h,
            "Fields whose `alias` takes over the builtin long names: `--help` and `--version` set these\n\nUsage: sh [OPTIONS] <TARGET>\n\nArguments:\n  <TARGET>\n\nOptions:\n      --guide, --help     Show the guide\n      --build, --version  Show the build\n  -h                      Print help\n  -V                      Print version\n"
        );
        assert!(
            rt::text::split(&h, "Print help").len() == 2
                && rt::text::split(&h, "Print version").len() == 2
        );
        Ok(())
    });
}

/// An explicit `long` beside an `alias`: both names reach the one option, and the primary name
/// alone appears in usage and errors.
#[derive(Clone, Debug)]
pub struct LongAliasCmd {
    pub value: Option<Str>,
}

#[test]
fn an_explicit_long_and_an_alias_are_one_option_in_parsing_usage_help_and_errors() {
    rt::testing::check(|| {
        let custom: LongAliasCmd =
            parse_versioned::<LongAliasCmd>("la", "", &vec![Str::lit("--custom"), Str::lit("a")])?;
        let alt: LongAliasCmd =
            parse_versioned::<LongAliasCmd>("la", "", &vec![Str::lit("--alt=b")])?;
        assert!(matches!(&custom.value, Some(value) if value == "a"));
        assert!(matches!(&alt.value, Some(value) if value == "b"));
        let s: Spec = describe::<LongAliasCmd>("la");
        assert_eq!(&*usage(&s, ROOT_CMD), "Usage: la [OPTIONS]");
        assert_eq!(
            &*help(&s, ROOT_CMD, HelpLevel::Long),
            "An explicit `long` beside an `alias`: both names reach the one option, and the primary name\n\nUsage: la [OPTIONS]\n\nOptions:\n      --custom, --alt <VALUE>  A custom value\n  -h, --help                   Print help\n"
        );
        let twice: Str = match 'try_129: {
            let _ = match parse_versioned::<LongAliasCmd>(
                "la",
                "",
                &vec![
                    Str::lit("--custom"),
                    Str::lit("a"),
                    Str::lit("--alt"),
                    Str::lit("b"),
                ],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_129 Err(e),
            };
            Ok(Str::lit("accepted"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*twice,
            "the argument '--custom <VALUE>' cannot be used multiple times"
        );
        let kebab: Str = match 'try_130: {
            let _ = match parse_versioned::<LongAliasCmd>(
                "la",
                "",
                &vec![Str::lit("--value"), Str::lit("a")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_130 Err(e),
            };
            Ok(Str::lit("accepted"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*kebab, "unexpected argument '--value' found");
        Ok(())
    });
}

#[test]
fn help_aligns_columns_by_display_width_not_bytes_for_non_ascii_aliases_and_commands() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("u"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("wide"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("\u{5bbd}\u{5ea6}")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Wide"),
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
                    short: Str::new(),
                    long: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Page"),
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
            "Usage: u [OPTIONS]\n\nOptions:\n      --wide, --\u{5bbd}\u{5ea6}  Wide\n      --page          Page\n  -h, --help          Print help\n"
        );
        let mut t = root(Str::lit("u"), Str::new());
        let one: CmdId = sub_aliased(
            &mut t,
            ROOT_CMD,
            Str::lit("one"),
            vec![Str::lit("\u{4e00}")],
            Str::lit("First"),
        );
        let _ = sub(&mut t, ROOT_CMD, Str::lit("second"), Str::lit("Second"));
        assert!(t.find_child(ROOT_CMD, "one") == Some(one));
        assert_eq!(
            &*help(&t, ROOT_CMD, HelpLevel::Long),
            "Usage: u <COMMAND>\n\nCommands:\n  one, \u{4e00}  First\n  second   Second\n\nOptions:\n  -h, --help  Print help\n"
        );
        Ok(())
    });
}

#[test]
fn a_subcommand_alias_with_help_shows_the_primary_usage_and_the_command_s_own_options() {
    rt::testing::check(|| {
        let info_help: Usage = match 'try_131: {
            let _ = match parse_versioned::<Remote>(
                "remote",
                "",
                &vec![Str::lit("info"), Str::lit("--help")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_131 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have succeeded")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(info_help.code == 0 && matches!(info_help.kind, UsageKind::Help(..)));
        assert_eq!(
            &*info_help.message,
            "Show one\n\nUsage: remote get [OPTIONS] <KEY>\n\nArguments:\n  <KEY>  The key\n\nOptions:\n  -l, --line, --line-number <LINE>  Line N\n  -h, --help                        Print help\n"
        );
        let dash: Usage = match 'try_132: {
            let _ = match parse_versioned::<Remote>(
                "remote",
                "",
                &vec![Str::lit("show"), Str::lit("-h")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_132 Err(e),
            };
            Ok(refuse(Str::lit("the parse should have succeeded")))
        } {
            Ok(v) => v,
            Err(u) => u,
        };
        assert_eq!(&*dash.message, &*info_help.message);
        Ok(())
    });
}

/// A fn-target command with an `alias` on a parameter: `entry` runs the same `spec_fields` a
/// struct does, so the alias reaches its spec (the load is the test, as [[tally_cmd]] notes).
pub fn aliased_fn_cmd(count: u8) -> u8 {
    count
}

#[test]
fn cli_show_tailors_its_help_hint_when_help_or_both_h_and_help_are_shadowed() {
    rt::testing::check(|| {
        let only_long: Str = match 'try_133: {
            let _ = match parse_versioned::<ShadowAliasCmd>("sh", "", &vec![Str::lit("--nope")]) {
                Ok(v) => v,
                Err(e) => break 'try_133 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(u) => show(u),
        };
        assert_eq!(
            &*only_long,
            "error: unexpected argument '--nope' found\n\n  tip: to pass '--nope' as a value, use '-- --nope'\n\nUsage: sh [OPTIONS] <TARGET>\n\nFor more information, try '-h'.\n"
        );
        let both: Str = match 'try_134: {
            let _ = match parse_versioned::<ShadowHelpBoth>("shb", "", &vec![Str::lit("--nope")]) {
                Ok(v) => v,
                Err(e) => break 'try_134 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(u) => show(u),
        };
        assert_eq!(
            &*both,
            "error: unexpected argument '--nope' found\n\nUsage: shb [OPTIONS]\n"
        );
        Ok(())
    });
}

#[derive(Clone, Debug)]
pub struct ShadowExactHelpCmd {
    pub guide: bool,
    pub build: bool,
}

#[derive(Clone, Debug)]
pub struct ShadowExactHelpBothCmd {
    pub guide: bool,
    pub build: bool,
}

#[derive(Clone, Debug)]
pub struct ShadowExactHelpSplitCmd {
    pub guide: bool,
    pub human: bool,
}

#[test]
fn exact_token_aliases_suppress_shadowed_builtin_help_version_rows_and_error_hints() {
    rt::testing::check(|| {
        // Long-only exact aliases `--help` and `--version` leave `-h` and `-V` builtins and hint `-h`.
        let parsed: ShadowExactHelpCmd = parse_versioned::<ShadowExactHelpCmd>(
            "ex",
            "ex 1.0",
            &vec![Str::lit("--help"), Str::lit("--version")],
        )?;
        assert!(parsed.guide && parsed.build);
        let h_long: Str = help(
            &with_version(describe::<ShadowExactHelpCmd>("ex"), "ex 1.0"),
            ROOT_CMD,
            HelpLevel::Long,
        );
        assert_eq!(
            &*h_long,
            "Usage: ex [OPTIONS]\n\nOptions:\n      --guide, --help     Show the guide\n      --build, --version  Show the build\n  -h                      Print help\n  -V                      Print version\n"
        );
        let err_long: Str = match 'try_135: {
            let _ = match parse_versioned::<ShadowExactHelpCmd>("ex", "", &vec![Str::lit("--nope")])
            {
                Ok(v) => v,
                Err(e) => break 'try_135 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(u) => show(u),
        };
        assert_eq!(
            &*err_long,
            "error: unexpected argument '--nope' found\n\nUsage: ex [OPTIONS]\n\nFor more information, try '-h'.\n"
        );
        // Both `--help` and `-h` (and `--version` and `-V`) claimed as exact aliases on one field.
        assert!(
            parse_versioned::<ShadowExactHelpBothCmd>("shb", "", &vec![Str::lit("--help")])?.guide
        );
        assert!(parse_versioned::<ShadowExactHelpBothCmd>("shb", "", &vec![Str::lit("-h")])?.guide);
        assert!(
            parse_versioned::<ShadowExactHelpBothCmd>(
                "shb",
                "shb 1.0",
                &vec![Str::lit("--version")]
            )?
            .build
        );
        assert!(
            parse_versioned::<ShadowExactHelpBothCmd>("shb", "shb 1.0", &vec![Str::lit("-V")])?
                .build
        );
        let h_both: Str = help(
            &with_version(describe::<ShadowExactHelpBothCmd>("shb"), "shb 1.0"),
            ROOT_CMD,
            HelpLevel::Long,
        );
        assert!(!h_both.contains("Print help") && !h_both.contains("Print version"));
        let err_both: Str = match 'try_136: {
            let _ = match parse_versioned::<ShadowExactHelpBothCmd>(
                "shb",
                "",
                &vec![Str::lit("--nope")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_136 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(u) => show(u),
        };
        assert_eq!(
            &*err_both,
            "error: unexpected argument '--nope' found\n\nUsage: shb [OPTIONS]\n"
        );
        // `--help` and `-h` claimed on separate fields and passed together.
        let split: ShadowExactHelpSplitCmd = parse_versioned::<ShadowExactHelpSplitCmd>(
            "shs",
            "",
            &vec![Str::lit("--help"), Str::lit("-h")],
        )?;
        assert!(split.guide && split.human);
        let h_split: Str = help(
            &describe::<ShadowExactHelpSplitCmd>("shs"),
            ROOT_CMD,
            HelpLevel::Long,
        );
        assert!(!h_split.contains("Print help"));
        let err_split: Str = match 'try_137: {
            let _ = match parse_versioned::<ShadowExactHelpSplitCmd>(
                "shs",
                "",
                &vec![Str::lit("--nope")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_137 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(u) => show(u),
        };
        assert_eq!(
            &*err_split,
            "error: unexpected argument '--nope' found\n\nUsage: shs [OPTIONS]\n"
        );
        // Short-only exact aliases `-h` and `-V` leave `    --help` and `    --version` and hint `--help`.
        let mut sh_only = root(Str::lit("so"), Str::new());
        let _ = arg(
            &mut sh_only,
            ROOT_CMD,
            Str::lit("human"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("-h")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Human."),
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
            &mut sh_only,
            ROOT_CMD,
            Str::lit("ver"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("-V")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Ver."),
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
        let sh_spec: Spec = with_version(sh_only, "so 1.0");
        let h_short: Str = help(&sh_spec, ROOT_CMD, HelpLevel::Long);
        assert!(
            !h_short.contains("-h, --help") && h_short.contains("      --help       Print help\n")
        );
        assert!(
            !h_short.contains("-V, --version")
                && h_short.contains("      --version    Print version\n")
        );
        let err_short: Str = match 'try_138: {
            let _ = match matches(sh_spec, &vec![Str::lit("--nope")]) {
                Ok(v) => v,
                Err(e) => break 'try_138 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(u) => show(u),
        };
        assert_eq!(
            &*err_short,
            "error: unexpected argument '--nope' found\n\nUsage: so [OPTIONS]\n\nFor more information, try '--help'.\n"
        );
        // Parent `--help` + child `-h`, and root `-h` + chained default `--help`.
        let mut pc = root(Str::lit("p"), Str::new());
        let _ = arg(
            &mut pc,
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
        let run: CmdId = sub(&mut pc, ROOT_CMD, Str::lit("run"), Str::lit("Run."));
        let _ = arg(
            &mut pc,
            run,
            Str::lit("human"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    aliases: vec![Str::lit("-h")],
                    short: Str::new(),
                    long: Str::new(),
                    negatable: false,
                    default: None,
                },
                help: Str::lit("Human."),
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
        assert!(!help(&pc, run, HelpLevel::Long).contains("Print help"));
        let err_pc: Str = match 'try_139: {
            let _ = match matches(pc, &vec![Str::lit("run"), Str::lit("--nope")]) {
                Ok(v) => v,
                Err(e) => break 'try_139 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(u) => show(u),
        };
        assert_eq!(
            &*err_pc,
            "error: unexpected argument '--nope' found\n\nUsage: p run [OPTIONS]\n"
        );
        let mut ch = root(Str::lit("c"), Str::new());
        let mid: CmdId = default_sub(&mut ch, ROOT_CMD, Str::lit("Mid."));
        let leaf: CmdId = default_sub(&mut ch, mid, Str::lit("Leaf."));
        let _ = arg(
            &mut ch,
            leaf,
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
        let h_ch: Str = help(&ch, ROOT_CMD, HelpLevel::Long);
        assert!(h_ch.contains("      --guide, --help  Guide.\n"));
        assert!(
            !h_ch.contains("-h, --help") && h_ch.contains("  -h                   Print help\n")
        );
        let err_ch: Str = match 'try_140: {
            let _ = match matches(ch, &vec![Str::lit("--nope")]) {
                Ok(v) => v,
                Err(e) => break 'try_140 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(u) => show(u),
        };
        assert_eq!(
            &*err_ch,
            "error: unexpected argument '--nope' found\n\nUsage: c [OPTIONS]\n\nFor more information, try '-h'.\n"
        );
        Ok(())
    });
}

// ── std.cli v2 Phase 1: acronym names, Option<bool> presence, RawOperand positionals ──
/// Acronym-aware kebab names: `enableHTTP` is `--enable-http`, never `--enable-h-t-t-p`.
#[derive(Clone, Copy, Debug)]
pub struct Acronyms {
    pub enableHTTP: bool,
}

#[test]
fn derived_long_names_are_acronym_aware() {
    rt::testing::check(|| {
        assert!(parse::<Acronyms>(&vec![Str::lit("--enable-http")])?.enableHTTP);
        let old = match 'try_142: {
            let _ = match parse::<Acronyms>(&vec![Str::lit("--enableHTTP")]) {
                Ok(v) => v,
                Err(e) => break 'try_142 Err(e),
            };
            Ok(Str::lit("accepted"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*old, "unexpected argument '--enableHTTP' found");
        Ok(())
    });
}

/// A tri-state presence flag: `.None` omitted, `.Some(true)` given (`explicit_*` booleans retired).
#[derive(Clone, Copy, Debug)]
pub struct Presence {
    pub heading: Option<bool>,
}

#[test]
fn a_derived_option_bool_field_tells_omitted_from_given() {
    rt::testing::check(|| {
        assert!(matches!(parse::<Presence>(&Vec::new())?.heading, None));
        assert!(parse::<Presence>(&vec![Str::lit("--heading")])?.heading == Some(true));
        Ok(())
    });
}

/// Lossless positional operands through the generic `Value` impls.
#[derive(Clone, Debug)]
pub struct RawFiles {
    pub files: Vec<RawOperand>,
}

#[test]
fn a_derived_vec_cli_rawoperand_positional_keeps_stdin_apart_from_a_file_named() {
    rt::testing::check(|| {
        let given = parse::<RawFiles>(&vec![Str::lit("a.txt"), Str::lit("-")])?;
        assert_eq!(given.files.len() as u64, 2);
        assert!(!given.files[0].is_stdin() && given.files[1].is_stdin());
        let literal = parse::<RawFiles>(&vec![Str::lit("--"), Str::lit("-")])?;
        assert!(literal.files[0].path.eq_bytes(b"-"));
        // The generic Value impl cannot see argv provenance; cli.internal.raw_operands (what the Phase 2
        // RawOperand derive shape calls) keeps `--` apart.
        let m = matches(
            describe::<RawFiles>("raw"),
            &vec![Str::lit("--"), Str::lit("-")],
        )?;
        let ops = raw_operands(&m, ROOT_CMD, "files");
        assert!(ops.len() == 1 && ops[0].after_double_dash && !ops[0].is_stdin());
        Ok(())
    });
}

// ── std.cli v2 Phase 1 review fixes: expansion order & budget, prescan edges, active state ──
/// A flag whose `expand` includes a cluster-mate that takes a value: `-pa val` must give `-a`
/// its `val` first.
pub(crate) fn cluster_spec() -> Spec {
    let mut s = root(Str::lit("sh"), Str::new());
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
                expand: vec![Str::lit("--color=always"), Str::lit("-n")],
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
        Str::lit("all"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                short: Str::lit("a"),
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
        &mut s,
        ROOT_CMD,
        Str::lit("color"),
        Kind::Maybe,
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
        Str::lit("number"),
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
    s
}

#[test]
fn pa_val_gives_a_its_value_before_p_s_expansion_runs() {
    rt::testing::check(|| {
        let m = matches(cluster_spec(), &vec![Str::lit("-pa"), Str::lit("val")])?;
        assert!(texts(&m, ROOT_CMD, "all") == vec![Str::lit("val")]);
        assert!(texts(&m, ROOT_CMD, "color") == vec![Str::lit("always")]);
        assert_eq!(count_hits(&m, ROOT_CMD, "number"), 1);
        assert_eq!(count_hits(&m, ROOT_CMD, "pretty"), 1);
        Ok(())
    });
}

/// A flag that expands to itself.
pub(crate) fn self_expand() -> Spec {
    let mut s = root(Str::lit("loop"), Str::new());
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("pre"),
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
                expand: vec![Str::lit("-p")],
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
    s
}

#[test]
fn a_self_expanding_argument_stops_on_its_expansion_budget() {
    rt::testing::check(|| {
        let msg = match 'try_144: {
            let _ = match matches(self_expand(), &vec![Str::lit("-p")]) {
                Ok(v) => v,
                Err(e) => break 'try_144 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert!(msg.contains("budget") && msg.contains("expand"));
        Ok(())
    });
}

/// Two flags that expand to each other.
pub(crate) fn mutual_expand() -> Spec {
    let mut s = root(Str::lit("loop"), Str::new());
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("ping"),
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
                expand: vec![Str::lit("-q")],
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
        Str::lit("pong"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                short: Str::lit("q"),
                long: Str::new(),
                aliases: Vec::new(),
                negatable: false,
                default: None,
            },
            opts: ArgOptions {
                expand: vec![Str::lit("-p")],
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
    s
}

#[test]
fn mutually_expanding_arguments_stop_on_the_same_budget() {
    rt::testing::check(|| {
        let msg = match 'try_146: {
            let _ = match matches(mutual_expand(), &vec![Str::lit("-p")]) {
                Ok(v) => v,
                Err(e) => break 'try_146 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert!(msg.contains("budget"));
        Ok(())
    });
}

/// A configuration scan: `-C/--config` is a prescan flag negatable by `-N`, `-e/--exclude`
/// takes a value, `--verify` uses `default_missing`, `--pair/-p` is 2-arity, and `program`
/// is a `trailing_var_arg` positional.
pub(crate) fn scan_spec() -> Spec {
    let mut s = root(Str::lit("tool"), Str::new());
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
        Str::lit("pair"),
        Kind::Maybe,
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
    s
}

#[test]
fn prescan_reads_n_as_a_negate_spelling_and_e_s_value_as_its_word() {
    rt::testing::check(|| {
        let hits = prescan(&scan_spec(), &[Str::lit("-Ne"), Str::lit("--no-config")]);
        assert_eq!(hits.len() as u64, 2);
        assert!(hits[0].text == Some(Str::lit("false")));
        assert!(matches!(&hits[1].text, Some(t) if t == "--no-config"));
        Ok(())
    });
}

#[test]
fn prescan_never_spends_a_default_missing_flag_on_the_next_word() {
    rt::testing::check(|| {
        let hits = prescan(
            &scan_spec(),
            &[Str::lit("--verify"), Str::lit("--no-config")],
        );
        assert_eq!(hits.len() as u64, 2);
        assert!(matches!(&hits[0].text, Some(t) if t == "auto"));
        Ok(())
    });
}

#[test]
fn prescan_steps_over_a_multi_arity_value_inline_or_not() {
    rt::testing::check(|| {
        // --pair=a --no-config: one value inline, one word after it, so --no-config is pair's.
        assert_eq!(
            prescan(
                &scan_spec(),
                &[Str::lit("--pair=a"), Str::lit("--no-config")]
            )
            .len() as u64,
            0
        );
        // -pa --no-config: the same through a short cluster.
        assert_eq!(
            prescan(&scan_spec(), &[Str::lit("-pa"), Str::lit("--no-config")]).len() as u64,
            0
        );
        // No inline value: both words are --pair's.
        assert_eq!(
            prescan(
                &scan_spec(),
                &[Str::lit("--pair"), Str::lit("a"), Str::lit("--no-config")]
            )
            .len() as u64,
            0
        );
        Ok(())
    });
}

#[test]
fn next_value_words_bytes_derives_each_option_s_arity_from_the_spec() {
    rt::testing::check(|| {
        assert_eq!(next_value_words_bytes(&scan_spec(), b"--exclude"), 1);
        assert_eq!(next_value_words_bytes(&scan_spec(), b"-e"), 1);
        assert_eq!(next_value_words_bytes(&scan_spec(), b"-ex"), 0);
        assert_eq!(next_value_words_bytes(&scan_spec(), b"--exclude=x"), 0);
        assert_eq!(next_value_words_bytes(&scan_spec(), b"--pair"), 2);
        assert_eq!(next_value_words_bytes(&scan_spec(), b"-p"), 2);
        assert_eq!(next_value_words_bytes(&scan_spec(), b"--pair=a"), 1);
        assert_eq!(next_value_words_bytes(&scan_spec(), b"-pa"), 1);
        assert_eq!(next_value_words_bytes(&scan_spec(), b"--verify"), 0);
        assert_eq!(next_value_words_bytes(&scan_spec(), b"-C"), 0);
        assert_eq!(next_value_words_bytes(&scan_spec(), b"-Ce"), 1);
        assert_eq!(next_value_words_bytes(&scan_spec(), b"--config"), 0);
        assert_eq!(next_value_words_bytes(&scan_spec(), b"--no-exclude"), 0);
        assert_eq!(next_value_words_bytes(&scan_spec(), b"--bogus"), 0);
        assert_eq!(next_value_words_bytes(&scan_spec(), b"--"), 0);
        assert_eq!(next_value_words_bytes(&scan_spec(), b"-"), 0);
        assert_eq!(next_value_words_bytes(&scan_spec(), b"file.txt"), 0);
        Ok(())
    });
}

#[test]
fn trailing_var_arg_stops_the_prescan_at_the_first_operand() {
    rt::testing::check(|| {
        assert_eq!(
            prescan(
                &scan_spec(),
                &[Str::lit("file.txt"), Str::lit("--no-config")]
            )
            .len() as u64,
            0
        );
        // A flag before the operand is still prescanned.
        assert_eq!(
            prescan(
                &scan_spec(),
                &[
                    Str::lit("-C"),
                    Str::lit("file.txt"),
                    Str::lit("--no-config")
                ]
            )
            .len() as u64,
            1
        );
        Ok(())
    });
}

#[test]
fn a_negated_value_option_prescans_as_a_reset_not_as_a_false_value() {
    rt::testing::check(|| {
        let hits = prescan(&scan_spec(), &[Str::lit("--no-exclude")]);
        assert_eq!(hits.len() as u64, 1);
        assert!(matches!(hits[0].text, None));
        Ok(())
    });
}

/// Two short flags, one of them outside ASCII, so a cluster is cut at character boundaries.
pub(crate) fn unicode_cluster_spec() -> Spec {
    let mut s = root(Str::lit("sh"), Str::new());
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("eacute"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                short: Str::lit("é"),
                long: Str::new(),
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
        Str::lit("plain"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                short: Str::lit("x"),
                long: Str::new(),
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
    s
}

#[test]
fn one_classifier_reads_a_long_token_s_name_and_inline_value_for_both_readers() {
    rt::testing::check(|| {
        // The split is at the first `=`, so the value keeps every later `=` (and any dashes).
        let scanned = prescan(&scan_spec(), &[Str::lit("--exclude=--config=a=b")]);
        assert_eq!(scanned.len() as u64, 1);
        assert!(matches!(&scanned[0].text, Some(t) if t == "--config=a=b"));
        let m = matches(scan_spec(), &vec![Str::lit("--exclude=--config=a=b")])?;
        assert!(texts(&m, ROOT_CMD, "exclude") == vec![Str::lit("--config=a=b")]);
        Ok(())
    });
}

#[test]
fn one_classifier_cuts_a_short_cluster_at_character_boundaries_for_both_readers() {
    rt::testing::check(|| {
        // `-éx` is two units: a byte cut would read a broken first unit and lose `-x`.
        let scanned = prescan(&unicode_cluster_spec(), &[Str::lit("-éx")]);
        assert_eq!(scanned.len() as u64, 2);
        assert!(unicode_cluster_spec().find_arg(ROOT_CMD, "eacute") == Some(scanned[0].arg));
        assert!(unicode_cluster_spec().find_arg(ROOT_CMD, "plain") == Some(scanned[1].arg));
        let m = matches(unicode_cluster_spec(), &vec![Str::lit("-éx")])?;
        assert_eq!(count_hits(&m, ROOT_CMD, "eacute"), 1);
        assert_eq!(count_hits(&m, ROOT_CMD, "plain"), 1);
        Ok(())
    });
}

#[test]
fn one_classifier_reads_and_a_lone_the_same_way_in_both_readers() {
    rt::testing::check(|| {
        // `--` ends options for the matcher and ends the pre-scan.
        assert_eq!(
            prescan(&scan_spec(), &[Str::lit("--"), Str::lit("--no-config")]).len() as u64,
            0
        );
        assert!(
            texts(
                &matches(scan_spec(), &vec![Str::lit("--"), Str::lit("--no-config")])?,
                ROOT_CMD,
                "program"
            ) == vec![Str::lit("--no-config")]
        );
        // `-` is a word, not a short cluster: an operand to both readers, never a flag.
        assert_eq!(prescan(&scan_spec(), &[Str::lit("-")]).len() as u64, 0);
        assert!(
            texts(
                &matches(scan_spec(), &vec![Str::lit("-")])?,
                ROOT_CMD,
                "program"
            ) == vec![Str::lit("-")]
        );
        Ok(())
    });
}

// ── one argv classifier: prescan and the matcher read every token the same way ──
#[test]
fn a_prescan_flag_inside_a_short_cluster_records_no_value_as_the_matcher_reads_it() {
    rt::testing::check(|| {
        // `-Ce x`: `-C` is a flag, so `e` is the next unit, not `-C`'s text; `x` is `-e`'s word.
        let hits = prescan(&scan_spec(), &[Str::lit("-Ce"), Str::lit("x")]);
        assert_eq!(hits.len() as u64, 2);
        assert!(
            scan_spec().find_arg(ROOT_CMD, "config") == Some(hits[0].arg)
                && matches!(hits[0].text, None)
        );
        assert!(matches!(&hits[1].text, Some(t) if t == "x"));
        let m = matches(scan_spec(), &vec![Str::lit("-Ce"), Str::lit("x")])?;
        assert_eq!(count_hits(&m, ROOT_CMD, "config"), 1);
        assert!(texts(&m, ROOT_CMD, "exclude") == vec![Str::lit("x")]);
        Ok(())
    });
}

#[test]
fn both_readers_give_a_short_cluster_s_attached_value_to_its_value_option() {
    rt::testing::check(|| {
        let hits = prescan(&scan_spec(), &[Str::lit("-eval")]);
        assert!(hits.len() == 1 && matches!(&hits[0].text, Some(t) if t == "val"));
        assert!(
            texts(
                &matches(scan_spec(), &vec![Str::lit("-eval")])?,
                ROOT_CMD,
                "exclude"
            ) == vec![Str::lit("val")]
        );
        // `-Cpa b`: `-p` carries `a` inline and spends one more word.
        let m = matches(scan_spec(), &vec![Str::lit("-Cpa"), Str::lit("b")])?;
        assert!(groups(&m, ROOT_CMD, "pair") == vec![vec![Str::lit("a"), Str::lit("b")]]);
        assert_eq!(next_value_words_bytes(&scan_spec(), b"-Cpa"), 1);
        // The prescan steps the same cluster and still sees the trailing --no-config.
        let clustered: Vec<Hit> = prescan(
            &scan_spec(),
            &[Str::lit("-Cpa"), Str::lit("b"), Str::lit("--no-config")],
        );
        assert_eq!(clustered.len() as u64, 2);
        assert!(
            scan_spec().find_arg(ROOT_CMD, "config") == Some(clustered[0].arg)
                && matches!(clustered[0].text, None)
        );
        assert!(
            scan_spec().find_arg(ROOT_CMD, "config") == Some(clustered[1].arg)
                && matches!(&clustered[1].text, Some(t) if t == "false")
        );
        Ok(())
    });
}

#[test]
fn both_readers_read_no_flag_and_a_negate_spelling_as_the_off_state() {
    rt::testing::check(|| {
        let hits = prescan(&scan_spec(), &[Str::lit("--no-config"), Str::lit("-N")]);
        assert_eq!(hits.len() as u64, 2);
        assert!(matches!(&hits[0].text, Some(a) if a == "false"));
        assert!(matches!(&hits[1].text, Some(b) if b == "false"));
        assert!(
            texts(
                &matches(scan_spec(), &vec![Str::lit("--no-config")])?,
                ROOT_CMD,
                "config"
            ) == vec![Str::lit("false")]
        );
        assert!(
            texts(
                &matches(scan_spec(), &vec![Str::lit("-N")])?,
                ROOT_CMD,
                "config"
            ) == vec![Str::lit("false")]
        );
        Ok(())
    });
}

#[test]
fn the_built_in_h_keeps_reading_its_cluster_in_both_readers() {
    rt::testing::check(|| {
        // `-hC`: `-h` asks for help and `-C` is still a hit, never an unknown unit ending the scan.
        let hits = prescan(&scan_spec(), &[Str::lit("-hC")]);
        assert!(hits.len() == 1 && scan_spec().find_arg(ROOT_CMD, "config") == Some(hits[0].arg));
        Ok(())
    });
}

#[test]
fn completions_spends_its_shell_word_in_the_pre_scan_as_in_the_matcher() {
    rt::testing::check(|| {
        // `bash` is the shell, not the trailing operand that would stop the scan.
        let hits = prescan(
            &scan_spec(),
            &[
                Str::lit("--completions"),
                Str::lit("bash"),
                Str::lit("--no-config"),
            ],
        );
        assert!(hits.len() == 1 && matches!(&hits[0].text, Some(t) if t == "false"));
        assert_eq!(next_value_words_bytes(&scan_spec(), b"--completions"), 1);
        Ok(())
    });
}

/// A `trailing_var_arg` positional that takes hyphen values, beside a prescan flag and a
/// `--proxy` flag expanding to the value option `--exclude`.
pub(crate) fn hyphen_scan_spec() -> Spec {
    let mut s = root(Str::lit("run"), Str::new());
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
        Str::lit("proxy"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                long: Str::lit("proxy"),
                short: Str::new(),
                aliases: Vec::new(),
                negatable: false,
                default: None,
            },
            opts: ArgOptions {
                expand: vec![Str::lit("--exclude")],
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
        Str::lit("exclude"),
        Kind::Maybe,
        Attrs {
            role: ArgRole::Option {
                long: Str::lit("exclude"),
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
        Str::lit("program"),
        Kind::Many,
        Attrs {
            role: ArgRole::Positional {
                value_name: Str::new(),
                default: None,
            },
            opts: ArgOptions {
                trailing_var_arg: true,
                allow_hyphen_values: true,
                default_missing: Str::new(),
                delimiter: Str::new(),
                negate: Vec::new(),
                expand: Vec::new(),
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
    s
}

#[test]
fn a_hyphen_operand_fills_a_trailing_var_arg_positional_and_stops_both_readers() {
    rt::testing::check(|| {
        // `-x` names no option, so it is the program's first word and every later word is its.
        assert_eq!(
            prescan(
                &hyphen_scan_spec(),
                &[Str::lit("-x"), Str::lit("--no-config")]
            )
            .len() as u64,
            0
        );
        assert!(
            texts(
                &matches(
                    hyphen_scan_spec(),
                    &vec![Str::lit("-x"), Str::lit("--no-config")]
                )?,
                ROOT_CMD,
                "program"
            ) == vec![Str::lit("-x"), Str::lit("--no-config")]
        );
        // A declared flag before it is still a flag to both.
        assert_eq!(
            prescan(
                &hyphen_scan_spec(),
                &[Str::lit("-C"), Str::lit("-x"), Str::lit("--no-config")]
            )
            .len() as u64,
            1
        );
        let m = matches(
            hyphen_scan_spec(),
            &vec![Str::lit("-C"), Str::lit("-x"), Str::lit("--no-config")],
        )?;
        assert_eq!(count_hits(&m, ROOT_CMD, "config"), 1);
        assert!(texts(&m, ROOT_CMD, "program") == vec![Str::lit("-x"), Str::lit("--no-config")]);
        Ok(())
    });
}

#[test]
fn ends_options_for_the_matcher_and_the_pre_scan_alike() {
    rt::testing::check(|| {
        assert_eq!(
            prescan(
                &hyphen_scan_spec(),
                &[Str::lit("-C"), Str::lit("--"), Str::lit("--no-config")]
            )
            .len() as u64,
            1
        );
        let m = matches(
            hyphen_scan_spec(),
            &vec![Str::lit("-C"), Str::lit("--"), Str::lit("--no-config")],
        )?;
        assert!(texts(&m, ROOT_CMD, "program") == vec![Str::lit("--no-config")]);
        Ok(())
    });
}

#[test]
fn a_flag_s_expansion_takes_its_value_before_a_hyphen_operand_in_both_readers() {
    rt::testing::check(|| {
        // `--proxy` expands to `--exclude`, whose value is `-7`, so `--no-config` is still an option.
        let hits = prescan(
            &hyphen_scan_spec(),
            &[Str::lit("--proxy"), Str::lit("-7"), Str::lit("--no-config")],
        );
        assert!(hits.len() == 1 && matches!(&hits[0].text, Some(t) if t == "false"));
        let m = matches(
            hyphen_scan_spec(),
            &vec![Str::lit("--proxy"), Str::lit("-7"), Str::lit("--no-config")],
        )?;
        assert!(texts(&m, ROOT_CMD, "exclude") == vec![Str::lit("-7")]);
        assert!(texts(&m, ROOT_CMD, "config") == vec![Str::lit("false")]);
        assert_eq!(texts(&m, ROOT_CMD, "program").len() as u64, 0);
        Ok(())
    });
}

/// A short flag expanding to `--no-config` beside a value option it can share a cluster with.
pub(crate) fn deferred_scan_spec() -> Spec {
    let mut s = root(Str::lit("defer"), Str::new());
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
        Str::lit("all"),
        Kind::Maybe,
        Attrs {
            role: ArgRole::Option {
                short: Str::lit("a"),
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
    s
}

#[test]
fn a_short_cluster_s_expansion_waits_for_the_value_a_later_unit_owes_in_both_readers() {
    rt::testing::check(|| {
        // `-qa val`: `-a` takes `val` first; only then does `-q`'s `--no-config` run.
        let hits = prescan(&deferred_scan_spec(), &[Str::lit("-qa"), Str::lit("val")]);
        assert!(hits.len() == 1 && matches!(&hits[0].text, Some(t) if t == "false"));
        let m = matches(
            deferred_scan_spec(),
            &vec![Str::lit("-qa"), Str::lit("val")],
        )?;
        assert!(texts(&m, ROOT_CMD, "all") == vec![Str::lit("val")]);
        assert!(texts(&m, ROOT_CMD, "config") == vec![Str::lit("false")]);
        Ok(())
    });
}

/// A long flag that expands to itself, beside a prescan flag after it.
pub(crate) fn long_cycle_spec() -> Spec {
    let mut s = root(Str::lit("loop"), Str::new());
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
        Str::lit("again"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                long: Str::lit("again"),
                short: Str::new(),
                aliases: Vec::new(),
                negatable: false,
                default: None,
            },
            opts: ArgOptions {
                expand: vec![Str::lit("--again")],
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
    s
}

#[test]
fn an_expand_cycle_stops_the_pre_scan_on_the_budget_the_matcher_refuses() {
    rt::testing::check(|| {
        assert_eq!(
            prescan(
                &long_cycle_spec(),
                &[Str::lit("--again"), Str::lit("--no-config")]
            )
            .len() as u64,
            0
        );
        let msg = match 'try_148: {
            let _ = match matches(
                long_cycle_spec(),
                &vec![Str::lit("--again"), Str::lit("--no-config")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_148 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert!(msg.contains("budget"));
        // Cycles through a short cluster's held expansions end on it too.
        assert_eq!(prescan(&self_expand(), &[Str::lit("-p")]).len() as u64, 0);
        assert_eq!(prescan(&mutual_expand(), &[Str::lit("-p")]).len() as u64, 0);
        Ok(())
    });
}

#[test]
fn next_value_words_bytes_steps_over_v_only_on_a_versioned_spec() {
    rt::testing::check(|| {
        assert_eq!(next_value_words_bytes(&scan_spec(), b"-Ve"), 0);
        assert_eq!(
            next_value_words_bytes(&with_version(scan_spec(), "1.0"), b"-Ve"),
            1
        );
        Ok(())
    });
}

/// A two-value option with a `default_missing` fallback, beside a prescan flag.
pub(crate) fn span_spec() -> Spec {
    let mut s = root(Str::lit("span"), Str::new());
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
        Str::lit("span"),
        Kind::Maybe,
        Attrs {
            role: ArgRole::Option {
                long: Str::lit("span"),
                arity: 2,
                short: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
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
    s
}

#[test]
fn an_inline_value_of_a_two_value_default_missing_option_still_owes_its_second_word() {
    rt::testing::check(|| {
        assert_eq!(next_value_words_bytes(&span_spec(), b"--span=a"), 1);
        assert_eq!(next_value_words_bytes(&span_spec(), b"--span"), 0);
        // `--no-config` is `--span`'s second word, not the flag that turns configuration off.
        let hits = prescan(
            &span_spec(),
            &[
                Str::lit("--span=a"),
                Str::lit("--no-config"),
                Str::lit("--config"),
            ],
        );
        assert_eq!(hits.len() as u64, 2);
        assert!(matches!(&hits[0].text, Some(t) if t == "a"));
        assert!(
            span_spec().find_arg(ROOT_CMD, "config") == Some(hits[1].arg)
                && matches!(hits[1].text, None)
        );
        let m = matches(
            span_spec(),
            &vec![
                Str::lit("--span=a"),
                Str::lit("--no-config"),
                Str::lit("--config"),
            ],
        )?;
        assert!(groups(&m, ROOT_CMD, "span") == vec![vec![Str::lit("a"), Str::lit("--no-config")]]);
        assert!(texts(&m, ROOT_CMD, "config") == vec![Str::lit("true")]);
        Ok(())
    });
}

/// A short flag `-b` whose expansion is half the expansion budget (2048 `-n` flags), so
/// `-bb` spends the budget exactly and `-bbb` overruns it while its expansions are still held.
pub(crate) fn wide_expand_spec() -> Spec {
    let mut many: Vec<Str> = Vec::new();
    let mut k: u64 = 0;
    while k < 2048 {
        many.push(Str::lit("-n"));
        k += 1;
    }
    let mut s = root(Str::lit("wide"), Str::new());
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("config"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                long: Str::lit("config"),
                short: Str::lit("c"),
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
        Str::lit("burst"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                short: Str::lit("b"),
                long: Str::new(),
                aliases: Vec::new(),
                negatable: false,
                default: None,
            },
            opts: ArgOptions {
                expand: many,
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
        Str::lit("number"),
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
    s
}

#[test]
fn held_cluster_expansions_are_refused_as_soon_as_they_would_overrun_the_budget() {
    rt::testing::check(|| {
        // Within the budget, the held expansions run and the scan goes on to `--no-config`.
        assert_eq!(
            prescan(
                &wide_expand_spec(),
                &[Str::lit("-bb"), Str::lit("--no-config")]
            )
            .len() as u64,
            1
        );
        assert_eq!(
            count_hits(
                &matches(wide_expand_spec(), &vec![Str::lit("-bb")])?,
                ROOT_CMD,
                "number"
            ),
            4096
        );
        // The third `-b` would hold 6144 tokens: the pre-scan stops at once, even before `-c` in the same cluster.
        assert_eq!(
            prescan(&wide_expand_spec(), &[Str::lit("-bbbc")]).len() as u64,
            0
        );
        assert_eq!(
            prescan(
                &wide_expand_spec(),
                &[Str::lit("-bbb"), Str::lit("--no-config")]
            )
            .len() as u64,
            0
        );
        let msg = match 'try_151: {
            let _ = match matches(wide_expand_spec(), &vec![Str::lit("-bbb")]) {
                Ok(v) => v,
                Err(e) => break 'try_151 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert!(msg.contains("budget"));
        Ok(())
    });
}

/// Derived command for checking `cli.Toggle` inline `=false` suppression of `expand:`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ToggleExpandProbe {
    pub(crate) pretty: Toggle,
    pub(crate) color: bool,
}

#[test]
fn toggle_with_expand_suppresses_expansion_on_inline_false_and_invalid_values() {
    rt::testing::check(|| {
        let bare = parse::<ToggleExpandProbe>(&vec![Str::lit("--pretty")])?;
        assert!(bare.pretty.on);
        assert!(bare.color);
        let short_on = parse::<ToggleExpandProbe>(&vec![Str::lit("-p")])?;
        assert!(short_on.pretty.on);
        assert!(short_on.color);
        let eq_true = parse::<ToggleExpandProbe>(&vec![Str::lit("--pretty=true")])?;
        assert!(eq_true.pretty.on);
        assert!(eq_true.color);
        let eq_false = parse::<ToggleExpandProbe>(&vec![Str::lit("--pretty=false")])?;
        assert!(!eq_false.pretty.on);
        assert!(!eq_false.color);
        let alias_false = parse::<ToggleExpandProbe>(&vec![Str::lit("--fancy=false")])?;
        assert!(!alias_false.pretty.on);
        assert!(!alias_false.color);
        let negated = parse::<ToggleExpandProbe>(&vec![Str::lit("--no-pretty")])?;
        assert!(!negated.pretty.on);
        assert!(!negated.color);
        let on_then_off = parse::<ToggleExpandProbe>(&vec![
            Str::lit("--pretty=true"),
            Str::lit("--pretty=false"),
        ])?;
        assert!(!on_then_off.pretty.on);
        assert!(on_then_off.color);
        let bad = match 'try_153: {
            let _ = match parse::<ToggleExpandProbe>(&vec![Str::lit("--pretty=maybe")]) {
                Ok(v) => v,
                Err(e) => break 'try_153 Err(e),
            };
            Ok(Str::lit("ok"))
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert!(bad.contains("expected true or false"));
        let mut s = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("pretty"),
            Kind::Toggle,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("pretty"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                opts: ArgOptions {
                    expand: vec![Str::lit("--color")],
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
            Str::lit("plain"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("plain"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                opts: ArgOptions {
                    expand: vec![Str::lit("--color")],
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
            Str::lit("self_loop"),
            Kind::Toggle,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("self-loop"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                opts: ArgOptions {
                    expand: vec![Str::lit("--self-loop")],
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
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("color"),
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
        assert_eq!(prescan(&s, &[Str::lit("--pretty=false")]).len() as u64, 0);
        assert_eq!(
            prescan(&s, &[Str::lit("--pretty=false"), Str::lit("--color")]).len() as u64,
            1
        );
        assert_eq!(prescan(&s, &[Str::lit("--pretty=maybe")]).len() as u64, 0);
        assert_eq!(prescan(&s, &[Str::lit("--pretty=")]).len() as u64, 0);
        assert_eq!(prescan(&s, &[Str::lit("--pretty=true")]).len() as u64, 1);
        assert_eq!(prescan(&s, &[Str::lit("--pretty")]).len() as u64, 1);
        assert_eq!(prescan(&s, &[Str::lit("--plain=true")]).len() as u64, 0);
        assert_eq!(prescan(&s, &[Str::lit("--plain")]).len() as u64, 1);
        let no_loop = matches(s.clone(), &vec![Str::lit("--self-loop=false")])?;
        assert!(texts(&no_loop, ROOT_CMD, "self_loop") == vec![Str::lit("false")]);
        let help_code: u8 = match 'try_154: {
            let _ = match matches(
                s.clone(),
                &vec![Str::lit("--help"), Str::lit("--self-loop=false")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_154 Err(e),
            };
            Ok(9)
        } {
            Ok(v) => v,
            Err(Usage { code, .. }) => code,
        };
        assert_eq!(help_code, 0);
        let raw_off = [raw_b(b"--pretty=false")];
        let m_off = matches_bytes(s.clone(), &raw_off)?;
        assert!(texts(&m_off, ROOT_CMD, "pretty") == vec![Str::lit("false")]);
        assert!(texts(&m_off, ROOT_CMD, "color").is_empty());
        let raw_on = [raw_b(b"--pretty=true")];
        let m_on = matches_bytes(s.clone(), &raw_on)?;
        assert!(texts(&m_on, ROOT_CMD, "color") == vec![Str::lit("true")]);
        let raw_bad = [raw_b(b"--pretty=\xff")];
        let bad_code: u8 = match 'try_155: {
            let _ = match matches_bytes(s, &raw_bad) {
                Ok(v) => v,
                Err(e) => break 'try_155 Err(e),
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(Usage { code, .. }) => code,
        };
        assert_eq!(bad_code, 2);
        Ok(())
    });
}

/// The relations of every hit argument, all negotiable.
pub(crate) fn relations_spec() -> Spec {
    let mut s = root(Str::lit("rel"), Str::new());
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("fast"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                long: Str::lit("fast"),
                negatable: true,
                short: Str::new(),
                aliases: Vec::new(),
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
        Str::lit("quiet"),
        Kind::Flag,
        Attrs {
            role: ArgRole::Flag {
                long: Str::lit("quiet"),
                negatable: true,
                short: Str::new(),
                aliases: Vec::new(),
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
    s
}

#[test]
fn a_negated_argument_neither_fires_nor_answers_a_relation() {
    rt::testing::check(|| {
        let off = matches(
            relations_spec(),
            &vec![
                Str::lit("--fast"),
                Str::lit("--no-fast"),
                Str::lit("--deep"),
            ],
        )?;
        assert_eq!(count_hits(&off, ROOT_CMD, "fast"), 2);
        let need = match 'try_157: {
            let _ = match matches(
                relations_spec(),
                &vec![Str::lit("--fast"), Str::lit("--no-deep")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_157 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*need, "the argument '--fast' requires '--deep'");
        assert_eq!(
            count_hits(
                &matches(
                    relations_spec(),
                    &vec![Str::lit("--quiet"), Str::lit("--no-deep")]
                )?,
                ROOT_CMD,
                "quiet"
            ),
            1
        );
        let both = match 'try_159: {
            let _ = match matches(
                relations_spec(),
                &vec![Str::lit("--quiet"), Str::lit("--deep")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_159 Err(e),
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

/// One required value option that `--no-<name>` resets.
pub(crate) fn required_encoding() -> Spec {
    let mut s = root(Str::lit("enc"), Str::new());
    let _ = arg(
        &mut s,
        ROOT_CMD,
        Str::lit("encoding"),
        Kind::One,
        Attrs {
            role: ArgRole::Option {
                short: Str::lit("E"),
                long: Str::new(),
                aliases: Vec::new(),
                last_wins: false,
                arity: 1,
                value_name: Str::new(),
                default: None,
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
    s
}

#[test]
fn a_required_option_reset_by_no_name_counts_as_missing() {
    rt::testing::check(|| {
        let missing = match 'try_161: {
            let _ = match matches(
                required_encoding(),
                &vec![Str::lit("-E"), Str::lit("utf-8"), Str::lit("--no-encoding")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_161 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(
            &*missing,
            "the following required arguments were not provided:\n  --encoding <ENCODING>"
        );
        Ok(())
    });
}

pub(crate) fn read_values<T: Value>(texts: Vec<Str>) -> Result<T, ValueError> {
    T::read(texts)
}

#[test]
fn a_a_b_value_reads_its_last_complete_pair() {
    rt::testing::check(|| {
        let one: (u64, u64) = read_values::<(u64, u64)>(vec![Str::lit("1"), Str::lit("2")])?;
        assert!(one == (1, 2));
        let two: (u64, u64) = read_values::<(u64, u64)>(vec![
            Str::lit("1"),
            Str::lit("2"),
            Str::lit("3"),
            Str::lit("4"),
        ])?;
        assert!(two == (3, 4));
        let odd = match 'try_163: {
            let _ = match read_values::<(u64, u64)>(vec![
                Str::lit("1"),
                Str::lit("2"),
                Str::lit("3"),
            ]) {
                Ok(v) => v,
                Err(e) => break 'try_163 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(ValueError { expected, .. }) => expected,
        };
        assert_eq!(&*odd, "two values");
        Ok(())
    });
}

#[test]
fn a_reset_option_falls_back_to_its_default_and_a_reset_pair_clears_every_earlier_pair() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::new());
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
                    negate: vec![Str::lit("--no-depth")],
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
        let reset: Matches = matches(
            s.clone(),
            &vec![Str::lit("--depth"), Str::lit("5"), Str::lit("--no-depth")],
        )?;
        assert!(texts(&reset, ROOT_CMD, "depth") == vec![Str::lit("1")]);
        assert!(groups(&reset, ROOT_CMD, "depth") == vec![vec![Str::lit("1")]]);
        let again: Matches = matches(
            s,
            &vec![
                Str::lit("--depth"),
                Str::lit("5"),
                Str::lit("--no-depth"),
                Str::lit("--depth"),
                Str::lit("8"),
            ],
        )?;
        assert!(texts(&again, ROOT_CMD, "depth") == vec![Str::lit("8")]);
        let mut p: Spec = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut p,
            ROOT_CMD,
            Str::lit("map"),
            Kind::Many,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("map"),
                    arity: 2,
                    value_name: Str::lit("KEY VALUE"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    default: None,
                },
                opts: ArgOptions {
                    negate: vec![Str::lit("--no-map")],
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
        let cleared: Matches = matches(
            p.clone(),
            &vec![
                Str::lit("--map"),
                Str::lit("a"),
                Str::lit("b"),
                Str::lit("--no-map"),
            ],
        )?;
        assert!(pairs(&cleared, ROOT_CMD, "map").is_empty());
        let kept: Matches = matches(
            p,
            &vec![
                Str::lit("--map"),
                Str::lit("a"),
                Str::lit("b"),
                Str::lit("--map"),
                Str::lit("c"),
                Str::lit("d"),
            ],
        )?;
        assert!(
            pairs(&kept, ROOT_CMD, "map")
                == vec![
                    (Str::lit("a"), Str::lit("b")),
                    (Str::lit("c"), Str::lit("d"))
                ]
        );
        Ok(())
    });
}

/// The [[cli.ParseError]] `u` carries; a `Custom` placeholder for help, version and completion,
/// which are not errors.
pub fn err_of(u: &Usage) -> ParseError {
    match &u.kind {
        UsageKind::Error(err) => err.clone(),
        _ => ParseError::Custom {
            cmd: ROOT_CMD,
            message: Str::lit("the parse returned no ParseError"),
        },
    }
}

/// The refusal `line` makes against `s`.
pub fn refusal_of(s: Spec, line: &str) -> Usage {
    match 'try_164: {
        let _ = match matches(s, &argv(line)) {
            Ok(v) => v,
            Err(e) => break 'try_164 Err(e),
        };
        Ok(refuse(Str::lit("the parse should have refused")))
    } {
        Ok(v) => v,
        Err(u) => u,
    }
}

/// The [[cli.ParseError]] `line` refuses as `T`, or a `Custom` placeholder when it parses.
pub fn refusal<T: Command>(name: &str, line: &str) -> ParseError {
    let u: Usage = match 'try_165: {
        let _ = match parse_versioned::<T>(name, "", &argv(line)) {
            Ok(v) => v,
            Err(e) => break 'try_165 Err(e),
        };
        Ok(refuse(Str::lit("the parse should have refused")))
    } {
        Ok(v) => v,
        Err(u) => u.clone(),
    };
    err_of(&u)
}

/// The [[cli.ParseError]] variant `err` is, by name: one arm per variant, so a variant no parse
/// raises any more leaves a test red instead of slipping through a `..` pattern.
pub fn variant(err: &ParseError) -> Str {
    match err {
        ParseError::UnknownFlag { .. } => Str::lit("UnknownFlag"),
        ParseError::UnknownSubcommand { .. } => Str::lit("UnknownSubcommand"),
        ParseError::UnexpectedArgument { .. } => Str::lit("UnexpectedArgument"),
        ParseError::UnexpectedValue { .. } => Str::lit("UnexpectedValue"),
        ParseError::MissingValue { .. } => Str::lit("MissingValue"),
        ParseError::InvalidValue { .. } => Str::lit("InvalidValue"),
        ParseError::Duplicate { .. } => Str::lit("Duplicate"),
        ParseError::MissingRequired { .. } => Str::lit("MissingRequired"),
        ParseError::MissingSubcommand(..) => Str::lit("MissingSubcommand"),
        ParseError::Conflict { .. } => Str::lit("Conflict"),
        ParseError::MissingDependency { .. } => Str::lit("MissingDependency"),
        ParseError::Custom { .. } => Str::lit("Custom"),
    }
}

#[test]
fn every_parseerror_variant_is_raised_by_a_real_parse() {
    rt::testing::check(|| {
        assert_eq!(
            &*variant(&refusal::<Lens>("lens", "--bogus")),
            "UnknownFlag"
        );
        assert_eq!(
            &*variant(&refusal::<Remote>("remote", "nope")),
            "UnknownSubcommand"
        );
        assert_eq!(
            &*variant(&refusal::<Lens>("lens", "a.txt b.txt")),
            "UnexpectedArgument"
        );
        assert_eq!(
            &*variant(&refusal::<Lens>("lens", "--no-color=1")),
            "UnexpectedValue"
        );
        assert_eq!(&*variant(&refusal::<Lens>("lens", "-d")), "MissingValue");
        assert_eq!(
            &*variant(&refusal::<Lens>("lens", "a.txt -d abc")),
            "InvalidValue"
        );
        assert_eq!(
            &*variant(&refusal::<Lens>("lens", "-d 1 -d 2")),
            "Duplicate"
        );
        assert_eq!(&*variant(&refusal::<Lens>("lens", "")), "MissingRequired");
        assert_eq!(&*variant(&refusal::<App>("app", "")), "MissingSubcommand");
        assert_eq!(
            &*variant(&err_of(&refusal_of(relations_spec(), "--quiet --deep"))),
            "Conflict"
        );
        assert_eq!(
            &*variant(&err_of(&refusal_of(relations_spec(), "--fast"))),
            "MissingDependency"
        );
        assert_eq!(
            &*variant(&refusal::<Lens>("lens", "--completions bogus")),
            "Custom"
        );
        Ok(())
    });
}

#[test]
fn an_error_keeps_the_flag_spelling_the_user_typed_while_clap_words_the_declaration() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("enc"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("encoding"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    short: Str::lit("E"),
                    long: Str::lit("encoding"),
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
        let short_hit: Matches = matches(s.clone(), &vec![Str::lit("-E"), Str::lit("x")])?;
        let short_err: ParseError = err_of(&invalid(
            &short_hit,
            ROOT_CMD,
            "encoding",
            "x",
            "auto or utf-8",
            "unknown encoding 'x'",
        ));
        assert_eq!(
            &*render_error(&s, &short_err, &ErrorStyle::Compact(Str::lit("enc"))),
            "enc: error parsing flag -E: unknown encoding 'x'\n"
        );
        assert!(render_error(&s, &short_err, &ErrorStyle::Json).contains("\"flag\":\"-E\""));
        let long_hit: Matches = matches(s.clone(), &vec![Str::lit("--encoding"), Str::lit("x")])?;
        let long_err: ParseError = err_of(&invalid(
            &long_hit,
            ROOT_CMD,
            "encoding",
            "x",
            "auto or utf-8",
            "",
        ));
        assert_eq!(
            &*render_error(&s, &long_err, &ErrorStyle::Compact(Str::lit("enc"))),
            "enc: error parsing flag --encoding: auto or utf-8\n"
        );
        // A declaration with no hit (a default the decode refused) falls back to its display form.
        let mut s2: Spec = root(Str::lit("enc"), Str::new());
        let _ = arg(
            &mut s2,
            ROOT_CMD,
            Str::lit("encoding"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("encoding"),
                    default: Some(Str::lit("auto")),
                    short: Str::new(),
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
        let unset: Matches = matches(s2.clone(), &Vec::new())?;
        let unset_err: ParseError = err_of(&invalid(
            &unset,
            ROOT_CMD,
            "encoding",
            "auto",
            "auto or utf-8",
            "",
        ));
        assert_eq!(
            &*render_error(&s2, &unset_err, &ErrorStyle::Compact(Str::lit("enc"))),
            "enc: error parsing flag --encoding <ENCODING>: auto or utf-8\n"
        );
        Ok(())
    });
}

#[test]
fn a_relation_names_the_spelling_the_user_typed() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("rel"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("fast"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("f"),
                    long: Str::lit("fast"),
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
                    short: Str::lit("d"),
                    long: Str::lit("deep"),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                opts: ArgOptions {
                    conflicts: vec![Str::lit("quiet")],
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
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("quiet"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("q"),
                    long: Str::lit("quiet"),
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
        let need: ParseError = err_of(&refusal_of(s.clone(), "-f"));
        assert_eq!(
            &*render_error(&s, &need, &ErrorStyle::Compact(Str::lit("rel"))),
            "rel: flag '-f' requires '--deep'\n"
        );
        let both: ParseError = err_of(&refusal_of(s.clone(), "-d -q"));
        assert_eq!(
            &*render_error(&s, &both, &ErrorStyle::Compact(Str::lit("rel"))),
            "rel: flag '-d' cannot be used with '-q'\n"
        );
        let long_need: ParseError = err_of(&refusal_of(s.clone(), "--fast"));
        assert_eq!(
            &*render_error(&s, &long_need, &ErrorStyle::Compact(Str::lit("rel"))),
            "rel: flag '--fast' requires '--deep'\n"
        );
        Ok(())
    });
}

#[test]
fn conflicts_of_names_the_flags_as_spelled_and_ignores_a_reset_arm() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("quiet"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("q"),
                    long: Str::lit("quiet"),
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
            Str::lit("deep"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("deep"),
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
        let fields: Vec<Str> = vec![Str::lit("quiet"), Str::lit("deep")];
        let both: Matches = matches(s.clone(), &vec![Str::lit("-q"), Str::lit("--deep")])?;
        let conflict: ParseError = err_of(&conflicts_of(&both, ROOT_CMD, rt::clone_vec(&fields)));
        assert_eq!(
            &*render_error(&s, &conflict, &ErrorStyle::Compact(Str::lit("app"))),
            "app: flag '-q' cannot be used with '--deep'\n"
        );
        // A negated or reset arm is not set, so it conflicts with nothing.
        let reset: Matches = matches(
            s.clone(),
            &vec![Str::lit("-q"), Str::lit("--deep"), Str::lit("--no-deep")],
        )?;
        assert_eq!(
            &*variant(&err_of(&conflicts_of(
                &reset,
                ROOT_CMD,
                rt::clone_vec(&fields)
            ))),
            "Custom"
        );
        let only: Matches = matches(s, &vec![Str::lit("-q")])?;
        assert_eq!(
            &*variant(&err_of(&conflicts_of(&only, ROOT_CMD, fields))),
            "Custom"
        );
        Ok(())
    });
}

#[test]
fn groups_reads_the_env_fallback_a_reset_falls_back_to_before_the_default() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::new());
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
                    negate: vec![Str::lit("--no-depth")],
                    env: Str::lit("APP_DEPTH"),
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
        let env: Vec<EnvVal> = vec![EnvVal {
            name: Str::lit("APP_DEPTH"),
            value: Str::lit("9"),
        }];
        let mut unset: Matches = matches(s.clone(), &Vec::new())?;
        unset.env_vals = rt::clone_vec(&env);
        assert!(groups(&unset, ROOT_CMD, "depth") == vec![vec![Str::lit("9")]]);
        let mut reset: Matches = matches(
            s.clone(),
            &vec![Str::lit("--depth"), Str::lit("5"), Str::lit("--no-depth")],
        )?;
        reset.env_vals = env;
        assert!(texts(&reset, ROOT_CMD, "depth") == vec![Str::lit("9")]);
        assert!(groups(&reset, ROOT_CMD, "depth") == vec![vec![Str::lit("9")]]);
        let defaulted: Matches = matches(
            s,
            &vec![Str::lit("--depth"), Str::lit("5"), Str::lit("--no-depth")],
        )?;
        assert!(groups(&defaulted, ROOT_CMD, "depth") == vec![vec![Str::lit("1")]]);
        Ok(())
    });
}

#[derive(Clone, Debug)]
pub enum RawGroupChoice {
    Cfg(OsPath),
    Builtin,
}

#[derive(Clone, Debug)]
pub struct RawDerivedCli {
    pub quiet: bool,
    pub force: bool,
    pub accent: bool,
    pub output: Option<OsPath>,
    pub slurpfile: Vec<(Str, OsPath)>,
    pub tag: Option<Str>,
    pub source: Option<RawGroupChoice>,
    pub inputs: Vec<RawOperand>,
}

pub(crate) fn raw_b(bs: &[u8]) -> Bytes {
    let mut b: Bytes = Bytes::with_capacity(bs.len());
    rt::push_bytes(&mut b, bs);
    b
}

#[test]
fn derived_ospath_rawoperand_str_ospath_option_group_ospath_and_allow_non_letter_hyphens_preserve_raw_bytes_and_fail_closed()
 {
    rt::testing::check(|| {
        {
            let argv: Vec<Bytes> = vec![
                raw_b(b"-qf\xc3\xa9o/tmp/derived_\xff.out"),
                raw_b(b"--slurpfile"),
                raw_b(b"var1"),
                raw_b(b"/tmp/slurp_\xfe.json"),
                raw_b(b"-C/tmp/cfg_\x80.toml"),
                raw_b(b"--tag=hello_\xef\xbf\xbd"),
                raw_b(b"-.filter"),
                raw_b(b"-"),
                raw_b(b"--"),
                raw_b(b"-"),
                raw_b(b"in_\xfe\x80.dat"),
            ];
            let parsed: RawDerivedCli =
                parse_versioned_bytes::<RawDerivedCli>("rawtool", "", &argv)?;
            assert!(parsed.quiet && parsed.force && parsed.accent);
            assert!(
                parsed
                    .output
                    .as_ref()
                    .unwrap_or(&rt::OsPath::new())
                    .eq_bytes(b"/tmp/derived_\xff.out")
            );
            assert_eq!(parsed.slurpfile.len() as u64, 1);
            assert!(
                parsed.slurpfile[0].0 == "var1"
                    && parsed.slurpfile[0].1.eq_bytes(b"/tmp/slurp_\xfe.json")
            );
            match &parsed.source {
                Some(RawGroupChoice::Cfg(file)) => {
                    assert!(file.eq_bytes(b"/tmp/cfg_\x80.toml"));
                }
                _ => {
                    assert!(false);
                }
            }
            assert_eq!(&*parsed.tag.as_deref().unwrap_or(""), "hello_\u{fffd}");
            assert_eq!(parsed.inputs.len() as u64, 4);
            assert!(
                parsed.inputs[0].path.eq_bytes(b"-.filter") && !parsed.inputs[0].after_double_dash
            );
            assert!(parsed.inputs[1].is_stdin());
            assert!(
                !parsed.inputs[2].is_stdin()
                    && parsed.inputs[2].path.is_dash()
                    && parsed.inputs[2].after_double_dash
            );
            assert!(
                parsed.inputs[3].path.eq_bytes(b"in_\xfe\x80.dat")
                    && parsed.inputs[3].after_double_dash
            );
            // Unknown ASCII letter short flag `-z` is still rejected even with allow_non_letter_hyphens.
            let bad_z: Vec<Bytes> = vec![raw_b(b"-z")];
            let z_err: Str = match 'try_166: {
                let _ = match parse_versioned_bytes::<RawDerivedCli>("rawtool", "", &bad_z) {
                    Ok(v) => v,
                    Err(e) => break 'try_166 Err(e),
                };
                Ok(Str::new())
            } {
                Ok(v) => v,
                Err(Usage { message, .. }) => head(&message),
            };
            assert_eq!(&*z_err, "unexpected argument '-z' found");
            // Unknown non-ASCII short flag `-ü` followed by `-o<raw>` reports `-ü`, not Utf8Error on `<raw>`.
            let bad_u: Vec<Bytes> = vec![raw_b(b"-\xc3\xbco/tmp/\xff")];
            let u_err: Str = match 'try_167: {
                let _ = match parse_versioned_bytes::<RawDerivedCli>("rawtool", "", &bad_u) {
                    Ok(v) => v,
                    Err(e) => break 'try_167 Err(e),
                };
                Ok(Str::new())
            } {
                Ok(v) => v,
                Err(Usage { message, .. }) => head(&message),
            };
            assert_eq!(&*u_err, "unexpected argument '-\u{00fc}' found");
            // Non-UTF-8 first token of (str, OsPath) fails closed immediately.
            let bad_pair_key: Vec<Bytes> = vec![
                raw_b(b"--slurpfile"),
                raw_b(b"bad_\xff"),
                raw_b(b"/tmp/ok.json"),
            ];
            let pk_err: Str = match 'try_168: {
                let _ = match parse_versioned_bytes::<RawDerivedCli>("rawtool", "", &bad_pair_key) {
                    Ok(v) => v,
                    Err(e) => break 'try_168 Err(e),
                };
                Ok(Str::new())
            } {
                Ok(v) => v,
                Err(Usage { message, .. }) => head(&message),
            };
            assert_eq!(&*pk_err, "argument 2 is not valid UTF-8 (byte 4: 0xff)");
        }
        // Earlier overridden --tag=<non-utf8> fails closed before --tag=ok overrides it.
        let bad_tag: Vec<Bytes> = vec![raw_b(b"--tag=bad_\xff"), raw_b(b"--tag=ok")];
        let err_msg: Str = match 'try_169: {
            let _ = match parse_versioned_bytes::<RawDerivedCli>("rawtool", "", &bad_tag) {
                Ok(v) => v,
                Err(e) => break 'try_169 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(Usage { message, .. }) => head(&message),
        };
        assert_eq!(&*err_msg, "argument 1 is not valid UTF-8 (byte 10: 0xff)");
        // Valid UTF-8 `--help --bogus` short-circuits with code 0, whereas `--help --bogus <bad_utf8>`,
        // `-h -x\xff`, and malformed `-h`/`-V` clusters fail closed with code 2 even on a spec with
        // raw_bytes positionals.
        let raw_spec: Spec = with_version(describe::<RawDerivedCli>("rawtool"), "rawtool 1.0");
        let help_ok_args: Vec<Bytes> = vec![raw_b(b"--help"), raw_b(b"--bogus")];
        let ok_help: Usage = match 'try_170: {
            let _ = match matches_bytes(raw_spec.clone(), &help_ok_args) {
                Ok(v) => v,
                Err(e) => break 'try_170 Err(e),
            };
            Ok(refuse(Str::lit("expected help")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(ok_help.code == 0 && matches!(ok_help.kind, UsageKind::Help(..)));
        let help_bad_args: Vec<Bytes> =
            vec![raw_b(b"--help"), raw_b(b"--bogus"), raw_b(b"bad_\xff")];
        let bad_after_bogus: Usage = match 'try_171: {
            let _ = match matches_bytes(raw_spec.clone(), &help_bad_args) {
                Ok(v) => v,
                Err(e) => break 'try_171 Err(e),
            };
            Ok(refuse(Str::lit("expected error")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(
            bad_after_bogus.code == 2
                && head(&bad_after_bogus.message) == "argument 3 is not valid UTF-8 (byte 4: 0xff)"
        );
        let ver_bad_args: Vec<Bytes> =
            vec![raw_b(b"--version"), raw_b(b"--bogus"), raw_b(b"bad_\xff")];
        let bad_ver_bogus: Usage = match 'try_172: {
            let _ = match matches_bytes(raw_spec.clone(), &ver_bad_args) {
                Ok(v) => v,
                Err(e) => break 'try_172 Err(e),
            };
            Ok(refuse(Str::lit("expected error")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(
            bad_ver_bogus.code == 2
                && head(&bad_ver_bogus.message) == "argument 3 is not valid UTF-8 (byte 4: 0xff)"
        );
        let sep_short_bad: Vec<Bytes> = vec![raw_b(b"-h"), raw_b(b"-x\xff")];
        let bad_sep_short: Usage = match 'try_173: {
            let _ = match matches_bytes(raw_spec.clone(), &sep_short_bad) {
                Ok(v) => v,
                Err(e) => break 'try_173 Err(e),
            };
            Ok(refuse(Str::lit("expected error")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(
            bad_sep_short.code == 2
                && head(&bad_sep_short.message) == "argument 2 is not valid UTF-8 (byte 2: 0xff)"
        );
        let help_then_hx_bad: Vec<Bytes> = vec![raw_b(b"--help"), raw_b(b"-hx\xff")];
        let bad_after_help_hx: Usage = match 'try_174: {
            let _ = match matches_bytes(raw_spec.clone(), &help_then_hx_bad) {
                Ok(v) => v,
                Err(e) => break 'try_174 Err(e),
            };
            Ok(refuse(Str::lit("expected error")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(
            bad_after_help_hx.code == 2
                && head(&bad_after_help_hx.message)
                    == "argument 2 is not valid UTF-8 (byte 3: 0xff)"
        );
        let short_hx_bad: Vec<Bytes> = vec![raw_b(b"-hx\xff")];
        let bad_hx_cluster: Usage = match 'try_175: {
            let _ = match matches_bytes(raw_spec.clone(), &short_hx_bad) {
                Ok(v) => v,
                Err(e) => break 'try_175 Err(e),
            };
            Ok(refuse(Str::lit("expected error")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(
            bad_hx_cluster.code == 2
                && head(&bad_hx_cluster.message) == "unexpected argument '-x' found"
        );
        let short_broken_h: Vec<Bytes> = vec![raw_b(b"-h\xff")];
        let bad_broken_h: Usage = match 'try_176: {
            let _ = match matches_bytes(raw_spec.clone(), &short_broken_h) {
                Ok(v) => v,
                Err(e) => break 'try_176 Err(e),
            };
            Ok(refuse(Str::lit("expected error")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(
            bad_broken_h.code == 2
                && head(&bad_broken_h.message) == "argument 1 is not valid UTF-8 (byte 2: 0xff)"
        );
        let short_broken_hq: Vec<Bytes> = vec![raw_b(b"-hq\xff")];
        let bad_broken_hq: Usage = match 'try_177: {
            let _ = match matches_bytes(raw_spec.clone(), &short_broken_hq) {
                Ok(v) => v,
                Err(e) => break 'try_177 Err(e),
            };
            Ok(refuse(Str::lit("expected error")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(
            bad_broken_hq.code == 2
                && head(&bad_broken_hq.message) == "argument 1 is not valid UTF-8 (byte 3: 0xff)"
        );
        let short_broken_v: Vec<Bytes> = vec![raw_b(b"-V\xff")];
        let bad_broken_v: Usage = match 'try_178: {
            let _ = match matches_bytes(raw_spec.clone(), &short_broken_v) {
                Ok(v) => v,
                Err(e) => break 'try_178 Err(e),
            };
            Ok(refuse(Str::lit("expected error")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(
            bad_broken_v.code == 2
                && head(&bad_broken_v.message) == "argument 1 is not valid UTF-8 (byte 2: 0xff)"
        );
        // Windows target (`os == 2u8`) refuses raw non-UTF-8 bytes even on OsPath / RawOperand fields.
        let win_args: Vec<Bytes> = vec![raw_b(b"-o"), raw_b(b"win_\xff.bin")];
        let win_refused: Usage = match 'try_179: {
            let _ = match matches_bytes_target(raw_spec, &win_args, 2) {
                Ok(v) => v,
                Err(e) => break 'try_179 Err(e),
            };
            Ok(refuse(Str::lit("expected windows refusal")))
        } {
            Ok(v) => v,
            Err(u) => u,
        };
        assert!(
            win_refused.code == 2
                && head(&win_refused.message) == "argument 2 is not valid UTF-8 (byte 4: 0xff)"
        );
        // Env.Test.push_arg_bytes routes std.os.args_bytes() and try_parse_env_as hermetically without host argv.
        {
            let _layer_180 = rt::sys::env::Test::provide();

            rt::sys::env::Test::push_arg("literal_\u{fffd}");
            rt::sys::env::Test::push_arg_bytes(b"raw_\xff.bin");
            let got_env: Vec<Bytes> = rt::os::args_bytes();
            assert_eq!(got_env.len() as u64, 2);
            assert!(&got_env[0] == b"literal_\xef\xbf\xbd");
            assert!(&got_env[1] == b"raw_\xff.bin");
            {
                let env_parsed: RawDerivedCli =
                    try_parse_env_as::<RawDerivedCli>("rawtool", "1.0")?;
                assert_eq!(env_parsed.inputs.len() as u64, 2);
                assert!(env_parsed.inputs[0].path.eq_bytes(b"literal_\xef\xbf\xbd"));
                assert!(env_parsed.inputs[1].path.eq_bytes(b"raw_\xff.bin"));
                Ok(())
            }
        }
    });
}

/// First line of the ideal-API demo.
///
/// Second paragraph omitted from the root about line.
#[derive(Clone, Debug)]
pub(crate) struct IdealDemo {
    pub token: Str,
    pub ratio: f64,
    pub scale: f32,
    pub gain: f32,
    pub bias: f64,
    pub explicit: f64,
    pub push: bool,
}

/// Enum doc used when the root action has no help of its own.
#[derive(Clone, Copy, Debug)]
pub(crate) enum DocFallbackRoot {
    Run,
    Status,
}

#[test]
fn root_about_preserves_doc_first_line_respects_cli_root_custom_text_and_lets_root_variant_help_win()
 {
    rt::testing::check(|| {
        let h: Str = help(&describe::<IdealDemo>("ideal"), ROOT_CMD, HelpLevel::Long);
        assert!(h.starts_with("First line of the ideal-API demo.\n\nUsage: ideal "));
        assert!(!h.contains("Second paragraph"));
        assert!(h.contains("[default: 0.5]"));
        assert!(h.contains("[default: 0.25]"));
        assert!(h.contains("[default: 1.5]"));
        assert!(h.contains("[default: 2.5]"));
        let mut custom_spec: Spec = root(Str::lit("ideal"), Str::lit("Custom about line"));
        <IdealDemo as Command>::spec(&mut custom_spec, ROOT_CMD);
        let custom: Str = help(&custom_spec, ROOT_CMD, HelpLevel::Short);
        assert!(custom.starts_with("Custom about line\n\nUsage: ideal "));
        assert!(!custom.contains("First line of the ideal-API demo."));
        let fallback: Str = help(
            &describe::<DocFallbackRoot>("dfr"),
            ROOT_CMD,
            HelpLevel::Short,
        );
        assert!(fallback.starts_with(
            "Enum doc used when the root action has no help of its own.\n\nUsage: dfr "
        ));
        // `root: true` variant with its own help still wins over the enum's doc comment.
        let viewer_h: Str = help(&describe::<Viewer>("b2-lens"), ROOT_CMD, HelpLevel::Short);
        assert!(viewer_h.starts_with(
            "Browse code on a terminal, or drive the viewer used last.\n\nUsage: b2-lens "
        ));
        Ok(())
    });
}

#[test]
fn float_defaults_decode_when_omitted_and_require_enforces_sibling_presence_at_runtime() {
    rt::testing::check(|| {
        let parsed: IdealDemo = parse_spec::<IdealDemo>(
            describe::<IdealDemo>("ideal"),
            &[Str::lit("--token"), Str::lit("cli-tok")],
        )?;
        assert_eq!(&*parsed.token, "cli-tok");
        assert!(parsed.ratio == 0.5);
        assert!(parsed.scale == 0.25f32);
        assert!(parsed.gain == 1.5f32);
        assert!(parsed.bias == 2.5);
        assert!(parsed.explicit == 0.5);
        assert!(!parsed.push);
        // Explicit argv overrides float defaults.
        let over: IdealDemo = parse_spec::<IdealDemo>(
            describe::<IdealDemo>("ideal"),
            &[
                Str::lit("--token"),
                Str::lit("cli-tok"),
                Str::lit("--ratio"),
                Str::lit("0.75"),
                Str::lit("--scale"),
                Str::lit("0.5"),
                Str::lit("--push"),
            ],
        )?;
        assert_eq!(&*over.token, "cli-tok");
        assert!(over.ratio == 0.75);
        assert!(over.scale == 0.5f32);
        assert!(over.push);
        // Missing argv fails MissingRequired.
        let missing_err: Usage = match 'try_181: {
            let _ = match parse_spec::<IdealDemo>(describe::<IdealDemo>("ideal"), &[]) {
                Ok(v) => v,
                Err(e) => break 'try_181 Err(e),
            };
            Ok(refuse(Str::lit("expected missing")))
        } {
            Ok(v) => v,
            Err(u) => u.clone(),
        };
        assert!(
            missing_err.code == 2
                && matches!(
                    missing_err.kind,
                    UsageKind::Error(ParseError::MissingRequired { .. })
                )
        );
        // `--push` without `--token` on argv triggers MissingDependency via `require: "token"`.
        let dep_err: Usage = match 'try_182: {
            let _ = match parse_spec::<IdealDemo>(
                describe::<IdealDemo>("ideal"),
                &[Str::lit("--push")],
            ) {
                Ok(v) => v,
                Err(e) => break 'try_182 Err(e),
            };
            Ok(refuse(Str::lit("expected missing dep")))
        } {
            Ok(v) => v,
            Err(u) => u,
        };
        assert!(
            dep_err.code == 2
                && matches!(
                    dep_err.kind,
                    UsageKind::Error(ParseError::MissingDependency { .. })
                )
        );
        Ok(())
    });
}

#[test]
fn required_idealdemo_token_comes_from_env_before_required_check_and_argv_overrides_env() {
    rt::testing::check(|| {
        {
            let _layer_183 = rt::sys::env::Test::provide();

            rt::sys::env::Test::set("IDEAL_TOKEN", "secret");
            let parsed: IdealDemo = try_parse_env_as::<IdealDemo>("ideal", "")?;
            assert_eq!(&*parsed.token, "secret");
            assert!(parsed.ratio == 0.5);
            assert!(parsed.scale == 0.25f32);
            assert!(parsed.gain == 1.5f32);
            assert!(parsed.bias == 2.5);
            assert!(parsed.explicit == 0.5);
            assert!(!parsed.push);
            rt::sys::env::Test::push_arg("--token");
            rt::sys::env::Test::push_arg("cli-tok");
            rt::sys::env::Test::push_arg("--ratio");
            rt::sys::env::Test::push_arg("0.75");
            rt::sys::env::Test::push_arg("--scale");
            rt::sys::env::Test::push_arg("0.5");
            rt::sys::env::Test::push_arg("--push");
            let over: IdealDemo = try_parse_env_as::<IdealDemo>("ideal", "")?;
            assert_eq!(&*over.token, "cli-tok");
            assert!(over.ratio == 0.75);
            assert!(over.scale == 0.5f32);
            assert!(over.push);
        }
        {
            let _layer_185 = rt::sys::env::Test::provide();

            let missing_err: Usage = match 'try_184: {
                let _ = match try_parse_env_as::<IdealDemo>("ideal", "") {
                    Ok(v) => v,
                    Err(e) => break 'try_184 Err(e),
                };
                Ok(refuse(Str::lit("expected missing")))
            } {
                Ok(v) => v,
                Err(u) => u,
            };
            assert!(
                missing_err.code == 2
                    && matches!(
                        missing_err.kind,
                        UsageKind::Error(ParseError::MissingRequired { .. })
                    )
            );
            Ok(())
        }
    });
}

#[test]
fn cli_help_and_with_free_functions_configure_the_spec() {
    rt::testing::check(|| {
        let chained: Spec = with_error_style(
            with_wrap(
                with_usage_lines(
                    with_after_help(
                        with_version(describe::<IdealDemo>("ideal"), "ideal 9.0.0"),
                        "EXAMPLES:\n  ideal --token abc",
                    ),
                    vec![Str::lit("ideal -t <TOKEN> [OPTIONS]")],
                ),
                72,
            ),
            ErrorStyle::Compact(Str::lit("ideal")),
        );
        let page: Str = help(&chained, ROOT_CMD, HelpLevel::Long);
        assert!(page.contains("Usage: ideal -t <TOKEN> [OPTIONS]"));
        assert!(page.contains("EXAMPLES:\n  ideal --token abc"));
        let compact_err: Str = match 'try_186: {
            let _ = match parse_spec::<IdealDemo>(chained, &[Str::lit("--bogus")]) {
                Ok(v) => v,
                Err(e) => break 'try_186 Err(e),
            };
            Ok(Str::new())
        } {
            Ok(v) => v,
            Err(u) => u.message,
        };
        assert!(compact_err.starts_with("ideal: "));
        Ok(())
    });
}

#[test]
fn multi_char_single_dash_negate_token_matches_directly_via_expand_and_in_prescan() {
    rt::testing::check(|| {
        let mut s: Spec = root(Str::lit("app"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("color"),
            Kind::One,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("color"),
                    default: Some(Str::lit("auto")),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                },
                opts: ArgOptions {
                    prescan: true,
                    negate: vec![Str::lit("-off")],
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
            Str::lit("raw"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    long: Str::lit("raw"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    negatable: false,
                    default: None,
                },
                opts: ArgOptions {
                    expand: vec![Str::lit("-off")],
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
        // Include short flags -o and -f to confirm -off is matched whole rather than clustered.
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("opt_o"),
            Kind::Flag,
            Attrs {
                role: ArgRole::Flag {
                    short: Str::lit("o"),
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
            Str::lit("opt_f"),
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
        let direct: Matches = matches(
            s.clone(),
            &vec![Str::lit("--color"), Str::lit("always"), Str::lit("-off")],
        )?;
        assert!(texts(&direct, ROOT_CMD, "color") == vec![Str::lit("auto")]);
        assert!(
            hit_arg_nos(&direct, ROOT_CMD, "opt_o").is_empty()
                && hit_arg_nos(&direct, ROOT_CMD, "opt_f").is_empty()
        );
        let expanded: Matches = matches(
            s.clone(),
            &vec![Str::lit("--color"), Str::lit("always"), Str::lit("--raw")],
        )?;
        assert!(texts(&expanded, ROOT_CMD, "color") == vec![Str::lit("auto")]);
        assert!(
            hit_arg_nos(&expanded, ROOT_CMD, "opt_o").is_empty()
                && hit_arg_nos(&expanded, ROOT_CMD, "opt_f").is_empty()
        );
        assert_eq!(next_value_words_bytes(&s, b"-off"), 0);
        let ph = prescan(&s, &[Str::lit("-off")]);
        assert_eq!(ph.len() as u64, 1);
        // Ordinary short clusters that do not equal -off still split normally.
        let cluster: Matches = matches(s, &vec![Str::lit("-of")])?;
        assert!(
            hit_arg_nos(&cluster, ROOT_CMD, "opt_o").len() == 1
                && hit_arg_nos(&cluster, ROOT_CMD, "opt_f").len() == 1
        );
        Ok(())
    });
}

#[test]
fn last_of_skips_reset_hits_and_earlier_hits_cleared_by_no_option() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("t"), Str::new());
        let _ = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("a"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("a"),
                    last_wins: true,
                    short: Str::new(),
                    aliases: Vec::new(),
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                opts: ArgOptions {
                    negate: vec![Str::lit("--no-a")],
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
            Str::lit("b"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("b"),
                    last_wins: true,
                    short: Str::new(),
                    aliases: Vec::new(),
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                opts: ArgOptions {
                    negate: vec![Str::lit("--no-b")],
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
        let m1 = matches(
            s.clone(),
            &vec![
                Str::lit("--a"),
                Str::lit("1"),
                Str::lit("--b"),
                Str::lit("2"),
                Str::lit("--no-b"),
            ],
        )?;
        assert!(
            matches!(last_of(&m1, ROOT_CMD, &vec![Str::lit("a"), Str::lit("b")]), Some(v) if v == "a")
        );
        let m2 = matches(
            s.clone(),
            &vec![Str::lit("--a"), Str::lit("1"), Str::lit("--no-a")],
        )?;
        assert!(matches!(
            last_of(&m2, ROOT_CMD, &vec![Str::lit("a"), Str::lit("b")]),
            None
        ));
        let m3 = matches(
            s,
            &vec![
                Str::lit("--a"),
                Str::lit("1"),
                Str::lit("--no-a"),
                Str::lit("--a"),
                Str::lit("2"),
            ],
        )?;
        assert!(
            matches!(last_of(&m3, ROOT_CMD, &vec![Str::lit("a"), Str::lit("b")]), Some(v3) if v3 == "a")
        );
        Ok(())
    });
}

/// Exercises unsuffixed negative integer field initializers as derived option defaults.
#[derive(Clone, Copy, Debug)]
pub(crate) struct NegDefaults {
    pub(crate) offset: i64,
    pub(crate) shift: i32,
    pub(crate) small: i16,
    pub(crate) tiny: i8,
    pub(crate) floor: i64,
    pub(crate) matched: i64,
}

#[test]
fn unsuffixed_negative_integer_defaults_parse_and_render_in_help() {
    rt::testing::check(|| {
        let d = parse::<NegDefaults>(&Vec::new())?;
        assert_eq!(d.offset, -1);
        assert_eq!(d.shift, -20);
        assert_eq!(d.small, -32768);
        assert_eq!(d.tiny, -128);
        assert_eq!(d.floor, i64::MIN);
        assert_eq!(d.matched, -7);
        let over = parse::<NegDefaults>(&vec![
            Str::lit("--offset"),
            Str::lit("5"),
            Str::lit("--floor"),
            Str::lit("-9"),
        ])?;
        assert_eq!(over.offset, 5);
        assert_eq!(over.floor, -9);
        let h = help(&describe::<NegDefaults>("neg"), ROOT_CMD, HelpLevel::Long);
        assert!(h.contains("[default: -1]"));
        assert!(h.contains("[default: -20]"));
        assert!(h.contains("[default: -9223372036854775808]"));
        Ok(())
    });
}

/// Exercises negatable and explicit defaults on optional boolean and toggle flags.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OptBoolFlags {
    pub(crate) heading: Option<bool>,
    pub(crate) flag: Option<bool>,
    pub(crate) opt_off: Option<bool>,
    pub(crate) opt_on: Option<bool>,
    pub(crate) toggle: Option<Toggle>,
    pub(crate) toggle_off: Option<Toggle>,
}

#[test]
fn derived_option_bool_and_option_cli_toggle_handle_negatable_and_explicit_false_default() {
    rt::testing::check(|| {
        let empty = parse::<OptBoolFlags>(&Vec::new())?;
        assert!(matches!(empty.heading, None));
        assert!(matches!(empty.flag, None));
        assert!(empty.opt_off == Some(false));
        assert!(empty.opt_on == Some(true));
        assert!(matches!(empty.toggle, None));
        assert!(empty.toggle_off == (Some(Toggle { on: false })));
        let set = parse::<OptBoolFlags>(&vec![
            Str::lit("--heading"),
            Str::lit("--no-flag"),
            Str::lit("--opt-off"),
            Str::lit("--no-opt-on"),
            Str::lit("--toggle=false"),
            Str::lit("--toggle-off"),
        ])?;
        assert!(set.heading == Some(true));
        assert!(set.flag == Some(false));
        assert!(set.opt_off == Some(true));
        assert!(set.opt_on == Some(false));
        assert!(set.toggle == (Some(Toggle { on: false })));
        assert!(set.toggle_off == (Some(Toggle { on: true })));
        let neg = parse::<OptBoolFlags>(&vec![Str::lit("--no-heading"), Str::lit("--no-toggle")])?;
        assert!(neg.heading == Some(false));
        assert!(neg.toggle == (Some(Toggle { on: false })));
        Ok(())
    });
}

/// Exercises count flags paired with explicit negate spellings across all unsigned widths.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CountNegArgs {
    pub(crate) verbose: u8,
    pub(crate) wide: u16,
    pub(crate) detail: u32,
    pub(crate) level: u64,
    pub(crate) silent: bool,
}

#[test]
fn negate_spelling_clears_a_count_flag_instead_of_incrementing_it() {
    rt::testing::check(|| {
        assert_eq!(parse::<CountNegArgs>(&Vec::new())?.verbose, 0);
        assert_eq!(
            parse::<CountNegArgs>(&vec![Str::lit("--quiet")])?.verbose,
            0
        );
        assert_eq!(parse::<CountNegArgs>(&vec![Str::lit("-Q")])?.verbose, 0);
        assert_eq!(
            parse::<CountNegArgs>(&vec![Str::lit("-v"), Str::lit("--quiet")])?.verbose,
            0
        );
        assert_eq!(
            parse::<CountNegArgs>(&vec![Str::lit("-v"), Str::lit("--quiet"), Str::lit("-v")])?
                .verbose,
            1
        );
        assert_eq!(parse::<CountNegArgs>(&vec![Str::lit("-vQv")])?.verbose, 1);
        assert_eq!(
            parse::<CountNegArgs>(&vec![Str::lit("-vvv"), Str::lit("-Q"), Str::lit("-vv")])?
                .verbose,
            2
        );
        let widths = parse::<CountNegArgs>(&vec![
            Str::lit("-ww"),
            Str::lit("-W"),
            Str::lit("-w"),
            Str::lit("-ddd"),
            Str::lit("-D"),
            Str::lit("-ll"),
            Str::lit("--no-log"),
            Str::lit("-l"),
        ])?;
        assert_eq!(widths.wide, 1);
        assert_eq!(widths.detail, 0);
        assert_eq!(widths.level, 1);
        let cleared = parse::<CountNegArgs>(&vec![
            Str::lit("-v"),
            Str::lit("--quiet"),
            Str::lit("--silent"),
        ])?;
        assert_eq!(cleared.verbose, 0);
        assert!(cleared.silent);
        let spec = describe::<CountNegArgs>("cnt");
        let m0 = matches(spec.clone(), &vec![Str::lit("-v"), Str::lit("--quiet")])?;
        assert_eq!(count_hits(&m0, ROOT_CMD, "verbose"), 0);
        assert_eq!(count_u8(&m0, ROOT_CMD, "verbose"), 0);
        assert_eq!(texts(&m0, ROOT_CMD, "verbose").len() as u64, 0);
        assert_eq!(hit_arg_nos(&m0, ROOT_CMD, "verbose").len() as u64, 0);
        assert!(matches!(
            last_of(&m0, ROOT_CMD, &vec![Str::lit("verbose")]),
            None
        ));
        let m1 = matches(
            spec,
            &vec![Str::lit("-v"), Str::lit("--quiet"), Str::lit("-v")],
        )?;
        assert_eq!(count_hits(&m1, ROOT_CMD, "verbose"), 1);
        assert_eq!(count_u16(&m1, ROOT_CMD, "verbose"), 1);
        assert_eq!(count_u32(&m1, ROOT_CMD, "verbose"), 1);
        assert!(texts(&m1, ROOT_CMD, "verbose") == vec![Str::lit("true")]);
        assert!(hit_arg_nos(&m1, ROOT_CMD, "verbose") == vec![3]);
        assert!(last_of(&m1, ROOT_CMD, &vec![Str::lit("verbose")]) == Some(Str::lit("verbose")));
        Ok(())
    });
}

#[test]
fn prescan_distinguishes_negated_count_flags_from_positive_hits_via_public_hit_fields() {
    rt::testing::check(|| {
        let mut s = root(Str::lit("tool"), Str::new());
        let verbose = arg(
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
                    negate: vec![Str::lit("--quiet"), Str::lit("-Q")],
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
        let exclude = arg(
            &mut s,
            ROOT_CMD,
            Str::lit("exclude"),
            Kind::Maybe,
            Attrs {
                role: ArgRole::Option {
                    long: Str::lit("exclude"),
                    short: Str::new(),
                    aliases: Vec::new(),
                    last_wins: false,
                    arity: 1,
                    value_name: Str::new(),
                    default: None,
                },
                opts: ArgOptions {
                    negate: vec![Str::lit("--no-exclude")],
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
        let pos = prescan(&s, &[Str::lit("-v")]);
        assert_eq!(pos.len() as u64, 1);
        assert!(pos[0].arg == verbose);
        assert!(matches!(pos[0].text, None));
        let neg = prescan(&s, &[Str::lit("--quiet")]);
        assert_eq!(neg.len() as u64, 1);
        assert!(neg[0].arg == verbose);
        assert!(neg[0].text == Some(Str::lit("false")));
        assert!(neg[0].text != pos[0].text);
        let short_neg = prescan(&s, &[Str::lit("-Q")]);
        assert_eq!(short_neg.len() as u64, 1);
        assert!(short_neg[0].arg == verbose);
        assert!(short_neg[0].text == Some(Str::lit("false")));
        let seq = prescan(&s, &[Str::lit("-v"), Str::lit("--quiet"), Str::lit("-v")]);
        assert_eq!(seq.len() as u64, 3);
        assert!(matches!(seq[0].text, None));
        assert!(seq[1].text == Some(Str::lit("false")));
        assert!(matches!(seq[2].text, None));
        let opt_neg = prescan(&s, &[Str::lit("--no-exclude")]);
        assert_eq!(opt_neg.len() as u64, 1);
        assert!(opt_neg[0].arg == exclude);
        assert!(matches!(opt_neg[0].text, None));
        let m = matches(
            s.clone(),
            &vec![Str::lit("-v"), Str::lit("--quiet"), Str::lit("-v")],
        )?;
        assert_eq!(m.hits.len() as u64, 3);
        assert!(matches!(m.hits[0].text, None));
        assert!(m.hits[1].text == Some(Str::lit("false")));
        assert!(matches!(m.hits[2].text, None));
        assert_eq!(count_hits(&m, ROOT_CMD, "verbose"), 1);
        assert!(texts(&m, ROOT_CMD, "verbose") == vec![Str::lit("true")]);
        let m_clr = matches(s.clone(), &vec![Str::lit("-v"), Str::lit("--quiet")])?;
        assert_eq!(m_clr.hits.len() as u64, 2);
        assert!(m_clr.hits[1].text == Some(Str::lit("false")));
        assert_eq!(count_hits(&m_clr, ROOT_CMD, "verbose"), 0);
        assert!(texts(&m_clr, ROOT_CMD, "verbose").is_empty());
        let m_opt = matches(
            s,
            &vec![
                Str::lit("--exclude"),
                Str::lit("a"),
                Str::lit("--no-exclude"),
            ],
        )?;
        assert!(texts(&m_opt, ROOT_CMD, "exclude").is_empty());
        assert_eq!(count_hits(&m_opt, ROOT_CMD, "exclude"), 2);
        Ok(())
    });
}
