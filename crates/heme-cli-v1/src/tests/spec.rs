use super::*;
use crate::help::HelpLevel;
use crate::text::kebab_name;
use crate::value::read_u64;

fn opt(short: &str) -> Attrs {
    Attrs::option().short(short)
}

fn pos() -> Attrs {
    Attrs::positional()
}

fn viewer() -> Spec {
    let mut s = Spec::new("viewer", "Shows a file.");
    s.arg(
        ROOT,
        "depth",
        Kind::One,
        Attrs::option().short("d").default("1"),
    );
    s.arg(ROOT, "no_color", Kind::Flag, opt(""));
    s.arg(ROOT, "path", Kind::One, pos());
    s.arg(ROOT, "row", Kind::Maybe, pos());
    s.arg(ROOT, "files", Kind::Many, pos());
    s
}

#[test]
fn kebab_case_names() {
    let mut s = Spec::new("tool", "");
    let sub_id = s.sub(ROOT, "deck-live", "");
    assert!(s.find_child(ROOT, "deck-live") == Some(sub_id));
    s.arg(ROOT, "DeckLive", Kind::Flag, opt(""));
    s.arg(ROOT, "no_color", Kind::Flag, opt(""));
    s.arg(ROOT, "noColor", Kind::One, opt(""));
    s.arg(ROOT, "path", Kind::Flag, opt(""));
    let h = s.help(ROOT, HelpLevel::Long);
    assert!(h.contains("--deck-live"));
    assert!(h.contains("--no-color <NOCOLOR>"));
    assert!(h.contains("--path"));
}

#[test]
fn options_positionals_and_defaults() {
    let args = ["a.txt", "-d", "3", "7", "x", "y"];
    let got = {
        let m = matches(viewer(), &args).unwrap();
        let depth = last(&m.texts(ROOT, "depth"));
        let path = last(&m.texts(ROOT, "path"));
        let row = last(&m.texts(ROOT, "row"));
        let files = m.texts(ROOT, "files").join(",");
        let color = m.texts(ROOT, "no_color").len();
        format!("{} {} {} {} {}", depth, path, row, files, color)
    };
    assert!(got == "3 a.txt 7 x,y 0");
    let bare = ["b.txt", "--no-color"];
    let defaulted = {
        let m = matches(viewer(), &bare).unwrap();
        format!(
            "{} {} {}",
            last(&m.texts(ROOT, "depth")),
            m.texts(ROOT, "no_color").len(),
            m.texts(ROOT, "files").len()
        )
    };
    assert!(defaulted == "1 1 0");
}

#[test]
fn an_argument_the_command_does_not_declare_is_a_miss() {
    let m = matches(viewer(), &["a.txt", "-d", "3"]).unwrap();
    assert!(m.texts(ROOT, "nope").is_empty());
    assert!(m.texts(ROOT, "depth").len() == 1);
    assert!(
        head(m.invalid(ROOT, "nope", "deep", "a number", "").message)
            == "'nope' is not an argument of 'viewer'"
    );
}

#[test]
fn a_command_id_from_another_spec_that_does_not_exist_here_reads_as_empty_and_zero() {
    let m = matches(viewer(), &["-d", "3", "a.txt"]).unwrap();
    let mut other = Spec::new("other", "");
    let foreign = other.sub(ROOT, "extra", "Extra.");
    assert!(m.texts(ROOT, "depth") == ["3"]);
    assert!(m.count(ROOT, "depth") == 1);
    assert!(m.texts(foreign, "depth").is_empty());
    assert!(m.count(foreign, "depth") == 0);
}

#[test]
fn a_subcommand_is_chosen_by_name() {
    let mut s = Spec::new("app", "");
    let add = s.sub(ROOT, "add", "Adds one.");
    let rm = s.sub(ROOT, "rm", "Removes one.");
    s.arg(rm, "name", Kind::One, pos());
    assert!(s.find_child(ROOT, "add") == Some(add));
    assert!(s.find_child(ROOT, "rm") == Some(rm));
    assert!(add != rm && add != ROOT && rm != ROOT);
    let args = ["rm", "old"];
    let got = {
        let m = matches(s, &args).unwrap();
        let c = m.chosen(ROOT);
        format!(
            "{} {} {}",
            m.spec.command_name(c),
            last(&m.texts(c, "name")),
            m.spec.command_name(c).is_empty()
        )
    };
    assert!(got == "rm old false");
}

#[test]
fn a_command_has_one_default_action() {
    let mut s = Spec::new("notes", "");
    let sub_id = s.sub(ROOT, "new", "Writes one.");
    assert!(s.find_child(ROOT, "new") == Some(sub_id));
    assert!(s.usage(ROOT) == "Usage: notes <COMMAND>");
    let first = s.default_sub(ROOT, "Opens notes.");
    let again = s.default_sub(ROOT, "ignored");
    assert!(first != ROOT && first != sub_id);
    assert!(again == first);
    assert!(s.cmds.len() == 3);
    assert!(s.usage(ROOT) == "Usage: notes [COMMAND]");
    assert!(
        s.help(ROOT, HelpLevel::Long)
            .starts_with("Opens notes.\n\n")
    );
}

#[test]
fn how_an_argument_is_written() {
    let mut s = Spec::new("viewer", "");
    s.arg(ROOT, "depth", Kind::One, opt("d"));
    s.arg(ROOT, "no_color", Kind::Flag, opt(""));
    s.arg(ROOT, "path", Kind::One, pos());
    s.arg(ROOT, "row", Kind::Maybe, pos());
    s.arg(ROOT, "files", Kind::Many, pos());
    assert!(s.usage(ROOT) == "Usage: viewer [OPTIONS] --depth <DEPTH> <PATH> [ROW] [FILES]...");
    assert!(s.help(ROOT, HelpLevel::Long).contains("      --no-color"));
}

#[test]
fn an_invalid_value_names_the_option() {
    let args = ["a.txt"];
    let got = {
        let m = matches(viewer(), &args).unwrap();
        head(m.invalid(ROOT, "depth", "deep", "a number", "").message)
    };
    assert!(got == "invalid value 'deep' for '--depth <DEPTH>': expected a number");
}

#[test]
fn an_unknown_option_is_an_error() {
    let args = ["a.txt", "--wide"];
    let u = refused(matches(viewer(), &args));
    assert!(u.code == 2 && head(&u.message) == "unexpected argument '--wide' found");
}

fn lens() -> Spec {
    let mut s = Spec::new("lens", "");
    s.arg(
        ROOT,
        "path",
        Kind::One,
        Attrs::positional().help("The file to open"),
    );
    s.arg(
        ROOT,
        "depth",
        Kind::One,
        Attrs::option()
            .short("d")
            .default("1")
            .help("How deep to expand"),
    );
    s.arg(
        ROOT,
        "no_color",
        Kind::Flag,
        Attrs::flag().help("Print without color"),
    );
    s
}

fn lens_error(line: &str) -> String {
    says(matches(lens(), &argv(line)))
}

