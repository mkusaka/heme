use super::*;
use crate::ErrorStyle;
use crate::help::HelpLevel;
use crate::value::read_u64;

command! {
Lens "lens" "A file viewer: a positional path, a short option with a default, and a flag." {
path: String = Attrs::positional().help("The file to open"),
depth: u64 = Attrs::option().short("d").help("How deep to expand").default("1"),
no_color: bool = Attrs::flag().help("Print without color"),
}
}

command! {
Grep "grep" "Repeated and optional values: a list of positionals, a repeated option, a maybe." {
pattern: String = Attrs::positional().help("What to look for"),
files: Vec<String> = Attrs::positional().help("Files to search"),
extra: Vec<String> = Attrs::option().short("e").long("regexp").help("Another pattern"),
max_count: Option<u64> = Attrs::option().short("m").help("Stop after this many"),
ignore_case: bool = Attrs::flag().short("i"),
invert: bool = Attrs::flag().short("v"),
}
}

command! {
Signed "signed" "An optional signed value: the shape a `--stale MIN` flag takes at one declaration." {
stale: Option<i64> = Attrs::option().long("stale").help("Minutes a stream may age"),
}
}

command! {
Titled "titled" "An option whose value may be empty: `--title \"\"` is a value given, not a flag." {
title: Option<String> = Attrs::option().long("title").help("A title"),
}
}

/// A value with an implementation of its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Color {
    Auto,
    Always,
    Never,
}

impl Value for Color {
    fn read(texts: &[String]) -> Result<Color, ValueError> {
        match &last(texts)[..] {
            "auto" => Ok(Color::Auto),
            "always" => Ok(Color::Always),
            "never" => Ok(Color::Never),
            t => Err(ValueError::new(t, "auto, always or never")),
        }
    }
    fn choices() -> Vec<String> {
        ["auto", "always", "never"].map(String::from).into()
    }
}
values!(Color);

command! {
Common "common" "Options shared by commands, flattened into whichever command holds them." {
verbose: bool = Attrs::flag().short("v").help("Say more"),
color: Color = Attrs::option().help("When to color output").default("auto"),
}
}

commands! {
Tool "tool" "Subcommands: each variant is one, and its fields are its options." {
Serve "serve" [] "Serve the site" {port: u32 = Attrs::option().short("p").help("Port to listen on").default("8080"),}
Build "build" [] "Build it" {target: String = Attrs::positional().help("What to build"), release: bool = Attrs::flag().help("Optimize"),}
Clean "clean" [] "Remove build output" {}
}
}

flattened! {
App "app" "" {
common: Common,
tool: Tool,
}
}

fn lens(line: &str) -> Checked<Lens> {
    parse(&argv(line))
}
fn grep(line: &str) -> Checked<Grep> {
    parse(&argv(line))
}
fn app(line: &str) -> Checked<App> {
    parse(&argv(line))
}

/// What a command line prints, or `ok`.
fn shown<T: Command>(line: &str) -> String {
    parse::<T>(&argv(line)).map_or_else(|u| u.message, |_| "ok".into())
}
fn lens_error(line: &str) -> String {
    says(parse::<Lens>(&argv(line)))
}
fn grep_error(line: &str) -> String {
    says(parse::<Grep>(&argv(line)))
}
fn app_error(line: &str) -> String {
    says(parse::<App>(&argv(line)))
}
/// The exit code and the message.
fn app_says(line: &str) -> String {
    let u = refused(parse::<App>(&argv(line)));
    format!("{} {}", u.code, u.message)
}

#[test]
fn matches_keeps_the_spec_and_borrows_argv() {
    let args = ["readme"];
    let m = matches(describe::<Lens>("viewer"), &args).unwrap();
    assert!(m.spec.command_name(ROOT) == "viewer");
    assert!(last(&m.texts(ROOT, "path")) == args[0]);
}

#[test]
fn long_short_and_flag() {
    let l = lens("a.txt -d 3 --no-color").unwrap();
    assert!(l.path == "a.txt");
    assert!(l.depth == 3);
    assert!(l.no_color);
}

command! {
#[allow(non_snake_case)]
Paint "paint" "" {
noColor: bool = Attrs::flag(),
}
}

/// The texts a flag reads back as: a bare hit is `"true"`, and a negated hit is `"false"`.
fn flag_text(line: &str) -> String {
    let m = matches(describe::<Paint>("app"), &argv(line)).unwrap();
    m.texts(ROOT, "noColor").join(",")
}

#[test]
fn camelcase_fields_derive_kebab_case_flags_only() {
    assert!(parse::<Paint>(&["--no-color"]).unwrap().noColor);
    let old = says(parse::<Paint>(&["--noColor"]));
    assert!(old == "unexpected argument '--noColor' found");
}

#[test]
fn a_bare_flag_hit_reads_as_true_and_an_empty_value_is_one_value() {
    assert!(flag_text("--no-color") == "true");
}

#[test]
fn default_and_absent_flag() {
    let l = lens("a.txt").unwrap();
    assert!(l.path == "a.txt");
    assert!(l.depth == 1);
    assert!(!l.no_color);
}

/// What a title read back as: `some:TEXT`, `none`, or the usage message.
fn titled(line: &str) -> String {
    match parse::<Titled>(&argv(line)) {
        Ok(t) => t.title.map_or("none".into(), |t| format!("some:{t}")),
        Err(u) => head(&u.message),
    }
}

#[test]
fn an_empty_value_is_a_value_not_an_absent_one() {
    assert!(titled("--title ") == "some:");
    assert!(titled("") == "none");
}

#[test]
fn equals_and_attached_values() {
    let a = lens("--depth=7 a.txt").unwrap();
    let b = lens("-d9 a.txt").unwrap();
    let c = lens("a.txt --depth 4").unwrap();
    assert!(a.depth == 7);
    assert!(b.depth == 9);
    assert!(c.depth == 4);
    assert!(a.path == "a.txt");
}

#[test]
fn double_dash_ends_options() {
    let l = lens("-- --no-color").unwrap();
    assert!(l.path == "--no-color");
    assert!(!l.no_color);
}

#[test]
fn an_extra_operand_after_is_unexpected_not_an_unknown_flag_with_a_tip() {
    assert!(
        shown::<Lens>("-- a.txt --bogus")
            == "error: unexpected argument '--bogus' found\n\nUsage: lens [OPTIONS] <PATH>\n\nFor more information, try '--help'.\n"
    );
    assert!(
        shown::<Lens>("-- a.txt -x")
            == "error: unexpected argument '-x' found\n\nUsage: lens [OPTIONS] <PATH>\n\nFor more information, try '--help'.\n"
    );
    let u = refused(parse::<Lens>(&argv("-- a.txt --bogus")));
    assert!(matches!(u.kind, UsageKind::Error(_)));
}

#[test]
fn clustered_short_flags() {
    let v = grep("-iv x").unwrap();
    assert!(v.ignore_case && v.invert && v.pattern == "x");
}

#[test]
fn missing_required_positional() {
    assert!(lens_error("-d 2") == "the following required arguments were not provided:\n  <PATH>");
}

#[test]
fn unknown_long_option() {
    assert!(lens_error("a.txt --deep 2") == "unexpected argument '--deep' found");
}

#[test]
fn unknown_short_option() {
    assert!(lens_error("a.txt -x") == "unexpected argument '-x' found");
}

#[test]
fn extra_positional() {
    assert!(lens_error("a.txt b.txt") == "unexpected argument 'b.txt' found");
}

#[test]
fn bad_number_names_the_option() {
    assert!(
        lens_error("a.txt -d deep")
            == "invalid value 'deep' for '--depth <DEPTH>': expected a number"
    );
}

#[test]
fn option_without_value() {
    assert!(
        lens_error("a.txt -d") == "a value is required for '--depth <DEPTH>' but none was supplied"
    );
}

#[test]
fn option_given_twice() {
    assert!(
        lens_error("a.txt -d 1 -d 2")
            == "the argument '--depth <DEPTH>' cannot be used multiple times"
    );
}

#[test]
fn flag_with_a_value() {
    assert!(
        lens_error("a.txt --no-color=yes")
            == "unexpected value 'yes' for '--no-color' found; no more were expected"
    );
}

#[test]
fn error_report_text() {
    assert!(
        shown::<Lens>("a.txt -d deep")
            == "error: invalid value 'deep' for '--depth <DEPTH>': expected a number\n\nUsage: lens [OPTIONS] <PATH>\n\nFor more information, try '--help'.\n"
    );
}

#[test]
fn repeated_option_and_positionals() {
    let g = grep("x a b -e y --regexp z c").unwrap();
    assert!(g.files.len() == 3 && g.files[2] == "c" && g.extra.len() == 2 && g.extra[1] == "z");
}

#[test]
fn optional_value() {
    let none = grep("x").unwrap();
    let some = grep("x -m 5").unwrap();
    let absent = none.max_count.is_none();
    let five = some.max_count == Some(5);
    assert!(absent && five && none.files.is_empty());
}

#[test]
fn optional_value_reads_as_a_number() {
    assert!(
        grep_error("x -m lots")
            == "invalid value 'lots' for '--max-count <MAX_COUNT>': expected a number"
    );
}

#[test]
fn an_optional_value_reads_as_a_signed_number() {
    assert!(parse::<Signed>(&["--stale", "-5"]).unwrap().stale == Some(-5));
    assert!(parse::<Signed>(&NONE).unwrap().stale.is_none());
}

#[test]
fn subcommand_with_options() {
    let a = app("-v serve -p 9000").unwrap();
    assert!(
        a.common.verbose && a.tool == Tool::Serve { port: 9000 } && a.common.color == Color::Auto
    );
}

#[test]
fn subcommand_positional_and_flag() {
    let a = app("build site --release --color never").unwrap();
    assert!(
        a.tool
            == Tool::Build {
                target: "site".into(),
                release: true
            }
            && a.common.color == Color::Never
            && !a.common.verbose
    );
}

#[test]
fn unit_subcommand_and_parent_option_after_it() {
    let a = app("clean -v").unwrap();
    assert!(a.tool == Tool::Clean {} && a.common.verbose);
}

#[test]
fn subcommand_default() {
    let a = app("serve").unwrap();
    assert!(a.tool == Tool::Serve { port: 8080 });
}

#[test]
fn missing_subcommand() {
    assert!(app_error("-v") == "'app' requires a subcommand but one was not provided");
}

#[test]
fn custom_value_error() {
    assert!(
        app_error("--color purple clean")
            == "invalid value 'purple' for '--color <COLOR>': expected auto, always or never"
    );
}

#[test]
fn u32_range() {
    assert!(
        app_error("serve -p 4294967296")
            == "invalid value '4294967296' for '--port <PORT>': expected a number at most 4294967295"
    );
}

#[test]
fn option_of_another_subcommand_is_unknown() {
    assert!(app_error("build site -p 1") == "unexpected argument '-p' found");
}

#[test]
fn lens_help() {
    assert!(
        shown::<Lens>("--help")
            == "A file viewer: a positional path, a short option with a default, and a flag.\n\nUsage: lens [OPTIONS] <PATH>\n\nArguments:\n  <PATH>  The file to open\n\nOptions:\n  -d, --depth <DEPTH>  How deep to expand [default: 1]\n      --no-color       Print without color\n  -h, --help           Print help\n"
    );
}

#[test]
fn an_error_before_help_still_reports() {
    assert!(
        shown::<Lens>("-x -h")
            == "error: unexpected argument '-x' found\n\n  tip: to pass '-x' as a value, use '-- -x'\n\nUsage: lens [OPTIONS] <PATH>\n\nFor more information, try '--help'.\n"
    );
    assert!(shown::<Lens>("a.txt -h") == shown::<Lens>("--help"));
}

#[test]
fn app_help() {
    assert!(
        app_says("-h")
            == "0 Usage: app [OPTIONS] <COMMAND>\n\nCommands:\n  serve  Serve the site\n  build  Build it\n  clean  Remove build output\n\nOptions:\n  -v, --verbose        Say more\n      --color <COLOR>  When to color output [default: auto] [possible values: auto, always, never]\n  -h, --help           Print help\n"
    );
}

#[test]
fn subcommand_help() {
    assert!(
        app_says("build --help")
            == "0 Build it\n\nUsage: app build [OPTIONS] <TARGET>\n\nArguments:\n  <TARGET>  What to build\n\nOptions:\n      --release  Optimize\n  -h, --help     Print help\n\nGlobal Options:\n  -v, --verbose        Say more\n      --color <COLOR>  When to color output [default: auto] [possible values: auto, always, never]\n"
    );
}

#[test]
fn grep_help() {
    let u = refused(parse::<Grep>(&["--help"]));
    assert!(u.code == 0);
    assert!(u.usage == "Usage: grep [OPTIONS] <PATTERN> [FILES]...");
    assert!(
        u.message
            == "Repeated and optional values: a list of positionals, a repeated option, a maybe.\n\nUsage: grep [OPTIONS] <PATTERN> [FILES]...\n\nArguments:\n  <PATTERN>   What to look for\n  [FILES]...  Files to search\n\nOptions:\n  -e, --regexp <EXTRA>         Another pattern\n  -m, --max-count <MAX_COUNT>  Stop after this many\n  -i, --ignore-case\n  -v, --invert\n  -h, --help                   Print help\n"
    );
}

/// Numbers with a rule, which Blood has as types: `type Port = u16 where 1 <= self`.
macro_rules! refined {
($($t:ident $base:ty, $self:ident => $rule:expr, $text:literal;)*) => {$(
#[derive(Clone, Copy, PartialEq, Debug)]
struct $t($base);
impl Value for $t {
fn read(texts: &[String]) -> Result<$t, ValueError> {
let $self = <$base>::read(texts)?;
if $rule { Ok($t($self)) } else { Err(ValueError::new(&last(texts), $text)) }
}
}
values!($t);
)*};
}
refined! {
Port u16, port => 1 <= port, "Port (1 <= self)";
Status u16, status => (100..=599).contains(&status), "Status (100 <= self && self <= 599)";
Tally u64, tally => tally >= 1, "Tally (self >= 1)";
}

command! {
Serve "serve" "" {
port: Port = Attrs::option().short("p").help("Port to listen on"),
status: Status = Attrs::option().long("code").help("Status to answer with").default("200"),
}
}

fn serve(line: &str) -> Checked<Serve> {
    parse(&argv(line))
}
fn serve_error(line: &str) -> String {
    says(serve(line))
}

#[test]
fn a_refined_option_checks_its_rule() {
    let s = serve("-p 8080").unwrap();
    assert!(s.port.0 == 8080);
    assert!(s.status.0 == 200);
    assert!(serve("-p 8080 --code 404").unwrap().status.0 == 404);
    assert!(
        serve_error("-p 0") == "invalid value '0' for '--port <PORT>': expected Port (1 <= self)"
    );
    assert!(
        serve_error("-p 8080 --code 700")
            == "invalid value '700' for '--code <STATUS>': expected Status (100 <= self && self <= 599)"
    );
    assert!(
        serve_error("-p 70000")
            == "invalid value '70000' for '--port <PORT>': expected a number at most 65535"
    );
}

command! {
Once "once" "" {
times: Tally = Attrs::positional().help("How many times to run"),
}
}

fn once(line: &str) -> Checked<Once> {
    parse(&argv(line))
}
fn once_error(line: &str) -> String {
    says(once(line))
}

#[test]
fn a_refined_positional_checks_its_rule() {
    let o = once("3").unwrap();
    assert!(o.times.0 == 3);
    assert!(once_error("0") == "invalid value '0' for '<TIMES>': expected Tally (self >= 1)");
    assert!(once_error("x") == "invalid value 'x' for '<TIMES>': expected a number");
}

commands! {
Viewer "viewer" "" {
Browse "" [] "Browse code on a terminal, or drive the viewer used last." {index: Option<String> = Attrs::positional().help("The index or folder to open"), slow: Option<u64> = Attrs::option().short("s").help("Run every motion N times slower"),}
Open "open" [] "Open DEF" {def: String = Attrs::positional().help("The definition"), line: Option<u64> = Attrs::option().short("l").help("Its line N"),}
Note "note" [] "Pin TEXT beside DEF" {def: String = Attrs::positional().help("The definition"), text: String = Attrs::positional().help("The note"), line: Option<u64> = Attrs::option().short("l").help("Its line N"),}
Clear "clear" [] "Remove pointers and notes" {}
}
}

flattened! {
SharedViewer "shared-viewer" "" {
common: Common,
cmd: Viewer,
}
}

fn viewer(line: &str) -> Checked<Viewer> {
    parse_versioned("b2-lens", "", &argv(line))
}
/// The exit code, the usage line and the message.
fn viewer_outcome(line: &str) -> String {
    let u = refused(parse_versioned::<Viewer>("b2-lens", "", &argv(line)));
    let text = if u.code == 0 {
        u.message
    } else {
        head(&u.message)
    };
    format!("{}|{}|{text}", u.code, u.usage)
}

#[test]
fn root_action_bare_and_folders() {
    let bare = viewer("").unwrap();
    assert!(matches!(&bare, Viewer::Browse { index, slow } if !index.is_some() && !slow.is_some()));
    let dot_note = viewer("./note").unwrap();
    assert!(
        matches!(&dot_note, Viewer::Browse { index: Some(value), slow } if value == "./note" && !slow.is_some())
    );
    let folder = viewer("src/main.blood").unwrap();
    assert!(
        matches!(&folder, Viewer::Browse { index: Some(value), slow: _ } if value == "src/main.blood")
    );
    let empty_tok = parse_versioned::<Viewer>("b2-lens", "", &[""]).unwrap();
    assert!(
        matches!(&empty_tok, Viewer::Browse { index: Some(value), slow: _ } if value.is_empty())
    );
}

#[test]
fn root_action_note_subcommand_never_falls_back() {
    assert!(
        viewer_outcome("note")
            == "2|Usage: b2-lens note [OPTIONS] <DEF> <TEXT>|the following required arguments were not provided:\n  <DEF>\n  <TEXT>"
    );
    assert!(
        viewer_outcome("note app.main")
            == "2|Usage: b2-lens note [OPTIONS] <DEF> <TEXT>|the following required arguments were not provided:\n  <TEXT>"
    );
    let valid = viewer("note app.main check -l 7").unwrap();
    assert!(
        matches!(&valid, Viewer::Note { def, text, line: Some(value) } if def == "app.main" && text == "check" && *value == 7)
    );
    assert!(
        viewer_outcome("./first note")
            == "2|Usage: b2-lens [OPTIONS] [INDEX]\n       b2-lens <COMMAND>|unexpected argument 'note' found"
    );
}

#[test]
fn root_action_double_dash_and_options() {
    let literal_note = viewer("-- note").unwrap();
    assert!(
        matches!(&literal_note, Viewer::Browse { index: Some(value), slow } if value == "note" && !slow.is_some())
    );
    let literal_help = viewer("-- --help").unwrap();
    assert!(
        matches!(&literal_help, Viewer::Browse { index: Some(value), slow: _ } if value == "--help")
    );
    let slow_only = viewer("--slow 4").unwrap();
    assert!(
        matches!(&slow_only, Viewer::Browse { index, slow: Some(value) } if !index.is_some() && *value == 4)
    );
    let slow_and_dir = viewer("./note --slow=3").unwrap();
    assert!(
        matches!(&slow_and_dir, Viewer::Browse { index: Some(p), slow: Some(n) } if p == "./note" && *n == 3)
    );
    assert!(
        viewer_outcome("--slow 3 clear")
            == "2|Usage: b2-lens clear|unexpected argument '--slow' found"
    );
    assert!(
        viewer_outcome("-s 3 clear") == "2|Usage: b2-lens clear|unexpected argument '-s' found"
    );
    assert!(
        viewer_outcome("clear --slow 3")
            == "2|Usage: b2-lens clear|unexpected argument '--slow' found"
    );
}

