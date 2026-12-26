use super::*;
use crate::ErrorStyle;
use crate::help::HelpLevel;
use crate::text::width;

/// The page `lines` join with newlines, ending in the newline every help page ends with.
fn page(lines: &[&str]) -> String {
    format!("{}\n", lines.join("\n"))
}

/// A spec with two subcommands, a nested one, a negatable flag, a defaulted option, and a
/// repeatable positional, carrying the presentation the goldens below were written against: 64
/// columns, a `TUNING` section, `depth` with its accepted values, `verbose` long-only, `path`
/// hidden and `serve` hidden.
fn demo() -> Spec {
    let mut s = Spec::new("app", "Ships things.");
    let add = s.sub(ROOT, "add", "Adds one thing.");
    let serve = s.sub(
        ROOT,
        "serve",
        "Serves things: a long description that goes on and on.",
    );
    s.sub(serve, "deploy", "Deploys it.");
    s.hide(serve);
    s.arg(
        ROOT,
        "verbose",
        Kind::Flag,
        Attrs::flag()
            .short("v")
            .long("verbose")
            .negatable(true)
            .help("Print more.")
            .short_help(false),
    );
    s.arg(
        ROOT,
        "depth",
        Kind::One,
        Attrs::option()
            .short("d")
            .long("depth")
            .default("1")
            .value_name("NUM")
            .help("How deep.")
            .section("TUNING")
            .choices(&["1", "2", "all"]),
    );
    s.arg(
        add,
        "name",
        Kind::One,
        Attrs::option().long("name").help("It's the name."),
    );
    s.arg(
        add,
        "out",
        Kind::One,
        Attrs::option()
            .short("o")
            .long("out")
            .help("Where to write."),
    );
    s.arg(
        ROOT,
        "path",
        Kind::Many,
        Attrs::positional()
            .value_name("PATH")
            .help("Where to look.")
            .hidden(true),
    );
    s.version("app 1.0").wrap(64)
}

#[test]
fn h_keeps_one_line_per_row_and_names_the_tier_with_more() {
    let want = [
        "Ships things.",
        "",
        "Usage: app [OPTIONS] [PATH]... <COMMAND>",
        "",
        "Commands:",
        "  add  Adds one thing.",
        "",
        "TUNING:",
        "  -d, --depth <NUM>  How deep. [default: 1] [possible values: 1,",
        "                     2, all]",
        "",
        "Options:",
        "  -h, --help     Print help",
        "  -V, --version  Print version",
        "",
        "Run 'app --help' for the full reference.",
    ];
    assert!(demo().help(ROOT, HelpLevel::Short) == page(&want));
}

#[test]
fn dashdash_help_shows_the_full_about_and_the_rows_h_defers() {
    let want = [
        "Ships things.",
        "",
        "Usage: app [OPTIONS] [PATH]... <COMMAND>",
        "",
        "Commands:",
        "  add  Adds one thing.",
        "",
        "TUNING:",
        "  -d, --depth <NUM>  How deep. [default: 1] [possible values: 1,",
        "                     2, all]",
        "",
        "Options:",
        "  -v, --[no-]verbose  Print more.",
        "  -h, --help          Print help",
        "  -V, --version       Print version",
        "",
        "Run 'app --help-all' to include hidden options.",
    ];
    assert!(demo().help(ROOT, HelpLevel::Long) == page(&want));
}

#[test]
fn help_footers_skip_tiers_claimed_by_application_options() {
    let mut s = demo();
    s.arg(
        ROOT,
        "guide",
        Kind::Flag,
        Attrs::flag().aliases(&["--help"]),
    );
    let short = info(matches(s.clone(), &["-h"]));
    let footer = "Run 'app --help-all' for the full reference.\n";
    assert!(short.ends_with(footer));
    let mut direct = demo();
    direct.arg(ROOT, "help", Kind::Maybe, Attrs::option());
    assert!(direct.help(ROOT, HelpLevel::Short).ends_with(footer));
    let run = s.sub(ROOT, "run", "");
    s.arg(run, "secret", Kind::Flag, Attrs::flag().hidden(true));
    assert!(
        s.help(run, HelpLevel::Short)
            .ends_with("Run 'app run --help-all' for the full reference.\n")
    );
    assert!(
        s.help(run, HelpLevel::Long)
            .ends_with("Run 'app run --help-all' to include hidden options.\n")
    );
    s.arg(run, "help_all", Kind::Maybe, Attrs::option());
    for level in [HelpLevel::Short, HelpLevel::Long] {
        let page = s.help(run, level);
        assert!(!page.contains("Run '"));
        assert!(!page.ends_with("\n\n"));
    }
    let mut limited = demo();
    limited.arg(
        ROOT,
        "guide",
        Kind::Flag,
        Attrs::flag().aliases(&["--help-all"]),
    );
    assert!(!limited.help(ROOT, HelpLevel::Long).contains("Run '"));
    assert!(
        limited
            .help(ROOT, HelpLevel::Short)
            .ends_with("Run 'app --help' for the full reference.\n")
    );
}

#[test]
fn dashdash_help_all_reveals_hidden_arguments_and_hidden_commands() {
    let want = [
        "Ships things.",
        "",
        "Usage: app [OPTIONS] [PATH]... <COMMAND>",
        "",
        "Commands:",
        "  add    Adds one thing.",
        "  serve  Serves things: a long description that goes on and on.",
        "",
        "TUNING:",
        "  -d, --depth <NUM>  How deep. [default: 1] [possible values: 1,",
        "                     2, all]",
        "",
        "Arguments:",
        "  [PATH]...  Where to look.",
        "",
        "Options:",
        "  -v, --[no-]verbose  Print more.",
        "  -h, --help          Print help",
        "  -V, --version       Print version",
    ];
    assert!(demo().help(ROOT, HelpLevel::All) == page(&want));
}