#[test]
fn each_argv_mistake_has_its_own_message() {
    assert!(lens_error("-d 2") == "the following required arguments were not provided:\n  <PATH>");
    assert!(lens_error("a.txt b.txt") == "unexpected argument 'b.txt' found");
    assert!(lens_error("a.txt -x") == "unexpected argument '-x' found");
    assert!(
        lens_error("a.txt -d") == "a value is required for '--depth <DEPTH>' but none was supplied"
    );
    assert!(
        lens_error("a.txt -d 1 -d 2")
            == "the argument '--depth <DEPTH>' cannot be used multiple times"
    );
    assert!(
        lens_error("a.txt --no-color=yes")
            == "unexpected value 'yes' for '--no-color' found; no more were expected"
    );
    assert!(lens_error("a.txt --depth=2") == "ok");
}

#[test]
fn help_lists_arguments_then_options() {
    assert!(
        lens().help(ROOT, HelpLevel::Long)
            == "Usage: lens [OPTIONS] <PATH>\n\nArguments:\n  <PATH>  The file to open\n\nOptions:\n  -d, --depth <DEPTH>  How deep to expand [default: 1]\n      --no-color       Print without color\n  -h, --help           Print help\n"
    );
}

#[test]
fn help_pads_non_ascii_command_and_option_columns_by_unicode_display_width() {
    let mut s = Spec::new("app", "");
    s.sub(ROOT, "résumé", "Accented six-cell command");
    s.sub(ROOT, "编译", "Four-cell CJK command");
    s.sub(ROOT, "inspect", "Seven-cell ASCII command");
    s.arg(
        ROOT,
        "cafe",
        Kind::Flag,
        Attrs::flag()
            .short("é")
            .long("café")
            .help("Accented option"),
    );
    s.arg(
        ROOT,
        "rocket",
        Kind::Flag,
        Attrs::flag().long("🚀").help("Two-cell emoji option"),
    );
    assert!(
        s.help(ROOT, HelpLevel::Long)
            == "Usage: app [OPTIONS] <COMMAND>\n\nCommands:\n  résumé   Accented six-cell command\n  编译     Four-cell CJK command\n  inspect  Seven-cell ASCII command\n\nOptions:\n  -é, --café  Accented option\n      --🚀    Two-cell emoji option\n  -h, --help  Print help\n"
    );
}

#[test]
fn a_number_that_does_not_read_says_what_was_expected() {
    let bad = expected(read_u64("12x"));
    assert!(bad == "a number");
    let big = expected(read_u64("18446744073709551616"));
    assert!(big == "a number at most 18446744073709551615");
    let ok = read_u64("42").unwrap();
    assert!(ok == 42);
}

fn notes() -> Spec {
    let mut s = Spec::new("notes", "");
    let open = s.default_sub(ROOT, "Opens notes.");
    s.arg(open, "folders", Kind::Many, pos());
    let new = s.sub(ROOT, "new", "Writes one.");
    s.arg(new, "title", Kind::One, pos());
    s
}

fn notes_run(line: &str, field: &str) -> String {
    let args = argv(line);
    {
        let m = matches(notes(), &args).unwrap();
        let c = m.chosen(ROOT);
        format!(
            "{}|{}|{}",
            m.spec.usage(c),
            m.spec.command_name(c).is_empty(),
            last(&m.texts(c, field))
        )
    }
}

#[test]
fn no_subcommand_name_runs_the_default_action() {
    assert!(notes_run("", "folders") == "Usage: notes [FOLDERS]...\n       notes <COMMAND>|true|");
    assert!(
        notes_run("work home", "folders")
            == "Usage: notes [FOLDERS]...\n       notes <COMMAND>|true|home"
    );
    assert!(notes_run("new Plans", "title") == "Usage: notes new <TITLE>|false|Plans");
}

#[test]
fn the_default_action_is_shown_as_its_parent() {
    let mut s = notes();
    let open_id = s.default_sub(ROOT, "");
    let new_id = s.find_child(ROOT, "new").unwrap();
    assert!(s.usage(ROOT) == "Usage: notes [FOLDERS]...\n       notes <COMMAND>");
    assert!(s.usage(open_id) == "Usage: notes [FOLDERS]...\n       notes <COMMAND>");
    assert!(s.usage(new_id) == "Usage: notes new <TITLE>");
}

#[test]
fn a_default_action_s_operands_and_the_command_take_separate_usage_lines() {
    assert!(
        notes()
            .help(ROOT, HelpLevel::Long)
            .contains("Usage: notes [FOLDERS]...\n       notes <COMMAND>\n\n")
    );
}

/// The exit code `matches` fails with for `line` under `lens`, or 9 when it matched.
fn lens_code(line: &str) -> u8 {
    matches(lens(), &argv(line)).map_or_else(|u| u.code, |_| 9)
}

#[test]
fn help_exits_0_and_a_mistake_exits_2() {
    assert!(lens_code("--help") == 0);
    assert!(lens_code("-h") == 0);
    assert!(lens_code("a.txt -h") == 0);
    assert!(lens_code("a.txt --wide") == 2);
    assert!(lens_code("a.txt") == 9);
}

#[test]
fn a_repeated_option_keeps_every_value_in_order() {
    let mut s = Spec::new("tag", "");
    s.arg(ROOT, "tag", Kind::Many, opt("t"));
    let args = ["-t", "a", "--tag", "b", "-tc"];
    let got = { matches(s, &args).unwrap().texts(ROOT, "tag").join(",") };
    assert!(got == "a,b,c");
    assert!(last(&[]).is_empty());
}

#[test]
fn i64_value_read_parses_signed_values_and_reports_malformed_and_overflow() {
    assert!(read::<i64>(&["-17"]) == Ok(-17));
    let bad = expected(read::<i64>(&["12x"]));
    assert!(bad == "a whole number");
    let over = expected(read::<i64>(&["-9223372036854775809"]));
    assert!(over == "a number from -9223372036854775808 to 9223372036854775807");
}

#[test]
fn show_renders_help_verbatim_and_wraps_errors_with_usage() {
    let page = Usage {
        message: "Help text".into(),
        usage: "Usage: x".into(),
        code: 0,
        kind: UsageKind::Help(HelpLevel::Short),
    };
    assert!(page.message == "Help text");
    let refused = refused(matches(Spec::new("x", ""), &["--bogus"]));
    assert!(
        refused.message
            == "error: unexpected argument '--bogus' found\n\nUsage: x\n\nFor more information, try '--help'.\n"
    );
}

#[test]
fn non_ascii_short_flags_report_a_clean_usage_error_instead_of_a_utf_8_boundary_trap() {
    assert!(lens_code("-é") == 2);
    assert!(lens_code("-🔥") == 2);
    let msg1 = says(matches(lens(), &["-é"]));
    assert!(msg1 == "unexpected argument '-é' found");
    let mut s = Spec::new("tag", "");
    s.arg(ROOT, "verbose", Kind::Flag, Attrs::flag().short("v"));
    s.arg(ROOT, "tag", Kind::Many, opt("t"));
    let msg2 = says(matches(s.clone(), &["-vé"]));
    assert!(msg2 == "unexpected argument '-é' found");
    let got = { matches(s, &["-té"]).unwrap().texts(ROOT, "tag").join(",") };
    assert!(got == "é");
}