#[test]
fn root_action_help_and_exit_codes() {
    let expected_root_help = "0|Usage: b2-lens [OPTIONS] [INDEX]\n       b2-lens <COMMAND>|Browse code on a terminal, or drive the viewer used last.\n\nUsage: b2-lens [OPTIONS] [INDEX]\n       b2-lens <COMMAND>\n\nCommands:\n  open   Open DEF\n  note   Pin TEXT beside DEF\n  clear  Remove pointers and notes\n\nArguments:\n  [INDEX]  The index or folder to open\n\nOptions:\n  -s, --slow <SLOW>  Run every motion N times slower\n  -h, --help         Print help\n";
    assert!(viewer_outcome("--help") == expected_root_help);
    assert!(viewer_outcome("./note -h") == expected_root_help);
    assert!(viewer_outcome("--slow 2 -h") == expected_root_help);
    assert!(
        viewer_outcome("note --help")
            == "0|Usage: b2-lens note [OPTIONS] <DEF> <TEXT>|Pin TEXT beside DEF\n\nUsage: b2-lens note [OPTIONS] <DEF> <TEXT>\n\nArguments:\n  <DEF>   The definition\n  <TEXT>  The note\n\nOptions:\n  -l, --line <LINE>  Its line N\n  -h, --help         Print help\n"
    );
    assert!(
        viewer_outcome("note --slow 2 app.main check")
            == "2|Usage: b2-lens note [OPTIONS] <DEF> <TEXT>|unexpected argument '--slow' found"
    );
    assert!(
        viewer_outcome("--bogus")
            == "2|Usage: b2-lens [OPTIONS] [INDEX]\n       b2-lens <COMMAND>|unexpected argument '--bogus' found"
    );
    assert!(
        viewer_outcome("note --bogus")
            == "2|Usage: b2-lens note [OPTIONS] <DEF> <TEXT>|unexpected argument '--bogus' found"
    );
}

#[test]
fn root_action_composes_with_shared_options() {
    let on_root = parse_versioned::<SharedViewer>("b2-lens", "", &argv("-v ./note")).unwrap();
    assert!(on_root.common.verbose);
    assert!(matches!(&on_root.cmd, Viewer::Browse { index: Some(value), .. } if value == "./note"));
    let on_sub = parse_versioned::<SharedViewer>("b2-lens", "", &argv("-v clear")).unwrap();
    assert!(on_sub.common.verbose);
    assert!(on_sub.cmd == Viewer::Clear {});
    // SharedViewer's subcommand help lists the genuinely inherited `-v, --verbose` under
    // `Global Options:` and omits the default action's `--slow`, which `note` refuses.
    let note_help = info(parse_versioned::<SharedViewer>(
        "b2-lens",
        "",
        &argv("note --help"),
    ));
    assert!(note_help.contains("Global Options:"));
    assert!(note_help.contains("-v, --verbose"));
    assert!(!note_help.contains("--slow"));
}

#[test]
fn describe_builds_named_spec() {
    let s = describe::<Viewer>("b2-lens");
    assert!(s.cmds[0].name == "b2-lens");
    assert!(s.usage(ROOT) == "Usage: b2-lens [OPTIONS] [INDEX]\n       b2-lens <COMMAND>");
    // Only the root's own options may precede a command; the default action's `--slow` may not.
    let shared = describe::<SharedViewer>("b2-lens");
    assert!(
        shared.usage(ROOT)
            == "Usage: b2-lens [OPTIONS] [INDEX]\n       b2-lens [OPTIONS] <COMMAND>"
    );
    let auto_named = describe::<Viewer>("");
    assert!(auto_named.cmds[0].name == "viewer");
}

command! {
Numbers "numbers" "" {
offset: i64 = Attrs::option().short("n"),
port: u16 = Attrs::option().short("p").default("0"),
tags: Vec<u64> = Attrs::option().short("t"),
label: Option<String> = Attrs::option().short("l"),
}
}

fn numbers_error<const N: usize>(args: [&str; N]) -> String {
    says(parse::<Numbers>(&args))
}

#[test]
fn signed_i64_u16_bounds_vec_u64_and_empty_option_values() {
    let n =
        parse::<Numbers>(&["-n", "-42", "-p", "65535", "-t", "1", "-t", "9", "--label="]).unwrap();
    assert!(n.offset == -42);
    assert!(n.port == 65535);
    assert!(n.tags.len() == 2 && n.tags[0] == 1 && n.tags[1] == 9);
    assert!(n.label.as_deref() == Some(""));
    assert!(
        numbers_error(["-n", "abc"])
            == "invalid value 'abc' for '--offset <OFFSET>': expected a whole number"
    );
    assert!(
        numbers_error(["-n", "9223372036854775808"])
            == "invalid value '9223372036854775808' for '--offset <OFFSET>': expected a number from -9223372036854775808 to 9223372036854775807"
    );
    assert!(
        numbers_error(["-n", "0", "-p", "65536"])
            == "invalid value '65536' for '--port <PORT>': expected a number at most 65535"
    );
    assert!(
        numbers_error(["-n", "0", "-t", "1", "-t", "nope"])
            == "invalid value 'nope' for '--tags <TAGS>': expected a number"
    );
}

#[test]
fn clustered_short_flags_ending_in_a_value_option() {
    let attached = grep("-ivm5 needle").unwrap();
    assert!(attached.ignore_case && attached.invert && attached.pattern == "needle");
    assert!(attached.max_count == Some(5));
    let spaced = grep("-ivm 7 needle").unwrap();
    assert!(spaced.ignore_case && spaced.invert && spaced.pattern == "needle");
    assert!(spaced.max_count == Some(7));
    assert!(
        grep_error("needle -ivm")
            == "a value is required for '--max-count <MAX_COUNT>' but none was supplied"
    );
}

#[test]
fn lone_dash_is_positional_mixed_short_and_long_duplicate_is_refused_and_double_dash_quotes_flags()
{
    let stdin_lens = lens("-").unwrap();
    assert!(stdin_lens.path == "-");
    let lit_help = lens("-- -h").unwrap();
    assert!(lit_help.path == "-h");
    let lit_dash = lens("-- --").unwrap();
    assert!(lit_dash.path == "--");
    assert!(
        lens_error("a.txt -d 1 --depth 2")
            == "the argument '--depth <DEPTH>' cannot be used multiple times"
    );
}

command! {
ToggleSpec "toggle-spec" "" {
hidden: Toggle = Attrs::flag().short("H"),
mode: ColorMode = Attrs::option().default("auto"),
html: bool = Attrs::flag(),
ansi: bool = Attrs::flag(),
color: Vec<ColorMode> = Attrs::option(),
}
}

#[test]
fn toggle_accepts_bare_and_true_false_and_last_of_tracks_flag_order() {
    let a = parse::<ToggleSpec>(&["-H", "--hidden=false", "--color=never", "--color", "always"])
        .unwrap();
    assert!(
        !a.hidden.on
            && a.mode == ColorMode::Auto
            && a.color.len() == 2
            && a.color[1] == ColorMode::Always
    );
    assert!(
        parse::<ToggleSpec>(&["--hidden=false", "--hidden=true", "--mode=never"])
            .unwrap()
            .mode
            == ColorMode::Never
    );
    let bad = says(parse::<ToggleSpec>(&["--hidden=maybe"]));
    assert!(bad == "invalid value 'maybe' for '--hidden': expected true or false");
    let m1 = matches(describe::<ToggleSpec>("t"), &["--html", "--ansi"]).unwrap();
    assert!(m1.last_of(ROOT, &["html", "ansi"]) == Some("ansi"));
    let m2 = matches(describe::<ToggleSpec>("t"), &["--ansi", "--html"]).unwrap();
    assert!(m2.last_of(ROOT, &["html", "ansi"]) == Some("html"));
    assert!(
        matches(describe::<ToggleSpec>("t"), &NONE)
            .unwrap()
            .last_of(ROOT, &["html", "ansi"])
            .is_none()
    );
}

#[test]
fn colormode_reads_as_a_cli_value_kind_choices_last_value_wins_and_the_exact_valueerror() {
    assert!(<ColorMode as Value>::kind() == Kind::One);
    assert!(<ColorMode as Value>::choices() == ["never", "always", "auto"]);
    assert!(read::<ColorMode>(&["never"]).unwrap() == ColorMode::Never);
    assert!(read::<ColorMode>(&["always"]).unwrap() == ColorMode::Always);
    assert!(read::<ColorMode>(&["auto"]).unwrap() == ColorMode::Auto);
    assert!(read::<ColorMode>(&["bogus", "always"]).unwrap() == ColorMode::Always);
    assert!(
        read::<ColorMode>(&["neon"]) == Err(ValueError::new("neon", "one of: never, always, auto"))
    );
    assert!(read::<ColorMode>(&NONE) == Err(ValueError::new("", "one of: never, always, auto")));
    assert!(read::<ColorMode>(&["Auto"]).is_err());
}

command! {
ReplaceCmd "replace-cmd" "" {
max_replacements: u64 = Attrs::option().short("n").last_wins(true).default("0").help("Cap replacements"),
color: ColorMode = Attrs::option().short("c").last_wins(true).default("auto").help("Color mode"),
label: Option<String> = Attrs::option().short("l").last_wins(true),
strict_once: Option<u64> = Attrs::option().short("s"),
find: String = Attrs::positional(),
repl: String = Attrs::positional(),
}
}

command! {
ShadowVersionCmd "shadow-version-cmd" "" {
verbose: bool = Attrs::flag().short("V"),
target: String = Attrs::positional(),
}
}

#[test]
fn versioned_parse_short_circuits_v_and_version_before_required_positionals() {
    let short_u = refused(parse_versioned::<ReplaceCmd>("sd", "sd 1.2.3", &["-V"]));
    assert!(short_u.code == 0 && short_u.message == "sd 1.2.3\n");
    let long_u = refused(parse_versioned::<ReplaceCmd>(
        "sd",
        "sd 1.2.3\n",
        &["only-find", "--version"],
    ));
    assert!(long_u.code == 0 && long_u.message == "sd 1.2.3\n");
    let after_dd =
        parse_versioned::<ReplaceCmd>("sd", "sd 1.2.3", &["--", "-V", "--version"]).unwrap();
    assert!(after_dd.find == "-V" && after_dd.repl == "--version");
    let as_val = parse_versioned::<ReplaceCmd>("sd", "sd 1.2.3", &["-l", "-V", "a", "b"]).unwrap();
    assert!(as_val.label.as_deref() == Some("-V"));
    let help_ver = describe::<ReplaceCmd>("sd")
        .version("sd 1.2.3")
        .help(ROOT, HelpLevel::Long);
    assert!(help_ver.contains("-V, --version") && help_ver.contains("Print version"));
    let help_plain = describe::<ReplaceCmd>("sd").help(ROOT, HelpLevel::Long);
    assert!(!help_plain.contains("--version"));
    let unversioned_err = refused(parse_versioned::<ReplaceCmd>("sd", "", &["-V"])).code;
    assert!(unversioned_err == 2);
    let shadowed = parse_versioned::<ShadowVersionCmd>("sv", "sv 2.0", &["-V", "item"]).unwrap();
    assert!(shadowed.verbose && shadowed.target == "item");
    let shadowed_long = refused(parse_versioned::<ShadowVersionCmd>(
        "sv",
        "sv 2.0",
        &["--version"],
    ));
    assert!(shadowed_long.code == 0 && shadowed_long.message == "sv 2.0\n");
    let shadow_help = describe::<ShadowVersionCmd>("sv")
        .version("sv 2.0")
        .help(ROOT, HelpLevel::Long);
    assert!(!shadow_help.contains("-V, --version") && shadow_help.contains("    --version"));
}

#[test]
fn last_wins_allows_repeated_scalar_options_while_keeping_default_strict_duplicates() {
    let base = parse_versioned::<ReplaceCmd>("sd", "", &["a", "b"]).unwrap();
    assert!(base.max_replacements == 0 && base.color == ColorMode::Auto && base.label.is_none());
    let repeated = parse_versioned::<ReplaceCmd>(
        "sd",
        "",
        &[
            "-n",
            "1",
            "--max-replacements=9",
            "-n5",
            "-c",
            "always",
            "--color=never",
            "-l",
            "first",
            "-l",
            "second",
            "a",
            "b",
        ],
    )
    .unwrap();
    assert!(repeated.max_replacements == 5 && repeated.color == ColorMode::Never);
    assert!(repeated.label.as_deref() == Some("second"));
    let m = matches(
        describe::<ReplaceCmd>("sd"),
        &["-n", "1", "-c", "always", "-n", "2", "a", "b"],
    )
    .unwrap();
    assert!(m.last_of(ROOT, &["max_replacements", "color"]) == Some("max_replacements"));
    let dup_err = says(parse_versioned::<ReplaceCmd>(
        "sd",
        "",
        &["-s", "1", "-s", "2", "a", "b"],
    ));
    assert!(dup_err == "the argument '--strict-once <STRICT_ONCE>' cannot be used multiple times");
}

#[test]
fn spec_find_option_rejects_empty_bare_and_sentinel_spellings_even_with_hand_built_sentinel_aliases()
 {
    let lens = describe::<Lens>("lens");
    assert!(lens.find_option(ROOT, "").is_none());
    assert!(lens.find_option(ROOT, "--").is_none());
    assert!(lens.find_option(ROOT, "-").is_none());
    assert!(lens.find_option(ROOT, "+").is_none());
    assert!(lens.find_option(ROOT, "depth").is_none());
    assert!(describe::<ToggleSpec>("t").find_option(ROOT, "").is_none());
    let mut sentinels = Spec::new("tool", "");
    let bad = sentinels.arg(
        ROOT,
        "bad",
        Kind::Flag,
        Attrs::flag().aliases(&["--", "-", "+"]),
    );
    assert!(sentinels.find_option(ROOT, "").is_none());
    assert!(sentinels.find_option(ROOT, "--").is_none());
    assert!(sentinels.find_option(ROOT, "-").is_none());
    assert!(sentinels.find_option(ROOT, "+").is_none());
    assert!(sentinels.find_option(ROOT, "bad").is_none());
    assert!(sentinels.find_option(ROOT, "--bad") == Some(bad));
}

#[test]
fn spec_find_option_does_not_see_another_command_s_option_with_the_same_spelling() {
    let mut s = Spec::new("tool", "");
    let scan = s.sub(ROOT, "scan", "");
    let root_depth = s.arg(ROOT, "depth", Kind::One, Attrs::option().short("d"));
    let scan_depth = s.arg(scan, "depth", Kind::One, Attrs::option().short("d"));
    let root_only = s.arg(ROOT, "verbose", Kind::Flag, Attrs::flag().short("v"));
    let scan_only = s.arg(scan, "quiet", Kind::Flag, Attrs::flag().short("q"));
    assert!(root_depth != scan_depth);
    assert!(s.find_option(ROOT, "--depth") == Some(root_depth));
    assert!(s.find_option(scan, "--depth") == Some(scan_depth));
    assert!(s.find_option(ROOT, "-d") == Some(root_depth));
    assert!(s.find_option(scan, "-d") == Some(scan_depth));
    assert!(s.find_option(ROOT, "--quiet").is_none());
    assert!(s.find_option(scan, "--verbose").is_none());
    assert!(s.find_option(ROOT, "--verbose") == Some(root_only));
    assert!(s.find_option(scan, "--quiet") == Some(scan_only));
}

#[test]
fn spec_find_option_matches_declared_spellings_only_no_inline_values_clusters_synthesized_negations_inherited_or_built_in_options()
 {
    let mut s = Spec::new("tool", "");
    let scan = s.sub(ROOT, "scan", "");
    let name = s.arg(ROOT, "name", Kind::One, Attrs::option().long("name"));
    s.arg(ROOT, "alpha", Kind::Flag, Attrs::flag().short("a"));
    s.arg(ROOT, "beta", Kind::Flag, Attrs::flag().short("b"));
    let color = s.arg(
        ROOT,
        "color",
        Kind::Flag,
        Attrs::flag().long("color").negatable(true),
    );
    let no_config = s.arg(
        ROOT,
        "no_config",
        Kind::Flag,
        Attrs::flag().long("no-config"),
    );
    let output = s.arg(
        ROOT,
        "output",
        Kind::One,
        Attrs::option().long("output").aliases(&["+o"]),
    );
    let root_only = s.arg(ROOT, "verbose", Kind::Flag, Attrs::flag().long("verbose"));
    s.arg(scan, "child", Kind::Flag, Attrs::flag().long("child"));
    assert!(s.find_option(ROOT, "--name") == Some(name));
    assert!(s.find_option(ROOT, "--name=value").is_none());
    assert!(s.find_option(ROOT, "-ab").is_none());
    assert!(s.find_option(ROOT, "--color") == Some(color));
    assert!(s.find_option(ROOT, "--no-color").is_none());
    assert!(s.find_option(scan, "--verbose").is_none());
    assert!(s.find_option(ROOT, "--verbose") == Some(root_only));
    assert!(s.find_option(ROOT, "--help").is_none());
    assert!(s.find_option(ROOT, "-h").is_none());
    assert!(s.find_option(ROOT, "--no-config") == Some(no_config));
    assert!(s.find_option(ROOT, "+o") == Some(output));
}

#[test]
fn usagekind_distinguishes_help_version_and_errors_and_defaults_to_error() {
    let ver = "sd 1.2.3";
    let help_short = refused(parse_versioned::<ReplaceCmd>("sd", ver, &["-h"]));
    assert!(matches!(help_short.kind, UsageKind::Help(_)) && help_short.code == 0);
    let help_long = refused(parse_versioned::<ReplaceCmd>("sd", ver, &["--help"]));
    assert!(matches!(help_long.kind, UsageKind::Help(_)) && help_long.code == 0);
    let ver_short = refused(parse_versioned::<ReplaceCmd>("sd", ver, &["-V"]));
    assert!(
        matches!(ver_short.kind, UsageKind::Version)
            && ver_short.code == 0
            && ver_short.message == "sd 1.2.3\n"
    );
    let ver_long = refused(parse_versioned::<ReplaceCmd>("sd", ver, &["--version"]));
    assert!(
        matches!(ver_long.kind, UsageKind::Version)
            && ver_long.code == 0
            && ver_long.message == "sd 1.2.3\n"
    );
    let unknown = refused(parse_versioned::<ReplaceCmd>("sd", ver, &["--nope"]));
    assert!(unknown.code == 2 && matches!(unknown.kind, UsageKind::Error(_)));
    let missing = refused(parse_versioned::<ReplaceCmd>("sd", ver, &["only-find"]));
    assert!(missing.code == 2 && matches!(missing.kind, UsageKind::Error(_)));
    let bad_val = refused(parse_versioned::<ReplaceCmd>(
        "sd",
        ver,
        &["-n", "abc", "a", "b"],
    ));
    assert!(bad_val.code == 2 && matches!(bad_val.kind, UsageKind::Error(_)));
    let dup = refused(parse_versioned::<ReplaceCmd>(
        "sd",
        ver,
        &["-s", "1", "-s", "2", "a", "b"],
    ));
    assert!(dup.code == 2 && matches!(dup.kind, UsageKind::Error(_)));
    let defaulted = Usage::refuse("bad");
    assert!(matches!(defaulted.kind, UsageKind::Error(_)));
    // with_version borrows `ver` instead of moving it.
    let s1 = describe::<ReplaceCmd>("sd").version(ver);
    let s2 = describe::<ReplaceCmd>("sd").version(ver);
    assert!(s1.version == ver && s2.version == ver);
}