#[test]
fn a_child_command_lists_its_ancestors_under_global_options() {
    let want = [
        "Adds one thing.",
        "",
        "Usage: app add [OPTIONS] --name <NAME> --out <OUT>",
        "",
        "Options:",
        "      --name <NAME>  It's the name.",
        "  -o, --out <OUT>    Where to write.",
        "  -h, --help         Print help",
        "",
        "Global Options:",
        "  -v, --[no-]verbose  Print more.",
        "  -d, --depth <NUM>   How deep. [default: 1] [possible values:",
        "                      1, 2, all]",
    ];
    let demo_spec = demo();
    let add_id = demo_spec.find_child(ROOT, "add").unwrap();
    assert!(demo_spec.help(add_id, HelpLevel::Long) == page(&want));
}

#[test]
fn usage_lines_lay_out_under_one_usage_label() {
    let s = Spec::new("app", "").usage_lines(&[
        "app [OPTIONS] <PATH>",
        "app add <NAME>",
        "app add --force",
    ]);
    let got = s.help(ROOT, HelpLevel::Long);
    assert!(
        got.contains(
            "Usage: app [OPTIONS] <PATH>\n       app add <NAME>\n       app add --force\n"
        )
    );
}

#[test]
fn an_env_fallback_a_default_and_possible_values_print_in_that_order() {
    let mut s = Spec::new("app", "");
    s.arg(
        ROOT,
        "depth",
        Kind::One,
        Attrs::option()
            .short("d")
            .long("depth")
            .default("1")
            .value_name("NUM")
            .env("APP_DEPTH")
            .help("How deep.")
            .choices(&["1", "2"]),
    );
    let h = s.wrap(200).help(ROOT, HelpLevel::Long);
    assert!(h.contains("How deep. [env: APP_DEPTH] [default: 1] [possible values: 1, 2]"));
}

#[test]
fn argument_sections_render_in_declaration_order_before_options_and_shared_headings_merge() {
    let mut s = Spec::new("app", "");
    s.arg(
        ROOT,
        "alpha",
        Kind::Flag,
        Attrs::flag().long("alpha").help("A.").section("FIRST"),
    );
    s.arg(
        ROOT,
        "beta",
        Kind::Flag,
        Attrs::flag().long("beta").help("B.").section("FIRST"),
    );
    s.arg(
        ROOT,
        "gamma",
        Kind::Flag,
        Attrs::flag().long("gamma").help("G.").section("SECOND"),
    );
    s.arg(
        ROOT,
        "delta",
        Kind::Flag,
        Attrs::flag().long("delta").help("D."),
    );
    let h = s.wrap(80).help(ROOT, HelpLevel::Long);
    let first = h.find("\nFIRST:\n").unwrap();
    let second = h.find("\nSECOND:\n").unwrap();
    let options = h.find("\nOptions:\n").unwrap();
    let alpha = h.find("\n      --alpha").unwrap();
    let beta = h.find("\n      --beta").unwrap();
    let gamma = h.find("\n      --gamma").unwrap();
    let delta = h.find("\n      --delta").unwrap();
    assert!(first < second && second < options);
    assert!(h.matches("\nFIRST:\n").count() == 1);
    assert!(h.matches("\nSECOND:\n").count() == 1);
    assert!(first < alpha && alpha < beta && beta < second);
    assert!(second < gamma && gamma < options);
    assert!(options < delta);
}

#[test]
fn columns_align_by_display_width_when_a_flag_is_cjk() {
    let mut s = Spec::new("app", "");
    s.arg(
        ROOT,
        "cjk",
        Kind::Flag,
        Attrs::flag().short("c").long("编译").help("CJK option"),
    );
    s.arg(
        ROOT,
        "plain",
        Kind::Flag,
        Attrs::flag().long("inspect").help("ASCII option"),
    );
    let h = s.wrap(80).help(ROOT, HelpLevel::Long);
    let column = |text: &str| {
        let row = h.lines().find(|l| l.contains(text)).unwrap();
        width(&row[..row.find(text).unwrap()])
    };
    let (cjk_col, plain_col) = (column("CJK option"), column("ASCII option"));
    assert!(cjk_col > 0 && cjk_col == plain_col);
}

#[test]
fn a_column_wedged_against_the_width_moves_its_help_to_the_next_line() {
    let mut s = Spec::new("app", "");
    s.arg(
        ROOT,
        "a_rather_long_option_name",
        Kind::Flag,
        Attrs::flag()
            .long("a-rather-long-option-name")
            .help("Wrapped below."),
    );
    let h = s.wrap(40).help(ROOT, HelpLevel::Long);
    assert!(h.contains("--a-rather-long-option-name\n      Wrapped below.\n"));
}

#[test]
fn about_text_wraps_to_the_page_width_at_both_tiers() {
    let s = Spec::new(
        "app",
        "One two three four five six seven.\n\nSecond paragraph here.",
    );
    let short = s.clone().wrap(20).help(ROOT, HelpLevel::Short);
    assert!(short.starts_with("One two three four\nfive six seven.\n\nUsage:"));
    assert!(!short.contains("Second paragraph"));
    let long = s.wrap(20).help(ROOT, HelpLevel::Long);
    assert!(long.contains("Second paragraph"));
}