#[test]
fn count_hits_and_saturating_count_u8_u16_u32_handle_absent_repeated_and_255_hits() {
    let mut s = Spec::new("rg", "");
    s.arg(ROOT, "unrestricted", Kind::Flag, Attrs::count().short("u"));
    s.arg(ROOT, "verbose", Kind::Flag, Attrs::count().short("v"));
    let mut args = vec!["-u"; 300];
    args.push("-vv");
    args.push("--verbose");
    let m = matches(s, &args).unwrap();
    assert!(m.count(ROOT, "unrestricted") == 300);
    assert!(m.count_u8(ROOT, "unrestricted") == 255u8);
    assert!(m.count_u16(ROOT, "unrestricted") == 300u16);
    assert!(m.count_u32(ROOT, "unrestricted") == 300u32);
    assert!(m.count(ROOT, "verbose") == 3);
    assert!(m.count_u8(ROOT, "verbose") == 3u8);
    assert!(m.count(ROOT, "missing") == 0);
    assert!(m.count_u8(ROOT, "missing") == 0u8);
    assert!(m.count_u16(ROOT, "missing") == 0u16);
    assert!(m.count_u32(ROOT, "missing") == 0u32);
}

#[test]
fn negatable_hand_built_spec_ignores_no_long_names_and_formats_help() {
    let mut s = Spec::new("tool", "");
    s.arg(
        ROOT,
        "heading",
        Kind::Flag,
        Attrs::flag()
            .short("H")
            .negatable(true)
            .help("Show heading"),
    );
    s.arg(
        ROOT,
        "no_color",
        Kind::Flag,
        Attrs::flag().negatable(true).help("Already negated"),
    );
    s.arg(
        ROOT,
        "depth",
        Kind::One,
        Attrs::option().value_name("NUM").help("Max depth"),
    );
    let h = s.help(ROOT, HelpLevel::Long);
    assert!(h.contains("  -H, --[no-]heading  Show heading\n"));
    assert!(h.contains("      --no-color      Already negated\n"));
    assert!(h.contains("      --depth <NUM>   Max depth\n"));
    let bad_no_no = says(matches(s.clone(), &["--depth", "1", "--no-no-color"]));
    assert!(bad_no_no == "unexpected argument '--no-no-color' found");
    let bad_no_depth = says(matches(s.clone(), &["--no-depth"]));
    assert!(bad_no_depth == "unexpected argument '--no-depth' found");
    let bad_val = says(matches(s, &["--depth", "1", "--no-heading=yes"]));
    assert!(bad_val == "unexpected value 'yes' for '--no-heading' found; no more were expected");
}

#[test]
fn parent_shadowing_h_suppresses_h_in_child_subcommand_help() {
    let mut s = Spec::new("du", "");
    s.arg(
        ROOT,
        "human",
        Kind::Flag,
        Attrs::flag().short("h").help("Human sizes"),
    );
    let sub_id = s.sub(ROOT, "scan", "Scan a tree");
    s.arg(
        sub_id,
        "fast",
        Kind::Flag,
        Attrs::flag().short("f").help("Fast pass"),
    );
    let root_h = s.help(ROOT, HelpLevel::Long);
    assert!(
        root_h.contains("-h, --human")
            && root_h.contains("      --help   Print help")
            && !root_h.contains("-h, --help")
    );
    let sub_h = s.help(sub_id, HelpLevel::Long);
    assert!(sub_h.contains("      --help  Print help") && !sub_h.contains("-h, --help"));
    let m = matches(s, &["scan", "-h", "-f"]).unwrap();
    assert!(m.count(ROOT, "human") == 1 && m.count(sub_id, "fast") == 1);
}

#[test]
fn read_u64_and_i64_value_read_handle_leading_plus_overflow_zeros_and_strict_whitespace() {
    assert!(read_u64("+0").unwrap() == 0);
    assert!(read_u64("+1").unwrap() == 1);
    assert!(read_u64("+42").unwrap() == 42);
    assert!(read_u64("+18446744073709551615").unwrap() == u64::MAX);
    assert!(read_u64("00000000000000000000000042").unwrap() == 42);
    assert!(read_u64("+00000000000000000000000042").unwrap() == 42);
    for bad_u in [
        "", "+", "++1", "+-1", "-+1", "-0", "-1", " 5", "5 ", "\t5", "1_0", "0x10", "1.5",
    ] {
        let exp = expected(read_u64(bad_u));
        assert!(exp == "a number");
    }
    for over_u in [
        "18446744073709551616",
        "+18446744073709551616",
        "99999999999999999999999",
        "+99999999999999999999999",
    ] {
        let exp = expected(read_u64(over_u));
        assert!(exp == "a number at most 18446744073709551615");
    }
    assert!(read::<i64>(&["-0"]).unwrap() == 0i64);
    assert!(read::<i64>(&["+0"]).unwrap() == 0i64);
    assert!(read::<i64>(&["+42"]).unwrap() == 42i64);
    assert!(read::<i64>(&["+9223372036854775807"]).unwrap() == i64::MAX);
    for bad_i in ["", "+", "-", "++1", "--1", "+-1", " -5", "-5 "] {
        let exp = expected(read::<i64>(&[bad_i]));
        assert!(exp == "a whole number");
    }
    for over_i in [
        "9223372036854775808",
        "+9223372036854775808",
        "-9223372036854775809",
        "99999999999999999999999",
        "-99999999999999999999999",
    ] {
        let exp = expected(read::<i64>(&[over_i]));
        assert!(exp == "a number from -9223372036854775808 to 9223372036854775807");
    }
}

#[test]
fn double_dash_literal_boundary_is_recorded_on_positional_hits_and_raw_operands() {
    let mut s = Spec::new("diff", "");
    s.arg(ROOT, "unified", Kind::Flag, Attrs::flag().short("u"));
    s.arg(ROOT, "files", Kind::Many, pos());
    let m = matches(s, &["-u", "-", "a.txt", "--", "-", "--", "-u"]).unwrap();
    let ops = m.raw_operands(ROOT, "files");
    assert!(ops.len() == 5);
    assert!(
        ops[0]
            == RawOperand {
                path: os("-"),
                after_double_dash: false
            }
            && ops[0].is_stdin()
    );
    assert!(
        ops[1]
            == RawOperand {
                path: os("a.txt"),
                after_double_dash: false
            }
            && !ops[1].is_stdin()
    );
    assert!(
        ops[2]
            == RawOperand {
                path: os("-"),
                after_double_dash: true
            }
            && !ops[2].is_stdin()
    );
    assert!(
        ops[3]
            == RawOperand {
                path: os("--"),
                after_double_dash: true
            }
    );
    assert!(
        ops[4]
            == RawOperand {
                path: os("-u"),
                after_double_dash: true
            }
    );
    assert!(!m.positional_after_dd(0));
    assert!(!m.positional_after_dd(1));
    assert!(m.positional_after_dd(2));
    assert!(m.positional_after_dd(3));
    assert!(m.positional_after_dd(4));
    assert!(!m.positional_after_dd(5));
    assert!(
        m.raw_operands(ROOT, "files").pop()
            == Some(RawOperand {
                path: os("-u"),
                after_double_dash: true
            })
    );
    assert!(
        m.raw_operands(ROOT, "files").pop().unwrap()
            == RawOperand {
                path: os("-u"),
                after_double_dash: true
            }
    );
    assert!(m.raw_operands(ROOT, "missing").pop().is_none());
}