#[test]
fn with_after_help_appends_root_help_sections_preserves_version_and_skips_subcommands() {
    let base = describe::<ReplaceCmd>("sd").help(ROOT, HelpLevel::Long);
    let empty_after = describe::<ReplaceCmd>("sd")
        .after_help("")
        .help(ROOT, HelpLevel::Long);
    assert!(empty_after == base);
    let notes = "Examples:\n  sd foo bar file.txt\n\nExit codes: 0 ok, 2 error.";
    let with_notes = describe::<ReplaceCmd>("sd")
        .after_help(notes)
        .help(ROOT, HelpLevel::Long);
    assert!(with_notes == format!("{}\n{}\n", base, notes));
    let with_nl = describe::<ReplaceCmd>("sd")
        .after_help(&format!("{}\n", notes))
        .help(ROOT, HelpLevel::Long);
    assert!(with_nl == with_notes);
    let ver_then_after = describe::<ReplaceCmd>("sd")
        .version("sd 1.2.3")
        .after_help(notes);
    let after_then_ver = describe::<ReplaceCmd>("sd")
        .after_help(notes)
        .version("sd 1.2.3");
    assert!(
        ver_then_after.help(ROOT, HelpLevel::Long) == after_then_ver.help(ROOT, HelpLevel::Long)
    );
    assert!(
        ver_then_after
            .help(ROOT, HelpLevel::Long)
            .contains("-V, --version")
    );
    assert!(
        ver_then_after
            .help(ROOT, HelpLevel::Long)
            .ends_with(&format!("\n{}\n", notes))
    );
    let matched_help = refused(matches(ver_then_after, &["--help"]));
    assert!(matches!(matched_help.kind, UsageKind::Help(_)) && matched_help.code == 0);
    assert!(matched_help.message.ends_with(&format!("\n{}\n", notes)));
    let sub_spec = describe::<Viewer>("viewer").after_help(notes);
    assert!(
        sub_spec
            .help(ROOT, HelpLevel::Long)
            .ends_with(&format!("\n{}\n", notes))
    );
    let sub_help = refused(matches(sub_spec, &["open", "--help"]));
    assert!(
        matches!(sub_help.kind, UsageKind::Help(_))
            && sub_help.message.contains("Usage: viewer open")
            && !sub_help.message.contains("Exit codes:")
    );
}

#[test]
fn empty_long_option_name_and_val_never_matches_positionals_or_reports() {
    assert!(lens_error("--=") == "unexpected argument '--=' found");
    assert!(lens_error("--=secret.txt") == "unexpected argument '--=secret.txt' found");
    assert!(lens_error("--==") == "unexpected argument '--==' found");
    assert!(titled("--=foo") == "unexpected argument '--=foo' found");
    assert!(lens("-- --=secret.txt").unwrap().path == "--=secret.txt");
    let n = parse::<Numbers>(&["-n", "0", "-l", "--=foo"]).unwrap();
    assert!(n.label.as_deref() == Some("--=foo"));
}

#[test]
fn long_option_values_with_embedded_empty_values_and_operands() {
    let eq_val = parse::<Numbers>(&["-n", "0", "--label=a=b=c"]).unwrap();
    assert!(eq_val.label.as_deref() == Some("a=b=c"));
    let single_eq = parse::<Numbers>(&["-n", "0", "--label=="]).unwrap();
    assert!(single_eq.label.as_deref() == Some("="));
    assert!(
        lens_error("a.txt --no-color=")
            == "unexpected value '' for '--no-color' found; no more were expected"
    );
    let empty_toggle = says(parse::<ToggleSpec>(&["--hidden="]));
    assert!(empty_toggle == "invalid value '' for '--hidden': expected true or false");
    assert!(titled("--title --") == "some:--");
    let dash_after = lens("-- -").unwrap();
    assert!(dash_after.path == "-");
}

#[test]
fn clustered_short_flags_short_circuit_undeclared_h_and_v_without_breaking_errors_or_values() {
    let ch = refused(parse::<Grep>(&argv("-ih")));
    assert!(
        matches!(ch.kind, UsageKind::Help(_)) && ch.code == 0 && ch.message.contains("Usage: grep")
    );
    assert!(grep_error("-xh") == "unexpected argument '-x' found");
    assert!(
        lens_error("-dh a.txt") == "invalid value 'h' for '--depth <DEPTH>': expected a number"
    );
    let cv = refused(parse_versioned::<Grep>("grep", "grep 9.0", &["-iV"]));
    assert!(matches!(cv.kind, UsageKind::Version) && cv.code == 0 && cv.message == "grep 9.0\n");
    assert!(grep_error("-iV") == "unexpected argument '-V' found");
    let val_v = parse_versioned::<ReplaceCmd>("sd", "sd 1.0", &["-lV", "a", "b"]).unwrap();
    assert!(val_v.label.as_deref() == Some("V"));
    let shadow_vh = refused(parse_versioned::<ShadowVersionCmd>(
        "sv",
        "sv 2.0",
        &["-Vh"],
    ));
    assert!(matches!(shadow_vh.kind, UsageKind::Help(_)) && shadow_vh.code == 0);
    let sub_vh = refused(parse::<App>(&argv("serve -vh")));
    assert!(
        matches!(sub_vh.kind, UsageKind::Help(_))
            && sub_vh.code == 0
            && sub_vh.usage == "Usage: app serve [OPTIONS]"
    );
}

#[test]
fn u16_and_u32_overflow_past_u64_max_report_their_own_max_bounds_and_integer_limits_parse() {
    assert!(
        app_error("serve -p 18446744073709551616")
            == "invalid value '18446744073709551616' for '--port <PORT>': expected a number at most 4294967295"
    );
    assert!(
        app_error("serve -p 99999999999999999999999")
            == "invalid value '99999999999999999999999' for '--port <PORT>': expected a number at most 4294967295"
    );
    assert!(
        numbers_error(["-n", "0", "-p", "18446744073709551616"])
            == "invalid value '18446744073709551616' for '--port <PORT>': expected a number at most 65535"
    );
    assert!(
        numbers_error(["-n", "0", "-p", "99999999999999999999999"])
            == "invalid value '99999999999999999999999' for '--port <PORT>': expected a number at most 65535"
    );
    assert!(
        numbers_error(["-n", ""])
            == "invalid value '' for '--offset <OFFSET>': expected a whole number"
    );
    assert!(
        numbers_error(["-n", "-"])
            == "invalid value '-' for '--offset <OFFSET>': expected a whole number"
    );
    assert!(
        lens_error("a.txt --depth=") == "invalid value '' for '--depth <DEPTH>': expected a number"
    );
    assert!(read_u64("18446744073709551615").unwrap() == u64::MAX);
    assert!(read::<i64>(&["-9223372036854775808"]).unwrap() == i64::MIN);
    assert!(read::<i64>(&["9223372036854775807"]).unwrap() == i64::MAX);
}

command! {
SearchCli "search-cli" "" {
unrestricted: u8 = Attrs::count().short("u").help("Reduce filtering"),
verbose: u64 = Attrs::count().short("v").help("Increase verbosity"),
wide16: u16 = Attrs::count().short("w"),
quiet32: u32 = Attrs::count().short("q"),
ignore_case: bool = Attrs::flag().short("i"),
all_files: bool = Attrs::flag().short("a"),
binary: bool = Attrs::flag().short("b"),
count_only: bool = Attrs::flag().short("c"),
hidden_dot: bool = Attrs::flag().short("."),
nul_sep: bool = Attrs::flag().short("0"),
cafe: bool = Attrs::flag().short("é").long("café").negatable(true).help("Accented toggle"),
threads: u64 = Attrs::option().short("j").last_wins(true).default("1").value_name("NUM").help("Worker threads"),
max_depth: Option<u64> = Attrs::option().short("d").last_wins(true).value_name("DEPTH"),
offset: Option<i64> = Attrs::option().short("n").last_wins(true).value_name("OFF"),
byte_limit: u8 = Attrs::option().short("k").last_wins(true).default("0").value_name("BYTE"),
exclude: Vec<String> = Attrs::option().short("E").value_name("GLOB").help("Exclude glob"),
sep: Option<String> = Attrs::option().short("s").last_wins(true).value_name("TEXT"),
heading: bool = Attrs::flag().short("H").negatable(true).help("Show file heading"),
line_number: bool = Attrs::flag().negatable(true).default("true").help("Show line numbers"),
opt_in: bool = Attrs::flag().default("false").help("Explicit false default"),
color_toggle: Toggle = Attrs::flag().short("T").negatable(true).default("true").help("Toggle pair"),
items: Vec<String> = Attrs::positional().value_name("ITEM"),
}
}

/// A count of at most three.
#[derive(Debug)]
struct RefinedCountCli {
    level: u8,
}

impl Command for RefinedCountCli {
    const NAME: &'static str = "refined-count-cli";
    const ABOUT: &'static str = "";
    fn spec(s: &mut Spec, cmd: CmdId) {
        declare::<u8>(s, cmd, "level", Attrs::count().short("v"));
    }
    fn decode(m: &Matches, cmd: CmdId) -> Checked<RefinedCountCli> {
        let level = m.count_u8(cmd, "level");
        if level <= 3 {
            return Ok(RefinedCountCli { level });
        }
        let text = m.count(cmd, "level").to_string();
        Err(m.invalid(cmd, "level", &text, "Verbosity (self <= 3)", ""))
    }
}

command! {
ShadowHelpShort "shadow-help-short" "" {
human: bool = Attrs::flag().short("h").help("Human readable"),
all: bool = Attrs::flag().short("a").help("All entries"),
}
}

command! {
ShadowHelpBoth "shadow-help-both" "" {
help: bool = Attrs::flag().short("h").help("Custom help flag"),
}
}

commands! {
ShadowRootHelp "shadow-root-help" "" {
Run "" [] "Run" {human: bool = Attrs::flag().short("h").help("Human sizes"), all: bool = Attrs::flag().short("a").help("All"),}
Clear "clear" [] "Clear" {}
}
}

command! {
NegParent "neg-parent" "" {
color: bool = Attrs::flag().negatable(true),
no_cache: bool = Attrs::flag(),
}
}

commands! {
NegSub "neg-sub" "" {
OverrideDirect "override-direct" [] "" {no_color: bool = Attrs::flag(),}
OverrideNeg "override-neg" [] "" {cache: bool = Attrs::flag().negatable(true),}
}
}

flattened! {
NegApp "neg-app" "" {
parent: NegParent,
sub: NegSub,
}
}

command! {
NegPosI64 "neg-pos-i64" "" {
val: i64 = Attrs::positional(),
}
}

commands! {
RootCountEnum "root-count-enum" "" {
Run "" [] "" {unrestricted: u8 = Attrs::count().short("u"), wrap: bool = Attrs::flag().negatable(true),}
Clear "clear" [] "" {}
}
}

#[test]
fn count_flags_support_u8_u16_u32_u64_clusters_saturation_refined_rules_and_fn_derive() {
    let empty = parse::<SearchCli>(&NONE).unwrap();
    assert!(
        empty.unrestricted == 0u8
            && empty.verbose == 0
            && empty.wide16 == 0u16
            && empty.quiet32 == 0u32
    );
    let one = parse::<SearchCli>(&["-u"]).unwrap();
    assert!(one.unrestricted == 1u8);
    let two_cl = parse::<SearchCli>(&["-uu"]).unwrap();
    assert!(two_cl.unrestricted == 2u8);
    let three = parse::<SearchCli>(&["-uuu"]).unwrap();
    assert!(three.unrestricted == 3u8);
    let two_sep = parse::<SearchCli>(&["-u", "-u"]).unwrap();
    assert!(two_sep.unrestricted == 2u8);
    let mixed = parse::<SearchCli>(&[
        "-iuvu",
        "--unrestricted",
        "-vv",
        "-www",
        "-qqqq",
        "-uud0",
        "-uuE*.rs",
        "--",
        "-uuu",
    ])
    .unwrap();
    assert!(mixed.ignore_case && mixed.unrestricted == 7u8 && mixed.verbose == 3);
    assert!(mixed.wide16 == 3u16 && mixed.quiet32 == 4u32);
    assert!(mixed.max_depth == Some(0));
    assert!(mixed.exclude.len() == 1 && mixed.exclude[0] == "*.rs");
    assert!(mixed.items.len() == 1 && mixed.items[0] == "-uuu");
    let many_u = ["-u"; 260];
    let sat = parse::<SearchCli>(&many_u).unwrap();
    assert!(sat.unrestricted == 255u8);
    let big_cluster = format!("-{}", "u".repeat(300));
    assert!(parse::<SearchCli>(&[big_cluster]).unwrap().unrestricted == 255u8);
    let bad_eq = says(parse::<SearchCli>(&["--unrestricted=3"]));
    assert!(
        bad_eq == "unexpected value '3' for '--unrestricted' found; no more were expected"
            && !bad_eq.contains("\n")
    );
    let bad_eq_empty = says(parse::<SearchCli>(&["--unrestricted="]));
    assert!(
        bad_eq_empty == "unexpected value '' for '--unrestricted' found; no more were expected"
    );
    assert!(parse::<RefinedCountCli>(&NONE).unwrap().level == 0);
    assert!(parse::<RefinedCountCli>(&["-vvv"]).unwrap().level == 3);
    let ref_err = says(parse::<RefinedCountCli>(&["-vvvv"]));
    assert!(ref_err == "invalid value '4' for '--level': expected Verbosity (self <= 3)");
    let many_v = ["-v"; 300];
    let ref_sat_err = says(parse::<RefinedCountCli>(&many_v));
    assert!(ref_sat_err == "invalid value '300' for '--level': expected Verbosity (self <= 3)");
    let cross_u = says(parse::<RootCountEnum>(&["-uu", "clear"]));
    assert!(cross_u == "unexpected argument '-u' found");
    let cross_neg = says(parse::<RootCountEnum>(&["--no-wrap", "clear"]));
    assert!(cross_neg == "unexpected argument '--no-wrap' found");
}

#[test]
fn negatable_bool_toggle_pairs_bool_default_false_and_subcommand_precedence() {
    let base = parse::<SearchCli>(&NONE).unwrap();
    assert!(
        !base.heading && base.line_number && !base.opt_in && base.color_toggle.on && !base.cafe
    );
    let off = parse::<SearchCli>(&[
        "--heading",
        "--no-heading",
        "--no-line-number",
        "--no-color-toggle",
        "--café",
        "--no-café",
        "--opt-in",
    ])
    .unwrap();
    assert!(!off.heading && !off.line_number && off.opt_in && !off.color_toggle.on && !off.cafe);
    let on_again = parse::<SearchCli>(&[
        "--no-heading",
        "-H",
        "--no-line-number",
        "--line-number",
        "--no-color-toggle",
        "--color-toggle=true",
        "--no-café",
        "-é",
    ])
    .unwrap();
    assert!(on_again.heading && on_again.line_number && on_again.color_toggle.on && on_again.cafe);
    let off_after_short =
        parse::<SearchCli>(&["-H", "--no-heading", "-T", "--no-color-toggle"]).unwrap();
    assert!(!off_after_short.heading && !off_after_short.color_toggle.on);
    for bad_tok in [
        "--no-heading=true",
        "--no-heading=false",
        "--no-heading=",
        "--no-color-toggle=false",
    ] {
        let msg = says(parse::<SearchCli>(&[bad_tok]));
        assert!(
            msg.starts_with("unexpected value ") && msg.contains("'--no-") && !msg.contains("\n")
        );
    }
    for unknown_no in [
        "--no-",
        "--no-no-heading",
        "--no-ignore-case",
        "--no-threads",
    ] {
        let msg = says(parse::<SearchCli>(&[unknown_no]));
        assert!(msg == format!("unexpected argument '{}' found", unknown_no));
    }
    let lit = parse::<SearchCli>(&["--", "--no-heading"]).unwrap();
    assert!(!lit.heading && lit.items.len() == 1 && lit.items[0] == "--no-heading");
    let m = matches(
        describe::<SearchCli>("rg"),
        &["--ignore-case", "--no-heading"],
    )
    .unwrap();
    assert!(m.last_of(ROOT, &["ignore_case", "heading"]) == Some("heading"));
    let mut exp_spec = Spec::new("exp", "");
    exp_spec.arg(ROOT, "foo", Kind::Flag, Attrs::flag().negatable(true));
    exp_spec.arg(ROOT, "no_foo", Kind::Flag, Attrs::flag());
    let exp_m = matches(exp_spec, &["--foo", "--no-foo"]).unwrap();
    assert!(
        last(&exp_m.texts(ROOT, "foo")) == "true" && last(&exp_m.texts(ROOT, "no_foo")) == "true"
    );
    let sub1 = parse::<NegApp>(&["--color", "override-direct", "--no-color"]).unwrap();
    assert!(sub1.parent.color && sub1.sub == NegSub::OverrideDirect { no_color: true });
    let sub2 = parse::<NegApp>(&["override-neg", "--cache", "--no-cache"]).unwrap();
    assert!(!sub2.parent.no_cache && sub2.sub == NegSub::OverrideNeg { cache: false });
}

#[test]
fn value_name_u8_value_impl_and_last_wins_rejecting_earlier_invalid_values() {
    let h = describe::<SearchCli>("rg").help(ROOT, HelpLevel::Long);
    assert!(h.contains("-j, --threads <NUM>") && h.contains("[default: 1]"));
    assert!(h.contains("-E, --exclude <GLOB>") && h.contains("[ITEM]..."));
    assert!(h.contains("-H, --[no-]heading") && h.contains("    --[no-]line-number"));
    assert!(h.contains("-é, --[no-]café"));
    let miss_j = says(parse::<SearchCli>(&["-j"]));
    assert!(miss_j == "a value is required for '--threads <NUM>' but none was supplied");
    assert!(parse::<SearchCli>(&["-k", "0"]).unwrap().byte_limit == 0u8);
    assert!(parse::<SearchCli>(&["-k", "255"]).unwrap().byte_limit == 255u8);
    assert!(parse::<SearchCli>(&["-k", "+42"]).unwrap().byte_limit == 42u8);
    assert!(parse::<SearchCli>(&["-k", "+255"]).unwrap().byte_limit == 255u8);
    let u8_over = says(parse::<SearchCli>(&["-k", "256"]));
    assert!(
        u8_over == "invalid value '256' for '--byte-limit <BYTE>': expected a number at most 255"
    );
    let u8_huge = says(parse::<SearchCli>(&["-k", "99999999999999999999999"]));
    assert!(
        u8_huge
            == "invalid value '99999999999999999999999' for '--byte-limit <BYTE>': expected a number at most 255"
    );
    let u8_neg = says(parse::<SearchCli>(&["-k", "-1"]));
    assert!(u8_neg == "invalid value '-1' for '--byte-limit <BYTE>': expected a number");
    let lw_bad_u = says(parse::<SearchCli>(&["-j", "abc", "-j", "4"]));
    assert!(lw_bad_u == "invalid value 'abc' for '--threads <NUM>': expected a number");
    let lw_over_u = says(parse::<SearchCli>(&[
        "-d",
        "99999999999999999999999",
        "-d",
        "2",
    ]));
    assert!(
        lw_over_u
            == "invalid value '99999999999999999999999' for '--max-depth <DEPTH>': expected a number at most 18446744073709551615"
    );
    let lw_bad_i = says(parse::<SearchCli>(&["-n", "oops", "-n", "-5"]));
    assert!(lw_bad_i == "invalid value 'oops' for '--offset <OFF>': expected a whole number");
    let lw_bad_c = says(parse_versioned::<ReplaceCmd>(
        "sd",
        "",
        &["-c", "never", "-c", "purple", "a", "b"],
    ));
    assert!(
        lw_bad_c
            == "invalid value 'purple' for '--color <COLOR>': expected one of: never, always, auto"
    );
}