#[test]
fn an_empty_string_default_renders_as_default_in_help() {
    let mut s = Spec::new("app", "Test empty default.");
    s.arg(
        ROOT,
        "out",
        Kind::One,
        Attrs::option()
            .short("o")
            .long("out")
            .default("")
            .help("Output file."),
    );
    let h = s.wrap(80).help(ROOT, HelpLevel::Long);
    assert!(h.contains("Output file. [default: \"\"]"));
}

#[test]
fn global_options_deduplicates_by_claimed_spellings_rather_than_field_name() {
    let mut s = Spec::new("app", "Root.");
    s.arg(
        ROOT,
        "depth",
        Kind::One,
        Attrs::option().short("d").long("depth").help("Root depth."),
    );
    s.arg(
        ROOT,
        "color",
        Kind::Flag,
        Attrs::flag()
            .long("color")
            .negatable(true)
            .help("Root color."),
    );
    s.arg(
        ROOT,
        "quiet",
        Kind::Flag,
        Attrs::flag().long("quiet").help("Root quiet."),
    );
    // Child 1 reuses field name `depth` as a positional and `quiet` as `--silent`: both root options stay shown.
    let c1 = s.sub(ROOT, "one", "One.");
    s.arg(
        c1,
        "depth",
        Kind::Maybe,
        Attrs::positional()
            .value_name("DEPTH")
            .help("Positional depth."),
    );
    s.arg(
        c1,
        "quiet",
        Kind::Flag,
        Attrs::flag().long("silent").help("Child silent."),
    );
    let h1 = s.help(c1, HelpLevel::Long);
    assert!(
        h1.contains("Global Options:") && h1.contains("Root depth.") && h1.contains("Root quiet.")
    );
    // Child 2 uses different field name `hush` with `--quiet` (fully covers root `quiet`) and
    // `--depth` alone (root `-d` still accepted, so root `depth` stays shown).
    let c2 = s.sub(ROOT, "two", "Two.");
    s.arg(
        c2,
        "hush",
        Kind::Flag,
        Attrs::flag().long("quiet").help("Child hush."),
    );
    s.arg(
        c2,
        "depth",
        Kind::Flag,
        Attrs::flag().long("depth").help("Child depth flag."),
    );
    // Also claim `--color` without `--no-color`: root `--no-color` stays reachable so root color stays shown.
    s.arg(
        c2,
        "paint",
        Kind::Flag,
        Attrs::flag().long("color").help("Child color."),
    );
    let h2 = s.help(c2, HelpLevel::Long);
    assert!(!h2.contains("Root quiet."));
    assert!(h2.contains("Root depth.") && h2.contains("-d <DEPTH>") && !h2.contains("-d, --depth"));
    assert!(
        h2.contains("Root color.") && h2.contains("--no-color") && !h2.contains("--[no-]color")
    );
}

#[test]
fn help_handles_crlf_about_row_breaks_and_shows_help_all_tip_for_hidden_global_options_on_subcommands()
 {
    let mut s = Spec::new("app", "First para.\r\n\r\nSecond para.");
    let sub = s.sub(ROOT, "run", "Run it.\r\nMore details.");
    s.arg(
        ROOT,
        "secret",
        Kind::Flag,
        Attrs::flag()
            .long("secret")
            .help("Hidden global.")
            .hidden(true),
    );
    let root_short = s.help(ROOT, HelpLevel::Short);
    assert!(root_short.contains("First para.") && !root_short.contains("Second para."));
    assert!(!root_short.contains("\r"));
    let sub_long = s.help(sub, HelpLevel::Long);
    assert!(sub_long.contains("Run 'app run --help-all' to include hidden options."));
    let sub_all = s.help(sub, HelpLevel::All);
    assert!(sub_all.contains("--secret") && !sub_all.contains("--help-all"));
}

#[test]
fn usage_lines_applies_only_to_the_root_command_and_closer_ancestors_shadow_outer_global_options() {
    let mut s = Spec::new("app", "Root.").usage_lines(&["app [OPTIONS] <COMMAND>"]);
    let mid = s.sub(ROOT, "mid", "Mid.");
    let leaf = s.sub(mid, "leaf", "Leaf.");
    s.arg(
        ROOT,
        "verbose",
        Kind::Flag,
        Attrs::flag().long("verbose").help("Root verbose."),
    );
    s.arg(
        ROOT,
        "color",
        Kind::Flag,
        Attrs::flag().long("color").help("Root color."),
    );
    s.arg(
        mid,
        "verbose",
        Kind::Flag,
        Attrs::flag().long("verbose").help("Mid verbose."),
    );
    let root_clap = s.help(ROOT, HelpLevel::Long);
    assert!(root_clap.contains("Usage: app [OPTIONS] <COMMAND>\n"));
    let leaf_clap = s.help(leaf, HelpLevel::Long);
    assert!(!leaf_clap.contains("Usage: app [OPTIONS] <COMMAND>\n"));
    assert!(leaf_clap.contains("Usage: app mid leaf"));
    assert!(leaf_clap.matches("--verbose").count() == 1);
    assert!(leaf_clap.contains("Mid verbose.") && !leaf_clap.contains("Root verbose."));
    assert!(leaf_clap.contains("Root color."));
}

fn accepts_argv<const N: usize>(s: &Spec, args: [&str; N]) -> bool {
    s.matches(&args).is_ok()
}