#[test]
fn multi_arity_pair_arity_3_and_single_pair_options_parse_group_format_help_and_reject_short_counts()
 {
    let mut s = Spec::new("bjq", "");
    s.arg(
        ROOT,
        "arg",
        Kind::Many,
        Attrs::option()
            .short("a")
            .long("arg")
            .arity(2)
            .value_name("NAME VALUE")
            .help("Bind string variable"),
    );
    s.arg(
        ROOT,
        "triple",
        Kind::Many,
        Attrs::option()
            .arity(3)
            .value_name("A B C")
            .help("Three tokens"),
    );
    s.arg(
        ROOT,
        "one_pair",
        Kind::Maybe,
        Attrs::option().arity(2).help("Single pair"),
    );
    let h = s.help(ROOT, HelpLevel::Long);
    assert!(h.contains("  -a, --arg <NAME> <VALUE>              Bind string variable\n"));
    assert!(h.contains("      --triple <A> <B> <C>              Three tokens\n"));
    assert!(h.contains("      --one-pair <ONE_PAIR> <ONE_PAIR>  Single pair\n"));
    let m = matches(
        s.clone(),
        &[
            "--arg",
            "k1",
            "-1",
            "-a",
            "k2",
            "--",
            "--arg=k3",
            "v3",
            "-ak4",
            "v4",
            "--triple",
            "x",
            "y",
            "z",
            "--one-pair",
            "p",
            "q",
        ],
    )
    .unwrap();
    let ps = m.pairs(ROOT, "arg");
    assert!(ps.len() == 4);
    assert!(ps[0].0 == "k1" && ps[0].1 == "-1");
    assert!(ps[1].0 == "k2" && ps[1].1 == "--");
    assert!(ps[2].0 == "k3" && ps[2].1 == "v3");
    assert!(ps[3].0 == "k4" && ps[3].1 == "v4");
    assert!(m.count(ROOT, "arg") == 4);
    assert!(m.texts(ROOT, "arg") == ["k1", "-1", "k2", "--", "k3", "v3", "k4", "v4"]);
    assert!(m.groups(ROOT, "triple") == [["x", "y", "z"]]);
    assert!(m.groups(ROOT, "triple").pop() == Some(vec!["x".into(), "y".into(), "z".into()]));
    assert!(m.pairs(ROOT, "one_pair").pop() == Some(("p".into(), "q".into())));
    let miss0 = says(matches(s.clone(), &["--arg"]));
    assert!(miss0 == "2 values are required for '--arg <NAME> <VALUE>' but none were supplied");
    let miss1 = says(matches(s.clone(), &["--arg", "only_k"]));
    assert!(miss1 == "2 values are required for '--arg <NAME> <VALUE>' but only 1 was supplied");
    let miss2 = says(matches(s.clone(), &["--triple", "a", "b"]));
    assert!(miss2 == "3 values are required for '--triple <A> <B> <C>' but only 2 were supplied");
    let dup = says(matches(
        s,
        &["--one-pair", "a", "b", "--one-pair", "c", "d"],
    ));
    assert!(dup == "the argument '--one-pair <ONE_PAIR> <ONE_PAIR>' cannot be used multiple times");
}

/// A hand-built command whose option and flag answer to extra long names.
fn aliased() -> Spec {
    let mut s = Spec::new("aliased", "");
    s.arg(
        ROOT,
        "depth",
        Kind::One,
        Attrs::option()
            .short("d")
            .aliases(&["max-depth", "md"])
            .help("How deep"),
    );
    s.arg(
        ROOT,
        "page",
        Kind::Flag,
        Attrs::flag()
            .aliases(&["pager"])
            .negatable(true)
            .help("Page it"),
    );
    s
}

#[test]
fn an_option_and_a_flag_answer_to_every_alias_in_their_argrole() {
    let primary = matches(aliased(), &["--depth", "2"]).unwrap();
    assert!(last(&primary.texts(ROOT, "depth")) == "2");
    let alias = matches(aliased(), &["--max-depth", "3"]).unwrap();
    assert!(last(&alias.texts(ROOT, "depth")) == "3");
    let equals = matches(aliased(), &["--md=4"]).unwrap();
    assert!(last(&equals.texts(ROOT, "depth")) == "4");
    let flag_alias = matches(aliased(), &["--pager", "--depth", "1"]).unwrap();
    assert!(flag_alias.texts(ROOT, "page").join(",") == "true");
    let negated_alias = matches(aliased(), &["--no-pager", "--depth", "1"]).unwrap();
    assert!(negated_alias.texts(ROOT, "page").join(",") == "false");
    let not_negatable = says(matches(aliased(), &["--no-md"]));
    assert!(not_negatable == "unexpected argument '--no-md' found");
    let twice = says(matches(aliased(), &["--depth", "1", "--max-depth", "2"]));
    assert!(twice == "the argument '--depth <DEPTH>' cannot be used multiple times");
}

#[test]
fn usage_and_errors_keep_the_primary_name_while_help_lists_every_alias() {
    let s = aliased();
    assert!(s.usage(ROOT) == "Usage: aliased [OPTIONS] --depth <DEPTH>");
    assert!(
        s.help(ROOT, HelpLevel::Long)
            == "Usage: aliased [OPTIONS] --depth <DEPTH>\n\nOptions:\n  -d, --depth, --max-depth, --md <DEPTH>  How deep\n      --[no-]page, --[no-]pager           Page it\n  -h, --help                              Print help\n"
    );
    let bad = matches(aliased(), &["--md", "deep"]).unwrap();
    assert!(
        head(bad.invalid(ROOT, "depth", "deep", "a number", "").message)
            == "invalid value 'deep' for '--depth <DEPTH>': expected a number"
    );
}

#[test]
fn sub_aliased_enters_a_command_by_any_of_its_names_and_lists_them_in_help() {
    let mut s = Spec::new("remote", "");
    let get = s.sub_aliased(ROOT, "get", &["info", "show"], "Show one");
    s.arg(get, "key", Kind::One, pos());
    let del = s.sub(ROOT, "delete", "Remove one");
    s.arg(del, "key", Kind::One, pos());
    assert!(s.find_child(ROOT, "info") == Some(get));
    assert!(s.find_child(ROOT, "show") == Some(get));
    assert!(s.find_child(ROOT, "nope").is_none());
    let m = matches(s.clone(), &["show", "app.main"]).unwrap();
    let c = m.chosen(ROOT);
    assert!(m.spec.command_name(c) == "get");
    assert!(last(&m.texts(c, "key")) == "app.main");
    assert!(
        s.help(ROOT, HelpLevel::Long)
            == "Usage: remote <COMMAND>\n\nCommands:\n  get, info, show  Show one\n  delete           Remove one\n\nOptions:\n  -h, --help  Print help\n"
    );
}

#[test]
fn kebab_name_is_acronym_aware() {
    assert!(kebab_name("HTTPServer") == "http-server");
    assert!(kebab_name("noColor") == "no-color");
    assert!(kebab_name("no_color") == "no-color");
    assert!(kebab_name("Utf16Be") == "utf16-be");
    assert!(kebab_name("IOError") == "io-error");
    assert!(kebab_name("max_count") == "max-count");
    assert!(kebab_name("u8") == "u8");
    assert!(kebab_name("enableHTTP2") == "enable-http2");
}

#[test]
fn kebab_name_passes_non_ascii_scalars_through_instead_of_trapping() {
    assert!(kebab_name("café") == "café");
    assert!(kebab_name("caféHTTP") == "café-http");
    assert!(kebab_name("HTTPRéponse") == "http-réponse");
    assert!(kebab_name("naïve_name") == "naïve-name");
    assert!(kebab_name("straße") == "straße");
}