#[test]
fn hostile_argv_torture_clusters_equals_double_dash_lone_dash_negatives_overflow_leading_help_version()
 {
    let cl = parse::<SearchCli>(&[
        "-abc",
        "-j8",
        "-d0",
        "-E*.rs",
        "-asVal",
        "-.",
        "-0",
        "--sep=",
        "--sep=a=b",
        "-",
    ])
    .unwrap();
    assert!(cl.all_files && cl.binary && cl.count_only && cl.hidden_dot && cl.nul_sep);
    assert!(cl.threads == 8 && cl.max_depth == Some(0));
    assert!(cl.exclude.len() == 1 && cl.exclude[0] == "*.rs");
    assert!(cl.sep.as_deref() == Some("a=b"));
    assert!(cl.items.len() == 1 && cl.items[0] == "-");
    let empty_eq = parse::<SearchCli>(&["--sep="]).unwrap();
    assert!(empty_eq.sep.as_deref() == Some(""));
    let empty_sp = parse::<SearchCli>(&["--sep", ""]).unwrap();
    assert!(empty_sp.sep.as_deref() == Some(""));
    let empty_pos = parse::<SearchCli>(&[""]).unwrap();
    assert!(empty_pos.items.len() == 1 && empty_pos.items[0].is_empty());
    // Attached short `=` is part of the value (POSIX/clap), not a delimiter.
    let eq_attach = parse::<SearchCli>(&["-E=foo"]).unwrap();
    assert!(eq_attach.exclude.len() == 1 && eq_attach.exclude[0] == "=foo");
    let j_eq = says(parse::<SearchCli>(&["-j=8"]));
    assert!(j_eq == "invalid value '=8' for '--threads <NUM>': expected a number");
    // End-of-options quotes -V, --version, -h, --help, -, --, -5, and unknown flags.
    let dd = parse_versioned::<SearchCli>(
        "rg",
        "rg 1.0",
        &[
            "--",
            "-V",
            "--version",
            "-h",
            "--help",
            "-",
            "--",
            "-5",
            "--bogus",
        ],
    )
    .unwrap();
    assert!(
        dd.items.len() == 8
            && dd.items[0] == "-V"
            && dd.items[3] == "--help"
            && dd.items[4] == "-"
            && dd.items[6] == "-5"
    );
    // Negative numbers as option values vs flags vs positional after `--`.
    assert!(parse::<SearchCli>(&["-n", "-5"]).unwrap().offset == Some(-5));
    assert!(parse::<SearchCli>(&["--offset=-5"]).unwrap().offset == Some(-5));
    assert!(parse::<SearchCli>(&["-an-5"]).unwrap().offset == Some(-5));
    let neg_flag = says(parse::<SearchCli>(&["-5"]));
    assert!(neg_flag == "unexpected argument '-5' found");
    let neg_u64 = says(parse::<SearchCli>(&["-j", "-5"]));
    assert!(neg_u64 == "invalid value '-5' for '--threads <NUM>': expected a number");
    assert!(parse::<NegPosI64>(&["--", "-5"]).unwrap().val == -5);
    // Leading `+` and overflow on u64 option.
    assert!(parse::<SearchCli>(&["-j", "+12"]).unwrap().threads == 12);
    assert!(parse::<SearchCli>(&["-j", "+0"]).unwrap().threads == 0);
    assert!(
        parse::<SearchCli>(&["--threads=+18446744073709551615"])
            .unwrap()
            .threads
            == u64::MAX
    );
    let ov_u64 = says(parse::<SearchCli>(&["-j", "99999999999999999999999"]));
    assert!(
        ov_u64
            == "invalid value '99999999999999999999999' for '--threads <NUM>': expected a number at most 18446744073709551615"
    );
    let bad_pp = says(parse::<SearchCli>(&["-j", "++1"]));
    assert!(bad_pp == "invalid value '++1' for '--threads <NUM>': expected a number");
    // Malformed dash tokens and single-line errors (never dumping full --help).
    for weird in ["---", "---foo", "-=", "-=bar", "--=", "--=x"] {
        let u = refused(parse::<SearchCli>(&[weird]));
        assert!(
            u.code == 2 && matches!(u.kind, UsageKind::Error(_)) && !u.message.contains("Options:")
        );
        let rendered = u.message;
        assert!(!rendered.contains("Reduce filtering") && !rendered.contains("Options:"));
    }
    // --help/-h/--version/-V short-circuit alongside trailing separate bad flags and deferred bad
    // values, while keeping left-to-right error-before-help and option-value consumption.
    for help_line in [
        "--help --bogus",
        "-h -Z",
        "-uuh",
        "-hV",
        "-j notanumber --help",
        "-j 99999999999999999999999 -h",
    ] {
        let u = refused(parse_versioned::<SearchCli>(
            "rg",
            "rg 1.0",
            &argv(help_line),
        ));
        assert!(u.code == 0 && matches!(u.kind, UsageKind::Help(_)));
    }
    for ver_line in [
        "--version --bogus",
        "-V -Z",
        "-uuV",
        "-Vh",
        "-j notanumber --version",
    ] {
        let u = refused(parse_versioned::<SearchCli>(
            "rg",
            "rg 1.0",
            &argv(ver_line),
        ));
        assert!(u.code == 0 && matches!(u.kind, UsageKind::Version) && u.message == "rg 1.0\n");
    }
    let sub_h = refused(parse::<App>(&argv("--color purple serve --help")));
    assert!(
        sub_h.code == 0
            && matches!(sub_h.kind, UsageKind::Help(_))
            && sub_h.usage == "Usage: app serve [OPTIONS]"
    );
    // `--help=val` and `--version=val` report unexpected value instead of unknown option.
    let heq = says(parse_versioned::<SearchCli>(
        "rg",
        "rg 1.0",
        &["--help=true"],
    ));
    assert!(heq == "unexpected value 'true' for '--help' found; no more were expected");
    let veq = says(parse_versioned::<SearchCli>(
        "rg",
        "rg 1.0",
        &["--version=false"],
    ));
    assert!(veq == "unexpected value 'false' for '--version' found; no more were expected");
    let veq_unver = says(parse_versioned::<SearchCli>("rg", "", &["--version=false"]));
    assert!(veq_unver == "unexpected argument '--version' found");
    // `-s` consumes flag-like tokens verbatim without toggling `--` or triggering help/version.
    for val in ["-h", "--help", "-V", "--version", "--", "-"] {
        let got = parse_versioned::<SearchCli>("rg", "rg 1.0", &["-s", val]).unwrap();
        assert!(got.sep.as_deref() == Some(val));
    }
}

#[test]
fn shadowing_h_and_help_stays_consistent_between_standalone_clustered_and_help_output() {
    let sh = parse::<ShadowHelpShort>(&["-h"]).unwrap();
    assert!(sh.human && !sh.all);
    let cl = parse::<ShadowHelpShort>(&["-ah"]).unwrap();
    assert!(cl.human && cl.all);
    let long_h = refused(parse::<ShadowHelpShort>(&["--help"]));
    assert!(long_h.code == 0 && matches!(long_h.kind, UsageKind::Help(_)));
    assert!(
        long_h.message.contains("-h, --human")
            && long_h.message.contains("    --help")
            && !long_h.message.contains("-h, --help")
    );
    assert!(parse::<ShadowHelpBoth>(&["-h"]).unwrap().help);
    assert!(parse::<ShadowHelpBoth>(&["--help"]).unwrap().help);
    let both_h = describe::<ShadowHelpBoth>("tool").help(ROOT, HelpLevel::Long);
    let first = both_h.find("-h, --help").unwrap();
    assert!(!both_h[first + 10..].contains("-h, --help"));
}

#[test]
fn a_root_action_field_shadowing_h_keeps_parsing_it_as_the_field_and_drops_the_duplicate_help_row()
{
    let parsed = parse_versioned::<ShadowRootHelp>("rs", "", &["-ah"]).unwrap();
    assert!(
        parsed
            == ShadowRootHelp::Run {
                human: true,
                all: true
            }
    );
    let help = describe::<ShadowRootHelp>("rs").help(ROOT, HelpLevel::Long);
    assert!(
        help == "Run\n\nUsage: rs [OPTIONS] [COMMAND]\n\nCommands:\n  clear  Clear\n\nOptions:\n  -h, --human  Human sizes\n  -a, --all    All\n      --help   Print help\n"
    );
}

#[test]
fn a_manual_bool_or_toggle_default_must_be_true_or_false_not_any_other_text() {
    let bad_flag = Attrs::flag().default("0");
    let mut spec = Spec::new("tool", "");
    spec.arg(ROOT, "flag", Kind::Flag, bad_flag);
    let m = matches(spec, &NONE).unwrap();
    let flag_bad = expected(bool::read(&m.texts(ROOT, "flag")));
    assert!(flag_bad == "true or false");
    let bad_toggle = Attrs::flag().default("nope");
    let mut tspec = Spec::new("tool", "");
    tspec.arg(ROOT, "toggle", Kind::Toggle, bad_toggle);
    let tm = matches(tspec, &NONE).unwrap();
    let toggle_bad = expected(Toggle::read(&tm.texts(ROOT, "toggle")));
    assert!(toggle_bad == "true or false");
    // "true" / "false" keep their meaning and an absent flag is false.
    let yes = read::<bool>(&["true"]).unwrap();
    let no = read::<bool>(&["false"]).unwrap();
    let none = read::<bool>(&NONE).unwrap();
    assert!(yes && !no && !none);
}

command! {
OperandCli "operand-cli" "" {
unified: bool = Attrs::flag().short("u"),
first: RawOperand = Attrs::positional(),
second: Option<RawOperand> = Attrs::positional(),
rest: Vec<RawOperand> = Attrs::positional(),
}
}

command! {
BjqLikeCli "bjq-like-cli" "" {
raw_output: bool = Attrs::flag().short("r"),
arg: Vec<(String, String)> = Attrs::option().arity(2).value_name("NAME VALUE").help("Set string variable"),
argjson: Vec<(String, String)> = Attrs::option().value_name("NAME JSON").help("Set JSON variable").arity(2),
override_pair: Option<(String, String)> = Attrs::option().arity(2).last_wins(true).value_name("K V"),
triples: Vec<Vec<String>> = Attrs::option().arity(3).value_name("A B C"),
one_triple: Option<Vec<String>> = Attrs::option().arity(3),
files: Vec<RawOperand> = Attrs::positional(),
}
}

command! {
ReqPairCli "req-pair-cli" "" {
pair: (String, String) = Attrs::option().arity(2).value_name("KEY VAL"),
}
}

#[test]
fn derived_cli_rawoperand_preserves_after_double_dash_for_required_optional_and_repeated_positionals()
 {
    let parsed = parse::<OperandCli>(&["-u", "-", "--", "-", "-u", "tail"]).unwrap();
    assert!(parsed.unified);
    assert!(
        parsed.first
            == RawOperand {
                path: os("-"),
                after_double_dash: false
            }
    );
    assert!(parsed.first.is_stdin());
    assert!(
        parsed.second
            == Some(RawOperand {
                path: os("-"),
                after_double_dash: true
            })
    );
    assert!(!parsed.second.unwrap().is_stdin());
    assert!(parsed.rest.len() == 2);
    assert!(
        parsed.rest[0]
            == RawOperand {
                path: os("-u"),
                after_double_dash: true
            }
    );
    assert!(
        parsed.rest[1]
            == RawOperand {
                path: os("tail"),
                after_double_dash: true
            }
    );
    let only_one = parse::<OperandCli>(&["--", "-"]).unwrap();
    assert!(!only_one.unified);
    assert!(
        only_one.first
            == RawOperand {
                path: os("-"),
                after_double_dash: true
            }
    );
    assert!(!only_one.first.is_stdin());
    assert!(only_one.second.is_none());
    assert!(only_one.rest.is_empty());
}

#[test]
fn derived_multi_arity_options_parse_pairs_auto_inferred_pairs_last_wins_triples_and_rawoperand_together()
 {
    let spec = describe::<BjqLikeCli>("bjq");
    let help_text = spec.help(ROOT, HelpLevel::Long);
    assert!(help_text.contains("--arg <NAME> <VALUE>"));
    assert!(help_text.contains("--argjson <NAME> <JSON>"));
    assert!(help_text.contains("--triples <A> <B> <C>"));
    let c = parse_versioned::<BjqLikeCli>(
        "bjq",
        "",
        &[
            "-r",
            "--arg",
            "x",
            "-1",
            "--arg",
            "y",
            "two",
            "--argjson",
            "cfg",
            "{\"ok\":true}",
            "--override-pair",
            "a",
            "1",
            "--override-pair",
            "b",
            "2",
            "--triples",
            "p",
            "q",
            "r",
            "--triples",
            "s",
            "t",
            "u",
            "--one-triple",
            "1",
            "2",
            "3",
            "-",
            "--",
            "-",
            "--arg",
        ],
    )
    .unwrap();
    assert!(c.raw_output);
    assert!(
        c.arg.len() == 2
            && c.arg[0].0 == "x"
            && c.arg[0].1 == "-1"
            && c.arg[1].0 == "y"
            && c.arg[1].1 == "two"
    );
    assert!(c.argjson.len() == 1 && c.argjson[0].0 == "cfg" && c.argjson[0].1 == "{\"ok\":true}");
    assert!(c.override_pair == Some(("b".into(), "2".into())));
    assert!(c.triples == [["p", "q", "r"], ["s", "t", "u"]]);
    assert!(c.one_triple == Some(vec!["1".into(), "2".into(), "3".into()]));
    assert!(c.files.len() == 3);
    assert!(c.files[0].is_stdin());
    assert!(
        c.files[1]
            == RawOperand {
                path: os("-"),
                after_double_dash: true
            }
            && !c.files[1].is_stdin()
    );
    assert!(
        c.files[2]
            == RawOperand {
                path: os("--arg"),
                after_double_dash: true
            }
    );
    let req = parse::<ReqPairCli>(&["--pair", "k", "v"]).unwrap();
    assert!(req.pair.0 == "k" && req.pair.1 == "v");
    let req_miss = says(parse::<ReqPairCli>(&NONE));
    assert!(
        req_miss == "the following required arguments were not provided:\n  --pair <KEY> <VAL>"
    );
    let req_short = says(parse::<ReqPairCli>(&["--pair", "only"]));
    assert!(req_short == "2 values are required for '--pair <KEY> <VAL>' but only 1 was supplied");
}