#[test]
fn subcommand_help_matches_parser_across_default_actions_nested_subcommands_and_globals() {
    let mut s = Spec::new("tool", "Root tool.").version("tool 1.0");
    s.arg(
        ROOT,
        "root_flag",
        Kind::Flag,
        Attrs::flag().long("root-flag").help("Root global flag."),
    );
    s.arg(
        ROOT,
        "root_secret",
        Kind::Flag,
        Attrs::flag()
            .long("root-secret")
            .help("Hidden root flag.")
            .hidden(true),
    );
    let def0 = s.default_sub(ROOT, "Default action.");
    s.arg(
        def0,
        "def0_flag",
        Kind::Flag,
        Attrs::flag().long("def0-flag").help("Root default flag."),
    );
    s.arg(
        def0,
        "def0_secret",
        Kind::Flag,
        Attrs::flag()
            .long("def0-secret")
            .help("Hidden root default flag.")
            .hidden(true),
    );
    s.arg(
        def0,
        "dir",
        Kind::Maybe,
        Attrs::positional().value_name("DIR").help("Working dir."),
    );
    let fmt = s.sub(ROOT, "fmt", "Format files.");
    s.arg(
        fmt,
        "fmt_flag",
        Kind::Flag,
        Attrs::flag().long("fmt-flag").help("Fmt local flag."),
    );
    let mid = s.sub(ROOT, "mid", "Mid command.");
    s.arg(
        mid,
        "mid_flag",
        Kind::Flag,
        Attrs::flag().long("mid-flag").help("Mid flag."),
    );
    let def1 = s.default_sub(mid, "Mid default.");
    s.arg(
        def1,
        "def1_flag",
        Kind::Flag,
        Attrs::flag().long("def1-flag").help("Mid default flag."),
    );
    let leaf = s.sub(mid, "leaf", "Leaf command.");
    s.arg(
        leaf,
        "leaf_flag",
        Kind::Flag,
        Attrs::flag().long("leaf-flag").help("Leaf flag."),
    );
    let def2 = s.default_sub(leaf, "Leaf default.");
    s.arg(
        def2,
        "def2_flag",
        Kind::Flag,
        Attrs::flag().long("def2-flag").help("Leaf default flag."),
    );
    let root_long = s.help(ROOT, HelpLevel::Long);
    let root_all = s.help(ROOT, HelpLevel::All);
    assert!(root_long.contains("--root-flag") && root_long.contains("--def0-flag"));
    assert!(root_long.contains("-h, --help") && root_long.contains("-V, --version"));
    assert!(!root_long.contains("Global Options:"));
    assert!(root_all.contains("--root-secret") && root_all.contains("--def0-secret"));
    assert!(accepts_argv(
        &s,
        [
            "--root-flag",
            "--def0-flag",
            "--root-secret",
            "--def0-secret"
        ]
    ));
    let fmt_long = s.help(fmt, HelpLevel::Long);
    let fmt_all = s.help(fmt, HelpLevel::All);
    assert!(fmt_long.contains("--fmt-flag") && fmt_long.contains("Global Options:"));
    assert!(fmt_long.contains("--root-flag") && !fmt_long.contains("--def0-flag"));
    assert!(fmt_long.contains("-h, --help") && !fmt_long.contains("--version"));
    assert!(fmt_all.contains("--root-secret") && !fmt_all.contains("--def0-secret"));
    assert!(accepts_argv(
        &s,
        ["fmt", "--fmt-flag", "--root-flag", "--root-secret"]
    ));
    assert!(accepts_argv(&s, ["--root-flag", "fmt", "--fmt-flag"]));
    assert!(!accepts_argv(&s, ["fmt", "--def0-flag"]));
    assert!(!accepts_argv(&s, ["--def0-flag", "fmt"]));
    assert!(!accepts_argv(&s, ["fmt", "--def0-secret"]));
    let mid_long = s.help(mid, HelpLevel::Long);
    assert!(mid_long.contains("--mid-flag") && mid_long.contains("--def1-flag"));
    assert!(mid_long.contains("--root-flag") && !mid_long.contains("--def0-flag"));
    assert!(accepts_argv(
        &s,
        ["mid", "--root-flag", "--mid-flag", "--def1-flag"]
    ));
    assert!(!accepts_argv(&s, ["mid", "--def0-flag"]));
    let leaf_long = s.help(leaf, HelpLevel::Long);
    let leaf_all = s.help(leaf, HelpLevel::All);
    assert!(leaf_long.contains("--leaf-flag") && leaf_long.contains("--def2-flag"));
    assert!(leaf_long.contains("Global Options:"));
    assert!(leaf_long.contains("--root-flag") && leaf_long.contains("--mid-flag"));
    assert!(!leaf_long.contains("--def0-flag") && !leaf_long.contains("--def1-flag"));
    assert!(!leaf_all.contains("--def0-secret"));
    let p_root = leaf_long.find("--root-flag").unwrap();
    let p_mid = leaf_long.find("--mid-flag").unwrap();
    assert!(p_root < p_mid);
    assert!(accepts_argv(
        &s,
        [
            "mid",
            "leaf",
            "--root-flag",
            "--mid-flag",
            "--leaf-flag",
            "--def2-flag"
        ]
    ));
    assert!(!accepts_argv(&s, ["mid", "leaf", "--def0-flag"]));
    assert!(!accepts_argv(&s, ["mid", "leaf", "--def1-flag"]));
    let under = s.sub(def0, "under", "Under default.");
    s.arg(
        under,
        "under_flag",
        Kind::Flag,
        Attrs::flag().long("under-flag").help("Under local flag."),
    );
    let under_long = s.help(under, HelpLevel::Long);
    let under_all = s.help(under, HelpLevel::All);
    assert!(under_long.contains("--under-flag") && under_long.contains("Global Options:"));
    assert!(under_long.contains("--root-flag") && under_long.contains("--def0-flag"));
    assert!(under_all.contains("--root-secret") && under_all.contains("--def0-secret"));
    assert!(accepts_argv(
        &s,
        [".", "under", "--root-flag", "--def0-flag", "--under-flag"]
    ));
    assert!(accepts_argv(
        &s,
        [".", "under", "--root-secret", "--def0-secret"]
    ));
}