#[test]
fn typed_arena_handles_root_command_ids_and_arg_lookup() {
    let mut s = Spec::new("tool", "");
    let depth = s.arg(ROOT, "depth", Kind::One, opt("d"));
    let quiet = s.arg(ROOT, "quiet", Kind::Flag, opt(""));
    let scan = s.sub(ROOT, "scan", "Scan.");
    assert!(s.find_arg(ROOT, "depth") == Some(depth));
    assert!(depth != quiet);
    assert!(s.find_arg(ROOT, "missing").is_none());
    assert!(s.find_child(ROOT, "scan") == Some(scan));
    assert!(scan != ROOT);
    assert!(s.find_child(ROOT, "missing").is_none());
}

#[test]
fn spec_find_option_accepts_complete_long_s_and_exact_token_aliases_and_rejects_bare_names() {
    let mut s = Spec::new("tool", "");
    let output = s.arg(
        ROOT,
        "output",
        Kind::One,
        Attrs::option()
            .short("o")
            .long("output")
            .aliases(&["+o", "-safe"]),
    );
    let verbose = s.arg(
        ROOT,
        "verbose",
        Kind::Flag,
        Attrs::flag().short("v").long("verbose").aliases(&["loud"]),
    );
    assert!(s.find_option(ROOT, "--output") == Some(output));
    assert!(s.find_option(ROOT, "-o") == Some(output));
    assert!(s.find_option(ROOT, "+o") == Some(output));
    assert!(s.find_option(ROOT, "-safe") == Some(output));
    assert!(s.find_option(ROOT, "--verbose") == Some(verbose));
    assert!(s.find_option(ROOT, "-v") == Some(verbose));
    assert!(s.find_option(ROOT, "--loud") == Some(verbose));
    assert!(s.find_option(ROOT, "output").is_none());
    assert!(s.find_option(ROOT, "o").is_none());
    assert!(s.find_option(ROOT, "").is_none());
    assert!(s.find_option(ROOT, "--missing").is_none());
}

#[test]
fn spec_find_child_and_spec_find_arg_return_none_for_an_unknown_name() {
    let mut s = Spec::new("tool", "");
    let depth = s.arg(ROOT, "depth", Kind::One, opt("d"));
    assert!(s.find_child(ROOT, "missing").is_none());
    assert!(s.find_arg(ROOT, "missing").is_none());
    assert!(s.find_arg(ROOT, "depth") == Some(depth));
}

#[test]
fn spec_field_and_spec_command_name_name_what_an_id_refers_to() {
    let mut s = Spec::new("tool", "");
    let depth = s.arg(ROOT, "depth", Kind::One, opt("d"));
    let scan = s.sub(ROOT, "scan", "");
    assert!(s.field(depth) == "depth");
    assert!(s.command_name(ROOT) == "tool");
    assert!(s.command_name(scan) == "scan");
}

#[test]
fn matches_indexes_hits_per_argument() {
    let mut s = Spec::new("tag", "");
    s.arg(ROOT, "tag", Kind::Many, opt("t"));
    s.arg(ROOT, "verbose", Kind::Flag, Attrs::flag().short("v"));
    let m = matches(s.clone(), &["-t", "a", "-v", "-t", "b"]).unwrap();
    assert!(m.count(ROOT, "tag") == 2);
    assert!(m.count(ROOT, "verbose") == 1);
    assert!(m.texts(ROOT, "tag") == ["a", "b"]);
}

fn delimited() -> Spec {
    let mut s = Spec::new("tags", "");
    s.arg(
        ROOT,
        "tag",
        Kind::Many,
        Attrs::option().short("t").delimiter(","),
    );
    s
}

#[test]
fn delimiter_splits_every_value_token() {
    let m = matches(delimited(), &["-t", "a,b", "--tag", "c", "-td,e"]).unwrap();
    assert!(m.texts(ROOT, "tag") == ["a", "b", "c", "d", "e"]);
    assert!(m.count(ROOT, "tag") == 3);
    assert!(m.groups(ROOT, "tag") == [vec!["a", "b"], vec!["c"], vec!["d", "e"]]);
}

fn verify() -> Spec {
    let mut s = Spec::new("gate", "");
    s.arg(
        ROOT,
        "verify",
        Kind::Maybe,
        Attrs::option().long("verify").default_missing("auto"),
    );
    s.arg(ROOT, "json", Kind::Flag, Attrs::flag().long("json"));
    s
}

#[test]
fn default_missing_reads_a_fallback_and_never_takes_the_next_word() {
    assert!(
        matches(verify(), &["--verify"])
            .unwrap()
            .texts(ROOT, "verify")
            == ["auto"]
    );
    assert!(
        matches(verify(), &["--verify=full"])
            .unwrap()
            .texts(ROOT, "verify")
            == ["full"]
    );
    let m = matches(verify(), &["--verify", "--json"]).unwrap();
    assert!(m.texts(ROOT, "verify") == ["auto"] && m.count(ROOT, "json") == 1);
    let stray = says(matches(verify(), &["--verify", "extra"]));
    assert!(stray == "unexpected argument 'extra' found");
}

fn encoder() -> Spec {
    let mut s = Spec::new("enc", "");
    s.arg(
        ROOT,
        "encoding",
        Kind::Maybe,
        Attrs::option()
            .short("E")
            .default("auto")
            .negate(&["--no-encoding"]),
    );
    s.arg(
        ROOT,
        "line_number",
        Kind::Flag,
        Attrs::flag()
            .short("n")
            .long("line-number")
            .negate(&["-N", "--no-line-number"]),
    );
    s
}

#[test]
fn negate_resets_an_option_and_turns_a_flag_off() {
    assert!(
        matches(encoder(), &["-E", "utf-8"])
            .unwrap()
            .texts(ROOT, "encoding")
            == ["utf-8"]
    );
    // A reset leaves the option as unset as one never given, so its declared default answers.
    assert!(
        matches(encoder(), &["-E", "utf-8", "--no-encoding"])
            .unwrap()
            .texts(ROOT, "encoding")
            == ["auto"]
    );
    assert!(
        matches(encoder(), &["--no-encoding", "-E", "utf-8"])
            .unwrap()
            .texts(ROOT, "encoding")
            == ["utf-8"]
    );
    assert!(
        last(
            &matches(encoder(), &["-n", "-N"])
                .unwrap()
                .texts(ROOT, "line_number")
        ) == "false"
    );
    assert!(
        last(
            &matches(encoder(), &["-N", "-n"])
                .unwrap()
                .texts(ROOT, "line_number")
        ) == "true"
    );
}

fn pretty() -> Spec {
    let mut s = Spec::new("paint", "");
    s.arg(
        ROOT,
        "pretty",
        Kind::Flag,
        Attrs::flag()
            .short("p")
            .expand(&["--color=always", "--heading", "--line-number"]),
    );
    s.arg(ROOT, "color", Kind::One, Attrs::option().long("color"));
    s.arg(ROOT, "heading", Kind::Flag, Attrs::flag().long("heading"));
    s.arg(
        ROOT,
        "line_number",
        Kind::Flag,
        Attrs::flag().short("n").long("line-number").negate(&["-N"]),
    );
    s
}