#[test]
fn cli_report_needs_only_stdio_and_writes_help_to_stdout_an_error_to_stderr() {
    let page = Usage {
        message: "Help text".into(),
        usage: "Usage: x".into(),
        code: 0,
        kind: UsageKind::Help(HelpLevel::Short),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert!(page.write(&mut out, &mut err) == 0);
    assert!(out == b"Help text" && err.is_empty());
    let refused = refused(matches(Spec::new("x", ""), &["--bogus"]));
    assert!(refused.write(&mut out, &mut err) == 2);
    assert!(out == b"Help text");
    assert!(err == b"error: unexpected argument '--bogus' found\n\nUsage: x\n\nFor more information, try '--help'.\n");
}

command! {
CtEnvDemo "ct-env-demo" "" {
port: u64 = Attrs::option().short("p").env("DEMO_PORT").default("3000").help("Port to listen on"),
}
}

/// Runs a program that prints its port, with these variables.
fn demo_outcome(args: &[&str], env: &[(&str, &str)]) -> (u8, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let s = describe::<CtEnvDemo>("demo").version("1.2.3");
    let parsed = matches_env(s, args, env).and_then(|m| CtEnvDemo::decode(&m, ROOT));
    let code = match parsed {
        Ok(demo) => {
            out = format!("port={}\n", demo.port).into_bytes();
            0
        }
        Err(u) => u.write(&mut out, &mut err),
    };
    let text = |b| String::from_utf8(b).unwrap();
    (code, text(out), text(err))
}

#[test]
fn cli_run_as_and_cli_try_parse_env_as_work_without_std_sys_process_honor_version_and_load_env_fallbacks()
 {
    assert!(demo_outcome(&["--version"], &[]) == (0, "1.2.3\n".into(), String::new()));
    let (code, _, err) = demo_outcome(&["--bogus"], &[]);
    assert!(code == 2 && err.contains("Usage: demo "));
    let env = [("DEMO_PORT", "8080")];
    assert!(demo_outcome(&[], &env) == (0, "port=8080\n".into(), String::new()));
    assert!(demo_outcome(&["--port", "9090"], &env) == (0, "port=9090\n".into(), String::new()));
}

command! {
Aliased "aliased" "An option, a multi-alias option and a negatable flag with aliases: help renders every long" {
path: String = Attrs::option().aliases(&["file"]).help("What to read"),
depth: Option<u64> = Attrs::option().short("d").aliases(&["max-depth", "md"]).help("How deep"),
page: bool = Attrs::flag().aliases(&["pager"]).negatable(true).help("Page it"),
}
}

command! {
AliasRoles "alias-roles" "Aliases on a flag, a `cli.Toggle`, a count, a list and a `last_wins` option." {
silent: bool = Attrs::flag().aliases(&["quiet"]).help("Say nothing"),
show_hidden: Toggle = Attrs::flag().aliases(&["hidden"]).help("Show hidden entries"),
job: u8 = Attrs::count().aliases(&["jobs"]).help("Parallel jobs"),
tags: Vec<String> = Attrs::option().aliases(&["tag"]).help("Tag to add"),
label: Option<String> = Attrs::option().aliases(&["lbl"]).last_wins(true).help("The label"),
}
}

commands! {
Remote "remote" "Subcommands entered by alias, each with its own options and positionals." {
Get "get" ["info", "show"] "Show one" {key: String = Attrs::positional().help("The key"), line: Option<u64> = Attrs::option().short("l").aliases(&["line-number"]).help("Line N"),}
Delete "delete" ["del"] "Remove one" {key: String = Attrs::positional().help("The key"),}
}
}

command! {
Loud "loud" "" {
verbose: bool = Attrs::flag().short("v").aliases(&["verb"]).help("Say more"),
}
}

flattened! {
RemoteCli "remote-cli" "A parent option beside those subcommands: its alias matches after the subcommand too." {
verbose: Loud,
cmd: Remote,
}
}

fn aliased(line: &str) -> Checked<Aliased> {
    parse(&argv(line))
}
fn aliased_error(line: &str) -> String {
    says(parse::<Aliased>(&argv(line)))
}

#[test]
fn an_option_alias_parses_spaced_and_with_equals_like_its_primary() {
    let spaced = aliased("--file /data").unwrap();
    let equals = aliased("--file=/data").unwrap();
    let primary = aliased("--path /data").unwrap();
    assert!(spaced.path == "/data");
    assert!(equals.path == "/data");
    assert!(primary.path == "/data");
}

#[test]
fn a_multi_alias_option_and_its_primary_are_one_argument() {
    let second = aliased("--path p --depth 2").unwrap();
    let third = aliased("--path p --max-depth 3").unwrap();
    let fourth = aliased("--path p --md 4").unwrap();
    let fifth = aliased("--path p --md=5").unwrap();
    assert!(second.depth == Some(2));
    assert!(third.depth == Some(3));
    assert!(fourth.depth == Some(4));
    assert!(fifth.depth == Some(5));
    assert!(
        aliased_error("--path p --depth 1 --max-depth 2")
            == "the argument '--depth <DEPTH>' cannot be used multiple times"
    );
    assert!(
        aliased_error("--path p --md deep")
            == "invalid value 'deep' for '--depth <DEPTH>': expected a number"
    );
}

#[test]
fn a_negatable_flag_answers_on_its_alias_and_on_that_alias_s_no_form() {
    let on = aliased("--path p --page").unwrap();
    let alias_on = aliased("--path p --pager").unwrap();
    let off = aliased("--path p --no-page").unwrap();
    let alias_off = aliased("--path p --no-pager").unwrap();
    assert!(on.page);
    assert!(alias_on.page);
    assert!(!off.page);
    assert!(!alias_off.page);
    assert!(aliased_error("--path p --no-path") == "unexpected argument '--no-path' found");
}

#[test]
fn help_lists_every_alias_while_usage_errors_and_duplicates_keep_the_primary() {
    assert!(
        shown::<Aliased>("--help")
            == "An option, a multi-alias option and a negatable flag with aliases: help renders every long\n\nUsage: aliased [OPTIONS] --path <PATH>\n\nOptions:\n      --path, --file <PATH>               What to read\n  -d, --depth, --max-depth, --md <DEPTH>  How deep\n      --[no-]page, --[no-]pager           Page it\n  -h, --help                              Print help\n"
    );
}

#[test]
fn flags_toggles_counts_lists_and_last_wins_all_answer_to_their_aliases() {
    let quiet = parse::<AliasRoles>(&["--quiet", "--hidden=false"]).unwrap();
    assert!(quiet.silent);
    assert!(!quiet.show_hidden.on);
    let counted = parse::<AliasRoles>(&["--job", "--jobs", "--jobs"]).unwrap();
    assert!(counted.job == 3u8);
    let listed = parse::<AliasRoles>(&["--tag", "a", "--tag", "b"]).unwrap();
    assert!(listed.tags.len() == 2 && listed.tags[1] == "b");
    let last = parse::<AliasRoles>(&["--label", "first", "--lbl", "second"]).unwrap();
    assert!(last.label.as_deref() == Some("second"));
    let back = parse::<AliasRoles>(&["--lbl", "first", "--label", "second"]).unwrap();
    assert!(back.label.as_deref() == Some("second"));
    let valued = says(parse::<AliasRoles>(&["--quiet=yes"]));
    assert!(valued == "unexpected value 'yes' for '--quiet' found; no more were expected");
}

#[test]
fn a_subcommand_alias_enters_the_same_command_with_its_options() {
    let by_name = parse_versioned::<Remote>("remote", "", &["get", "app.main", "-l", "3"]).unwrap();
    let by_alias =
        parse_versioned::<Remote>("remote", "", &["info", "app.main", "-l", "3"]).unwrap();
    let bare_alias = parse_versioned::<Remote>("remote", "", &["info", "app.main"]).unwrap();
    let by_second =
        parse_versioned::<Remote>("remote", "", &["show", "app.main", "--line-number", "3"])
            .unwrap();
    let removed = parse_versioned::<Remote>("remote", "", &["del", "app.main"]).unwrap();
    assert!(
        matches!(&by_name, Remote::Get { key, line: Some(value) } if key == "app.main" && *value == 3)
    );
    assert!(
        matches!(&by_alias, Remote::Get { key, line: Some(value) } if key == "app.main" && *value == 3)
    );
    assert!(
        matches!(&bare_alias, Remote::Get { key, line } if key == "app.main" && !line.is_some())
    );
    assert!(
        matches!(&by_second, Remote::Get { key, line: Some(value) } if key == "app.main" && *value == 3)
    );
    assert!(matches!(&removed, Remote::Delete { key } if key == "app.main"));
    let unknown = says(parse_versioned::<Remote>("remote", "", &["nope"]));
    assert!(unknown == "unrecognized subcommand 'nope'");
    let after =
        parse_versioned::<RemoteCli>("remote", "", &["info", "app.main", "--verb"]).unwrap();
    let before = parse_versioned::<RemoteCli>("remote", "", &["-v", "get", "k"]).unwrap();
    assert!(after.verbose.verbose);
    assert!(before.verbose.verbose);
}

#[test]
fn help_lists_every_subcommand_alias() {
    let s = describe::<Remote>("remote");
    assert!(
        s.help(ROOT, HelpLevel::Long)
            == "Subcommands entered by alias, each with its own options and positionals.\n\nUsage: remote <COMMAND>\n\nCommands:\n  get, info, show  Show one\n  delete, del      Remove one\n\nOptions:\n  -h, --help  Print help\n"
    );
}

command! {
ExactAliasCmd "exact-alias-cmd" "Exact-token aliases (`+i`, `-safe`, `-mode`) derived via `@cli.Command`." {
interactive: bool = Attrs::flag().short("i").aliases(&["+i"]).prescan(true).help("Interactive"),
safe: bool = Attrs::flag().aliases(&["-safe"]).negatable(true).prescan(true).help("Safe mode"),
silent: bool = Attrs::flag().short("s").help("Silent"),
mode: Option<String> = Attrs::option().aliases(&["-mode"]).help("Run mode"),
items: Vec<String> = Attrs::positional().help("Items"),
}
}

#[test]
fn derive_command_accepts_exact_token_i_and_safe_aliases_end_to_end() {
    let parsed =
        parse::<ExactAliasCmd>(&["+i", "-safe", "-mode", "fast", "--", "+i", "-safe"]).unwrap();
    assert!(parsed.interactive && parsed.safe && !parsed.silent);
    assert!(parsed.mode.as_deref() == Some("fast"));
    assert!(parsed.items == ["+i", "-safe"]);
}

commands! {
DefaultPlusAliasCmd "default-plus-alias-cmd" "" {
Run "" [] "Run default" {interactive: bool = Attrs::flag().aliases(&["+i"]).help("Interactive"), verbose: bool = Attrs::flag().aliases(&["+v"]).help("Verbose"), foo_flag: bool = Attrs::flag().aliases(&["foo"]).help("Foo flag"), item: Option<String> = Attrs::positional().help("Item"),}
Insert "insert" ["+i", "foo"] "Insert" {}
}
}

#[test]
fn derived_named_subcommand_i_alias_beats_default_action_i_flag_alias() {
    let sub = parse::<DefaultPlusAliasCmd>(&["+i"]).unwrap();
    assert!(sub == DefaultPlusAliasCmd::Insert {});
    let bare = parse::<DefaultPlusAliasCmd>(&["foo"]).unwrap();
    assert!(bare == DefaultPlusAliasCmd::Insert {});
    let long_foo = parse::<DefaultPlusAliasCmd>(&["--foo"]).unwrap();
    assert!(
        matches!(&long_foo, DefaultPlusAliasCmd::Run { interactive, verbose, foo_flag, item } if !interactive && !verbose && *foo_flag && !item.is_some())
    );
    let ok_plus = parse::<DefaultPlusAliasCmd>(&["+v"]).unwrap();
    assert!(
        matches!(&ok_plus, DefaultPlusAliasCmd::Run { interactive, verbose, foo_flag, item } if !interactive && *verbose && !foo_flag && !item.is_some())
    );
    let after_pos = parse::<DefaultPlusAliasCmd>(&["note", "+i"]).unwrap();
    assert!(
        matches!(&after_pos, DefaultPlusAliasCmd::Run { interactive, verbose, foo_flag, item } if *interactive && !verbose && !foo_flag && item.as_deref() == Some("note"))
    );
}

command! {
ShadowAliasCmd "shadow-alias-cmd" "Fields whose `alias` takes over the builtin long names: `--help` and `--version` set these" {
guide: bool = Attrs::flag().aliases(&["help"]).help("Show the guide"),
build: bool = Attrs::flag().aliases(&["version"]).help("Show the build"),
target: String = Attrs::positional(),
}
}

#[test]
fn an_alias_shadowing_help_and_version_parses_as_its_field_while_h_and_v_still_stop() {
    let parsed =
        parse_versioned::<ShadowAliasCmd>("sh", "sh 3.0", &["--help", "--version", "x"]).unwrap();
    assert!(parsed.guide && parsed.build && parsed.target == "x");
    let short_help = refused(parse_versioned::<ShadowAliasCmd>("sh", "sh 3.0", &["-h"]));
    assert!(short_help.code == 0 && matches!(short_help.kind, UsageKind::Help(_)));
    let short_version = refused(parse_versioned::<ShadowAliasCmd>("sh", "sh 3.0", &["-V"]));
    assert!(
        matches!(short_version.kind, UsageKind::Version) && short_version.message == "sh 3.0\n"
    );
}

#[test]
fn help_lists_one_row_per_shadowed_builtin_naming_only_the_unshadowed_short_flag() {
    let h = describe::<ShadowAliasCmd>("sh")
        .version("sh 3.0")
        .help(ROOT, HelpLevel::Long);
    assert!(
        h == "Fields whose `alias` takes over the builtin long names: `--help` and `--version` set these\n\nUsage: sh [OPTIONS] <TARGET>\n\nArguments:\n  <TARGET>\n\nOptions:\n      --guide, --help     Show the guide\n      --build, --version  Show the build\n  -h                      Print help\n  -V                      Print version\n"
    );
    assert!(h.matches("Print help").count() == 1 && h.matches("Print version").count() == 1);
}

command! {
LongAliasCmd "long-alias-cmd" "An explicit `long` beside an `alias`: both names reach the one option, and the primary name" {
value: Option<String> = Attrs::option().long("custom").aliases(&["alt"]).help("A custom value"),
}
}

#[test]
fn an_explicit_long_and_an_alias_are_one_option_in_parsing_usage_help_and_errors() {
    let custom = parse_versioned::<LongAliasCmd>("la", "", &["--custom", "a"]).unwrap();
    let alt = parse_versioned::<LongAliasCmd>("la", "", &["--alt=b"]).unwrap();
    assert!(custom.value.as_deref() == Some("a"));
    assert!(alt.value.as_deref() == Some("b"));
    let s = describe::<LongAliasCmd>("la");
    assert!(s.usage(ROOT) == "Usage: la [OPTIONS]");
    assert!(
        s.help(ROOT, HelpLevel::Long)
            == "An explicit `long` beside an `alias`: both names reach the one option, and the primary name\n\nUsage: la [OPTIONS]\n\nOptions:\n      --custom, --alt <VALUE>  A custom value\n  -h, --help                   Print help\n"
    );
    let twice = says(parse_versioned::<LongAliasCmd>(
        "la",
        "",
        &["--custom", "a", "--alt", "b"],
    ));
    assert!(twice == "the argument '--custom <VALUE>' cannot be used multiple times");
    let kebab = says(parse_versioned::<LongAliasCmd>("la", "", &["--value", "a"]));
    assert!(kebab == "unexpected argument '--value' found");
}

#[test]
fn help_aligns_columns_by_display_width_not_bytes_for_non_ascii_aliases_and_commands() {
    let mut s = Spec::new("u", "");
    s.arg(
        ROOT,
        "wide",
        Kind::Flag,
        Attrs::flag().aliases(&["\u{5bbd}\u{5ea6}"]).help("Wide"),
    );
    s.arg(ROOT, "page", Kind::Flag, Attrs::flag().help("Page"));
    assert!(
        s.help(ROOT, HelpLevel::Long)
            == "Usage: u [OPTIONS]\n\nOptions:\n      --wide, --\u{5bbd}\u{5ea6}  Wide\n      --page          Page\n  -h, --help          Print help\n"
    );
    let mut t = Spec::new("u", "");
    let one = t.sub_aliased(ROOT, "one", &["\u{4e00}"], "First");
    t.sub(ROOT, "second", "Second");
    assert!(t.find_child(ROOT, "one") == Some(one));
    assert!(
        t.help(ROOT, HelpLevel::Long)
            == "Usage: u <COMMAND>\n\nCommands:\n  one, \u{4e00}  First\n  second   Second\n\nOptions:\n  -h, --help  Print help\n"
    );
}

#[test]
fn a_subcommand_alias_with_help_shows_the_primary_usage_and_the_command_s_own_options() {
    let info_help = refused(parse_versioned::<Remote>("remote", "", &["info", "--help"]));
    assert!(info_help.code == 0 && matches!(info_help.kind, UsageKind::Help(_)));
    assert!(
        info_help.message
            == "Show one\n\nUsage: remote get [OPTIONS] <KEY>\n\nArguments:\n  <KEY>  The key\n\nOptions:\n  -l, --line, --line-number <LINE>  Line N\n  -h, --help                        Print help\n"
    );
    let dash = refused(parse_versioned::<Remote>("remote", "", &["show", "-h"]));
    assert!(dash.message == info_help.message);
}

#[test]
fn cli_show_tailors_its_help_hint_when_help_or_both_h_and_help_are_shadowed() {
    let only_long = refused(parse_versioned::<ShadowAliasCmd>("sh", "", &["--nope"])).message;
    assert!(
        only_long
            == "error: unexpected argument '--nope' found\n\n  tip: to pass '--nope' as a value, use '-- --nope'\n\nUsage: sh [OPTIONS] <TARGET>\n\nFor more information, try '-h'.\n"
    );
    let both = refused(parse_versioned::<ShadowHelpBoth>("shb", "", &["--nope"])).message;
    assert!(both == "error: unexpected argument '--nope' found\n\nUsage: shb [OPTIONS]\n");
}

command! {
ShadowExactHelpCmd "shadow-exact-help-cmd" "" {
guide: bool = Attrs::flag().aliases(&["--help"]).help("Show the guide"),
build: bool = Attrs::flag().aliases(&["--version"]).help("Show the build"),
}
}

command! {
ShadowExactHelpBothCmd "shadow-exact-help-both-cmd" "" {
guide: bool = Attrs::flag().aliases(&["--help", "-h"]).help("Show the guide"),
build: bool = Attrs::flag().aliases(&["--version", "-V"]).help("Show the build"),
}
}

command! {
ShadowExactHelpSplitCmd "shadow-exact-help-split-cmd" "" {
guide: bool = Attrs::flag().aliases(&["--help"]).help("Show the guide"),
human: bool = Attrs::flag().aliases(&["-h"]).help("Human readable"),
}
}

#[test]
fn exact_token_aliases_suppress_shadowed_builtin_help_version_rows_and_error_hints() {
    // Long-only exact aliases `--help` and `--version` leave `-h` and `-V` builtins and hint `-h`.
    let parsed =
        parse_versioned::<ShadowExactHelpCmd>("ex", "ex 1.0", &["--help", "--version"]).unwrap();
    assert!(parsed.guide && parsed.build);
    let h_long = describe::<ShadowExactHelpCmd>("ex")
        .version("ex 1.0")
        .help(ROOT, HelpLevel::Long);
    assert!(
        h_long
            == "Usage: ex [OPTIONS]\n\nOptions:\n      --guide, --help     Show the guide\n      --build, --version  Show the build\n  -h                      Print help\n  -V                      Print version\n"
    );
    let err_long = refused(parse_versioned::<ShadowExactHelpCmd>("ex", "", &["--nope"])).message;
    assert!(
        err_long
            == "error: unexpected argument '--nope' found\n\nUsage: ex [OPTIONS]\n\nFor more information, try '-h'.\n"
    );
    // Both `--help` and `-h` (and `--version` and `-V`) claimed as exact aliases on one field.
    assert!(
        parse_versioned::<ShadowExactHelpBothCmd>("shb", "", &["--help"])
            .unwrap()
            .guide
    );
    assert!(
        parse_versioned::<ShadowExactHelpBothCmd>("shb", "", &["-h"])
            .unwrap()
            .guide
    );
    assert!(
        parse_versioned::<ShadowExactHelpBothCmd>("shb", "shb 1.0", &["--version"])
            .unwrap()
            .build
    );
    assert!(
        parse_versioned::<ShadowExactHelpBothCmd>("shb", "shb 1.0", &["-V"])
            .unwrap()
            .build
    );
    let h_both = describe::<ShadowExactHelpBothCmd>("shb")
        .version("shb 1.0")
        .help(ROOT, HelpLevel::Long);
    assert!(!h_both.contains("Print help") && !h_both.contains("Print version"));
    let err_both = refused(parse_versioned::<ShadowExactHelpBothCmd>(
        "shb",
        "",
        &["--nope"],
    ))
    .message;
    assert!(err_both == "error: unexpected argument '--nope' found\n\nUsage: shb [OPTIONS]\n");
    // `--help` and `-h` claimed on separate fields and passed together.
    let split = parse_versioned::<ShadowExactHelpSplitCmd>("shs", "", &["--help", "-h"]).unwrap();
    assert!(split.guide && split.human);
    let h_split = describe::<ShadowExactHelpSplitCmd>("shs").help(ROOT, HelpLevel::Long);
    assert!(!h_split.contains("Print help"));
    let err_split = refused(parse_versioned::<ShadowExactHelpSplitCmd>(
        "shs",
        "",
        &["--nope"],
    ))
    .message;
    assert!(err_split == "error: unexpected argument '--nope' found\n\nUsage: shs [OPTIONS]\n");
    // Short-only exact aliases `-h` and `-V` leave `    --help` and `    --version` and hint `--help`.
    let mut sh_only = Spec::new("so", "");
    sh_only.arg(
        ROOT,
        "human",
        Kind::Flag,
        Attrs::flag().aliases(&["-h"]).help("Human."),
    );
    sh_only.arg(
        ROOT,
        "ver",
        Kind::Flag,
        Attrs::flag().aliases(&["-V"]).help("Ver."),
    );
    let sh_spec = sh_only.version("so 1.0");
    let h_short = sh_spec.help(ROOT, HelpLevel::Long);
    assert!(!h_short.contains("-h, --help") && h_short.contains("      --help       Print help\n"));
    assert!(
        !h_short.contains("-V, --version")
            && h_short.contains("      --version    Print version\n")
    );
    let err_short = refused(matches(sh_spec, &["--nope"])).message;
    assert!(
        err_short
            == "error: unexpected argument '--nope' found\n\nUsage: so [OPTIONS]\n\nFor more information, try '--help'.\n"
    );
    // Parent `--help` + child `-h`, and root `-h` + chained default `--help`.
    let mut pc = Spec::new("p", "");
    pc.arg(
        ROOT,
        "guide",
        Kind::Flag,
        Attrs::flag().aliases(&["--help"]).help("Guide."),
    );
    let run = pc.sub(ROOT, "run", "Run.");
    pc.arg(
        run,
        "human",
        Kind::Flag,
        Attrs::flag().aliases(&["-h"]).help("Human."),
    );
    assert!(!pc.help(run, HelpLevel::Long).contains("Print help"));
    let err_pc = refused(matches(pc, &["run", "--nope"])).message;
    assert!(err_pc == "error: unexpected argument '--nope' found\n\nUsage: p run [OPTIONS]\n");
    let mut ch = Spec::new("c", "");
    let mid = ch.default_sub(ROOT, "Mid.");
    let leaf = ch.default_sub(mid, "Leaf.");
    ch.arg(
        leaf,
        "guide",
        Kind::Flag,
        Attrs::flag().aliases(&["--help"]).help("Guide."),
    );
    let h_ch = ch.help(ROOT, HelpLevel::Long);
    assert!(h_ch.contains("      --guide, --help  Guide.\n"));
    assert!(!h_ch.contains("-h, --help") && h_ch.contains("  -h                   Print help\n"));
    let err_ch = refused(matches(ch, &["--nope"])).message;
    assert!(
        err_ch
            == "error: unexpected argument '--nope' found\n\nUsage: c [OPTIONS]\n\nFor more information, try '-h'.\n"
    );
}

command! {
#[allow(non_snake_case)]
Acronyms "acronyms" "Acronym-aware kebab names: `enableHTTP` is `--enable-http`, never `--enable-h-t-t-p`." {
enableHTTP: bool = Attrs::flag(),
}
}

#[test]
fn derived_long_names_are_acronym_aware() {
    assert!(parse::<Acronyms>(&["--enable-http"]).unwrap().enableHTTP);
    let old = says(parse::<Acronyms>(&["--enableHTTP"]));
    assert!(old == "unexpected argument '--enableHTTP' found");
}

command! {
Presence "presence" "A tri-state presence flag: `.None` omitted, `.Some(true)` given (`explicit_*` booleans retired)." {
heading: Option<bool> = Attrs::flag(),
}
}

#[test]
fn a_derived_option_bool_field_tells_omitted_from_given() {
    assert!(parse::<Presence>(&NONE).unwrap().heading.is_none());
    assert!(parse::<Presence>(&["--heading"]).unwrap().heading == Some(true));
}

command! {
RawFiles "raw-files" "Lossless positional operands through the generic `Value` impls." {
files: Vec<RawOperand> = Attrs::positional(),
}
}

#[test]
fn a_derived_vec_cli_rawoperand_positional_keeps_stdin_apart_from_a_file_named() {
    let given = parse::<RawFiles>(&["a.txt", "-"]).unwrap();
    assert!(given.files.len() == 2);
    assert!(!given.files[0].is_stdin() && given.files[1].is_stdin());
    let literal = parse::<RawFiles>(&["--", "-"]).unwrap();
    assert!(literal.files[0].path == b"-");
    // The generic Value impl cannot see argv provenance; cli.internal.raw_operands (what the Phase 2
    // RawOperand derive shape calls) keeps `--` apart.
    let m = matches(describe::<RawFiles>("raw"), &["--", "-"]).unwrap();
    let ops = m.raw_operands(ROOT, "files");
    assert!(ops.len() == 1 && ops[0].after_double_dash && !ops[0].is_stdin());
}

/// A flag whose `expand` includes a cluster-mate that takes a value: `-pa val` must give `-a`
/// its `val` first.
fn cluster_spec() -> Spec {
    let mut s = Spec::new("sh", "");
    s.arg(
        ROOT,
        "pretty",
        Kind::Flag,
        Attrs::flag().short("p").expand(&["--color=always", "-n"]),
    );
    s.arg(ROOT, "all", Kind::One, Attrs::option().short("a"));
    s.arg(ROOT, "color", Kind::Maybe, Attrs::option().long("color"));
    s.arg(ROOT, "number", Kind::Flag, Attrs::flag().short("n"));
    s
}

#[test]
fn pa_val_gives_a_its_value_before_p_s_expansion_runs() {
    let m = matches(cluster_spec(), &["-pa", "val"]).unwrap();
    assert!(m.texts(ROOT, "all") == ["val"]);
    assert!(m.texts(ROOT, "color") == ["always"]);
    assert!(m.count(ROOT, "number") == 1);
    assert!(m.count(ROOT, "pretty") == 1);
}

/// A flag that expands to itself.
fn self_expand() -> Spec {
    let mut s = Spec::new("loop", "");
    s.arg(
        ROOT,
        "pre",
        Kind::Flag,
        Attrs::flag().short("p").expand(&["-p"]),
    );
    s
}

#[test]
fn a_self_expanding_argument_stops_on_its_expansion_budget() {
    let msg = says(matches(self_expand(), &["-p"]));
    assert!(msg.contains("budget") && msg.contains("expand"));
}

/// Two flags that expand to each other.
fn mutual_expand() -> Spec {
    let mut s = Spec::new("loop", "");
    s.arg(
        ROOT,
        "ping",
        Kind::Flag,
        Attrs::flag().short("p").expand(&["-q"]),
    );
    s.arg(
        ROOT,
        "pong",
        Kind::Flag,
        Attrs::flag().short("q").expand(&["-p"]),
    );
    s
}

#[test]
fn mutually_expanding_arguments_stop_on_the_same_budget() {
    let msg = says(matches(mutual_expand(), &["-p"]));
    assert!(msg.contains("budget"));
}

/// A configuration scan: `-C/--config` is a prescan flag negatable by `-N`, `-e/--exclude`
/// takes a value, `--verify` uses `default_missing`, `--pair/-p` is 2-arity, and `program`
/// is a `trailing_var_arg` positional.
fn scan_spec() -> Spec {
    let mut s = Spec::new("tool", "");
    s.arg(
        ROOT,
        "config",
        Kind::Flag,
        Attrs::flag()
            .short("C")
            .long("config")
            .negatable(true)
            .prescan(true)
            .negate(&["-N"]),
    );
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
    s.arg(
        ROOT,
        "verify",
        Kind::Maybe,
        Attrs::option()
            .long("verify")
            .prescan(true)
            .default_missing("auto"),
    );
    s.arg(
        ROOT,
        "pair",
        Kind::Maybe,
        Attrs::option().short("p").long("pair").arity(2),
    );
    s.arg(
        ROOT,
        "program",
        Kind::Many,
        Attrs::positional().trailing_var_arg(true),
    );
    s
}

#[test]
fn prescan_reads_n_as_a_negate_spelling_and_e_s_value_as_its_word() {
    let hits = scan_spec().prescan(&["-Ne", "--no-config"]);
    assert!(hits.len() == 2);
    assert!(hits[0].text.as_deref() == Some("false"));
    assert!(hits[1].text.as_deref() == Some("--no-config"));
}

#[test]
fn prescan_never_spends_a_default_missing_flag_on_the_next_word() {
    let hits = scan_spec().prescan(&["--verify", "--no-config"]);
    assert!(hits.len() == 2);
    assert!(hits[0].text.as_deref() == Some("auto"));
}

#[test]
fn prescan_steps_over_a_multi_arity_value_inline_or_not() {
    // --pair=a --no-config: one value inline, one word after it, so --no-config is pair's.
    assert!(scan_spec().prescan(&["--pair=a", "--no-config"]).is_empty());
    // -pa --no-config: the same through a short cluster.
    assert!(scan_spec().prescan(&["-pa", "--no-config"]).is_empty());
    // No inline value: both words are --pair's.
    assert!(
        scan_spec()
            .prescan(&["--pair", "a", "--no-config"])
            .is_empty()
    );
}

#[test]
fn next_value_words_bytes_derives_each_option_s_arity_from_the_spec() {
    assert!(scan_spec().next_value_words(b"--exclude") == 1);
    assert!(scan_spec().next_value_words(b"-e") == 1);
    assert!(scan_spec().next_value_words(b"-ex") == 0);
    assert!(scan_spec().next_value_words(b"--exclude=x") == 0);
    assert!(scan_spec().next_value_words(b"--pair") == 2);
    assert!(scan_spec().next_value_words(b"-p") == 2);
    assert!(scan_spec().next_value_words(b"--pair=a") == 1);
    assert!(scan_spec().next_value_words(b"-pa") == 1);
    assert!(scan_spec().next_value_words(b"--verify") == 0);
    assert!(scan_spec().next_value_words(b"-C") == 0);
    assert!(scan_spec().next_value_words(b"-Ce") == 1);
    assert!(scan_spec().next_value_words(b"--config") == 0);
    assert!(scan_spec().next_value_words(b"--no-exclude") == 0);
    assert!(scan_spec().next_value_words(b"--bogus") == 0);
    assert!(scan_spec().next_value_words(b"--") == 0);
    assert!(scan_spec().next_value_words(b"-") == 0);
    assert!(scan_spec().next_value_words(b"file.txt") == 0);
}

#[test]
fn trailing_var_arg_stops_the_prescan_at_the_first_operand() {
    assert!(scan_spec().prescan(&["file.txt", "--no-config"]).is_empty());
    // A flag before the operand is still prescanned.
    assert!(
        scan_spec()
            .prescan(&["-C", "file.txt", "--no-config"])
            .len()
            == 1
    );
}

#[test]
fn a_negated_value_option_prescans_as_a_reset_not_as_a_false_value() {
    let hits = scan_spec().prescan(&["--no-exclude"]);
    assert!(hits.len() == 1);
    assert!(hits[0].text.is_none());
}

/// Two short flags, one of them outside ASCII, so a cluster is cut at character boundaries.
fn unicode_cluster_spec() -> Spec {
    let mut s = Spec::new("sh", "");
    s.arg(
        ROOT,
        "eacute",
        Kind::Flag,
        Attrs::flag().short("é").prescan(true),
    );
    s.arg(
        ROOT,
        "plain",
        Kind::Flag,
        Attrs::flag().short("x").prescan(true),
    );
    s
}

#[test]
fn one_classifier_reads_a_long_token_s_name_and_inline_value_for_both_readers() {
    // The split is at the first `=`, so the value keeps every later `=` (and any dashes).
    let scanned = scan_spec().prescan(&["--exclude=--config=a=b"]);
    assert!(scanned.len() == 1);
    assert!(scanned[0].text.as_deref() == Some("--config=a=b"));
    let m = matches(scan_spec(), &["--exclude=--config=a=b"]).unwrap();
    assert!(m.texts(ROOT, "exclude") == ["--config=a=b"]);
}

#[test]
fn one_classifier_cuts_a_short_cluster_at_character_boundaries_for_both_readers() {
    // `-éx` is two units: a byte cut would read a broken first unit and lose `-x`.
    let scanned = unicode_cluster_spec().prescan(&["-éx"]);
    assert!(scanned.len() == 2);
    assert!(unicode_cluster_spec().find_arg(ROOT, "eacute") == Some(scanned[0].arg));
    assert!(unicode_cluster_spec().find_arg(ROOT, "plain") == Some(scanned[1].arg));
    let m = matches(unicode_cluster_spec(), &["-éx"]).unwrap();
    assert!(m.count(ROOT, "eacute") == 1);
    assert!(m.count(ROOT, "plain") == 1);
}

#[test]
fn one_classifier_reads_and_a_lone_the_same_way_in_both_readers() {
    // `--` ends options for the matcher and ends the pre-scan.
    assert!(scan_spec().prescan(&["--", "--no-config"]).is_empty());
    assert!(
        matches(scan_spec(), &["--", "--no-config"])
            .unwrap()
            .texts(ROOT, "program")
            == ["--no-config"]
    );
    // `-` is a word, not a short cluster: an operand to both readers, never a flag.
    assert!(scan_spec().prescan(&["-"]).is_empty());
    assert!(matches(scan_spec(), &["-"]).unwrap().texts(ROOT, "program") == ["-"]);
}

#[test]
fn a_prescan_flag_inside_a_short_cluster_records_no_value_as_the_matcher_reads_it() {
    // `-Ce x`: `-C` is a flag, so `e` is the next unit, not `-C`'s text; `x` is `-e`'s word.
    let hits = scan_spec().prescan(&["-Ce", "x"]);
    assert!(hits.len() == 2);
    assert!(scan_spec().find_arg(ROOT, "config") == Some(hits[0].arg) && hits[0].text.is_none());
    assert!(hits[1].text.as_deref() == Some("x"));
    let m = matches(scan_spec(), &["-Ce", "x"]).unwrap();
    assert!(m.count(ROOT, "config") == 1);
    assert!(m.texts(ROOT, "exclude") == ["x"]);
}

#[test]
fn both_readers_give_a_short_cluster_s_attached_value_to_its_value_option() {
    let hits = scan_spec().prescan(&["-eval"]);
    assert!(hits.len() == 1 && hits[0].text.as_deref() == Some("val"));
    assert!(
        matches(scan_spec(), &["-eval"])
            .unwrap()
            .texts(ROOT, "exclude")
            == ["val"]
    );
    // `-Cpa b`: `-p` carries `a` inline and spends one more word.
    let m = matches(scan_spec(), &["-Cpa", "b"]).unwrap();
    assert!(m.groups(ROOT, "pair") == [["a", "b"]]);
    assert!(scan_spec().next_value_words(b"-Cpa") == 1);
    // The prescan steps the same cluster and still sees the trailing --no-config.
    let clustered: Vec<Hit> = scan_spec().prescan(&["-Cpa", "b", "--no-config"]);
    assert!(clustered.len() == 2);
    assert!(
        scan_spec().find_arg(ROOT, "config") == Some(clustered[0].arg)
            && clustered[0].text.is_none()
    );
    assert!(
        scan_spec().find_arg(ROOT, "config") == Some(clustered[1].arg)
            && clustered[1].text.as_deref() == Some("false")
    );
}

#[test]
fn both_readers_read_no_flag_and_a_negate_spelling_as_the_off_state() {
    let hits = scan_spec().prescan(&["--no-config", "-N"]);
    assert!(hits.len() == 2);
    assert!(hits[0].text.as_deref() == Some("false"));
    assert!(hits[1].text.as_deref() == Some("false"));
    assert!(
        matches(scan_spec(), &["--no-config"])
            .unwrap()
            .texts(ROOT, "config")
            == ["false"]
    );
    assert!(matches(scan_spec(), &["-N"]).unwrap().texts(ROOT, "config") == ["false"]);
}

#[test]
fn the_built_in_h_keeps_reading_its_cluster_in_both_readers() {
    // `-hC`: `-h` asks for help and `-C` is still a hit, never an unknown unit ending the scan.
    let hits = scan_spec().prescan(&["-hC"]);
    assert!(hits.len() == 1 && scan_spec().find_arg(ROOT, "config") == Some(hits[0].arg));
}

#[test]
fn dashdash_completions_spends_its_shell_word_in_the_pre_scan_as_in_the_matcher() {
    // `bash` is the shell, not the trailing operand that would stop the scan.
    let hits = scan_spec().prescan(&["--completions", "bash", "--no-config"]);
    assert!(hits.len() == 1 && hits[0].text.as_deref() == Some("false"));
    assert!(scan_spec().next_value_words(b"--completions") == 1);
}

/// A `trailing_var_arg` positional that takes hyphen values, beside a prescan flag and a
/// `--proxy` flag expanding to the value option `--exclude`.
fn hyphen_scan_spec() -> Spec {
    let mut s = Spec::new("run", "");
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
        "proxy",
        Kind::Flag,
        Attrs::flag().long("proxy").expand(&["--exclude"]),
    );
    s.arg(
        ROOT,
        "exclude",
        Kind::Maybe,
        Attrs::option().long("exclude"),
    );
    s.arg(
        ROOT,
        "program",
        Kind::Many,
        Attrs::positional()
            .trailing_var_arg(true)
            .allow_hyphen_values(true),
    );
    s
}