#[test]
fn ancestor_option_outranks_child_default_sub_option_in_both_help_and_parser() {
    let mut s = Spec::new("app", "Root.");
    s.arg(
        ROOT,
        "mode",
        Kind::Maybe,
        Attrs::option()
            .long("mode")
            .value_name("VALUE")
            .help("Root mode value."),
    );
    let child = s.sub(ROOT, "child", "Child.");
    let child_def = s.default_sub(child, "Child default.");
    s.arg(
        child_def,
        "mode",
        Kind::Flag,
        Attrs::flag().long("mode").help("Default bool mode."),
    );
    // Parser resolves child -> root -> child_def, so root's `--mode <VALUE>` wins.
    let m = matches(s.clone(), &["child", "--mode", "fast"]).unwrap();
    assert!(m.texts(ROOT, "mode") == ["fast"]);
    assert!(m.texts(child_def, "mode").is_empty());
    assert!(!accepts_argv(&s, ["child", "--mode"]));
    let child_h = s.help(child, HelpLevel::Long);
    assert!(child_h.contains("Global Options:"));
    assert!(child_h.contains("--mode <VALUE>") && child_h.contains("Root mode value."));
    assert!(!child_h.contains("Default bool mode."));
    assert!(child_h.matches("--mode").count() == 1);
    // Partial overlap: root `--mode <VALUE>` + default_sub `-m, --mode` keeps only `-m` on
    // the default row and never re-advertises `--mode` as both boolean and `<VALUE>`.
    let part = s.sub(ROOT, "part", "Partial.");
    let part_def = s.default_sub(part, "Partial default.");
    s.arg(
        part_def,
        "mode",
        Kind::Flag,
        Attrs::flag()
            .short("m")
            .long("mode")
            .help("Short default mode."),
    );
    let mp_long = matches(s.clone(), &["part", "--mode", "strict"]).unwrap();
    assert!(mp_long.texts(ROOT, "mode") == ["strict"]);
    assert!(mp_long.texts(part_def, "mode").is_empty());
    let mp_short = matches(s.clone(), &["part", "-m"]).unwrap();
    assert!(mp_short.texts(part_def, "mode").len() == 1);
    assert!(mp_short.texts(ROOT, "mode").is_empty());
    let part_h = s.help(part, HelpLevel::All);
    assert!(part_h.contains("  -m  ") && part_h.contains("Short default mode."));
    assert!(!part_h.contains("-m, --mode"));
    assert!(part_h.contains("--mode <VALUE>") && part_h.contains("Root mode value."));
    assert!(part_h.matches("--mode").count() == 1);
    // A flag declared directly on a subcommand still beats the ancestor.
    let direct = s.sub(ROOT, "direct", "Direct.");
    s.arg(
        direct,
        "mode",
        Kind::Flag,
        Attrs::flag().long("mode").help("Direct bool mode."),
    );
    let md = matches(s.clone(), &["direct", "--mode"]).unwrap();
    assert!(md.texts(direct, "mode").len() == 1);
    let direct_h = s.help(direct, HelpLevel::Long);
    assert!(direct_h.contains("Direct bool mode.") && !direct_h.contains("Root mode value."));
}

#[test]
fn hidden_default_action_option_does_not_trigger_help_all_tip_on_sibling_subcommand() {
    let mut s = Spec::new("app", "Root.");
    let def = s.default_sub(ROOT, "Default.");
    s.arg(
        def,
        "secret",
        Kind::Flag,
        Attrs::flag()
            .long("secret")
            .help("Hidden default flag.")
            .hidden(true),
    );
    let sub = s.sub(ROOT, "fmt", "Fmt.");
    assert!(s.help(ROOT, HelpLevel::Long).contains("--help-all"));
    let sub_long = s.help(sub, HelpLevel::Long);
    assert!(!sub_long.contains("--help-all"));
    assert!(!s.help(sub, HelpLevel::All).contains("--secret"));
}