#[test]
fn expand_splices_shorthand_tokens_where_the_flag_is_hit() {
    let m = matches(pretty(), &["-p", "-N"]).unwrap();
    assert!(m.texts(ROOT, "pretty") == ["true"]);
    assert!(m.texts(ROOT, "color") == ["always"]);
    assert!(m.count(ROOT, "heading") == 1);
    assert!(last(&m.texts(ROOT, "line_number")) == "false");
    let after = matches(pretty(), &["-N", "-p"]).unwrap();
    assert!(last(&after.texts(ROOT, "line_number")) == "true");
}

fn query() -> Spec {
    let mut s = Spec::new("bfzf", "");
    s.arg(ROOT, "verbose", Kind::Flag, Attrs::flag().short("v"));
    s.arg(
        ROOT,
        "query",
        Kind::Many,
        Attrs::positional().allow_hyphen_values(true),
    );
    s
}

#[test]
fn allow_hyphen_values_keeps_hyphen_leading_operands_that_name_no_option() {
    let m = matches(query(), &["-v", "-7", "-.a", "-query"]).unwrap();
    assert!(m.count(ROOT, "verbose") == 1);
    let ops = m.raw_operands(ROOT, "query");
    assert!(ops.len() == 3);
    assert!(ops[0].path == b"-7" && ops[1].path == b"-.a" && ops[2].path == b"-query");
    let unknown = says(matches(Spec::new("x", ""), &["-7"]));
    assert!(unknown == "unexpected argument '-7' found");
}

#[test]
fn trailing_var_arg_stops_option_scanning_at_the_first_operand() {
    let mut s = Spec::new("bawk", "");
    s.arg(ROOT, "verbose", Kind::Flag, Attrs::flag().short("v"));
    s.arg(
        ROOT,
        "program",
        Kind::Many,
        Attrs::positional().trailing_var_arg(true),
    );
    let m = matches(s, &["-v", "sum", "-v", "x"]).unwrap();
    assert!(m.count(ROOT, "verbose") == 1);
    assert!(m.texts(ROOT, "program") == ["sum", "-v", "x"]);
}

#[test]
fn trailing_var_arg_distinguishes_literal_from_implicit_pass_through_in_after_double_dash() {
    let mut s = Spec::new("wrap", "");
    s.arg(ROOT, "verbose", Kind::Flag, Attrs::flag().short("v"));
    s.arg(
        ROOT,
        "args",
        Kind::Many,
        Attrs::positional().trailing_var_arg(true),
    );
    // Without literal `--`, flags are absorbed as positionals while after_double_dash stays false
    // and both the first and later bare `-` operands still report is_stdin().
    let m_no_dd = matches(s.clone(), &["-", "--flag", "-v", "-"]).unwrap();
    assert!(m_no_dd.count(ROOT, "verbose") == 0);
    let ops_no_dd = m_no_dd.raw_operands(ROOT, "args");
    assert!(
        ops_no_dd
            == [
                RawOperand {
                    path: os("-"),
                    after_double_dash: false
                },
                RawOperand {
                    path: os("--flag"),
                    after_double_dash: false
                },
                RawOperand {
                    path: os("-v"),
                    after_double_dash: false
                },
                RawOperand {
                    path: os("-"),
                    after_double_dash: false
                },
            ]
    );
    assert!(ops_no_dd[0].is_stdin() && ops_no_dd[3].is_stdin());
    for i in 0..4 {
        assert!(!m_no_dd.positional_after_dd(i));
    }
    let raw_no_dd = m_no_dd.raw_operands(ROOT, "args");
    assert!(raw_no_dd.len() == 4 && raw_no_dd[0].is_stdin() && raw_no_dd[3].is_stdin());
    assert!(!raw_no_dd[1].after_double_dash && !raw_no_dd[2].after_double_dash);
    // Raw-byte matcher preserves the same after_double_dash / is_stdin provenance.
    let raw_argv = [b"foo".to_vec(), b"-".to_vec(), b"--flag".to_vec()];
    let mb = matches_bytes(s.clone(), &raw_argv).unwrap();
    let rops = mb.raw_operands(ROOT, "args");
    assert!(
        rops.len() == 3
            && !rops[0].after_double_dash
            && rops[1].is_stdin()
            && !rops[2].after_double_dash
    );
    // Literal `--` before the first trailing_var_arg operand is consumed and sets after_double_dash
    // for every following operand, without being downgraded after the first absorbed operand.
    let m_dd = matches(s.clone(), &["--", "-", "--flag", "-"]).unwrap();
    let ops_dd = m_dd.raw_operands(ROOT, "args");
    assert!(
        ops_dd
            == [
                RawOperand {
                    path: os("-"),
                    after_double_dash: true
                },
                RawOperand {
                    path: os("--flag"),
                    after_double_dash: true
                },
                RawOperand {
                    path: os("-"),
                    after_double_dash: true
                },
            ]
    );
    assert!(!ops_dd[0].is_stdin() && !ops_dd[2].is_stdin());
    for i in 0..3 {
        assert!(m_dd.positional_after_dd(i));
    }
    let raw_dd = m_dd.raw_operands(ROOT, "args");
    assert!(raw_dd.len() == 3 && !raw_dd[0].is_stdin() && !raw_dd[2].is_stdin());
    assert!(
        raw_dd[0].after_double_dash && raw_dd[1].after_double_dash && raw_dd[2].after_double_dash
    );
    // Literal `--` after trailing_var_arg already started is preserved verbatim as a positional,
    // keeping after_double_dash false and `-` as stdin.
    let m_inner = matches(s, &["foo", "--", "-"]).unwrap();
    let ops_inner = m_inner.raw_operands(ROOT, "args");
    assert!(
        ops_inner
            == [
                RawOperand {
                    path: os("foo"),
                    after_double_dash: false
                },
                RawOperand {
                    path: os("--"),
                    after_double_dash: false
                },
                RawOperand {
                    path: os("-"),
                    after_double_dash: false
                },
            ]
    );
    assert!(ops_inner[2].is_stdin());
    for i in 0..3 {
        assert!(!m_inner.positional_after_dd(i));
    }
    // Once trailing_var_arg activates, later words matching a sibling subcommand do not enter it.
    let mut ws = Spec::new("wrap", "");
    ws.sub(ROOT, "sub", "Subcommand");
    ws.arg(
        ROOT,
        "args",
        Kind::Many,
        Attrs::positional().trailing_var_arg(true),
    );
    assert!(matches(ws.clone(), &["sub"]).unwrap().chosen(ROOT) != ROOT);
    let u = refused(matches(ws, &["foo", "sub"]));
    assert!(matches!(error_of(&u), ParseError::MissingSubcommand { .. }));
    // Non-trailing_var_arg command keeps unchanged `-` vs `-- -` behavior.
    let mut plain = Spec::new("plain", "");
    plain.arg(ROOT, "files", Kind::Many, pos());
    let m_plain = matches(plain, &["-", "--", "-"]).unwrap();
    let ops_plain = m_plain.raw_operands(ROOT, "files");
    assert!(ops_plain.len() == 2);
    assert!(ops_plain[0].is_stdin() && !ops_plain[0].after_double_dash);
    assert!(!ops_plain[1].is_stdin() && ops_plain[1].after_double_dash);
    // A non-repeating trailing_var_arg positional still rejects a following flag-shaped token as
    // UnexpectedArgument (not an unknown flag) while in trailing positional-only mode.
    let mut single = Spec::new("one", "");
    single.arg(
        ROOT,
        "first",
        Kind::One,
        Attrs::positional().trailing_var_arg(true),
    );
    let u = refused(matches(single, &["foo", "--flag"]));
    assert!(
        matches!(error_of(&u), ParseError::UnexpectedArgument { token, .. } if token == "--flag")
    );
}