#[test]
fn a_hyphen_operand_fills_a_trailing_var_arg_positional_and_stops_both_readers() {
    // `-x` names no option, so it is the program's first word and every later word is its.
    assert!(
        hyphen_scan_spec()
            .prescan(&["-x", "--no-config"])
            .is_empty()
    );
    assert!(
        matches(hyphen_scan_spec(), &["-x", "--no-config"])
            .unwrap()
            .texts(ROOT, "program")
            == ["-x", "--no-config"]
    );
    // A declared flag before it is still a flag to both.
    assert!(
        hyphen_scan_spec()
            .prescan(&["-C", "-x", "--no-config"])
            .len()
            == 1
    );
    let m = matches(hyphen_scan_spec(), &["-C", "-x", "--no-config"]).unwrap();
    assert!(m.count(ROOT, "config") == 1);
    assert!(m.texts(ROOT, "program") == ["-x", "--no-config"]);
}

#[test]
fn dashdash_ends_options_for_the_matcher_and_the_pre_scan_alike() {
    assert!(
        hyphen_scan_spec()
            .prescan(&["-C", "--", "--no-config"])
            .len()
            == 1
    );
    let m = matches(hyphen_scan_spec(), &["-C", "--", "--no-config"]).unwrap();
    assert!(m.texts(ROOT, "program") == ["--no-config"]);
}

#[test]
fn a_flag_s_expansion_takes_its_value_before_a_hyphen_operand_in_both_readers() {
    // `--proxy` expands to `--exclude`, whose value is `-7`, so `--no-config` is still an option.
    let hits = hyphen_scan_spec().prescan(&["--proxy", "-7", "--no-config"]);
    assert!(hits.len() == 1 && hits[0].text.as_deref() == Some("false"));
    let m = matches(hyphen_scan_spec(), &["--proxy", "-7", "--no-config"]).unwrap();
    assert!(m.texts(ROOT, "exclude") == ["-7"]);
    assert!(m.texts(ROOT, "config") == ["false"]);
    assert!(m.texts(ROOT, "program").is_empty());
}

/// A short flag expanding to `--no-config` beside a value option it can share a cluster with.
fn deferred_scan_spec() -> Spec {
    let mut s = Spec::new("defer", "");
    s.arg(
        ROOT,
        "config",
        Kind::Flag,
        Attrs::flag().long("config").negatable(true).prescan(true),
    );
    s.arg(
        ROOT,
        "quiet",
        Kind::Flag,
        Attrs::flag().short("q").expand(&["--no-config"]),
    );
    s.arg(ROOT, "all", Kind::Maybe, Attrs::option().short("a"));
    s
}

#[test]
fn a_short_cluster_s_expansion_waits_for_the_value_a_later_unit_owes_in_both_readers() {
    // `-qa val`: `-a` takes `val` first; only then does `-q`'s `--no-config` run.
    let hits = deferred_scan_spec().prescan(&["-qa", "val"]);
    assert!(hits.len() == 1 && hits[0].text.as_deref() == Some("false"));
    let m = matches(deferred_scan_spec(), &["-qa", "val"]).unwrap();
    assert!(m.texts(ROOT, "all") == ["val"]);
    assert!(m.texts(ROOT, "config") == ["false"]);
}