#[test]
fn chained_default_actions_show_all_default_options_on_root_and_inherit_into_nested_child_not_sibling()
 {
    let mut s = Spec::new("app", "Root.");
    s.arg(
        ROOT,
        "color",
        Kind::Flag,
        Attrs::flag().long("color").help("Root color."),
    );
    let d1 = s.default_sub(ROOT, "D1.");
    s.arg(
        d1,
        "d1_flag",
        Kind::Flag,
        Attrs::flag().long("d1-flag").help("D1 flag."),
    );
    s.arg(
        d1,
        "first",
        Kind::Maybe,
        Attrs::positional().value_name("FIRST"),
    );
    let d2 = s.default_sub(d1, "D2.");
    s.arg(
        d2,
        "d2_flag",
        Kind::Flag,
        Attrs::flag().long("d2-flag").help("D2 flag."),
    );
    s.arg(
        d2,
        "color",
        Kind::Flag,
        Attrs::flag().long("color").help("D2 color."),
    );
    s.arg(
        d2,
        "second",
        Kind::Maybe,
        Attrs::positional().value_name("SECOND"),
    );
    let sib = s.sub(ROOT, "sib", "Sibling.");
    // On root, root's own `--color` outranks d2's `--color`.
    let root_h = s.help(ROOT, HelpLevel::Long);
    assert!(root_h.contains("--d1-flag") && root_h.contains("--d2-flag"));
    assert!(root_h.contains("Root color.") && !root_h.contains("D2 color."));
    assert!(root_h.matches("--color").count() == 1);
    let m_root = matches(s.clone(), &["--color", "--d1-flag", "--d2-flag"]).unwrap();
    assert!(m_root.texts(ROOT, "color").len() == 1);
    assert!(m_root.texts(d2, "color").is_empty());
    let sib_h = s.help(sib, HelpLevel::Long);
    assert!(sib_h.contains("Root color.") && !sib_h.contains("D2 color."));
    assert!(!sib_h.contains("--d1-flag") && !sib_h.contains("--d2-flag"));
    assert!(accepts_argv(&s, ["sib", "--color"]));
    assert!(!accepts_argv(&s, ["sib", "--d1-flag"]) && !accepts_argv(&s, ["sib", "--d2-flag"]));
    // Under d2, d2 is a closer ancestor than root so d2's `--color` wins.
    let deep = s.sub(d2, "deep", "Deep child.");
    let deep_h = s.help(deep, HelpLevel::Long);
    assert!(deep_h.contains("Global Options:"));
    assert!(deep_h.contains("--d1-flag") && deep_h.contains("--d2-flag"));
    assert!(deep_h.contains("D2 color.") && !deep_h.contains("Root color."));
    let m_deep = matches(
        s.clone(),
        &["a", "b", "deep", "--color", "--d1-flag", "--d2-flag"],
    )
    .unwrap();
    assert!(m_deep.texts(d2, "color").len() == 1);
    assert!(m_deep.texts(ROOT, "color").is_empty());
}

#[test]
fn default_action_shadowing_h_help_v_and_version_suppresses_builtins_on_root_and_its_child_not_on_sibling()
 {
    let mut s = Spec::new("app", "Root.").version("app 1.0");
    let def = s.default_sub(ROOT, "Default.");
    s.arg(
        def,
        "human",
        Kind::Flag,
        Attrs::flag().short("h").long("human").help("Human output."),
    );
    s.arg(
        def,
        "guide",
        Kind::Flag,
        Attrs::flag()
            .long("guide")
            .aliases(&["--help"])
            .help("Guide text."),
    );
    s.arg(
        def,
        "verbose",
        Kind::Flag,
        Attrs::flag()
            .short("V")
            .long("verbose")
            .help("Verbose output."),
    );
    let sib = s.sub(ROOT, "sib", "Sibling.");
    let under = s.sub(def, "under", "Under.");
    let root_h = s.help(ROOT, HelpLevel::Long);
    assert!(!root_h.contains("Print help"));
    assert!(!root_h.contains("-V, --version"));
    assert!(root_h.contains("      --version") && root_h.contains("Print version\n"));
    let sib_h = s.help(sib, HelpLevel::Long);
    assert!(sib_h.contains("-h, --help  Print help\n"));
    assert!(
        !sib_h.contains("--human") && !sib_h.contains("--guide") && !sib_h.contains("--verbose")
    );
    assert!(!sib_h.contains("Print version"));
    let under_h = s.help(under, HelpLevel::Long);
    assert!(!under_h.contains("Print help") && !under_h.contains("Print version"));
    assert!(
        under_h.contains("-h, --human")
            && under_h.contains("--guide, --help")
            && under_h.contains("-V, --verbose")
    );
    s.arg(
        def,
        "ver",
        Kind::Flag,
        Attrs::flag()
            .long("ver")
            .aliases(&["--version"])
            .help("Build info."),
    );
    let root_h2 = s.help(ROOT, HelpLevel::Long);
    assert!(!root_h2.contains("Print version") && root_h2.contains("--ver, --version"));
    let sib_h2 = s.help(sib, HelpLevel::Long);
    assert!(sib_h2.contains("-h, --help  Print help\n") && !sib_h2.contains("--ver"));
    let under_h2 = s.help(under, HelpLevel::Long);
    assert!(under_h2.contains("--ver, --version") && !under_h2.contains("Print version"));
}

#[test]
fn child_explicit_negate_does_not_hide_outer_direct_option_and_filtered_rows_handle_aliases_and_negate_fallback()
 {
    let mut s = Spec::new("app", "Root.");
    s.arg(
        ROOT,
        "mode",
        Kind::Flag,
        Attrs::flag()
            .short("m")
            .long("mode")
            .aliases(&["style"])
            .help("Root mode."),
    );
    s.arg(
        ROOT,
        "enc",
        Kind::Maybe,
        Attrs::option()
            .long("enc")
            .value_name("ENC")
            .negate(&["--no-enc"])
            .help("Root encoding."),
    );
    // Child's `opts.negate: ["--mode"]` must NOT strip `--mode` from root's direct `-m, --mode`.
    let c_neg = s.sub(ROOT, "neg", "Neg.");
    s.arg(
        c_neg,
        "other",
        Kind::Flag,
        Attrs::flag()
            .long("other")
            .negate(&["--mode"])
            .help("Child other."),
    );
    let m_neg = matches(s.clone(), &["neg", "--mode"]).unwrap();
    assert!(m_neg.texts(ROOT, "mode").len() == 1);
    assert!(m_neg.texts(c_neg, "other").is_empty());
    let neg_h = s.help(c_neg, HelpLevel::Long);
    assert!(neg_h.contains("-m, --mode, --style") && neg_h.contains("Root mode."));
    // Child claiming `--enc` leaves root's `--no-enc` fallback (without `<ENC>`), and child
    // claiming `--mode` filters root to `-m, --style`.
    let c_part = s.sub(ROOT, "part", "Part.");
    s.arg(
        c_part,
        "enc",
        Kind::Flag,
        Attrs::flag().long("enc").help("Child enc flag."),
    );
    s.arg(
        c_part,
        "mode",
        Kind::Flag,
        Attrs::flag().long("mode").help("Child mode."),
    );
    let part_h = s.help(c_part, HelpLevel::Long);
    assert!(part_h.contains("-m, --style") && !part_h.contains("-m, --mode"));
    assert!(part_h.contains("--no-enc") && !part_h.contains("<ENC>"));
    assert!(accepts_argv(&s, ["part", "--no-enc", "--style"]));
}