#[test]
fn early_exit_skips_the_missing_argument_checks() {
    let mut s = Spec::new("files", "");
    s.arg(
        ROOT,
        "type_list",
        Kind::Flag,
        Attrs::flag().long("type-list").early_exit(true),
    );
    s.arg(ROOT, "path", Kind::One, pos());
    assert!(
        matches(s.clone(), &["--type-list"])
            .unwrap()
            .count(ROOT, "type_list")
            == 1
    );
    let missing = says(matches(s, &NONE));
    assert!(missing == "the following required arguments were not provided:\n  <PATH>");
}

#[test]
fn require_and_conflicts_name_both_arguments() {
    let mut s = Spec::new("rel", "");
    s.arg(
        ROOT,
        "fast",
        Kind::Flag,
        Attrs::flag().long("fast").require(&["deep"]),
    );
    s.arg(ROOT, "deep", Kind::Flag, Attrs::flag().long("deep"));
    s.arg(
        ROOT,
        "quiet",
        Kind::Flag,
        Attrs::flag().long("quiet").conflicts(&["deep"]),
    );
    assert!(
        matches(s.clone(), &["--fast", "--deep"])
            .unwrap()
            .count(ROOT, "fast")
            == 1
    );
    let need = says(matches(s.clone(), &["--fast"]));
    assert!(need == "the argument '--fast' requires '--deep'");
    let both = says(matches(s, &["--quiet", "--deep"]));
    assert!(both == "the argument '--quiet' cannot be used with '--deep'");
}

fn config_spec() -> Spec {
    let mut s = Spec::new("tool", "");
    s.arg(
        ROOT,
        "no_config",
        Kind::Flag,
        Attrs::flag().long("no-config").prescan(true),
    );
    s.arg(
        ROOT,
        "config",
        Kind::Maybe,
        Attrs::option().long("config").prescan(true),
    );
    s.arg(ROOT, "verbose", Kind::Flag, Attrs::flag().short("v"));
    s
}

#[test]
fn prescan_records_only_prescan_arguments_and_steps_over_their_values() {
    let hits = config_spec().prescan(&["--config", "x", "-v", "--no-config"]);
    assert!(hits.len() == 2);
    assert!(hits[0].text.as_deref() == Some("x") && hits[1].text.is_none());
    assert!(config_spec().prescan(&["-v"]).is_empty());
    assert!(config_spec().prescan(&["--", "--no-config"]).is_empty());
    assert!(config_spec().prescan(&["--config=inline"]).len() == 1);
}

#[test]
fn raw_operands_keep_provenance_and_stdin_apart() {
    let mut s = Spec::new("bhash", "");
    s.arg(ROOT, "files", Kind::Many, pos());
    let m = matches(s, &["-", "--", "-", "a.txt"]).unwrap();
    let ops = m.raw_operands(ROOT, "files");
    assert!(ops.len() == 3);
    assert!(ops[0].is_stdin() && !ops[1].is_stdin() && !ops[2].is_stdin());
    assert!(ops[0].path == b"-" && ops[1].after_double_dash);
    assert!(
        m.raw_operands(ROOT, "files")
            .pop()
            .unwrap()
            .after_double_dash
    );
    assert!(m.raw_operands(ROOT, "missing").pop().is_none());
}

#[test]
fn env_vals_supply_a_fallback_that_argv_overrides() {
    let mut s = Spec::new("env", "");
    s.arg(
        ROOT,
        "depth",
        Kind::One,
        Attrs::option().long("depth").default("1").env("APP_DEPTH"),
    );
    let mut from_env = matches(s.clone(), &NONE).unwrap();
    from_env.env_vals = vec![env_val("APP_DEPTH", "9")];
    assert!(from_env.texts(ROOT, "depth") == ["9"]);
    let mut from_argv = matches(s, &["--depth", "3"]).unwrap();
    from_argv.env_vals = vec![env_val("APP_DEPTH", "9")];
    assert!(from_argv.texts(ROOT, "depth") == ["3"]);
}

#[test]
fn matches_bytes_reads_raw_argv_reports_1_based_non_aliasing_utf_8_errors_and_preserves_raw_bytes_options_pairs_and_operands()
 {
    let words = [os("-v"), os("-7")];
    let m = matches_bytes(query(), &words).unwrap();
    assert!(m.count(ROOT, "verbose") == 1);
    assert!(m.texts(ROOT, "query") == ["-7"]);
    let raw = b"p\xff".to_vec();
    let bad = [os("ok"), raw];
    let msg = says(matches_bytes(query(), &bad));
    assert!(msg == "argument 2 is not valid UTF-8 (byte 1: 0xff)");
    // Valid literal U+FFFD (\xEF\xBF\xBD) is accepted without false rejection.
    let fffd = [os("photo_\u{fffd}.png")];
    let m_fffd = matches_bytes(query(), &fffd).unwrap();
    assert!(m_fffd.texts(ROOT, "query") == ["photo_\u{fffd}.png"]);
    // Overridden last_wins str option still validates earlier non-UTF-8 arguments before overriding.
    let mut s = Spec::new("tool", "");
    s.arg(ROOT, "quiet", Kind::Flag, Attrs::flag().short("q"));
    s.arg(ROOT, "force", Kind::Flag, Attrs::flag().short("f"));
    s.arg(
        ROOT,
        "str_out",
        Kind::Maybe,
        Attrs::option().short("s").long("str-out").last_wins(true),
    );
    s.arg(
        ROOT,
        "raw_out",
        Kind::Maybe,
        Attrs::option()
            .short("o")
            .long("output")
            .last_wins(true)
            .raw_bytes(true),
    );
    s.arg(
        ROOT,
        "slurp",
        Kind::Many,
        Attrs::option()
            .long("slurpfile")
            .arity(2)
            .raw_pair_value(true),
    );
    s.arg(
        ROOT,
        "files",
        Kind::Many,
        Attrs::positional().raw_bytes(true),
    );
    let overridden_bad = [os("-s"), b"a\xfe".to_vec(), os("-s"), os("valid.txt")];
    let ov_msg = says(matches_bytes(s.clone(), &overridden_bad));
    assert!(ov_msg == "argument 2 is not valid UTF-8 (byte 1: 0xfe)");
    assert!(s.next_value_words(b"-qfo/tmp/\xff") == 0);
    assert!(s.next_value_words(b"-qfo") == 1);
    assert!(s.next_value_words(b"--slurpfile") == 2);
    assert!(s.next_value_words(b"--slurpfile=k") == 1);
    {
        let raw_argv = [
            b"-qfo/tmp/out_\xff.zst".to_vec(),
            b"--slurpfile".to_vec(),
            b"key".to_vec(),
            b"/tmp/val_\xfe.json".to_vec(),
            b"--".to_vec(),
            b"-in_\xfe.txt".to_vec(),
            b"-".to_vec(),
        ];
        let mr = matches_bytes(s.clone(), &raw_argv).unwrap();
        assert!(mr.count(ROOT, "quiet") == 1);
        assert!(mr.count(ROOT, "force") == 1);
        assert!(mr.os_paths(ROOT, "raw_out") == [b"/tmp/out_\xff.zst"]);
        let sp = mr.os_path_pairs(ROOT, "slurp");
        assert!(sp.len() == 1 && sp[0].0 == "key" && sp[0].1 == b"/tmp/val_\xfe.json");
        let ops: Vec<RawOperand> = mr.raw_operands(ROOT, "files");
        assert!(ops.len() == 2);
        assert!(ops[0].path == b"-in_\xfe.txt" && ops[0].after_double_dash);
        assert!(ops[1].path == b"-" && ops[1].after_double_dash && !ops[1].is_stdin());
        assert!(mr.hit_arg_nos(ROOT, "files") == [6, 7]);
    }
}