/// A long flag that expands to itself, beside a prescan flag after it.
fn long_cycle_spec() -> Spec {
    let mut s = Spec::new("loop", "");
    s.arg(
        ROOT,
        "config",
        Kind::Flag,
        Attrs::flag().long("config").negatable(true).prescan(true),
    );
    s.arg(
        ROOT,
        "again",
        Kind::Flag,
        Attrs::flag().long("again").expand(&["--again"]),
    );
    s
}

#[test]
fn an_expand_cycle_stops_the_pre_scan_on_the_budget_the_matcher_refuses() {
    assert!(
        long_cycle_spec()
            .prescan(&["--again", "--no-config"])
            .is_empty()
    );
    let msg = says(matches(long_cycle_spec(), &["--again", "--no-config"]));
    assert!(msg.contains("budget"));
    // Cycles through a short cluster's held expansions end on it too.
    assert!(self_expand().prescan(&["-p"]).is_empty());
    assert!(mutual_expand().prescan(&["-p"]).is_empty());
}

#[test]
fn next_value_words_bytes_steps_over_v_only_on_a_versioned_spec() {
    assert!(scan_spec().next_value_words(b"-Ve") == 0);
    assert!(scan_spec().version("1.0").next_value_words(b"-Ve") == 1);
}

/// A two-value option with a `default_missing` fallback, beside a prescan flag.
fn span_spec() -> Spec {
    let mut s = Spec::new("span", "");
    s.arg(
        ROOT,
        "config",
        Kind::Flag,
        Attrs::flag().long("config").negatable(true).prescan(true),
    );
    s.arg(
        ROOT,
        "span",
        Kind::Maybe,
        Attrs::option()
            .long("span")
            .arity(2)
            .prescan(true)
            .default_missing("auto"),
    );
    s
}

#[test]
fn an_inline_value_of_a_two_value_default_missing_option_still_owes_its_second_word() {
    assert!(span_spec().next_value_words(b"--span=a") == 1);
    assert!(span_spec().next_value_words(b"--span") == 0);
    // `--no-config` is `--span`'s second word, not the flag that turns configuration off.
    let hits = span_spec().prescan(&["--span=a", "--no-config", "--config"]);
    assert!(hits.len() == 2);
    assert!(hits[0].text.as_deref() == Some("a"));
    assert!(span_spec().find_arg(ROOT, "config") == Some(hits[1].arg) && hits[1].text.is_none());
    let m = matches(span_spec(), &["--span=a", "--no-config", "--config"]).unwrap();
    assert!(m.groups(ROOT, "span") == [["a", "--no-config"]]);
    assert!(m.texts(ROOT, "config") == ["true"]);
}

/// A short flag `-b` whose expansion is half the expansion budget (2048 `-n` flags), so
/// `-bb` spends the budget exactly and `-bbb` overruns it while its expansions are still held.
fn wide_expand_spec() -> Spec {
    let many = ["-n"; 2048];
    let mut s = Spec::new("wide", "");
    s.arg(
        ROOT,
        "config",
        Kind::Flag,
        Attrs::flag()
            .long("config")
            .short("c")
            .negatable(true)
            .prescan(true),
    );
    s.arg(
        ROOT,
        "burst",
        Kind::Flag,
        Attrs::flag().short("b").expand(&many),
    );
    s.arg(ROOT, "number", Kind::Flag, Attrs::flag().short("n"));
    s
}

#[test]
fn held_cluster_expansions_are_refused_as_soon_as_they_would_overrun_the_budget() {
    // Within the budget, the held expansions run and the scan goes on to `--no-config`.
    assert!(wide_expand_spec().prescan(&["-bb", "--no-config"]).len() == 1);
    assert!(
        matches(wide_expand_spec(), &["-bb"])
            .unwrap()
            .count(ROOT, "number")
            == 4096
    );
    // The third `-b` would hold 6144 tokens: the pre-scan stops at once, even before `-c` in the same cluster.
    assert!(wide_expand_spec().prescan(&["-bbbc"]).is_empty());
    assert!(
        wide_expand_spec()
            .prescan(&["-bbb", "--no-config"])
            .is_empty()
    );
    let msg = says(matches(wide_expand_spec(), &["-bbb"]));
    assert!(msg.contains("budget"));
}

/// The relations of every hit argument, all negotiable.
fn relations_spec() -> Spec {
    let mut s = Spec::new("rel", "");
    s.arg(
        ROOT,
        "fast",
        Kind::Flag,
        Attrs::flag()
            .long("fast")
            .negatable(true)
            .require(&["deep"]),
    );
    s.arg(
        ROOT,
        "deep",
        Kind::Flag,
        Attrs::flag().long("deep").negatable(true),
    );
    s.arg(
        ROOT,
        "quiet",
        Kind::Flag,
        Attrs::flag()
            .long("quiet")
            .negatable(true)
            .conflicts(&["deep"]),
    );
    s
}

#[test]
fn a_negated_argument_neither_fires_nor_answers_a_relation() {
    let off = matches(relations_spec(), &["--fast", "--no-fast", "--deep"]).unwrap();
    assert!(off.count(ROOT, "fast") == 2);
    let need = says(matches(relations_spec(), &["--fast", "--no-deep"]));
    assert!(need == "the argument '--fast' requires '--deep'");
    assert!(
        matches(relations_spec(), &["--quiet", "--no-deep"])
            .unwrap()
            .count(ROOT, "quiet")
            == 1
    );
    let both = says(matches(relations_spec(), &["--quiet", "--deep"]));
    assert!(both == "the argument '--quiet' cannot be used with '--deep'");
}

/// One required value option that `--no-<name>` resets.
fn required_encoding() -> Spec {
    let mut s = Spec::new("enc", "");
    s.arg(
        ROOT,
        "encoding",
        Kind::One,
        Attrs::option().short("E").negate(&["--no-encoding"]),
    );
    s
}

#[test]
fn a_required_option_reset_by_no_name_counts_as_missing() {
    let missing = says(matches(
        required_encoding(),
        &["-E", "utf-8", "--no-encoding"],
    ));
    assert!(
        missing == "the following required arguments were not provided:\n  --encoding <ENCODING>"
    );
}

#[test]
fn a_a_b_value_reads_its_last_complete_pair() {
    let one: (u64, u64) = read::<(u64, u64)>(&["1", "2"]).unwrap();
    assert!(one == (1, 2));
    let two: (u64, u64) = read::<(u64, u64)>(&["1", "2", "3", "4"]).unwrap();
    assert!(two == (3, 4));
    let odd = expected(read::<(u64, u64)>(&["1", "2", "3"]));
    assert!(odd == "two values");
}

#[test]
fn a_reset_option_falls_back_to_its_default_and_a_reset_pair_clears_every_earlier_pair() {
    let mut s = Spec::new("app", "");
    s.arg(
        ROOT,
        "depth",
        Kind::One,
        Attrs::option()
            .long("depth")
            .default("1")
            .negate(&["--no-depth"]),
    );
    let reset = matches(s.clone(), &["--depth", "5", "--no-depth"]).unwrap();
    assert!(reset.texts(ROOT, "depth") == ["1"]);
    assert!(reset.groups(ROOT, "depth") == [["1"]]);
    let again = matches(s, &["--depth", "5", "--no-depth", "--depth", "8"]).unwrap();
    assert!(again.texts(ROOT, "depth") == ["8"]);
    let mut p = Spec::new("app", "");
    p.arg(
        ROOT,
        "map",
        Kind::Many,
        Attrs::option()
            .long("map")
            .arity(2)
            .value_name("KEY VALUE")
            .negate(&["--no-map"]),
    );
    let cleared = matches(p.clone(), &["--map", "a", "b", "--no-map"]).unwrap();
    assert!(cleared.pairs(ROOT, "map").is_empty());
    let kept = matches(p, &["--map", "a", "b", "--map", "c", "d"]).unwrap();
    assert!(kept.pairs(ROOT, "map") == [("a".into(), "b".into()), ("c".into(), "d".into())]);
}

fn refusal_of(s: Spec, line: &str) -> ParseError {
    error_of(&refused(matches(s, &argv(line)))).clone()
}
fn refusal<T: Command>(name: &str, line: &str) -> ParseError {
    error_of(&refused(parse_versioned::<T>(name, "", &argv(line)))).clone()
}

/// The name of an error, so that one that no command line causes any more is noticed.
fn variant(err: &ParseError) -> &'static str {
    use ParseError::*;
    match err {
        UnknownFlag { .. } => "UnknownFlag",
        UnknownSubcommand { .. } => "UnknownSubcommand",
        UnexpectedArgument { .. } => "UnexpectedArgument",
        UnexpectedValue { .. } => "UnexpectedValue",
        MissingValue { .. } => "MissingValue",
        InvalidValue { .. } => "InvalidValue",
        Duplicate { .. } => "Duplicate",
        MissingRequired { .. } => "MissingRequired",
        MissingSubcommand { .. } => "MissingSubcommand",
        Conflict { .. } => "Conflict",
        MissingDependency { .. } => "MissingDependency",
        Custom { .. } => "Custom",
    }
}

#[test]
fn every_parseerror_variant_is_raised_by_a_real_parse() {
    assert!(variant(&refusal::<Lens>("lens", "--bogus")) == "UnknownFlag");
    assert!(variant(&refusal::<Remote>("remote", "nope")) == "UnknownSubcommand");
    assert!(variant(&refusal::<Lens>("lens", "a.txt b.txt")) == "UnexpectedArgument");
    assert!(variant(&refusal::<Lens>("lens", "--no-color=1")) == "UnexpectedValue");
    assert!(variant(&refusal::<Lens>("lens", "-d")) == "MissingValue");
    assert!(variant(&refusal::<Lens>("lens", "a.txt -d abc")) == "InvalidValue");
    assert!(variant(&refusal::<Lens>("lens", "-d 1 -d 2")) == "Duplicate");
    assert!(variant(&refusal::<Lens>("lens", "")) == "MissingRequired");
    assert!(variant(&refusal::<App>("app", "")) == "MissingSubcommand");
    assert!(variant(&refusal_of(relations_spec(), "--quiet --deep")) == "Conflict");
    assert!(variant(&refusal_of(relations_spec(), "--fast")) == "MissingDependency");
    assert!(variant(&refusal::<Lens>("lens", "--completions bogus")) == "Custom");
}

#[test]
fn an_error_keeps_the_flag_spelling_the_user_typed_while_clap_words_the_declaration() {
    let mut s = Spec::new("enc", "");
    s.arg(
        ROOT,
        "encoding",
        Kind::One,
        Attrs::option().short("E").long("encoding"),
    );
    let short_hit = matches(s.clone(), &["-E", "x"]).unwrap();
    let short_err = error_of(&short_hit.invalid(
        ROOT,
        "encoding",
        "x",
        "auto or utf-8",
        "unknown encoding 'x'",
    ))
    .clone();
    assert!(
        s.render_error(
            &short_err,
            &ErrorStyle::Compact {
                prefix: "enc".into()
            }
        ) == "enc: error parsing flag -E: unknown encoding 'x'\n"
    );
    assert!(
        s.render_error(&short_err, &ErrorStyle::Json)
            .contains("\"flag\":\"-E\"")
    );
    let long_hit = matches(s.clone(), &["--encoding", "x"]).unwrap();
    let long_err = error_of(&long_hit.invalid(ROOT, "encoding", "x", "auto or utf-8", "")).clone();
    assert!(
        s.render_error(
            &long_err,
            &ErrorStyle::Compact {
                prefix: "enc".into()
            }
        ) == "enc: error parsing flag --encoding: auto or utf-8\n"
    );
    // A declaration with no hit (a default the decode refused) falls back to its display form.
    let mut s2 = Spec::new("enc", "");
    s2.arg(
        ROOT,
        "encoding",
        Kind::One,
        Attrs::option().long("encoding").default("auto"),
    );
    let unset = matches(s2.clone(), &NONE).unwrap();
    let unset_err = error_of(&unset.invalid(ROOT, "encoding", "auto", "auto or utf-8", "")).clone();
    assert!(
        s2.render_error(
            &unset_err,
            &ErrorStyle::Compact {
                prefix: "enc".into()
            }
        ) == "enc: error parsing flag --encoding <ENCODING>: auto or utf-8\n"
    );
}

#[test]
fn a_relation_names_the_spelling_the_user_typed() {
    let mut s = Spec::new("rel", "");
    s.arg(
        ROOT,
        "fast",
        Kind::Flag,
        Attrs::flag().short("f").long("fast").require(&["deep"]),
    );
    s.arg(
        ROOT,
        "deep",
        Kind::Flag,
        Attrs::flag().short("d").long("deep").conflicts(&["quiet"]),
    );
    s.arg(
        ROOT,
        "quiet",
        Kind::Flag,
        Attrs::flag().short("q").long("quiet"),
    );
    let need = refusal_of(s.clone(), "-f");
    assert!(
        s.render_error(
            &need,
            &ErrorStyle::Compact {
                prefix: "rel".into()
            }
        ) == "rel: flag '-f' requires '--deep'\n"
    );
    let both = refusal_of(s.clone(), "-d -q");
    assert!(
        s.render_error(
            &both,
            &ErrorStyle::Compact {
                prefix: "rel".into()
            }
        ) == "rel: flag '-d' cannot be used with '-q'\n"
    );
    let long_need = refusal_of(s.clone(), "--fast");
    assert!(
        s.render_error(
            &long_need,
            &ErrorStyle::Compact {
                prefix: "rel".into()
            }
        ) == "rel: flag '--fast' requires '--deep'\n"
    );
}

#[test]
fn conflicts_of_names_the_flags_as_spelled_and_ignores_a_reset_arm() {
    let mut s = Spec::new("app", "");
    s.arg(
        ROOT,
        "quiet",
        Kind::Flag,
        Attrs::flag().short("q").long("quiet"),
    );
    s.arg(
        ROOT,
        "deep",
        Kind::Flag,
        Attrs::flag().long("deep").negatable(true),
    );
    let fields = ["quiet", "deep"];
    let both = matches(s.clone(), &["-q", "--deep"]).unwrap();
    let conflict = error_of(&both.conflicts_of(ROOT, &fields)).clone();
    assert!(
        s.render_error(
            &conflict,
            &ErrorStyle::Compact {
                prefix: "app".into()
            }
        ) == "app: flag '-q' cannot be used with '--deep'\n"
    );
    // A negated or reset arm is not set, so it conflicts with nothing.
    let reset = matches(s.clone(), &["-q", "--deep", "--no-deep"]).unwrap();
    assert!(variant(error_of(&reset.conflicts_of(ROOT, &fields))) == "Custom");
    let only = matches(s, &["-q"]).unwrap();
    assert!(variant(error_of(&only.conflicts_of(ROOT, &fields))) == "Custom");
}

#[test]
fn groups_reads_the_env_fallback_a_reset_falls_back_to_before_the_default() {
    let mut s = Spec::new("app", "");
    s.arg(
        ROOT,
        "depth",
        Kind::One,
        Attrs::option()
            .long("depth")
            .default("1")
            .negate(&["--no-depth"])
            .env("APP_DEPTH"),
    );
    let env = vec![env_val("APP_DEPTH", "9")];
    let mut unset = matches(s.clone(), &NONE).unwrap();
    unset.env_vals = env.clone();
    assert!(unset.groups(ROOT, "depth") == [["9"]]);
    let mut reset = matches(s.clone(), &["--depth", "5", "--no-depth"]).unwrap();
    reset.env_vals = env;
    assert!(reset.texts(ROOT, "depth") == ["9"]);
    assert!(reset.groups(ROOT, "depth") == [["9"]]);
    let defaulted = matches(s, &["--depth", "5", "--no-depth"]).unwrap();
    assert!(defaulted.groups(ROOT, "depth") == [["1"]]);
}

command! {
RawDerivedCli "raw-derived-cli" "" {
quiet: bool = Attrs::flag().short("q"),
force: bool = Attrs::flag().short("f"),
accent: bool = Attrs::flag().short("é"),
output: Option<OsPath> = Attrs::option().short("o").last_wins(true),
slurpfile: Vec<(String, OsPath)> = Attrs::option().long("slurpfile").arity(2),
tag: Option<String> = Attrs::option().long("tag").last_wins(true),
cfg: Option<OsPath> = Attrs::option().short("C"),
builtin: bool = Attrs::flag(),
inputs: Vec<RawOperand> = Attrs::positional().allow_non_letter_hyphens(true),
}
}