#[test]
fn exact_token_alias_precedence_builtin_owned_negate_fallback_and_short_only_negate_column() {
    // Child explicit `negate: ["--quiet"]` beats root exact alias `--quiet`, and child
    // `-s <VAL>` consumes root exact alias `-safe`.
    let mut s = Spec::new("app", "Root.");
    s.arg(
        ROOT,
        "rq",
        Kind::Flag,
        Attrs::flag()
            .long("rq")
            .aliases(&["--quiet"])
            .help("Root quiet alias."),
    );
    s.arg(
        ROOT,
        "safe",
        Kind::Flag,
        Attrs::flag()
            .long("safe")
            .aliases(&["-safe"])
            .help("Root safe alias."),
    );
    let run = s.sub(ROOT, "run", "Run.");
    s.arg(
        run,
        "loud",
        Kind::Flag,
        Attrs::flag()
            .long("loud")
            .negate(&["--quiet"])
            .help("Child loud."),
    );
    s.arg(
        run,
        "scope",
        Kind::Maybe,
        Attrs::option()
            .short("s")
            .long("scope")
            .value_name("VAL")
            .help("Child scope."),
    );
    let run_h = s.help(run, HelpLevel::Long);
    assert!(run_h.contains("--rq") && !run_h.contains("--quiet"));
    assert!(run_h.contains("      --safe  Root safe alias.\n") && !run_h.contains("--safe, -safe"));
    // Named subcommand `+i` shadows default-action exact alias `+i`.
    let mut sp = Spec::new("tool", "Tool.");
    let pdef = sp.default_sub(ROOT, "Default.");
    sp.arg(
        pdef,
        "interactive",
        Kind::Flag,
        Attrs::flag()
            .long("interactive")
            .aliases(&["+i"])
            .help("Interactive."),
    );
    sp.sub_aliased(ROOT, "insert", &["+i"], "Insert.");
    let sp_h = sp.help(ROOT, HelpLevel::Long);
    assert!(sp_h.contains("insert, +i"));
    assert!(
        sp_h.contains("      --interactive  Interactive.\n") && !sp_h.contains("--interactive, +i")
    );
    // Root `--enc <ENC>` with `negate: ["--help"]` shadowed on `--enc` by child must NOT
    // fall back to advertising `--help` (owned by the built-in help option).
    let mut sb = Spec::new("app", "Root.");
    sb.arg(
        ROOT,
        "enc",
        Kind::Maybe,
        Attrs::option()
            .long("enc")
            .value_name("ENC")
            .negate(&["--help"])
            .help("Root encoding."),
    );
    let bc = sb.sub(ROOT, "sub", "Sub.");
    sb.arg(
        bc,
        "enc",
        Kind::Flag,
        Attrs::flag().long("enc").help("Sub enc."),
    );
    let bc_h = sb.help(bc, HelpLevel::Long);
    assert!(!bc_h.contains("Root encoding."));
    assert!(bc_h.contains("-h, --help  Print help\n"));
    // Short-only explicit negate fallback `-N` renders in the short column (2-space indent).
    let mut sn = Spec::new("app", "Root.");
    sn.arg(
        ROOT,
        "num",
        Kind::Flag,
        Attrs::flag().long("num").negate(&["-N"]).help("Root num."),
    );
    let nc = sn.sub(ROOT, "sub", "Sub.");
    sn.arg(
        nc,
        "num",
        Kind::Flag,
        Attrs::flag().long("num").help("Sub num."),
    );
    let nc_h = sn.help(nc, HelpLevel::Long);
    assert!(nc_h.contains("  -N  Root num.\n") && !nc_h.contains("      -N"));
    assert!(accepts_argv(&sn, ["sub", "-N"]));
    // A degenerate spellingless named flag produces no blank row in help.
    let mut sl = Spec::new("app", "Root.");
    sl.arg(
        ROOT,
        "___",
        Kind::Flag,
        Attrs::flag().long("").help("Spellingless."),
    );
    let sl_h = sl.help(ROOT, HelpLevel::Long);
    assert!(!sl_h.contains("Spellingless.") && !sl_h.contains("      \n"));
}