#[test]
fn generic_value_impls_cover_containers_and_scalars() {
    assert!(<Option<bool> as Value>::kind() == Kind::Flag);
    assert!(<Option<String> as Value>::kind() == Kind::Maybe);
    assert!(<Vec<u8> as Value>::kind() == Kind::Many);
    let some: Option<u8> = read::<Option<u8>>(&["7"]).unwrap();
    assert!(some == Some(7u8));
    let none: Option<u8> = read::<Option<u8>>(&NONE).unwrap();
    assert!(none.is_none());
    assert!(read::<Vec<u8>>(&["1", "2"]).unwrap() == [1u8, 2u8]);
    let pair: (u8, u8) = read::<(u8, u8)>(&["3", "4"]).unwrap();
    assert!(pair == (3u8, 4u8));
    assert!(read::<u8>(&["8"]).unwrap() == 8u8);
    assert!(read::<f64>(&["1.5"]).unwrap() == 1.5);
    assert!(read::<i8>(&["-128"]).unwrap() == -128i8);
    let raw_operand = read::<RawOperand>(&["x"]).unwrap();
    assert!(raw_operand.path == b"x" && !raw_operand.after_double_dash);
    let bad = expected(read::<i8>(&["128"]));
    assert!(bad == "a number from -128 to 127");
}

#[test]
fn option_bool_is_a_presence_flag_with_its_own_absent_arm() {
    let mut s = Spec::new("opt", "");
    s.arg(
        ROOT,
        "heading",
        Kind::Flag,
        Attrs::flag().long("heading").negatable(true),
    );
    let absent: Option<bool> =
        <Option<bool>>::read(&matches(s.clone(), &NONE).unwrap().texts(ROOT, "heading")).unwrap();
    assert!(absent.is_none());
    let on: Option<bool> = <Option<bool>>::read(
        &matches(s.clone(), &["--heading"])
            .unwrap()
            .texts(ROOT, "heading"),
    )
    .unwrap();
    assert!(on == Some(true));
    let off: Option<bool> = <Option<bool>>::read(
        &matches(s, &["--no-heading"])
            .unwrap()
            .texts(ROOT, "heading"),
    )
    .unwrap();
    assert!(off == Some(false));
}

#[test]
fn valueerror_detail_defaults_empty_so_older_callers_still_build_one() {
    let b = ValueError::new("x", "a number");
    assert!(b.detail.is_empty());
    let b = ValueError {
        detail: "unknown encoding 'x'".into(),
        ..b
    };
    assert!(b.detail == "unknown encoding 'x'");
}

#[test]
fn narrow_signed_value_impls_report_their_own_range_on_i64_overflow() {
    for raw in [
        "9223372036854775808",
        "-9223372036854775809",
        "99999999999999999999999",
    ] {
        assert!(read::<i8>(&[raw]) == Err(ValueError::new(raw, "a number from -128 to 127")));
        assert!(read::<i16>(&[raw]) == Err(ValueError::new(raw, "a number from -32768 to 32767")));
        assert!(
            read::<i32>(&[raw])
                == Err(ValueError::new(
                    raw,
                    "a number from -2147483648 to 2147483647"
                ))
        );
    }
    let bad = expected(read::<i32>(&["12x"]));
    assert!(bad == "a whole number");
    let empty = expected(read::<i16>(&NONE));
    assert!(empty == "a whole number");
    let later = expected(read::<i8>(&["5", "9223372036854775808"]));
    assert!(later == "a number from -128 to 127");
}

#[test]
fn option_cli_toggle_preserves_cli_kind_toggle_so_bare_flag_does_not_consume_an_operand() {
    assert!(<Option<Toggle> as Value>::kind() == Kind::Toggle);
    let mut s = Spec::new("app", "");
    s.arg(
        ROOT,
        "color",
        <Option<Toggle> as Value>::kind(),
        Attrs::flag().long("color").negatable(true),
    );
    s.arg(ROOT, "file", Kind::Maybe, Attrs::positional());
    let m = matches(s, &["--color", "a.txt"]).unwrap();
    assert!(m.texts(ROOT, "file") == ["a.txt"]);
    let v: Option<Toggle> = <Option<Toggle>>::read(&m.texts(ROOT, "color")).unwrap();
    assert!(v == Some(Toggle { on: true }));
}

#[test]
fn usage_includes_base_required_options_on_split_command_line_when_default_subcommand_has_positionals()
 {
    let mut s = Spec::new("app", "");
    s.arg(ROOT, "token", Kind::One, opt(""));
    let def = s.default_sub(ROOT, "Default action.");
    s.arg(def, "file", Kind::Maybe, pos());
    s.sub(ROOT, "status", "Show status.");
    assert!(
        s.usage(ROOT)
            == "Usage: app [OPTIONS] --token <TOKEN> [FILE]\n       app [OPTIONS] --token <TOKEN> <COMMAND>"
    );
}

#[test]
fn overridden_single_unit_negate_on_inner_command_does_not_shadow_outer_exact_alias() {
    // Long case: root has --foo, mid has exact-token alias "--foo", sub has negate: ["--foo"].
    let mut s = Spec::new("t", "");
    s.arg(ROOT, "r_foo", Kind::Flag, Attrs::flag().long("foo"));
    let mid = s.sub(ROOT, "mid", "");
    s.arg(
        mid,
        "m_alias",
        Kind::Flag,
        Attrs::flag().aliases(&["--foo"]),
    );
    let sub = s.sub(mid, "sub", "");
    s.arg(
        sub,
        "s_flag",
        Kind::Flag,
        Attrs::flag().long("bar").negate(&["--foo"]),
    );
    let m = matches(s, &["mid", "sub", "--foo"]).unwrap();
    assert!(m.hit_arg_nos(mid, "m_alias").len() == 1);
    assert!(m.hit_arg_nos(ROOT, "r_foo").is_empty());
    // Short case: root has exact alias "-n", sub has negate: ["-n"], sub's default child has -n.
    let mut s2 = Spec::new("t", "");
    s2.arg(ROOT, "r_alias", Kind::Flag, Attrs::flag().aliases(&["-n"]));
    let sub2 = s2.sub(ROOT, "sub", "");
    s2.arg(
        sub2,
        "s_flag",
        Kind::Flag,
        Attrs::flag().long("bar").negate(&["-n"]),
    );
    let def2 = s2.default_sub(sub2, "");
    s2.arg(def2, "d_n", Kind::Flag, Attrs::flag().short("n"));
    let m2 = matches(s2, &["sub", "-n"]).unwrap();
    assert!(m2.hit_arg_nos(ROOT, "r_alias").len() == 1);
    assert!(m2.hit_arg_nos(def2, "d_n").is_empty());
}