#[test]
fn derived_ospath_rawoperand_str_ospath_option_group_ospath_and_allow_non_letter_hyphens_preserve_raw_bytes_and_fail_closed_under_help_version_windows_env_test()
 {
    {
        let argv = [
            b"-qf\xc3\xa9o/tmp/derived_\xff.out".to_vec(),
            b"--slurpfile".to_vec(),
            b"var1".to_vec(),
            b"/tmp/slurp_\xfe.json".to_vec(),
            b"-C/tmp/cfg_\x80.toml".to_vec(),
            b"--tag=hello_\xef\xbf\xbd".to_vec(),
            b"-.filter".to_vec(),
            b"-".to_vec(),
            b"--".to_vec(),
            b"-".to_vec(),
            b"in_\xfe\x80.dat".to_vec(),
        ];
        let parsed = parse_bytes::<RawDerivedCli>(&argv).unwrap();
        assert!(parsed.quiet && parsed.force && parsed.accent);
        assert!(parsed.output == Some(OsPath(b"/tmp/derived_\xff.out".to_vec())));
        assert!(parsed.slurpfile.len() == 1);
        assert!(
            parsed.slurpfile[0].0 == "var1" && parsed.slurpfile[0].1.0 == b"/tmp/slurp_\xfe.json"
        );
        assert!(parsed.cfg == Some(OsPath(b"/tmp/cfg_\x80.toml".to_vec())) && !parsed.builtin);
        assert!(parsed.tag.as_deref() == Some("hello_\u{fffd}"));
        assert!(parsed.inputs.len() == 4);
        assert!(parsed.inputs[0].path == b"-.filter" && !parsed.inputs[0].after_double_dash);
        assert!(parsed.inputs[1].is_stdin());
        assert!(
            !parsed.inputs[2].is_stdin()
                && parsed.inputs[2].path == b"-"
                && parsed.inputs[2].after_double_dash
        );
        assert!(parsed.inputs[3].path == b"in_\xfe\x80.dat" && parsed.inputs[3].after_double_dash);
        // Unknown ASCII letter short flag `-z` is still rejected even with allow_non_letter_hyphens.
        let bad_z = [b"-z".to_vec()];
        let z_err = says(parse_bytes::<RawDerivedCli>(&bad_z));
        assert!(z_err == "unexpected argument '-z' found");
        // Unknown non-ASCII short flag `-ü` followed by `-o<raw>` reports `-ü`, not Utf8Error on `<raw>`.
        let bad_u = [b"-\xc3\xbco/tmp/\xff".to_vec()];
        let u_err = says(parse_bytes::<RawDerivedCli>(&bad_u));
        assert!(u_err == "unexpected argument '-\u{00fc}' found");
        // Non-UTF-8 first token of (str, OsPath) fails closed immediately.
        let bad_pair_key = [
            b"--slurpfile".to_vec(),
            b"bad_\xff".to_vec(),
            b"/tmp/ok.json".to_vec(),
        ];
        let pk_err = says(parse_bytes::<RawDerivedCli>(&bad_pair_key));
        assert!(pk_err == "argument 2 is not valid UTF-8 (byte 4: 0xff)");
    }
    // Earlier overridden --tag=<non-utf8> fails closed before --tag=ok overrides it.
    let bad_tag = [b"--tag=bad_\xff".to_vec(), b"--tag=ok".to_vec()];
    let err_msg = says(parse_bytes::<RawDerivedCli>(&bad_tag));
    assert!(err_msg == "argument 1 is not valid UTF-8 (byte 10: 0xff)");
    // Valid UTF-8 `--help --bogus` short-circuits with code 0, whereas `--help --bogus <bad_utf8>`,
    // `-h -x\xff`, and malformed `-h`/`-V` clusters fail closed with code 2 even on a spec with
    // raw_bytes positionals.
    let raw_spec = describe::<RawDerivedCli>("rawtool").version("rawtool 1.0");
    let help_ok_args = [b"--help".to_vec(), b"--bogus".to_vec()];
    let ok_help = refused(matches_bytes(raw_spec.clone(), &help_ok_args));
    assert!(ok_help.code == 0 && matches!(ok_help.kind, UsageKind::Help(_)));
    let help_bad_args = [
        b"--help".to_vec(),
        b"--bogus".to_vec(),
        b"bad_\xff".to_vec(),
    ];
    let bad_after_bogus = refused(matches_bytes(raw_spec.clone(), &help_bad_args));
    assert!(
        bad_after_bogus.code == 2
            && head(&bad_after_bogus.message) == "argument 3 is not valid UTF-8 (byte 4: 0xff)"
    );
    let ver_bad_args = [
        b"--version".to_vec(),
        b"--bogus".to_vec(),
        b"bad_\xff".to_vec(),
    ];
    let bad_ver_bogus = refused(matches_bytes(raw_spec.clone(), &ver_bad_args));
    assert!(
        bad_ver_bogus.code == 2
            && head(&bad_ver_bogus.message) == "argument 3 is not valid UTF-8 (byte 4: 0xff)"
    );
    let sep_short_bad = [b"-h".to_vec(), b"-x\xff".to_vec()];
    let bad_sep_short = refused(matches_bytes(raw_spec.clone(), &sep_short_bad));
    assert!(
        bad_sep_short.code == 2
            && head(&bad_sep_short.message) == "argument 2 is not valid UTF-8 (byte 2: 0xff)"
    );
    let help_then_hx_bad = [b"--help".to_vec(), b"-hx\xff".to_vec()];
    let bad_after_help_hx = refused(matches_bytes(raw_spec.clone(), &help_then_hx_bad));
    assert!(
        bad_after_help_hx.code == 2
            && head(&bad_after_help_hx.message) == "argument 2 is not valid UTF-8 (byte 3: 0xff)"
    );
    let short_hx_bad = [b"-hx\xff".to_vec()];
    let bad_hx_cluster = refused(matches_bytes(raw_spec.clone(), &short_hx_bad));
    assert!(
        bad_hx_cluster.code == 2
            && head(&bad_hx_cluster.message) == "unexpected argument '-x' found"
    );
    let short_broken_h = [b"-h\xff".to_vec()];
    let bad_broken_h = refused(matches_bytes(raw_spec.clone(), &short_broken_h));
    assert!(
        bad_broken_h.code == 2
            && head(&bad_broken_h.message) == "argument 1 is not valid UTF-8 (byte 2: 0xff)"
    );
    let short_broken_hq = [b"-hq\xff".to_vec()];
    let bad_broken_hq = refused(matches_bytes(raw_spec.clone(), &short_broken_hq));
    assert!(
        bad_broken_hq.code == 2
            && head(&bad_broken_hq.message) == "argument 1 is not valid UTF-8 (byte 3: 0xff)"
    );
    let short_broken_v = [b"-V\xff".to_vec()];
    let bad_broken_v = refused(matches_bytes(raw_spec.clone(), &short_broken_v));
    assert!(
        bad_broken_v.code == 2
            && head(&bad_broken_v.message) == "argument 1 is not valid UTF-8 (byte 2: 0xff)"
    );
    // Windows target (`os == 2u8`) refuses raw non-UTF-8 bytes even on OsPath / RawOperand fields.
    let win_args = [b"-o".to_vec(), b"win_\xff.bin".to_vec()];
    let win_refused = refused(matches_strict(raw_spec, &win_args));
    assert!(
        win_refused.code == 2
            && head(&win_refused.message) == "argument 2 is not valid UTF-8 (byte 4: 0xff)"
    );
    let args = [os("literal_\u{fffd}"), b"raw_\xff.bin".to_vec()];
    let parsed = parse_bytes::<RawDerivedCli>(&args).unwrap();
    assert!(parsed.inputs.len() == 2);
    assert!(parsed.inputs[0].path == b"literal_\xef\xbf\xbd");
    assert!(parsed.inputs[1].path == b"raw_\xff.bin");
}

command! {
IdealDemo "ideal-demo" "First line of the ideal-API demo." {
token: String = Attrs::option().short("t").env("IDEAL_TOKEN").help("Auth token"),
ratio: f64 = Attrs::option().default("0.5").help("Ratio as f64"),
scale: f32 = Attrs::option().default("0.25").help("Scale as f32"),
gain: f32 = Attrs::option().default("1.5").help("Suffixed f32"),
bias: f64 = Attrs::option().default("2.5").help("Suffixed f64"),
explicit: f64 = Attrs::option().default("0.5").help("Explicit default matches"),
push: bool = Attrs::flag().require(&["token"]).help("Send to remote"),
}
}

commands! {
DocFallbackRoot "doc-fallback-root" "Enum doc used when the root action has no help of its own." {
Run "" [] "" {}
Status "status" [] "Check status" {}
}
}

#[test]
fn root_about_preserves_doc_first_line_respects_cli_root_custom_text_and_lets_root_variant_help_win()
 {
    let h = describe::<IdealDemo>("ideal").help(ROOT, HelpLevel::Long);
    assert!(h.starts_with("First line of the ideal-API demo.\n\nUsage: ideal "));
    assert!(!h.contains("Second paragraph"));
    assert!(h.contains("[default: 0.5]"));
    assert!(h.contains("[default: 0.25]"));
    assert!(h.contains("[default: 1.5]"));
    assert!(h.contains("[default: 2.5]"));
    let mut custom_spec = Spec::new("ideal", "Custom about line");
    IdealDemo::spec(&mut custom_spec, ROOT);
    let custom = custom_spec.help(ROOT, HelpLevel::Short);
    assert!(custom.starts_with("Custom about line\n\nUsage: ideal "));
    assert!(!custom.contains("First line of the ideal-API demo."));
    let fallback = describe::<DocFallbackRoot>("dfr").help(ROOT, HelpLevel::Short);
    assert!(
        fallback.starts_with(
            "Enum doc used when the root action has no help of its own.\n\nUsage: dfr "
        )
    );
    // `root: true` variant with its own help still wins over the enum's doc comment.
    let viewer_h = describe::<Viewer>("b2-lens").help(ROOT, HelpLevel::Short);
    assert!(viewer_h.starts_with(
        "Browse code on a terminal, or drive the viewer used last.\n\nUsage: b2-lens "
    ));
}

#[test]
fn float_defaults_decode_when_omitted_and_require_enforces_sibling_presence_at_runtime() {
    let parsed = parse::<IdealDemo>(&["--token", "cli-tok"]).unwrap();
    assert!(parsed.token == "cli-tok");
    assert!(parsed.ratio == 0.5);
    assert!(parsed.scale == 0.25f32);
    assert!(parsed.gain == 1.5f32);
    assert!(parsed.bias == 2.5);
    assert!(parsed.explicit == 0.5);
    assert!(!parsed.push);
    // Explicit argv overrides float defaults.
    let over = parse::<IdealDemo>(&[
        "--token", "cli-tok", "--ratio", "0.75", "--scale", "0.5", "--push",
    ])
    .unwrap();
    assert!(over.token == "cli-tok");
    assert!(over.ratio == 0.75);
    assert!(over.scale == 0.5f32);
    assert!(over.push);
    // Missing argv fails MissingRequired.
    let missing_err = refused(parse::<IdealDemo>(&NONE));
    assert!(missing_err.code == 2 && matches!(missing_err.kind, UsageKind::Error(_)));
    // `--push` without `--token` on argv triggers MissingDependency via `require: "token"`.
    let dep_err = refused(parse::<IdealDemo>(&["--push"]));
    assert!(dep_err.code == 2 && matches!(dep_err.kind, UsageKind::Error(_)));
}

#[test]
fn required_idealdemo_token_comes_from_env_before_required_check_and_argv_overrides_env() {
    let ideal = |args: &[&str], env: &[(&str, &str)]| {
        matches_env(describe::<IdealDemo>("ideal"), args, env)
            .and_then(|m| IdealDemo::decode(&m, ROOT))
    };
    let env = [("IDEAL_TOKEN", "secret")];
    let parsed = ideal(&[], &env).unwrap();
    assert!(parsed.token == "secret");
    assert!(parsed.ratio == 0.5);
    assert!(parsed.scale == 0.25);
    assert!(parsed.gain == 1.5);
    assert!(parsed.bias == 2.5);
    assert!(parsed.explicit == 0.5);
    assert!(!parsed.push);
    let args = [
        "--token", "cli-tok", "--ratio", "0.75", "--scale", "0.5", "--push",
    ];
    let over = ideal(&args, &env).unwrap();
    assert!(over.token == "cli-tok");
    assert!(over.ratio == 0.75);
    assert!(over.scale == 0.5);
    assert!(over.push);
    let missing_err = refused(ideal(&[], &[]));
    assert!(missing_err.code == 2 && matches!(missing_err.kind, UsageKind::Error(_)));
}

#[test]
fn cli_help_and_with_free_functions_configure_the_spec() {
    let chained = describe::<IdealDemo>("ideal")
        .version("ideal 9.0.0")
        .after_help("EXAMPLES:\n  ideal --token abc")
        .usage_lines(&["ideal -t <TOKEN> [OPTIONS]"])
        .wrap(72)
        .error_style(ErrorStyle::Compact {
            prefix: "ideal".into(),
        });
    let page = chained.help(ROOT, HelpLevel::Long);
    assert!(page.contains("Usage: ideal -t <TOKEN> [OPTIONS]"));
    assert!(page.contains("EXAMPLES:\n  ideal --token abc"));
    let compact_err = refused(matches(chained, &["--bogus"])).message;
    assert!(compact_err.starts_with("ideal: "));
}

#[test]
fn multi_char_single_dash_negate_token_matches_directly_via_expand_and_in_prescan() {
    let mut s = Spec::new("app", "");
    s.arg(
        ROOT,
        "color",
        Kind::One,
        Attrs::option()
            .long("color")
            .default("auto")
            .prescan(true)
            .negate(&["-off"]),
    );
    s.arg(
        ROOT,
        "raw",
        Kind::Flag,
        Attrs::flag().long("raw").expand(&["-off"]),
    );
    // Include short flags -o and -f to confirm -off is matched whole rather than clustered.
    s.arg(ROOT, "opt_o", Kind::Flag, Attrs::flag().short("o"));
    s.arg(ROOT, "opt_f", Kind::Flag, Attrs::flag().short("f"));
    let direct = matches(s.clone(), &["--color", "always", "-off"]).unwrap();
    assert!(direct.texts(ROOT, "color") == ["auto"]);
    assert!(
        direct.hit_arg_nos(ROOT, "opt_o").is_empty()
            && direct.hit_arg_nos(ROOT, "opt_f").is_empty()
    );
    let expanded = matches(s.clone(), &["--color", "always", "--raw"]).unwrap();
    assert!(expanded.texts(ROOT, "color") == ["auto"]);
    assert!(
        expanded.hit_arg_nos(ROOT, "opt_o").is_empty()
            && expanded.hit_arg_nos(ROOT, "opt_f").is_empty()
    );
    assert!(s.next_value_words(b"-off") == 0);
    let ph = s.prescan(&["-off"]);
    assert!(ph.len() == 1);
    // Ordinary short clusters that do not equal -off still split normally.
    let cluster = matches(s, &["-of"]).unwrap();
    assert!(
        cluster.hit_arg_nos(ROOT, "opt_o").len() == 1
            && cluster.hit_arg_nos(ROOT, "opt_f").len() == 1
    );
}

#[test]
fn last_of_skips_reset_hits_and_earlier_hits_cleared_by_no_option() {
    let mut s = Spec::new("t", "");
    s.arg(
        ROOT,
        "a",
        Kind::Maybe,
        Attrs::option()
            .long("a")
            .last_wins(true)
            .negate(&["--no-a"]),
    );
    s.arg(
        ROOT,
        "b",
        Kind::Maybe,
        Attrs::option()
            .long("b")
            .last_wins(true)
            .negate(&["--no-b"]),
    );
    let m1 = matches(s.clone(), &["--a", "1", "--b", "2", "--no-b"]).unwrap();
    assert!(m1.last_of(ROOT, &["a", "b"]) == Some("a"));
    let m2 = matches(s.clone(), &["--a", "1", "--no-a"]).unwrap();
    assert!(m2.last_of(ROOT, &["a", "b"]).is_none());
    let m3 = matches(s, &["--a", "1", "--no-a", "--a", "2"]).unwrap();
    assert!(m3.last_of(ROOT, &["a", "b"]) == Some("a"));
}

fn f32_bits(text: &str) -> u32 {
    read::<f32>(&[text]).map_or(0x7fc0_1234, f32::to_bits)
}
fn is_bad_number(text: &str) -> bool {
    let bad = ValueError::new(text, "a number");
    read::<f32>(&[text]) == Err(bad.clone()) && read::<f64>(&[text]) == Err(bad)
}

#[test]
fn cli_f32_parses_with_single_rounding_across_double_rounding_and_boundary_witnesses() {
    // 18 BigInt-verified witnesses where parse_f64(s).to_f32() differs by 1 ULP or overflows.
    assert!(f32_bits("7.038531e-26") == 0x15ae_43fd);
    assert!(f32_bits("-7.038531e-26") == 0x95ae_43fd);
    assert!(f32_bits("+7.038531E-0026") == 0x15ae_43fd);
    assert!(f32_bits("1.0000001788139343") == 0x3f80_0001);
    assert!(f32_bits("-1.0000001788139343") == 0xbf80_0001);
    assert!(f32_bits("0.9999999701976776") == 0x3f7f_ffff);
    assert!(f32_bits("1.0000000596046447753906250001") == 0x3f80_0001);
    assert!(f32_bits("1.0000001788139343261718749999") == 0x3f80_0001);
    assert!(f32_bits("16777217.00000000000000001") == 0x4b80_0001);
    assert!(f32_bits("-16777217.00000000000000001") == 0xcb80_0001);
    assert!(f32_bits("16777218.99999999999999999") == 0x4b80_0001);
    assert!(f32_bits("7.006492321624086e-46") == 0x0000_0001);
    assert!(f32_bits("-7.006492321624086e-46") == 0x8000_0001);
    assert!(f32_bits("2.1019476964872256e-45") == 0x0000_0001);
    assert!(f32_bits("1.17549428075736429e-38") == 0x007f_ffff);
    assert!(f32_bits("3.4028235677973366e38") == 0x7f7f_ffff);
    assert!(f32_bits("-3.4028235677973366e38") == 0xff7f_ffff);
    assert!(
        f32_bits("340282356779733661637539395458142568447.99999999999999999999") == 0x7f7f_ffff
    );
    // Exact ties-to-even, subnormal-to-normal, and overflow midpoint (2^25 - 1) * 2^103.
    assert!(f32_bits("1.000000059604644775390625") == 0x3f80_0000);
    assert!(f32_bits("1.000000178813934326171875") == 0x3f80_0002);
    assert!(f32_bits("16777216.0") == 0x4b80_0000 && f32_bits("16777217.0") == 0x4b80_0000);
    assert!(f32_bits("16777218.0") == 0x4b80_0001 && f32_bits("16777219.0") == 0x4b80_0002);
    assert!(
        f32_bits("7.006492321624085e-46") == 0x0000_0000
            && f32_bits("1.1754942807573643e-38") == 0x0080_0000
    );
    assert!(f32_bits("340282356779733661637539395458142568448") == 0x7f80_0000);
    assert!(f32_bits("-340282356779733661637539395458142568448") == 0xff80_0000);
    assert!(
        f32_bits("3.4028235677973367e38") == 0x7f80_0000
            && f32_bits("-3.4028235677973367e38") == 0xff80_0000
    );
    assert!(f32_bits("1e39") == 0x7f80_0000 && f32_bits("-1e39") == 0xff80_0000);
    assert!(f32_bits("1e309") == 0x7f80_0000 && f32_bits("-1e309") == 0xff80_0000);
    // Signed zeros, underflow, optional signs/dots, and non-finite specials matching f64.
    assert!(f32_bits("0") == 0x0000_0000 && f32_bits("+0.0") == 0x0000_0000);
    assert!(f32_bits("-0") == 0x8000_0000 && f32_bits("-0.0") == 0x8000_0000);
    assert!(f32_bits("1e-50") == 0x0000_0000 && f32_bits("-1e-50") == 0x8000_0000);
    assert!(
        f32_bits("+1.5") == 0x3fc0_0000
            && f32_bits(".5") == 0x3f00_0000
            && f32_bits("1.") == 0x3f80_0000
    );
    assert!(
        f32_bits("inf") == 0x7f80_0000
            && f32_bits("+INFINITY") == 0x7f80_0000
            && f32_bits("-InF") == 0xff80_0000
    );
    assert!(read::<f32>(&["NaN"]).unwrap().is_nan() && read::<f32>(&["-nan"]).unwrap().is_nan());
    assert!(
        read::<f64>(&["1e309"]).unwrap().to_bits() == f64::INFINITY.to_bits()
            && read::<f64>(&["NaN"]).unwrap().is_nan()
    );
}

#[test]
fn cli_f32_matches_f64_errors_and_composes_with_multi_token_option_and_vec() {
    assert!(<f32 as Value>::kind() == Kind::One && <f32 as Value>::choices().is_empty());
    for s in [
        "",
        " 1",
        "1 ",
        "1_0",
        "1.5x",
        "1.5 2",
        "+",
        "-",
        ".",
        "1e",
        "1e+",
        "1.2.3",
        "7.038531e-26x",
    ] {
        assert!(is_bad_number(s));
    }
    assert!(read::<f32>(&NONE) == Err(ValueError::new("", "a number")));
    assert!(read::<f32>(&["bad", "1.5"]) == Err(ValueError::new("bad", "a number")));
    assert!(read::<f32>(&["1.5", "7.038531e-26"]).unwrap().to_bits() == 0x15ae_43fd);
    assert!((read::<Option<f32>>(&NONE).unwrap().is_none()));
    assert!(
        read::<Option<f32>>(&["3.4028235677973366e38"]).unwrap()
            == Some(f32::from_bits(0x7f7f_ffff))
    );
    let xs: Vec<f32> = read::<Vec<f32>>(&[
        "7.038531e-26",
        "-7.006492321624086e-46",
        "3.4028235677973367e38",
    ])
    .unwrap();
    assert!(xs.len() == 3 && xs[0].to_bits() == 0x15ae_43fd);
    assert!(xs[1].to_bits() == 0x8000_0001 && xs[2].to_bits() == 0x7f80_0000);
}