#[test]
fn entered_default_action_help_required_default_usage_spelling_deep_about_error_tip_and_short_help()
{
    // Entering `d2` via positionals (`app a b --help`) matches `app a b --color` (D2 wins).
    let mut s = Spec::new("app", "");
    s.arg(
        ROOT,
        "color",
        Kind::Flag,
        Attrs::flag().long("color").help("Root color."),
    );
    let d1 = s.default_sub(ROOT, "");
    s.arg(
        d1,
        "first",
        Kind::Maybe,
        Attrs::positional().value_name("FIRST"),
    );
    let d2 = s.default_sub(d1, "Deep default about.\n\nSecond paragraph.");
    s.arg(
        d2,
        "color",
        Kind::Flag,
        Attrs::flag()
            .long("color")
            .help("D2 color.")
            .short_help(false),
    );
    s.arg(
        d2,
        "second",
        Kind::Maybe,
        Attrs::positional().value_name("SECOND"),
    );
    // Deep `cmd_about` fallback + `.Short` help at root vs entered `d2` (where long-only
    // D2 row is active and withheld, emitting the `--help` tier tip).
    let short_h = s.help(ROOT, HelpLevel::Short);
    assert!(short_h.contains("Deep default about.") && !short_h.contains("Second paragraph."));
    assert!(short_h.contains("Root color.") && !short_h.contains("D2 color."));
    let entered_short = info(matches(s.clone(), &["a", "b", "-h"]));
    assert!(!entered_short.contains("D2 color.") && !entered_short.contains("Root color."));
    assert!(entered_short.contains("Run 'app --help' for the full reference.\n"));
    // `app a b --help` runs with `st.cmd = d2`, so D2's `--color` beats root's `--color`.
    let entered_help = info(matches(s.clone(), &["a", "b", "--help"]));
    assert!(entered_help.contains("D2 color.") && !entered_help.contains("Root color."));
    let m_entered = matches(s.clone(), &["a", "b", "--color"]).unwrap();
    assert!(m_entered.texts(d2, "color").len() == 1);
    assert!(m_entered.texts(ROOT, "color").is_empty());
    // Deep default-chain positional triggers `--` pass-through tip on unknown flag.
    let mut deep_pos = Spec::new("app", "Root.");
    let dp1 = deep_pos.default_sub(ROOT, "");
    let dp2 = deep_pos.default_sub(dp1, "");
    deep_pos.arg(
        dp2,
        "target",
        Kind::Maybe,
        Attrs::positional().value_name("TARGET"),
    );
    let err_msg = refused(matches(deep_pos, &["--bogus"])).message;
    assert!(err_msg.contains("use '-- --bogus'"));
    // Partially shadowed required default option uses its effective spelling in Usage, Options, and errors.
    let mut su = Spec::new("app", "Root.");
    su.arg(
        ROOT,
        "mode",
        Kind::Flag,
        Attrs::flag().long("mode").help("Root mode."),
    );
    let sub = su.sub(ROOT, "run", "Run.");
    let sdef = su.default_sub(sub, "");
    su.arg(
        sdef,
        "mode",
        Kind::One,
        Attrs::option()
            .short("m")
            .long("mode")
            .value_name("VALUE")
            .help("Required short mode."),
    );
    let su_h = su.help(sub, HelpLevel::Long);
    assert!(su_h.contains("Usage: app run [OPTIONS] -m <VALUE>\n"));
    assert!(su_h.contains("  -m <VALUE>  Required short mode.\n"));
    assert!(!su_h.contains("-m, --mode"));
    assert!(accepts_argv(&su, ["run", "-m", "val"]));
    let su_missing = refused(matches(su.clone(), &["run"])).message;
    assert!(su_missing.contains("  -m <VALUE>\n") && !su_missing.contains("--mode <VALUE>"));
    let su_compact = refused(matches(
        su.clone().error_style(ErrorStyle::Compact {
            prefix: "app".into(),
        }),
        &["run"],
    ))
    .message;
    assert!(su_compact.contains("-m <VALUE>") && !su_compact.contains("--mode <VALUE>"));
    let su_json = refused(matches(su.clone().error_style(ErrorStyle::Json), &["run"])).message;
    assert!(su_json.contains("\"-m <VALUE>\"") && !su_json.contains("--mode <VALUE>"));
    // Reset-only `opts.negate` cannot satisfy a required option, so Usage never advertises it as
    // required; and Usage evaluates pre-operand required spellings at `base` even when `--help`
    // runs after entering a default child.
    let mut sr = Spec::new("app", "Root.");
    sr.arg(
        ROOT,
        "mode",
        Kind::Flag,
        Attrs::flag().long("mode").help("Root mode flag."),
    );
    let sr_def = sr.default_sub(ROOT, "");
    sr.arg(
        sr_def,
        "mode",
        Kind::One,
        Attrs::option()
            .short("m")
            .long("mode")
            .value_name("VALUE")
            .help("Required mode value."),
    );
    sr.arg(
        sr_def,
        "file",
        Kind::One,
        Attrs::positional().value_name("FILE"),
    );
    let sr_entered_help = info(matches(sr.clone(), &["f", "--help"]));
    assert!(sr_entered_help.contains("Usage: app [OPTIONS] -m <VALUE> <FILE>\n"));
    assert!(accepts_argv(&sr, ["-m", "v", "f"]));
    let mut snr = Spec::new("app", "Root.");
    snr.arg(
        ROOT,
        "mode",
        Kind::Flag,
        Attrs::flag().long("mode").help("Root mode flag."),
    );
    let snr_run = snr.sub(ROOT, "run", "Run.");
    let snr_def = snr.default_sub(snr_run, "");
    snr.arg(
        snr_def,
        "mode",
        Kind::One,
        Attrs::option()
            .long("mode")
            .value_name("VALUE")
            .negate(&["--no-mode"])
            .help("Required mode."),
    );
    let snr_h = snr.help(snr_run, HelpLevel::Long);
    assert!(
        snr_h.contains("Usage: app run [OPTIONS]\n")
            && !snr_h.contains("Usage: app run [OPTIONS] --no-mode")
    );
}
